//! The Google Drive sync, as the Journal app's (its `src/sync/` and `src-tauri/src/drive.rs`): the same encrypted cloud
//! file, the same three-way merge, the same sign-in and device key (read from the app's files when it is installed).
//! The sync runs on a thread of its own with a connection of its own to the journal; the window learns of a change
//! through `PRAGMA data_version` as for any other program's writes.
pub mod cloud;
pub mod crypto;
pub mod engine;
pub mod merge;
pub mod schedule;
pub mod secrets;
pub mod snapshot;

use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex, OnceLock}, time::{Duration, Instant}};
use journal_core::{storage::Store, watch::Watch};
use engine::{Mode, Outcome, Pending, Places};
use merge::{Conflict, Side};
use schedule::Moment;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State { #[default] Idle, Syncing, Conflict, Error }

/// What the settings show.
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub state: State,
    pub last_sync: Option<chrono::DateTime<chrono::Local>>,
    /// The last error (German; the settings translate it).
    pub message: String,
    pub conflicts: Vec<Conflict>,
    pub next_retry: Option<chrono::DateTime<chrono::Local>>,
    pub connected: bool,
    pub client: String,
    pub key_stored: bool,
    /// The browser sign-in is running.
    pub connecting: bool,
    /// Shown in the footer until resolved: an automatic sync that needs the user (conflicts, failing again and again).
    pub notice: Option<String>,
}

#[test]
fn reconnect_and_successful_sync_clear_old_footer_errors() {
    let failed = Status { message: "expired".into(), notice: Some("retry failed".into()),
        next_retry: Some(chrono::Local::now()), ..Default::default() };
    let mut status = failed.clone();
    status.clear_failure();
    assert!(status.notice.is_none() && status.message.is_empty() && status.next_retry.is_none());
    assert!(status.last_sync.is_none());
    let mut status = failed;
    status.synced();
    assert!(status.notice.is_none() && status.message.is_empty() && status.next_retry.is_none());
    assert!(status.last_sync.is_some());
}

impl Status {
    fn clear_failure(&mut self) {
        self.message.clear();
        self.next_retry = None;
        if self.conflicts.is_empty() { self.notice = None; }
    }

    fn synced(&mut self) {
        self.state = State::Idle;
        self.conflicts.clear();
        self.clear_failure();
        self.last_sync = Some(chrono::Local::now());
    }
}

pub enum Command {
    Prefs(Moment, u32),
    Sync(Mode),
    Resolve(Side),
    Restore,
    Connect { client: String, secret: String },
    /// The key or the connection changed (in the settings, on the UI thread).
    Refresh,
    Hidden,
    Shown,
    /// J-TerminaL ends: a last sync when one is due; answered when done.
    End(mpsc::Sender<()>),
}

/// Where things are, fixed at the start.
pub struct Config {
    pub secrets: secrets::Store,
    /// The journal's folder (None: no journal, nothing to sync).
    pub vault: Option<PathBuf>,
    /// J-TerminaL's own sync state of earlier versions (`j-terminal-drive.json`): taken over once into the memory shared
    /// with the app (`drive.sync.json` beside the secrets), then removed.
    pub state: PathBuf,
}

pub struct Drive {
    tx: Mutex<mpsc::Sender<Command>>,
    status: Arc<Mutex<Status>>,
    cancel: Arc<AtomicBool>,
    pub secrets: secrets::Store,
    moment: Mutex<Moment>,
}

static DRIVE: OnceLock<Drive> = OnceLock::new();

/// The running sync (None in tests and without a journal).
pub fn get() -> Option<&'static Drive> { DRIVE.get() }

/// Starts the sync thread. `changed(arrived)`: the status changed; `arrived` when the journal took changes.
pub fn start(config: Config, moment: Moment, minutes: u32, changed: impl Fn(bool) + Send + 'static) -> Option<&'static Drive> {
    let (tx, rx) = mpsc::channel();
    let status = Arc::new(Mutex::new(Status::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let drive = Drive { tx: Mutex::new(tx), status: status.clone(), cancel: cancel.clone(), secrets: config.secrets.clone(), moment: Mutex::new(moment) };
    if DRIVE.set(drive).is_err() { return DRIVE.get(); }
    let mut worker = Worker::new(config, moment, minutes, status, cancel, Box::new(changed));
    let spawned = std::thread::Builder::new().name("drive-sync".into()).stack_size(512 * 1024).spawn(move || worker.run(rx));
    if let Err(error) = spawned { eprintln!("J-TerminaL: Sync: {error}"); }
    DRIVE.get()
}

impl Drive {
    pub fn send(&self, command: Command) { if let Ok(tx) = self.tx.lock() { let _ = tx.send(command); } }
    pub fn status(&self) -> Status { self.status.lock().map(|s| s.clone()).unwrap_or_default() }
    pub fn automatic(&self) -> bool { self.moment.lock().is_ok_and(|m| m.automatic()) }
    pub fn cancel_connect(&self) { self.cancel.store(true, Ordering::SeqCst); }
    pub fn set_prefs(&self, moment: Moment, minutes: u32) {
        if let Ok(mut current) = self.moment.lock() { *current = moment; }
        self.send(Command::Prefs(moment, minutes));
    }

    /// Ending: waits at most twenty seconds for a last sync (only when an automatic one is chosen).
    pub fn end(&self) {
        if !self.automatic() { return; }
        let (tx, rx) = mpsc::channel();
        self.send(Command::End(tx));
        let _ = rx.recv_timeout(schedule::END_LIMIT);
    }
}

pub fn hidden() { if let Some(drive) = get() { drive.send(Command::Hidden); } }
pub fn shown() { if let Some(drive) = get() { drive.send(Command::Shown); } }
pub fn end() { if let Some(drive) = get() { drive.end(); } }

struct Worker {
    config: Config,
    moment: Moment,
    minutes: u32,
    status: Arc<Mutex<Status>>,
    cancel: Arc<AtomicBool>,
    changed: Box<dyn Fn(bool) + Send>,
    store: Option<(Store, Watch)>,
    pending: Option<Pending>,
    origin: Instant,
    failures: u32,
    retry_at: Option<Instant>,
    last_run: Option<Instant>,
    first_change: Option<Instant>,
    last_change: Option<Instant>,
    last_remote_check: Option<Instant>,
    /// A sync asked for soon (the start, a new automatic choice, coming back to the window).
    soon: Option<Instant>,
}

impl Worker {
    fn new(config: Config, moment: Moment, minutes: u32, status: Arc<Mutex<Status>>, cancel: Arc<AtomicBool>, changed: Box<dyn Fn(bool) + Send>) -> Self {
        let now = Instant::now();
        Self { config, moment, minutes, status, cancel, changed, store: None, pending: None, origin: now, failures: 0, retry_at: None,
            last_run: None, first_change: None, last_change: None, last_remote_check: None,
            soon: moment.automatic().then(|| now + schedule::START_DELAY) }
    }

    fn update(&self, change: impl FnOnce(&mut Status), arrived: bool) {
        if let Ok(mut status) = self.status.lock() { change(&mut status); }
        (self.changed)(arrived);
    }

    fn refresh(&self) {
        let credentials = self.config.secrets.credentials().unwrap_or_default();
        let key = self.config.secrets.key().ok().flatten().is_some();
        self.update(|s| { s.connected = credentials.connected(); s.client = credentials.client; s.key_stored = key; }, false);
    }

    fn ready(&self) -> bool {
        self.config.vault.is_some() && self.status.lock().is_ok_and(|s| s.connected && s.key_stored && !s.connecting)
    }

    fn run(&mut self, rx: mpsc::Receiver<Command>) {
        self.refresh();
        loop {
            let now = Instant::now();
            let due = self.due();
            // Saving is noticed by looking at the journal every few seconds; otherwise only a due sync wakes the thread.
            let wait = match due { Some(due) => due.saturating_duration_since(now), None => Duration::from_secs(3600) };
            let wait = if self.moment == Moment::Save { wait.min(Duration::from_secs(5)) } else { wait };
            match rx.recv_timeout(wait) {
                Ok(command) => self.handle(command),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if self.moment == Moment::Save { self.look_for_changes(); }
            if self.due().is_some_and(|due| due <= Instant::now()) { self.automatic(); }
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Prefs(moment, minutes) => {
                let newly = moment.automatic() && !self.moment.automatic();
                self.moment = moment;
                self.minutes = minutes.clamp(schedule::MIN_MINUTES, schedule::MAX_MINUTES);
                if moment != Moment::Save { self.store = None; }
                // A newly chosen automatic moment starts with a look at the cloud.
                if newly && self.last_run.is_none() { self.soon = Some(Instant::now() + Duration::from_secs(2)); }
            }
            Command::Sync(mode) => { self.sync(mode, true); }
            Command::Resolve(side) => self.resolve(side),
            Command::Restore => self.restore(),
            Command::Connect { client, secret } => self.connect(&client, &secret),
            Command::Refresh => {
                self.refresh();
                if self.moment.automatic() && self.last_run.is_none() { self.soon = Some(Instant::now() + Duration::from_secs(2)); }
            }
            Command::Hidden => if self.moment == Moment::Close { self.soon = Some(Instant::now()); },
            Command::Shown => {
                if self.moment == Moment::Save && self.last_remote_check.is_none_or(|at| at.elapsed() > Duration::from_secs(120)) {
                    self.soon = Some(Instant::now() + Duration::from_secs(1));
                }
            }
            Command::End(reply) => {
                if self.moment.automatic() && self.pending.is_none() && self.ready() { self.sync(Mode::Merge, false); }
                let _ = reply.send(());
            }
        }
    }

    /// When the next automatic sync runs; None: not before something happens.
    fn due(&self) -> Option<Instant> {
        if self.pending.is_some() || !self.moment.automatic() || !self.ready() { return None; }
        let due = if let Some(soon) = self.soon { soon } else {
            match self.moment {
                Moment::Save => match (self.first_change, self.last_change) {
                    (Some(first), Some(last)) => {
                        let at = |i: Instant| i.duration_since(self.origin);
                        self.origin + schedule::save_due(Instant::now().duration_since(self.origin), at(first), at(last), self.last_run.map(at))
                    }
                    _ => self.last_remote_check.unwrap_or(self.origin) + schedule::REMOTE_POLL,
                },
                Moment::Interval => self.last_run.unwrap_or(self.origin) + Duration::from_secs(u64::from(self.minutes) * 60),
                Moment::Close | Moment::Quit | Moment::Manual => return None,
            }
        };
        Some(self.retry_at.map_or(due, |retry| due.max(retry)))
    }

    fn store(&mut self) -> Result<&mut Store, String> {
        if self.store.is_none() {
            let vault = self.config.vault.as_ref().ok_or("Kein Journal geöffnet.")?;
            let store = Store::open(&vault.join(journal_core::vault::DB)).map_err(|e| e.to_string())?;
            let watch = store.watch().map_err(|e| e.to_string())?;
            self.store = Some((store, watch));
        }
        Ok(&mut self.store.as_mut().expect("opened").0)
    }

    /// Something was written into the journal (here, by the app or another program): a save-triggered sync follows.
    fn look_for_changes(&mut self) {
        if !self.ready() || self.store().is_err() { return; }
        let Some((store, watch)) = self.store.as_mut() else { return };
        if store.external_changes(watch).ok().flatten().is_some() {
            let now = Instant::now();
            self.first_change.get_or_insert(now);
            self.last_change = Some(now);
        }
    }

    fn automatic(&mut self) {
        self.soon = None;
        let changed_since = self.first_change.take();
        self.last_change = None;
        self.last_remote_check = Some(Instant::now());
        if !self.sync(Mode::Merge, false) && self.first_change.is_none() {
            self.first_change = changed_since;
            self.last_change = changed_since;
        }
    }

    fn places(&self) -> Result<Places, String> {
        let vault = self.config.vault.as_ref().ok_or("Kein Journal geöffnet.")?;
        Ok(Places { images: vault.join("board-images"), shared: self.config.secrets.folder().to_path_buf(), journal: vault.clone(), legacy: self.config.state.clone() })
    }

    fn keys(&self) -> Result<crypto::Keys, String> {
        let key = self.config.secrets.key()?.ok_or("Kein Geräteschlüssel: in den Einstellungen eingeben oder auf diesem Gerät merken.")?;
        crypto::Keys::from_text(&key)
    }

    /// One sync; false when it failed.
    fn sync(&mut self, mode: Mode, interactive: bool) -> bool {
        self.update(|s| { s.state = State::Syncing; s.message.clear(); }, false);
        let mut attempt = 1;
        let result = loop {
            let result = (|| {
                let keys = self.keys()?;
                let places = self.places()?;
                let mut drive = cloud::Drive::new(cloud::GOOGLE, cloud::token(&self.config.secrets)?);
                let store = self.store()?;
                engine::exchange(store, &mut drive, &keys, &places, mode, interactive)
            })();
            // Another program (the app) wrote the cloud meanwhile: start over with its version.
            match result {
                Err(message) if schedule::is_cloud_race(&message) && attempt < schedule::RACE_ATTEMPTS => {
                    attempt += 1;
                    std::thread::sleep(schedule::RACE_PAUSE);
                }
                result => break result,
            }
        };
        let ok = result.is_ok();
        let arrived = matches!(result, Ok((Outcome::Synced { arrived: true }, _)));
        match result {
            Ok((outcome, pending)) => {
                self.failures = 0;
                self.retry_at = None;
                let conflicts = pending.as_ref().map(|p| p.merged.conflicts.clone()).unwrap_or_default();
                self.pending = pending;
                self.update(|s| {
                    s.next_retry = None;
                    if outcome == Outcome::Conflict {
                        s.state = State::Conflict;
                        s.conflicts = conflicts;
                        s.notice = (!interactive).then(|| "Synchronisierung: widersprüchliche Änderungen. In den Einstellungen unter Synchronisierung auswählen, welche gelten.".into());
                    } else {
                        s.synced();
                    }
                }, arrived);
            }
            Err(message) => self.failed(message, interactive),
        }
        self.last_run = Some(Instant::now());
        self.settle();
        ok
    }

    fn failed(&mut self, message: String, interactive: bool) {
        if schedule::is_busy(&message) {
            // Soon again, not counted as a failure; started by hand, the user still learns why nothing happened.
            self.retry_at = Some(Instant::now() + schedule::BUSY_RETRY);
            self.update(|s| {
                s.next_retry = None;
                if interactive { s.state = State::Error; s.message = message; } else { s.state = State::Idle; }
            }, false);
            return;
        }
        self.failures += 1;
        let delay = schedule::retry_delay(self.failures, schedule::is_rate_limit(&message));
        self.retry_at = Some(Instant::now() + delay);
        let next = (!interactive).then(|| chrono::Local::now() + chrono::Duration::from_std(delay).unwrap_or_default());
        let notice = (!interactive && self.failures == 3).then(|| format!("Automatische Synchronisierung fehlgeschlagen: {message}"));
        self.update(|s| { s.state = State::Error; s.message = message; s.next_retry = next; if notice.is_some() { s.notice = notice; } }, false);
    }

    /// The connection is kept only while saving is watched; its memory is given back after each sync.
    fn settle(&mut self) {
        if self.moment != Moment::Save { self.store = None; }
        else if let Some((store, _)) = self.store.as_ref() { let _ = store.conn.execute_batch("PRAGMA shrink_memory"); }
    }

    fn resolve(&mut self, side: Side) {
        let Some(pending) = self.pending.take() else { return };
        self.update(|s| s.state = State::Syncing, false);
        let result = (|| {
            let keys = self.keys()?;
            let places = self.places()?;
            let mut drive = cloud::Drive::new(cloud::GOOGLE, cloud::token(&self.config.secrets)?);
            let store = self.store()?;
            engine::resolve(store, &mut drive, &keys, &places, &pending, side)
        })();
        match result {
            Ok(arrived) => self.update(Status::synced, arrived),
            Err(message) => { self.update(|s| s.conflicts.clear(), false); self.failed(message, true); }
        }
        self.last_run = Some(Instant::now());
        self.settle();
    }

    fn restore(&mut self) {
        let result = self.store().and_then(engine::restore);
        match result {
            Ok(()) => self.update(|s| { s.state = State::Idle; s.clear_failure(); }, true),
            Err(message) => self.update(|s| { s.state = State::Error; s.message = message; }, false),
        }
        self.settle();
    }

    fn connect(&mut self, client: &str, secret: &str) {
        self.cancel.store(false, Ordering::SeqCst);
        self.update(|s| { s.connecting = true; s.message.clear(); if s.state == State::Error { s.state = State::Idle; } }, false);
        let result = cloud::connect(&self.config.secrets, client, secret, &self.cancel, |url| crate::open_notepad_link(url.to_owned()));
        if result.is_ok() {
            self.failures = 0;
            self.retry_at = None;
        }
        self.update(|s| {
            s.connecting = false;
            match &result {
                Ok(()) => s.clear_failure(),
                Err(message) => { s.state = State::Error; s.message.clone_from(message); }
            }
        }, false);
        self.refresh();
        if result.is_ok() && self.moment.automatic() { self.soon = Some(Instant::now() + Duration::from_secs(2)); }
    }
}
