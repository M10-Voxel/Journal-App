//! German and English copy of the update (`update.rs`): the footer's key, the menu's line and what is said meanwhile.
use super::settings::Text;

/// The footer's key, before the version.
pub const KEY: Text = ["Update", "Update"];
pub const INSTALL: Text = ["Update installieren und neu starten", "Install update and restart"];
/// Linux and macOS: the package is downloaded in the browser.
pub const DOWNLOAD: Text = ["Neue Version herunterladen", "Download new version"];

/// What choosing the update does on this system.
pub const fn action() -> Text { if cfg!(windows) { INSTALL } else { DOWNLOAD } }
pub const LOADING: Text = ["Update wird geladen", "Loading update"];
pub const FAILED: Text = ["Update fehlgeschlagen:", "Update failed:"];
/// A portable EXE (the setup cannot replace it), Linux and macOS: the browser takes over.
pub const PAGE: Text = ["Neue Version im Browser geöffnet", "New version opened in the browser"];
