//! Templates for entries (`/Vorlage Name` makes or changes one, `#Name` in the search bar opens it). A template keeps
//! everything of an entry except its day: the type, the title, the times, the repetition, the tag, the reminder, the icon,
//! the description and the importance. They live in a file of J-TerminaL beside its settings, not in the journal.
//!
//! The title may have gaps, written as `...` (or `…`), with a hint in brackets right after: "Vorlesung ...[Fach] Uni".
//! Opening the template shows each gap as a field of its own in the title (the hint grey while it is empty); typing fills
//! it, Tab goes to the next one. Gaps left open fall out when the entry is created.
use std::{fs, io, ops::Range, path::PathBuf};
use serde::{Deserialize, Serialize};
use crate::engine::parse::fold;
use crate::repeat::Rule;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Template {
    pub name: String,
    /// "calendar", "event", "task" or "note".
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub end: Option<u32>,
    /// Its start is the day it was made on; opening the template moves it to the entry's day.
    #[serde(skip_serializing_if = "Option::is_none")] pub repeat: Option<Rule>,
    #[serde(skip_serializing_if = "Option::is_none")] pub tag: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")] pub description: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub priority: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub reminder: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub icon: Option<String>,
}

/// The templates and the file they are kept in (none: only in memory, as in tests without a folder).
#[derive(Clone, Debug, Default)]
pub struct Templates {
    pub list: Vec<Template>,
    path: Option<PathBuf>,
}

impl Templates {
    pub fn load(path: Option<PathBuf>) -> io::Result<Self> {
        let list = match &path {
            Some(path) => match fs::read(path) {
                Ok(data) => serde_json::from_slice(&data)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
                Err(error) => return Err(error),
            },
            None => Vec::new(),
        };
        Ok(Self { list, path })
    }

    /// The template of this name (the case and umlauts do not matter).
    pub fn find(&self, name: &str) -> Option<&Template> {
        let wanted = fold(name.trim());
        self.list.iter().find(|t| fold(&t.name) == wanted)
    }

    /// The templates whose name starts with what is typed (then those that contain it), by name.
    pub fn matching(&self, query: &str) -> Vec<&Template> {
        let query = fold(query.trim());
        let mut found: Vec<_> = self.list.iter().filter(|t| fold(&t.name).contains(&query)).collect();
        found.sort_by_key(|t| (!fold(&t.name).starts_with(&query), fold(&t.name)));
        found
    }

    /// Kept under its name: a template of the same name is replaced.
    pub fn put(&mut self, template: Template) -> io::Result<()> {
        let mut list = self.list.clone();
        let wanted = fold(&template.name);
        match list.iter_mut().find(|t| fold(&t.name) == wanted) {
            Some(old) => *old = template,
            None => list.push(template),
        }
        self.write(list)
    }

    pub fn remove(&mut self, name: &str) -> io::Result<bool> {
        let wanted = fold(name.trim());
        let list: Vec<_> = self.list.iter().filter(|t| fold(&t.name) != wanted).cloned().collect();
        let removed = list.len() != self.list.len();
        if removed { self.write(list)?; }
        Ok(removed)
    }

    fn write(&mut self, list: Vec<Template>) -> io::Result<()> {
        if let Some(path) = &self.path { crate::settings::write_json(path, &list)?; }
        self.list = list;
        Ok(())
    }
}

/// A name for a template: what follows `#`, so no spaces at the ends and none of `#`.
pub fn clean_name(name: &str) -> String { name.trim().trim_start_matches('#').trim().to_string() }

const GAPS: [&str; 2] = ["...", "…"];

/// The gaps of a title (byte ranges), in order.
pub fn gaps(title: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < title.len() {
        let rest = &title[at..];
        if let Some(gap) = GAPS.iter().find(|gap| rest.starts_with(**gap)) {
            // A longer run of dots is one gap; a hint in brackets right after belongs to it.
            let mut end = at + gap.len();
            while title[end..].starts_with('.') || title[end..].starts_with('…') { end += title[end..].chars().next().map_or(1, char::len_utf8); }
            if title[end..].starts_with('[') {
                if let Some(close) = title[end..].find(']') { end += close + 1; }
            }
            out.push(at..end);
            at = end;
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// A part of a title with gaps: its words, or a gap (its hint, and what is written into it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece { Text(String), Gap { hint: String, value: String } }

/// The hint of a gap as written ("...[Name]" → "Name", "..." → "").
fn hint(gap: &str) -> String {
    gap.find('[').map_or_else(String::new, |open| gap[open + 1..gap.len() - 1].trim().to_string())
}

/// The title as its words and its gaps (all empty); none without gaps.
pub fn pieces(title: &str) -> Option<Vec<Piece>> {
    let found = gaps(title);
    if found.is_empty() { return None; }
    let mut out = Vec::new();
    let mut last = 0;
    for gap in found {
        if gap.start > last { out.push(Piece::Text(title[last..gap.start].to_string())); }
        out.push(Piece::Gap { hint: hint(&title[gap.clone()]), value: String::new() });
        last = gap.end;
    }
    if last < title.len() { out.push(Piece::Text(title[last..].to_string())); }
    Some(out)
}

/// At most this many gaps are fields of their own (a title with more is written as it is).
pub const MAX_GAPS: usize = 6;

pub fn gap_count(pieces: &[Piece]) -> usize { pieces.iter().filter(|piece| matches!(piece, Piece::Gap { .. })).count() }

/// The title again: a gap filled gives its words; one left empty stays a gap (with its hint), to fall out later.
pub fn compose(pieces: &[Piece]) -> String {
    pieces.iter().map(|piece| match piece {
        Piece::Text(text) => text.clone(),
        Piece::Gap { value, .. } if !value.trim().is_empty() => value.trim().to_string(),
        Piece::Gap { hint, .. } if hint.is_empty() => "...".to_string(),
        Piece::Gap { hint, .. } => format!("...[{hint}]"),
    }).collect()
}

/// The title with the gaps left open taken out.
pub fn without_gaps(title: &str) -> String {
    if gaps(title).is_empty() { return title.trim().to_string(); }
    let mut out = String::new();
    let mut last = 0;
    for gap in gaps(title) {
        out.push_str(&title[last..gap.start]);
        last = gap.end;
    }
    out.push_str(&title[last..]);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_in_a_title() {
        assert_eq!(gaps("Vorlesung ... Uni"), vec![10..13]);
        assert_eq!(gaps("... trifft …, um ...."), vec![0..3, 11..14, 19..23]);
        assert_eq!(gaps("Ohne Lücke"), Vec::<Range<usize>>::new());
    }

    #[test]
    fn a_gap_may_carry_a_hint() {
        assert_eq!(gaps("Vorlesung ...[Fach] Uni"), vec![10..19]);
        assert_eq!(gaps("Offen ...[ohne Ende"), vec![6..9], "Without its closing bracket it is no hint.");
        assert_eq!(pieces("Treffen mit ...[Name] in ..."), Some(vec![
            Piece::Text("Treffen mit ".into()), Piece::Gap { hint: "Name".into(), value: String::new() },
            Piece::Text(" in ".into()), Piece::Gap { hint: String::new(), value: String::new() },
        ]));
        assert_eq!(pieces("Ohne"), None);
        let mut filled = pieces("Treffen mit ...[Name] in ...").unwrap();
        filled[1] = Piece::Gap { hint: "Name".into(), value: "Anna ".into() };
        assert_eq!(compose(&filled), "Treffen mit Anna in ...");
        assert_eq!(without_gaps(&compose(&filled)), "Treffen mit Anna in");
        assert_eq!(without_gaps("Vorlesung ...[Fach] Uni"), "Vorlesung Uni");
        assert_eq!(compose(&pieces("Vorlesung ...[Fach] Uni").unwrap()), "Vorlesung ...[Fach] Uni", "Untouched, it stays as written.");
    }

    #[test]
    fn open_gaps_fall_out() {
        assert_eq!(without_gaps("Vorlesung ... Uni"), "Vorlesung Uni");
        assert_eq!(without_gaps("Geburtstag ..."), "Geburtstag");
        assert_eq!(without_gaps("Anna … Geburtstag"), "Anna Geburtstag");
        assert_eq!(without_gaps("Nichts offen"), "Nichts offen");
    }

    #[test]
    fn kept_found_replaced_and_removed() {
        let dir = std::env::temp_dir().join(format!("j-terminal-templates-{}", uuid::Uuid::new_v4()));
        let path = dir.join("j-terminal-templates.json");
        let mut templates = Templates::load(Some(path.clone())).unwrap();
        assert!(templates.list.is_empty());
        templates.put(Template { name: "Geburtstag".into(), kind: "event".into(), title: "... hat Geburtstag".into(), icon: Some("cake".into()), ..Template::default() }).unwrap();
        templates.put(Template { name: "Vorlesung".into(), kind: "calendar".into(), title: "Vorlesung ... Uni".into(), start: Some(600), ..Template::default() }).unwrap();
        templates.put(Template { name: "geburtstag".into(), kind: "event".into(), title: "Geburtstag von ...".into(), ..Template::default() }).unwrap();
        let again = Templates::load(Some(path.clone())).unwrap();
        assert_eq!(again.list.len(), 2);
        assert_eq!(again.find("GEBURTSTAG").unwrap().title, "Geburtstag von ...");
        assert_eq!(again.matching("vor").iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Vorlesung"]);
        assert_eq!(again.matching("").len(), 2);
        let mut again = again;
        assert!(again.remove("Vorlesung").unwrap());
        assert!(!again.remove("Vorlesung").unwrap());
        assert_eq!(Templates::load(Some(path)).unwrap().list.len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn names_lose_the_sign() {
        assert_eq!(clean_name("  #Geburtstag "), "Geburtstag");
    }
}
