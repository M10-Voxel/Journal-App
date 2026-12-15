//! The journal's data, shared by the Journal app (`src-tauri`) and J-TerminaL (branch `J-TerminaL`): the SQLite store
//! with its schema and migrations, the undo history every write records into, the Drive snapshot, and where the vault
//! is, and the activity timers. Nothing here knows about windows or Tauri; several programs may open the same database at once (WAL).
pub mod board;
pub mod history;
pub mod mail_review;
#[cfg(feature = "mail")]
pub mod mail_service;
#[cfg(feature = "mail")]
pub mod calendar_ics;
pub mod storage;
pub mod sync;
pub mod sync_state;
pub mod timers;
pub mod vault;
pub mod watch;
