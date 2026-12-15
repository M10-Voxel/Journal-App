use serde_json::Value;
use journal_core::calendar_ics as calendar;

#[tauri::command]
pub fn calendar_occurrences(ics: String, from: String, to: String, limit: usize, until: Option<String>) -> Result<Vec<String>, String> {
    calendar::calendar_occurrences(ics, from, to, limit, until)
}
#[tauri::command]
pub fn calendar_with_start(ics: String, start: String) -> Result<String, String> {
    calendar::calendar_with_start(ics, start)
}
#[tauri::command]
pub fn calendar_import(content: String, year: i32, timezone: String, labels: Option<Value>) -> Result<Value, String> {
    calendar::calendar_import(content, year, timezone, labels)
}
#[tauri::command]
pub fn calendar_export(days: Vec<Value>, now: String, timezone: String, untitled: String) -> Result<String, String> {
    calendar::calendar_export(days, now, timezone, untitled)
}
