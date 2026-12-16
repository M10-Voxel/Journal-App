//! Shared Windows mail retrieval and staging. No desktop framework dependency.
pub mod oauth;
pub mod secrets;
pub mod transport;
pub mod ml;
pub mod recognize;

use std::{collections::HashSet, path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, Ordering}}, time::Duration};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use crate::mail_review::learning;

pub type Result<T> = std::result::Result<T, String>;
pub const MAX_MESSAGE: usize = 8 * 1024 * 1024;
fn default_folder() -> String { "INBOX".into() }
fn default_days() -> u32 { 14 }
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String, pub provider: String, pub label: String, pub email: String, pub protocol: String,
    #[serde(default)] pub host: String, #[serde(default)] pub port: u16, #[serde(default)] pub security: String,
    #[serde(default)] pub username: String, #[serde(default = "default_folder")] pub folder: String,
    pub enabled: bool, #[serde(default)] pub auto_import: bool,
    #[serde(default)] pub senders: String, #[serde(default)] pub subject_filter: String,
    #[serde(default = "default_days")] pub days: u32, #[serde(default)] pub client_id: String,
    #[serde(default)] pub tenant: String,
    #[serde(default)] pub last_sync: Option<i64>, #[serde(default)] pub error: Option<String>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Secret {
    #[serde(default)] pub password: String, #[serde(default)] pub client_secret: String,
    #[serde(default)] pub access_token: String, #[serde(default)] pub refresh_token: String,
    #[serde(default)] pub expires: i64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub key: String, pub subject: String, pub sender: String, pub sent_at: i64,
    pub text: String, pub html: String, pub calendars: Vec<String>,
    #[serde(default)] pub notice: String,
}
impl Message {
    fn skipped(key: String, notice: &str) -> Self { Self { key, subject:String::new(),sender:String::new(),sent_at:now(),text:String::new(),html:String::new(),calendars:vec![],notice:notice.into() } }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending { pub account: Account, pub message: Message }
pub use crate::mail_review::Candidate;
pub struct MailState { pub db: Mutex<Connection>, pub operation: Mutex<()>, pub cancel: AtomicBool, lock: Option<PathBuf> }
pub fn err(error: impl std::fmt::Display) -> String { format!("Mail-Speicher: {error}") }
pub fn now() -> i64 { chrono::Utc::now().timestamp() }

impl MailState {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path).map_err(err)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(err)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;
          CREATE TABLE IF NOT EXISTS accounts(id TEXT PRIMARY KEY, config TEXT NOT NULL, secret BLOB NOT NULL);
          CREATE TABLE IF NOT EXISTS messages(account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
            key TEXT NOT NULL, body TEXT, notice TEXT, created INTEGER NOT NULL, PRIMARY KEY(account_id,key));
          CREATE TABLE IF NOT EXISTS candidates(id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
            data TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending', created INTEGER NOT NULL);").map_err(err)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS mail_settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);").map_err(err)?;
        learning::initialize(&db)?;
        db.execute_batch("CREATE INDEX IF NOT EXISTS mail_candidate_source ON candidates(account_id,json_extract(data,'$.messageKey'));").map_err(err)?;
        Ok(Self { db: Mutex::new(db), operation: Mutex::new(()), cancel: AtomicBool::new(false), lock: (path != Path::new(":memory:")).then(|| path.with_extension("lock")) })
    }
    pub fn accounts(&self) -> Result<Vec<Account>> {
        let db = self.db.lock().map_err(err)?;
        let mut statement = db.prepare("SELECT config FROM accounts ORDER BY rowid").map_err(err)?;
        let rows = statement.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err)).collect()
    }
    pub fn secret(&self, id: &str) -> Result<Secret> {
        let db = self.db.lock().map_err(err)?;
        let blob: Option<Vec<u8>> = db.query_row("SELECT secret FROM accounts WHERE id=?1", [id], |r| r.get(0)).optional().map_err(err)?;
        match blob { Some(blob) => serde_json::from_slice(&secrets::protect(&blob, false)?).map_err(err), None => Ok(Secret::default()) }
    }
    pub fn persist(&self, account: &Account, secret: &Secret) -> Result<()> {
        let protected = secrets::protect(&serde_json::to_vec(secret).map_err(err)?, true)?;
        self.db.lock().map_err(err)?.execute("INSERT INTO accounts(id,config,secret) VALUES(?1,?2,?3)
          ON CONFLICT(id) DO UPDATE SET config=excluded.config,secret=excluded.secret", params![account.id, serde_json::to_string(account).map_err(err)?, protected]).map_err(err)?;
        Ok(())
    }
}

pub fn validate(account: &mut Account) -> Result<()> {
    if uuid::Uuid::parse_str(&account.id).is_err() { return Err("Ungültige Konto-ID".into()); }
    account.email = account.email.trim().to_string(); account.username = account.username.trim().to_string();
    account.host = account.host.trim().to_string(); account.label = account.label.trim().to_string();
    if !account.email.contains('@') || account.email.len() > 254 || account.email.chars().any(char::is_control) { return Err("Bitte eine gültige E-Mail-Adresse angeben".into()); }
    if account.label.is_empty() { account.label = account.email.clone(); }
    if account.label.len() > 120 || account.senders.len() > 2000 || account.subject_filter.len() > 500 { return Err("Kontoeinstellungen sind zu lang".into()); }
    if !matches!(account.protocol.as_str(), "imap" | "pop3" | "gmail" | "microsoft") { return Err("Nicht unterstützte Verbindung".into()); }
    if matches!(account.protocol.as_str(), "imap" | "pop3") {
        if account.host.is_empty() || account.host.len() > 253 || account.host.chars().any(|c| c.is_whitespace() || c.is_control() || "/\\@".contains(c)) || (account.host.contains(':') && account.host.parse::<std::net::IpAddr>().is_err()) || account.port == 0 { return Err("Bitte Mailserver und Port prüfen".into()); }
        if account.username.is_empty() { account.username = account.email.clone(); }
        if account.username.len() > 512 || account.username.chars().any(char::is_control) { return Err("Ungültiger Benutzername".into()); }
        if !matches!(account.security.as_str(), "tls" | "starttls" | "bridge") { return Err("TLS oder STARTTLS ist erforderlich".into()); }
        if account.security == "bridge" && !(account.provider == "proton" && matches!(account.host.as_str(), "127.0.0.1" | "localhost" | "::1") && account.protocol == "imap") { return Err("Die Bridge-Ausnahme gilt nur für Proton auf diesem Gerät".into()); }
        if account.folder.is_empty() || account.folder.len() > 300 || account.folder.chars().any(char::is_control) { return Err("Ungültiger Postfachordner".into()); }
    } else {
        account.client_id = account.client_id.trim().to_string();
        if account.client_id.is_empty() || account.client_id.len() > 512 || account.client_id.chars().any(char::is_control) { return Err("Für die Browseranmeldung fehlt die OAuth-Client-ID. Die Einrichtung ist unter „Anmeldung konfigurieren“ beschrieben.".into()); }
        if account.tenant.is_empty() { account.tenant = "common".into(); }
        if account.protocol == "microsoft" && !matches!(account.tenant.as_str(), "common" | "consumers" | "organizations") && uuid::Uuid::parse_str(&account.tenant).is_err() { return Err("Ungültige Microsoft-Verzeichnis-ID".into()); }
    }
    account.days = account.days.clamp(1, 90);
    Ok(())
}
pub fn matches_filter(account: &Account, message: &Message) -> bool {
    let sender = message.sender.to_lowercase();
    let addresses: Vec<_> = account.senders.split([',', ';', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect();
    let sender_ok = addresses.is_empty() || addresses.iter().any(|value| {
        let value = value.to_lowercase();
        // Match actual parsed addresses, never a sender display name.
        mailparse::addrparse(&message.sender).map(|list| list.iter().any(|address| match address {
            mailparse::MailAddr::Single(single) => if value.starts_with('@') { single.addr.to_lowercase().ends_with(&value) } else { single.addr.eq_ignore_ascii_case(&value) },
            _ => false,
        })).unwrap_or(sender == value)
    });
    sender_ok && (account.subject_filter.trim().is_empty() || message.subject.to_lowercase().contains(&account.subject_filter.trim().to_lowercase()))
}
pub fn sync_one(state: &MailState, mut account: Account) -> Result<()> {
    let _lease = state.lease()?;
    // The configuration may have changed since the caller took its snapshot.
    account = state.accounts()?.into_iter().find(|saved| saved.id == account.id).ok_or("Konto nicht gefunden")?;
    validate(&mut account)?;
    let result: Result<()> = (|| {
        let mut secret = state.secret(&account.id)?;
        if (matches!(account.protocol.as_str(), "gmail" | "microsoft") && secret.refresh_token.is_empty()) || (matches!(account.protocol.as_str(), "imap" | "pop3") && secret.password.is_empty()) { return Err("Bitte dieses Konto auf diesem Gerät anmelden.".into()); }
        if matches!(account.protocol.as_str(), "gmail" | "microsoft") { oauth::refresh(&account, &mut secret)?;
            let blob = secrets::protect(&serde_json::to_vec(&secret).map_err(err)?, true)?;
            state.db.lock().map_err(err)?.execute("UPDATE accounts SET secret=?2 WHERE id=?1", params![account.id,blob]).map_err(err)?; }
        let known: HashSet<String> = {
            let db = state.db.lock().map_err(err)?;
            let mut query = db.prepare("SELECT key FROM messages WHERE account_id=?1").map_err(err)?;
            let rows = query.query_map([&account.id], |r| r.get::<_, String>(0)).map_err(err)?;
            rows.collect::<std::result::Result<_, _>>().map_err(err)?
        };
        let messages = transport::fetch(&account, &secret, &known)?;
        let mut db = state.db.lock().map_err(err)?;
        let tx = db.transaction().map_err(err)?;
        for message in messages {
            let body = if !message.notice.is_empty() || matches_filter(&account, &message) { Some(serde_json::to_string(&message).map_err(err)?) } else { None };
            tx.execute("INSERT OR IGNORE INTO messages(account_id,key,body,created) VALUES(?1,?2,?3,?4)", params![account.id,message.key,body,now()]).map_err(err)?;
        }
        account.last_sync = Some(now()); account.error = None;
        tx.execute("UPDATE accounts SET config=json_set(config,'$.lastSync',?2,'$.error',?3) WHERE id=?1", params![account.id,account.last_sync,account.error]).map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(())
    })();
    if let Err(reason) = &result {
        account.error = Some(reason.clone());
        state.db.lock().map_err(err)?.execute("UPDATE accounts SET config=json_set(config,'$.error',?2) WHERE id=?1", params![account.id,account.error]).map_err(err)?;
    }
    result
}
pub fn pending(state: &MailState) -> Result<Vec<Pending>> {
    let accounts = state.accounts()?;
    let db = state.db.lock().map_err(err)?;
    let mut query = db.prepare("SELECT account_id,body FROM messages WHERE body IS NOT NULL ORDER BY CASE WHEN json_array_length(body,'$.calendars')>0 OR instr(body,'application/ld+json')>0 THEN 0 ELSE 1 END,created LIMIT 50").map_err(err)?;
    let rows = query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(err)?;
    let mut pending = Vec::new();
    for row in rows { let (id, body) = row.map_err(err)?; if let Some(account) = accounts.iter().find(|a| a.id == id) { pending.push(Pending { account: account.clone(), message: serde_json::from_str(&body).map_err(err)? }); } }
    Ok(pending)
}
pub fn stage(state: &MailState, account_id: String, message_key: String, candidates: Vec<Candidate>, notice: String) -> Result<()> {
    if candidates.len() > 500 || notice.len() > 2000 { return Err("Zu viele Terminvorschläge".into()); }
    let mut db = state.db.lock().map_err(err)?;
    let tx = db.transaction().map_err(err)?;
    let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE account_id=?1 AND key=?2 AND body IS NOT NULL)", params![account_id,message_key], |r| r.get(0)).map_err(err)?;
    if !exists { return Ok(()); } // A repeated IPC delivery must not resurrect dismissed suggestions.
    for mut candidate in candidates {
        if candidate.account_id != account_id || candidate.message_key != message_key || uuid::Uuid::parse_str(&candidate.id).is_err() || candidate.entry.text.len() > 8000 || candidate.evidence.len() > 16000 { return Err("Ungültiger Mailvorschlag".into()); }
        crate::mail_review::learning::apply_corrections(&tx, &mut candidate)?;
        tx.execute("INSERT OR IGNORE INTO candidates(id,account_id,data,created) VALUES(?1,?2,?3,?4)", params![candidate.id,account_id,serde_json::to_string(&candidate).map_err(err)?,now()]).map_err(err)?;
    }
    // Full mail bodies are discarded after extraction; only proposal evidence and message identity remain.
    tx.execute("UPDATE messages SET body=NULL,notice=?3 WHERE account_id=?1 AND key=?2", params![account_id,message_key,notice]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(())
}
pub fn save(state: &MailState, mut account: Account, password: Option<String>, client_secret: Option<String>, authorize: bool) -> Result<Account> {
        validate(&mut account)?;
        let _guard = state.operation.try_lock().map_err(|_| "Ein Mailabruf oder eine Anmeldung läuft bereits")?;
        let _lease = state.lease()?;
        let mut secret = state.secret(&account.id)?;
        if let Some(value) = password.filter(|s| !s.is_empty()) { secret.password = value; }
        if let Some(value) = client_secret.filter(|s| !s.is_empty()) { secret.client_secret = value; }
        if matches!(account.protocol.as_str(), "gmail" | "microsoft") {
            if authorize || secret.refresh_token.is_empty() {
                state.cancel.store(false, Ordering::SeqCst);
                oauth::authorize(&account, &mut secret, &state.cancel)?;
            } else { oauth::refresh(&account, &mut secret)?; }
        } else if secret.password.is_empty() { return Err("Bitte Passwort oder App-Passwort angeben".into()); }
        transport::test(&account, &secret)?;
        account.error = None;
        state.persist(&account, &secret)?;
    Ok(account)
}

impl MailState {
    fn lease(&self) -> Result<Option<std::fs::File>> {
        let Some(path) = &self.lock else { return Ok(None); };
        let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path).map_err(err)?;
        file.try_lock().map_err(|_| "Ein Mailabruf oder eine Anmeldung läuft bereits".to_owned())?;
        Ok(Some(file))
    }
}

impl MailState {
    pub fn set_auto_import(&self, id: &str, enabled: bool) -> Result<()> {
        let _guard = self.operation.try_lock().map_err(|_| "Bitte den laufenden Mailabruf abwarten")?;
        // Update just this flag. Preserve credentials and concurrent account/polling state.
        let changed = self.db.lock().map_err(err)?.execute(
            "UPDATE accounts SET config=json_set(config,'$.autoImport',json(?2)) WHERE id=?1",
            params![id, if enabled { "true" } else { "false" }],
        ).map_err(err)?;
        if changed == 0 { return Err("Konto nicht gefunden".into()); }
        Ok(())
    }
}
