//! German and English copy of the sync page (F1 → Synchronisierung), worded as the app's `DriveSettings`.
use super::settings::Text;

pub const HEADING: Text = ["Google Drive", "Google Drive"];
pub const ABOUT: Text = ["Journal, Kalender, Aktivitäten, Pinnwand, Notizen und Tags zwischen deinen Geräten abgleichen – mit derselben Cloud-Datei wie die Journal-App. Die Daten werden lokal mit deinem Geräteschlüssel verschlüsselt.",
    "Sync the journal, calendar, activities, board, notes and tags between your devices – with the same cloud file as the Journal app. The data is encrypted locally with your device key."];
pub const CONNECTION: Text = ["Verbindung", "Connection"];
pub const CONNECTED: Text = ["Verbunden", "Connected"];
pub const NOT_CONNECTED: Text = ["Nicht verbunden", "Not connected"];
pub const SHARED: Text = ["Anmeldung und Geräteschlüssel teilt J-TerminaL mit der Journal-App auf diesem Gerät.", "J-TerminaL shares the sign-in and the device key with the Journal app on this device."];
pub const CLIENT: Text = ["Google Client-ID", "Google client ID"];
pub const CLIENT_DETAIL: Text = ["OAuth-Client vom Typ Desktop-App; auf allen Geräten dieselbe. Enter zum Eingeben.", "An OAuth client of the Desktop app type; the same on every device. Enter to type it."];
pub const SECRET: Text = ["Client-Secret", "Client secret"];
pub const SECRET_DETAIL: Text = ["Wird nur für die Anmeldung gebraucht und von Windows geschützt gespeichert.", "Only needed to sign in, kept protected by Windows."];
pub const CONNECT: Text = ["Mit Google Drive verbinden", "Connect to Google Drive"];
pub const CONNECT_DETAIL: Text = ["Öffnet die Anmeldung im Browser.", "Opens the sign-in in the browser."];
pub const CONNECT_MISSING: Text = ["Zuerst die Client-ID eingeben.", "Enter the client ID first."];
pub const CONNECTING: Text = ["Anmeldung im Browser läuft … Enter bricht ab.", "Signing in in the browser … Enter cancels."];
pub const CANCEL: Text = ["Anmeldung abbrechen", "Cancel sign-in"];
pub const DISCONNECT: Text = ["Verbindung trennen", "Disconnect"];
pub const DISCONNECT_DETAIL: Text = ["Trennt auch die Journal-App auf diesem Gerät.", "Also disconnects the Journal app on this device."];
pub const CONSOLE: Text = ["Einmalige Google-Einrichtung", "One-time Google setup"];
pub const CONSOLE_DETAIL: Text = ["In Google Cloud die Google Drive API aktivieren, einen OAuth-Client vom Typ Desktop-App erstellen und bei einer App im Testbetrieb dein Konto als Testnutzer eintragen. Enter öffnet die Google Cloud Console.",
    "In Google Cloud, enable the Google Drive API, create an OAuth client of the Desktop app type and, for an app in testing, add your account as a test user. Enter opens the Google Cloud Console."];
pub const KEY_HEADING: Text = ["Geräteschlüssel", "Device key"];
pub const KEY: Text = ["Geräteschlüssel", "Device key"];
pub const KEY_STORED: Text = ["Auf diesem Gerät gespeichert (von Windows geschützt).", "Stored on this device (protected by Windows)."];
pub const KEY_ENTER: Text = ["Geräteschlüssel eingeben", "Enter device key"];
pub const KEY_ENTER_DETAIL: Text = ["Auf allen Geräten denselben von Journal erzeugten Schlüssel verwenden, nicht dein Google-Passwort. Er wird auf diesem Gerät gemerkt.",
    "Use the same key Journal generated on every device, not your Google password. It is remembered on this device."];
pub const KEY_SAVED: Text = ["Geräteschlüssel erkannt und gespeichert.", "Device key recognized and stored."];
pub const GENERATE: Text = ["Neuen Schlüssel erzeugen", "Generate a new key"];
pub const GENERATE_DETAIL: Text = ["Nur für das erste Gerät. Der Schlüssel wird gespeichert und in die Zwischenablage kopiert: sicher aufbewahren und auf jedem Gerät eingeben.",
    "Only for the first device. The key is stored and copied to the clipboard: keep it safe and enter it on every device."];
pub const GENERATED: Text = ["Neuer Schlüssel gespeichert und kopiert. Ohne ihn können die verschlüsselten Drive-Daten nicht wiederhergestellt werden.", "New key stored and copied. Without it the encrypted Drive data cannot be recovered."];
pub const COPY_KEY: Text = ["Schlüssel kopieren", "Copy key"];
pub const COPY_KEY_DETAIL: Text = ["Für ein weiteres Gerät.", "For another device."];
pub const COPIED: Text = ["Schlüssel kopiert.", "Key copied."];
pub const FORGET_KEY: Text = ["Schlüssel auf diesem Gerät vergessen", "Forget the key on this device"];
pub const FORGET_KEY_DETAIL: Text = ["Auch für die Journal-App. Ohne Schlüssel gibt es keine automatische Synchronisierung.", "For the Journal app too. Without a key there is no automatic sync."];
pub const WHEN_HEADING: Text = ["Wann synchronisieren", "When to sync"];
pub const MOMENT: Text = ["Wann synchronisieren", "When to sync"];
pub const MOMENTS: [Text; 5] = [["Nach jeder Speicherung", "After every save"], ["Regelmäßig", "Regularly"], ["Beim Ausblenden des Fensters", "When the window hides"],
    ["Beim Beenden von J-TerminaL", "When J-TerminaL quits"], ["Nur manuell", "Manual only"]];
pub const MOMENT_NOTES: [Text; 5] = [
    ["Kurz nach dem Speichern (gesammelt, höchstens alle 30 Sekunden), auch nach Änderungen der Journal-App; Änderungen der anderen Geräte kommen alle paar Minuten.",
        "Shortly after saving (collected, at most every 30 seconds), also after changes in the Journal app; the other devices' changes arrive every few minutes."],
    ["Im gewählten Abstand; wenn sich nichts geändert hat, kostet das nur eine kurze Anfrage.", "At the chosen interval; when nothing changed it costs only a short request."],
    ["Wenn das Fenster verschwindet (Esc, Fokusverlust) und beim Beenden.", "When the window disappears (Esc, focus loss) and when quitting."],
    ["Beim Beenden mit „> Beenden“ (J-TerminaL wartet bis zu 20 Sekunden).", "When quitting with “> Quit” (J-TerminaL waits up to 20 seconds)."],
    ["Nur mit „Jetzt synchronisieren“.", "Only with “Sync now”."],
];
pub const AT_START: Text = ["Außerdem beim Start von J-TerminaL.", "Also when J-TerminaL starts."];
pub const NEEDS_SETUP: Text = ["Für die automatische Synchronisierung den Geräteschlüssel speichern und mit Google Drive verbinden.", "For the automatic sync, store the device key and connect to Google Drive."];
pub const MINUTES: Text = ["Abstand in Minuten", "Interval in minutes"];
pub const MINUTES_DETAIL: Text = ["2 bis 1440. ←/→ ändern, Ziffern tippen.", "2 to 1440. ←/→ to change, or type digits."];
pub const STATUS_HEADING: Text = ["Status", "Status"];
pub const SYNC_NOW: Text = ["Jetzt synchronisieren", "Sync now"];
pub const SYNCING: Text = ["Synchronisiert …", "Syncing …"];
pub const CONFLICT: Text = ["Widersprüchliche Änderungen – bitte unten auswählen.", "Conflicting changes – please choose below."];
pub const ERROR: Text = ["Fehler:", "Error:"];
pub const LAST_SYNC: Text = ["Zuletzt synchronisiert um", "Last synced at"];
pub const NEVER: Text = ["In dieser Sitzung noch nicht synchronisiert.", "Not synced in this session yet."];
pub const NEXT_TRY: Text = ["Nächster Versuch um", "Next attempt at"];
pub const NOT_READY: Text = ["Zuerst verbinden und den Geräteschlüssel eingeben.", "Connect and enter the device key first."];
pub const STATE: [Text; 4] = [["Bereit", "Ready"], ["Läuft", "Running"], ["Auswahl nötig", "Choice needed"], ["Fehler", "Error"]];
pub const CONFLICTS_HEADING: Text = ["Widersprüchliche Änderungen", "Conflicting changes"];
pub const CONFLICTS_DETAIL: Text = ["Wähle, welche Werte bei den betroffenen Feldern gelten sollen. Unabhängige Änderungen werden zusammengeführt.", "Choose which values apply to the affected fields. Independent changes are merged."];
pub const MORE_CONFLICTS: Text = ["weitere Felder", "more fields"];
pub const LOCAL: Text = ["Hier", "Here"];
pub const CLOUD: Text = ["Cloud", "Cloud"];
pub const MISSING: Text = ["(gelöscht)", "(deleted)"];
pub const TAKE_LOCAL: Text = ["Lokale Werte übernehmen", "Keep local values"];
pub const TAKE_REMOTE: Text = ["Cloud-Werte übernehmen", "Take cloud values"];
pub const REPLACE_HEADING: Text = ["Einen Stand komplett ersetzen", "Replace one side completely"];
pub const UPLOAD: Text = ["Cloud durch lokalen Stand ersetzen", "Replace the cloud with this device"];
pub const UPLOAD_DETAIL: Text = ["Ersetzt den Cloud-Stand für diesen Geräteschlüssel komplett durch dieses Journal. Nur in der Cloud vorhandene Einträge werden entfernt.",
    "Replaces the cloud state for this device key completely with this journal. Entries only in the cloud are removed."];
pub const DOWNLOAD: Text = ["Lokalen Stand durch Cloud ersetzen", "Replace this device with the cloud"];
pub const DOWNLOAD_DETAIL: Text = ["Ersetzt das Journal auf diesem Gerät komplett durch den Cloud-Stand. Der bisherige lokale Stand wird gesichert.",
    "Replaces the journal on this device completely with the cloud state. The previous local state is backed up."];
pub const RESTORE: Text = ["Letzten lokalen Stand vor dem Abgleich wiederherstellen", "Restore the local state before the last sync"];
pub const RESTORE_DETAIL: Text = ["Holt das Journal zurück, wie es vor der letzten übernommenen Synchronisierung war.", "Brings back the journal as it was before the last applied sync."];
pub const RESTORED: Text = ["Lokaler Stand wiederhergestellt.", "Local state restored."];
pub const CONFIRM: Text = ["Zum Bestätigen erneut Enter drücken.", "Press Enter again to confirm."];
pub const NO_JOURNAL: Text = ["Kein Journal geöffnet: nichts zu synchronisieren.", "No journal open: nothing to sync."];

/// The engine's messages are German (as the app's Rust side); in English they are translated piece by piece, so a
/// composed message (an HTTP status with its hint) is translated too.
const MESSAGES: &[(&str, &str)] = &[
    ("Lokale Daten wurden während der Synchronisierung geändert. Erneut versuchen.", "Local data changed during the sync. Try again."),
    ("Inkompatibler Cloud-Stand", "Incompatible cloud state"),
    ("Der Cloud-Stand enthält ungültige Verknüpfungen. Es wurde nichts übernommen.", "The cloud state contains invalid links. Nothing was applied."),
    ("Der Cloud-Stand hat sich geändert. Bitte erneut synchronisieren.", "The cloud state changed. Please sync again."),
    ("Der Cloud-Stand hat sich während des Downloads geändert. Bitte erneut synchronisieren.", "The cloud state changed during the download. Please sync again."),
    ("Mehrere Cloud-Stände mit derselben Tresor-ID gefunden. Es wurde nichts überschrieben.", "Several cloud states with the same vault id found. Nothing was overwritten."),
    ("Die bisherige Cloud-Datei fehlt. Zum Schutz vor Datenverlust wurde nichts gelöscht.", "The previous cloud file is missing. To protect against data loss nothing was deleted."),
    ("Kein Cloud-Stand vorhanden.", "No cloud state yet."),
    ("Unbekanntes Cloud-Format.", "Unknown cloud format."),
    ("Cloud-Daten konnten nicht entschlüsselt werden. Geräteschlüssel prüfen.", "Cloud data could not be decrypted. Check the device key."),
    ("Unbekanntes Synchronisierungsformat. Beide Geräte aktualisieren.", "Unknown sync format. Update both devices."),
    ("Kein Geräteschlüssel: in den Einstellungen eingeben oder auf diesem Gerät merken.", "No device key: enter it in the settings or remember it on this device."),
    ("Nicht mit Google Drive verbunden.", "Not connected to Google Drive."),
    ("Noch kein lokaler Sync-Sicherungsstand vorhanden", "No local sync backup yet"),
    ("Kein Journal geöffnet.", "No journal open."),
    ("Google Drive ist nicht erreichbar", "Google Drive is unreachable"),
    ("Download fehlgeschlagen oder Cloud-Datei zu groß", "Download failed or the cloud file is too large"),
    ("Download fehlgeschlagen", "Download failed"),
    ("Upload fehlgeschlagen", "Upload failed"),
    ("Anmeldedienst nicht erreichbar", "Sign-in service unreachable"),
    ("Anmeldung konnte nicht erneuert oder abgeschlossen werden. Client-ID, App-Registrierung und Berechtigungen prüfen; gegebenenfalls erneut anmelden.",
        "The sign-in could not be renewed or completed. Check the client ID, app registration and permissions; sign in again if needed."),
    ("Anmeldung konnte nicht erneuert oder abgeschlossen werden (Google: ", "The sign-in could not be renewed or completed (Google: "),
    ("). Client-ID, App-Registrierung und Berechtigungen prüfen; gegebenenfalls erneut anmelden.", "). Check the client ID, app registration and permissions; sign in again if needed."),
    ("Die Google-Anmeldung ist abgelaufen oder wurde widerrufen (bei einer App im Testbetrieb nach 7 Tagen). In F1 → Synchronisierung die Verbindung trennen und erneut verbinden.",
        "The Google sign-in expired or was revoked (after 7 days for an app in testing). In F1 → Sync, disconnect and connect again."),
    ("Google kennt die Client-ID oder das Client-Secret nicht (", "Google does not know the client ID or client secret ("),
    ("). In F1 → Synchronisierung prüfen, ob es der OAuth-Client vom Typ Desktop-App ist, und erneut verbinden.", "). In F1 → Sync, check that it is the OAuth client of the Desktop app type, and connect again."),
    ("Keine dauerhafte Anmeldung erhalten. Offline-Zugriff in der App-Registrierung erlauben und erneut anmelden.", "No lasting sign-in received. Allow offline access in the app registration and sign in again."),
    ("Eine Google OAuth-Client-ID für Desktop-Apps eingeben", "Enter a Google OAuth client ID for desktop apps"),
    ("Anmeldeport 42813 ist belegt. Andere laufende Anmeldung schließen und erneut versuchen.", "Sign-in port 42813 is in use. Close the other running sign-in and try again."),
    ("Anmeldung abgebrochen", "Sign-in cancelled"),
    ("Anmeldung wurde von Google abgebrochen oder abgelehnt", "Google cancelled or refused the sign-in"),
    ("Die Browseranmeldung hat zu lange gedauert. Bitte erneut versuchen.", "The browser sign-in took too long. Please try again."),
    ("Windows konnte die Zugangsdaten nicht schützen oder entsperren", "Windows could not protect or unlock the credentials"),
    ("Zwischenablage nicht verfügbar.", "Clipboard not available."),
    ("Synchronisierung: widersprüchliche Änderungen. In den Einstellungen unter Synchronisierung auswählen, welche gelten.", "Sync: conflicting changes. Choose which apply in the settings under Sync."),
    ("Automatische Synchronisierung fehlgeschlagen:", "Automatic sync failed:"),
    ("Die Google Drive API ist im Projekt deiner Client-ID deaktiviert oder noch nicht aktiviert. In Google Cloud im richtigen Projekt unter APIs & Dienste → Bibliothek → Google Drive API aktivieren. Danach kurz warten und erneut synchronisieren.",
        "The Google Drive API is disabled or not yet enabled in your client ID's project. In Google Cloud, in the right project, enable it under APIs & Services → Library → Google Drive API. Then wait a moment and sync again."),
    ("Die Drive-Berechtigung fehlt. Die Verbindung trennen und erneut mit Google Drive verbinden; dabei den Zugriff auf die App-Daten erlauben.", "The Drive permission is missing. Disconnect and connect to Google Drive again, allowing access to the app data."),
    ("Dein Google-Speicher ist voll. Speicherplatz freigeben und erneut synchronisieren.", "Your Google storage is full. Free up space and sync again."),
    ("Eine Richtlinie deines Google-Workspace-Kontos blockiert den Zugriff. Die Freigabe muss durch die Kontoverwaltung erfolgen.", "A policy of your Google Workspace account blocks access. Your account administration has to allow it."),
    ("Das Google-Anfragelimit ist erreicht. Später erneut versuchen und gegebenenfalls die Drive-API-Kontingente im Google-Projekt prüfen.", "The Google request limit is reached. Try again later and check the Drive API quotas in the Google project if needed."),
    ("Dieses Google-Konto oder dieser OAuth-Client hat keinen Zugriff auf die Cloud-Datei. Dasselbe Google-Konto und dieselbe Client-ID wie beim ursprünglichen Abgleich verwenden.",
        "This Google account or OAuth client has no access to the cloud file. Use the same Google account and client ID as for the original sync."),
    ("Die Anmeldung ist abgelaufen oder ungültig. Die Verbindung trennen und erneut anmelden.", "The sign-in expired or is invalid. Disconnect and sign in again."),
    ("Drive-Zugriff fehlgeschlagen. Prüfe im Projekt deiner Client-ID, ob die Google Drive API aktiviert ist; andernfalls die Verbindung trennen und erneut anmelden.",
        "Drive access failed. Check in your client ID's project that the Google Drive API is enabled; otherwise disconnect and sign in again."),
];

pub fn message(text: &str, language: super::Language) -> String {
    if language == super::Language::De { return text.to_owned(); }
    if text == crate::drive::crypto::INVALID_KEY[0] { return crate::drive::crypto::INVALID_KEY[1].to_owned(); }
    MESSAGES.iter().fold(text.to_owned(), |text, (de, en)| text.replace(de, en))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_refused_sign_in_says_why() {
        use crate::drive::cloud::sign_in_error;
        let expired = sign_in_error(400, r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#);
        assert!(expired.contains("abgelaufen oder wurde widerrufen"), "{expired}");
        assert_eq!(super::message(&expired, super::super::Language::En), "The Google sign-in expired or was revoked (after 7 days for an app in testing). In F1 → Sync, disconnect and connect again.");
        let other = sign_in_error(400, r#"{"error":"invalid_scope","error_description":"Bad scope"}"#);
        assert!(other.contains("(Google: HTTP 400, invalid_scope: Bad scope)"), "{other}");
        assert_eq!(super::message(&other, super::super::Language::En),
            "The sign-in could not be renewed or completed (Google: HTTP 400, invalid_scope: Bad scope). Check the client ID, app registration and permissions; sign in again if needed.");
        assert!(sign_in_error(401, "{}").contains("(Google: HTTP 401)"));
        assert!(super::message(&sign_in_error(401, r#"{"error":"invalid_client"}"#), super::super::Language::En).starts_with("Google does not know the client ID"));
    }

    #[test]
    fn composed_messages_are_translated_whole() {
        let de = crate::drive::cloud::drive_error(403, r#"{"error":{"errors":[{"reason":"storageQuotaExceeded"}]}}"#);
        let en = super::message(&de, super::super::Language::En);
        assert_eq!(en, "Google Drive: HTTP 403 (storageQuotaExceeded). Your Google storage is full. Free up space and sync again.");
        assert_eq!(super::message(&de, super::super::Language::De), de);
    }
}
