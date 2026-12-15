use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, mpsc, Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use journal_core::{
    mail_review::DATABASE,
    mail_service::{self as service, ml, recognize, Account, MailState, Result},
};
use slint::ComponentHandle;

use crate::texts::{mail as copy, settings::tr};
use crate::{with_app, App};

const INTERVAL: Duration = Duration::from_secs(300);
const PROTOCOLS: [&str; 4] = ["imap", "pop3", "gmail", "microsoft"];
const SECURITY: [&str; 3] = ["tls", "starttls", "bridge"];

enum Request {
    Poll(Option<String>),
    Save {
        account: Account,
        password: String,
        secret: String,
    },
    Model,
}

struct Worker {
    vault: PathBuf,
    model_dir: PathBuf,
    mail: Mutex<Option<Arc<MailState>>>,
    model: Arc<ml::MlState>,
    command: mpsc::SyncSender<Request>,
}

static MAIL: OnceLock<Arc<Worker>> = OnceLock::new();

pub fn start(vault: PathBuf, model_dir: PathBuf) {
    let (command, receive) = mpsc::sync_channel(2);
    let worker = Arc::new(Worker {
        vault,
        model_dir,
        mail: Mutex::new(None),
        model: Arc::default(),
        command,
    });
    if MAIL.set(worker.clone()).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let mut next = Instant::now() + Duration::from_secs(10);
        loop {
            let wait = next
                .saturating_duration_since(Instant::now())
                .min(Duration::from_secs(15));
            match receive.recv_timeout(wait) {
                Ok(request) => {
                    let result = worker.run(request);
                    let _ = slint::invoke_from_event_loop(move || {
                        with_app(|app| app.mail_finished(result, true))
                    });
                    next = Instant::now() + INTERVAL;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() >= next => {
                    let result = worker.load(false).and_then(|state| match state {
                        Some(state) => worker.poll(&state, None),
                        None => Ok(None),
                    });
                    let _ = slint::invoke_from_event_loop(move || {
                        with_app(|app| app.mail_finished(result, false))
                    });
                    next = Instant::now() + INTERVAL;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            ml::release_idle(&worker.model, Duration::from_secs(60));
        }
    });
}

impl Worker {
    fn load(&self, create: bool) -> Result<Option<Arc<MailState>>> {
        let mut state = self.mail.lock().map_err(service::err)?;
        let path = self.vault.join(DATABASE);
        if state.is_none() && (create || path.try_exists().map_err(service::err)?) {
            let opened = Arc::new(MailState::open(&path)?);
            ml::resume(&self.model, &opened, &self.model_dir)?;
            *state = Some(opened);
        }
        Ok(state.clone())
    }

    fn poll(&self, mail: &Arc<MailState>, selected: Option<&str>) -> Result<Option<String>> {
        let mut failure = None;
        for account in mail
            .accounts()?
            .into_iter()
            .filter(|account| selected.map_or(account.enabled, |id| id == account.id))
        {
            if let Err(error) = service::sync_one(mail, account) {
                failure.get_or_insert(error);
            }
        }
        let extracted = recognize::process(&self.vault, mail, &self.model, &self.model_dir);
        if let Some(error) = failure {
            return Err(error);
        }
        extracted.map(|_| None)
    }

    fn run(&self, request: Request) -> Result<Option<String>> {
        let mail = self.load(true)?.ok_or("Mail-Speicher fehlt")?;
        match request {
            Request::Poll(selected) => self.poll(&mail, selected.as_deref()),
            Request::Save {
                account,
                password,
                secret,
            } => {
                let protocols = matches!(account.protocol.as_str(), "gmail" | "microsoft");
                let previous = mail
                    .accounts()?
                    .into_iter()
                    .find(|saved| saved.id == account.id);
                let authorize = protocols
                    && previous.is_some_and(|saved| {
                        saved.email != account.email
                            || saved.client_id != account.client_id
                            || saved.tenant != account.tenant
                            || saved.protocol != account.protocol
                    });
                let saved = service::save(&mail, account, Some(password), Some(secret), authorize)?;
                // Saving a connection is complete even if the first poll needs the optional model.
                let _ = self.poll(&mail, None);
                Ok(Some(saved.id))
            }
            Request::Model => {
                let current = ml::status(&self.model, &mail, &self.model_dir)?;
                if current.installed {
                    ml::configure(&self.model, &mail, &self.model_dir, !current.enabled)?;
                } else {
                    ml::install_model(&self.model, &mail, &self.model_dir, None, || {})?;
                }
                if !current.enabled {
                    self.poll(&mail, None)
                } else {
                    Ok(None)
                }
            }
        }
    }
}

pub fn model_dir(profile: Option<&Path>, vault: &Path) -> PathBuf {
    if let Some(profile) = profile {
        return profile.join("mail-ml");
    }
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(
            || vault.to_owned(),
            |path| PathBuf::from(path).join("de.journal.local"),
        )
        .join("mail-ml")
}

/// What the settings' email page shows: the saved accounts, the one chosen (0: a new one) and its fields as being
/// edited, not saved until "Connect and save".
#[derive(Default)]
pub struct Ui {
    names: Vec<String>,
    ids: Vec<String>,
    index: usize,
    pub draft: Draft,
    pub status: String,
    busy: bool,
    /// 0 no model, 1 installed, 2 on.
    model: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub email: String, pub label: String, pub protocol: usize, pub host: String, pub port: String,
    pub security: usize, pub username: String, pub folder: String, pub days: String, pub password: String,
    pub client: String, pub secret: String, pub tenant: String, pub senders: String, pub filter: String,
    pub enabled: bool, pub automatic: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Draft {
            email: String::new(), label: String::new(), protocol: 0, host: String::new(), port: "993".into(),
            security: 0, username: String::new(), folder: "INBOX".into(), days: "14".into(), password: String::new(),
            client: String::new(), secret: String::new(), tenant: "common".into(), senders: String::new(), filter: String::new(),
            enabled: true, automatic: false,
        }
    }
}

const PROTOCOL_NAMES: [&str; 4] = ["IMAP", "POP3", "Gmail", "Microsoft 365"];
const SECURITY_NAMES: [&str; 3] = ["SSL/TLS", "STARTTLS", "Proton Bridge"];

/// The rows of the settings' email page. `query` (folded): only those with every word, when searching all pages.
pub fn settings_rows(ui: &Ui, language: crate::texts::Language, query: &str) -> Vec<crate::SettingsRow> {
    use crate::{RowControl, SettingsRow};
    let t = |text: crate::texts::settings::Text| tr(text, language);
    let page = t(crate::settings::Page::Mail.copy().0);
    let mut rows: Vec<SettingsRow> = Vec::new();
    let mut heading = String::new();
    let mut push = |rows: &mut Vec<SettingsRow>, group: &str, mut row: SettingsRow| {
        let searching = !query.is_empty();
        let choices = slint::Model::iter(&row.choices).map(|choice| choice.to_string()).collect::<Vec<_>>().join(" ");
        if searching && !crate::settings::matches(query, &format!("{page} {group} {} {} {choices}", row.action, row.detail)) { return; }
        let first = heading != group || rows.is_empty();
        if first { group.clone_into(&mut heading); }
        row.starts_group = first;
        // Searching all pages, a group also names its page ("E-Mail · Konten"), as the other pages' do.
        row.heading = if first { crate::settings::found_heading(searching, page, group) } else { "".into() };
        rows.push(row);
    };
    let row = |id: &str, control: RowControl, action: &str, detail: &str, value: &str| SettingsRow {
        id: id.into(), control, action: action.into(), detail: detail.into(), value: value.into(), ..Default::default()
    };
    let text = |id: &str, action: &str, value: &str| row(id, RowControl::Text, action, "", value);
    let secret = |id: &str, action: &str, value: &str| SettingsRow {
        secret: true, ..row(id, RowControl::Text, action, "", if value.is_empty() { "" } else { "••••••••" })
    };
    // A few short choices side by side, more or longer ones as a list (as on the other pages).
    let choice = |id: &str, action: &str, choices: Vec<String>, index: usize| {
        let control = crate::settings::choice_control(&choices.iter().map(String::as_str).collect::<Vec<_>>());
        SettingsRow {
            index: index as i32, value: choices.get(index).cloned().unwrap_or_default().into(),
            choices: crate::strings(choices), ..row(id, control, action, "", "")
        }
    };
    let toggle = |id: &str, action: &str, on: bool| SettingsRow { index: i32::from(on), ..row(id, RowControl::Toggle, action, "", "") };
    let d = &ui.draft;

    let group = t(copy::ACCOUNTS);
    let names: Vec<String> = std::iter::once(t(copy::ADD_ACCOUNT).to_owned()).chain(ui.names.iter().cloned()).collect();
    push(&mut rows, group, SettingsRow { detail: t(copy::ACCOUNTS_DETAIL).into(), ..choice("mail:account", t(copy::ACCOUNT), names, ui.index) });
    push(&mut rows, group, choice("mail:protocol", t(copy::PROTOCOL), PROTOCOL_NAMES.map(String::from).to_vec(), d.protocol));
    push(&mut rows, group, text("mail:email", t(copy::EMAIL), &d.email));
    push(&mut rows, group, text("mail:label", t(copy::NAME), &d.label));
    if d.protocol < 2 {
        push(&mut rows, group, text("mail:host", t(copy::HOST), &d.host));
        push(&mut rows, group, text("mail:port", t(copy::PORT), &d.port));
        push(&mut rows, group, choice("mail:security", t(copy::SECURITY), SECURITY_NAMES.map(String::from).to_vec(), d.security));
        push(&mut rows, group, text("mail:username", t(copy::USERNAME), &d.username));
        push(&mut rows, group, secret("mail:password", t(copy::PASSWORD), &d.password));
        if d.protocol == 0 { push(&mut rows, group, text("mail:folder", t(copy::FOLDER), &d.folder)); }
    } else {
        push(&mut rows, group, text("mail:client", t(copy::CLIENT), &d.client));
        if d.protocol == 2 { push(&mut rows, group, secret("mail:secret", t(copy::SECRET), &d.secret)); }
        if d.protocol == 3 { push(&mut rows, group, text("mail:tenant", t(copy::TENANT), &d.tenant)); }
    }
    push(&mut rows, group, text("mail:days", t(copy::DAYS), &d.days));
    push(&mut rows, group, text("mail:senders", t(copy::SENDERS), &d.senders));
    push(&mut rows, group, text("mail:filter", t(copy::FILTER), &d.filter));
    push(&mut rows, group, toggle("mail:enabled", t(copy::ENABLED), d.enabled));
    push(&mut rows, group, toggle("mail:automatic", t(copy::AUTOMATIC), d.automatic));
    if ui.busy {
        push(&mut rows, group, row("mail:cancel", RowControl::Action, t(copy::CANCEL), &ui.status, ""));
    } else {
        push(&mut rows, group, row("mail:save", RowControl::Action, t(copy::CONNECT), &ui.status, ""));
    }

    let group = t(copy::FETCH_HEADING);
    push(&mut rows, group, row("mail:poll", RowControl::Action, t(copy::POLL), t(copy::POLL_DETAIL), ""));
    let model = match ui.model { 2 => copy::DISABLE_MODEL, 1 => copy::ENABLE_MODEL, _ => copy::INSTALL_MODEL };
    let state = match ui.model { 2 => copy::MODEL_ON, 1 => copy::MODEL_OFF, _ => copy::MODEL_MISSING };
    push(&mut rows, group, row("mail:model", RowControl::Action, t(model), t(copy::MODEL_DETAIL), t(state)));
    rows
}

impl App {
    /// The accounts as saved, for the settings' email page; `prefer`: the account to choose (one just saved), else
    /// the chosen one stays. Its fields are read anew.
    pub(super) fn refresh_mail_accounts(&mut self, prefer: Option<String>) {
        let Some(worker) = MAIL.get() else {
            self.mail_ui.status = tr(copy::UNAVAILABLE, self.state.language).to_owned();
            return;
        };
        let result = (|| {
            let Some(mail) = worker.load(false)? else { return Ok((Vec::new(), 0)) };
            let status = ml::status(&worker.model, &mail, &worker.model_dir)?;
            Ok::<_, String>((mail.accounts()?, if status.enabled && status.installed { 2 } else { i32::from(status.installed) }))
        })();
        match result {
            Ok((accounts, model)) => {
                let ui = &mut self.mail_ui;
                let chosen = ui.index.checked_sub(1).and_then(|index| ui.ids.get(index).cloned());
                let want = prefer.or(chosen);
                let select = want.and_then(|id| accounts.iter().position(|account| account.id == id));
                ui.names = accounts.iter().map(|account| account.label.clone()).collect();
                ui.ids = accounts.iter().map(|account| account.id.clone()).collect();
                ui.index = select.map_or(0, |index| index + 1);
                ui.draft = draft_of(select.and_then(|index| accounts.get(index)));
                ui.model = model;
            }
            Err(error) => self.mail_ui.status = error,
        }
    }

    fn redraw_mail_settings(&self) {
        if let Some(window) = &self.settings { self.draw_settings_rows(window); }
    }

    /// Enter on an action or a switch of the email page.
    pub(super) fn mail_action(&mut self, id: &str) -> String {
        match id {
            "mail:enabled" => self.mail_ui.draft.enabled = !self.mail_ui.draft.enabled,
            "mail:automatic" => self.mail_ui.draft.automatic = !self.mail_ui.draft.automatic,
            "mail:save" => self.save_mail_account(),
            "mail:cancel" => self.cancel_mail_login(),
            "mail:poll" => self.poll_mail(),
            "mail:model" => self.request_mail(Request::Model),
            _ => {}
        }
        self.redraw_mail_settings();
        String::new()
    }

    /// A choice of the email page.
    pub(super) fn mail_choice(&mut self, id: &str, index: i32) -> String {
        let index = usize::try_from(index).unwrap_or_default();
        match id {
            "mail:account" => {
                self.mail_ui.index = index.min(self.mail_ui.ids.len());
                self.mail_ui.status.clear();
                self.refresh_mail_accounts(None);
            }
            "mail:protocol" => self.mail_ui.draft.protocol = index.min(PROTOCOLS.len() - 1),
            "mail:security" => self.mail_ui.draft.security = index.min(SECURITY.len() - 1),
            _ => {}
        }
        self.redraw_mail_settings();
        String::new()
    }

    /// Text typed into a field of the email page.
    pub(super) fn mail_submit(&mut self, id: &str, text: &str) -> String {
        let d = &mut self.mail_ui.draft;
        let field = match id {
            "mail:email" => &mut d.email, "mail:label" => &mut d.label, "mail:host" => &mut d.host,
            "mail:port" => &mut d.port, "mail:username" => &mut d.username, "mail:password" => &mut d.password,
            "mail:folder" => &mut d.folder, "mail:client" => &mut d.client, "mail:secret" => &mut d.secret,
            "mail:tenant" => &mut d.tenant, "mail:days" => &mut d.days, "mail:senders" => &mut d.senders,
            "mail:filter" => &mut d.filter,
            _ => return String::new(),
        };
        *field = text.trim().to_owned();
        self.redraw_mail_settings();
        String::new()
    }

    fn save_mail_account(&mut self) {
        let previous = self.mail_ui.index.checked_sub(1).and_then(|index| self.mail_ui.ids.get(index).cloned());
        let result = (|| {
            let worker = MAIL.get().ok_or("")?;
            let saved = worker.load(false)?.map(|mail| mail.accounts()).transpose()?.unwrap_or_default();
            let previous = previous.and_then(|id| saved.into_iter().find(|account| account.id == id));
            let (account, password, secret) = edit_account(&self.mail_ui.draft, previous.as_ref())?;
            Ok::<_, String>(Request::Save { account, password, secret })
        })();
        match result {
            Ok(request) => self.request_mail(request),
            Err(error) => self.mail_ui.status = error,
        }
    }

    fn request_mail(&mut self, request: Request) {
        let Some(worker) = MAIL.get() else { return };
        if worker.command.try_send(request).is_ok() {
            self.mail_ui.busy = true;
            self.mail_ui.status = tr(copy::WORKING, self.state.language).to_owned();
        }
    }

    fn poll_mail(&mut self) {
        let selected = self.mail_ui.index.checked_sub(1).and_then(|index| self.mail_ui.ids.get(index).cloned());
        self.request_mail(Request::Poll(selected));
    }

    fn cancel_mail_login(&mut self) {
        if let Some(Ok(Some(mail))) = MAIL.get().map(|worker| worker.load(false)) {
            mail.cancel.store(true, Ordering::SeqCst);
        }
    }

    fn mail_finished(&mut self, result: Result<Option<String>>, manual: bool) {
        if manual {
            self.mail_ui.busy = false;
            match result {
                Ok(saved) => {
                    self.refresh_mail_accounts(saved);
                    self.mail_ui.status = tr(copy::CURRENT, self.state.language).to_owned();
                }
                Err(error) => {
                    // The model may have changed even when polling afterwards failed.
                    self.refresh_mail_accounts(None);
                    self.mail_ui.status = error;
                }
            }
            self.redraw_mail_settings();
        } else if let Err(error) = result {
            self.mail_ui.status = error;
        }
        if self.state.refresh() && self.bar.window().is_visible() {
            self.draw();
        }
    }
}

fn draft_of(account: Option<&Account>) -> Draft {
    let Some(account) = account else { return Draft::default() };
    Draft {
        protocol: PROTOCOLS.iter().position(|value| *value == account.protocol).unwrap_or_default(),
        security: SECURITY.iter().position(|value| *value == account.security).unwrap_or_default(),
        email: account.email.clone(),
        host: account.host.clone(),
        label: account.label.clone(),
        port: account.port.to_string(),
        username: account.username.clone(),
        folder: account.folder.clone(),
        days: account.days.to_string(),
        password: String::new(),
        client: account.client_id.clone(),
        secret: String::new(),
        tenant: account.tenant.clone(),
        senders: account.senders.clone(),
        filter: account.subject_filter.clone(),
        enabled: account.enabled,
        automatic: account.auto_import,
    }
}

fn edit_account(fields: &Draft, previous: Option<&Account>) -> Result<(Account, String, String)> {
    let protocol = PROTOCOLS.get(fields.protocol).ok_or("Unbekanntes Mailprotokoll")?.to_string();
    let security = SECURITY.get(fields.security).ok_or("Unbekannte Verbindungssicherheit")?.to_string();
    let port = fields.port.trim().parse().unwrap_or(0);
    let provider = if security == "bridge" {
        "proton"
    } else if protocol == "gmail" || protocol == "microsoft" {
        &protocol
    } else {
        "custom"
    };
    let account = Account {
        id: previous.map_or_else(|| uuid::Uuid::new_v4().to_string(), |account| account.id.clone()),
        provider: provider.into(),
        label: fields.label.clone(),
        email: fields.email.clone(),
        protocol,
        host: fields.host.clone(),
        port,
        security,
        username: fields.username.clone(),
        folder: fields.folder.clone(),
        enabled: fields.enabled,
        auto_import: fields.automatic,
        senders: fields.senders.clone(),
        subject_filter: fields.filter.clone(),
        days: fields.days.trim().parse().unwrap_or(14),
        client_id: fields.client.clone(),
        tenant: fields.tenant.clone(),
        last_sync: previous.and_then(|account| account.last_sync),
        error: None,
    };
    Ok((account, fields.password.clone(), fields.secret.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::Language;

    fn ids(rows: &[crate::SettingsRow]) -> Vec<String> { rows.iter().map(|row| row.id.to_string()).collect() }

    #[test]
    fn the_email_page_shows_the_fields_of_the_chosen_connection() {
        let mut ui = Ui::default();
        let imap = ids(&settings_rows(&ui, Language::De, ""));
        assert!(imap.contains(&"mail:host".into()) && imap.contains(&"mail:folder".into()));
        assert!(!imap.contains(&"mail:client".into()));
        ui.draft.protocol = 2;
        let gmail = ids(&settings_rows(&ui, Language::De, ""));
        assert!(gmail.contains(&"mail:client".into()) && gmail.contains(&"mail:secret".into()));
        assert!(!gmail.contains(&"mail:host".into()) && !gmail.contains(&"mail:tenant".into()));
        ui.busy = true;
        let busy = ids(&settings_rows(&ui, Language::De, ""));
        assert!(busy.contains(&"mail:cancel".into()) && !busy.contains(&"mail:save".into()));
    }

    #[test]
    fn secrets_are_hidden_and_searching_finds_rows() {
        let mut ui = Ui::default();
        ui.draft.password = "geheim".into();
        let rows = settings_rows(&ui, Language::De, "");
        let password = rows.iter().find(|row| row.id == "mail:password").unwrap();
        assert!(password.secret && password.value != "geheim");
        let found = settings_rows(&ui, Language::De, "posteingangsserver");
        assert_eq!(ids(&found), ["mail:host"]);
        // As every result in F1: it names its page and group.
        assert_eq!((found[0].starts_group, found[0].heading.as_str()), (true, "E-Mail · E-Mail-Konten"));
        assert_eq!(rows[0].heading.as_str(), "E-Mail-Konten", "On its page only the group.");
    }

    #[test]
    fn short_choices_stand_side_by_side_as_on_the_other_pages() {
        use crate::RowControl;
        let rows = settings_rows(&Ui::default(), Language::De, "");
        let control = |id: &str| rows.iter().find(|row| row.id == id).map(|row| row.control);
        assert_eq!(control("mail:security"), Some(RowControl::Segmented));
        assert_eq!(control("mail:protocol"), Some(RowControl::Choice), "Four connections open as a list.");
        assert_eq!(control("mail:enabled"), Some(RowControl::Toggle));
    }

    #[test]
    fn a_draft_becomes_an_account() {
        let draft = Draft { email: "a@b.de".into(), label: "B".into(), host: "imap.b.de".into(), ..Draft::default() };
        let (account, _, _) = edit_account(&draft, None).unwrap();
        assert_eq!((account.protocol.as_str(), account.security.as_str(), account.port, account.days), ("imap", "tls", 993, 14));
        assert_eq!(draft_of(Some(&account)).email, "a@b.de");
    }
}
