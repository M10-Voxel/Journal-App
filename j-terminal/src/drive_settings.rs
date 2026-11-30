//! F1 → Synchronisierung: the rows of the sync page and what Enter does on them, as the app's `DriveSettings` (its
//! buttons are rows here: Enter does them, the ones that replace data ask for a second Enter).
use slint::Model;
use crate::{
    drive::{self, crypto, engine::Mode, merge::Side, schedule::{Moment, MAX_MINUTES, MOMENTS}, State, Status},
    engine::parse::fold,
    settings::Preferences,
    texts::{settings::{tr, Text}, sync as copy, Language},
    PreferenceKey, RowControl, SettingsRow,
};

/// What the page holds while it is open: the sign-in being typed, a question waiting for its second Enter, and a short
/// message for one row (a key copied …).
#[derive(Default)]
pub struct Ui {
    pub client: String,
    pub secret: String,
    pub confirm: Option<String>,
    pub info: Option<(String, Text)>,
}

const CONFIRMED: &[&str] = &["drive:disconnect", "drive:forget-key", "drive:upload", "drive:download", "drive:restore"];
const SHOWN_CONFLICTS: usize = 8;

fn short(value: Option<&serde_json::Value>, language: Language) -> String {
    let text = match value {
        None => tr(copy::MISSING, language).to_owned(),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    };
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if text.chars().count() > 60 { format!("{}…", text.chars().take(59).collect::<String>()) } else { text }
}

fn status_text(status: &Status, language: Language) -> String {
    let time = |at: chrono::DateTime<chrono::Local>| at.format("%H:%M").to_string();
    let mut text = match status.state {
        State::Syncing => tr(copy::SYNCING, language).to_owned(),
        State::Conflict => tr(copy::CONFLICT, language).to_owned(),
        State::Error => format!("{} {}", tr(copy::ERROR, language), crate::texts::sync::message(&status.message, language)),
        State::Idle => match status.last_sync {
            Some(at) => format!("{} {}.", tr(copy::LAST_SYNC, language), time(at)),
            None => tr(copy::NEVER, language).to_owned(),
        },
    };
    if let (State::Error, Some(next)) = (status.state, status.next_retry) { text.push_str(&format!(" {} {}.", tr(copy::NEXT_TRY, language), time(next))); }
    text
}

/// The page's rows. `query` (folded): only those with every word, when searching all pages.
pub fn rows(status: Option<&Status>, ui: &Ui, prefs: &Preferences, language: Language, query: &str) -> Vec<SettingsRow> {
    let t = |text: Text| tr(text, language);
    let page = t(crate::settings::Page::Sync.copy().0);
    let mut rows: Vec<SettingsRow> = Vec::new();
    let mut heading = String::new();
    let mut push = |rows: &mut Vec<SettingsRow>, group: &str, mut row: SettingsRow| {
        if !query.is_empty() {
            let haystack = fold(&format!("{page} {group} {} {} {}", row.action, row.detail, row.choices.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")));
            if !query.split_whitespace().all(|term| haystack.contains(term)) { return; }
        }
        if let Some((id, text)) = &ui.info { if row.id == id.as_str() { row.detail = t(*text).into(); } }
        if ui.confirm.as_deref() == Some(row.id.as_str()) { row.detail = t(copy::CONFIRM).into(); }
        let first = heading != group || rows.is_empty();
        if first { group.clone_into(&mut heading); }
        row.starts_group = first;
        row.heading = if first { if group.is_empty() && !query.is_empty() { page.into() } else { group.into() } } else { "".into() };
        rows.push(row);
    };
    let row = |id: &str, control: RowControl, action: &str, detail: &str, value: &str| SettingsRow {
        id: id.into(), control, action: action.into(), detail: detail.into(), value: value.into(), ..Default::default()
    };
    let Some(status) = status else {
        push(&mut rows, "", row("drive:status", RowControl::Fixed, t(copy::HEADING), t(copy::NO_JOURNAL), ""));
        return rows;
    };
    let ready = status.connected && status.key_stored;

    // Google Drive: the connection.
    let group = t(copy::HEADING);
    let about = format!("{} {}", t(copy::ABOUT), t(copy::SHARED));
    push(&mut rows, group, row("drive:status", RowControl::Fixed, t(copy::CONNECTION), &about, t(if status.connected { copy::CONNECTED } else { copy::NOT_CONNECTED })));
    if status.connected {
        push(&mut rows, group, row("drive:client", RowControl::Fixed, t(copy::CLIENT), "", &status.client));
        push(&mut rows, group, row("drive:disconnect", RowControl::Action, t(copy::DISCONNECT), t(copy::DISCONNECT_DETAIL), ""));
    } else {
        let client = if ui.client.is_empty() { status.client.as_str() } else { ui.client.as_str() };
        push(&mut rows, group, row("drive:client", RowControl::Text, t(copy::CLIENT), t(copy::CLIENT_DETAIL), client));
        let secret = if ui.secret.is_empty() { "" } else { "••••••••" };
        push(&mut rows, group, SettingsRow { secret: true, ..row("drive:secret", RowControl::Text, t(copy::SECRET), t(copy::SECRET_DETAIL), secret) });
        if status.connecting {
            push(&mut rows, group, row("drive:cancel", RowControl::Action, t(copy::CANCEL), t(copy::CONNECTING), ""));
        } else {
            push(&mut rows, group, row("drive:connect", RowControl::Action, t(copy::CONNECT), t(copy::CONNECT_DETAIL), ""));
        }
        push(&mut rows, group, row("drive:console", RowControl::Action, t(copy::CONSOLE), t(copy::CONSOLE_DETAIL), ""));
    }

    // The device key.
    let group = t(copy::KEY_HEADING);
    if status.key_stored {
        push(&mut rows, group, row("drive:key", RowControl::Fixed, t(copy::KEY), t(copy::KEY_STORED), ""));
        push(&mut rows, group, row("drive:copy-key", RowControl::Action, t(copy::COPY_KEY), t(copy::COPY_KEY_DETAIL), ""));
        push(&mut rows, group, row("drive:forget-key", RowControl::Action, t(copy::FORGET_KEY), t(copy::FORGET_KEY_DETAIL), ""));
    } else {
        push(&mut rows, group, SettingsRow { secret: true, ..row("drive:key", RowControl::Text, t(copy::KEY_ENTER), t(copy::KEY_ENTER_DETAIL), "") });
        push(&mut rows, group, row("drive:generate", RowControl::Action, t(copy::GENERATE), t(copy::GENERATE_DETAIL), ""));
    }

    // When.
    let group = t(copy::WHEN_HEADING);
    let moment = prefs.sync_moment;
    let mut note = t(copy::MOMENT_NOTES[moment.index()]).to_owned();
    if moment.automatic() { note = format!("{note} {}", t(copy::AT_START)); }
    if moment.automatic() && !ready { note = format!("{note} {}", t(copy::NEEDS_SETUP)); }
    let choices: Vec<&str> = MOMENTS.iter().map(|m| t(copy::MOMENTS[m.index()])).collect();
    push(&mut rows, group, SettingsRow { preference: PreferenceKey::SyncMoment, index: moment.index() as i32, choices: crate::strings(choices.iter().map(|c| c.to_string())),
        ..row("drive:moment", RowControl::Choice, t(copy::MOMENT), &note, choices[moment.index()]) });
    if moment == Moment::Interval {
        push(&mut rows, group, SettingsRow { preference: PreferenceKey::SyncMinutes, index: prefs.sync_minutes as i32, maximum: MAX_MINUTES as i32,
            ..row("drive:minutes", RowControl::Amount, t(copy::MINUTES), t(copy::MINUTES_DETAIL), &prefs.sync_minutes.to_string()) });
    }

    // Status, and conflicts waiting for a choice.
    let group = t(copy::STATUS_HEADING);
    let detail = if ready || status.state != State::Idle { status_text(status, language) } else { t(copy::NOT_READY).to_owned() };
    let state = [State::Idle, State::Syncing, State::Conflict, State::Error].iter().position(|s| *s == status.state).unwrap_or(0);
    push(&mut rows, group, row("drive:sync", RowControl::Action, t(copy::SYNC_NOW), &detail, t(copy::STATE[state])));
    if !status.conflicts.is_empty() {
        let group = t(copy::CONFLICTS_HEADING);
        for (i, conflict) in status.conflicts.iter().take(SHOWN_CONFLICTS).enumerate() {
            let detail = format!("{}: {} · {}: {}", t(copy::LOCAL), short(conflict.local.as_ref(), language), t(copy::CLOUD), short(conflict.remote.as_ref(), language));
            push(&mut rows, group, row(&format!("drive:conflict:{i}"), RowControl::Fixed, &conflict.path, &detail, ""));
        }
        if status.conflicts.len() > SHOWN_CONFLICTS {
            push(&mut rows, group, row("drive:conflict:more", RowControl::Fixed, &format!("+ {} {}", status.conflicts.len() - SHOWN_CONFLICTS, t(copy::MORE_CONFLICTS)), "", ""));
        }
        push(&mut rows, group, row("drive:take-local", RowControl::Action, t(copy::TAKE_LOCAL), t(copy::CONFLICTS_DETAIL), ""));
        push(&mut rows, group, row("drive:take-remote", RowControl::Action, t(copy::TAKE_REMOTE), t(copy::CONFLICTS_DETAIL), ""));
    }

    // Replacing one side.
    let group = t(copy::REPLACE_HEADING);
    push(&mut rows, group, row("drive:upload", RowControl::Action, t(copy::UPLOAD), t(copy::UPLOAD_DETAIL), ""));
    push(&mut rows, group, row("drive:download", RowControl::Action, t(copy::DOWNLOAD), t(copy::DOWNLOAD_DETAIL), ""));
    push(&mut rows, group, row("drive:restore", RowControl::Action, t(copy::RESTORE), t(copy::RESTORE_DETAIL), ""));
    rows
}

/// Enter on a row of the page. The error to show at the row, or "".
pub fn act(drive: &drive::Drive, ui: &mut Ui, id: &str, language: Language) -> String {
    ui.info = None;
    if CONFIRMED.contains(&id) && ui.confirm.as_deref() != Some(id) {
        ui.confirm = Some(id.to_owned());
        return String::new();
    }
    ui.confirm = None;
    let status = drive.status();
    let fail = |message: String| crate::texts::sync::message(&message, language);
    let result: Result<(), String> = (|| {
        match id {
            "drive:connect" => {
                let client = if ui.client.is_empty() { status.client.clone() } else { ui.client.clone() };
                if client.is_empty() { return Err(tr(copy::CONNECT_MISSING, language).to_owned()); }
                drive.send(drive::Command::Connect { client, secret: std::mem::take(&mut ui.secret) });
            }
            "drive:cancel" => drive.cancel_connect(),
            "drive:disconnect" => { drive.secrets.forget_credentials()?; drive.send(drive::Command::Refresh); }
            "drive:console" => crate::open_notepad_link(drive::cloud::CONSOLE.to_owned()),
            "drive:generate" => {
                let key = crypto::generate_device_key()?;
                drive.secrets.save_key(&key)?;
                drive.send(drive::Command::Refresh);
                drive::secrets::copy_to_clipboard(&key)?;
                ui.info = Some(("drive:copy-key".into(), copy::GENERATED));
            }
            "drive:copy-key" => {
                let key = drive.secrets.key()?.ok_or_else(|| tr(copy::NOT_READY, language).to_owned())?;
                drive::secrets::copy_to_clipboard(&key)?;
                ui.info = Some((id.into(), copy::COPIED));
            }
            "drive:forget-key" => { drive.secrets.forget_key()?; drive.send(drive::Command::Refresh); }
            "drive:sync" | "drive:upload" | "drive:download" => {
                if !(status.connected && status.key_stored) { return Err(tr(copy::NOT_READY, language).to_owned()); }
                if status.state == State::Syncing { return Ok(()); }
                drive.send(drive::Command::Sync(match id { "drive:upload" => Mode::Upload, "drive:download" => Mode::Download, _ => Mode::Merge }));
            }
            "drive:take-local" => drive.send(drive::Command::Resolve(Side::Local)),
            "drive:take-remote" => drive.send(drive::Command::Resolve(Side::Remote)),
            "drive:restore" => { drive.send(drive::Command::Restore); ui.info = Some((id.into(), copy::RESTORED)); }
            _ => {}
        }
        Ok(())
    })();
    result.err().map(fail).unwrap_or_default()
}

/// Text typed into a row's field. The error, or "" when taken.
pub fn submit(drive: &drive::Drive, ui: &mut Ui, id: &str, text: &str, language: Language) -> String {
    ui.info = None;
    ui.confirm = None;
    let fail = |message: String| crate::texts::sync::message(&message, language);
    let result: Result<(), String> = (|| {
        match id {
            "drive:client" => {
                let client = text.trim();
                if !client.ends_with(".apps.googleusercontent.com") { return Err("Eine Google OAuth-Client-ID für Desktop-Apps eingeben".into()); }
                client.clone_into(&mut ui.client);
            }
            "drive:secret" => text.trim().clone_into(&mut ui.secret),
            "drive:key" => {
                let bytes = crypto::parse_device_key(text)?;
                drive.secrets.save_key(&crypto::canonical(&bytes))?;
                drive.send(drive::Command::Refresh);
                ui.info = Some(("drive:copy-key".into(), copy::KEY_SAVED));
            }
            _ => {}
        }
        Ok(())
    })();
    result.err().map(fail).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(rows: &[SettingsRow]) -> Vec<&str> { rows.iter().map(|row| row.id.as_str()).collect() }

    #[test]
    fn the_page_follows_the_connection_the_key_and_the_moment() {
        let prefs = Preferences::default();
        let fresh = Status::default();
        let rows = rows(Some(&fresh), &Ui::default(), &prefs, Language::De, "");
        assert_eq!(ids(&rows)[..6], ["drive:status", "drive:client", "drive:secret", "drive:connect", "drive:console", "drive:key"]);
        assert_eq!(rows.iter().find(|r| r.id == "drive:key").unwrap().control, RowControl::Text);
        assert!(rows.iter().find(|r| r.id == "drive:key").unwrap().secret);
        assert!(!ids(&rows).contains(&"drive:minutes"));
        assert_eq!(rows.iter().find(|r| r.id == "drive:sync").unwrap().detail, tr(copy::NOT_READY, Language::De));
        let connected = Status { connected: true, key_stored: true, client: "c.apps.googleusercontent.com".into(), ..Default::default() };
        let interval = Preferences { sync_moment: Moment::Interval, sync_minutes: 30, ..Default::default() };
        let rows = super::rows(Some(&connected), &Ui::default(), &interval, Language::En, "");
        assert!(ids(&rows).contains(&"drive:disconnect") && ids(&rows).contains(&"drive:copy-key") && !ids(&rows).contains(&"drive:secret"));
        let minutes = rows.iter().find(|r| r.id == "drive:minutes").unwrap();
        assert_eq!((minutes.control, minutes.maximum, minutes.index), (RowControl::Amount, 1440, 30));
        assert_eq!(rows.iter().find(|r| r.id == "drive:sync").unwrap().detail, "Not synced in this session yet.");
        // Every group starts with its heading once.
        assert_eq!(rows.iter().filter(|r| r.starts_group).count(), 5);
        assert!(rows.iter().filter(|r| r.starts_group).all(|r| !r.heading.is_empty()));
    }

    #[test]
    fn conflicts_and_questions_show_at_their_rows() {
        let status = Status { connected: true, key_stored: true, state: State::Conflict, conflicts: (0..10).map(|i| drive::merge::Conflict {
            path: format!("/tables/days/2026-11-{i:02}/title"), base: None, local: Some(serde_json::json!("hier")), remote: None }).collect(), ..Default::default() };
        let ui = Ui { confirm: Some("drive:upload".into()), ..Default::default() };
        let rows = rows(Some(&status), &ui, &Preferences::default(), Language::De, "");
        assert_eq!(rows.iter().filter(|r| r.id.starts_with("drive:conflict:")).count(), SHOWN_CONFLICTS + 1);
        assert_eq!(rows.iter().find(|r| r.id == "drive:conflict:0").unwrap().detail, "Hier: hier · Cloud: (gelöscht)");
        assert_eq!(rows.iter().find(|r| r.id == "drive:upload").unwrap().detail, tr(copy::CONFIRM, Language::De));
        assert!(ids(&rows).contains(&"drive:take-remote"));
    }

    #[test]
    fn searching_finds_the_sync_rows_in_both_languages() {
        let status = Status::default();
        let found = rows(Some(&status), &Ui::default(), &Preferences::default(), Language::De, &fold("geräteschlüssel"));
        assert!(ids(&found).contains(&"drive:key"));
        assert!(found[0].starts_group && !found[0].heading.is_empty());
        let found = rows(Some(&status), &Ui::default(), &Preferences::default(), Language::En, &fold("google drive"));
        assert!(ids(&found).contains(&"drive:connect"));
        assert!(rows(Some(&status), &Ui::default(), &Preferences::default(), Language::De, &fold("wochennummer")).is_empty());
        assert_eq!(ids(&rows(None, &Ui::default(), &Preferences::default(), Language::De, "")), ["drive:status"]);
    }
}
