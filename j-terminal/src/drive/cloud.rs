//! Google Drive, as the app's `src-tauri/src/drive.rs` and `mail/oauth.rs`: one file `journal-<vault>.json` in the
//! app-data space, read and written with its version (ETag) so that nobody overwrites a newer cloud state; the sign-in
//! in the browser (PKCE, the same loopback port as the app) and the renewal of its token.
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpListener, sync::atomic::{AtomicBool, Ordering}, time::{Duration, Instant}};
use super::secrets::{self, Credentials, Secret};

pub type Result<T> = std::result::Result<T, String>;

pub const GOOGLE: &str = "https://www.googleapis.com";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const REDIRECT: &str = "http://localhost:42813/";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";
const LIMIT: u64 = 250_000_000;
pub const CONSOLE: &str = "https://console.cloud.google.com/apis/credentials";

/// The cloud file: its id, version and (when read) its encrypted contents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remote { pub id: Option<String>, pub etag: Option<String>, pub data: Option<String> }

/// What a sync needs of the cloud; the tests put a file in memory behind it.
pub trait Cloud {
    /// The file's id and version only: one request when the id is known.
    fn probe(&mut self, vault: &str, id: Option<&str>) -> Result<Remote>;
    fn read(&mut self, vault: &str) -> Result<Remote>;
    /// Writes (or creates) the file and returns its id and new version.
    fn write(&mut self, vault: &str, id: Option<&str>, etag: Option<&str>, data: String) -> Result<Remote>;
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("J-TerminaL")
        .build()
        .into()
}

type Response = ureq::http::Response<ureq::Body>;

fn checked(mut response: Response) -> Result<Response> {
    if response.status().is_success() { return Ok(response); }
    let status = response.status().as_u16();
    // Only Google's structured error fields are read; headers and tokens are never shown.
    let body = response.body_mut().with_config().limit(65_536).read_to_string().unwrap_or_default();
    Err(drive_error(status, &body))
}

pub fn drive_error(status: u16, body: &str) -> String {
    if status == 412 { return "Der Cloud-Stand hat sich geändert. Bitte erneut synchronisieren.".into(); }
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let error = &value["error"];
    let reasons: Vec<&str> = error["errors"].as_array().into_iter().flatten()
        .chain(error["details"].as_array().into_iter().flatten())
        .filter_map(|item| item["reason"].as_str()).collect();
    let has = |codes: &[&str]| reasons.iter().any(|reason| codes.contains(reason));
    const KNOWN: &[&str] = &["accessNotConfigured", "SERVICE_DISABLED", "API_DISABLED", "insufficientPermissions", "ACCESS_TOKEN_SCOPE_INSUFFICIENT",
        "storageQuotaExceeded", "domainPolicy", "ORG_RESTRICTION_VIOLATION", "rateLimitExceeded", "userRateLimitExceeded", "dailyLimitExceeded",
        "RATE_LIMIT_EXCEEDED", "insufficientFilePermissions", "appNotAuthorizedToFile"];
    let hint = if has(&["accessNotConfigured", "SERVICE_DISABLED", "API_DISABLED"]) {
        "Die Google Drive API ist im Projekt deiner Client-ID deaktiviert oder noch nicht aktiviert. In Google Cloud im richtigen Projekt unter APIs & Dienste → Bibliothek → Google Drive API aktivieren. Danach kurz warten und erneut synchronisieren."
    } else if has(&["insufficientPermissions", "ACCESS_TOKEN_SCOPE_INSUFFICIENT"]) {
        "Die Drive-Berechtigung fehlt. Die Verbindung trennen und erneut mit Google Drive verbinden; dabei den Zugriff auf die App-Daten erlauben."
    } else if has(&["storageQuotaExceeded"]) {
        "Dein Google-Speicher ist voll. Speicherplatz freigeben und erneut synchronisieren."
    } else if has(&["domainPolicy", "ORG_RESTRICTION_VIOLATION"]) {
        "Eine Richtlinie deines Google-Workspace-Kontos blockiert den Zugriff. Die Freigabe muss durch die Kontoverwaltung erfolgen."
    } else if has(&["rateLimitExceeded", "userRateLimitExceeded", "dailyLimitExceeded", "RATE_LIMIT_EXCEEDED"]) || status == 429 {
        "Das Google-Anfragelimit ist erreicht. Später erneut versuchen und gegebenenfalls die Drive-API-Kontingente im Google-Projekt prüfen."
    } else if has(&["insufficientFilePermissions", "appNotAuthorizedToFile"]) {
        "Dieses Google-Konto oder dieser OAuth-Client hat keinen Zugriff auf die Cloud-Datei. Dasselbe Google-Konto und dieselbe Client-ID wie beim ursprünglichen Abgleich verwenden."
    } else if status == 401 {
        "Die Anmeldung ist abgelaufen oder ungültig. Die Verbindung trennen und erneut anmelden."
    } else {
        "Drive-Zugriff fehlgeschlagen. Prüfe im Projekt deiner Client-ID, ob die Google Drive API aktiviert ist; andernfalls die Verbindung trennen und erneut anmelden."
    };
    let code = reasons.first().copied().or_else(|| error["status"].as_str()).unwrap_or("");
    let code: String = code.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(100).collect();
    let mut message = format!("Google Drive: HTTP {status}{}. {hint}", if code.is_empty() { String::new() } else { format!(" ({code})") });
    if !has(KNOWN) && status != 401 && status != 429 {
        if let Some(detail) = error["message"].as_str() {
            let detail: String = detail.chars().filter(|c| !c.is_control()).take(600).collect();
            if !detail.is_empty() { message.push_str(&format!(" Google: {detail}")); }
        }
    }
    message
}

fn valid_vault(vault: &str) -> bool { vault.len() == 64 && vault.chars().all(|c| c.is_ascii_hexdigit()) }
fn valid_file_id(id: &str) -> bool { !id.is_empty() && id.len() <= 200 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') }
fn valid_etag(etag: &str) -> bool { etag.starts_with('"') && etag.ends_with('"') && etag.len() > 2 }

/// Google Drive behind a token. `base`: Google, or a test server.
pub struct Drive { pub base: String, pub token: String, http: ureq::Agent }

impl Drive {
    pub fn new(base: &str, token: String) -> Self { Self { base: base.into(), token, http: agent() } }

    fn get(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        self.http.get(format!("{}{path}", self.base)).header("Authorization", format!("Bearer {}", self.token))
    }

    /// The file's version from Drive v2 (its media download does not reliably carry an ETag).
    fn etag(&self, id: &str) -> Result<String> {
        let mut response = checked(self.get(&format!("/drive/v2/files/{id}")).query("fields", "etag").call().map_err(|_| "Dateiversion konnte nicht gelesen werden")?)?;
        let metadata: Value = response.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).ok_or(()).map_err(|_| "Ungültige Dateimetadaten")?;
        metadata["etag"].as_str().filter(|s| valid_etag(s)).map(str::to_owned).ok_or_else(|| "Google liefert keine gültige Dateiversion; bitte erneut versuchen".into())
    }

    fn find(&self, vault: &str) -> Result<Option<String>> {
        let name = format!("journal-{vault}.json");
        let mut response = checked(self.get("/drive/v3/files").query("spaces", "appDataFolder").query("q", format!("name='{name}' and trashed=false"))
            .query("fields", "files(id),nextPageToken").query("pageSize", "100").call().map_err(|_| "Google Drive ist nicht erreichbar")?)?;
        let list: Value = response.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).ok_or(()).map_err(|_| "Ungültige Drive-Antwort")?;
        let files = list["files"].as_array().ok_or("Ungültige Dateiliste")?;
        if files.len() > 1 || !list["nextPageToken"].is_null() { return Err("Mehrere Cloud-Stände mit derselben Tresor-ID gefunden. Es wurde nichts überschrieben.".into()); }
        files.first().map(|file| file["id"].as_str().filter(|id| valid_file_id(id)).map(str::to_owned).ok_or_else(|| "Datei-ID fehlt".to_string())).transpose()
    }

    pub fn read_file(&self, id: &str) -> Result<(String, String)> {
        let before = self.etag(id)?;
        let mut response = checked(self.get(&format!("/drive/v3/files/{id}")).query("alt", "media").call().map_err(|_| "Download fehlgeschlagen")?)?;
        let data = response.body_mut().with_config().limit(LIMIT).read_to_string().map_err(|_| "Download fehlgeschlagen oder Cloud-Datei zu groß")?;
        if before != self.etag(id)? { return Err("Der Cloud-Stand hat sich während des Downloads geändert. Bitte erneut synchronisieren.".into()); }
        Ok((data, before))
    }

    /// The new version, when Google reports it (the v2 file resource carries its ETag).
    pub fn update_file(&self, id: &str, etag: &str, data: String) -> Result<Option<String>> {
        let mut response = checked(self.http.put(format!("{}/upload/drive/v2/files/{id}?uploadType=media", self.base))
            .header("Authorization", format!("Bearer {}", self.token)).header("If-Match", etag).header("Content-Type", "application/json")
            .send(data).map_err(|_| "Upload fehlgeschlagen")?)?;
        let resource: Value = response.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
        Ok(resource["etag"].as_str().filter(|s| valid_etag(s)).map(str::to_owned))
    }
}

impl Cloud for Drive {
    fn probe(&mut self, vault: &str, id: Option<&str>) -> Result<Remote> {
        if !valid_vault(vault) { return Err("Ungültiger Tresor".into()); }
        if let Some(id) = id.filter(|id| valid_file_id(id)) {
            let response = self.get(&format!("/drive/v2/files/{id}")).query("fields", "etag,labels/trashed").call().map_err(|_| "Google Drive ist nicht erreichbar")?;
            if response.status().as_u16() != 404 {
                let metadata: Value = checked(response)?.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).ok_or(()).map_err(|_| "Ungültige Dateimetadaten")?;
                if metadata["labels"]["trashed"] != json!(true) {
                    let etag = metadata["etag"].as_str().ok_or("Google liefert keine gültige Dateiversion")?;
                    return Ok(Remote { id: Some(id.into()), etag: Some(etag.into()), data: None });
                }
            }
        }
        let Some(id) = self.find(vault)? else { return Ok(Remote::default()) };
        let etag = self.etag(&id)?;
        Ok(Remote { id: Some(id), etag: Some(etag), data: None })
    }

    fn read(&mut self, vault: &str) -> Result<Remote> {
        if !valid_vault(vault) { return Err("Ungültiger Tresor".into()); }
        let Some(id) = self.find(vault)? else { return Ok(Remote::default()) };
        let (data, etag) = self.read_file(&id)?;
        Ok(Remote { id: Some(id), etag: Some(etag), data: Some(data) })
    }

    fn write(&mut self, vault: &str, id: Option<&str>, etag: Option<&str>, data: String) -> Result<Remote> {
        if !valid_vault(vault) || data.len() as u64 > LIMIT { return Err("Ungültige Synchronisierungsdaten".into()); }
        let id = if let Some(id) = id {
            if !valid_file_id(id) { return Err("Ungültige Datei-ID".into()); }
            if let Some(etag) = self.update_file(id, etag.ok_or("Versionsschutz fehlt")?, data)? {
                return Ok(Remote { id: Some(id.into()), etag: Some(etag), data: None });
            }
            id.to_owned()
        } else {
            let boundary = uuid::Uuid::new_v4().simple().to_string();
            let metadata = json!({"name": format!("journal-{vault}.json"), "parents": ["appDataFolder"]});
            let body = format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: application/json\r\n\r\n{data}\r\n--{boundary}--\r\n");
            let mut response = checked(self.http.post(format!("{}/upload/drive/v3/files?uploadType=multipart", self.base))
                .header("Authorization", format!("Bearer {}", self.token)).header("Content-Type", format!("multipart/related; boundary={boundary}"))
                .send(body).map_err(|_| "Upload fehlgeschlagen")?)?;
            let created: Value = response.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).ok_or(()).map_err(|_| "Ungültige Drive-Antwort")?;
            created["id"].as_str().filter(|id| valid_file_id(id)).ok_or("Google liefert keine Datei-ID")?.to_owned()
        };
        let etag = self.etag(&id).ok();
        Ok(Remote { id: Some(id), etag, data: None })
    }
}

fn now() -> i64 { chrono::Utc::now().timestamp() }

/// Asks Google for a token (sign-in or renewal) and keeps it in `secret`.
fn exchange(client: &str, secret: &mut Secret, mut fields: Vec<(&'static str, String)>, endpoint: &str) -> Result<()> {
    fields.push(("client_id", client.to_owned()));
    if !secret.client_secret.is_empty() { fields.push(("client_secret", secret.client_secret.clone())); }
    let mut response = agent().post(endpoint).send_form(fields).map_err(|_| "Anmeldedienst nicht erreichbar")?;
    let failed = "Anmeldung konnte nicht erneuert oder abgeschlossen werden. Client-ID, App-Registrierung und Berechtigungen prüfen; gegebenenfalls erneut anmelden.";
    let mut response = if response.status().is_success() { response } else {
        let status = response.status().as_u16();
        let body = response.body_mut().read_to_string().unwrap_or_default();
        return Err(sign_in_error(status, &body));
    };
    let result: Value = response.body_mut().read_to_string().ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).ok_or(()).map_err(|_| failed)?;
    secret.access_token = result["access_token"].as_str().ok_or("Anmeldedienst lieferte keinen Zugriffstoken")?.to_owned();
    if let Some(refresh) = result["refresh_token"].as_str() { secret.refresh_token = refresh.into(); }
    secret.expires = now() + result["expires_in"].as_i64().unwrap_or(3600) - 120;
    if secret.refresh_token.is_empty() { return Err("Keine dauerhafte Anmeldung erhalten. Offline-Zugriff in der App-Registrierung erlauben und erneut anmelden.".into()); }
    Ok(())
}

/// Why Google refused a sign-in or its renewal, from its answer (`{"error": "invalid_grant", "error_description": …}`):
/// a sign-in that expired or was taken back says so and what to do; anything else names Google's reason.
pub fn sign_in_error(status: u16, body: &str) -> String {
    let answer: Value = serde_json::from_str(body).unwrap_or_default();
    let code = answer["error"].as_str().unwrap_or_default();
    let detail = answer["error_description"].as_str().unwrap_or_default();
    match code {
        "invalid_grant" => "Die Google-Anmeldung ist abgelaufen oder wurde widerrufen (bei einer App im Testbetrieb nach 7 Tagen). In F1 → Synchronisierung die Verbindung trennen und erneut verbinden.".into(),
        "invalid_client" | "unauthorized_client" => format!("Google kennt die Client-ID oder das Client-Secret nicht ({code}). In F1 → Synchronisierung prüfen, ob es der OAuth-Client vom Typ Desktop-App ist, und erneut verbinden."),
        _ => {
            let reason = [code, detail].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(": ");
            let reason = if reason.is_empty() { format!("HTTP {status}") } else { format!("HTTP {status}, {reason}") };
            format!("Anmeldung konnte nicht erneuert oder abgeschlossen werden (Google: {reason}). Client-ID, App-Registrierung und Berechtigungen prüfen; gegebenenfalls erneut anmelden.")
        }
    }
}

/// A valid access token: the stored one while it lasts, else a renewed one (written back, as the app does).
pub fn token(store: &secrets::Store) -> Result<String> {
    let mut credentials = store.credentials()?;
    if !credentials.connected() { return Err("Nicht mit Google Drive verbunden.".into()); }
    if credentials.secret.expires > now() && !credentials.secret.access_token.is_empty() { return Ok(credentials.secret.access_token); }
    let refresh = credentials.secret.refresh_token.clone();
    exchange(&credentials.client, &mut credentials.secret, vec![("grant_type", "refresh_token".into()), ("refresh_token", refresh)], TOKEN)?;
    store.save_credentials(&credentials)?;
    Ok(credentials.secret.access_token)
}

/// Signs in with the browser and keeps the connection (as the app's `drive_connect`). Blocking, up to three minutes;
/// `cancel` stops it.
pub fn connect(store: &secrets::Store, client: &str, client_secret: &str, cancel: &AtomicBool, open: impl Fn(&str)) -> Result<()> {
    if !client.ends_with(".apps.googleusercontent.com") { return Err("Eine Google OAuth-Client-ID für Desktop-Apps eingeben".into()); }
    let mut secret = Secret { client_secret: client_secret.to_owned(), ..Default::default() };
    authorize(client, &mut secret, cancel, open)?;
    store.save_credentials(&Credentials { client: client.to_owned(), secret })
}

fn authorize(client: &str, secret: &mut Secret, cancel: &AtomicBool, open: impl Fn(&str)) -> Result<()> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let listener = TcpListener::bind("127.0.0.1:42813").map_err(|_| "Anmeldeport 42813 ist belegt. Andere laufende Anmeldung schließen und erneut versuchen.")?;
    listener.set_nonblocking(true).map_err(|_| "Lokale Anmeldung konnte nicht vorbereitet werden")?;
    let verifier = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()));
    let state = uuid::Uuid::new_v4().to_string();
    let mut url = url::Url::parse(AUTHORIZE).map_err(|_| "Ungültiger Anmeldedienst")?;
    url.query_pairs_mut().append_pair("client_id", client).append_pair("response_type", "code").append_pair("redirect_uri", REDIRECT)
        .append_pair("state", &state).append_pair("code_challenge", &challenge).append_pair("code_challenge_method", "S256").append_pair("login_hint", "")
        .append_pair("scope", SCOPE).append_pair("access_type", "offline").append_pair("prompt", "consent");
    open(url.as_str());
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(180) {
        if cancel.load(Ordering::SeqCst) { return Err("Anmeldung abgebrochen".into()); }
        match listener.accept() {
            Ok((mut stream, address)) => {
                if !address.ip().is_loopback() { continue; }
                let _ = stream.set_nonblocking(false);
                stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
                stream.set_write_timeout(Some(Duration::from_secs(2))).ok();
                let mut request = [0; 8192];
                let count = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..count]);
                let mut line = request.lines().next().unwrap_or("").split_whitespace();
                let method = line.next();
                let path = line.next().unwrap_or("");
                let callback = url::Url::parse(&format!("http://localhost{path}"));
                let valid = callback.as_ref().ok().is_some_and(|u| method == Some("GET") && u.path() == "/" && u.query_pairs().any(|(key, value)| key == "state" && value == state));
                if !valid { let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"); continue; }
                let callback = callback.expect("checked");
                let body = "Anmeldung empfangen. Du kannst dieses Fenster schliessen und zu J-TerminaL zurueckkehren.";
                let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
                if callback.query_pairs().any(|(key, _)| key == "error") { return Err("Anmeldung wurde von Google abgebrochen oder abgelehnt".into()); }
                let code = callback.query_pairs().find(|(key, _)| key == "code").map(|(_, value)| value.to_string()).ok_or("Anmeldung enthält keinen Autorisierungscode")?;
                return exchange(client, secret, vec![("grant_type", "authorization_code".into()), ("code", code), ("code_verifier", verifier), ("redirect_uri", REDIRECT.into())], TOKEN);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Err("Lokale Anmeldung fehlgeschlagen".into()),
        }
    }
    Err("Die Browseranmeldung hat zu lange gedauert. Bitte erneut versuchen.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server answering `steps` in order: each request must start with its expected line.
    fn server(steps: Vec<(&'static str, u16, String)>) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            for (expected, status, body) in steps {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut request = Vec::new();
                let mut block = [0; 4096];
                loop {
                    let n = socket.read(&mut block).unwrap();
                    assert!(n > 0);
                    request.extend_from_slice(&block[..n]);
                    if let Some(end) = request.windows(4).position(|s| s == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&request[..end]).to_ascii_lowercase();
                        let length: usize = headers.lines().find_map(|line| line.strip_prefix("content-length:").map(|s| s.trim().parse().unwrap())).unwrap_or(0);
                        if request.len() >= end + 4 + length { break; }
                    }
                }
                let request = String::from_utf8(request).unwrap();
                assert!(request.starts_with(expected), "Unexpected request: {}", request.lines().next().unwrap());
                assert!(request.to_ascii_lowercase().contains("authorization: bearer test"));
                if expected.starts_with("PUT") {
                    assert!(request.to_ascii_lowercase().contains("if-match: \"v1\""));
                    assert!(request.ends_with("{\"encrypted\":true}"));
                }
                write!(socket, "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        (base, thread)
    }

    const VAULT: &str = "8c731c199b130cb096cae9129de0680c61e60606ed5c3ba72ebac58ad6af6df3";

    #[test]
    fn reads_with_the_metadata_version_and_writes_only_over_it() {
        let metadata = json!({"etag": "\"v1\""}).to_string();
        let (base, server) = server(vec![
            ("GET /drive/v3/files?spaces=appDataFolder", 200, json!({"files": [{"id": "file"}]}).to_string()),
            ("GET /drive/v2/files/file?fields=etag ", 200, metadata.clone()),
            ("GET /drive/v3/files/file?alt=media ", 200, "{\"cipher\":\"test\"}".into()),
            ("GET /drive/v2/files/file?fields=etag ", 200, metadata.clone()),
            ("PUT /upload/drive/v2/files/file?uploadType=media ", 200, json!({"etag": "\"v2\""}).to_string()),
            ("GET /drive/v2/files/file?fields=etag", 200, json!({"etag": "\"v2\""}).to_string()),
        ]);
        let mut drive = Drive::new(&base, "test".into());
        let remote = drive.read(VAULT).unwrap();
        assert_eq!(remote, Remote { id: Some("file".into()), etag: Some("\"v1\"".into()), data: Some("{\"cipher\":\"test\"}".into()) });
        let written = drive.write(VAULT, Some("file"), Some("\"v1\""), "{\"encrypted\":true}".into()).unwrap();
        assert_eq!(written.etag.as_deref(), Some("\"v2\""));
        assert_eq!(drive.probe(VAULT, Some("file")).unwrap().etag.as_deref(), Some("\"v2\""));
        server.join().unwrap();
    }

    #[test]
    fn a_changed_download_and_a_stale_upload_are_refused() {
        let (base, server) = server(vec![
            ("GET /drive/v2/files/file", 200, json!({"etag": "\"v1\""}).to_string()),
            ("GET /drive/v3/files/file", 200, "{}".into()),
            ("GET /drive/v2/files/file", 200, json!({"etag": "\"v2\""}).to_string()),
            ("PUT /upload/drive/v2/files/file", 412, "{}".into()),
            ("GET /drive/v3/files?spaces", 200, json!({"files": [{"id": "a"}, {"id": "b"}]}).to_string()),
        ]);
        let mut drive = Drive::new(&base, "test".into());
        assert!(drive.read_file("file").unwrap_err().contains("während des Downloads"));
        assert!(drive.update_file("file", "\"v1\"", "{\"encrypted\":true}".into()).unwrap_err().contains("Cloud-Stand hat sich geändert"));
        assert!(drive.read(VAULT).unwrap_err().contains("Mehrere Cloud-Stände"));
        server.join().unwrap();
    }

    #[test]
    fn google_errors_explain_themselves_without_leaking() {
        for reason in ["accessNotConfigured", "SERVICE_DISABLED"] {
            let message = drive_error(403, &json!({"error": {"errors": [{"reason": reason}]}}).to_string());
            assert!(message.contains(reason) && message.contains("Google Drive API") && message.contains("aktivieren"));
        }
        assert!(drive_error(403, &json!({"error": {"details": [{"reason": "ACCESS_TOKEN_SCOPE_INSUFFICIENT"}]}}).to_string()).contains("Verbindung trennen"));
        assert!(drive_error(403, &json!({"error": {"errors": [{"reason": "storageQuotaExceeded"}]}}).to_string()).contains("Speicher ist voll"));
        let fallback = drive_error(403, &json!({"error": {"status": "PERMISSION_DENIED", "message": "A provider diagnosis"}, "access_token": "never-display"}).to_string());
        assert!(fallback.contains("PERMISSION_DENIED") && fallback.contains("A provider diagnosis") && !fallback.contains("never-display"));
        assert!(drive_error(429, "").contains("Anfragelimit"));
        assert!(drive_error(412, "").contains("Cloud-Stand hat sich geändert"));
    }

    #[test]
    fn an_unknown_vault_or_file_id_never_reaches_the_network() {
        let mut drive = Drive::new("http://127.0.0.1:9", "test".into());
        assert!(drive.read("nicht-hex").is_err());
        assert!(drive.write(VAULT, Some("../x"), Some("\"v\""), "{}".into()).unwrap_err().contains("Datei-ID"));
    }
}
