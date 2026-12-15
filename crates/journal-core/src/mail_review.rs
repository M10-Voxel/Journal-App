//! Mail suggestions and personal feedback shared by the desktop and terminal clients.
pub mod learning;

use crate::storage::{CalendarImport, Entry, Store, Tag};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};

pub const DATABASE: &str = "mail.sqlite3";
pub type Result<T> = std::result::Result<T, String>;

fn err(error: impl std::fmt::Display) -> String { format!("Mail-Speicher: {error}") }
fn now() -> i64 { chrono::Utc::now().timestamp() }

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub account_id: String,
    pub message_key: String,
    pub subject: String,
    pub sender: String,
    pub sent_at: i64,
    pub date: String,
    pub entry: Entry,
    pub evidence: String,
    pub automatic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relevance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<Tag>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Automatic,
    Manual,
    ManualWithTag,
}

pub struct Queue(Connection);

impl Queue {
    /// Presence of the database means the mail service has already set up this vault.
    pub fn open(vault: &Path) -> Result<Option<Self>> {
        let path = vault.join(DATABASE);
        if !path.try_exists().map_err(err)? { return Ok(None); }
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(err)?;
        db.busy_timeout(Duration::from_secs(2)).map_err(err)?;
        Ok(Some(Self(db)))
    }

    /// Keep only the newest proposal for a UID. The list excludes large HTML bodies.
    pub fn list(&self) -> Result<Vec<Candidate>> {
        let model = learning::load(&self.0)?;
        let mut query = self.0.prepare(
            "WITH ranked AS (
                SELECT data, ROW_NUMBER() OVER (
                    PARTITION BY COALESCE(json_extract(data,'$.entry.calendarUid'), id)
                    ORDER BY CAST(json_extract(data,'$.sentAt') AS INTEGER) DESC, rowid DESC
                ) AS rank FROM candidates WHERE state='pending'
            )
            SELECT json_remove(data,'$.entry.description') FROM ranked WHERE rank=1
            ORDER BY json_extract(data,'$.date'), json_extract(data,'$.entry.text') LIMIT 500"
        ).map_err(err)?;
        let rows = query.query_map([], |row| row.get::<_, String>(0)).map_err(err)?;
        rows.map(|row| {
            let mut item: Candidate = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
            item.relevance = model.score(&item);
            Ok(item)
        }).collect()
    }

    pub fn pending(&self, id: &str) -> Result<Option<Candidate>> {
        pending(&self.0, id)
    }

    /// Recheck the proposal under the write lock. Keep later arrivals pending and train once per decision.
    /// The calendar import is idempotent by UID if the separate mail commit must be retried.
    pub fn decide(&mut self, store: &mut Store, id: &str, edited: Option<CalendarImport>, decision: Decision) -> Result<Option<Vec<String>>> {
        let tx = self.0.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
        let Some(original) = pending(&tx, id)? else { return Ok(None); };
        let manual = decision != Decision::Automatic;
        if !manual {
            let config: String = tx.query_row("SELECT config FROM accounts WHERE id=?1", [&original.account_id], |row| row.get(0)).map_err(err)?;
            let config: serde_json::Value = serde_json::from_str(&config).map_err(err)?;
            if edited.is_none() || !original.automatic || original.evidence.starts_with("Strukturierte Terminangabe ")
                || config["enabled"] != true || config["autoImport"] != true
                || learning::load(&tx)?.score(&original).is_some_and(|score| score < 0.35) {
                return Ok(None);
            }
            if let Some(uid) = &original.entry.calendar_uid {
                let newer: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM candidates WHERE state='pending' AND account_id=?1
                        AND json_extract(data,'$.entry.calendarUid')=?2 AND json_extract(data,'$.sentAt')>?3)",
                    params![original.account_id, uid, original.sent_at], |row| row.get(0),
                ).map_err(err)?;
                if newer { return Ok(None); }
            }
        }
        let ids = if let Some(uid) = &original.entry.calendar_uid {
            let mut query = tx.prepare(
                "SELECT id FROM candidates WHERE state='pending' AND account_id=?1
                    AND json_extract(data,'$.entry.calendarUid')=?2 AND json_extract(data,'$.sentAt')<=?3
                    ORDER BY rowid DESC"
            ).map_err(err)?;
            let rows = query.query_map(params![original.account_id, uid, original.sent_at], |row| row.get::<_, String>(0)).map_err(err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?
        } else { vec![original.id.clone()] };
        let accepted = edited.is_some();
        // A UID may have multiple mails. Record the one the user actually reviewed.
        if manual { learning::initialize(&tx)?; }
        if let Some(item) = edited.as_ref().filter(|_| manual) {
            learning::record_correction(&tx, &original, item)?;
        }
        learning::resolve(&tx, &[original.id.clone()], accepted, manual)?;
        learning::resolve(&tx, &ids, accepted, false)?;
        let touched = if let Some(mut item) = edited {
            item.entry.id = original.entry.id.clone();
            item.entry.calendar_uid = original.entry.calendar_uid.clone();
            store.import_calendar_with_tags(vec![item], decision == Decision::ManualWithTag).map_err(err)?
        } else { Vec::new() };
        tx.commit().map_err(err)?;
        Ok(Some(touched))
    }
}

fn pending(db: &Connection, id: &str) -> Result<Option<Candidate>> {
    let raw: Option<String> = db.query_row("SELECT data FROM candidates WHERE id=?1 AND state='pending'", [id], |row| row.get(0))
        .optional().map_err(err)?;
    raw.map(|raw| serde_json::from_str(&raw).map_err(err)).transpose()
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> (Queue, Store, String) {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE accounts(id TEXT PRIMARY KEY, config TEXT NOT NULL);
            CREATE TABLE candidates(id TEXT PRIMARY KEY, account_id TEXT NOT NULL, data TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending');
            CREATE TABLE mail_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);").unwrap();
        learning::initialize(&db).unwrap();
        db.execute("INSERT INTO accounts VALUES('a', ?1)", [json!({"enabled":true, "autoImport":true}).to_string()]).unwrap();
        let store = Store::open(Path::new(":memory:")).unwrap();
        (Queue(db), store, uuid::Uuid::new_v4().to_string())
    }

    fn proposal(queue: &Queue, id: &str, entry_id: &str, uid: &str, sent: i64, auto: bool) -> CalendarImport {
        let data = json!({
            "id": id, "accountId": "a", "messageKey": id, "subject": "Abholung", "sender": "Test",
            "sentAt": sent, "automatic": auto, "evidence": "Zeitfenster", "date": "2027-01-03",
            "entry": {"id": entry_id, "calendarUid": uid, "text": "Bestellung", "kind": "event",
                "done": false, "cancelled": false, "description": "Original mail", "time": "10:00"}
        });
        queue.0.execute("INSERT INTO candidates(id,account_id,data) VALUES (?1,'a',?2)", params![id,data.to_string()]).unwrap();
        serde_json::from_value(data).unwrap()
    }

    #[test]
    fn reviews_latest_uid_without_loading_bodies_and_saves_manual_edits_once() {
        let (mut queue, mut store, id) = fixture();
        let uid = "mail:a:parcel";
        proposal(&queue, "old", &id, uid, 1, true);
        let mut edited = proposal(&queue, "new", &id, uid, 2, false);
        assert!(queue.pending("new").unwrap().unwrap().entry.description.starts_with("Original"));
        let list = queue.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "new");
        assert!(list[0].entry.description.is_empty());
        edited.entry.text = "Abholung Werkstatt".into();
        edited.date = "2027-01-04".into();
        assert!(queue.decide(&mut store, "new", Some(edited.clone()), Decision::Automatic).unwrap().is_none());
        assert!(queue.decide(&mut store, "new", Some(edited.clone()), Decision::ManualWithTag).unwrap().is_some());
        assert_eq!(store.load("2027-01-04").unwrap().entries[0].text, "Abholung Werkstatt");
        assert!(queue.list().unwrap().is_empty());
        assert!(queue.decide(&mut store, "new", Some(edited), Decision::ManualWithTag).unwrap().is_none());
        let count: i64 = queue.0.query_row("SELECT COUNT(*) FROM mail_feedback", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn repeat_corrections_personalize_only_matching_proposals() {
        let (mut queue, mut store, _) = fixture();
        let tag = Tag { id: uuid::Uuid::new_v4().to_string(), name: "Abholung".into(), color: "#ac82ff".into(), icon: None };
        store.save_tags(&[tag.clone()]).unwrap();
        for index in 1..=2 {
            let item_id = uuid::Uuid::new_v4().to_string();
            let id = format!("source-{index}");
            let mut edited = proposal(&queue, &id, &item_id, &id, index, true);
            edited.date = "2027-01-05".into();
            edited.entry.time = Some("11:30".into());
            edited.entry.end = Some("12:30".into());
            edited.entry.tag = Some(tag.id.clone());
            assert!(queue.decide(&mut store, &id, Some(edited), Decision::ManualWithTag).unwrap().is_some());
        }
        let entry_id = uuid::Uuid::new_v4().to_string();
        proposal(&queue, "next", &entry_id, "next", 3, true);
        let mut next = queue.pending("next").unwrap().unwrap();
        let mut other = next.clone();
        other.subject = "Newsletter".into();
        learning::apply_corrections(&queue.0, &mut next).unwrap();
        learning::apply_corrections(&queue.0, &mut other).unwrap();
        assert_eq!(next.date, "2027-01-05");
        assert_eq!(next.entry.tag, Some(tag.id));
        assert_eq!(next.entry.time.as_deref(), Some("11:30"));
        assert_eq!(next.entry.end.as_deref(), Some("12:30"));
        assert!(!next.automatic);
        assert!(other.automatic);
        assert_eq!(other.date, "2027-01-03");
    }

    #[test]
    fn rejects_without_creating_a_day_and_keeps_a_failed_import_pending() {
        let (mut queue, mut store, id) = fixture();
        let mut invalid = proposal(&queue, "first", &id, "mail:a:first", 1, true);
        invalid.date = "incorrect".into();
        assert!(queue.decide(&mut store, "first", Some(invalid), Decision::Manual).is_err());
        assert!(queue.pending("first").unwrap().is_some());
        assert_eq!(queue.decide(&mut store, "first", None, Decision::Manual).unwrap(), Some(vec![]));
        assert!(store.load("2027-01-03").unwrap().entries.is_empty());
        let accepted: bool = queue.0.query_row("SELECT accepted FROM mail_feedback", [], |row| row.get(0)).unwrap();
        assert!(!accepted);
    }
}
