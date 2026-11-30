//! One sync, as the app's `src/sync/driveSync.ts`: read this device's data, merge it three ways with the cloud and the
//! last common state (the base), write the cloud only when it differs and apply here only what came from elsewhere.
//! An automatic sync with nothing new on either side costs one request (the cloud file's version).
//!
//! What a sync remembers (the cloud file's version, the database's fingerprint, the base encrypted with the device key)
//! is shared with the app (journal-core `sync_state`, `drive.sync.json` in the app's data folder): a sync by either
//! counts for both, and while one of them syncs the other waits (`sync_state::lock`).
use journal_core::{storage::Store, sync_state::{self, Known}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::PathBuf};
use super::{cloud::{Cloud, Remote}, crypto::Keys, merge::{self, Merged, Side}, snapshot};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Merge, Upload, Download }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Neither this device nor the cloud changed since the last sync.
    Unchanged,
    /// `arrived`: the journal here took changes from elsewhere.
    Synced { arrived: bool },
    /// The same fields changed on both sides: the user chooses (`resolve`).
    Conflict,
}

/// Where a sync reads and writes on this device.
#[derive(Clone, Debug)]
pub struct Places {
    /// The vault's board pictures (`board-images`).
    pub images: PathBuf,
    /// The app's data folder: the sync memory shared with the app and its lock.
    pub shared: PathBuf,
    /// The journal's folder (the vault): the memory belongs to this journal.
    pub journal: PathBuf,
    /// J-TerminaL's own memory of earlier versions (`j-terminal-drive.json`): taken over once when the shared one has
    /// nothing yet, then removed.
    pub legacy: PathBuf,
}

/// A sync waiting for the user's choice.
#[derive(Debug)]
pub struct Pending {
    local: Value,
    remote: Remote,
    pub merged: Merged,
    vault: String,
    /// The base of this merge, and what the memory said about the app's part.
    previous: Option<Value>,
    extras: Option<String>,
}

/// The shared memory, or J-TerminaL's earlier own one.
fn remembered(places: &Places, vault: &str) -> Result<Option<Known>> {
    if let Some(known) = sync_state::read(&places.shared, &places.journal, vault)? { return Ok(Some(known)); }
    #[derive(Deserialize)]
    struct Old { id: Option<String>, etag: Option<String>, base: Option<String> }
    let mut old: BTreeMap<String, Old> = std::fs::read(&places.legacy).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    Ok(old.remove(vault).and_then(|old| old.base.map(|base| Known { id: old.id, etag: old.etag, database: String::new(), extras: None, base })))
}

/// The app's part of a snapshot (its mail accounts and shared preferences) taken from `from`: the app's state as of the
/// last sync (the base), or nothing yet. J-TerminaL cannot apply what arrives for it, so its own side and the base it
/// remembers keep this part as the app last had it: the app then takes the cloud's changes over at its next sync.
fn take_app_part(from: Option<&Value>, into: &mut Value) {
    into["mailAccounts"] = from.and_then(|value| value.get("mailAccounts")).filter(|v| v.is_object()).cloned().unwrap_or(json!({}));
    match from.and_then(|value| value.get("preferences")) {
        Some(preferences) => into["preferences"] = preferences.clone(),
        None => { into.as_object_mut().expect("an object").remove("preferences"); }
    }
}

fn app_part(value: &Value) -> String {
    snapshot::fingerprint(&json!({"mail": value.get("mailAccounts"), "preferences": value.get("preferences")}))
}

fn image_path(places: &Places, id: &str) -> Option<PathBuf> {
    (!id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then(|| places.images.join(format!("{id}.avif")))
}

/// The pictures this device's cards use: all of them, or only those the cloud has not yet.
fn add_images(local: &mut Value, places: &Places, cloud_images: Option<&Value>) {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut images = serde_json::Map::new();
    for id in snapshot::assets(local) {
        if cloud_images.is_some_and(|known| known.get(&id).is_some()) { continue; }
        // A picture missing here is left out: the card keeps its name, another device may still have it.
        if let Some(bytes) = image_path(places, &id).and_then(|path| std::fs::read(path).ok()) {
            images.insert(id, json!(STANDARD.encode(bytes)));
        }
    }
    local["images"] = Value::Object(images);
}

fn save_image(places: &Places, id: &str, data: &str) -> Result<()> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let path = image_path(places, id).ok_or("Ungültiges Pinnwandbild")?;
    if data.len() > 28_000_000 { return Err("Bild ist zu groß".into()); }
    let bytes = STANDARD.decode(data).map_err(|_| "Ungültige Bilddaten")?;
    if bytes.len() < 16 || &bytes[4..8] != b"ftyp" || !bytes[8..32.min(bytes.len())].windows(4).any(|s| s == b"avif" || s == b"avis") {
        return Err("AVIF-Bild erwartet".into());
    }
    std::fs::create_dir_all(&places.images).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn decrypt(keys: &Keys, data: &str) -> Result<Value> { snapshot::upgrade(&keys.decrypt(data)?) }

/// One exchange with the cloud. `interactive`: started by the user, always a full exchange. Fails with
/// `sync_state::BUSY` while the app syncs.
pub fn exchange(store: &mut Store, cloud: &mut dyn Cloud, keys: &Keys, places: &Places, mode: Mode, interactive: bool) -> Result<(Outcome, Option<Pending>)> {
    let vault = keys.vault.clone();
    let _lock = sync_state::lock(&places.shared)?;
    let known = remembered(places, &vault)?;
    let raw = store.sync_snapshot()?;
    // Nothing new here and the cloud unchanged since: no download, no upload (one request).
    if let Some(known) = known.as_ref().filter(|known| !interactive && mode == Mode::Merge && known.id.is_some()) {
        if known.database == sync_state::database_fingerprint(&raw) {
            let probe = cloud.probe(&vault, known.id.as_deref())?;
            if probe.id == known.id && probe.etag.is_some() && probe.etag == known.etag { return Ok((Outcome::Unchanged, None)); }
        }
    }
    let mut local = snapshot::upgrade(&raw)?;
    drop(raw);
    let remote = cloud.read(&vault)?;
    let cloud_value = remote.data.as_deref().map(|data| decrypt(keys, data)).transpose()?;
    let (previous, extras) = known.map_or((None, None), |known| (Some(known.base), known.extras));
    if mode == Mode::Download && remote.data.is_none() { return Err("Kein Cloud-Stand vorhanden.".into()); }
    if mode == Mode::Merge && previous.is_some() && remote.data.is_none() {
        return Err("Die bisherige Cloud-Datei fehlt. Zum Schutz vor Datenverlust wurde nichts gelöscht.".into());
    }
    let base = previous.as_deref().map(|data| decrypt(keys, data)).transpose()?;
    // Merging, the app's part counts as unchanged here, so the cloud's changes to it stay; replacing the cloud keeps the
    // cloud's.
    take_app_part(if mode == Mode::Upload { cloud_value.as_ref().or(base.as_ref()) } else { base.as_ref() }, &mut local);
    add_images(&mut local, places, if mode == Mode::Upload { None } else { cloud_value.as_ref().map(|value| &value["images"]) });
    let merged = match mode {
        Mode::Merge => merge::merge_three_way(Some(base.as_ref().unwrap_or(&snapshot::empty())), Some(&local), Some(cloud_value.as_ref().unwrap_or(&snapshot::empty()))),
        Mode::Upload => Merged { value: Some(local.clone()), conflicts: Vec::new() },
        Mode::Download => Merged { value: cloud_value.clone(), conflicts: Vec::new() },
    };
    let pending = Pending { local, remote, merged, vault, previous: base, extras };
    if !pending.merged.conflicts.is_empty() { return Ok((Outcome::Conflict, Some(pending))); }
    let value = pending.merged.value.clone();
    let arrived = finish(store, cloud, keys, places, &pending, value, mode, cloud_value.as_ref())?;
    Ok((Outcome::Synced { arrived }, None))
}

/// Conflicts resolved: every conflicting field takes this device's or the cloud's value. Fails (and the user syncs
/// again) when the journal or the cloud changed meanwhile.
pub fn resolve(store: &mut Store, cloud: &mut dyn Cloud, keys: &Keys, places: &Places, pending: &Pending, side: Side) -> Result<bool> {
    if pending.vault != keys.vault { return Err("Der Geräteschlüssel wurde geändert. Bitte erneut synchronisieren.".into()); }
    let _lock = sync_state::lock(&places.shared)?;
    let value = merge::resolve(&pending.merged, side)?;
    let cloud_value = pending.remote.data.as_deref().map(|data| decrypt(keys, data)).transpose()?;
    finish(store, cloud, keys, places, pending, Some(value), Mode::Merge, cloud_value.as_ref())
}

/// Writes the merged state where it differs: the cloud, this device's database and pictures; then remembers it. True
/// when the journal here changed.
#[allow(clippy::too_many_arguments)]
fn finish(store: &mut Store, cloud: &mut dyn Cloud, keys: &Keys, places: &Places, job: &Pending, value: Option<Value>, mode: Mode, cloud_value: Option<&Value>) -> Result<bool> {
    let snapshot = snapshot::upgrade(&value.filter(Value::is_object).ok_or("Ungültiger Abgleich.")?)?;
    let (local_db, next_db) = (snapshot::database(&job.local)?, snapshot::database(&snapshot)?);
    let database = sync_state::database_fingerprint(&next_db);
    let same_db = sync_state::database_fingerprint(&local_db) == database;
    // Checked before anything is written: an invalid state never reaches the cloud.
    if !same_db { store.sync_import(local_db.clone(), next_db.clone(), false)?; }
    if let Some(images) = snapshot["images"].as_object() {
        for (id, data) in images {
            let data = data.as_str().ok_or("Ungültiges Pinnwandbild")?;
            let exists = image_path(places, id).is_some_and(|path| path.is_file());
            if !exists || mode == Mode::Download { save_image(places, id, data)?; }
        }
    }
    let mut written = (job.remote.id.clone(), job.remote.etag.clone());
    // The cloud is written only when it would change (pictures compared by name: they only ever grow).
    let cloud_changes = cloud_value.is_none_or(|cloud| snapshot::fingerprint(&snapshot::without_image_data(&snapshot)) != snapshot::fingerprint(&snapshot::without_image_data(cloud)));
    if mode != Mode::Download && cloud_changes {
        let result = cloud.write(&job.vault, job.remote.id.as_deref(), job.remote.etag.as_deref(), keys.encrypt(&snapshot)?)?;
        written = (result.id, result.etag);
    }
    let arrives = mode != Mode::Upload && !same_db;
    if arrives { store.sync_apply(local_db, next_db)?; }
    // The base keeps the app's part as the app last had it; when the cloud's differs, the app has something to take over
    // and must not skip its next sync (`extras` unknown).
    let mut base = snapshot;
    base["images"] = json!({});
    let arrived_for_app = app_part(&base);
    take_app_part(job.previous.as_ref(), &mut base);
    let extras = if app_part(&base) == arrived_for_app { job.extras.clone() } else { None };
    let known = Known { id: written.0, etag: written.1, database, extras, base: keys.encrypt(&base)? };
    sync_state::write(&places.shared, &places.journal, &job.vault, Some(known))?;
    let _ = std::fs::remove_file(&places.legacy);
    Ok(arrives)
}

/// Puts back the journal as it was before the last sync changed it (`sync-local-backup`, as the app's `drive_restore`).
pub fn restore(store: &mut Store) -> Result<()> {
    let backup: String = store.conn.query_row("SELECT value FROM settings WHERE key='sync-local-backup'", [], |row| row.get(0))
        .map_err(|_| "Noch kein lokaler Sync-Sicherungsstand vorhanden")?;
    let expected = store.sync_snapshot()?;
    let snapshot: Value = serde_json::from_str(&backup).map_err(|e| e.to_string())?;
    store.sync_apply(expected, snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::crypto::generate_device_key;

    /// The cloud file in memory; each write is a new version.
    #[derive(Default)]
    struct Memory { file: Option<(String, u32, String)>, reads: u32, probes: u32, writes: u32 }
    impl Cloud for Memory {
        fn probe(&mut self, _: &str, _: Option<&str>) -> Result<Remote> {
            self.probes += 1;
            Ok(self.file.as_ref().map_or_else(Remote::default, |(id, version, _)| Remote { id: Some(id.clone()), etag: Some(format!("\"{version}\"")), data: None }))
        }
        fn read(&mut self, _: &str) -> Result<Remote> {
            self.reads += 1;
            Ok(self.file.as_ref().map_or_else(Remote::default, |(id, version, data)| Remote { id: Some(id.clone()), etag: Some(format!("\"{version}\"")), data: Some(data.clone()) }))
        }
        fn write(&mut self, _: &str, id: Option<&str>, etag: Option<&str>, data: String) -> Result<Remote> {
            self.writes += 1;
            let version = match (&self.file, id) {
                (Some((known, version, _)), Some(id)) if known == id => {
                    if etag != Some(format!("\"{version}\"").as_str()) { return Err("Der Cloud-Stand hat sich geändert. Bitte erneut synchronisieren.".into()); }
                    version + 1
                }
                (None, None) => 1,
                _ => return Err("unexpected".into()),
            };
            self.file = Some(("file".into(), version, data));
            Ok(Remote { id: Some("file".into()), etag: Some(format!("\"{version}\"")), data: None })
        }
    }

    struct Device { store: Store, places: Places, folder: PathBuf }
    impl Device {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("j-terminal-drive-{name}-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&folder).unwrap();
            let store = Store::open(&folder.join("journal.sqlite3")).unwrap();
            let places = Places { images: folder.join("board-images"), shared: folder.join("app-data"), journal: folder.clone(), legacy: folder.join("j-terminal-drive.json") };
            Self { store, places, folder }
        }
        /// A second program on this device (the app): the same journal and the same memory, its own connection.
        fn beside(&self) -> Program { Program { store: Store::open(&self.folder.join("journal.sqlite3")).unwrap(), places: self.places.clone() } }
        fn known(&self, keys: &Keys) -> Known { sync_state::read(&self.places.shared, &self.places.journal, &keys.vault).unwrap().unwrap() }
        fn sync(&mut self, cloud: &mut Memory, keys: &Keys, mode: Mode, interactive: bool) -> (Outcome, Option<Pending>) {
            exchange(&mut self.store, cloud, keys, &self.places, mode, interactive).unwrap()
        }
        fn title(&self, date: &str) -> String { self.store.load(date).unwrap().title }
        fn set_title(&self, date: &str, title: &str) {
            self.store.conn.execute("INSERT INTO days(date,title,body,revision) VALUES(?1,?2,'',1) ON CONFLICT(date) DO UPDATE SET title=excluded.title", [date, title]).unwrap();
        }
        fn set_body(&self, date: &str, body: &str) { self.store.conn.execute("UPDATE days SET body=?2 WHERE date=?1", [date, body]).unwrap(); }
    }
    impl Drop for Device { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.folder); } }
    struct Program { store: Store, places: Places }
    impl Program {
        fn sync(&mut self, cloud: &mut Memory, keys: &Keys, interactive: bool) -> Result<(Outcome, Option<Pending>)> {
            exchange(&mut self.store, cloud, keys, &self.places, Mode::Merge, interactive)
        }
    }

    fn keys() -> Keys { Keys::from_text(&generate_device_key().unwrap()).unwrap() }

    #[test]
    fn two_devices_exchange_and_merge_independent_changes() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        a.set_title("2026-11-02", "Von A");
        assert_eq!(a.sync(&mut cloud, &keys, Mode::Merge, true).0, Outcome::Synced { arrived: false });
        assert_eq!(cloud.writes, 1);
        assert_eq!(b.sync(&mut cloud, &keys, Mode::Merge, true).0, Outcome::Synced { arrived: true });
        assert_eq!(b.title("2026-11-02"), "Von A");
        assert_eq!(cloud.writes, 1, "Nothing new from B: the cloud stays as it is.");
        // Different fields of the same day on each device.
        a.set_title("2026-11-02", "Titel von A");
        b.set_body("2026-11-02", "Text von B");
        a.sync(&mut cloud, &keys, Mode::Merge, false);
        b.sync(&mut cloud, &keys, Mode::Merge, false);
        a.sync(&mut cloud, &keys, Mode::Merge, false);
        for device in [&a, &b] {
            let day = device.store.load("2026-11-02").unwrap();
            assert_eq!((day.title.as_str(), day.body.as_str()), ("Titel von A", "Text von B"));
        }
        // The app's encrypted file holds what the app expects.
        let stored = keys.decrypt(&cloud.file.as_ref().unwrap().2).unwrap();
        assert_eq!(stored["schema"], 13);
        assert_eq!(stored["tables"]["days"]["2026-11-02"]["body"], "Text von B");
    }

    #[test]
    fn nothing_new_costs_one_probe_and_the_cloud_changing_costs_a_read() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        a.set_title("2026-11-03", "A");
        a.sync(&mut cloud, &keys, Mode::Merge, false);
        let reads = cloud.reads;
        assert_eq!(a.sync(&mut cloud, &keys, Mode::Merge, false).0, Outcome::Unchanged);
        assert_eq!((cloud.reads, cloud.probes), (reads, 1));
        // Started by the user: always the whole exchange.
        assert_eq!(a.sync(&mut cloud, &keys, Mode::Merge, true).0, Outcome::Synced { arrived: false });
        b.set_title("2026-11-04", "B");
        b.sync(&mut cloud, &keys, Mode::Merge, false);
        assert_eq!(a.sync(&mut cloud, &keys, Mode::Merge, false).0, Outcome::Synced { arrived: true });
        assert_eq!(a.title("2026-11-04"), "B");
    }

    #[test]
    fn the_same_field_on_both_sides_waits_for_a_choice() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        a.set_title("2026-11-05", "Anfang");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        b.sync(&mut cloud, &keys, Mode::Merge, true);
        a.set_title("2026-11-05", "A sagt");
        b.set_title("2026-11-05", "B sagt");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        let (outcome, pending) = b.sync(&mut cloud, &keys, Mode::Merge, true);
        assert_eq!(outcome, Outcome::Conflict);
        let pending = pending.unwrap();
        assert_eq!(pending.merged.conflicts[0].path, "/tables/days/2026-11-05/title");
        assert_eq!(b.title("2026-11-05"), "B sagt", "Nothing is applied before the choice.");
        let writes = cloud.writes;
        assert!(!resolve(&mut b.store, &mut cloud, &keys, &b.places, &pending, Side::Local).unwrap());
        assert_eq!(cloud.writes, writes + 1);
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        assert_eq!(a.title("2026-11-05"), "B sagt");
        // A second conflict, resolved the other way: the cloud's value arrives here.
        a.set_title("2026-11-05", "A wieder");
        b.set_title("2026-11-05", "B wieder");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        let (_, pending) = b.sync(&mut cloud, &keys, Mode::Merge, true);
        assert!(resolve(&mut b.store, &mut cloud, &keys, &b.places, &pending.unwrap(), Side::Remote).unwrap());
        assert_eq!(b.title("2026-11-05"), "A wieder");
    }

    #[test]
    fn mail_accounts_and_app_preferences_pass_through_untouched() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let mut app_state = snapshot::empty();
        app_state["mailAccounts"] = json!({"m": {"id": "m", "label": "Arbeit"}});
        app_state["preferences"] = json!({"theme": "dark"});
        cloud.write("v", None, None, keys.encrypt(&app_state).unwrap()).unwrap();
        let mut a = Device::new("a");
        a.set_title("2026-11-06", "Hier");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        let stored = keys.decrypt(&cloud.file.as_ref().unwrap().2).unwrap();
        assert_eq!(stored["mailAccounts"]["m"]["label"], "Arbeit");
        assert_eq!(stored["preferences"]["theme"], "dark");
        assert_eq!(stored["tables"]["days"]["2026-11-06"]["title"], "Hier");
        // J-TerminaL could not take them over for the app: the remembered base does not claim it, and the app may not
        // skip its next sync.
        let known = a.known(&keys);
        let base = keys.decrypt(&known.base).unwrap();
        assert_eq!((base["mailAccounts"].clone(), base.get("preferences")), (json!({}), None));
        assert_eq!(base["tables"]["days"]["2026-11-06"]["title"], "Hier");
        assert_eq!(known.extras, None);
        // Replacing the cloud by this device keeps them too.
        a.sync(&mut cloud, &keys, Mode::Upload, true);
        assert_eq!(keys.decrypt(&cloud.file.as_ref().unwrap().2).unwrap()["preferences"]["theme"], "dark");
    }

    #[test]
    fn the_apps_part_arriving_later_is_left_for_the_app() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let mut a = Device::new("a");
        // The app synced here last: its theme then was light, and nothing of it is waiting.
        let mut app_state = snapshot::empty();
        app_state["preferences"] = json!({"theme": "light"});
        cloud.write("v", None, None, keys.encrypt(&app_state).unwrap()).unwrap();
        let mut app_base = snapshot::database(&app_state).unwrap();
        app_base["schema"] = json!(13);
        app_base["preferences"] = json!({"theme": "light"});
        app_base["mailAccounts"] = json!({});
        let remote = cloud.read("v").unwrap();
        let known = Known { id: remote.id, etag: remote.etag, database: a.store.sync_fingerprint().unwrap(), extras: Some("app".into()), base: keys.encrypt(&app_base).unwrap() };
        sync_state::write(&a.places.shared, &a.places.journal, &keys.vault, Some(known)).unwrap();
        // Another device made it dark.
        app_state["preferences"] = json!({"theme": "dark"});
        let version = cloud.file.as_ref().unwrap().1;
        cloud.write("v", Some("file"), Some(&format!("\"{version}\"")), keys.encrypt(&app_state).unwrap()).unwrap();
        a.set_title("2026-11-11", "Hier");
        a.sync(&mut cloud, &keys, Mode::Merge, false);
        assert_eq!(keys.decrypt(&cloud.file.as_ref().unwrap().2).unwrap()["preferences"]["theme"], "dark", "Never turned back.");
        let known = a.known(&keys);
        assert_eq!(keys.decrypt(&known.base).unwrap()["preferences"]["theme"], "light", "The app has not taken it over yet.");
        assert_eq!(known.extras, None);
        // Nothing new for the app: what it knew stays.
        let mut known = a.known(&keys);
        known.base = keys.encrypt(&{ let mut b = keys.decrypt(&known.base).unwrap(); b["preferences"] = json!({"theme": "dark"}); b }).unwrap();
        known.extras = Some("app".into());
        sync_state::write(&a.places.shared, &a.places.journal, &keys.vault, Some(known)).unwrap();
        a.set_title("2026-11-11", "Wieder");
        a.sync(&mut cloud, &keys, Mode::Merge, false);
        assert_eq!(a.known(&keys).extras.as_deref(), Some("app"));
    }

    #[test]
    fn the_app_and_j_terminal_share_one_memory() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        let mut app = a.beside();
        a.set_title("2026-11-12", "Anfang");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        b.sync(&mut cloud, &keys, Mode::Merge, true);
        // What J-TerminaL synced counts for the app: nothing new, one version check.
        let (reads, probes) = (cloud.reads, cloud.probes);
        assert_eq!(app.sync(&mut cloud, &keys, false).unwrap().0, Outcome::Unchanged);
        assert_eq!((cloud.reads, cloud.probes), (reads, probes + 1));
        // Another device changes the title; the app takes it over; then it is changed here again. With one memory
        // that is a change of this device only, not a conflict.
        b.set_title("2026-11-12", "Von B");
        b.sync(&mut cloud, &keys, Mode::Merge, true);
        assert_eq!(app.sync(&mut cloud, &keys, true).unwrap().0, Outcome::Synced { arrived: true });
        a.set_title("2026-11-12", "Hier wieder");
        assert_eq!(a.sync(&mut cloud, &keys, Mode::Merge, false).0, Outcome::Synced { arrived: false });
        assert_eq!(keys.decrypt(&cloud.file.as_ref().unwrap().2).unwrap()["tables"]["days"]["2026-11-12"]["title"], "Hier wieder");
        // While one of them syncs, the other waits.
        let lock = sync_state::lock(&a.places.shared).unwrap();
        assert_eq!(app.sync(&mut cloud, &keys, true).unwrap_err(), sync_state::BUSY);
        assert!(super::super::schedule::is_busy(sync_state::BUSY));
        drop(lock);
        assert!(app.sync(&mut cloud, &keys, true).is_ok());
    }

    #[test]
    fn j_terminals_earlier_memory_is_taken_over_once() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        a.set_title("2026-11-13", "Anfang");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        // As an earlier J-TerminaL left it: its own file, no shared memory.
        let known = a.known(&keys);
        std::fs::write(&a.places.legacy, json!({ keys.vault.clone(): {"id": known.id, "etag": known.etag, "fingerprint": "x", "base": known.base} }).to_string()).unwrap();
        sync_state::write(&a.places.shared, &a.places.journal, &keys.vault, None).unwrap();
        b.sync(&mut cloud, &keys, Mode::Merge, true);
        b.set_title("2026-11-13", "Von B");
        b.sync(&mut cloud, &keys, Mode::Merge, true);
        a.set_title("2026-11-14", "Hier");
        assert_eq!(a.sync(&mut cloud, &keys, Mode::Merge, true).0, Outcome::Synced { arrived: true }, "Its base: no conflicts.");
        assert_eq!(a.title("2026-11-13"), "Von B");
        assert!(!a.places.legacy.exists());
        assert!(sync_state::read(&a.places.shared, &a.places.journal, &keys.vault).unwrap().is_some());
    }

    #[test]
    fn replacing_either_side_and_restoring_the_backup() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        let mut c = Device::new("c");
        assert!(exchange(&mut c.store, &mut cloud, &keys, &c.places, Mode::Download, true).unwrap_err().contains("Kein Cloud-Stand"));
        a.set_title("2026-11-07", "A");
        b.set_title("2026-11-08", "B");
        a.sync(&mut cloud, &keys, Mode::Upload, true);
        b.sync(&mut cloud, &keys, Mode::Download, true);
        assert_eq!(b.title("2026-11-07"), "A");
        assert_eq!(b.title("2026-11-08"), "", "Replaced, not merged.");
        restore(&mut b.store).unwrap();
        assert_eq!(b.title("2026-11-08"), "B");
        assert_eq!(b.title("2026-11-07"), "");
    }

    #[test]
    fn a_missing_cloud_file_after_a_sync_is_not_taken_for_an_empty_one() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let mut a = Device::new("a");
        a.set_title("2026-11-09", "A");
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        cloud.file = None;
        assert!(exchange(&mut a.store, &mut cloud, &keys, &a.places, Mode::Merge, true).unwrap_err().contains("Cloud-Datei fehlt"));
        assert_eq!(a.title("2026-11-09"), "A");
    }

    #[test]
    fn board_pictures_travel_with_their_cards() {
        let (keys, mut cloud) = (keys(), Memory::default());
        let (mut a, mut b) = (Device::new("a"), Device::new("b"));
        let id = uuid::Uuid::new_v4().to_string();
        let mut avif = vec![0, 0, 0, 24];
        avif.extend_from_slice(b"ftypavif");
        avif.extend_from_slice(&[7; 40]);
        std::fs::create_dir_all(&a.places.images).unwrap();
        std::fs::write(a.places.images.join(format!("{id}.avif")), &avif).unwrap();
        let card = json!({"id": id, "kind": "image", "asset": id, "dates": ["2026-11-10"]});
        a.store.conn.execute("INSERT INTO settings(key,value) VALUES(?1,?2)", [format!("board:card:{id}"), card.to_string()]).unwrap();
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        assert!(keys.decrypt(&cloud.file.as_ref().unwrap().2).unwrap()["images"].get(&id).is_some());
        b.sync(&mut cloud, &keys, Mode::Merge, true);
        assert_eq!(std::fs::read(b.places.images.join(format!("{id}.avif"))).unwrap(), avif);
        // Known to the cloud: not uploaded again.
        let writes = cloud.writes;
        a.sync(&mut cloud, &keys, Mode::Merge, true);
        assert_eq!(cloud.writes, writes);
    }
}
