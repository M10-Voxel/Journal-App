use super::*;
use journal_core::storage::Tag;
use crate::repeat::d;

const WORK: &str = "3f2a6c1e-0000-4000-8000-000000000002";

struct T { store: Store, snapshot: Snapshot, pane: DayPane, date: NaiveDate, now: i64, path: std::path::PathBuf, view: View, features: Features }
impl Drop for T { fn drop(&mut self) { for suffix in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{}{suffix}", self.path.display())); } } }

fn t() -> T {
    let path = std::env::temp_dir().join(format!("j-terminal-day-{}.sqlite3", uuid::Uuid::new_v4()));
    let mut store = Store::open(&path).unwrap();
    store.save_tags(&[Tag { id: WORK.into(), name: "Arbeit".into(), color: "#569eff".into(), icon: Some("briefcase".into()) }]).unwrap();
    store.save_period_data(&serde_json::json!({
        "definitions": [{ "id": "read", "name": "Lesen", "color": "#76d982", "trackTime": true, "active": true }],
        "scales": [{ "id": "stress", "name": "Stress", "color": "#e57b7b", "min": 1, "max": 5, "active": true }],
        "days": {}, "notes": {}
    }).to_string()).unwrap();
    let snapshot = Snapshot::load(&store, d("2026-11-19")).unwrap();
    // 19.11.2026, 10:00 local time.
    let now = chrono::TimeZone::with_ymd_and_hms(&chrono::Local, 2026, 11, 19, 10, 0, 0).earliest().unwrap().timestamp_millis();
    T { store, snapshot, pane: DayPane::default(), date: d("2026-11-19"), now, path, view: View::Day, features: Features::default() }
}

impl T {
    fn cx(&mut self) -> Ctx<'_> { Ctx { page: Page::Combined, store: Some(&mut self.store), snapshot: Some(&mut self.snapshot), date: self.date, today: d("2026-11-19"), language: Language::De, now: self.now, view: self.view, features: self.features } }
    fn key(&mut self, key: K, mods: Mods) -> Out { let mut pane = std::mem::take(&mut self.pane); let out = { let mut cx = self.cx(); pane.key(&mut cx, key, mods) }; self.pane = pane; out }
    fn press(&mut self, key: K) -> Out { self.key(key, Mods::default()) }
    fn alt(&mut self, c: char) -> Out { self.key(K::Char(c), ALT) }
    fn typed(&mut self, text: &str) { self.pane.edited(text); }
    fn view(&mut self) -> DayView { let pane = std::mem::take(&mut self.pane); let view = { let cx = self.cx(); pane.view(&cx) }; self.pane = pane; view }
    fn side(&mut self) -> Option<SidePanel> { let pane = std::mem::take(&mut self.pane); let view = { let cx = self.cx(); pane.side_view(&cx) }; self.pane = pane; view }
    fn with<R>(&mut self, f: impl FnOnce(&mut DayPane, &mut Ctx) -> R) -> R { let mut pane = std::mem::take(&mut self.pane); let r = { let mut cx = self.cx(); f(&mut pane, &mut cx) }; self.pane = pane; r }
    fn day(&self, date: &str) -> Day { self.store.load(date).unwrap() }
    fn entries(&mut self) -> Vec<String> { self.view().rows.iter().filter(|r| r.kind == RowKind::Entry && !r.editing).map(|r| r.label.clone()).collect() }
    fn period(&self) -> serde_json::Value { serde_json::from_str(&self.store.period_data().unwrap()).unwrap() }
    fn select(&mut self, label: &str) { let id = self.day("2026-11-19").entries.iter().find(|e| e.text == label).unwrap().id.clone(); self.pane.cursor = Some(Item::Entry(id)); }
}

const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };
const ALT_SHIFT: Mods = Mods { shift: true, ctrl: false, alt: true };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };

#[test]
fn writing_new_entries_with_the_apps_shortcuts_and_enter_for_the_next() {
    let mut t = t();
    let out = t.with(|pane, cx| pane.enter(cx));
    assert!(out.focus);
    assert_eq!(t.pane.cursor, Some(Item::Title), "The day's title comes first.");
    // The title is written in place.
    assert_eq!(t.press(K::Enter).edit, Some(String::new()));
    t.typed("Ruhiger Tag");
    t.press(K::Enter);
    assert_eq!(t.day("2026-11-19").title, "Ruhiger Tag");
    // Alt+A: a new task; Enter writes it and starts the next one of its kind.
    let out = t.alt('a');
    assert_eq!(out.edit, Some(String::new()));
    assert!(t.view().rows.iter().any(|r| r.editing && r.kind == RowKind::Entry), "The new line stands where it will be.");
    let draft = t.view();
    let position = draft.rows.iter().position(|row| row.editing).unwrap();
    assert_eq!(draft.rows[position - 1].label, "Einträge");
    assert_eq!(draft.rows[position + 1].label, "Werte", "No board line in a day.");
    t.typed("Einkaufen");
    let out = t.press(K::Enter);
    assert_eq!(out.edit, Some(String::new()), "Enter: the next task.");
    t.typed("Steuer");
    t.press(K::Escape);
    assert_eq!(t.entries(), ["Einkaufen", "Steuer"]);
    // A new entry left empty is not made.
    t.alt('n');
    t.press(K::Escape);
    assert_eq!(t.day("2026-11-19").entries.len(), 2);
    // An event goes before the tasks.
    t.alt('e');
    t.typed("Zahnarzt");
    t.press(K::Escape);
    assert_eq!(t.entries(), ["Zahnarzt", "Einkaufen", "Steuer"]);
    assert_eq!(t.view().rows.iter().filter(|r| r.kind == RowKind::Heading).map(|r| r.label.as_str()).collect::<Vec<_>>(), ["Einträge", "Werte", "Aktivitäten"]);
}

#[test]
fn the_apps_entry_shortcuts_change_the_chosen_entry() {
    let mut t = t();
    for (kind, text) in [('a', "Einkaufen"), ('a', "Steuer")] { t.alt(kind); t.typed(text); t.press(K::Escape); }
    t.select("Steuer");
    t.alt('d');
    assert!(t.day("2026-11-19").entries[1].done, "Alt+D done.");
    t.press(K::Space);
    assert!(!t.day("2026-11-19").entries[1].done, "Space too.");
    t.alt('p');
    assert_eq!(t.entries(), ["Steuer", "Einkaufen"], "Important first.");
    t.alt('p');
    t.key(K::Up, ALT);
    assert_eq!(t.entries(), ["Steuer", "Einkaufen"], "Alt+↑ moves it.");
    t.key(K::Char('E'), ALT_SHIFT);
    assert_eq!(t.day("2026-11-19").entries.iter().find(|e| e.text == "Steuer").unwrap().kind, "event");
    t.key(K::Char('A'), ALT_SHIFT);
    // Enter writes in it; the text is written when leaving.
    t.press(K::Enter);
    t.typed("Steuererklärung");
    t.press(K::Down);
    assert!(t.entries().contains(&"Steuererklärung".to_string()));
    // Alt+M: to tomorrow, a trace stays.
    t.select("Einkaufen");
    t.alt('m');
    assert_eq!(t.day("2026-11-20").entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["Einkaufen"]);
    let trace = t.view().rows.into_iter().find(|r| r.label == "Einkaufen").unwrap();
    assert!(trace.trace && trace.detail.starts_with("→ "));
    // On a trace Alt+T goes to where it went.
    assert_eq!(t.alt('t').go_to, Some(d("2026-11-20")));
    // Entf removes; the cursor goes on.
    t.select("Steuererklärung");
    t.press(K::Delete);
    assert!(!t.entries().contains(&"Steuererklärung".to_string()));
    assert!(t.pane.cursor.is_some());
}

#[test]
fn the_panel_at_the_left_sets_tag_time_reminder_icon_description_and_plans_on_a_month() {
    let mut t = t();
    t.alt('a'); t.typed("Bericht"); t.press(K::Escape);
    t.select("Bericht");
    // Alt+Enter (or a click on the symbol): the actions.
    t.key(K::Enter, ALT);
    let side = t.side().unwrap();
    assert_eq!((side.kind, side.title.as_str()), (0, "Bericht"));
    let labels: Vec<_> = side.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Status", "Typ", "Wichtig", "Tag", "Erinnerung", "Symbol", "Beschreibung", "Uhrzeit", "Auf morgen", "Planen", "Wiederholen …", "Löschen"]);
    // The tag: Enter on its line, ↓ to "Arbeit", Enter.
    for _ in 0..3 { t.press(K::Down); }
    t.press(K::Enter);
    assert_eq!(t.side().unwrap().kind, 1);
    t.press(K::Down);
    t.press(K::Enter);
    assert_eq!(t.day("2026-11-19").entries[0].tag.as_deref(), Some(WORK));
    assert!(t.side().is_none(), "Chosen: the card closes (as in Raycast).");
    // A tag that is not there yet: the line after the tags makes it, and the tag editor is to open on it.
    t.alt('g');
    t.pane.side_edited("Garten");
    let rows = t.side().unwrap().rows;
    assert_eq!(rows.last().map(|r| r.label.as_str()), Some("Tag „Garten“ anlegen"));
    for _ in 1..rows.len() { t.press(K::Down); }
    let out = t.press(K::Enter);
    let garden = t.day("2026-11-19").entries[0].tag.clone().unwrap();
    assert_eq!(out.edit_tag.as_deref(), Some(garden.as_str()));
    t.alt('g');
    t.pane.side_edited("garten");
    assert!(!t.side().unwrap().rows.iter().any(|r| r.label.contains("anlegen")), "There already.");
    t.press(K::Escape);
    t.press(K::Escape);
    // The time on the clock: digits, Enter.
    t.alt('u');
    for c in "1430".chars() { t.press(K::Char(c)); }
    assert_eq!(t.side().unwrap().clock, ("14".into(), "30".into(), true));
    t.press(K::Enter);
    assert_eq!(t.day("2026-11-19").entries[0].time.as_deref(), Some("14:30"));
    // The reminder.
    t.alt('r');
    t.with(|pane, cx| pane.choose(cx, 4));
    assert!(t.day("2026-11-19").entries[0].reminder && t.day("2026-11-19").entries[0].reminder_before == 15);
    // The icon: typing searches.
    t.alt('i');
    t.pane.side_edited("stetho");
    assert_eq!(t.side().unwrap().rows[0].icon, "stethoscope");
    t.press(K::Enter);
    assert_eq!(t.day("2026-11-19").entries[0].icon.as_deref(), Some("stethoscope"));
    // The description: Esc saves.
    let out = t.alt('b');
    assert_eq!(out.side_text, Some(String::new()));
    t.pane.side_edited("Bis Freitag abgeben");
    t.press(K::Escape);
    assert_eq!(t.day("2026-11-19").entries[0].description, "Bis Freitag abgeben");
    t.press(K::Escape);
    assert!(t.pane.side.is_none(), "Esc on the actions closes the panel.");
    // Planning on the month: tomorrow is offered, → a day later, Enter.
    t.alt('t');
    let month = t.side().unwrap();
    assert_eq!((month.kind, month.month.as_str(), month.cells.len()), (5, "November 2026", 42));
    assert!(month.cells.iter().any(|c| c.cursor && c.date == d("2026-11-20")));
    assert_eq!(month.confirm, "Planen auf Fr 20.11.");
    t.press(K::Right);
    t.press(K::Enter);
    assert_eq!(t.day("2026-11-21").entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["Bericht"]);
    assert!(t.pane.side.is_none());
}

#[test]
fn the_clock_takes_a_moment_or_with_tab_a_span() {
    let mut t = t();
    t.alt('e'); t.typed("Zahnarzt"); t.press(K::Escape);
    t.select("Zahnarzt");
    let times = |t: &T| { let entry = t.day("2026-11-19").entries[0].clone(); (entry.time, entry.end) };
    let type_time = |t: &mut T, text: &str| for c in text.chars() { t.press(K::Char(c)); };
    // Only the moment: typed and taken, no end.
    t.alt('u');
    type_time(&mut t, "1430");
    let side = t.side().unwrap();
    assert_eq!((side.clock_end, side.confirm.as_str()), ((String::new(), String::new(), false), "Übernehmen"));
    t.press(K::Enter);
    assert_eq!(times(&t), (Some("14:30".into()), None));
    // Tab: an end, an hour later until it is typed.
    t.alt('u');
    t.press(K::Tab);
    let side = t.side().unwrap();
    assert_eq!((side.clock_end, side.confirm.as_str()), (("15".into(), "30".into(), true), "Übernehmen · 1 Std."));
    type_time(&mut t, "1545");
    assert_eq!(t.side().unwrap().confirm, "Übernehmen · 1 Std. 15 Min.");
    t.press(K::Enter);
    assert_eq!(times(&t), (Some("14:30".into()), Some("15:45".into())));
    // "16-1730" in one go; the start takes the end along, the end never goes before the start.
    t.alt('u');
    type_time(&mut t, "16");
    assert_eq!(t.side().unwrap().clock_end.0, "17");
    type_time(&mut t, "-1730");
    t.press(K::Left);
    for _ in 0..3 { t.press(K::Down); }
    assert_eq!(t.side().unwrap().clock_end, ("16".into(), "30".into(), true), "Stops after the start.");
    // Over midnight it ends on the next day.
    type_time(&mut t, "0100");
    assert_eq!(t.side().unwrap().confirm, "Übernehmen · 9 Std. (+1 Tag)");
    t.press(K::Enter);
    assert_eq!(times(&t), (Some("16:00".into()), Some("25:00".into())));
    // Entf on the end leaves the moment; on the start the time goes.
    t.alt('u');
    t.press(K::Tab);
    t.press(K::Delete);
    assert!(t.side().unwrap().clock_end.0.is_empty());
    t.press(K::Enter);
    assert_eq!(times(&t), (Some("16:00".into()), None));
    // With the mouse: a click on the place of the end, the wheel over it.
    t.alt('u');
    t.with(|pane, cx| pane.clock_part(cx, true, false));
    t.with(|pane, cx| pane.clock_wheel(cx, true, true, 3));
    assert_eq!(t.side().unwrap().clock_end, ("17".into(), "15".into(), true));
    t.press(K::Tab);
    t.press(K::Delete);
    assert_eq!(times(&t), (None, None));
}

#[test]
fn a_moved_event_goes_back_a_day_or_straight_to_the_day_shown() {
    let mut t = t();
    let ctrl = Mods { shift: true, ctrl: true, alt: true };
    let places = |t: &T| ["2026-11-19", "2026-11-20", "2026-11-27"].map(|date| t.day(date).entries.first().map(|e| e.plan.is_some()));
    let labels = |t: &mut T| { let Some(Item::Entry(id)) = t.pane.cursor.clone() else { panic!() }; t.with(|pane, cx| pane.entry_actions(cx, &id)).unwrap().1.into_iter().map(|line| (line.label, line.value)).collect::<Vec<_>>() };
    t.alt('e'); t.typed("Zahnarzt"); t.press(K::Escape);
    t.select("Zahnarzt");
    t.key(K::Char('m'), ALT_SHIFT);
    assert_eq!(t.pane.message, Some(("Dieser Eintrag wurde nicht verschoben.".into(), false)));
    assert!(!labels(&mut t).iter().any(|(label, _)| label == "Zurück verschieben"));
    let move_on = |t: &mut T| {
        t.alt('m');
        let id = t.day("2026-11-20").entries[0].id.clone();
        t.date = d("2026-11-20");
        t.pane.cursor = Some(Item::Entry(id.clone()));
        t.with(|pane, cx| { pane.open_plan(cx, &id); pane.plan_click(cx, d("2026-11-27")); pane.confirm_plan(cx) });
        t.date = d("2026-11-19");
        t.select("Zahnarzt");
    };
    move_on(&mut t);
    assert_eq!(places(&t), [Some(true), Some(true), Some(false)], "An event goes to tomorrow too, and on.");
    let shown = labels(&mut t);
    assert!(shown.contains(&("Zurück verschieben".into(), "Fr 20.11.".into())) && shown.contains(&("Hierher zurückholen".into(), "Do 19.11.".into())), "{shown:?}");
    // A step back, asked on the first day: to the second; the trace stays chosen.
    let out = t.key(K::Char('M'), ALT_SHIFT);
    assert!(out.changed);
    assert_eq!(places(&t), [Some(true), Some(false), None]);
    assert_eq!(t.pane.message, Some(("Zurück auf Fr 20.11.".into(), false)));
    assert!(matches!(&t.pane.cursor, Some(Item::Entry(id)) if *id == t.day("2026-11-19").entries[0].id));
    assert!(!labels(&mut t).iter().any(|(label, _)| label == "Hierher zurückholen"), "One move: going back is the same.");
    t.key(K::Char('M'), ALT_SHIFT);
    assert_eq!(places(&t), [Some(false), None, None]);
    // Strg too: straight to the day shown.
    move_on(&mut t);
    t.key(K::Char('M'), ctrl);
    assert_eq!(places(&t), [Some(false), None, None]);
    assert_eq!(t.entries(), ["Zahnarzt"]);
    // On the moved entry itself it leaves the day shown.
    t.alt('m');
    t.date = d("2026-11-20");
    t.pane.cursor = Some(Item::Entry(t.day("2026-11-20").entries[0].id.clone()));
    t.key(K::Char('M'), ALT_SHIFT);
    assert_eq!(places(&t), [Some(false), None, None]);
    assert!(!matches!(t.pane.cursor, Some(Item::Entry(_))));
}

#[test]
fn clearing_all_planning_targets_does_not_plan_the_cursor_day() {
    let mut t = t();
    t.alt('a'); t.typed("Bericht"); t.press(K::Escape);
    t.select("Bericht");
    t.alt('t');
    let target = d("2026-11-20");
    t.with(|pane, cx| pane.plan_click(cx, target));
    t.with(|pane, cx| pane.plan_click(cx, target));
    assert!(t.side().unwrap().confirm.is_empty());
    t.press(K::Enter);
    assert!(t.pane.side.is_some());
    assert!(t.day("2026-11-20").entries.is_empty());
}

#[test]
fn deleting_linked_entries_asks_for_scope_and_can_be_undone_in_one_step() {
    let mut t = t();
    t.alt('e'); t.typed("Kurs"); t.press(K::Escape);
    t.select("Kurs");
    t.alt('t');
    for date in ["2026-11-20", "2026-11-27", "2026-11-28"] {
        t.with(|pane, cx| pane.plan_click(cx, d(date)));
    }
    t.with(|pane, cx| pane.confirm_plan(cx));
    t.date = d("2026-11-20");
    let id = t.day("2026-11-20").entries[0].id.clone();
    t.pane.cursor = Some(Item::Entry(id.clone()));
    t.press(K::Delete);
    let options = t.side().unwrap().rows;
    assert_eq!(options.iter().map(|row| row.label.as_str()).collect::<Vec<_>>(),
        ["Nur diesen", "Auch die folgenden", "Jeden Freitag", "Alle"]);
    assert!(options[0].selected);
    t.press(K::Escape);
    assert_eq!(t.store.linked(&id).unwrap().len(), 4);
    t.press(K::Escape);
    t.press(K::Delete);
    t.press(K::Left);
    t.press(K::Enter);
    for date in ["2026-11-19", "2026-11-20", "2026-11-27", "2026-11-28"] {
        assert!(t.day(date).entries.is_empty());
    }
    assert!(crate::save::step(&mut t.store, false).unwrap());
    assert_eq!(t.store.linked(&id).unwrap().len(), 4);
}

#[test]
fn several_days_are_collected_with_space_or_clicks() {
    let mut t = t();
    t.alt('e'); t.typed("Kurs"); t.press(K::Escape);
    t.select("Kurs");
    t.alt('t');
    t.press(K::Space);
    t.with(|pane, cx| pane.plan_click(cx, d("2026-11-26")));
    t.with(|pane, cx| pane.plan_click(cx, d("2026-11-19")));
    assert_eq!(t.side().unwrap().confirm, "Auf 2 Tage planen", "Its own day is not a target.");
    t.with(|pane, cx| pane.confirm_plan(cx));
    for date in ["2026-11-20", "2026-11-26"] { assert_eq!(t.day(date).entries.len(), 1, "{date}"); }
    // A single mouse-selected date is applied with the same confirmation as multiple dates.
    let mut t = self::t();
    t.alt('a'); t.typed("Anrufen"); t.press(K::Escape);
    t.select("Anrufen");
    t.alt('t');
    t.with(|pane, cx| pane.plan_click(cx, d("2026-11-24")));
    assert_eq!(t.day("2026-11-24").entries.len(), 0);
    t.with(|pane, cx| pane.confirm_plan(cx));
    assert_eq!(t.day("2026-11-24").entries.len(), 1);
}

#[test]
fn dials_activities_and_timers_write_the_shared_data() {
    let mut t = t();
    t.pane.cursor = Some(Item::Value("rating".into()));
    t.press(K::Right);
    assert_eq!(t.period()["days"]["2026-11-19"]["rating"], serde_json::json!(0), "From nothing → starts at the lowest.");
    t.press(K::Char('7'));
    assert_eq!(t.period()["days"]["2026-11-19"]["rating"], serde_json::json!(7));
    t.press(K::Char('1'));
    t.press(K::Char('0'));
    assert_eq!(t.period()["days"]["2026-11-19"]["rating"], serde_json::json!(10), "Two digits.");
    t.press(K::Delete);
    assert!(t.period()["days"]["2026-11-19"].get("rating").is_none());
    // The mouse: a click on the ring sets by position, the wheel steps; the span is the scale's.
    t.with(|pane, cx| pane.dial_at(cx, "stress", 1.0));
    assert_eq!(t.period()["days"]["2026-11-19"]["scales"]["stress"], serde_json::json!(5));
    t.with(|pane, cx| pane.dial_wheel(cx, "stress", -2));
    assert_eq!(t.period()["days"]["2026-11-19"]["scales"]["stress"], serde_json::json!(3));
    let dials = t.view().rows.into_iter().find(|r| r.kind == RowKind::Dials).unwrap().dials;
    assert_eq!(dials.iter().map(|d| (d.label.as_str(), d.value.as_str())).collect::<Vec<_>>(), [("Bewertung", "–"), ("Stress", "3")]);
    assert!(dials[1].selected, "The keyboard follows the mouse.");
    // An activity: Space ticks, digits + Enter set minutes.
    t.pane.cursor = Some(Item::Activity("read".into()));
    t.press(K::Space);
    assert_eq!(t.period()["days"]["2026-11-19"]["items"]["read"]["done"], serde_json::json!(true));
    for c in "45".chars() { t.press(K::Char(c)); }
    t.press(K::Enter);
    assert_eq!(t.period()["days"]["2026-11-19"]["items"]["read"]["minutes"], serde_json::json!(45));
    // Enter starts the shared timer, Enter again pauses, Shift+Enter stops it into the calendar.
    t.press(K::Enter);
    let timers = t.store.activity_timers().unwrap();
    assert!(timers["2026-11-19:read"].running());
    t.now += 20 * 60_000;
    let row = t.view().rows.into_iter().find(|r| r.kind == RowKind::Activity).unwrap();
    assert_eq!(row.timer.unwrap(), day_view::TimerView { running: true, clock: "00:20:00".into() });
    t.press(K::Enter);
    assert!(!t.store.activity_timers().unwrap()["2026-11-19:read"].running());
    // Another day keeps showing the timer on top.
    t.date = d("2026-11-21");
    let other = t.view().rows.into_iter().find(|r| r.kind == RowKind::Timer).expect("the timer of the 19th");
    assert_eq!(other.item, Some(Item::Timer("2026-11-19:read".into())));
    t.date = d("2026-11-19");
    t.pane.cursor = Some(Item::Activity("read".into()));
    t.key(K::Enter, SHIFT);
    assert!(t.store.activity_timers().unwrap().is_empty());
    let calendar: Vec<_> = t.store.load_range("2026-01-01", "2026-12-31").unwrap().into_iter().flat_map(|day| day.entries).filter(|e| e.calendar_uid.as_deref().is_some_and(|uid| uid.starts_with("activity-time:"))).collect();
    assert_eq!(calendar.len(), 1, "The session is in the calendar.");
    assert!(!calendar[0].show_in_journal);
    assert!(t.entries().is_empty(), "…and not in the day view.");
}

#[test]
fn an_activity_without_time_has_no_timer_and_strg_k_lists_what_an_activity_can_do() {
    let mut t = t();
    let mut data = t.period();
    data["definitions"].as_array_mut().unwrap().push(serde_json::json!({ "id": "mag", "name": "Magnesium", "color": "#c69bff", "trackTime": false, "textField": true, "active": true }));
    t.store.save_period_data(&data.to_string()).unwrap();
    t.snapshot = Snapshot::load(&t.store, d("2026-11-19")).unwrap();
    // Enter on an activity without time ticks it (and again takes the tick back); no timer starts, digits set no minutes.
    t.pane.cursor = Some(Item::Activity("mag".into()));
    t.press(K::Enter);
    assert_eq!(t.period()["days"]["2026-11-19"]["items"]["mag"]["done"], serde_json::json!(true));
    assert!(t.store.activity_timers().unwrap().is_empty(), "No timer without time.");
    t.press(K::Char('5'));
    t.press(K::Enter);
    assert_eq!(t.period()["days"]["2026-11-19"]["items"]["mag"]["done"], serde_json::json!(false));
    assert!(t.period()["days"]["2026-11-19"]["items"]["mag"].get("minutes").is_none());
    assert!(t.store.activity_timers().unwrap().is_empty());
    // Its actions: the note (it has one) and the tick, nothing of a timer.
    let actions = |t: &mut T, id: &str| t.with(|pane, cx| pane.activity_actions(cx, id)).unwrap().1.into_iter().map(|line| line.action).collect::<Vec<_>>();
    assert_eq!(actions(&mut t, "mag"), [ActivityAction::Note, ActivityAction::Done]);
    // The note is written in the popover and kept with Enter.
    t.with(|pane, cx| pane.activity_action(cx, "mag", ActivityAction::Note));
    assert_eq!(t.side().map(|panel| panel.kind), Some(6), "The text field in the popover.");
    t.pane.side_edited("vor dem Schlafen");
    t.with(|pane, cx| pane.side_confirm(cx));
    assert!(t.pane.side.is_none());
    assert_eq!(t.period()["days"]["2026-11-19"]["items"]["mag"]["text"], serde_json::json!("vor dem Schlafen"));
    // An activity with time: no note (it has none), the tick, the timer; stopping only while there is one; its time back.
    assert_eq!(actions(&mut t, "read"), [ActivityAction::Done, ActivityAction::Timer, ActivityAction::Reset]);
    t.with(|pane, cx| pane.activity_action(cx, "read", ActivityAction::Timer));
    assert!(t.store.activity_timers().unwrap()["2026-11-19:read"].running());
    assert_eq!(actions(&mut t, "read"), [ActivityAction::Done, ActivityAction::Timer, ActivityAction::Stop, ActivityAction::Reset]);
    t.now += 30 * 60_000;
    t.with(|pane, cx| pane.activity_action(cx, "read", ActivityAction::Stop));
    t.pane.cursor = Some(Item::Activity("read".into()));
    for c in "15".chars() { t.press(K::Char(c)); }
    t.press(K::Enter);
    let timer_entries = |t: &T| t.store.load_range("2026-11-01", "2026-11-30").unwrap().into_iter().flat_map(|day| day.entries)
        .filter(|e| e.calendar_uid.as_deref().is_some_and(|uid| uid.starts_with("activity-time:"))).count();
    assert_eq!(timer_entries(&t), 1);
    // Another timer runs again; resetting (here with Strg+Entf) stops it and takes back everything: the minutes and every
    // session in the calendar.
    t.with(|pane, cx| pane.activity_action(cx, "read", ActivityAction::Timer));
    t.now += 10 * 60_000;
    t.pane.cursor = Some(Item::Activity("read".into()));
    t.key(K::Delete, Mods { ctrl: true, ..Mods::default() });
    assert!(t.store.activity_timers().unwrap().is_empty());
    assert_eq!(timer_entries(&t), 0, "Every session of the day is gone.");
    assert!(t.period()["days"]["2026-11-19"]["items"]["read"].get("minutes").is_none());
}

#[test]
fn the_mouse_chooses_writes_and_opens_the_panel() {
    let mut t = t();
    t.alt('a'); t.typed("Lesen"); t.press(K::Escape);
    let id = t.day("2026-11-19").entries[0].id.clone();
    let out = t.with(|pane, cx| pane.click(cx, Item::Entry(id.clone()), 0));
    assert_eq!(out.edit, Some("Lesen".into()), "A click on the text writes in it.");
    t.typed("Lesen am Abend");
    t.with(|pane, cx| pane.click(cx, Item::Entry(id.clone()), 1));
    assert_eq!(t.day("2026-11-19").entries[0].text, "Lesen am Abend", "What was written stays.");
    assert_eq!(t.side().unwrap().kind, 0, "A click on the symbol opens the panel.");
    t.with(|pane, cx| pane.choose(cx, 0));
    assert!(t.day("2026-11-19").entries[0].done, "A click on Status ticks it.");
    t.with(|pane, cx| pane.click(cx, Item::Activity("read".into()), 1));
    assert_eq!(t.period()["days"]["2026-11-19"]["items"]["read"]["done"], serde_json::json!(true));
    // ↑ from the first line goes back to the search bar.
    t.pane.side = None;
    t.pane.cursor = Some(Item::Title);
    assert!(t.press(K::Up).to_search);
}

#[test]
fn the_icon_grid_has_every_common_icon_and_ends_in_more_which_shows_all() {
    for name in COMMON_ICONS { assert!(icons::exists(name), "{name} is drawn."); }
    let mut t = t();
    t.alt('a'); t.typed("Bericht"); t.press(K::Escape);
    t.select("Bericht");
    t.alt('i');
    let rows = t.side().unwrap().rows;
    assert_eq!(rows.len(), COMMON_ICONS.len() + 1);
    assert_eq!((rows.last().unwrap().icon.as_str(), rows.last().unwrap().label.as_str()), ("ellipsis", "Alle Symbole"));
    // „…“ by the keys: ↑ from the first cell wraps to it, Enter shows every icon; the keyboard stays there.
    t.press(K::Left);
    assert!(t.side().unwrap().rows.last().unwrap().selected);
    t.press(K::Enter);
    let rows = t.side().unwrap().rows;
    assert_eq!(rows.len(), icons::all().len(), "Every icon, the common ones first, none twice.");
    assert_eq!(rows[0].icon, COMMON_ICONS[0]);
    assert!(rows[COMMON_ICONS.len()].selected && !rows.iter().any(|r| r.label == "Alle Symbole"));
    assert!(t.day("2026-11-19").entries[0].icon.is_none(), "„…“ chooses no icon.");
    // A search shows what it finds, without „…“; opening the grid again starts with the common ones.
    t.pane.side_edited("tree");
    assert!(!t.side().unwrap().rows.iter().any(|r| r.label == "Alle Symbole"));
    t.press(K::Escape); t.press(K::Escape);
    t.alt('i');
    assert_eq!(t.side().unwrap().rows.len(), COMMON_ICONS.len() + 1);
}

#[test]
fn a_tag_of_the_tag_list_is_deleted_after_asking() {
    let mut t = t();
    t.alt('a'); t.typed("Bericht"); t.press(K::Escape);
    t.select("Bericht");
    t.alt('g'); t.press(K::Down); t.press(K::Enter);
    assert_eq!(t.day("2026-11-19").entries[0].tag.as_deref(), Some(WORK));
    // „Kein Tag“ cannot be deleted.
    t.alt('g');
    t.press(K::Up);
    t.key(K::Delete, ALT);
    assert_eq!(t.side().unwrap().kind, 1);
    // Alt+Entf on „Arbeit“ asks; Esc goes back to the list and nothing is deleted.
    t.press(K::Down);
    t.key(K::Delete, ALT);
    let side = t.side().unwrap();
    assert_eq!((side.kind, side.heading.as_str()), (7, "Tag löschen?"));
    assert_eq!(side.rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["„Arbeit“ löschen (Einträge verlieren den Tag)", "Abbrechen"]);
    assert!(side.rows[0].danger && side.rows[0].selected);
    t.press(K::Escape);
    assert_eq!(t.side().unwrap().kind, 1);
    assert_eq!(t.store.tags().unwrap().len(), 1);
    // „Abbrechen“ keeps it too.
    t.press(K::Down);
    assert!(t.with(|pane, cx| pane.ask_tag_delete(cx)).is_some(), "Strg+K asks the same.");
    t.press(K::Down); t.press(K::Enter);
    assert_eq!((t.side().unwrap().kind, t.store.tags().unwrap().len()), (1, 1));
    // Confirmed: the tag is gone and the entry keeps no tag; the list stays open.
    t.press(K::Down);
    t.key(K::Delete, ALT);
    let out = t.press(K::Enter);
    assert!(out.changed);
    assert!(t.store.tags().unwrap().is_empty());
    assert_eq!(t.day("2026-11-19").entries[0].tag, None);
    assert_eq!(t.side().unwrap().kind, 1);
    assert!(t.snapshot.tags.is_empty(), "The warm data learns it.");
}

#[test]
fn an_entry_begun_on_an_earlier_day_is_changed_from_any_day_it_covers() {
    let mut t = t();
    let id = uuid::Uuid::new_v4().to_string();
    let mut first = t.day("2026-11-17");
    first.entries.push(serde_json::from_value(serde_json::json!({
        "id": id, "kind": "event", "text": "Prüfungsfrist", "done": false, "cancelled": false, "time": "00:00", "end": "72:00"
    })).unwrap());
    t.store.save(first).unwrap();
    t.snapshot = Snapshot::load(&t.store, d("2026-11-19")).unwrap();
    assert_eq!(t.entries(), ["Prüfungsfrist"], "Shown on the 19th, stored on the 17th.");
    t.pane.cursor = Some(Item::Entry(id.clone()));
    // Enter writes in it, on its first day.
    assert_eq!(t.press(K::Enter).edit, Some("Prüfungsfrist".into()));
    t.typed("Prüfungsanmeldefrist");
    t.press(K::Escape);
    assert_eq!(t.day("2026-11-17").entries[0].text, "Prüfungsanmeldefrist");
    assert!(t.day("2026-11-19").entries.is_empty(), "Not copied to the day shown.");
    // The symbol opens its actions; Space and the priority change it there too.
    t.with(|pane, cx| pane.click(cx, Item::Entry(id.clone()), 1));
    assert!(t.pane.side.is_some(), "Its actions open.");
    t.pane.side = None;
    t.with(|pane, cx| pane.click(cx, Item::Entry(id.clone()), 5));
    assert!(t.day("2026-11-17").entries[0].priority, "The flag, too.");
}
