use super::{err, MailState, Result};
use journal_core::mail_service::ml;
pub use ml::{worker, Analysis, MlState, Status};
use std::{path::PathBuf, time::Duration};
use tauri::{Emitter, Manager};

fn root(app: &tauri::AppHandle) -> Result<PathBuf> {
    app.path().app_local_data_dir().map(|dir| dir.join("mail-ml")).map_err(err)
}
fn emit(app: &tauri::AppHandle) {
    let _ = app.emit("mail:ml", ());
    let _ = app.emit("mail:changed", ());
}
pub fn resume(app: &tauri::AppHandle) -> Result<()> {
    ml::resume(&app.state::<MlState>(), &app.state::<MailState>(), &root(app)?)
}
pub fn release_idle(app: &tauri::AppHandle) {
    ml::release_idle(&app.state::<MlState>(), Duration::from_secs(60));
}
#[tauri::command]
pub fn mail_ml_status(app: tauri::AppHandle) -> Result<Status> {
    ml::status(&app.state::<MlState>(), &app.state::<MailState>(), &root(&app)?)
}
#[tauri::command]
pub async fn mail_ml_enabled(app: tauri::AppHandle, value: bool) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        ml::configure(&app.state::<MlState>(), &app.state::<MailState>(), &root(&app)?, value)?;
        emit(&app);
        Ok(())
    }).await.map_err(err)?
}
#[tauri::command]
pub async fn mail_ml_install(app: tauri::AppHandle, from_folder: bool) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let local = if from_folder {
            let Some(folder) = rfd::FileDialog::new()
                .set_title(crate::ui_language::text("Verifizierten Mailmodell-Ordner auswählen", "Select verified mail model folder"))
                .pick_folder() else { return Ok(()); };
            Some(folder)
        } else { None };
        ml::install_model(&app.state::<MlState>(), &app.state::<MailState>(), &root(&app)?, local.as_deref(), || {
            let _ = app.emit("mail:ml", ());
        })?;
        emit(&app);
        Ok(())
    }).await.map_err(err)?
}
#[tauri::command]
pub async fn mail_ml_analyze(app: tauri::AppHandle, text: String) -> Result<Analysis> {
    tauri::async_runtime::spawn_blocking(move || {
        ml::analyze(&app.state::<MlState>(), &app.state::<MailState>(), &root(&app)?, text)
    }).await.map_err(err)?
}
