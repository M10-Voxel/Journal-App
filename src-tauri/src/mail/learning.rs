//! The Tauri dialogs for the shared personal relevance classifier.
use super::{err, MailState, Result};
use journal_core::mail_review::learning::{self, export_model, import_model, parse_package, Status, MAX_EXPORT};
pub use journal_core::mail_review::learning::{load, resolve};
use tauri::{Emitter, Manager};

#[tauri::command]
pub fn mail_learning_status(state: tauri::State<'_, MailState>) -> Result<Status> {
    let db = state.db.lock().map_err(err)?;
    learning::status(&db)
}

#[tauri::command]
pub fn mail_learning_reset(app: tauri::AppHandle) -> Result<()> {
    let state = app.state::<MailState>();
    let mut db = state.db.lock().map_err(err)?;
    learning::reset(&mut db)?;
    let _ = app.emit("mail:changed", ());
    Ok(())
}

#[tauri::command]
pub async fn mail_learning_export(app:tauri::AppHandle) -> Result<bool> {
    let data={let state=app.state::<MailState>();let db=state.db.lock().map_err(err)?;export_model(&db)?};
    let Some(file)=rfd::AsyncFileDialog::new().set_title(crate::ui_language::text("Persönliches Training exportieren","Export personal training")).set_file_name("Journal-Mail-Training.json").add_filter("Journal Mail Training",&["json"]).save_file().await else {return Ok(false)};
    std::fs::write(file.path(),data).map_err(err)?;Ok(true)
}
#[tauri::command]
pub async fn mail_learning_import(app:tauri::AppHandle) -> Result<bool> {
    let expected={let state=app.state::<MailState>();let db=state.db.lock().map_err(err)?;serde_json::to_string(&load(&db)?).map_err(err)?};
    let Some(file)=rfd::AsyncFileDialog::new().set_title(crate::ui_language::text("Persönliches Training importieren","Import personal training")).add_filter("Journal Mail Training",&["json"]).pick_file().await else {return Ok(false)};
    use std::io::Read;
    let mut data=Vec::new();std::fs::File::open(file.path()).map_err(err)?.take(MAX_EXPORT+1).read_to_end(&mut data).map_err(err)?;
    let package=parse_package(&data)?;
    {let state=app.state::<MailState>();let mut db=state.db.lock().map_err(err)?;import_model(&mut db,package,&expected)?;}
    let _=app.emit("mail:changed",());Ok(true)
}
