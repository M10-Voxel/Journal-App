//! The cloud file's shape, as the app's `src/sync/snapshot.ts`: schema 13 holds the database (`tables`, `settings`,
//! schema 12 of `journal-core`) and what lives outside it on the app's side: board pictures (`images`), mail accounts
//! (`mailAccounts`) and shared presentation settings (`preferences`). J-TerminaL changes only the database and the
//! pictures; mail accounts and preferences pass through untouched.
use serde_json::{json, Map, Value};

pub type Result<T> = std::result::Result<T, String>;

/// The app's shared preference keys (`preferenceKeys` and `syncedStorageKeys` in snapshot.ts).
const PREFERENCE_KEYS: &[&str] = &["actionLayout", "theme", "layout", "look", "pixel", "popupStyle", "language", "uiScale", "bookPaging",
    "inkPressure", "features", "previousColorTheme", "lookMemory", "colorTheme", "customColors", "customThemes", "ticketBrightness",
    "storage:journal.nebulaLayout.v1", "storage:journal.nebulaLayout.saved", "storage:journal.tagKindOrder"];

pub fn empty() -> Value {
    json!({ "schema": 13, "tables": { "days": {}, "entries": {}, "tags": {}, "series": {} }, "settings": {}, "images": {}, "mailAccounts": {} })
}

fn preferences(value: &Value) -> Value {
    let Some(object) = value.as_object() else { return json!({}) };
    Value::Object(object.iter().filter(|(key, _)| PREFERENCE_KEYS.contains(&key.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Any known snapshot (11, 12 or 13) as schema 13, with the columns older clients leave out filled in, so that a
/// missing optional icon is not taken for a deletion.
pub fn upgrade(value: &Value) -> Result<Value> {
    let schema = value["schema"].as_i64();
    if !value.is_object() || !matches!(schema, Some(11..=13)) {
        return Err("Unbekanntes Synchronisierungsformat. Beide Geräte aktualisieren.".into());
    }
    let mut snapshot = value.as_object().cloned().unwrap_or_default();
    snapshot.insert("schema".into(), json!(13));
    for key in ["settings", "images", "mailAccounts"] {
        if snapshot.get(key).is_none_or(Value::is_null) { snapshot.insert(key.into(), json!({})); }
    }
    if let Some(tables) = snapshot.get_mut("tables").and_then(Value::as_object_mut) {
        for table in ["tags", "entries"] {
            let Some(records) = tables.get_mut(table).and_then(Value::as_object_mut) else { continue };
            for record in records.values_mut().filter_map(Value::as_object_mut) {
                if table == "entries" {
                    record.entry("reminder_before").or_insert(json!(0));
                    record.entry("time_grid").or_insert(json!(0));
                }
                record.entry("icon").or_insert(Value::Null);
            }
        }
    }
    if let Some(prefs) = snapshot.get("preferences").filter(|p| !p.is_null() && *p != &json!(false)).map(preferences) {
        snapshot.insert("preferences".into(), prefs);
    }
    Ok(Value::Object(snapshot))
}

/// The database's part (schema 12), as `journal-core` reads and writes it.
pub fn database(value: &Value) -> Result<Value> {
    let mut copy = upgrade(value)?;
    let object = copy.as_object_mut().expect("an object");
    object.insert("schema".into(), json!(12));
    for key in ["images", "preferences", "mailAccounts"] { object.remove(key); }
    Ok(copy)
}

/// A fingerprint of the data, independent of key order and of 1 versus 1.0 (journal-core's, so that the app's sync
/// memory and J-TerminaL's agree).
pub use journal_core::sync_state::fingerprint;

/// The snapshot with the pictures as their names only (pictures only ever grow; comparing their bytes is not needed).
pub fn without_image_data(value: &Value) -> Value {
    let mut copy = value.clone();
    if let Some(images) = copy.get("images").and_then(Value::as_object) {
        let mut names: Vec<String> = images.keys().cloned().collect();
        names.sort();
        copy["images"] = json!(names);
    }
    copy
}

/// The board pictures the database's cards refer to (`asset` of a card).
pub fn assets(snapshot: &Value) -> Vec<String> {
    let mut found: Vec<String> = snapshot["settings"].as_object().into_iter().flat_map(Map::values)
        .filter_map(|card| card["asset"].as_str()).map(str::to_owned).collect();
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_snapshots_get_the_later_columns_and_unknown_ones_are_refused() {
        let old = json!({"schema": 11, "tables": {"entries": {"e": {"id": "e", "text": "x"}}, "tags": {"t": {"id": "t"}}}, "preferences": {"theme": "dark", "window": 3}});
        let up = upgrade(&old).unwrap();
        assert_eq!(up["schema"], 13);
        assert_eq!(up["tables"]["entries"]["e"]["reminder_before"], 0);
        assert_eq!(up["tables"]["entries"]["e"]["time_grid"], 0);
        assert_eq!(up["tables"]["entries"]["e"]["icon"], Value::Null);
        assert_eq!(up["tables"]["tags"]["t"]["icon"], Value::Null);
        assert_eq!(up["preferences"], json!({"theme": "dark"}), "Device settings never enter the cloud.");
        assert_eq!(up["images"], json!({}));
        let db = database(&up).unwrap();
        assert_eq!(db["schema"], 12);
        assert!(db.get("images").is_none() && db.get("preferences").is_none() && db.get("mailAccounts").is_none());
        assert!(upgrade(&json!({"schema": 14})).is_err());
        assert!(upgrade(&json!([1])).is_err());
    }

    #[test]
    fn fingerprints_ignore_key_order_and_float_spelling() {
        let a: Value = serde_json::from_str(r#"{"b": 1.0, "a": [1, {"y": 2, "x": 3}]}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"a": [1, {"x": 3, "y": 2}], "b": 1}"#).unwrap();
        assert_eq!(fingerprint(&a), fingerprint(&b));
        assert_ne!(fingerprint(&a), fingerprint(&json!({"a": [1, {"x": 3, "y": 2}], "b": 2})));
        assert_ne!(fingerprint(&json!([1, 2])), fingerprint(&json!([2, 1])));
    }

    #[test]
    fn pictures_compare_by_name_and_cards_name_their_assets() {
        let s = json!({"images": {"b": "BBBB", "a": "AAAA"}, "settings": {"board:card:1": {"asset": "a"}, "board:card:2": {"asset": "a"}, "period-data": {}}});
        assert_eq!(without_image_data(&s)["images"], json!(["a", "b"]));
        assert_eq!(assets(&s), ["a"]);
    }
}
