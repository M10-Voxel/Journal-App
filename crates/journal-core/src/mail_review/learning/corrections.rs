use std::collections::HashMap;

use chrono::{Days, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{err, Candidate, Result};
use crate::storage::CalendarImport;

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
enum Change {
    Tag(Option<String>),
    Date(i64),
    Time {
        old: (Option<String>, Option<String>),
        new: (Option<String>, Option<String>),
    },
}

fn family(item: &Candidate) -> String {
    let sender = item.sender.rsplit_once('<').map_or(item.sender.as_str(), |(_, addr)| addr.trim_end_matches('>'));
    let subject = item.subject.split(|character: char| !character.is_alphabetic())
        .filter(|word| !word.is_empty()).take(30).collect::<Vec<_>>().join(" ");
    format!("{:x}", Sha256::digest(format!("{}\n{}\n{}", item.account_id, sender.trim().to_lowercase(), subject.to_lowercase())))
}

pub fn record(db: &Connection, original: &Candidate, edited: &CalendarImport) -> Result<()> {
    let mut changes = Vec::new();
    if original.entry.tag != edited.entry.tag {
        changes.push(Change::Tag(edited.entry.tag.clone()));
    }
    if let (Ok(before), Ok(after)) = (original.date.parse::<NaiveDate>(), edited.date.parse::<NaiveDate>()) {
        let days = (after - before).num_days();
        if days != 0 && days.abs() <= 90 { changes.push(Change::Date(days)); }
    }
    let old = (original.entry.time.clone(), original.entry.end.clone());
    let new = (edited.entry.time.clone(), edited.entry.end.clone());
    if old != new { changes.push(Change::Time { old, new }); }
    if changes.is_empty() { return Ok(()); }

    let data = serde_json::to_string(&changes).map_err(err)?;
    db.execute("INSERT OR IGNORE INTO mail_corrections VALUES(?1,?2,?3,?4)",
        params![original.id, family(original), data, crate::mail_review::now()]).map_err(err)?;
    db.execute("DELETE FROM mail_corrections WHERE id NOT IN
        (SELECT id FROM mail_corrections ORDER BY created DESC,rowid DESC LIMIT 1000)", []).map_err(err)?;
    Ok(())
}

pub fn apply(db: &Connection, item: &mut Candidate) -> Result<()> {
    let mut query = db.prepare("SELECT data FROM mail_corrections WHERE family=?1
        ORDER BY created DESC,rowid DESC LIMIT 12").map_err(err)?;
    let rows = query.query_map([family(item)], |row| row.get::<_, String>(0)).map_err(err)?;
    let old_time = (item.entry.time.clone(), item.entry.end.clone());
    let mut tags = HashMap::new();
    let mut dates = HashMap::new();
    let mut times = HashMap::new();
    for row in rows {
        let changes: Vec<Change> = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
        for change in changes {
            match change {
                Change::Tag(value) => *tags.entry(value).or_insert(0_u32) += 1,
                Change::Date(value) => *dates.entry(value).or_insert(0_u32) += 1,
                Change::Time { old, new } if old == old_time => *times.entry(new).or_insert(0_u32) += 1,
                Change::Time { .. } => {}
            }
        }
    }
    fn majority<T>(votes: HashMap<T, u32>) -> Option<T> {
        let total: u32 = votes.values().sum();
        votes.into_iter().find(|(_, count)| *count >= 2 && *count > total / 2).map(|(value, _)| value)
    }
    if let Some(tag) = majority(tags) { item.entry.tag = tag; }
    if let Some(days) = majority(dates) {
        if let Ok(date) = item.date.parse::<NaiveDate>() {
            let span = Days::new(days.unsigned_abs());
            let moved = if days < 0 { date.checked_sub_days(span) } else { date.checked_add_days(span) };
            if let Some(moved) = moved {
                item.date = moved.to_string();
                item.automatic = false;
            }
        }
    }
    if let Some((start, end)) = majority(times) {
        item.entry.time = start;
        item.entry.end = end;
        item.automatic = false;
    }
    Ok(())
}
