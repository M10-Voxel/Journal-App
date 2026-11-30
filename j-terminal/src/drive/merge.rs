//! The three-way merge of the app's `src/sync/merge.ts`: independent object fields are merged; the same field changed on
//! both sides, or deleted on one and changed on the other, is a conflict. Arrays are atomic (a repeat rule or an order
//! must not be rearranged silently). `None` is a missing value (JavaScript's `undefined`).
use journal_core::sync::same_sync_value;
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Conflict { pub path: String, pub base: Option<Value>, pub local: Option<Value>, pub remote: Option<Value> }

#[derive(Clone, Debug)]
pub struct Merged { pub value: Option<Value>, pub conflicts: Vec<Conflict> }

fn equal(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) { (None, None) => true, (Some(a), Some(b)) => same_sync_value(a, b), _ => false }
}

fn escape(key: &str) -> String { key.replace('~', "~0").replace('/', "~1") }

pub fn merge_three_way(base: Option<&Value>, local: Option<&Value>, remote: Option<&Value>) -> Merged {
    let mut conflicts = Vec::new();
    let value = merge(base, local, remote, String::new(), &mut conflicts);
    Merged { value, conflicts }
}

fn merge(b: Option<&Value>, l: Option<&Value>, r: Option<&Value>, path: String, conflicts: &mut Vec<Conflict>) -> Option<Value> {
    if equal(l, r) { return l.cloned(); }
    if equal(l, b) { return r.cloned(); }
    if equal(r, b) { return l.cloned(); }
    if let (None | Some(Value::Object(_)), Some(Value::Object(lo)), Some(Value::Object(ro))) = (b, l, r) {
        let bo = b.and_then(Value::as_object);
        let mut keys: Vec<&String> = Vec::new();
        for key in bo.into_iter().flat_map(|o| o.keys()).chain(lo.keys()).chain(ro.keys()) {
            if !keys.contains(&key) { keys.push(key); }
        }
        let mut result = Map::new();
        for key in keys {
            let at = format!("{path}/{}", escape(key));
            if let Some(value) = merge(bo.and_then(|o| o.get(key)), lo.get(key), ro.get(key), at, conflicts) {
                result.insert(key.clone(), value);
            }
        }
        return Some(Value::Object(result));
    }
    conflicts.push(Conflict { path, base: b.cloned(), local: l.cloned(), remote: r.cloned() });
    l.cloned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Local, Remote }

/// Every conflicting field takes this device's or the cloud's value (as `resolveConflicts` in the app).
pub fn resolve(merged: &Merged, side: Side) -> Result<Value, String> {
    let mut value = merged.value.clone().ok_or("Ungültiger Abgleich.")?;
    for conflict in &merged.conflicts {
        let parts: Vec<String> = conflict.path.strip_prefix('/').unwrap_or_default().split('/')
            .map(|part| part.replace("~1", "/").replace("~0", "~")).collect();
        let (last, parents) = parts.split_last().ok_or("Ungültiger Konfliktpfad")?;
        let mut target = &mut value;
        for part in parents { target = target.get_mut(part.as_str()).ok_or("Ungültiger Konfliktpfad")?; }
        let target = target.as_object_mut().ok_or("Ungültiger Konfliktpfad")?;
        match if side == Side::Local { &conflict.local } else { &conflict.remote } {
            Some(replacement) => { target.insert(last.clone(), replacement.clone()); }
            None => { target.remove(last); }
        }
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(b: Value, l: Value, r: Value) -> Merged { merge_three_way(Some(&b), Some(&l), Some(&r)) }

    #[test]
    fn independent_fields_merge_and_numbers_compare_by_value() {
        let merged = run(json!({"a": 1, "b": 1, "c": {"x": 1, "y": 1}}), json!({"a": 2, "b": 1, "c": {"x": 2, "y": 1}}), json!({"a": 1, "b": 3, "c": {"x": 1, "y": 3}, "n": 1}));
        assert!(merged.conflicts.is_empty());
        assert_eq!(merged.value.unwrap(), json!({"a": 2, "b": 3, "c": {"x": 2, "y": 3}, "n": 1}));
        // 1.0 from Rust and 1 from JavaScript are the same value.
        let merged = run(json!({"o": 1.0}), json!({"o": 1}), json!({"o": 1.0}));
        assert!(merged.conflicts.is_empty());
    }

    #[test]
    fn deletions_arrays_and_concurrent_edits() {
        // A deletion on one side with the other unchanged deletes.
        let merged = run(json!({"a": 1, "b": 2}), json!({"b": 2}), json!({"a": 1, "b": 2}));
        assert_eq!(merged.value.unwrap(), json!({"b": 2}));
        // Arrays are whole values.
        let merged = run(json!({"r": [1, 2]}), json!({"r": [1, 2, 3]}), json!({"r": [0, 1, 2]}));
        assert_eq!(merged.conflicts.len(), 1);
        assert_eq!(merged.conflicts[0].path, "/r");
        // Deleted here, changed there.
        let merged = run(json!({"e": {"t": "a"}}), json!({}), json!({"e": {"t": "b"}}));
        assert_eq!(merged.conflicts[0], Conflict { path: "/e".into(), base: Some(json!({"t": "a"})), local: None, remote: Some(json!({"t": "b"})) });
        // Without a base (the first sync) both sides' new records stay; the same record differing is a conflict per field.
        let merged = merge_three_way(None, Some(&json!({"x": {"a": 1, "b": 1}, "l": 1})), Some(&json!({"x": {"a": 1, "b": 2}, "r": 1})));
        assert_eq!(merged.conflicts.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["/x/b"]);
        assert_eq!(merged.value.as_ref().unwrap()["l"], 1);
        assert_eq!(merged.value.as_ref().unwrap()["r"], 1);
    }

    #[test]
    fn conflicts_resolve_to_either_side_with_escaped_paths() {
        let merged = run(json!({"a/b": {"~t": 1}, "d": 1}), json!({"a/b": {"~t": 2}, "d": 2}), json!({"a/b": {"~t": 3}}));
        assert_eq!(merged.conflicts.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["/a~1b/~0t", "/d"]);
        assert_eq!(resolve(&merged, Side::Local).unwrap(), json!({"a/b": {"~t": 2}, "d": 2}));
        assert_eq!(resolve(&merged, Side::Remote).unwrap(), json!({"a/b": {"~t": 3}}));
    }
}
