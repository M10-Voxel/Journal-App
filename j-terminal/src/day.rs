//! The day view as something to work in (docs/plan.md, 0c; docs/input.md): the keyboard walks through the day's title,
//! its entries, the dials and the activities; what the app's day page does with an entry works here with the same
//! shortcuts (`Alt+A/E/N`, `Alt+D/X/P/M/T/U/G/I/B`, …). With the mouse, a click on an entry's symbol opens a narrow
//! panel that comes out of the window at the left: the entry's settings, and the pickers (a month for planning, the
//! clock, the tags, the icons, the reminders, the description) in that same place.
//!
//! Every change is written at once through `journal-core`: the day is read, changed (`day_ops`) and saved, so another
//! program's changes are never overwritten. The model has no window; `form.rs` hands it the store and the warm data.
use std::collections::BTreeSet;
use chrono::{Datelike, NaiveDate};
use journal_core::storage::{Day, LinkedChange, Store};
use crate::calendar::Rgb;
use crate::day_ops as ops;
use crate::day_view::{self, DayView, Item, RowKind};
use crate::form::{COMMON_ICONS, REMINDERS};
use crate::icons;
use crate::repeat;
use crate::snapshot::Snapshot;
use crate::texts::{day_texts, form_texts, texts, Language};
use crate::features::{Features, Module, View};

/// A key as the day view gets it (from the focus scope or the text inputs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum K { Up, Down, Left, Right, Enter, Escape, Tab, BackTab, Delete, Backspace, Home, End, PageUp, PageDown, Space, Char(char) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods { pub shift: bool, pub ctrl: bool, pub alt: bool }

/// What the window has to do after a key or a click.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Out {
    /// The keyboard goes back to the search bar.
    pub to_search: bool,
    /// The day view's own keys (the focus scope) get the keyboard.
    pub focus: bool,
    /// The text input of the line being written gets the keyboard (with this text, all selected).
    pub edit: Option<String>,
    /// The panel's text input gets the keyboard.
    pub side_text: Option<String>,
    /// Another day is to be shown (Alt+T on a trace).
    pub go_to: Option<NaiveDate>,
    /// Something was written: the calendar shows it anew.
    pub changed: bool,
    /// A tag was made in the picker: the tag editor opens on it (its colour and icon).
    pub edit_tag: Option<String>,
    /// The entry's repetition is to be edited (Alt+W): the form opens on it (the day it is stored on, its id) with the
    /// sentence of its repetition, Enter saves and comes back.
    pub repeat: Option<(NaiveDate, String)>,
}

/// What is written in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditTarget {
    Title, Entry(String), New { kind: &'static str, after: Option<String>, tag: Option<String> },
    /// The note of the day or the period (over several lines).
    Note,
    /// An entry of a week's … year's own list, or a new one of its kind after another.
    PeriodEntry(String), NewPeriodEntry { note: bool, after: Option<String> },
}

/// Navigation shared by both planning months. Shift previews a range until Space commits it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanCursor {
    pub date: NaiveDate,
    anchor: Option<NaiveDate>,
    painting: Option<bool>,
    touched: bool,
}

impl PlanCursor {
    pub fn new(date: NaiveDate) -> Self { Self { date, anchor: None, painting: None, touched: false } }
    pub fn preview(&self, date: NaiveDate) -> bool {
        self.anchor.is_some_and(|a| (a.min(self.date)..=a.max(self.date)).contains(&date))
    }
    pub fn travel(&mut self, next: NaiveDate, shift: bool, own: NaiveDate, picked: &mut BTreeSet<NaiveDate>) {
        if let Some(select) = self.painting {
            self.apply(self.date, next, own, picked, select);
        } else if shift {
            self.anchor.get_or_insert(self.date);
        } else {
            self.anchor = None;
        }
        self.date = next;
    }
    pub fn space(&mut self, own: NaiveDate, picked: &mut BTreeSet<NaiveDate>) {
        if self.painting.is_some() { return; }
        let anchor = self.anchor.take().unwrap_or(self.date);
        let select = Self::range(anchor, self.date, own).any(|date| !picked.contains(&date));
        self.painting = Some(select || anchor == own && self.date == own);
        self.apply(anchor, self.date, own, picked, select);
    }
    fn range(a: NaiveDate, b: NaiveDate, own: NaiveDate) -> impl Iterator<Item = NaiveDate> {
        a.min(b).iter_days().take_while(move |date| *date <= a.max(b)).filter(move |date| *date != own)
    }
    fn apply(&mut self, a: NaiveDate, b: NaiveDate, own: NaiveDate, picked: &mut BTreeSet<NaiveDate>, select: bool) {
        for date in Self::range(a, b, own) {
            self.touched = true;
            if select { picked.insert(date); } else { picked.remove(&date); }
        }
    }
    pub fn release_space(&mut self) { self.painting = None; }
    fn targets(&self, own: NaiveDate, picked: &BTreeSet<NaiveDate>) -> Vec<NaiveDate> {
        if !self.touched && picked.is_empty() && self.date != own {
            return vec![self.date];
        }
        picked.iter().copied().collect()
    }
    pub fn click(&mut self, date: NaiveDate, own: NaiveDate, picked: &mut BTreeSet<NaiveDate>) {
        if date == own { return; }
        *self = Self::new(date);
        self.touched = true;
        if !picked.remove(&date) { picked.insert(date); }
    }
}

/// The panel at the left: the actions of an entry, or one of its pickers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideView {
    Actions,
    Delete(Vec<DeleteScope>),
    Tags,
    Icons,
    Reminders,
    /// The clock: the start and the end (none: only the moment) in minutes since the day's midnight, which of them and which
    /// part of it has the arrows, digits typed so far.
    Time { minutes: Option<u32>, end: Option<u32>, on_end: bool, on_minutes: bool, typed: String },
    /// The planning month and all confirmed target dates.
    Plan { cursor: PlanCursor, picked: BTreeSet<NaiveDate> },
    Description,
    /// An activity's note of the day (`Side::entry` is then the activity's id), written in the popover (Strg+K → Notiz).
    ActivityNote,
    /// A tag of the tag list is to be deleted (Alt+Entf or Strg+K on it): its id and name, asked first.
    TagDelete { tag: String, name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteScope {
    pub label: String,
    pub ids: Vec<String>,
    /// How much it takes, for the actions (bottom up): 3 only this one, 2 every same weekday, 1 the following, 0 all.
    pub rank: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side { pub entry: String, pub view: SideView, pub pick: usize }

/// One action of an entry in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Status, Kind, Priority, Tag, Time, Reminder, Icon, Description, Tomorrow, Plan, Repeat, Jump, Back, BackHere, Delete }

/// What Strg+K offers on an activity: its note (when it has one), its tick, the timer (start, pause, stop) and its time
/// taken back (the minutes typed and the time the timer put into the calendar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityAction { Note, Done, Timer, Stop, Reset }

/// A line of an activity's actions.
#[derive(Clone, Debug, PartialEq)]
pub struct ActivityLine { pub action: ActivityAction, pub icon: &'static str, pub label: String, pub value: String, pub on: bool, pub danger: bool }

/// The panel as drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidePanel {
    /// 0 actions, 1 tags, 2 icons, 3 reminders, 4 clock, 5 month, 6 description.
    pub kind: u8,
    pub title: String,
    pub heading: String,
    pub heading_icon: &'static str,
    pub rows: Vec<SideRow>,
    /// The start's hours and minutes, and whether the minutes have the arrows (of the start or the end).
    pub clock: (String, String, bool),
    /// The end's hours and minutes (empty: none), and whether the arrows are there.
    pub clock_end: (String, String, bool),
    pub month: String,
    pub weekdays: Vec<String>,
    pub cells: Vec<Cell>,
    /// The planning month's confirming line ("Planen auf Mi 25.11.").
    pub confirm: String,
    pub text: String,
    pub placeholder: String,
}

impl SidePanel {
    pub fn set_month(&mut self, cursor: NaiveDate, today: NaiveDate, language: Language, own: Option<NaiveDate>, earliest: Option<NaiveDate>, picked: impl Fn(NaiveDate) -> bool) {
        self.month = format!("{} {}", texts(language).months[cursor.month0() as usize], cursor.year());
        self.weekdays = day_texts(language).weekdays.iter().map(|w| w.chars().take(2).collect()).collect();
        let first = NaiveDate::from_ymd_opt(cursor.year(), cursor.month(), 1).unwrap();
        self.cells = (0..42).map(|n| {
            let offset = n - i64::from(first.weekday().num_days_from_monday());
            let Some(date) = first.checked_add_signed(chrono::Duration::days(offset)) else {
                return Cell { disabled: true, ..Cell::default() };
            };
            Cell {
                label: date.day().to_string(), date, in_month: date.month() == cursor.month(),
                today: date == today, cursor: date == cursor, picked: picked(date), own: own == Some(date),
                pending: false, disabled: own == Some(date) || earliest.is_some_and(|first| date < first),
            }
        }).collect();
    }
}

/// One action of an entry as listed behind Strg+K.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionLine { pub action: Action, pub icon: String, pub label: String, pub value: String, pub on: bool, pub color: Option<Rgb>, pub danger: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SideRow { pub icon: String, pub label: String, pub value: String, pub selected: bool, pub on: bool, pub color: Option<Rgb>, pub danger: bool }

/// The line that makes a tag or a folder of what is typed: „Sport“ anlegen.
pub(crate) fn new_row(label: String, selected: bool) -> SideRow {
    SideRow { icon: "plus".into(), label, selected, ..Default::default() }
}

pub(crate) fn tag_row(tag: Option<&journal_core::storage::Tag>, current: Option<&str>, selected: bool, none: &str) -> SideRow {
    SideRow {
        label: tag.map_or(none, |t| &t.name).to_owned(),
        icon: tag.and_then(|t| t.icon.as_deref()).filter(|n| icons::exists(n)).unwrap_or_default().to_owned(),
        selected, on: current == tag.map(|t| t.id.as_str()),
        color: tag.and_then(|t| crate::calendar::parse_color(&t.color)),
        ..Default::default()
    }
}

/// Both tag pickers preserve the journal order and rank prefix matches first.
pub(crate) fn tag_indices(tags: &[journal_core::storage::Tag], query: &str) -> Vec<Option<usize>> {
    let query = crate::engine::parse::fold(query.trim());
    if query.is_empty() { return std::iter::once(None).chain((0..tags.len()).map(Some)).collect(); }
    let mut found: Vec<_> = tags.iter().enumerate().filter_map(|(i, tag)| {
        let name = crate::engine::parse::fold(&tag.name);
        name.contains(&query).then(|| (!name.starts_with(&query), i))
    }).collect();
    found.sort_by_key(|(later, _)| *later);
    found.into_iter().map(|(_, i)| Some(i)).collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell { pub label: String, pub date: NaiveDate, pub in_month: bool, pub today: bool, pub cursor: bool, pub picked: bool, pub own: bool, pub pending: bool, pub disabled: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Combined, Entries, Chart }

pub const EDIT_BACK: usize = day_view::CHART_DAYS - 1;

/// What the day view needs from the rest: the store and the warm data, the day shown and the clock.
pub struct Ctx<'a> {
    pub store: Option<&'a mut Store>,
    pub snapshot: Option<&'a mut Snapshot>,
    pub date: NaiveDate,
    pub today: NaiveDate,
    pub language: Language,
    /// Milliseconds since 1970.
    pub now: i64,
    /// The view shown (a day, or the week … year around `date`) and what it shows (F1 → Funktionen).
    pub view: View,
    pub features: Features,
    pub page: Page,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DayPane {
    pub cursor: Option<Item>,
    pub edit: Option<(EditTarget, String)>,
    pub side: Option<Side>,
    /// The panel's text (an icon search, a description).
    pub side_text: String,
    /// None selects a series. Some(0) edits the day shown, Some(1..=3) a previous day.
    chart_back: Option<usize>,
    /// Digits typed on a dial or an activity.
    typed: String,
    pub message: Option<(String, bool)>,
    /// The icon grid shows every icon (after its last cell, „…“, was chosen), not only the common ones.
    all_icons: bool,
}

fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
impl Ctx<'_> {
    pub fn clock() -> i64 { now_ms() }
}

impl DayPane {
    // ----- Reading -----

    /// The day itself, as stored.
    fn load(cx: &Ctx) -> Option<Day> { cx.store.as_ref()?.load(&cx.date.to_string()).ok() }

    /// The day view as drawn: the lines with what is chosen and written marked; a new entry being written has its own
    /// line where it will stand.
    pub fn view(&self, cx: &Ctx) -> DayView {
        let mut view = self.plain_view(cx);
        let editing = match &self.edit {
            Some((EditTarget::Title, _)) => Some(Item::Title), Some((EditTarget::Entry(id), _)) => Some(Item::Entry(id.clone())),
            Some((EditTarget::Note, _)) => Some(Item::Note), Some((EditTarget::PeriodEntry(id), _)) => Some(Item::PeriodEntry(id.clone())),
            _ => None,
        };
        for row in &mut view.rows {
            row.selected = row.item.is_some() && row.item == self.cursor && self.edit.is_none();
            row.editing = row.item.is_some() && row.item == editing;
            for dial in &mut row.dials { dial.selected = Some(&dial.item) == self.cursor.as_ref() && self.edit.is_none(); }
        }
        if let Some((EditTarget::New { kind, after, .. }, _)) = &self.edit {
            let dt = day_texts(cx.language);
            view.rows.retain(|row| row.kind != RowKind::Empty || row.label != dt.nothing);
            let at = after.as_ref().and_then(|id| view.rows.iter().position(|row| row.item == Some(Item::Entry(id.clone()))))
                .map(|at| at + 1).or_else(|| view.rows.iter().position(|row| row.kind == RowKind::Heading && (row.icon == "gauge" || row.icon == "activity"))).unwrap_or(view.rows.len());
            view.rows.insert(at, day_view::Row { editing: true, icon: day_view::kind_icon(kind), ..day_view::Row::new(RowKind::Entry, "") });
        }
        // A new entry of a period's own list: after the one it follows, else at the end of the list.
        if let Some((EditTarget::NewPeriodEntry { note, after }, _)) = &self.edit {
            let dt = day_texts(cx.language);
            view.rows.retain(|row| row.kind != RowKind::Empty || row.label != dt.period_nothing);
            let at = after.as_ref().and_then(|id| view.rows.iter().position(|row| row.item == Some(Item::PeriodEntry(id.clone())))).map(|at| at + 1)
                .or_else(|| view.rows.iter().rposition(|row| matches!(row.item, Some(Item::PeriodEntry(_)))).map(|at| at + 1))
                .or_else(|| view.rows.iter().position(|row| row.kind == RowKind::Heading && row.icon == "journal-journal").map(|at| at + 1))
                .unwrap_or(view.rows.len());
            view.rows.insert(at, day_view::Row { editing: true, icon: if *note { "journal-note" } else { "journal-task" }, ..day_view::Row::new(RowKind::Entry, "") });
        }
        view
    }

    /// The key of the period shown in the period data (`day:2026-11-18`, `week:2026-11-16` …).
    fn period_key(cx: &Ctx) -> String { cx.view.period_key(cx.date) }

    /// The day a checklist's tick, minutes and timer belong to: the day shown, or today in a period that holds it.
    fn activity_day(cx: &Ctx) -> Option<String> {
        if cx.view == View::Day { return Some(cx.date.to_string()); }
        let (start, end) = cx.view.bounds(cx.date);
        (cx.today >= start && cx.today <= end).then(|| cx.today.to_string())
    }

    /// The period's own entry by id.
    fn period_entry(cx: &Ctx, id: &str) -> Option<day_view::PeriodEntry> {
        cx.snapshot.as_ref()?.period.entries.get(&Self::period_key(cx))?.iter().find(|entry| entry.id == id).cloned()
    }

    fn plain_view(&self, cx: &Ctx) -> DayView {
        let own = Self::load(cx);
        let timers = cx.store.as_ref().and_then(|store| store.activity_timers().ok()).unwrap_or_default();
        let empty = (std::collections::BTreeMap::new(), Vec::new(), day_view::PeriodData::default());
        // A week's … year's checklist adds the calendar time of the activities' tags (as the app's `useCalendarMinutes`).
        let calendar = match (cx.view, cx.snapshot.as_deref(), cx.store.as_deref()) {
            (View::Day, _, _) => crate::analysis::CalendarMinutes::new(),
            (view, Some(snapshot), Some(store)) if cx.features.has(view, Module::Activities) => {
                let tags = crate::analysis::activity_tags(&snapshot.period);
                let (start, end) = view.bounds(cx.date);
                if tags.is_empty() { Default::default() } else { store.activity_minutes(&start.to_string(), &end.to_string(), &tags).unwrap_or_default() }
            }
            _ => Default::default(),
        };
        let source = match cx.snapshot.as_deref() {
            Some(snapshot) => day_view::Source { own: own.as_ref(), days: &snapshot.days, tags: &snapshot.tags, period: &snapshot.period, timers: &timers, now: cx.now, calendar: &calendar },
            None => day_view::Source { own: own.as_ref(), days: &empty.0, tags: &empty.1, period: &empty.2, timers: &timers, now: cx.now, calendar: &calendar },
        };
        let mut view = day_view::build(&source, cx.date, cx.today, cx.language, cx.view, &cx.features);
        if cx.page == Page::Entries { view.rows.retain(|row| row.kind != RowKind::Timer); }
        if cx.page == Page::Chart {
            // Keep timers of other days with the activities, including in the keyboard order.
            view.rows.sort_by_key(|row| row.kind == RowKind::Timer);
            if !view.rows.iter().any(|row| !row.dials.is_empty()) {
                view.rows.retain(|row| row.kind != RowKind::Dials && row.icon != "gauge");
            }
            let axis = view.chart_range();
            for dial in view.rows.iter_mut().flat_map(|row| &mut row.dials) {
                dial.chart(source.period, cx.date, self.chart_back.unwrap_or_default(), axis);
            }
        }
        view
    }

    fn items(&self, cx: &Ctx) -> Vec<Item> { self.plain_view(cx).items() }

    /// The day an entry is stored on: the day shown, or (an entry over several days, begun earlier) its first day.
    fn home(cx: &Ctx, id: &str) -> NaiveDate {
        if Self::load(cx).is_some_and(|day| day.entries.iter().any(|entry| entry.id == id)) { return cx.date; }
        cx.snapshot.as_ref()
            .and_then(|snapshot| snapshot.days.iter().find(|(date, entries)| **date <= cx.date && entries.iter().any(|entry| entry.id == id)))
            .map_or(cx.date, |(date, _)| *date)
    }

    /// An entry shown on the day, read from the day it is stored on.
    fn entry(cx: &Ctx, id: &str) -> Option<journal_core::storage::Entry> {
        cx.store.as_ref()?.load(&Self::home(cx, id).to_string()).ok()?.entries.into_iter().find(|entry| entry.id == id)
    }

    fn tags(cx: &Ctx) -> Vec<journal_core::storage::Tag> { cx.snapshot.as_ref().map(|s| s.tags.clone()).unwrap_or_default() }

    // ----- Writing -----

    /// Reads the day, changes it and saves it; the warm data learns the days touched.
    fn change(&mut self, cx: &mut Ctx, change: impl FnOnce(&mut Day, &[journal_core::storage::Tag]) -> Result<(), String>) -> Result<(), String> {
        let date = cx.date;
        self.change_at(cx, date, change)
    }

    /// Changes the day an entry is stored on (its first day, when it began before the day shown).
    fn change_entry(&mut self, cx: &mut Ctx, id: &str, change: impl FnOnce(&mut Day, &[journal_core::storage::Tag]) -> Result<(), String>) -> Result<(), String> {
        let date = Self::home(cx, id);
        self.change_at(cx, date, change)
    }

    fn change_at(&mut self, cx: &mut Ctx, date: NaiveDate, change: impl FnOnce(&mut Day, &[journal_core::storage::Tag]) -> Result<(), String>) -> Result<(), String> {
        let tags = Self::tags(cx);
        let Some(store) = cx.store.as_deref_mut() else { return Err(texts(cx.language).read_only.into()) };
        let mut day = store.load(&date.to_string()).map_err(|e| e.to_string())?;
        change(&mut day, &tags)?;
        let saved = store.save(day).map_err(|e| e.to_string())?;
        let mut dates = vec![date, cx.date];
        dates.extend(saved.touched.iter().filter_map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()));
        if let Some(snapshot) = cx.snapshot.as_deref_mut() { let _ = snapshot.reload_days(store, &dates); }
        Ok(())
    }

    /// Changes the period data (read fresh, so nothing written elsewhere is lost).
    fn change_period(&mut self, cx: &mut Ctx, change: impl FnOnce(&mut serde_json::Value)) -> Result<(), String> {
        let Some(store) = cx.store.as_deref_mut() else { return Err(texts(cx.language).read_only.into()) };
        let mut data: serde_json::Value = serde_json::from_str(&store.period_data().map_err(|e| e.to_string())?).unwrap_or_else(|_| serde_json::json!({}));
        change(&mut data);
        let json = serde_json::to_string(&data).map_err(|e| e.to_string())?;
        store.save_period_data(&json).map_err(|e| e.to_string())?;
        if let Some(snapshot) = cx.snapshot.as_deref_mut() { let _ = snapshot.set_period(store, &json); }
        Ok(())
    }

    fn report(&mut self, result: Result<(), String>) -> Out {
        match result { Ok(()) => { self.message = None; Out { changed: true, focus: true, ..Out::default() } } Err(error) => { self.message = Some((error, true)); Out { focus: true, ..Out::default() } } }
    }

    // ----- The keyboard: from the search bar into the day and back -----

    /// ↓ from the search bar: the first line (or the given one).
    pub fn enter(&mut self, cx: &Ctx) -> Out {
        self.chart_back = None;
        self.cursor = self.items(cx).into_iter().next();
        self.typed.clear();
        Out { focus: true, ..Out::default() }
    }

    pub fn focus_period(&mut self, cx: &Ctx, rating: bool) -> Out {
        self.chart_back = None;
        self.cursor = if rating && cx.page == Page::Chart {
            self.items(cx).into_iter().find(|item| matches!(item, Item::Value(_)))
        } else if rating {
            Some(Item::Value("rating".into()))
        } else {
            self.items(cx).into_iter().find(|item| matches!(item, Item::Activity(_)))
        };
        self.typed.clear();
        self.message = self.cursor.is_none().then(|| (day_texts(cx.language).no_activities.into(), false));
        Out { focus: self.cursor.is_some(), to_search: self.cursor.is_none(), ..Out::default() }
    }

    /// The day shown changed (or the window was shown again): nothing stays chosen or open.
    pub fn reset(&mut self) { *self = DayPane::default(); }

    fn step(&mut self, cx: &Ctx, by: i32) -> Out {
        let items = self.items(cx);
        self.typed.clear();
        let at = self.cursor.as_ref().and_then(|cursor| items.iter().position(|item| item == cursor));
        match at.map(|at| at as i32 + by) {
            Some(next) if next < 0 => { self.cursor = None; Out { to_search: true, ..Out::default() } }
            Some(next) => { self.cursor = items.get((next as usize).min(items.len().saturating_sub(1))).cloned(); Out { focus: true, ..Out::default() } }
            None => { self.cursor = if by > 0 { items.first().cloned() } else { items.last().cloned() }; Out { focus: true, ..Out::default() } }
        }
    }

    /// A key while the day view has the keyboard.
    pub fn key(&mut self, cx: &mut Ctx, key: K, mods: Mods) -> Out {
        // The app's shortcuts reach the entry also while its panel is open (a picker of theirs replaces it).
        // Alt+Entf in the tag list deletes a tag (after asking), never the entry.
        let tag_list = matches!(&self.side, Some(Side { view: SideView::Tags | SideView::TagDelete { .. }, .. }));
        if self.side.is_some() && mods.alt && self.edit.is_none() && !(tag_list && key == K::Delete) {
            if let Some(Side { view: SideView::Description, entry, .. }) = self.side.clone() { let text = self.side_text.clone(); let r = self.change_entry(cx, &entry, |day, _| ops::set_description(day, &entry, &text)); if let Err(error) = r { self.message = Some((error, true)); } }
            if let Some(Side { view: SideView::ActivityNote, entry, .. }) = self.side.clone() { let _ = self.save_activity_note(cx, &entry); }
            self.side = None;
            return self.alt_key(cx, key, mods);
        }
        if self.side.is_some() { return self.side_key(cx, key, mods); }
        if self.edit.is_some() { return self.edit_key(cx, key, mods); }
        if mods.alt { return self.alt_key(cx, key, mods); }
        let cursor = self.cursor.clone();
        if let (Page::Chart, Some(Item::Value(id))) = (cx.page, &cursor) {
            if let Some(back) = self.chart_back {
                match key {
                    K::Enter | K::Escape => return self.chart_focus(None),
                    K::Tab | K::BackTab => {
                        let older = key == K::BackTab || mods.shift;
                        return self.chart_focus(Some(if older { (back + 1).min(EDIT_BACK) } else { back.saturating_sub(1) }));
                    }
                    K::Up | K::Down => {
                        return self.step_value(cx, id, if key == K::Up { 1 } else { -1 });
                    }
                    _ => {}
                }
            } else {
                match key {
                    K::Enter => return self.chart_focus(Some(0)),
                    K::Left | K::Right => return self.step(cx, if key == K::Left { -1 } else { 1 }),
                    K::Char(_) | K::Delete | K::Backspace => return Out::default(),
                    _ => {}
                }
            }
        }
        match (key, cursor) {
            (K::Up | K::BackTab, _) => self.step(cx, -1),
            (K::Tab, _) if mods.shift => self.step(cx, -1),
            (K::Down | K::Tab, _) => self.step(cx, 1),
            (K::Escape, _) => { self.cursor = None; self.typed.clear(); Out { to_search: true, ..Out::default() } }
            (K::Enter, Some(Item::Title)) => self.start_edit(cx, EditTarget::Title),
            // The note: Enter writes in it (Esc or Strg+Enter writes it down); Entf empties it.
            (K::Enter, Some(Item::Note)) => self.start_edit(cx, EditTarget::Note),
            (K::Delete, Some(Item::Note)) => { let key = Self::period_key(cx); let r = self.change_period(cx, |data| ops::set_note(data, &key, "")); self.report(r) }
            // A period's own entry: Enter writes in it, Space ticks a task, Entf removes it.
            (K::Enter, Some(Item::PeriodEntry(id))) => self.start_edit(cx, EditTarget::PeriodEntry(id)),
            (K::Space, Some(Item::PeriodEntry(id))) => { let key = Self::period_key(cx); let r = self.change_period(cx, |data| ops::toggle_period_done(data, &key, &id)); self.report(r) }
            (K::Delete | K::Backspace, Some(Item::PeriodEntry(id))) => self.remove_period_entry(cx, &id),
            (K::Enter, Some(Item::Entry(id))) => match Self::entry(cx, &id) {
                Some(_) => self.start_edit(cx, EditTarget::Entry(id)),
                // Begun on an earlier day: it is changed there.
                None => { self.message = Some((day_texts(cx.language).foreign.into(), false)); Out { focus: true, ..Out::default() } }
            },
            (K::Space, Some(Item::Entry(id))) => { let r = self.change_entry(cx, &id, |day, _| ops::toggle_status(day, &id, false)); self.report(r) }
            (K::Delete | K::Backspace, Some(Item::Entry(id))) => self.delete(cx, &id),
            // A dial: ←/→ one step, digits set it, Entf takes it away.
            (K::Left | K::Right, Some(Item::Value(id))) => self.step_value(cx, &id, if key == K::Left { -1 } else { 1 }),
            (K::Char(digit @ '0'..='9'), Some(Item::Value(id))) => { self.typed.push(digit); let typed = self.typed.clone(); self.type_value(cx, &id, &typed) }
            (K::Char('-'), Some(Item::Value(id))) if self.typed.is_empty() => { self.typed.push('-'); let _ = id; Out { focus: true, ..Out::default() } }
            (K::Delete | K::Backspace, Some(Item::Value(id))) => { self.typed.clear(); self.set_value(cx, &id, None) }
            // An activity: Space ticks, digits and Enter set its minutes, Enter starts or pauses the timer, Shift+Enter stops it.
            // A period's checklist: its tick and timer are today's (while today lies in it); its time is the days'.
            (K::Space, Some(Item::Activity(id))) => { let Some(date) = Self::activity_day(cx) else { return Out { focus: true, ..Out::default() } }; let r = self.change_period(cx, |data| ops::toggle_activity(data, &date, &id)); self.report(r) }
            (K::Char(digit @ '0'..='9'), Some(Item::Activity(id))) if cx.view == View::Day && Self::tracks_time(cx, &id) => { self.typed.push(digit); Out { focus: true, ..Out::default() } }
            (K::Enter, Some(Item::Activity(id))) if !self.typed.is_empty() => {
                let minutes = self.typed.parse::<i64>().ok().map(|m| m.min(1440));
                self.typed.clear();
                let date = cx.date.to_string();
                let r = self.change_period(cx, |data| ops::set_minutes(data, &date, &id, minutes));
                self.report(r)
            }
            // Strg+Entf: the activity's time back (the minutes and what its timer put into the calendar).
            (K::Delete, Some(Item::Activity(id))) if mods.ctrl && Self::tracks_time(cx, &id) => {
                let Some(date) = Self::activity_day(cx) else { return Out { focus: true, ..Out::default() } };
                self.reset_activity_time(cx, &date, &id)
            }
            (K::Delete | K::Backspace, Some(Item::Activity(id))) if cx.view == View::Day => { self.typed.clear(); let date = cx.date.to_string(); let r = self.change_period(cx, |data| ops::set_minutes(data, &date, &id, None)); self.report(r) }
            (K::Enter, Some(Item::Activity(id))) => {
                let Some(date) = Self::activity_day(cx) else { return Out { focus: true, ..Out::default() } };
                // Without time (the app's „Zeit erfassen“ off) there is no timer: Enter ticks it, as Space.
                if !Self::tracks_time(cx, &id) { let r = self.change_period(cx, |data| ops::toggle_activity(data, &date, &id)); return self.report(r); }
                if mods.shift { self.stop_timer(cx, &date, &id) } else { self.toggle_timer(cx, &date, &id) }
            }
            (K::Enter, Some(Item::Timer(key))) => {
                let Some((date, id)) = key.split_once(':').map(|(d, i)| (d.to_string(), i.to_string())) else { return Out::default() };
                if mods.shift { self.stop_timer(cx, &date, &id) } else { self.toggle_timer(cx, &date, &id) }
            }
            _ => Out { focus: true, ..Out::default() },
        }
    }

    /// The app's shortcuts (`Alt+…`), on the chosen entry (new entries anywhere).
    fn alt_key(&mut self, cx: &mut Ctx, key: K, mods: Mods) -> Out {
        let lower = match key { K::Char(c) => Some(c.to_ascii_lowercase()), _ => None };
        // A week … year: Alt+A a task, Alt+N a note of its own list (when it shows one); Alt+↑/↓ moves one, Alt+Entf removes it.
        if cx.view != View::Day {
            if !mods.shift && cx.features.has(cx.view, Module::Entries) && matches!(lower, Some('a' | 'n')) {
                let after = match &self.cursor { Some(Item::PeriodEntry(id)) => Some(id.clone()), _ => None };
                return self.start_edit(cx, EditTarget::NewPeriodEntry { note: lower == Some('n'), after });
            }
            let Some(Item::PeriodEntry(id)) = self.cursor.clone() else { return Out { focus: true, ..Out::default() } };
            return match key {
                K::Up | K::Down => { let by = if key == K::Up { -1 } else { 1 }; let key = Self::period_key(cx); let r = self.change_period(cx, |data| { ops::move_period_entry(data, &key, &id, by); }); self.report(r) }
                K::Delete => self.remove_period_entry(cx, &id),
                _ => Out { focus: true, ..Out::default() },
            };
        }
        // New entries: after the chosen one.
        if !mods.shift { if let Some(kind) = match lower { Some('a') => Some("task"), Some('e') => Some("event"), Some('n') => Some("note"), _ => None } {
            let after = match &self.cursor { Some(Item::Entry(id)) => Self::entry(cx, id).map(|e| e.id), _ => None };
            return self.start_edit(cx, EditTarget::New { kind, after, tag: None });
        } }
        let Some(Item::Entry(id)) = self.cursor.clone() else { return Out { focus: true, ..Out::default() } };
        let Some(entry) = Self::entry(cx, &id) else { self.message = Some((day_texts(cx.language).foreign.into(), false)); return Out { focus: true, ..Out::default() } };
        let tags = Self::tags(cx);
        match (key, lower, mods.shift) {
            (K::Up | K::Down, _, _) => { let by = if key == K::Up { -1 } else { 1 }; let r = self.change_entry(cx, &id, |day, tags| if ops::move_by(day, tags, &id, by) { Ok(()) } else { Err(String::new()) }); if r.is_err() { return Out { focus: true, ..Out::default() } } self.report(Ok(())) }
            (K::Enter, _, _) => self.open_side(cx, &id, SideView::Actions),
            (K::Delete, _, _) => self.delete(cx, &id),
            (_, Some('e'), true) => { let r = self.change_entry(cx, &id, |day, tags| ops::set_kind(day, tags, &id, "event")); self.report(r) }
            (_, Some('a'), true) => { let r = self.change_entry(cx, &id, |day, tags| ops::set_kind(day, tags, &id, "task")); self.report(r) }
            (_, Some('n'), true) => { let r = self.change_entry(cx, &id, |day, tags| ops::set_kind(day, tags, &id, "note")); self.report(r) }
            (_, Some('d'), false) => { let r = self.change_entry(cx, &id, |day, _| ops::toggle_status(day, &id, false)); self.report(r) }
            (_, Some('x'), false) => { let r = self.change_entry(cx, &id, |day, _| ops::toggle_status(day, &id, true)); self.report(r) }
            (_, Some('p'), false) => { let r = self.change_entry(cx, &id, |day, tags| ops::toggle_priority(day, tags, &id)); self.report(r) }
            // Back to the day before the last move; with Strg to the day shown.
            (_, Some('m'), true) => self.take_back(cx, &id, if mods.ctrl { ops::Back::Here } else { ops::Back::Step }),
            (_, Some('m'), false) => { let r = self.change_entry(cx, &id, |day, _| ops::plan_tomorrow(day, &id)); self.report(r) }
            // On a trace Alt+T goes to where it went.
            (_, Some('t'), false) if entry.plan.is_some() => Out { go_to: entry.plan.as_ref().and_then(|plan| plan.targets.first()).and_then(|t| NaiveDate::parse_from_str(&t.date, "%Y-%m-%d").ok()), ..Out::default() },
            (_, Some('t'), false) => self.open_plan(cx, &id),
            (_, Some('w'), false) => self.open_repeat(cx, &id),
            (_, Some('u'), false) => self.open_side(cx, &id, clock_of(&entry)),
            (_, Some('g'), false) => { let _ = tags; self.open_side(cx, &id, SideView::Tags) }
            (_, Some('i'), false) => self.open_side(cx, &id, SideView::Icons),
            (_, Some('b'), false) => self.open_side(cx, &id, SideView::Description),
            (_, Some('r'), false) => self.open_side(cx, &id, SideView::Reminders),
            _ => Out { focus: true, ..Out::default() },
        }
    }

    fn delete(&mut self, cx: &mut Ctx, id: &str) -> Out {
        if Self::entry(cx, id).is_none() { self.message = Some((day_texts(cx.language).foreign.into(), false)); return Out { focus: true, ..Out::default() }; }
        let Some(store) = cx.store.as_deref() else { return self.report(Err(texts(cx.language).read_only.into())); };
        let mut scopes = match delete_scopes(store, id, Self::home(cx, id), cx.language) {
            Ok(scopes) => scopes,
            Err(error) => return self.report(Err(error)),
        };
        if scopes.len() > 1 { return self.open_side(cx, id, SideView::Delete(scopes)); }
        if scopes.is_empty() { return Out::default(); }
        self.remove_entries(cx, id, scopes.remove(0).ids)
    }

    /// A moved entry goes back (`ops::take_back`): the trace it is asked on stays chosen, else the line after the entry.
    fn take_back(&mut self, cx: &mut Ctx, id: &str, back: ops::Back) -> Out {
        let dt = day_texts(cx.language);
        let Some(store) = cx.store.as_deref_mut() else { return self.report(Err(texts(cx.language).read_only.into())) };
        let to = ops::back_to(store, id, back);
        let Some((_, date)) = to.first() else { self.message = Some((dt.not_moved.into(), false)); return Out { focus: true, ..Out::default() } };
        let text = dt.moved_back.replace("%s", &repeat::format_occurrence(*date, cx.language));
        let items = self.items(cx);
        let at = items.iter().position(|item| *item == Item::Entry(id.to_string()));
        let Some(store) = cx.store.as_deref_mut() else { return Out::default() };
        let result = ops::take_back(store, id, back).map_err(|error| error.to_string()).map(|dates| {
            if let Some(snapshot) = cx.snapshot.as_deref_mut() { let _ = snapshot.reload_days(store, &dates); }
        });
        let done = result.is_ok();
        let out = self.report(result);
        if done {
            self.side = None;
            self.message = Some((text, false));
            let after = self.items(cx);
            if !after.contains(&Item::Entry(id.to_string())) { self.cursor = at.and_then(|at| after.get(at).or_else(|| after.get(at.saturating_sub(1)))).cloned(); }
        }
        out
    }

    /// One of the ways to delete (listed in the actions) is taken at once.
    pub fn remove_scope(&mut self, cx: &mut Ctx, id: &str, ids: Vec<String>) -> Out { self.remove_entries(cx, id, ids) }
}

/// The ways to delete an entry of `date` with what it is linked with (its series, its plans), as the app offers them:
/// only this one, also the following, every same weekday, all. One way only when it stands alone.
pub fn delete_scopes(store: &Store, id: &str, date: NaiveDate, language: Language) -> Result<Vec<DeleteScope>, String> {
    linked_scopes(store, id, date, language, false)
}

/// The ways an edit of an entry of `date` can reach its linked entries (the app's `editScopes`, with the following ones
/// as well): only this one, every same weekday, also the following, all. Traces stay as they are, so they do not count.
pub fn edit_scopes(store: &Store, id: &str, date: NaiveDate, language: Language) -> Result<Vec<DeleteScope>, String> {
    linked_scopes(store, id, date, language, true)
}

/// The scopes in the group of `id`. Each is offered only when it reaches more than the smaller ones; no label counts.
fn linked_scopes(store: &Store, id: &str, date: NaiveDate, language: Language, editing: bool) -> Result<Vec<DeleteScope>, String> {
    let group = store.linked(id).map_err(|error| error.to_string())?;
    let Some(index) = group.iter().position(|entry| entry.id == id) else { return Ok(Vec::new()); };
    let en = language == Language::En;
    let mut scopes = vec![DeleteScope { label: if en { "Only this one" } else { "Nur diesen" }.into(), ids: vec![id.into()], rank: 3 }];
    let mut add = |label: String, others: Vec<String>, rank: u8| {
        let ids = std::iter::once(id.to_owned()).chain(others).collect();
        scopes.push(DeleteScope { label, ids, rank });
    };
    // An edit leaves the traces (where an entry was planned from) as they are.
    let reached = |entry: &&journal_core::storage::LinkedEntry| entry.id != id && !(editing && entry.trace);
    let following: Vec<String> = group[index + 1..].iter().filter(reached).map(|entry| entry.id.clone()).collect();
    if !following.is_empty() {
        let label = match (en, following.len()) {
            (true, 1) => "Also the next one",
            (false, 1) => "Auch den folgenden",
            (true, _) => "Also the following",
            (false, _) => "Auch die folgenden",
        };
        add(label.into(), following.clone(), 1);
    }
    let weekday = repeat::weekday_of(date);
    let occurrences: Vec<_> = group.iter().filter(|entry| entry.id != id && !entry.trace).collect();
    let same: Vec<_> = occurrences.iter().filter(|entry| entry.date.parse::<NaiveDate>().is_ok_and(|date| repeat::weekday_of(date) == weekday))
        .map(|entry| entry.id.clone()).collect();
    if !same.is_empty() && same.len() < occurrences.len() {
        let name = day_texts(language).weekdays[weekday as usize];
        add(if en { format!("Every {name}") } else { format!("Jeden {name}") }, same, 2);
    }
    let all: Vec<String> = group.iter().filter(reached).map(|entry| entry.id.clone()).collect();
    if all.len() > following.len() {
        add(if en { "All" } else { "Alle" }.into(), all, 0);
    }
    Ok(scopes)
}

impl DayPane {

    fn remove_entries(&mut self, cx: &mut Ctx, id: &str, ids: Vec<String>) -> Out {
        // The chosen line goes to the next one (or the one before).
        let items = self.items(cx);
        let at = items.iter().position(|item| *item == Item::Entry(id.to_string()));
        let Some(store) = cx.store.as_deref_mut() else { return self.report(Err(texts(cx.language).read_only.into())); };
        let changes: Vec<_> = ids.into_iter().map(|id| LinkedChange { id, action: "remove".into() }).collect();
        let r = store.change_linked(&changes).map(|dates| {
            let dates: Vec<_> = dates.iter().filter_map(|date| date.parse().ok()).collect();
            if let Some(snapshot) = cx.snapshot.as_deref_mut() { let _ = snapshot.reload_days(store, &dates); }
        }).map_err(|error| error.to_string());
        if r.is_ok() {
            let after = self.items(cx);
            self.cursor = at.and_then(|at| after.get(at).or_else(|| after.get(at.saturating_sub(1)))).cloned();
            self.side = None;
        }
        self.report(r)
    }

    // ----- Writing in place -----

    fn start_edit(&mut self, cx: &Ctx, target: EditTarget) -> Out {
        let text = match &target {
            EditTarget::Title if cx.view != View::Day => cx.snapshot.as_ref().and_then(|s| s.period.notes.get(&day_view::title_key(&Self::period_key(cx))).cloned()).unwrap_or_default(),
            EditTarget::Title => Self::load(cx).map(|day| day.title).unwrap_or_default(),
            EditTarget::Entry(id) => Self::entry(cx, id).map(|e| e.text).unwrap_or_default(),
            EditTarget::New { .. } | EditTarget::NewPeriodEntry { .. } => String::new(),
            EditTarget::Note => cx.snapshot.as_ref().and_then(|s| s.period.notes.get(&Self::period_key(cx)).cloned()).unwrap_or_default(),
            EditTarget::PeriodEntry(id) => Self::period_entry(cx, id).map(|e| e.text).unwrap_or_default(),
        };
        self.edit = Some((target, text.clone()));
        Out { edit: Some(text), ..Out::default() }
    }

    /// The text of the line being written changed.
    pub fn edited(&mut self, text: &str) { if let Some((_, current)) = &mut self.edit { *current = text.to_string(); } }

    /// Writes what was typed; a new entry only when it has text. Returns the entry's id.
    fn commit(&mut self, cx: &mut Ctx) -> Result<Option<String>, String> {
        let Some((target, text)) = self.edit.take() else { return Ok(None) };
        let text = text.trim_end().to_string();
        match target {
            EditTarget::Title if cx.view != View::Day => {
                let key = day_view::title_key(&Self::period_key(cx));
                self.change_period(cx, |data| ops::set_note(data, &key, text.trim()))?;
                self.cursor = Some(Item::Title);
                Ok(None)
            }
            EditTarget::Title => { self.change(cx, |day, _| { ops::set_title(day, &text); Ok(()) })?; self.cursor = Some(Item::Title); Ok(None) }
            EditTarget::Entry(id) => {
                if Self::entry(cx, &id).is_some_and(|e| e.text != text) { self.change_entry(cx, &id, |day, _| ops::set_text(day, &id, &text))?; }
                self.cursor = Some(Item::Entry(id.clone()));
                Ok(Some(id))
            }
            EditTarget::New { kind, after, tag } => {
                if text.trim().is_empty() { return Ok(None); }
                let mut made = String::new();
                self.change(cx, |day, tags| { made = ops::create(day, tags, kind, &text, after.as_deref(), tag); Ok(()) })?;
                self.cursor = Some(Item::Entry(made.clone()));
                Ok(Some(made))
            }
            EditTarget::Note => {
                let key = Self::period_key(cx);
                self.change_period(cx, |data| ops::set_note(data, &key, &text))?;
                self.cursor = Some(Item::Note);
                Ok(None)
            }
            EditTarget::PeriodEntry(id) => {
                let key = Self::period_key(cx);
                if Self::period_entry(cx, &id).is_some_and(|e| e.text != text) { self.change_period(cx, |data| ops::set_period_text(data, &key, &id, &text))?; }
                self.cursor = Some(Item::PeriodEntry(id.clone()));
                Ok(Some(id))
            }
            EditTarget::NewPeriodEntry { note, after } => {
                if text.trim().is_empty() { return Ok(None); }
                let key = Self::period_key(cx);
                let mut made = String::new();
                self.change_period(cx, |data| {
                    made = ops::add_period_entry(data, &key, note, &text);
                    // Right after the one it follows (among its kind), as the app's Enter does.
                    if let Some(after) = &after {
                        let ids: Vec<String> = data["entries"][&key].as_object().map(|list| {
                            let mut same: Vec<(f64, String)> = list.iter().filter(|(_, e)| (e["kind"] == "note") == note).map(|(id, e)| (e["order"].as_f64().unwrap_or(0.0), id.clone())).collect();
                            same.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                            same.into_iter().map(|(_, id)| id).collect()
                        }).unwrap_or_default();
                        if let (Some(from), Some(to)) = (ids.iter().position(|id| *id == made), ids.iter().position(|id| id == after)) {
                            for _ in (to + 1)..from { ops::move_period_entry(data, &key, &made, -1); }
                        }
                    }
                })?;
                self.cursor = Some(Item::PeriodEntry(made.clone()));
                Ok(Some(made))
            }
        }
    }

    /// A period's own entry goes; the keyboard stays on the line where it was.
    fn remove_period_entry(&mut self, cx: &mut Ctx, id: &str) -> Out {
        let items = self.items(cx);
        let at = items.iter().position(|item| *item == Item::PeriodEntry(id.to_string()));
        let key = Self::period_key(cx);
        let r = self.change_period(cx, |data| ops::remove_period_entry(data, &key, id));
        if r.is_ok() {
            let after = self.items(cx);
            self.cursor = at.and_then(|at| after.get(at).or_else(|| after.get(at.saturating_sub(1)))).cloned();
        }
        self.report(r)
    }

    fn edit_key(&mut self, cx: &mut Ctx, key: K, mods: Mods) -> Out {
        let target = self.edit.as_ref().map(|(target, _)| target.clone()).unwrap();
        let empty = self.edit.as_ref().is_some_and(|(_, text)| text.is_empty());
        match key {
            // Backspace in an empty entry removes it (a new one is simply not made).
            K::Backspace if empty && target != EditTarget::Note => {
                self.edit = None;
                match target {
                    EditTarget::Entry(id) => { let out = self.delete(cx, &id); return Out { focus: true, ..out } }
                    EditTarget::PeriodEntry(id) => { let out = self.remove_period_entry(cx, &id); return Out { focus: true, ..out } }
                    _ => return Out { focus: true, ..Out::default() },
                }
            }
            // The note: Enter makes a new line in it (the input keeps that key); Strg+Enter writes it down.
            K::Enter if target == EditTarget::Note => { let r = self.commit(cx).map(|_| ()); let out = self.report(r); return Out { focus: true, ..out } }
            K::Escape => { let r = self.commit(cx).map(|_| ()); let out = self.report(r); return Out { focus: true, ..out } }
            K::Enter => {
                let made = self.commit(cx);
                return match (made, &target) {
                    // Enter in an entry: a new one below, of its kind and tag (Strg+Enter: without the tag).
                    // In a period's own list: a new entry of the same kind below (`PeriodEntries.tsx`).
                    (Ok(Some(id)), EditTarget::PeriodEntry(_) | EditTarget::NewPeriodEntry { .. }) => {
                        let note = Self::period_entry(cx, &id).is_some_and(|e| e.note);
                        let out = self.start_edit(cx, EditTarget::NewPeriodEntry { note, after: Some(id) });
                        Out { changed: true, ..out }
                    }
                    (Ok(Some(id)), EditTarget::Entry(_) | EditTarget::New { .. }) => {
                        let entry = Self::entry(cx, &id);
                        let kind = match entry.as_ref().map(|e| e.kind.as_str()) { Some("event") => "event", Some("note") => "note", _ => "task" };
                        let tag = if mods.ctrl { None } else { entry.and_then(|e| e.tag) };
                        let out = self.start_edit(cx, EditTarget::New { kind, after: Some(id), tag });
                        Out { changed: true, ..out }
                    }
                    (Ok(_), EditTarget::Title | EditTarget::Note) => { let out = self.step(cx, 1); Out { changed: true, ..out } }
                    (Ok(None), _) => Out { focus: true, changed: true, ..Out::default() },
                    (Err(error), _) => { self.message = Some((error, true)); Out { focus: true, ..Out::default() } }
                };
            }
            K::Up | K::Down | K::Tab | K::BackTab if !mods.alt => {
                let r = self.commit(cx);
                if let Err(error) = r { self.message = Some((error, true)); return Out { focus: true, ..Out::default() }; }
                let out = self.step(cx, if key == K::Up || key == K::BackTab || mods.shift { -1 } else { 1 });
                return Out { changed: true, ..out };
            }
            _ => {}
        }
        if mods.alt {
            // The app's shortcuts work while writing too: what was typed is written first.
            match self.commit(cx) {
                Ok(Some(id)) => self.cursor = Some(Item::Entry(id)),
                Ok(None) => {}
                Err(error) => { self.message = Some((error, true)); return Out { focus: true, ..Out::default() }; }
            }
            let out = self.alt_key(cx, key, mods);
            return Out { changed: true, ..out };
        }
        Out::default()
    }

    // ----- Dials -----

    pub fn chart_back(&self) -> Option<usize> { self.chart_back }

    fn chart_focus(&mut self, back: Option<usize>) -> Out {
        self.chart_back = back;
        self.typed.clear();
        Out { focus: true, ..Out::default() }
    }

    /// A click on a point of the chart (or on a day while nothing is being edited): that value on that day is chosen,
    /// nothing is written.
    pub fn chart_pick(&mut self, cx: &mut Ctx, id: String, back: usize) -> Out {
        if cx.page != Page::Chart || back > EDIT_BACK { return Out::default(); }
        self.cursor = Some(Item::Value(id));
        self.chart_focus(Some(back))
    }

    pub fn chart_point(&mut self, cx: &mut Ctx, back: usize, value: Option<i64>) -> Out {
        let Some(Item::Value(id)) = self.cursor.clone() else { return Out::default() };
        if cx.page != Page::Chart || self.chart_back.is_none() || back > EDIT_BACK { return Out::default(); }
        let focus = self.chart_focus(Some(back));
        let Some(value) = value else { return focus };
        let Some(dial) = self.dial(cx, &id) else { return focus };
        let value = value.clamp(dial.min, dial.max);
        if dial.raw == Some(value) { return focus; }
        self.set_value(cx, &id, Some(value))
    }

    fn dial(&self, cx: &Ctx, id: &str) -> Option<day_view::Dial> {
        self.plain_view(cx).rows.into_iter().find(|row| row.kind == RowKind::Dials)?.dials.into_iter().find(|dial| dial.item == Item::Value(id.to_string()))
    }

    /// A value's name and what it is set to now ("Bewertung", "7"), for Strg+K.
    pub fn value_name(&self, cx: &Ctx, id: &str) -> Option<(String, String)> {
        self.dial(cx, id).map(|dial| (dial.label, dial.value))
    }

    pub fn set_value(&mut self, cx: &mut Ctx, id: &str, value: Option<i64>) -> Out {
        let Some(dial) = self.dial(cx, id) else { return Out::default() };
        let value = value.map(|v| v.clamp(dial.min, dial.max));
        let back = if cx.page == Page::Chart { self.chart_back.unwrap_or_default() } else { 0 };
        let date = repeat::shift(cx.date, -(back as i64)).to_string();
        let key = Self::period_key(cx);
        let day = cx.view == View::Day;
        let id = id.to_string();
        self.cursor = Some(Item::Value(id.clone()));
        // A day's values are the day's; a period's are its own (`periods`), apart from its days.
        let r = self.change_period(cx, |data| match (day, id == "rating") {
            (true, true) => ops::set_rating(data, &date, value),
            (true, false) => ops::set_scale(data, &date, &id, value),
            (false, true) => ops::set_period_rating(data, &key, value),
            (false, false) => ops::set_period_scale(data, &key, &id, value),
        });
        self.report(r)
    }

    fn step_value(&mut self, cx: &mut Ctx, id: &str, by: i64) -> Out {
        self.typed.clear();
        let Some(dial) = self.dial(cx, id) else { return Out::default() };
        let next = match dial.raw { Some(value) => value + by, None if by > 0 => dial.min, None => dial.max };
        self.set_value(cx, id, Some(next))
    }

    fn type_value(&mut self, cx: &mut Ctx, id: &str, typed: &str) -> Out {
        let Some(dial) = self.dial(cx, id) else { return Out::default() };
        let Ok(value) = typed.parse::<i64>() else { return Out { focus: true, ..Out::default() } };
        // More digits than the span has: start again with the last one.
        if value > dial.max { self.typed = typed.chars().last().map(String::from).unwrap_or_default(); let again = self.typed.clone(); return if again == typed { Out::default() } else { self.type_value(cx, id, &again) }; }
        self.set_value(cx, id, Some(value))
    }

    /// A click or drag on a dial (0–1 along its ring), the wheel over it (steps).
    pub fn dial_at(&mut self, cx: &mut Ctx, id: &str, fraction: f32) -> Out {
        let Some(dial) = self.dial(cx, id) else { return Out::default() };
        let value = dial.min + ((dial.max - dial.min) as f32 * fraction.clamp(0.0, 1.0)).round() as i64;
        if dial.raw == Some(value) { self.cursor = Some(Item::Value(id.to_string())); return Out { focus: true, ..Out::default() }; }
        self.set_value(cx, id, Some(value))
    }
    pub fn dial_wheel(&mut self, cx: &mut Ctx, id: &str, steps: i64) -> Out { if steps == 0 { return Out::default(); } self.step_value(cx, id, steps) }

    // ----- Activities and timers -----

    fn definition(cx: &Ctx, id: &str) -> Option<day_view::ActivityDefinition> {
        cx.snapshot.as_ref()?.period.definitions.iter().find(|d| d.id == id).cloned()
    }

    fn after_timer(&mut self, cx: &mut Ctx, result: Result<Vec<String>, String>) -> Out {
        let result = result.map(|dates| {
            if let (Some(store), Some(snapshot)) = (cx.store.as_deref(), cx.snapshot.as_deref_mut()) {
                let dates: Vec<NaiveDate> = dates.iter().filter_map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).collect();
                let _ = snapshot.reload_days(store, &dates);
                if let Ok(json) = store.period_data() { let _ = snapshot.set_period(store, &json); }
            }
        });
        self.report(result)
    }

    pub fn toggle_timer(&mut self, cx: &mut Ctx, date: &str, id: &str) -> Out {
        let Some(store) = cx.store.as_deref() else { return Out::default() };
        let running = store.activity_timers().ok().and_then(|t| t.get(&journal_core::timers::timer_key(date, id)).map(|t| t.running())).unwrap_or(false);
        let tag = Self::definition(cx, id).and_then(|d| d.calendar_tag_id);
        let now = cx.now;
        let result = if running { store.pause_activity_timer(date, id, now).map(|_| Vec::new()) } else { store.start_activity_timer(date, id, tag.as_deref(), now).map(|_| Vec::new()) };
        self.after_timer(cx, result.map_err(|e| e.to_string()))
    }

    pub fn stop_timer(&mut self, cx: &mut Ctx, date: &str, id: &str) -> Out {
        let definition = Self::definition(cx, id);
        let dt = day_texts(cx.language);
        let text = cx.snapshot.as_ref().and_then(|s| s.period.days.get(date)).and_then(|d| d.items.get(id)).and_then(|r| r.text.clone()).unwrap_or_default();
        let activity = journal_core::timers::TimerActivity { id: id.to_string(), name: definition.as_ref().map(|d| d.name.clone()).unwrap_or_default(),
            color: definition.as_ref().map(|d| d.color.clone()).unwrap_or_default(), calendar_tag_id: definition.and_then(|d| d.calendar_tag_id) };
        let description = format!("{} · {date}{}", dt.timer_description, if text.is_empty() { String::new() } else { format!("\n{text}") });
        let now = cx.now;
        let Some(store) = cx.store.as_deref_mut() else { return Out::default() };
        let result = store.stop_activity_timer(date, &activity, &description, dt.activity_fallback, now).map_err(|e| e.to_string());
        self.after_timer(cx, result)
    }

    pub fn toggle_activity(&mut self, cx: &mut Ctx, id: &str) -> Out {
        self.cursor = Some(Item::Activity(id.to_string()));
        let Some(date) = Self::activity_day(cx) else { return Out { focus: true, ..Out::default() } };
        let r = self.change_period(cx, |data| ops::toggle_activity(data, &date, id));
        self.report(r)
    }

    /// Whether the activity takes time (the app's „Zeit erfassen“; on unless switched off).
    fn tracks_time(cx: &Ctx, id: &str) -> bool { Self::definition(cx, id).is_none_or(|d| d.track_time != Some(false)) }

    /// The activity's record of the day its tick belongs to.
    fn activity_record(cx: &Ctx, date: &str, id: &str) -> Option<day_view::ActivityRecord> {
        cx.snapshot.as_ref()?.period.days.get(date)?.items.get(id).cloned()
    }

    /// Strg+K on an activity: its name and its lines – the note (when it has one), the tick, and with time the timer
    /// (start or resume / pause, stop while there is one) and taking its time back.
    pub fn activity_actions(&self, cx: &Ctx, id: &str) -> Option<(String, Vec<ActivityLine>)> {
        let definition = Self::definition(cx, id)?;
        let date = Self::activity_day(cx)?;
        let dt = day_texts(cx.language);
        let record = Self::activity_record(cx, &date, id).unwrap_or_default();
        let line = |action, icon, label: &str| ActivityLine { action, icon, label: label.to_string(), value: String::new(), on: false, danger: false };
        let mut lines = Vec::new();
        if definition.text_field == Some(true) {
            let first = record.text.as_deref().unwrap_or_default().lines().next().unwrap_or_default().to_string();
            lines.push(ActivityLine { value: first, ..line(ActivityAction::Note, "text-quote", dt.activity_note) });
        }
        lines.push(ActivityLine { on: record.done, ..line(ActivityAction::Done, "circle-check", dt.activity_done) });
        if definition.track_time != Some(false) {
            let timer = cx.store.as_ref().and_then(|store| store.activity_timers().ok()).and_then(|t| t.get(&journal_core::timers::timer_key(&date, id)).cloned());
            let running = timer.as_ref().is_some_and(|t| t.running());
            let label = if running { dt.activity_pause } else if timer.is_some() { dt.activity_resume } else { dt.activity_start };
            lines.push(line(ActivityAction::Timer, if running { "pause" } else { "play" }, label));
            if timer.is_some() { lines.push(line(ActivityAction::Stop, "square", dt.activity_stop)); }
            lines.push(ActivityLine { danger: true, ..line(ActivityAction::Reset, "rotate-ccw", dt.activity_reset) });
        }
        Some((definition.name, lines))
    }

    /// One of an activity's actions (Strg+K).
    pub fn activity_action(&mut self, cx: &mut Ctx, id: &str, action: ActivityAction) -> Out {
        self.cursor = Some(Item::Activity(id.to_string()));
        let Some(date) = Self::activity_day(cx) else { return Out { focus: true, ..Out::default() } };
        match action {
            ActivityAction::Note => {
                self.side_text = Self::activity_record(cx, &date, id).and_then(|r| r.text).unwrap_or_default();
                self.side = Some(Side { entry: id.to_string(), view: SideView::ActivityNote, pick: 0 });
                Out { side_text: Some(self.side_text.clone()), ..Out::default() }
            }
            ActivityAction::Done => { let r = self.change_period(cx, |data| ops::toggle_activity(data, &date, id)); self.report(r) }
            ActivityAction::Timer => self.toggle_timer(cx, &date, id),
            ActivityAction::Stop => self.stop_timer(cx, &date, id),
            ActivityAction::Reset => self.reset_activity_time(cx, &date, id),
        }
    }

    /// The note written in the popover is kept (Esc, Enter or leaving it).
    fn save_activity_note(&mut self, cx: &mut Ctx, id: &str) -> Out {
        let Some(date) = Self::activity_day(cx) else { return Out::default() };
        let text = self.side_text.clone();
        let r = self.change_period(cx, |data| ops::set_activity_text(data, &date, id, &text));
        self.side = None;
        self.report(r)
    }

    /// The activity's time of `date` is taken back: a timer is stopped, the time it put into the calendar (on that day and
    /// the next, where a session ran past midnight) is deleted, and the minutes typed go.
    fn reset_activity_time(&mut self, cx: &mut Ctx, date: &str, id: &str) -> Out {
        let has_timer = cx.store.as_ref().and_then(|store| store.activity_timers().ok()).is_some_and(|t| t.contains_key(&journal_core::timers::timer_key(date, id)));
        if has_timer { let _ = self.stop_timer(cx, date, id); }
        let language = cx.language;
        let result = (|| -> Result<(), String> {
            let store = cx.store.as_deref_mut().ok_or_else(|| texts(language).read_only.to_string())?;
            let data: serde_json::Value = serde_json::from_str(&store.period_data().map_err(|e| e.to_string())?).unwrap_or_default();
            let tag = data["definitions"].as_array().and_then(|list| list.iter().find(|d| d["id"].as_str() == Some(id)))
                .and_then(|d| d["calendarTagId"].as_str()).map(str::to_string);
            let mut touched = Vec::new();
            if let (Some(tag), Ok(day)) = (tag, NaiveDate::parse_from_str(date, "%Y-%m-%d")) {
                // What the timer wrote: its own uid, the activity's tag, and the day it belongs to (in either language).
                let marks: Vec<String> = [Language::De, Language::En].iter().map(|l| format!("{} · {date}", day_texts(*l).timer_description)).collect();
                for on in [day, repeat::shift(day, 1)] {
                    let mut loaded = store.load(&on.to_string()).map_err(|e| e.to_string())?;
                    let before = loaded.entries.len();
                    loaded.entries.retain(|entry| !(entry.calendar_uid.as_deref().is_some_and(|uid| uid.starts_with("activity-time:"))
                        && entry.tag.as_deref() == Some(tag.as_str()) && marks.iter().any(|mark| entry.description.lines().next() == Some(mark.as_str()))));
                    if loaded.entries.len() != before { store.save(loaded).map_err(|e| e.to_string())?; touched.push(on); }
                }
            }
            if let Some(snapshot) = cx.snapshot.as_deref_mut() { let _ = snapshot.reload_days(store, &touched); }
            Ok(())
        })();
        if let Err(error) = result { self.message = Some((error, true)); return Out { focus: true, ..Out::default() }; }
        let r = self.change_period(cx, |data| ops::set_minutes(data, date, id, None));
        self.report(r)
    }

    // ----- The mouse on a line -----

    /// A click on a line: `part` 0 its text (chosen, and written in for entries and the title), 1 its symbol (an entry's
    /// panel, an activity's tick), 2 the timer's start/pause, 3 the timer's stop.
    pub fn click(&mut self, cx: &mut Ctx, item: Item, part: i32) -> Out {
        if self.edit.is_some() { if let Err(error) = self.commit(cx) { self.message = Some((error, true)); } }
        self.cursor = Some(item.clone());
        self.chart_back = None;
        self.typed.clear();
        if cx.page == Page::Chart && matches!(item, Item::Value(_)) { return self.chart_focus(Some(0)); }
        match (item, part) {
            (Item::Title, _) => self.start_edit(cx, EditTarget::Title),
            // The symbol or a right click: its actions (Strg+K for this entry).
            (Item::Entry(id), 1 | 4) => self.open_side(cx, &id, SideView::Actions),
            // The flag at the right of the line.
            (Item::Entry(id), 5) if Self::entry(cx, &id).is_some() => { let r = self.change_entry(cx, &id, |day, tags| ops::toggle_priority(day, tags, &id)); self.report(r) }
            (Item::Entry(id), _) if Self::entry(cx, &id).is_some() => { self.side = None; self.start_edit(cx, EditTarget::Entry(id)) }
            (Item::Note, _) => self.start_edit(cx, EditTarget::Note),
            (Item::PeriodEntry(id), 1) => { let key = Self::period_key(cx); let r = self.change_period(cx, |data| ops::toggle_period_done(data, &key, &id)); self.report(r) }
            (Item::PeriodEntry(id), 0) => self.start_edit(cx, EditTarget::PeriodEntry(id)),
            (Item::Activity(id), 1) => self.toggle_activity(cx, &id),
            (Item::Activity(id), 2 | 3) if Self::tracks_time(cx, &id) => {
                let Some(date) = Self::activity_day(cx) else { return Out { focus: true, ..Out::default() } };
                if part == 3 { self.stop_timer(cx, &date, &id) } else { self.toggle_timer(cx, &date, &id) }
            }
            (Item::Timer(key), 2 | 3) => {
                let Some((date, id)) = key.split_once(':').map(|(d, i)| (d.to_string(), i.to_string())) else { return Out::default() };
                if part == 3 { self.stop_timer(cx, &date, &id) } else { self.toggle_timer(cx, &date, &id) }
            }
            _ => Out { focus: true, ..Out::default() },
        }
    }


    // ----- The panel at the left -----

    fn open_side(&mut self, cx: &Ctx, id: &str, view: SideView) -> Out {
        if Self::entry(cx, id).is_none() { self.message = Some((day_texts(cx.language).foreign.into(), false)); return Out { focus: true, ..Out::default() }; }
        self.cursor = Some(Item::Entry(id.to_string()));
        let entry = Self::entry(cx, id).unwrap();
        let pick = match &view {
            SideView::Tags => Self::tags(cx).iter().position(|t| Some(&t.id) == entry.tag.as_ref()).map_or(0, |at| at + 1),
            SideView::Reminders => REMINDERS.iter().position(|r| *r == entry.reminder.then_some(entry.reminder_before)).unwrap_or(0),
            _ => 0,
        };
        self.side = Some(Side { entry: id.to_string(), view: view.clone(), pick });
        match view {
            SideView::Description => { self.side_text = entry.description; Out { side_text: Some(self.side_text.clone()), ..Out::default() } }
            SideView::Icons | SideView::Tags => { self.side_text.clear(); self.all_icons = false; Out { side_text: Some(String::new()), ..Out::default() } }
            _ => Out { focus: true, ..Out::default() },
        }
    }

    /// Alt+W or „Wiederholen …“: the repetition is edited in the form's sentence (as the app's planner in its repeat
    /// view), only for what can be planned.
    fn open_repeat(&mut self, cx: &Ctx, id: &str) -> Out {
        match Self::entry(cx, id) {
            Some(entry) if ops::can_plan(&entry) => { self.side = None; Out { repeat: Some((Self::home(cx, id), entry.id)), ..Out::default() } }
            Some(_) => { self.message = Some((day_texts(cx.language).cannot_plan.into(), true)); Out { focus: true, ..Out::default() } }
            None => self.open_side(cx, id, SideView::Actions),
        }
    }

    fn open_plan(&mut self, cx: &Ctx, id: &str) -> Out {
        match Self::entry(cx, id) {
            Some(entry) if ops::can_plan(&entry) => self.open_side(cx, id, SideView::Plan { cursor: PlanCursor::new(repeat::shift(cx.date, 1)), picked: BTreeSet::new() }),
            Some(_) => { self.message = Some((day_texts(cx.language).cannot_plan.into(), true)); Out { focus: true, ..Out::default() } }
            None => self.open_side(cx, id, SideView::Actions),
        }
    }

    /// The actions an entry has (as the app offers them for it). A moved one can go back a day; on a trace with more
    /// moves after it also straight to its own day.
    fn actions(cx: &Ctx, entry: &journal_core::storage::Entry) -> Vec<Action> {
        if entry.plan.is_some() {
            let mut list = vec![Action::Jump, Action::Back];
            if cx.store.as_deref().is_some_and(|store| ops::back_to(store, &entry.id, ops::Back::Step).iter().all(|(id, _)| *id != entry.id)) { list.push(Action::BackHere); }
            list.extend([Action::Kind, Action::Delete]);
            return list;
        }
        let mut list = Vec::new();
        if entry.kind == "task" { list.push(Action::Status); }
        list.extend([Action::Kind, Action::Priority, Action::Tag]);
        if entry.kind != "note" { list.push(Action::Reminder); }
        list.extend([Action::Icon, Action::Description]);
        // When it is: the time right above the days it can go to.
        if entry.kind != "note" { list.push(Action::Time); }
        if ops::can_plan(entry) { list.extend([Action::Tomorrow, Action::Plan, Action::Repeat]); }
        if entry.origin.is_some() { list.push(Action::Back); }
        list.push(Action::Delete);
        list
    }

    /// What an entry's actions are as listed behind Strg+K: its title and a line per action (with the value it has).
    pub fn entry_actions(&self, cx: &Ctx, id: &str) -> Option<(String, Vec<ActionLine>)> {
        let entry = Self::entry(cx, id)?;
        let (dt, ft) = (day_texts(cx.language), form_texts(cx.language));
        let tags = Self::tags(cx);
        let tag = entry.tag.as_ref().and_then(|id| tags.iter().find(|t| &t.id == id));
        let kind_name = |kind: &str| match kind { "event" => dt.kind_event, "note" => dt.kind_note, _ => dt.kind_task };
        let reminder = if entry.reminder { REMINDERS.iter().position(|r| *r == Some(entry.reminder_before)).map_or_else(|| format!("{} {}", entry.reminder_before, ft.minutes), |at| ft.reminder_presets[at].to_string()) } else { String::new() };
        let back = |back| cx.store.as_deref().and_then(|store| ops::back_to(store, id, back).first().map(|(_, date)| repeat::format_occurrence(*date, cx.language))).unwrap_or_default();
        let lines = Self::actions(cx, &entry).into_iter().map(|action| {
            let (icon, label, value, on): (&str, &str, String, bool) = match action {
                Action::Status => ("journal-done", dt.status, (if entry.done { dt.status_done } else if entry.cancelled { dt.status_cancelled } else { dt.status_open }).into(), entry.done),
                Action::Kind => (day_view::kind_icon(&entry.kind), dt.kind, kind_name(&entry.kind).into(), false),
                Action::Priority => ("journal-priority", dt.priority, String::new(), entry.priority),
                Action::Tag => ("journal-tag", dt.tag, tag.map(|t| t.name.clone()).unwrap_or_default(), false),
                Action::Time => ("journal-clock", dt.time, match (entry.time.as_deref(), entry.end.as_deref()) { (Some(a), Some(b)) => format!("{a}–{b}"), (Some(a), None) => a.into(), _ => String::new() }, false),
                Action::Reminder => ("journal-bell", dt.reminder, reminder.clone(), entry.reminder),
                Action::Icon => (entry.icon.as_deref().filter(|n| icons::exists(n)).unwrap_or("journal-icon"), dt.icon, entry.icon.clone().unwrap_or_default(), false),
                Action::Description => ("journal-details", dt.description, entry.description.lines().next().unwrap_or_default().to_string(), false),
                Action::Tomorrow => ("journal-tomorrow", dt.tomorrow_action, String::new(), false),
                Action::Plan => ("journal-plan-tomorrow", dt.plan, String::new(), false),
                Action::Repeat => {
                    let rule = entry.repeat.as_ref().and_then(|r| r.rule.clone()).and_then(|r| serde_json::from_value::<repeat::Rule>(r).ok());
                    ("journal-repeat", dt.repeat, rule.as_ref().map(|rule| repeat::describe(rule, cx.language)).unwrap_or_default(), rule.is_some())
                }
                Action::Jump => ("journal-jump", dt.jump, String::new(), false),
                Action::Back => ("journal-undo", dt.back, back(ops::Back::Step), false),
                Action::BackHere => ("journal-undo", dt.back_here, back(ops::Back::Here), false),
                Action::Delete => ("journal-trash", dt.delete, String::new(), false),
            };
            ActionLine { action, icon: icon.into(), label: label.into(), value, on, color: if action == Action::Tag { tag.and_then(|t| crate::calendar::parse_color(&t.color)) } else { None }, danger: action == Action::Delete }
        }).collect();
        Some((if entry.text.trim().is_empty() { dt.untitled.into() } else { entry.text.clone() }, lines))
    }

    /// An action on an entry of the day shown (chosen behind Strg+K).
    pub fn act_on(&mut self, cx: &mut Ctx, id: &str, action: Action) -> Out {
        let Some(entry) = Self::entry(cx, id) else { self.message = Some((day_texts(cx.language).foreign.into(), false)); return Out { focus: true, ..Out::default() } };
        self.cursor = Some(Item::Entry(id.to_string()));
        self.act(cx, &entry, action)
    }

    /// The tags to choose from: none first, then all; while something is typed only the tags with it in their name
    /// (starting with it first).
    fn tag_choices(&self, cx: &Ctx) -> Vec<Option<journal_core::storage::Tag>> {
        let tags = Self::tags(cx);
        tag_indices(&tags, &self.side_text).into_iter().map(|index| index.map(|i| tags[i].clone())).collect()
    }

    /// What is typed names no tag: after the tags, a line makes it.
    fn new_tag(&self, cx: &Ctx) -> Option<String> { crate::tag_edit::creatable(&Self::tags(cx), &self.side_text) }

    /// The tag of that name is made and the snapshot learns it.
    fn make_tag(cx: &mut Ctx, name: &str) -> Result<journal_core::storage::Tag, String> {
        let Some(store) = cx.store.as_deref_mut() else { return Err(texts(cx.language).read_only.into()) };
        let tag = crate::tag_edit::create(store, name)?;
        if let Some(snapshot) = cx.snapshot.as_deref_mut() { snapshot.reload(store)?; }
        Ok(tag)
    }

    /// The panel's text changed (the tag filter, the icon search, the description).
    pub fn side_edited(&mut self, text: &str) {
        self.side_text = text.to_string();
        if let Some(side) = &mut self.side { if matches!(side.view, SideView::Icons | SideView::Tags) { side.pick = 0; } }
    }

    /// The icons of the grid: the common ones (all of them after „…“, the common ones first) or what the search finds.
    fn icons_found(&self) -> Vec<&'static str> {
        if !self.side_text.trim().is_empty() { return icons::search(&self.side_text, 49); }
        let mut found = COMMON_ICONS.to_vec();
        if self.all_icons { found.extend(icons::all().iter().map(|(name, _)| *name).filter(|name| !COMMON_ICONS.contains(name))); }
        found
    }

    /// The grid ends in „…“, which shows every icon (only while nothing is searched and not all are shown).
    fn more_icons(&self) -> bool { !self.all_icons && self.side_text.trim().is_empty() }

    /// The grid's cells: its icons and maybe „…“.
    fn icon_cells(&self) -> usize { self.icons_found().len() + usize::from(self.more_icons()) }

    /// The tag chosen in the tag list is to be deleted: the panel asks first (Alt+Entf or Strg+K). Not for „Kein Tag“
    /// or the line that makes one; `None` when the panel is not on such a tag.
    pub fn ask_tag_delete(&mut self, cx: &Ctx) -> Option<Out> {
        let side = self.side.as_ref().filter(|side| side.view == SideView::Tags)?;
        let tag = self.tag_choices(cx).get(side.pick).cloned().flatten()?;
        let side = self.side.as_mut()?;
        side.view = SideView::TagDelete { tag: tag.id, name: tag.name };
        side.pick = 0;
        Some(Out { focus: true, ..Out::default() })
    }

    /// Back in the tag list (after deleting or not), its search empty again.
    fn tags_again(&mut self) -> Out {
        if let Some(side) = &mut self.side { side.view = SideView::Tags; side.pick = 0; }
        self.side_text.clear();
        Out { side_text: Some(String::new()), ..Out::default() }
    }

    /// The panel closes (Esc on its actions, a click elsewhere); the keyboard stays on the entry.
    pub fn close_side(&mut self) -> Out { self.side = None; Out { focus: true, ..Out::default() } }

    fn back(&mut self) -> Out {
        if let Some(Side { view: SideView::TagDelete { .. }, .. }) = &self.side { return self.tags_again(); }
        if let Some(Side { view: SideView::ActivityNote, .. }) = &self.side { return self.close_side(); }
        match &mut self.side { Some(side) if side.view != SideView::Actions => { side.view = SideView::Actions; side.pick = 0; Out { focus: true, ..Out::default() } } _ => self.close_side() }
    }

    fn side_key(&mut self, cx: &mut Ctx, key: K, mods: Mods) -> Out {
        let Some(side) = self.side.clone() else { return Out::default() };
        // An activity's note: Esc or Enter keeps it; the other keys write it (the field has them).
        if side.view == SideView::ActivityNote {
            return if matches!(key, K::Escape | K::Enter) { self.save_activity_note(cx, &side.entry) } else { Out::default() };
        }
        let Some(entry) = Self::entry(cx, &side.entry) else { self.side = None; return Out { focus: true, ..Out::default() } };
        let id = side.entry.clone();
        // Backspace is a step back too (the description is written, there it deletes).
        let key = if key == K::Backspace && side.view != SideView::Description { K::Escape } else { key };
        if key == K::Escape {
            if side.view == SideView::Description { let text = self.side_text.clone(); let r = self.change_entry(cx, &id, |day, _| ops::set_description(day, &id, &text)); let out = self.report(r); self.back(); return out; }
            return self.back();
        }
        let count = |n: usize| n.max(1);
        let pick = |by: i32, n: usize| ((side.pick as i32 + by).rem_euclid(count(n) as i32)) as usize;
        match side.view.clone() {
            SideView::Delete(scopes) => match key {
                K::Up | K::Left | K::BackTab => self.set_pick(pick(-1, scopes.len())),
                K::Down | K::Right | K::Tab => self.set_pick(pick(1, scopes.len())),
                K::Enter | K::Space => self.choose(cx, side.pick),
                _ => Out::default(),
            },
            SideView::Actions => {
                let actions = Self::actions(cx, &entry);
                match key {
                    K::Up | K::BackTab => self.set_pick(pick(-1, actions.len())),
                    K::Down | K::Tab => self.set_pick(pick(1, actions.len())),
                    K::Left | K::Right => {
                        let by = if key == K::Left { -1 } else { 1 };
                        match actions.get(side.pick) {
                            Some(Action::Kind) => { let at = ops::KINDS.iter().position(|k| *k == entry.kind).unwrap_or(1) as i32; let next = ops::KINDS[(at + by).rem_euclid(3) as usize]; let r = self.change_entry(cx, &id, |day, tags| ops::set_kind(day, tags, &id, next)); self.report(r) }
                            Some(Action::Status) => { let r = self.change_entry(cx, &id, |day, _| { let e = day.entries.iter_mut().find(|e| e.id == id).ok_or("")?; let at = if e.done { 1 } else if e.cancelled { 2 } else { 0 }; let next = (at + by).rem_euclid(3); e.done = next == 1; e.cancelled = next == 2; Ok(()) }); self.report(r) }
                            Some(Action::Priority) => { let r = self.change_entry(cx, &id, |day, tags| ops::toggle_priority(day, tags, &id)); self.report(r) }
                            _ => Out { focus: true, ..Out::default() },
                        }
                    }
                    K::Enter | K::Space => match actions.get(side.pick).copied() { Some(action) => self.act(cx, &entry, action), None => Out::default() },
                    _ => Out { focus: true, ..Out::default() },
                }
            }
            SideView::Tags => {
                let count = self.tag_choices(cx).len() + usize::from(self.new_tag(cx).is_some());
                match key {
                    K::Up | K::BackTab => self.set_pick(pick(-1, count)),
                    K::Down | K::Tab => self.set_pick(pick(1, count)),
                    K::Enter => self.choose(cx, side.pick),
                    K::Delete if mods.alt => self.ask_tag_delete(cx).unwrap_or_default(),
                    _ => Out::default(),
                }
            }
            SideView::TagDelete { .. } => match key {
                K::Up | K::Down | K::Left | K::Right | K::Tab | K::BackTab => self.set_pick(1 - side.pick.min(1)),
                K::Enter | K::Space => self.choose(cx, side.pick),
                _ => Out { focus: true, ..Out::default() },
            },
            SideView::Reminders => match key {
                K::Up | K::Left => self.set_pick(pick(-1, REMINDERS.len())),
                K::Down | K::Right | K::Tab => self.set_pick(pick(1, REMINDERS.len())),
                K::Enter | K::Space => self.choose(cx, side.pick),
                _ => Out { focus: true, ..Out::default() },
            },
            SideView::Icons => {
                let found = self.icon_cells();
                match key {
                    K::Left => self.set_pick(pick(-1, found)),
                    K::Right => self.set_pick(pick(1, found)),
                    K::Up => self.set_pick(pick(-(ICON_COLUMNS as i32), found)),
                    K::Down => self.set_pick(pick(ICON_COLUMNS as i32, found)),
                    K::Enter => self.choose(cx, side.pick),
                    K::Delete if mods.ctrl => { let r = self.change_entry(cx, &id, |day, _| ops::set_icon(day, &id, None)); let out = self.report(r); self.side = None; out }
                    _ => Out::default(),
                }
            }
            SideView::Description | SideView::ActivityNote => Out::default(),
            SideView::Time { minutes, end, on_end, on_minutes, mut typed } => {
                let start = minutes.unwrap_or_else(|| next_hour(cx));
                match key {
                    K::Left | K::Right => self.set_clock(start, end, on_end, !on_minutes, String::new()),
                    // Between the start and the end; there is one from then on (an hour later, until it is set).
                    K::Tab | K::BackTab => self.clock_part(cx, !on_end, false),
                    K::Char('-' | '–') => self.clock_part(cx, true, false),
                    K::Up | K::Down => {
                        let step = if on_minutes { if mods.ctrl { 15 } else { 1 } } else if mods.ctrl { 240 } else { 60 };
                        self.clock_step(start, end, on_end, on_minutes, if key == K::Up { step } else { -step })
                    }
                    K::Char(digit @ '0'..='9') => {
                        typed.push(digit);
                        let full = typed.len() >= 4;
                        let on_minutes = typed.len() > 2;
                        let (start, end) = match (parse_clock(&typed), on_end) {
                            (Some(time), true) => (start, Some(end_at(start, end, time))),
                            (Some(time), false) => (time, moved_end(start, end, time)),
                            (None, _) => (start, end),
                        };
                        self.set_clock(start, end, on_end, on_minutes, if full { String::new() } else { typed })
                    }
                    // The end goes (the moment stays); on the start the whole time.
                    K::Delete if on_end => self.set_clock(start, None, false, false, String::new()),
                    K::Delete => { let r = self.change_entry(cx, &id, |day, _| ops::set_time(day, &id, None)); let out = self.report(r); self.side = None; out }
                    K::Enter => { let r = self.change_entry(cx, &id, |day, _| ops::set_span(day, &id, Some(start), end)); let out = self.report(r); self.side = None; out }
                    _ => Out { focus: true, ..Out::default() },
                }
            }
            SideView::Plan { .. } => {
                if key == K::Enter { return self.confirm_plan(cx); }
                if let Some(Side { view: SideView::Plan { cursor, picked }, .. }) = &mut self.side {
                    let next = match key {
                        K::Left => repeat::shift(cursor.date, -1), K::Right => repeat::shift(cursor.date, 1),
                        K::Up => repeat::shift(cursor.date, -7), K::Down => repeat::shift(cursor.date, 7),
                        K::PageUp => add_months(cursor.date, -1), K::PageDown => add_months(cursor.date, 1),
                        K::Home | K::Char('h' | 'H') => cx.today,
                        K::Space => { cursor.space(cx.date, picked); return Out { focus: true, ..Out::default() }; }
                        _ => return Out::default(),
                    };
                    cursor.travel(next, mods.shift, cx.date, picked);
                }
                Out { focus: true, ..Out::default() }
            }
        }
    }

    fn set_pick(&mut self, pick: usize) -> Out { if let Some(side) = &mut self.side { side.pick = pick; } Out { focus: true, ..Out::default() } }

    /// An action of the panel (Enter or a click on it).
    pub fn act(&mut self, cx: &mut Ctx, entry: &journal_core::storage::Entry, action: Action) -> Out {
        let id = entry.id.clone();
        match action {
            Action::Status => { let r = self.change_entry(cx, &id, |day, _| ops::toggle_status(day, &id, false)); self.report(r) }
            Action::Kind => { let at = ops::KINDS.iter().position(|k| *k == entry.kind).unwrap_or(1); let next = ops::KINDS[(at + 1) % 3]; let r = self.change_entry(cx, &id, |day, tags| ops::set_kind(day, tags, &id, next)); self.report(r) }
            Action::Priority => { let r = self.change_entry(cx, &id, |day, tags| ops::toggle_priority(day, tags, &id)); self.report(r) }
            Action::Tag => self.open_side(cx, &id, SideView::Tags),
            Action::Time => self.open_side(cx, &id, clock_of(entry)),
            Action::Reminder => self.open_side(cx, &id, SideView::Reminders),
            Action::Icon => self.open_side(cx, &id, SideView::Icons),
            Action::Description => self.open_side(cx, &id, SideView::Description),
            Action::Tomorrow => { let r = self.change_entry(cx, &id, |day, _| ops::plan_tomorrow(day, &id)); let out = self.report(r); self.side = None; out }
            Action::Plan => self.open_plan(cx, &id),
            Action::Repeat => self.open_repeat(cx, &id),
            Action::Jump => Out { go_to: entry.plan.as_ref().and_then(|plan| plan.targets.first()).and_then(|t| NaiveDate::parse_from_str(&t.date, "%Y-%m-%d").ok()), ..Out::default() },
            Action::Back => self.take_back(cx, &id, ops::Back::Step),
            Action::BackHere => self.take_back(cx, &id, ops::Back::Here),
            Action::Delete => self.delete(cx, &id),
        }
    }

    /// A choice in a list of the panel (a tag, a reminder, an icon), by keyboard or click.
    pub fn choose(&mut self, cx: &mut Ctx, index: usize) -> Out {
        let Some(side) = self.side.clone() else { return Out::default() };
        let id = side.entry.clone();
        let r = match side.view {
            SideView::TagDelete { tag, name } => {
                if index != 0 { return self.tags_again(); }
                let Some(store) = cx.store.as_deref_mut() else { self.message = Some((texts(cx.language).read_only.into(), true)); return Out { focus: true, ..Out::default() } };
                let deleted = crate::tag_edit::delete(store, &tag).and_then(|()| match cx.snapshot.as_deref_mut() { Some(snapshot) => snapshot.reload(store), None => Ok(()) });
                return match deleted {
                    Ok(()) => { self.message = Some((crate::texts::tags::tag_deleted(&name, cx.language), false)); Out { changed: true, ..self.tags_again() } }
                    Err(error) => { self.message = Some((error, true)); Out { focus: true, ..Out::default() } }
                };
            }
            SideView::Delete(scopes) => return match scopes.into_iter().nth(index) {
                Some(scope) => self.remove_entries(cx, &id, scope.ids),
                None => Out::default(),
            },
            SideView::Tags => {
                let choices = self.tag_choices(cx);
                if index == choices.len() {
                    let Some(name) = self.new_tag(cx) else { return Out::default() };
                    let made = Self::make_tag(cx, &name).and_then(|tag| { let tag_id = tag.id.clone(); self.change_entry(cx, &id, |day, tags| ops::set_tag(day, tags, &id, Some(tag_id)))?; Ok(tag.id) });
                    return match made {
                        Ok(tag) => { let out = self.report(Ok(())); self.side = None; Out { edit_tag: Some(tag), ..out } }
                        Err(error) => self.report(Err(error)),
                    };
                }
                let Some(choice) = choices.get(index).cloned() else { return Out::default() };
                let tag = choice.map(|t| t.id);
                self.change_entry(cx, &id, |day, tags| ops::set_tag(day, tags, &id, tag))
            }
            SideView::Reminders => { let before = REMINDERS.get(index).copied().flatten(); self.change_entry(cx, &id, |day, _| ops::set_reminder(day, &id, before)) }
            SideView::Icons => {
                let found = self.icons_found();
                if index >= found.len() {
                    // „…“: every icon, the keyboard stays on the first new one.
                    if !self.more_icons() { return Out::default(); }
                    self.all_icons = true;
                    return self.set_pick(index);
                }
                let icon = found.get(index).map(|s| s.to_string());
                self.change_entry(cx, &id, |day, _| ops::set_icon(day, &id, icon))
            }
            SideView::Actions => { let Some(entry) = Self::entry(cx, &id) else { return Out::default() }; let actions = Self::actions(cx, &entry); self.set_pick(index); return match actions.get(index) { Some(action) => self.act(cx, &entry, *action), None => Out::default() } }
            _ => return Out::default(),
        };
        let out = self.report(r);
        self.side = None;
        out
    }

    /// Toggle one target day without closing the month.
    pub fn plan_click(&mut self, cx: &mut Ctx, date: NaiveDate) -> Out {
        if let Some(Side { view: SideView::Plan { cursor, picked }, .. }) = &mut self.side {
            cursor.click(date, cx.date, picked);
        }
        Out { focus: true, ..Out::default() }
    }

    /// Enter in the planning month (or a click on its confirming line).
    pub fn confirm_plan(&mut self, cx: &mut Ctx) -> Out {
        let Some(Side { entry, view: SideView::Plan { cursor, picked }, .. }) = self.side.clone() else { return Out::default() };
        let dates = cursor.targets(cx.date, &picked);
        if dates.is_empty() { return Out { focus: true, ..Out::default() }; }
        let r = self.change_entry(cx, &entry, |day, _| ops::plan(day, &entry, &dates, "days"));
        let out = self.report(r);
        self.side = None;
        out
    }

    /// The planning month a month back or on (the arrows beside its name).
    pub fn plan_month(&mut self, by: i32) -> Out {
        if let Some(Side { view: SideView::Plan { cursor, .. }, .. }) = &mut self.side {
            cursor.date = add_months(cursor.date, by);
            cursor.anchor = None;
            cursor.release_space();
        }
        Out { focus: true, ..Out::default() }
    }

    /// The confirming line of the clock or the month (a click), as Enter.
    pub fn side_confirm(&mut self, cx: &mut Ctx) -> Out { self.side_key(cx, K::Enter, Mods::default()) }

    /// Back from a picker (its heading's arrow), as Esc.
    pub fn side_back(&mut self, cx: &mut Ctx) -> Out { self.side_key(cx, K::Escape, Mods::default()) }

    fn set_clock(&mut self, start: u32, end: Option<u32>, on_end: bool, on_minutes: bool, typed: String) -> Out {
        if let Some(side) = &mut self.side { side.view = SideView::Time { minutes: Some(start), end, on_end, on_minutes, typed }; }
        Out { focus: true, ..Out::default() }
    }

    /// The hours or minutes of the start or the end get the arrows (a click, Tab). An end not there yet is an hour later.
    pub fn clock_part(&mut self, cx: &Ctx, on_end: bool, on_minutes: bool) -> Out {
        let Some(Side { view: SideView::Time { minutes, end, .. }, .. }) = self.side.clone() else { return Out::default() };
        let start = minutes.unwrap_or_else(|| next_hour(cx));
        self.set_clock(start, if on_end { end.or(Some(start + 60)) } else { end }, on_end, on_minutes, String::new())
    }

    /// Minutes on or back: the start goes around the clock and takes the end along, the end stays after the start.
    fn clock_step(&mut self, start: u32, end: Option<u32>, on_end: bool, on_minutes: bool, by: i32) -> Out {
        let (start, end) = match end {
            Some(end) if on_end => {
                let next = end as i32 + by;
                let most = (end - start).max(1440) as i32;
                (start, Some(if next > start as i32 && next - start as i32 <= most { next as u32 } else { end }))
            }
            _ => { let next = (start as i32 + by).rem_euclid(1440) as u32; (next, moved_end(start, end, next)) }
        };
        self.set_clock(start, end, on_end, on_minutes, String::new())
    }

    /// The wheel over a part of the clock.
    pub fn clock_wheel(&mut self, cx: &Ctx, on_end: bool, on_minutes: bool, steps: i32) -> Out {
        self.clock_part(cx, on_end, on_minutes);
        let Some(Side { view: SideView::Time { minutes: Some(start), end, .. }, .. }) = self.side.clone() else { return Out::default() };
        self.clock_step(start, end, on_end, on_minutes, steps * if on_minutes { 5 } else { 60 })
    }

    /// The panel as drawn.
    pub fn side_view(&self, cx: &Ctx) -> Option<SidePanel> {
        let side = self.side.as_ref()?;
        if side.view == SideView::ActivityNote {
            let (dt, definition) = (day_texts(cx.language), Self::definition(cx, &side.entry)?);
            return Some(SidePanel { kind: 6, title: definition.name, heading: dt.activity_note.into(), heading_icon: "text-quote",
                text: self.side_text.clone(), placeholder: dt.activity_note_placeholder.into(), ..SidePanel::default() });
        }
        let entry = Self::entry(cx, &side.entry)?;
        let (dt, ft) = (day_texts(cx.language), form_texts(cx.language));
        let mut panel = SidePanel { title: if entry.text.trim().is_empty() { dt.untitled.into() } else { entry.text.clone() }, ..SidePanel::default() };
        match &side.view {
            SideView::TagDelete { name, .. } => {
                panel.kind = 7;
                panel.heading = crate::texts::tags::delete_tag_heading(cx.language).into();
                panel.heading_icon = "journal-trash";
                panel.rows = vec![
                    SideRow { icon: "trash".into(), label: crate::texts::tags::confirm_delete_tag(name, cx.language), selected: side.pick == 0, danger: true, ..SideRow::default() },
                    SideRow { icon: "x".into(), label: crate::texts::tags::cancel(cx.language).into(), selected: side.pick == 1, ..SideRow::default() },
                ];
            }
            SideView::Delete(scopes) => {
                panel.kind = 7;
                panel.heading = dt.delete.into();
                panel.heading_icon = "journal-trash";
                panel.rows = scopes.iter().enumerate().map(|(i, scope)| SideRow {
                    label: scope.label.clone(), selected: side.pick == i, danger: true, ..SideRow::default()
                }).collect();
            }
            SideView::Actions => {
                panel.kind = 0;
                panel.rows = self.entry_actions(cx, &side.entry).map(|(_, lines)| lines).unwrap_or_default().into_iter().enumerate()
                    .map(|(i, line)| SideRow { icon: line.icon, label: line.label, value: line.value, selected: i == side.pick, on: line.on, color: line.color, danger: line.danger }).collect();
            }
            SideView::Tags => {
                panel.kind = 1; panel.heading = dt.tag.into(); panel.heading_icon = "tag"; panel.text = self.side_text.clone(); panel.placeholder = dt.tag_search.into();
                panel.rows = self.tag_choices(cx).into_iter().enumerate().map(|(i, tag)|
                    tag_row(tag.as_ref(), entry.tag.as_deref(), side.pick == i, ft.no_tag)).collect();
                if let Some(name) = self.new_tag(cx) {
                    let selected = side.pick == panel.rows.len();
                    panel.rows.push(new_row(crate::texts::tags::make_tag(&name, cx.language), selected));
                }
            }
            SideView::Reminders => {
                panel.kind = 3; panel.heading = dt.reminder.into(); panel.heading_icon = "bell";
                panel.rows = ft.reminder_presets.iter().enumerate().map(|(i, label)| SideRow { label: label.to_string(), selected: side.pick == i, on: REMINDERS[i] == entry.reminder.then_some(entry.reminder_before), ..SideRow::default() }).collect();
            }
            SideView::Icons => {
                panel.kind = 2; panel.heading = dt.icon.into(); panel.heading_icon = "image"; panel.text = self.side_text.clone(); panel.placeholder = dt.icon_search.into();
                panel.rows = self.icons_found().into_iter().enumerate().map(|(i, name)| SideRow { icon: name.into(), label: name.into(), selected: side.pick == i, on: entry.icon.as_deref() == Some(name), ..SideRow::default() }).collect();
                if self.more_icons() { panel.rows.push(SideRow { icon: "ellipsis".into(), label: dt.icon_more.into(), selected: side.pick == panel.rows.len(), ..SideRow::default() }); }
            }
            SideView::Description | SideView::ActivityNote => {
                panel.kind = 6; panel.heading = dt.description.into(); panel.heading_icon = "text-quote"; panel.text = self.side_text.clone(); panel.placeholder = dt.description_placeholder.into();
            }
            SideView::Time { minutes, end, on_end, on_minutes, .. } => {
                panel.kind = 4; panel.heading = dt.time.into(); panel.heading_icon = "clock";
                let start = minutes.unwrap_or_else(|| next_hour(cx));
                let part = |value: u32| format!("{value:02}");
                panel.clock = (part(start / 60), part(start % 60), *on_minutes);
                panel.clock_end = end.map_or_else(Default::default, |end| (part(end / 60 % 24), part(end % 60), *on_end));
                panel.confirm = dt.take.into();
                // How long it is, and that it ends on a later day.
                if let Some(end) = end {
                    panel.confirm += &format!(" · {}", day_view::minutes_text(i64::from(end - start), cx.language));
                    if end / 1440 > 0 && *end != 1440 { panel.confirm += &format!(" (+{} {})", end / 1440, dt.clock_day); }
                }
            }
            SideView::Plan { cursor, picked } => {
                panel.kind = 5; panel.heading = dt.plan.into(); panel.heading_icon = "calendar-arrow-up";

                panel.set_month(cursor.date, cx.today, cx.language, Some(cx.date), None, |date| picked.contains(&date));
                for cell in &mut panel.cells { cell.pending = !cell.disabled && cursor.preview(cell.date); }
                let chosen = cursor.targets(cx.date, picked);
                panel.confirm = match chosen.as_slice() {
                    [] => String::new(),
                    [date] => dt.plan_on.replace("%s", &repeat::format_occurrence(*date, cx.language)),
                    _ => dt.plan_on_days.replace("%d", &chosen.len().to_string()),
                };
            }
        }
        Some(panel)
    }
}

/// Icons per line of the panel's grid (as in `ui/theme.slint`).
pub const ICON_COLUMNS: usize = 7;

fn cx_hour(cx: &Ctx) -> u32 { let _ = cx; chrono::Timelike::hour(&chrono::Local::now()) }

fn next_hour(cx: &Ctx) -> u32 { (cx_hour(cx) + 1) % 24 * 60 }

/// The clock on an entry's time and end.
fn clock_of(entry: &journal_core::storage::Entry) -> SideView {
    let minutes = entry.time.as_deref().and_then(ops::minutes);
    let end = minutes.zip(entry.end.as_deref().and_then(ops::minutes)).filter(|(start, end)| end > start).map(|(_, end)| end);
    SideView::Time { minutes, end, on_end: false, on_minutes: false, typed: String::new() }
}

/// The end when the start moves: as long as before.
fn moved_end(start: u32, end: Option<u32>, next: u32) -> Option<u32> { end.map(|end| next + (end - start)) }

/// The end at a clock time: the next such time after the start (on its last day, when it lasts for days).
fn end_at(start: u32, end: Option<u32>, time: u32) -> u32 {
    let day = end.filter(|end| end - start > 1440).map_or(0, |end| end / 1440 * 1440);
    if day + time > start { day + time } else { day + time + 1440 }
}

/// "9", "930", "14", "1430" → minutes.
fn parse_clock(typed: &str) -> Option<u32> {
    let (hours, minutes) = match typed.len() { 1 | 2 => (typed, "0"), 3 => (&typed[..1], &typed[1..]), _ => (&typed[..2], &typed[2..4]) };
    let (hours, minutes) = (hours.parse::<u32>().ok()?, minutes.parse::<u32>().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

pub fn add_months(date: NaiveDate, by: i32) -> NaiveDate {
    let months = date.year() * 12 + date.month0() as i32 + by;
    let (year, month) = (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
    (1..=date.day()).rev().find_map(|day| NaiveDate::from_ymd_opt(year, month, day)).unwrap_or(date)
}

#[cfg(test)]
#[path = "day_tests.rs"]
mod tests;
