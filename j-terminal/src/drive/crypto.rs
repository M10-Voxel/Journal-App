//! The device key and the cloud file's encryption, as the Journal app's `src/sync/crypto.ts` and `deviceKey.ts`:
//! AES-256-GCM with a random 12-byte IV, the envelope `{"version":1,"iv":…,"cipher":…}` (standard base64, the tag
//! appended to the cipher as WebCrypto does), and the vault id as the hex SHA-256 of the key's 32 bytes.
use base64::{engine::general_purpose::{STANDARD, STANDARD_NO_PAD}, Engine};
use ring::{aead, digest, rand::{SecureRandom, SystemRandom}};
use serde_json::{json, Value};

pub type Result<T> = std::result::Result<T, String>;

pub const INVALID_KEY: [&str; 2] = [
    "Ungültiger Geräteschlüssel. Füge den vollständigen, von Journal erzeugten Schlüssel ein (normalerweise 44 Zeichen). Dieses Feld ist kein Passwort. Verwende den ursprünglichen Schlüssel vom ersten Gerät; erzeuge für bestehende Cloud-Daten keinen neuen.",
    "Invalid device key. Paste the complete key Journal generated (usually 44 characters). This field is not a password. Use the original key from the first device; do not generate a new one for existing cloud data.",
];

/// The key's bytes from its text: spaces, zero-width characters and URL-safe letters are forgiven, a mistyped last
/// character (non-canonical padding bits) is not. Errors are the German text; the settings translate it.
pub fn parse_device_key(text: &str) -> Result<[u8; 32]> {
    let invalid = || INVALID_KEY[0].to_string();
    let normalized: String = text.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '\u{200B}'..='\u{200D}' | '\u{FEFF}'))
        .map(|c| match c { '-' => '+', '_' => '/', c => c }).collect();
    let body = normalized.strip_suffix('=').unwrap_or(&normalized);
    if body.len() != 43 || !body.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/') { return Err(invalid()); }
    let bytes = STANDARD_NO_PAD.decode(body).map_err(|_| invalid())?;
    if STANDARD_NO_PAD.encode(&bytes) != body { return Err(invalid()); }
    bytes.try_into().map_err(|_| invalid())
}

/// A new device key as the app makes one (32 random bytes, standard base64 with padding).
pub fn generate_device_key() -> Result<String> {
    let mut bytes = [0u8; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| "Zufallszahlen nicht verfügbar".to_string())?;
    Ok(STANDARD.encode(bytes))
}

/// The canonical text of a key (what is kept on the device).
pub fn canonical(bytes: &[u8; 32]) -> String { STANDARD.encode(bytes) }

pub struct Keys { key: aead::LessSafeKey, pub vault: String }

impl Keys {
    pub fn new(bytes: &[u8; 32]) -> Self {
        let hash = digest::digest(&digest::SHA256, bytes);
        let vault = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, bytes).expect("32 bytes"));
        Self { key, vault }
    }

    pub fn from_text(text: &str) -> Result<Self> { Ok(Self::new(&parse_device_key(text)?)) }

    pub fn encrypt(&self, data: &Value) -> Result<String> {
        let mut iv = [0u8; 12];
        SystemRandom::new().fill(&mut iv).map_err(|_| "Zufallszahlen nicht verfügbar".to_string())?;
        self.encrypt_with(data, iv)
    }

    fn encrypt_with(&self, data: &Value, iv: [u8; 12]) -> Result<String> {
        let mut buffer = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        self.key.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(iv), aead::Aad::empty(), &mut buffer)
            .map_err(|_| "Verschlüsselung fehlgeschlagen".to_string())?;
        Ok(json!({ "version": 1, "iv": STANDARD.encode(iv), "cipher": STANDARD.encode(buffer) }).to_string())
    }

    pub fn decrypt(&self, data: &str) -> Result<Value> {
        let envelope: Value = serde_json::from_str(data).map_err(|_| "Unbekanntes Cloud-Format.".to_string())?;
        let (Some(1), Some(iv), Some(cipher)) = (envelope["version"].as_i64(), envelope["iv"].as_str(), envelope["cipher"].as_str()) else {
            return Err("Unbekanntes Cloud-Format.".into());
        };
        let failed = || "Cloud-Daten konnten nicht entschlüsselt werden. Geräteschlüssel prüfen.".to_string();
        let iv: [u8; 12] = STANDARD.decode(iv).map_err(|_| failed())?.try_into().map_err(|_| failed())?;
        let mut buffer = STANDARD.decode(cipher).map_err(|_| failed())?;
        let plain = self.key.open_in_place(aead::Nonce::assume_unique_for_key(iv), aead::Aad::empty(), &mut buffer).map_err(|_| failed())?;
        serde_json::from_slice(plain).map_err(|_| failed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with Node's WebCrypto exactly as the app's crypto.ts does it (key bytes i*7+1, IV bytes i+100).
    const KEY: &str = "AQgPFh0kKzI5QEdOVVxjanF4f4aNlJuiqbC3vsXM09o=";
    const ENVELOPE: &str = r#"{"version":1,"iv":"ZGVmZ2hpamtsbW5v","cipher":"bAuYtJQ4CynwVV0ySef+XK6Uek4N3Cr4OJn4Y9+rblnOattW+P+otZ5boOmsnSLTh+rzYSc/zdrAMCbUiOFd0F0ffygG/gxsOIQkzH0nwP2J4QWXFfL0LobwPWsFXyWv/iPImpEGU7zYPBzdrEf5Hq9mEDaQtqMXUA=="}"#;
    const VAULT: &str = "8c731c199b130cb096cae9129de0680c61e60606ed5c3ba72ebac58ad6af6df3";

    #[test]
    fn reads_what_the_app_encrypted_and_names_the_same_vault() {
        let keys = Keys::from_text(KEY).unwrap();
        assert_eq!(keys.vault, VAULT);
        let data = keys.decrypt(ENVELOPE).unwrap();
        assert_eq!(data["text"], "Grüße 👋");
        assert_eq!(data["schema"], 13);
        // The same IV gives the app's bytes: the format is the same, not only readable.
        let envelope: Value = serde_json::from_str(&keys.encrypt_with(&data, std::array::from_fn(|i| i as u8 + 100)).unwrap()).unwrap();
        assert_eq!(keys.decrypt(&envelope.to_string()).unwrap(), data);
        assert_eq!(envelope["iv"], "ZGVmZ2hpamtsbW5v");
    }

    #[test]
    fn round_trips_with_fresh_ivs_and_refuses_another_key() {
        let keys = Keys::from_text(&generate_device_key().unwrap()).unwrap();
        let data = json!({"a": [1, 2, {"b": null}]});
        let (one, two) = (keys.encrypt(&data).unwrap(), keys.encrypt(&data).unwrap());
        assert_ne!(one, two);
        assert_eq!(keys.decrypt(&one).unwrap(), data);
        let other = Keys::from_text(KEY).unwrap();
        assert!(other.decrypt(&one).unwrap_err().contains("Geräteschlüssel prüfen"));
        assert!(keys.decrypt(r#"{"version":2,"iv":"","cipher":""}"#).unwrap_err().contains("Unbekanntes"));
    }

    #[test]
    fn device_keys_forgive_formatting_but_not_typos() {
        let bytes = parse_device_key(KEY).unwrap();
        assert_eq!(canonical(&bytes), KEY);
        let spaced = format!(" {} \n{}\u{200B}", &KEY[..20], &KEY[20..43]);
        assert_eq!(parse_device_key(&spaced).unwrap(), bytes);
        let url_safe = KEY.replace('+', "-").replace('/', "_");
        assert_eq!(parse_device_key(&url_safe).unwrap(), bytes);
        assert!(parse_device_key(&KEY[..40]).is_err());
        assert!(parse_device_key("mein Passwort").is_err());
        // The last character carries two padding bits: a neighbour letter decodes to the same bytes but is refused.
        let typo = format!("{}p=", &KEY[..42]);
        assert!(parse_device_key(&typo).is_err());
        assert_eq!(generate_device_key().unwrap().len(), 44);
    }
}
