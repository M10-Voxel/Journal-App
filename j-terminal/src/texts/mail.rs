use super::settings::Text;

pub const INBOX: Text = ["Mail-Vorschläge", "Mail suggestions"];
pub const BACK: Text = ["Zurück zum Menü", "Back to menu"];
pub const TITLE: Text = ["Titel", "Title"];
pub const DATE: Text = ["Datum (JJJJ-MM-TT)", "Date (YYYY-MM-DD)"];
pub const START: Text = ["Beginn (HH:MM)", "Start (HH:MM)"];
pub const END: Text = ["Ende (HH:MM)", "End (HH:MM)"];
pub const TAG: Text = ["Tag", "Tag"];
pub const NO_TAG: Text = ["Ohne Tag", "No tag"];
pub const VISIBLE: Text = ["Auch im Journal zeigen", "Show in the journal"];
pub const IMPORTANT: Text = ["Wichtig", "Important"];
pub const ACCEPT: Text = ["Übernehmen", "Accept"];
pub const REJECT: Text = ["Ablehnen und lernen", "Reject and learn"];
pub const CLOSE: Text = ["Schließen", "Close"];
pub const STALE: Text = ["Der Mail-Vorschlag wurde inzwischen bearbeitet.", "The mail suggestion has already been processed."];
pub const INVALID: Text = ["Bitte prüfe Titel, Datum und Uhrzeit. Das Ende braucht einen Beginn und muss danach liegen.",
    "Check the title, date and time. The end requires a start and must be later."];
pub const ACCEPTED: Text = ["Mail im Kalender übernommen.", "Mail accepted into the calendar."];
pub const REJECTED: Text = ["Mail abgelehnt und als Lernbeispiel gespeichert.", "Mail rejected and saved as training feedback."];

pub const ACCOUNTS: Text = ["E-Mail-Konten", "Mail accounts"];
pub const ADD_ACCOUNT: Text = ["Konto hinzufügen", "Add account"];
pub const EMAIL: Text = ["E-Mail-Adresse", "Email address"];
pub const NAME: Text = ["Kontoname", "Account name"];
pub const PROTOCOL: Text = ["Verbindung", "Connection"];
pub const HOST: Text = ["Posteingangsserver", "Incoming mail server"];
pub const PORT: Text = ["Port", "Port"];
pub const SECURITY: Text = ["Verschlüsselung", "Encryption"];
pub const USERNAME: Text = ["Benutzername", "Username"];
pub const FOLDER: Text = ["Postfachordner", "Mailbox folder"];
pub const DAYS: Text = ["Abrufzeitraum in Tagen", "Look back this many days"];
pub const PASSWORD: Text = ["Passwort oder App-Passwort", "Password or app password"];
pub const CLIENT: Text = ["OAuth-Client-ID", "OAuth client ID"];
pub const SECRET: Text = ["Client-Secret (optional)", "Client secret (optional)"];
pub const TENANT: Text = ["Microsoft-Verzeichnis", "Microsoft tenant"];
pub const SENDERS: Text = ["Absenderfilter (optional)", "Sender filter (optional)"];
pub const FILTER: Text = ["Betreff enthält (optional)", "Subject contains (optional)"];
pub const ENABLED: Text = ["Regelmäßig abrufen", "Check regularly"];
pub const AUTOMATIC: Text = ["Sichere Termine automatisch übernehmen", "Automatically accept reliable events"];
pub const CONNECT: Text = ["Verbinden und speichern", "Connect and save"];
pub const POLL: Text = ["Jetzt abrufen", "Check now"];
pub const INSTALL_MODEL: Text = ["Lokales Modell einrichten", "Set up local model"];
pub const ENABLE_MODEL: Text = ["Modell einschalten", "Enable model"];
pub const DISABLE_MODEL: Text = ["Modell ausschalten", "Disable model"];
pub const CANCEL: Text = ["Anmeldung abbrechen", "Cancel sign-in"];
pub const WORKING: Text = ["E-Mail wird vorbereitet …", "Working on email …"];
pub const CURRENT: Text = ["E-Mail ist auf dem aktuellen Stand.", "Mail is up to date."];
pub const UNAVAILABLE: Text = ["Der Datentresor ist nicht verfügbar.", "The vault is unavailable."];

/// The Ctrl key as its cap shows it.
pub const CTRL: Text = ["Strg", "Ctrl"];
/// The settings' email page.
pub const ACCOUNT: Text = ["Konto", "Account"];
pub const ACCOUNTS_DETAIL: Text = ["Ein gespeichertes Konto bearbeiten oder ein neues hinzufügen. Änderungen gelten erst nach „Verbinden und speichern“.",
    "Edit a saved account or add a new one. Changes apply after “Connect and save”."];
pub const FETCH_HEADING: Text = ["Abruf und Erkennung", "Fetching and recognition"];
pub const POLL_DETAIL: Text = ["Das gewählte Konto abrufen, bei „Konto hinzufügen“ alle aktiven.", "Check the chosen account; with “Add account”, all active ones."];
pub const MODEL_DETAIL: Text = ["Erkennt Termine auch in freiem Text, lokal auf diesem Gerät, wie in der Journal-App.",
    "Also recognizes events in free text, locally on this device, as in the Journal app."];
pub const MODEL_ON: Text = ["An", "On"];
pub const MODEL_OFF: Text = ["Aus", "Off"];
pub const MODEL_MISSING: Text = ["Nicht eingerichtet", "Not set up"];
pub const PAGE_DETAIL: Text = ["Termine aus deinen E-Mails vorschlagen lassen.", "Get events suggested from your email."];

pub const PREVIOUS: Text = ["Einen Tag früher", "One day earlier"];
pub const NEXT: Text = ["Einen Tag später", "One day later"];
