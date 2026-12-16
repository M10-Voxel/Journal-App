pub mod ml;
pub mod learning;

use std::{sync::{Mutex, atomic::Ordering}, time::Duration};
use rusqlite::params;
use journal_core::mail_service as service;
pub use service::{Account, Secret, MailState};
pub(crate) use service::{oauth, secrets};
use service::{Candidate, Pending, Result, err, validate};
use tauri::{Emitter, Manager};

// The Drive snapshot contains account configuration only. Windows-bound secrets and
// per-device status never leave this machine.
fn sync_accounts(state: &MailState) -> Result<serde_json::Value> {
    let mut result = serde_json::Map::new();
    for mut account in state.accounts()? {
        account.last_sync = None; account.error = None;
        result.insert(account.id.clone(), serde_json::to_value(account).map_err(err)?);
    }
    Ok(serde_json::Value::Object(result))
}

#[tauri::command]
pub fn mail_drive_snapshot(state: tauri::State<'_, MailState>) -> Result<serde_json::Value> {
    sync_accounts(&state)
}

fn validate_drive_accounts(state: &MailState, expected: &serde_json::Value, accounts: &serde_json::Value) -> Result<Vec<Account>> {
    if &sync_accounts(state)? != expected { return Err("Mailkonten wurden während der Synchronisierung geändert. Erneut versuchen.".into()); }
    let records = accounts.as_object().ok_or("Ungültige Mailkonten")?;
    let mut parsed = Vec::new();
    for (id, value) in records {
        let mut account: Account = serde_json::from_value(value.clone()).map_err(err)?;
        if account.id != *id { return Err("Ungültige Mailkonto-ID".into()); }
        validate(&mut account)?;
        parsed.push(account);
    }
    Ok(parsed)
}

#[tauri::command]
pub fn mail_drive_validate(state: tauri::State<'_, MailState>, expected: serde_json::Value, accounts: serde_json::Value) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| "Bitte den laufenden Mailabruf abwarten")?;
    validate_drive_accounts(&state, &expected, &accounts).map(|_| ())
}

#[tauri::command]
pub fn mail_drive_apply(app: tauri::AppHandle, expected: serde_json::Value, accounts: serde_json::Value) -> Result<()> {
    let state = app.state::<MailState>();
    apply_drive_accounts(&state, expected, accounts)?;
    let _ = app.emit("mail:changed", ());
    Ok(())
}

fn apply_drive_accounts(state: &MailState, expected: serde_json::Value, accounts: serde_json::Value) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| "Bitte den laufenden Mailabruf abwarten")?;
    let parsed = validate_drive_accounts(state, &expected, &accounts)?;
    let records = accounts.as_object().ok_or("Ungültige Mailkonten")?;
    let empty_secret = secrets::protect(&serde_json::to_vec(&Secret::default()).map_err(err)?, true)?;
    let mut db = state.db.lock().map_err(err)?;
    let tx = db.transaction().map_err(err)?;
    let existing: Vec<(String, String)> = {
        let mut q = tx.prepare("SELECT id,config FROM accounts").map_err(err)?;
        let rows = q.query_map([], |r| Ok((r.get(0)?,r.get(1)?))).map_err(err)?;
        rows.collect::<std::result::Result<_,_>>().map_err(err)?
    };
    for (id, _) in &existing { if !records.contains_key(id) { tx.execute("DELETE FROM accounts WHERE id=?1", [id]).map_err(err)?; } }
    for mut account in parsed {
        if let Some((_,config)) = existing.iter().find(|(id,_)| *id == account.id) {
            let old: Account = serde_json::from_str(config).map_err(err)?;
            account.last_sync = old.last_sync; account.error = old.error;
            if old.email != account.email || old.protocol != account.protocol || old.host != account.host || old.port != account.port || old.security != account.security || old.username != account.username || old.client_id != account.client_id || old.tenant != account.tenant {
                account.last_sync = None; account.error = Some("Bitte dieses Konto auf diesem Gerät anmelden.".into());
                tx.execute("UPDATE accounts SET config=?2,secret=?3 WHERE id=?1", params![account.id,serde_json::to_string(&account).map_err(err)?,&empty_secret]).map_err(err)?;
            } else {
                tx.execute("UPDATE accounts SET config=?2 WHERE id=?1", params![account.id,serde_json::to_string(&account).map_err(err)?]).map_err(err)?;
            }
        } else {
            account.last_sync = None; account.error = Some("Bitte dieses Konto auf diesem Gerät anmelden.".into());
            tx.execute("INSERT INTO accounts(id,config,secret) VALUES(?1,?2,?3)", params![account.id,serde_json::to_string(&account).map_err(err)?,&empty_secret]).map_err(err)?;
        }
    }
    tx.commit().map_err(err)?;
    Ok(())
}
pub fn start(app: tauri::AppHandle) {
    if let Err(error) = ml::resume(&app) { eprintln!("Mail recognition upgrade: {error}"); }
    // Release the inference process promptly, independently of the five-minute mail poll.
    let cleanup_app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(15));
        ml::release_idle(&cleanup_app);
    });
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(15));
        loop {
            let state = app.state::<MailState>();
            if let Ok(_guard) = state.operation.try_lock() {
                if let Ok(accounts) = state.accounts() { for account in accounts.into_iter().filter(|a| a.enabled) { let _ = service::sync_one(&state, account); let _ = app.emit("mail:changed", ()); } }
            }
            std::thread::sleep(Duration::from_secs(300));
        }
    });
}
#[tauri::command]
pub async fn mail_accounts(state: tauri::State<'_, MailState>) -> Result<Vec<Account>> { state.accounts() }
#[tauri::command]
pub async fn mail_save(app: tauri::AppHandle, account: Account, password: Option<String>, client_secret: Option<String>, authorize: bool) -> Result<Account> {
    tauri::async_runtime::spawn_blocking(move || {
        let account = service::save(&app.state::<MailState>(), account, password, client_secret, authorize)?;
        let _ = app.emit("mail:changed", ());
        Ok(account)
    }).await.map_err(err)?
}
#[tauri::command]
pub fn mail_cancel(state: tauri::State<'_, MailState>) { state.cancel.store(true, Ordering::SeqCst); }
#[tauri::command]
pub fn mail_enabled(app: tauri::AppHandle, id: String, enabled: bool) -> Result<()> {
    let state = app.state::<MailState>();
    let _guard = state.operation.try_lock().map_err(|_| "Bitte den laufenden Mailabruf abwarten")?;
    let mut account = state.accounts()?.into_iter().find(|a| a.id == id).ok_or("Konto nicht gefunden")?;
    account.enabled = enabled;
    state.db.lock().map_err(err)?.execute("UPDATE accounts SET config=?2 WHERE id=?1", params![id,serde_json::to_string(&account).map_err(err)?]).map_err(err)?;
    let _ = app.emit("mail:changed", ()); Ok(())
}
#[tauri::command]
pub fn mail_auto_import(app: tauri::AppHandle, id: String, enabled: bool) -> Result<()> {
    app.state::<MailState>().set_auto_import(&id, enabled)?;
    let _ = app.emit("mail:changed", ());
    Ok(())
}
#[tauri::command]
pub fn mail_notices(state: tauri::State<'_, MailState>) -> Result<Vec<String>> {
    let db = state.db.lock().map_err(err)?;
    let mut query = db.prepare("SELECT notice FROM messages WHERE notice IS NOT NULL AND notice<>'' ORDER BY created DESC LIMIT 10").map_err(err)?;
    let rows = query.query_map([], |r| r.get(0)).map_err(err)?;
    rows.collect::<std::result::Result<_, _>>().map_err(err)
}
#[tauri::command]
pub fn mail_help(provider: String) -> Result<()> {
    let url = match provider.as_str() {
        "gmail" => "https://developers.google.com/identity/protocols/oauth2/native-app",
        "microsoft" => "https://learn.microsoft.com/en-us/graph/auth-register-app-v2",
        "icloud" => "https://support.apple.com/de-de/102525",
        "gmx" => "https://hilfe.gmx.net/pop-imap/imap/serverdaten.html",
        "webde" => "https://hilfe.web.de/pop-imap/imap/imap-serverdaten.html",
        "proton" => "https://proton.me/support/protonmail-bridge-clients",
        _ => return Err("Keine Anbieterhilfe hinterlegt".into()),
    };
    oauth::open_browser(url)
}
#[tauri::command]
pub async fn mail_sync(app: tauri::AppHandle, id: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<MailState>();
        let _guard = state.operation.try_lock().map_err(|_| "Ein Mailabruf oder eine Anmeldung läuft bereits")?;
        let account = state.accounts()?.into_iter().find(|a| a.id == id).ok_or("Konto nicht gefunden")?;
        let result = service::sync_one(&state, account);
        let _ = app.emit("mail:changed", ());
        result
    }).await.map_err(err)?
}
#[tauri::command]
pub fn mail_remove(app: tauri::AppHandle, id: String) -> Result<()> {
    let state = app.state::<MailState>();
    let _guard = state.operation.try_lock().map_err(|_| "Bitte den laufenden Mailabruf abwarten")?;
    state.db.lock().map_err(err)?.execute("DELETE FROM accounts WHERE id=?1", [id]).map_err(err)?;
    let _ = app.emit("mail:changed", ()); Ok(())
}
#[tauri::command]
pub async fn mail_pending(state: tauri::State<'_, MailState>) -> Result<Vec<Pending>> { service::pending(&state) }
#[tauri::command]
pub async fn mail_stage(app: tauri::AppHandle, account_id: String, message_key: String, candidates: Vec<Candidate>, notice: String) -> Result<()> {
    service::stage(&app.state::<MailState>(), account_id, message_key, candidates, notice)?;
    let _ = app.emit("mail:changed", ());
    Ok(())
}
#[tauri::command]
pub async fn mail_candidates(state: tauri::State<'_, MailState>) -> Result<Vec<Candidate>> {
    let db = state.db.lock().map_err(err)?;
    let model=learning::load(&db)?;
    let mut query = db.prepare("SELECT data FROM candidates WHERE state='pending' ORDER BY created DESC LIMIT 500").map_err(err)?;
    let rows = query.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
    rows.map(|row| {let mut candidate:Candidate=serde_json::from_str(&row.map_err(err)?).map_err(err)?;candidate.relevance=model.score(&candidate);Ok(candidate)}).collect()
}
#[tauri::command]
pub async fn mail_resolve(app: tauri::AppHandle, ids: Vec<String>, accepted: bool, manual: Option<bool>) -> Result<()> {
    if ids.len() > 500 { return Err("Zu viele Vorschläge".into()); }
    let state = app.state::<MailState>();
    let mut db = state.db.lock().map_err(err)?;
    let tx = db.transaction().map_err(err)?;
    learning::resolve(&tx,&ids,accepted,manual.unwrap_or(false))?;
    tx.commit().map_err(err)?; let _ = app.emit("mail:changed", ()); Ok(())
}

#[tauri::command]
pub async fn mail_decide(
    app: tauri::AppHandle, id: String, edited: Option<journal_core::storage::CalendarImport>, manual: bool,
) -> Result<Option<Vec<String>>> {
    use journal_core::{mail_review::Queue, storage::Store};
    let vault = app.state::<crate::vault::Vault>();
    let Some(mut queue) = Queue::open(&vault.path)? else { return Ok(None); };
    let store = app.state::<Mutex<Store>>();
    let touched = {
        let mut store = store.lock().map_err(err)?;
        let decision = if manual { journal_core::mail_review::Decision::Manual } else { journal_core::mail_review::Decision::Automatic };
        queue.decide(&mut store, &id, edited, decision)?
    };
    if let Some(days) = &touched {
        let _ = app.emit("mail:changed", ());
        if !days.is_empty() { let _ = app.emit("journal:changed", days); }
    }
    Ok(touched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use journal_core::mail_service::{Message, matches_filter};
    use std::path::Path;
    fn account() -> Account { serde_json::from_value(serde_json::json!({"id":uuid::Uuid::new_v4().to_string(),"provider":"custom","label":"Test","email":"test@example.org","protocol":"imap","host":"imap.example.org","port":993,"security":"tls","username":"","enabled":true})).unwrap() }
    #[test]
    fn auto_import_defaults_off_and_updates_only_the_chosen_account_without_touching_secrets() {
        let state = MailState::open(Path::new(":memory:")).unwrap();
        let first = account(); let second = account();
        assert!(!first.auto_import);
        for a in [&first, &second] {
            state.db.lock().unwrap().execute("INSERT INTO accounts VALUES(?1,?2,?3)", params![a.id,serde_json::to_string(a).unwrap(),b"untouched-secret".to_vec()]).unwrap();
        }
        state.set_auto_import(&first.id, true).unwrap();
        let accounts = state.accounts().unwrap();
        assert!(accounts.iter().find(|a|a.id == first.id).unwrap().auto_import);
        assert!(!accounts.iter().find(|a|a.id == second.id).unwrap().auto_import);
        assert_eq!(sync_accounts(&state).unwrap()[&first.id]["autoImport"], true);
        let secret: Vec<u8> = state.db.lock().unwrap().query_row("SELECT secret FROM accounts WHERE id=?1", [&first.id], |r|r.get(0)).unwrap();
        assert_eq!(secret,b"untouched-secret");
        state.set_auto_import(&first.id, false).unwrap();
        assert!(!state.accounts().unwrap().iter().find(|a|a.id == first.id).unwrap().auto_import);
        assert!(state.set_auto_import("missing",true).is_err());
    }
    #[cfg(windows)]
    #[test] fn drive_accounts_preserve_local_secrets_and_require_new_login() {
        let path=std::env::temp_dir().join(format!("journal-mail-sync-{}.sqlite",uuid::Uuid::new_v4()));
        let state=MailState::open(&path).unwrap();
        let mut a=account(); validate(&mut a).unwrap();
        state.persist(&a,&Secret { password:"local-password".into(), ..Default::default() }).unwrap();
        let before=sync_accounts(&state).unwrap();
        assert!(!before.to_string().contains("local-password"));
        let mut b=account(); validate(&mut b).unwrap();
        let mut next=before.clone(); next[&b.id]=serde_json::to_value(&b).unwrap();
        apply_drive_accounts(&state,before.clone(),next.clone()).unwrap();
        assert_eq!(state.secret(&a.id).unwrap().password,"local-password");
        assert!(state.secret(&b.id).unwrap().password.is_empty());
        assert!(state.accounts().unwrap().iter().find(|x| x.id==b.id).unwrap().error.is_some());
        assert!(apply_drive_accounts(&state,before,next.clone()).is_err());
        next[&a.id]["host"]=serde_json::json!("new.example.org");
        let expected=sync_accounts(&state).unwrap();
        apply_drive_accounts(&state,expected,next).unwrap();
        assert!(state.secret(&a.id).unwrap().password.is_empty());
        drop(state); let _=std::fs::remove_file(path);
    }
    #[test] fn rejects_remote_insecure_bridge_and_protocol_injection() {
        let mut a = account(); assert!(validate(&mut a).is_ok());
        a.security = "bridge".into(); assert!(validate(&mut a).is_err());
        a.provider = "proton".into(); a.host = "127.0.0.1".into(); assert!(validate(&mut a).is_ok());
        a.username = "name\r\nLOGOUT".into(); assert!(validate(&mut a).is_err());
    }
    #[test] fn filters_real_addresses_instead_of_display_names() {
        let mut a = account(); a.senders = "@carrier.example".into();
        let mut m = Message { key:"1".into(),subject:"Zustellung".into(),sender:"DHL <notify@carrier.example>".into(),sent_at:0,text:String::new(),html:String::new(),calendars:vec![],notice:String::new() };
        assert!(matches_filter(&a, &m)); m.sender = "notify@carrier.example <attacker@other.example>".into(); assert!(!matches_filter(&a, &m));
    }
}
