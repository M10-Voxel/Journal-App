//! The Google sign-in and the device key, in the same files as the Journal app (`src-tauri/src/drive.rs`): both in the
//! app's data folder (Tauri's `app_data_dir`, `%APPDATA%\de.journal.local`), protected by Windows for this user (DPAPI).
//! With the app installed and connected, J-TerminaL uses its connection and key; connected here, the app finds them.
//! On Linux and macOS (where the Journal app does not run) the files are sealed with AES-GCM under a key of their own,
//! kept in the system keychain (macOS Keychain, the Secret Service of GNOME/KDE on Linux): signed in per device.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, String>;

const CREDENTIALS: &str = "drive.credentials";
const KEY: &str = "drive.key";

/// The app's `mail::Secret`; every field kept as it was read.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Secret {
    #[serde(default)] pub password: String,
    #[serde(default)] pub client_secret: String,
    #[serde(default)] pub access_token: String,
    #[serde(default)] pub refresh_token: String,
    /// Unix seconds.
    #[serde(default)] pub expires: i64,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Credentials { pub client: String, pub secret: Secret }

impl Credentials {
    pub fn connected(&self) -> bool { !self.secret.refresh_token.is_empty() }
}

/// The app's data folder, where the Drive files lie. `data`: a test profile (`--data`) keeps them there instead.
pub fn folder(data: Option<&Path>) -> Option<PathBuf> {
    if let Some(data) = data { return Some(data.to_path_buf()); }
    if cfg!(windows) {
        std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(|base| PathBuf::from(base).join(journal_core::vault::IDENTIFIER))
    } else {
        journal_core::vault::app_data_folder()
    }
}

#[derive(Clone, Debug)]
pub struct Store { folder: PathBuf }

impl Store {
    pub fn new(folder: PathBuf) -> Self { Self { folder } }

    /// The app's data folder (also where the sync memory shared with the app lies).
    pub fn folder(&self) -> &Path { &self.folder }

    pub fn credentials(&self) -> Result<Credentials> {
        match std::fs::read(self.folder.join(CREDENTIALS)) {
            Ok(bytes) => serde_json::from_slice(&protect(&bytes, false)?).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Credentials::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save_credentials(&self, credentials: &Credentials) -> Result<()> {
        let bytes = protect(&serde_json::to_vec(credentials).map_err(|e| e.to_string())?, true)?;
        self.write(CREDENTIALS, &bytes).map_err(|e| format!("Google-Drive-Zugangsdaten konnten nicht gespeichert werden: {e}"))
    }

    pub fn forget_credentials(&self) -> Result<()> { self.remove(CREDENTIALS) }

    pub fn key(&self) -> Result<Option<String>> {
        match std::fs::read(self.folder.join(KEY)) {
            Ok(bytes) => String::from_utf8(protect(&bytes, false)?).map(Some).map_err(|_| "Gespeicherter Geräteschlüssel ist beschädigt".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Keeps the key (its canonical text) on this device for the automatic sync.
    pub fn save_key(&self, key: &str) -> Result<()> {
        if key.len() < 16 || key.len() > 200 || !key.chars().all(|c| c.is_ascii_alphanumeric() || "+/=-_".contains(c)) {
            return Err("Ungültiger Geräteschlüssel".into());
        }
        let bytes = protect(key.as_bytes(), true)?;
        self.write(KEY, &bytes).map_err(|e| format!("Geräteschlüssel konnte nicht gespeichert werden: {e}"))
    }

    pub fn forget_key(&self) -> Result<()> { self.remove(KEY) }

    /// Written beside and then moved over, under a name of its own (the app uses `drive.tmp` at the same time).
    fn write(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        let scratch = self.folder.join(format!("{name}.{}.j-terminal.tmp", uuid::Uuid::new_v4().simple()));
        let result = std::fs::write(&scratch, bytes).and_then(|()| std::fs::rename(&scratch, self.folder.join(name)));
        if result.is_err() { let _ = std::fs::remove_file(&scratch); }
        result
    }

    fn remove(&self, name: &str) -> Result<()> {
        match std::fs::remove_file(self.folder.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// DPAPI: the blob is bound to this Windows user, as the app's `mail::secrets::protect` (no extra entropy).
#[cfg(windows)]
pub fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB}};
    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(bytes.len()).map_err(|_| "Zugangsdaten zu groß")?, pbData: bytes.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    use std::ptr::{null, null_mut};
    let done = unsafe {
        if encrypt { CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) }
        else { CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output) }
    };
    if done == 0 || output.pbData.is_null() { return Err("Windows konnte die Zugangsdaten nicht schützen oder entsperren".into()); }
    let result = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe { LocalFree(output.pbData.cast()); }
    Ok(result)
}

#[cfg(not(windows))]
pub fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let key = keychain_key(encrypt)?.ok_or("Die Zugangsdaten gehören zu einem anderen Schlüsselbund und lassen sich hier nicht entsperren")?;
    if encrypt { seal(&key, bytes) } else { open(&key, bytes) }
}

/// The sealing key from the system keychain; made (only when something is to be sealed) when there is none yet.
#[cfg(not(windows))]
fn keychain_key(make: bool) -> Result<Option<[u8; 32]>> {
    use base64::Engine;
    // Tests never touch the system's keychain.
    if cfg!(test) { return Ok(Some([0x5a; 32])); }
    let unavailable = |e: keyring::Error| format!("Der Schlüsselbund des Systems ist nicht erreichbar: {e}");
    let entry = keyring::Entry::new(journal_core::vault::IDENTIFIER, KEYCHAIN_USER).map_err(unavailable)?;
    match entry.get_password() {
        Ok(text) => {
            let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim()).map_err(|_| "Schlüssel im Schlüsselbund ist beschädigt")?;
            Ok(Some(bytes.try_into().map_err(|_| "Schlüssel im Schlüsselbund ist beschädigt")?))
        }
        Err(keyring::Error::NoEntry) if make => {
            let mut key = [0u8; 32];
            ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut key).map_err(|_| "Kein Zufall verfügbar")?;
            entry.set_password(&base64::engine::general_purpose::STANDARD.encode(key)).map_err(unavailable)?;
            Ok(Some(key))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(unavailable(e)),
    }
}

#[cfg(not(windows))]
const KEYCHAIN_USER: &str = "j-terminal-drive";
/// Marks a sealed file (and its format) before the nonce and the AES-GCM text.
#[cfg_attr(windows, allow(dead_code))]
const SEALED: &[u8] = b"JT-SEAL1";

/// AES-256-GCM with a fresh nonce: `SEALED`, the nonce, then text and tag.
#[cfg_attr(windows, allow(dead_code))]
fn seal(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>> {
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
    let failed = |_| "Zugangsdaten konnten nicht verschlüsselt werden".to_string();
    let sealing = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).map_err(failed)?);
    let mut nonce = [0u8; NONCE_LEN];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut nonce).map_err(failed)?;
    let mut text = bytes.to_vec();
    sealing.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(SEALED), &mut text).map_err(failed)?;
    Ok([SEALED, &nonce, &text].concat())
}

#[cfg_attr(windows, allow(dead_code))]
fn open(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>> {
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
    let broken = || "Gespeicherte Zugangsdaten sind beschädigt oder gehören zu einem anderen Schlüssel".to_string();
    let rest = bytes.strip_prefix(SEALED).filter(|rest| rest.len() >= NONCE_LEN).ok_or_else(broken)?;
    let (nonce, text) = rest.split_at(NONCE_LEN);
    let opening = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).map_err(|_| broken())?);
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| broken())?;
    let mut text = text.to_vec();
    let plain = opening.open_in_place(nonce, Aad::from(SEALED), &mut text).map_err(|_| broken())?;
    Ok(plain.to_vec())
}

/// Puts `text` on the clipboard (copying the device key).
#[cfg(windows)]
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    use windows_sys::Win32::System::{DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData}, Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE}};
    use windows_sys::Win32::Foundation::GlobalFree;
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let failed = || "Zwischenablage nicht verfügbar.".to_string();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return Err(failed()); }
        let result = (|| {
            EmptyClipboard();
            let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if memory.is_null() { return Err(failed()); }
            let target = GlobalLock(memory) as *mut u16;
            if target.is_null() { GlobalFree(memory); return Err(failed()); }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
            GlobalUnlock(memory);
            if SetClipboardData(CF_UNICODETEXT, memory).is_null() { GlobalFree(memory); return Err(failed()); }
            Ok(())
        })();
        CloseClipboard();
        result
    }
}

/// Linux and macOS: the clipboard stays with this process (X11/Wayland hand it out on request), so it is kept.
#[cfg(not(windows))]
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    use std::sync::{Mutex, OnceLock};
    static CLIPBOARD: OnceLock<Mutex<Option<arboard::Clipboard>>> = OnceLock::new();
    let failed = |_| "Zwischenablage nicht verfügbar.".to_string();
    let mut clipboard = CLIPBOARD.get_or_init(|| Mutex::new(None)).lock().map_err(|_| "Zwischenablage nicht verfügbar.".to_string())?;
    if clipboard.is_none() { *clipboard = Some(arboard::Clipboard::new().map_err(failed)?); }
    clipboard.as_mut().map_or(Ok(()), |clipboard| clipboard.set_text(text).map_err(failed))
}

#[cfg(test)]
mod sealing {
    use super::*;

    #[test]
    fn sealed_bytes_open_only_with_their_key() {
        let key = [7u8; 32];
        let sealed = seal(&key, b"refresh-token").unwrap();
        assert!(sealed.starts_with(SEALED));
        assert!(!sealed.windows(13).any(|part| part == b"refresh-token"), "Never in plain text.");
        assert_ne!(sealed, seal(&key, b"refresh-token").unwrap(), "A fresh nonce each time.");
        assert_eq!(open(&key, &sealed).unwrap(), b"refresh-token");
        assert!(open(&[8u8; 32], &sealed).is_err());
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(open(&key, &changed).is_err());
        assert!(open(&key, b"JT-SEAL1short").is_err());
        assert!(open(&key, b"plain").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_and_key_round_trip_protected_in_a_test_folder() {
        let folder = std::env::temp_dir().join(format!("j-terminal-drive-secrets-{}", uuid::Uuid::new_v4()));
        let store = Store::new(folder.join("app-data"));
        assert_eq!(store.credentials().unwrap(), Credentials::default());
        assert_eq!(store.key().unwrap(), None);
        let credentials = Credentials { client: "test.apps.googleusercontent.com".into(), secret: Secret { refresh_token: "test-token".into(), ..Default::default() } };
        store.save_credentials(&credentials).unwrap();
        let raw = std::fs::read(folder.join("app-data").join(CREDENTIALS)).unwrap();
        assert!(!raw.windows(10).any(|part| part == b"test-token"), "Never in plain text.");
        assert_eq!(store.credentials().unwrap(), credentials);
        assert!(store.credentials().unwrap().connected());
        // The app's own file (written by its serde of the same structs) reads the same.
        let app = serde_json::json!({"client": "c.apps.googleusercontent.com", "secret": {"password": "", "clientSecret": "s", "accessToken": "a", "refreshToken": "r", "expires": 5}});
        std::fs::write(folder.join("app-data").join(CREDENTIALS), protect(app.to_string().as_bytes(), true).unwrap()).unwrap();
        assert_eq!(store.credentials().unwrap().secret.client_secret, "s");
        store.save_key("AQgPFh0kKzI5QEdOVVxjanF4f4aNlJuiqbC3vsXM09o=").unwrap();
        assert_eq!(store.key().unwrap().as_deref(), Some("AQgPFh0kKzI5QEdOVVxjanF4f4aNlJuiqbC3vsXM09o="));
        assert!(store.save_key("kurz").is_err());
        store.forget_key().unwrap();
        store.forget_key().unwrap();
        assert_eq!(store.key().unwrap(), None);
        store.forget_credentials().unwrap();
        assert!(!store.credentials().unwrap().connected());
        let leftovers: Vec<_> = std::fs::read_dir(folder.join("app-data")).unwrap().collect();
        assert!(leftovers.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
