//! What the Drive sync remembers on this device, shared by every program that syncs the same journal (the Journal app
//! and J-TerminaL): the cloud file's last known version, a fingerprint of the database after the last sync and the last
//! common state (the base of the three-way merge, encrypted with the device key). With one memory, a sync by either
//! program counts for both – no conflicts between them, and no second upload of what the other already sent.
//!
//! It lies in the app's data folder (`drive.sync.json`, beside `drive.key`), per journal folder and per cloud vault: the
//! base belongs to this device and to this journal, never into the vault folder (another device may share that one).
//! While one program syncs, it holds `drive.sync.lock`; the other waits ("arbeitet bereits") and tries again soon.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

type Result<T> = std::result::Result<T, String>;

pub const FILE: &str = "drive.sync.json";
pub const LOCK: &str = "drive.sync.lock";
/// While another program syncs. Both programs retry soon on "arbeitet bereits" without counting it as a failure.
pub const BUSY: &str = "Google Drive arbeitet bereits in einem anderen Programm. Gleich wird es erneut versucht.";

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    /// The cloud file and its version (ETag) after the last sync.
    #[serde(default)] pub id: Option<String>,
    #[serde(default)] pub etag: Option<String>,
    /// `fingerprint` of the database's sync snapshot after the last sync ("" when unknown).
    #[serde(default)] pub database: String,
    /// The app's own: its mail accounts and shared preferences after the last sync. `None` when they still have to be
    /// taken over by the app (another program synced without being able to apply them) or are unknown.
    #[serde(default)] pub extras: Option<String>,
    /// The merged state of the last sync without pictures, encrypted with the device key (`{"version":1,iv,cipher}`).
    pub base: String,
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    /// Journal folder → cloud vault id → what is known.
    #[serde(default)] journals: BTreeMap<String, BTreeMap<String, Known>>,
}

/// The journal folder as both programs name it (the same folder reached by different spellings is one).
fn journal_key(journal: &Path) -> String {
    fs::canonicalize(journal).unwrap_or_else(|_| journal.to_path_buf()).to_string_lossy().into_owned()
}

fn read_file(folder: &Path) -> Result<File> {
    match fs::read(folder.join(FILE)) {
        // An unreadable memory is no memory: the next sync merges without a base (conflicts to choose, nothing lost).
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(File::default()),
        Err(e) => Err(format!("Synchronisierungsstand konnte nicht gelesen werden: {e}")),
    }
}

/// What this device knows about `vault` for the journal in `journal`. `folder`: the app's data folder.
pub fn read(folder: &Path, journal: &Path, vault: &str) -> Result<Option<Known>> {
    Ok(read_file(folder)?.journals.remove(&journal_key(journal)).and_then(|mut vaults| vaults.remove(vault)))
}

/// Keeps (or with `None` forgets) what is known; the rest of the file stays. Written beside and moved over.
pub fn write(folder: &Path, journal: &Path, vault: &str, known: Option<Known>) -> Result<()> {
    let mut file = read_file(folder)?;
    let key = journal_key(journal);
    let vaults = file.journals.entry(key.clone()).or_default();
    match known { Some(known) => { vaults.insert(vault.to_owned(), known); } None => { vaults.remove(vault); } }
    if vaults.is_empty() { file.journals.remove(&key); }
    let bytes = serde_json::to_vec(&file).map_err(|e| e.to_string())?;
    let failed = |e: std::io::Error| format!("Synchronisierungsstand konnte nicht gespeichert werden: {e}");
    fs::create_dir_all(folder).map_err(failed)?;
    let scratch = folder.join(format!("{FILE}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = fs::write(&scratch, bytes).and_then(|()| fs::rename(&scratch, folder.join(FILE)));
    if result.is_err() { let _ = fs::remove_file(&scratch); }
    result.map_err(failed)
}

/// Held while one program syncs; released when dropped (or when the program ends, however it ends).
pub struct Lock { _file: fs::File, path: PathBuf }

impl std::fmt::Debug for Lock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Lock({})", self.path.display()) }
}

/// `None` while another program (or another sync in this one) holds it.
pub fn try_lock(folder: &Path) -> Result<Option<Lock>> {
    let failed = |e: std::io::Error| format!("Synchronisierung konnte nicht gesperrt werden: {e}");
    fs::create_dir_all(folder).map_err(failed)?;
    let path = folder.join(LOCK);
    let file = fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Lock { _file: file, path })),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(failed(e)),
    }
}

/// The lock, or `BUSY` as the error.
pub fn lock(folder: &Path) -> Result<Lock> { try_lock(folder)?.ok_or_else(|| BUSY.to_owned()) }

/// SHA-256 of the value's canonical text (keys sorted, whole numbers written as integers: `1.0` and `1` are the same,
/// as `sync::same_sync_value` compares them). Equal in every program that uses it.
pub fn fingerprint(value: &Value) -> String {
    let mut text = String::new();
    canonical(value, &mut text);
    Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The fingerprint of a snapshot's database part (`tables` and `settings`, as `Store::sync_snapshot` has them): what a
/// sync writes into the database and `Known::database` remembers. Anything else in the snapshot does not count.
pub fn database_fingerprint(snapshot: &Value) -> String {
    fingerprint(&serde_json::json!({"schema": 12, "tables": snapshot["tables"], "settings": snapshot["settings"]}))
}

fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 { out.push(','); }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                canonical(&map[key], out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 { out.push(','); }
                canonical(item, out);
            }
            out.push(']');
        }
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0 => out.push_str(&(f as i64).to_string()),
            _ => out.push_str(&n.to_string()),
        },
        other => out.push_str(&other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Temp(PathBuf);
    impl Temp { fn new() -> Self { let p = std::env::temp_dir().join(format!("journal-core-sync-state-{}", uuid::Uuid::new_v4())); fs::create_dir(&p).unwrap(); Self(p) } }
    impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn kept_per_journal_and_vault_and_unreadable_means_none() {
        let data = Temp::new();
        let (one, two) = (data.0.join("one"), data.0.join("two"));
        fs::create_dir(&one).unwrap(); fs::create_dir(&two).unwrap();
        assert_eq!(read(&data.0, &one, "v").unwrap(), None);
        let known = Known { id: Some("file".into()), etag: Some("\"1\"".into()), database: "abc".into(), extras: None, base: "{\"version\":1}".into() };
        write(&data.0, &one, "v", Some(known.clone())).unwrap();
        assert_eq!(read(&data.0, &one, "v").unwrap(), Some(known.clone()));
        // The same folder by another spelling is the same journal; another journal or vault knows nothing.
        assert_eq!(read(&data.0, &one.join("..").join("one"), "v").unwrap(), Some(known.clone()));
        assert_eq!(read(&data.0, &two, "v").unwrap(), None);
        assert_eq!(read(&data.0, &one, "w").unwrap(), None);
        write(&data.0, &two, "v", Some(Known { base: "b".into(), ..Default::default() })).unwrap();
        write(&data.0, &one, "v", None).unwrap();
        assert_eq!(read(&data.0, &one, "v").unwrap(), None);
        assert_eq!(read(&data.0, &two, "v").unwrap().unwrap().base, "b");
        let leftovers = fs::read_dir(&data.0).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".tmp")).count();
        assert_eq!(leftovers, 0);
        fs::write(data.0.join(FILE), "kaputt").unwrap();
        assert_eq!(read(&data.0, &two, "v").unwrap(), None);
        // The app writes it as JSON with camelCase keys; missing optional fields are fine.
        fs::write(data.0.join(FILE), json!({"journals": {journal_key(&one): {"v": {"base": "x", "etag": "\"2\""}}}}).to_string()).unwrap();
        assert_eq!(read(&data.0, &one, "v").unwrap(), Some(Known { etag: Some("\"2\"".into()), base: "x".into(), ..Default::default() }));
    }

    #[test]
    fn one_sync_at_a_time() {
        let data = Temp::new();
        let first = lock(&data.0).unwrap();
        assert!(try_lock(&data.0).unwrap().is_none());
        assert_eq!(lock(&data.0).unwrap_err(), BUSY);
        drop(first);
        assert!(try_lock(&data.0).unwrap().is_some());
    }

    #[test]
    fn fingerprints_ignore_key_order_and_whole_floats() {
        assert_eq!(fingerprint(&json!({"a": 1, "b": [1, {"c": null}]})), fingerprint(&serde_json::from_str::<Value>(r#"{"b":[1.0,{"c":null}],"a":1}"#).unwrap()));
        assert_ne!(fingerprint(&json!({"a": 1})), fingerprint(&json!({"a": 2})));
        assert_ne!(fingerprint(&json!({"a": 1.5})), fingerprint(&json!({"a": 1})));
        assert_ne!(fingerprint(&json!({"a": "1"})), fingerprint(&json!({"a": 1})));
        assert_eq!(fingerprint(&json!({})).len(), 64);
        // Only the database's part counts: the app's mail accounts, pictures and a later client's extras do not.
        let db = json!({"schema": 12, "tables": {"days": {}}, "settings": {"period-data": {}}});
        let full = json!({"schema": 13, "tables": {"days": {}}, "settings": {"period-data": {}}, "images": {"a": "x"}, "mailAccounts": {}, "later": 1});
        assert_eq!(database_fingerprint(&db), database_fingerprint(&full));
        assert_eq!(database_fingerprint(&db), fingerprint(&db));
    }
}
