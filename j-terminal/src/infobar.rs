//! The info bar at the top edge of the screen (docs/plan.md, section 7): the small panel "Jetzt" (the time, the date,
//! the computer, today's values), docked at its own place on the edge (left, middle or right, F1 → Info-Leiste), opened
//! with its own global shortcut. With Ctrl held, the mouse at the top edge opens what stands above it there: "Jetzt", or
//! the terminal itself when it is docked at the top (F1 → Allgemein → Terminal-Stil; main.rs places it).
//! The panel is made when it opens and dropped when it closes, so it costs nothing while hidden; with the bar switched
//! off (and the terminal not docked) nothing of it runs at all.
use std::{cell::RefCell, sync::{atomic::{AtomicBool, Ordering}, Mutex}, time::Duration};
use chrono::{Datelike, Local, NaiveDate, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use crate::{placement::Screen, texts::{self, settings::{tr, Text}, Language}, InfoBarWindow, PreferenceKey, RowControl, SettingsRow};

/// Where on the top edge a panel (or the docked terminal) opens.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Slot { Left, #[default] Center, Right }

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Left, Slot::Center, Slot::Right];
    pub fn index(self) -> usize { Slot::ALL.iter().position(|slot| *slot == self).unwrap_or(1) }
}

/// What stands at the top edge, in the order they stand when they share a place: the panel "Jetzt", and the terminal
/// when it is docked there (a window of main.rs, not of this module).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel { Now, Terminal }

impl Panel {
    pub const ALL: [Panel; 2] = [Panel::Now, Panel::Terminal];
    pub fn index(self) -> usize { self as usize }
}

/// F1 → Info-Leiste, kept with J-TerminaL's other settings.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "kebab-case")]
pub struct Prefs {
    pub enabled: bool,
    /// Ctrl held and the mouse at the top edge of a screen opens what stands above it there.
    pub mouse_edge: bool,
    pub clock: bool,
    pub date: bool,
    pub values: bool,
    pub system: bool,
    /// Where "Jetzt" opens.
    pub now_slot: Slot,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { enabled: false, mouse_edge: true, clock: true, date: true, values: true, system: true, now_slot: Slot::Center }
    }
}

/// The parts of "Jetzt", in their order. Each can be switched off; one always stays on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part { Clock, Date, System, Values }

impl Part {
    pub const ALL: [Part; 4] = [Part::Clock, Part::Date, Part::System, Part::Values];
    fn key(self) -> &'static str { match self { Part::Clock => "clock", Part::Date => "date", Part::Values => "values", Part::System => "system" } }
    fn copy(self) -> (Text, Text) {
        match self {
            Part::Clock => (["Uhrzeit", "Time"], ["Die aktuelle Uhrzeit, groß.", "The current time, large."]),
            Part::Date => (["Datum", "Date"], ["Wochentag und Datum.", "Weekday and date."]),
            Part::System => (SYSTEM, ["Auslastung von Prozessor und Arbeitsspeicher, Akku; unter der Uhrzeit.", "Load of the processor and the memory, battery; under the time."]),
            Part::Values => (VALUES, ["Bewertung und Tageswerte von heute, nur zum Ansehen.", "Today's rating and day values, to look at only."]),
        }
    }
}

impl Prefs {
    pub fn has(&self, part: Part) -> bool {
        match part { Part::Clock => self.clock, Part::Date => self.date, Part::Values => self.values, Part::System => self.system }
    }
    fn parts_on(&self) -> usize { Part::ALL.iter().filter(|part| self.has(**part)).count() }
    fn set(&mut self, part: Part, on: bool) {
        match part { Part::Clock => self.clock = on, Part::Date => self.date = on, Part::Values => self.values = on, Part::System => self.system = on }
    }
}

const VALUES: Text = ["Tageswerte", "Day values"];
const NO_VALUES: Text = ["Noch keine Werte", "No values yet"];
const SYSTEM: Text = ["System", "System"];
const CPU: Text = ["CPU", "CPU"];
const RAM: Text = ["RAM", "RAM"];
const BATTERY: Text = ["Akku", "Battery"];
const VALUES_LIMIT: usize = 4;
/// The computer is looked at every this many seconds, the journal every this many.
const SYSTEM_EVERY: u32 = 2;
const JOURNAL_EVERY: u32 = 30;

// ----- F1 → Info-Leiste -----
pub const PAGE: (Text, Text, &str) = (["Info-Leiste", "Info bar"],
    ["Das Info-Fenster „Jetzt“ am oberen Bildschirmrand. Einzelne Inhalte lassen sich ausschalten.", "The info panel \"Now\" at the top edge of the screen. Each part can be switched off."],
    "panel-top");
const ENABLED: (Text, Text) = (["Info-Leiste „Jetzt“", "Info bar \"Now\""],
    ["Ausgeschaltet läuft für sie nichts im Hintergrund.", "Switched off, nothing of it runs in the background."]);
pub const SHORTCUT: (Text, Text) = (["Tastenkürzel", "Shortcut"], ["Öffnet oder schließt „Jetzt“ aus jeder Anwendung.", "Opens or closes \"Now\" from any application."]);
const MOUSE: (Text, Text) = (["Mit Strg und Maus öffnen", "Open with Ctrl and the mouse"],
    ["Strg halten und die Maus an den oberen Rand führen: öffnet, was dort steht – „Jetzt“ (offen, solange die Maus darauf ist) oder das oben angedockte Terminal.",
     "Hold Ctrl and move the mouse to the top edge: opens what stands there – \"Now\" (open while the mouse is on it) or the terminal docked at the top."]);
const POSITION: (Text, Text) = (["Position", "Position"], ["Wo das Fenster am oberen Rand aufgeht.", "Where the panel opens on the top edge."]);
pub const SLOTS: [Text; 3] = [["Links", "Left"], ["Mitte", "Middle"], ["Rechts", "Right"]];
const NOW: Text = ["Jetzt", "Now"];
const LAST_PART: Text = ["Ein Inhalt bleibt immer an.", "One part always stays on."];

/// The rows of the page: the mouse, the switch, the shortcut, then the place and the parts of "Jetzt". `query`: only
/// those whose words have it (searching all pages); then the shortcut is left to the keyboard page.
pub fn rows(prefs: &Prefs, bindings: &crate::shortcuts::Bindings, language: Language, query: &str) -> Vec<SettingsRow> {
    use crate::engine::parse::fold;
    let page = tr(PAGE.0, language);
    let fits = |words: &str| query.is_empty() || { let haystack = fold(&format!("{page} {words}")); query.split_whitespace().all(|term| haystack.contains(term)) };
    let toggle = |id: &str, (title, detail): (&str, &str), on: bool, heading: &str, first: bool| SettingsRow {
        preference: PreferenceKey::Feature, control: RowControl::Toggle, id: id.into(), starts_group: first,
        heading: heading.into(), action: title.into(), detail: detail.into(), index: on.into(), ..Default::default()
    };
    let text = |(title, detail): (Text, Text)| (tr(title, language), tr(detail, language));
    let mut rows = Vec::new();
    // The mouse also opens the docked terminal: it stays, whether "Jetzt" is on or not.
    let mouse = text(MOUSE);
    if fits(&format!("{} {}", mouse.0, mouse.1)) { rows.push(toggle("infobar:mouse", mouse, prefs.mouse_edge, "", true)); }
    let enabled = text(ENABLED);
    if fits(&format!("{} {}", enabled.0, enabled.1)) { rows.push(toggle("infobar:enabled", enabled, prefs.enabled, "", true)); }
    if !prefs.enabled { return rows; }
    if query.is_empty() {
        let (title, detail) = text(SHORTCUT);
        rows.push(SettingsRow { control: RowControl::Featured, id: "infobar-toggle".into(), action: title.into(), detail: detail.into(),
            value: crate::shortcuts::keys(bindings, "infobar-toggle", language).into(),
            changed: bindings.global("infobar-toggle") != bindings.default_global("infobar-toggle"), starts_group: true, ..Default::default() });
    }
    let last = prefs.parts_on() == 1;
    let name = tr(NOW, language);
    let mut first = true;
    let (title, detail) = text(POSITION);
    let choices: Vec<&str> = SLOTS.iter().map(|slot| tr(*slot, language)).collect();
    if fits(&format!("{name} {title} {detail} {}", choices.join(" "))) {
        let index = prefs.now_slot.index();
        rows.push(SettingsRow { preference: PreferenceKey::InfoNowSlot, control: RowControl::Segmented, starts_group: true, heading: name.into(),
            action: title.into(), detail: detail.into(), value: choices[index].into(), index: index as i32,
            choices: crate::strings(choices.iter().map(|choice| choice.to_string())), ..Default::default() });
        first = false;
    }
    for part in Part::ALL {
        let (title, detail) = text(part.copy());
        let detail = if last && prefs.has(part) { tr(LAST_PART, language) } else { detail };
        if !fits(&format!("{name} {title} {detail}")) { continue; }
        rows.push(toggle(&format!("infobar:{}", part.key()), (title, detail), prefs.has(part), if first { name } else { "" }, first));
        first = false;
    }
    rows
}

/// A switch of the page by its id; false when it changes nothing (an unknown id, the last part on).
pub fn change(prefs: &mut Prefs, id: &str, on: bool) -> bool {
    let mut next = *prefs;
    match id.strip_prefix("infobar:") {
        Some("enabled") => next.enabled = on,
        Some("mouse") => next.mouse_edge = on,
        Some(key) => {
            let Some(part) = Part::ALL.into_iter().find(|part| part.key() == key) else { return false };
            next.set(part, on);
            if next.parts_on() == 0 { return false; }
        }
        None => return false,
    }
    let changed = next != *prefs;
    *prefs = next;
    changed
}

// ----- What it shows -----
pub fn time_text(time: NaiveTime) -> String { format!("{:02}:{:02}", time.hour(), time.minute()) }

/// "Dienstag, 1. Dezember 2026" / "Tuesday, December 1, 2026".
pub fn date_text(date: NaiveDate, language: Language) -> String {
    let weekday = texts::day_texts(language).weekdays[date.weekday().num_days_from_monday() as usize];
    let month = texts::texts(language).months[date.month0() as usize];
    match language {
        Language::De => format!("{weekday}, {}. {month} {}", date.day(), date.year()),
        Language::En => format!("{weekday}, {month} {}, {}", date.day(), date.year()),
    }
}

/// Where the things at the edge stand on a stretch of edge `width` wide from `left` (physical pixels): each (its place
/// and width; width 0: not shown) gets its left. Those in the same place stand side by side, `gap` apart; at the left
/// and the right they keep `margin` from the screen's side.
pub fn arrange(left: i32, width: i32, margin: i32, gap: i32, panels: &[(Slot, i32)]) -> Vec<i32> {
    let mut xs = vec![0; panels.len()];
    for slot in Slot::ALL {
        let members: Vec<usize> = (0..panels.len()).filter(|&i| panels[i].0 == slot && panels[i].1 > 0).collect();
        if members.is_empty() { continue; }
        let total: i32 = members.iter().map(|&i| panels[i].1).sum::<i32>() + gap * (members.len() as i32 - 1);
        let mut x = match slot {
            Slot::Left => left + margin,
            Slot::Center => left + (width - total) / 2,
            Slot::Right => left + width - margin - total,
        };
        for i in members { xs[i] = x; x += panels[i].1 + gap; }
    }
    xs
}

// ----- The panel "Jetzt" -----
struct State {
    prefs: Prefs,
    language: Language,
    window: InfoBarWindow,
    /// Lets it come down out of the edge.
    slide: slint::Timer,
    /// The screen it opened on (the one with the mouse then).
    screen: Option<Screen>,
    /// Opened at the edge: it stays only while the mouse is on it, and leaves the keyboard where it was.
    by_mouse: bool,
    /// Still coming down out of the edge (nothing else moves it meanwhile), and where to while it waits to be drawn.
    coming: bool,
    pending: Option<Spot>,
    /// Moves the clock on while it is open.
    clock: slint::Timer,
    /// Seconds open (what is looked at again when).
    ticks: u32,
    sampler: crate::system::Sampler,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// Set while the panel is made, so the window hook gives it its look (main.rs).
    pub static CREATING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn is_open() -> bool { STATE.with(|state| state.borrow().is_some()) }

#[cfg(test)]
pub fn window() -> Option<InfoBarWindow> { with_window(|window| window.clone_strong()) }

/// Opens "Jetzt", or closes it when it is open (its shortcut).
pub fn toggle(prefs: Prefs, language: Language) {
    if is_open() { close(); } else { open(prefs, language, false); }
}

fn make(prefs: Prefs, language: Language) -> Option<InfoBarWindow> {
    CREATING.with(|creating| creating.set(true));
    let made = InfoBarWindow::new();
    if let Ok(window) = &made { let _ = window.window(); }
    CREATING.with(|creating| creating.set(false));
    let window = made.map_err(|error| eprintln!("J-TerminaL: Info-Leiste: {error}")).ok()?;
    draw(&window, prefs, language);
    Some(window)
}

/// How wide "Jetzt" will be with these parts and where it stands, for the stretch of the edge that opens it, and the
/// spacing at the edge. Made and dropped at once.
pub fn measure(prefs: Prefs, language: Language) {
    let window = with_window(|window| window.clone_strong()).or_else(|| make(prefs, language));
    let Some(window) = window else { return };
    let theme = window.global::<crate::Theme>();
    edge::set_spacing(theme.get_infobar_margin(), theme.get_infobar_panel_gap());
    edge::set_panel(Panel::Now, prefs.now_slot, if prefs.enabled { window.get_full_width() } else { 0.0 });
}

/// Opens "Jetzt" on the screen with the mouse. `by_mouse`: opened at the edge; it then stays only while the mouse is on
/// it and leaves the keyboard where it was.
pub fn open(prefs: Prefs, language: Language, by_mouse: bool) {
    if !prefs.enabled || is_open() { return; }
    measure(prefs, language);
    let Some(window) = make(prefs, language) else { return };
    window.on_dismiss(close);
    window.window().on_close_requested(|| { slint::Timer::single_shot(Duration::ZERO, close); slint::CloseRequestResponse::KeepWindowShown });
    window.window().on_winit_window_event(|_, event| {
        // A click elsewhere: opened by the keyboard, it goes.
        if matches!(event, WindowEvent::Focused(false)) { slint::Timer::single_shot(Duration::ZERO, lost_focus); }
        // Drawn while waiting above the screen: it may come down.
        if matches!(event, WindowEvent::RedrawRequested) && with_state(|state| state.pending.is_some()) == Some(true) {
            slint::Timer::single_shot(crate::DRAWN_FIRST, glide_down);
        }
        if matches!(event, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) { slint::Timer::single_shot(Duration::ZERO, settle); }
        EventResult::Propagate
    });
    // Out of sight until it comes in from above the screen (the native window exists only once the event loop made it).
    window.window().set_position(slint::PhysicalPosition::new(-32000, -32000));
    CREATING.with(|creating| creating.set(true));
    let shown = window.show();
    CREATING.with(|creating| creating.set(false));
    if let Err(error) = shown { eprintln!("J-TerminaL: Info-Leiste: {error}"); return; }
    let clock = slint::Timer::default();
    clock.start(slint::TimerMode::Repeated, Duration::from_secs(1), tick);
    STATE.with(|state| *state.borrow_mut() = Some(State { prefs, language, window, slide: slint::Timer::default(), screen: None, by_mouse, coming: true, pending: None,
        clock, ticks: 0, sampler: crate::system::Sampler::default() }));
    slide_in();
    draw_system();
    // The processor's load needs a second look; soon, not only at the next round.
    slint::Timer::single_shot(Duration::from_millis(400), draw_system);
    draw_values();
}

/// Closes and drops it, with its native window.
pub fn close() {
    let Some(state) = STATE.with(|state| state.borrow_mut().take()) else { return };
    edge::closed(Panel::Now);
    state.slide.stop();
    state.clock.stop();
    let _ = state.window.hide();
    // Finish dispatching the event that closed it before its native window goes.
    slint::Timer::single_shot(Duration::ZERO, move || drop(state));
}

/// It lost the keyboard: opened by the keyboard, it closes.
fn lost_focus() {
    let Some((window, by_mouse)) = with_state(|state| (state.window.clone_strong(), state.by_mouse)) else { return };
    if by_mouse || window.window().with_winit_window(|native| native.has_focus()) == Some(true) { return; }
    close();
}

/// The settings changed: switched off it closes; else it shows what is on now, where it belongs.
pub fn update(prefs: Prefs, language: Language) {
    if !prefs.enabled { close(); }
    let Some(window) = with_state(|state| { state.prefs = prefs; state.language = language; state.window.clone_strong() }) else {
        measure(prefs, language);
        return;
    };
    draw(&window, prefs, language);
    // After the settings' own work (the journal is theirs meanwhile).
    slint::Timer::single_shot(Duration::ZERO, move || { measure(prefs, language); draw_system(); draw_values(); settle(); });
}

/// Every second: the clock; now and then the computer and the journal.
fn tick() {
    let Some((ticks, window, prefs, language)) = with_state(|state| { state.ticks += 1; (state.ticks, state.window.clone_strong(), state.prefs, state.language) }) else { return };
    draw(&window, prefs, language);
    if ticks % SYSTEM_EVERY == 0 { draw_system(); }
    if ticks % JOURNAL_EVERY == 0 { draw_values(); }
}

/// The computer's load, as lines with a bar.
fn draw_system() {
    let Some((window, stats, language)) = with_state(|state| {
        if !state.prefs.system { return None; }
        Some((state.window.clone_strong(), state.sampler.sample(), state.language))
    }).flatten() else { return };
    let theme = window.global::<crate::Theme>();
    let percent = |fill: f32| format!("{} %", (fill * 100.0).round() as i32);
    let mut meters = vec![crate::InfoMeter { label: tr(CPU, language).into(), value: stats.cpu.map_or_else(|| "…".into(), percent).into(),
        fill: stats.cpu.unwrap_or(0.0), has_fill: stats.cpu.is_some(), color: theme.get_accent() }];
    if stats.ram_total > 0 {
        let fill = stats.ram_used as f32 / stats.ram_total as f32;
        meters.push(crate::InfoMeter { label: tr(RAM, language).into(), value: crate::system::memory_text(stats.ram_used, stats.ram_total, language).into(),
            fill, has_fill: true, color: theme.get_accent() });
    }
    if let Some((charge, charging)) = stats.battery {
        let value = if charging { format!("⚡{charge} %") } else { format!("{charge} %") };
        meters.push(crate::InfoMeter { label: tr(BATTERY, language).into(), value: value.into(), fill: f32::from(charge) / 100.0, has_fill: true,
            color: if charge <= 15 && !charging { theme.get_error() } else { theme.get_success() } });
    }
    window.set_system(std::rc::Rc::new(slint::VecModel::from(meters)).into());
}

/// Today's values from the journal.
fn draw_values() {
    let Some((window, prefs, language)) = with_state(|state| (state.window.clone_strong(), state.prefs, state.language)) else { return };
    if !prefs.values { return; }
    let Some(dials) = crate::try_with_app_value(|app| { app.state.refresh(); app.state.today_dials() }) else { return };
    window.set_values_heading(tr(VALUES, language).into());
    window.set_values_empty(tr(NO_VALUES, language).into());
    window.set_values(std::rc::Rc::new(slint::VecModel::from(dials.into_iter().take(VALUES_LIMIT).map(|dial| {
        let [r, g, b] = dial.color;
        crate::InfoMeter {
            label: dial.label.into(), value: if dial.raw.is_some() { format!("{}/{}", dial.value, dial.max) } else { dial.value }.into(),
            fill: dial.fill.unwrap_or(0.0), has_fill: dial.fill.is_some(), color: slint::Color::from_rgb_u8(r, g, b),
        }
    }).collect::<Vec<_>>())).into());
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|state| state.borrow_mut().as_mut().map(f))
}

fn with_window<T>(f: impl FnOnce(&InfoBarWindow) -> T) -> Option<T> {
    let window = STATE.with(|state| state.borrow().as_ref().map(|state| state.window.clone_strong()))?;
    Some(f(&window))
}

fn draw(window: &InfoBarWindow, prefs: Prefs, language: Language) {
    let now = Local::now();
    window.set_show_clock(prefs.clock);
    window.set_show_date(prefs.date);
    window.set_show_values(prefs.values);
    window.set_show_system(prefs.system);
    let time = time_text(now.time());
    if window.get_time().as_str() != time { window.set_time(time.into()); }
    let date = date_text(now.date_naive(), language);
    if window.get_date().as_str() != date { window.set_date(date.into()); }
}

/// Where it stands on a screen (physical pixels): at its place on the edge, its top `overhang` above the screen, so
/// Windows' rounded top corners lie beyond the edge and only the bottom ones show. `start`: all of it still above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot { pub x: i32, pub start: i32, pub end: i32, pub width: i32, pub bottom: i32 }

impl Spot {
    /// How far its top stands above the screen (`start` + its height is the screen's top).
    pub fn overhang(&self) -> i32 { self.start + self.bottom - 2 * self.end }
}

pub fn spot(screen: Screen, x: i32, width: i32, height: i32, overhang: i32) -> Spot {
    let end = screen.top - overhang;
    Spot { x, start: screen.top - height, end, width, bottom: end + height }
}

/// Its spot on its screen (chosen once, by the mouse, when it opens), at its place among the others at the edge.
fn current_spot(window: &InfoBarWindow, native: &slint::winit_030::winit::window::Window) -> Option<Spot> {
    let size = native.outer_size();
    if size.width == 0 || size.height == 0 { return None; }
    let screen = with_state(|state| state.screen).flatten().or_else(|| {
        let screens: Vec<Screen> = native.available_monitors().map(crate::screen_for_monitor).collect();
        let screen = crate::placement::pick(&screens, crate::placement::mouse())?;
        with_state(|state| state.screen = Some(screen));
        Some(screen)
    })?;
    let x = edge::left_of(Panel::Now, screen).unwrap_or_else(|| crate::placement::centered_left(screen, size.width as i32));
    let overhang = (f64::from(window.global::<crate::Theme>().get_infobar_radius()) * native.scale_factor()).ceil() as i32;
    Some(spot(screen, x, size.width as i32, size.height as i32, overhang))
}

/// Comes out of the top edge: as soon as the native window exists it takes its place with nothing of it seen yet,
/// waits until it was drawn there (or a while at the latest), and then shows more and more of itself from the top, its
/// content moving down with it (`crate::reveal`).
fn slide_in() {
    with_state(|state| state.slide.start(slint::TimerMode::Repeated, Duration::from_millis(5), move || {
        let ready = with_window(|window| window.window().with_winit_window(|native| {
            let spot = current_spot(window, native)?;
            window.set_slide(hidden_height(window));
            crate::show_top(crate::hwnd_of(native), spot.width, spot.overhang(), spot.overhang() * 2);
            native.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(spot.x, spot.end));
            Some(spot)
        }).flatten()).flatten();
        let Some(spot) = ready else { return };
        with_state(|state| { state.slide.stop(); state.pending = Some(spot); });
        slint::Timer::single_shot(crate::DRAWN_AT_MOST, glide_down);
    }));
}

/// How far its content goes up to be out of sight.
fn hidden_height(window: &InfoBarWindow) -> f32 {
    let theme = window.global::<crate::Theme>();
    theme.get_infobar_height() + theme.get_infobar_radius()
}

/// It was drawn in its place (or waited long enough): out it comes.
fn glide_down() {
    let Some((window, spot, duration)) = with_state(|state| {
        let spot = state.pending.take()?;
        let duration = Duration::from_millis(state.window.global::<crate::Theme>().get_infobar_slide().max(0) as u64);
        Some((state.window.clone_strong(), spot, duration))
    }).flatten() else { return };
    window.window().with_winit_window(|native| STATE.with(|state| {
        let state = state.borrow();
        let Some(state) = state.as_ref() else { return };
        crate::reveal(&state.slide, native, spot.overhang(), duration,
            |eased| { with_window(|window| window.set_slide(hidden_height(window) * (1.0 - eased))); },
            move || {
                with_state(|state| { state.slide.stop(); state.coming = false; });
                if let Some(window) = with_window(|window| window.clone_strong()) {
                    window.window().with_winit_window(|native| arrived(&window, native, spot));
                }
            });
    }));
}

/// It is there: its outline, the stretch the mouse may be on, and the keyboard (when opened by the keyboard).
fn arrived(window: &InfoBarWindow, native: &slint::winit_030::winit::window::Window, spot: Spot) {
    #[cfg(windows)]
    outline(window, native);
    let by_mouse = with_state(|state| state.by_mouse).unwrap_or(false);
    let top = with_state(|state| state.screen.map(|screen| screen.top)).flatten().unwrap_or(spot.end);
    edge::opened(Panel::Now, by_mouse, [spot.x, top, spot.x + spot.width, spot.bottom]);
    if !by_mouse {
        native.focus_window();
        window.invoke_take_focus();
    }
}

/// Its size changed (parts switched, another scale) or the places did: where it belongs again. Not while it comes in.
fn settle() {
    if with_state(|state| state.coming) != Some(false) { return; }
    with_window(|window| window.window().with_winit_window(|native| {
        let Some(spot) = current_spot(window, native) else { return };
        native.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(spot.x, spot.end));
        let top = with_state(|state| state.screen.map(|screen| screen.top)).flatten().unwrap_or(spot.end);
        edge::moved(Panel::Now, [spot.x, top, spot.x + spot.width, spot.bottom]);
    }));
}

/// Windows rounds the corners (smoothly, unlike a window region) and draws the outline in the theme's colour.
#[cfg(windows)]
fn outline(window: &InfoBarWindow, native: &slint::winit_030::winit::window::Window) {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    let Ok(handle) = native.window_handle() else { return };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else { return };
    let hwnd = handle.hwnd.get() as _;
    let border = window.global::<crate::Theme>().get_border();
    let color = i32::from(border.red()) | (i32::from(border.green()) << 8) | (i32::from(border.blue()) << 16);
    let set = |name: i32, value: i32| unsafe { DwmSetWindowAttribute(hwnd, name as u32, (&value as *const i32).cast(), size_of::<i32>() as u32) };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    set(DWMWA_BORDER_COLOR, color);
}

/// Ctrl and the mouse at the top edge. A small thread looks at the keyboard and the mouse a few times a second while
/// this is switched on; it only wakes the window's thread when something is to open or close. A strip of its own at the
/// edge would catch the clicks there instead (the tabs of a maximised browser reach up to the top pixel).
pub mod edge {
    use super::*;

    static WANTED: AtomicBool = AtomicBool::new(false);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    /// Where each thing at the edge stands and how wide it is (logical pixels; 0: not there), and the spacing.
    static PANELS: Mutex<[(Slot, f32); 2]> = Mutex::new([(Slot::Center, 0.0), (Slot::Center, 0.0)]);
    static SPACING: Mutex<(f32, f32)> = Mutex::new((12.0, 10.0));
    /// The panels open (physical pixels, from the screen's edge down) and whether the mouse opened them.
    static OPEN: Mutex<Vec<(usize, bool, [i32; 4])>> = Mutex::new(Vec::new());
    const EVERY: Duration = Duration::from_millis(60);

    /// Starts or stops watching the edge.
    pub fn watch(on: bool) {
        WANTED.store(on, Ordering::SeqCst);
        if !on || RUNNING.swap(true, Ordering::SeqCst) { return; }
        let started = std::thread::Builder::new().name("j-terminal-edge".into()).spawn(|| {
            let mut watcher = Watcher::default();
            while WANTED.load(Ordering::SeqCst) {
                std::thread::sleep(EVERY);
                for event in watcher.step(&read()) {
                    let _ = match event {
                        Event::Reached(panel) => slint::invoke_from_event_loop(move || super::reached(Panel::ALL[panel])),
                        Event::Left(_) => slint::invoke_from_event_loop(super::close),
                    };
                }
            }
            RUNNING.store(false, Ordering::SeqCst);
        });
        if started.is_err() { RUNNING.store(false, Ordering::SeqCst); }
    }

    /// Where `panel` stands and how wide it is (logical pixels; 0: not there).
    pub fn set_panel(panel: Panel, slot: Slot, width: f32) { PANELS.lock().unwrap()[panel.index()] = (slot, width); }
    pub(super) fn set_spacing(margin: f32, gap: f32) { *SPACING.lock().unwrap() = (margin, gap); }

    /// Where `panel` stands on `screen` among the others (physical pixels), once its width is known.
    pub fn left_of(panel: Panel, screen: Screen) -> Option<i32> {
        let xs = places(screen.left, screen.width, screen.scale);
        let width = PANELS.lock().unwrap()[panel.index()].1;
        (width > 0.0).then(|| xs[panel.index()])
    }

    /// Every one's left on a screen from `left`, `width` wide, at `scale`.
    fn places(left: i32, width: i32, scale: f64) -> Vec<i32> {
        let panels = *PANELS.lock().unwrap();
        let (margin, gap) = *SPACING.lock().unwrap();
        let px = |logical: f32| (f64::from(logical) * scale).round() as i32;
        arrange(left, width, px(margin), px(gap), &panels.map(|(slot, w)| (slot, px(w))))
    }

    pub(super) fn opened(panel: Panel, by_mouse: bool, rect: [i32; 4]) {
        let mut open = OPEN.lock().unwrap();
        open.retain(|(known, ..)| *known != panel.index());
        open.push((panel.index(), by_mouse, rect));
    }
    pub(super) fn moved(panel: Panel, rect: [i32; 4]) {
        if let Some(entry) = OPEN.lock().unwrap().iter_mut().find(|(known, ..)| *known == panel.index()) { entry.2 = rect; }
    }
    pub(super) fn closed(panel: Panel) { OPEN.lock().unwrap().retain(|(known, ..)| *known != panel.index()); }

    /// What the thread sees at one look.
    #[derive(Clone, Debug, Default)]
    pub struct Look {
        pub ctrl: bool,
        /// The mouse is on the top row of its screen, above where this stands.
        pub at_edge: Option<usize>,
        /// The panels the mouse opened, and whether it is on them (or on the edge right above).
        pub watched: Vec<(usize, bool)>,
    }

    #[derive(Debug, PartialEq, Eq)]
    pub enum Event { Reached(usize), Left(usize) }

    /// Turns the looks into events: a stretch of the edge counts once per arrival (Ctrl and the mouse both there; going
    /// on to another stretch counts for it), and a panel opened there closes as soon as the mouse is off it.
    #[derive(Default)]
    pub struct Watcher { fired: Option<usize>, left: Vec<usize> }

    impl Watcher {
        pub fn step(&mut self, look: &Look) -> Vec<Event> {
            let mut events = Vec::new();
            self.left.retain(|panel| look.watched.iter().any(|(watched, over)| watched == panel && !over));
            for &(panel, over) in &look.watched {
                if !over && !self.left.contains(&panel) { self.left.push(panel); events.push(Event::Left(panel)); }
            }
            match (look.ctrl, look.at_edge) {
                (true, Some(panel)) if self.fired != Some(panel) => { self.fired = Some(panel); events.push(Event::Reached(panel)); }
                (true, Some(_)) => {}
                _ => self.fired = None,
            }
            events
        }
    }

    #[cfg(windows)]
    fn read() -> Look {
        use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
            UI::{HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}, Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL}, WindowsAndMessaging::GetCursorPos}};
        let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL as i32) } < 0;
        let open: Vec<(usize, [i32; 4])> = OPEN.lock().unwrap().iter().filter(|(_, by_mouse, _)| *by_mouse).map(|(panel, _, rect)| (*panel, *rect)).collect();
        // Only Ctrl or a panel opened by the mouse make the mouse worth a look.
        if !ctrl && open.is_empty() { return Look::default(); }
        let mut point = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut point) } == 0 { return Look { ctrl, ..Default::default() }; }
        let watched = open.iter().map(|(panel, [left, top, right, bottom])| (*panel, point.x >= *left && point.x < *right && point.y >= *top && point.y < *bottom)).collect();
        let mut at_edge = None;
        if ctrl {
            let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 && point.y <= info.rcMonitor.top {
                let (mut dpi, mut unused) = (96u32, 96u32);
                unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused) };
                let scale = f64::from(dpi) / 96.0;
                let xs = places(info.rcMonitor.left, info.rcMonitor.right - info.rcMonitor.left, scale);
                let widths = PANELS.lock().unwrap().map(|(_, w)| (f64::from(w) * scale).round() as i32);
                at_edge = (0..xs.len()).find(|&i| widths[i] > 0 && point.x >= xs[i] && point.x < xs[i] + widths[i]);
            }
        }
        Look { ctrl, at_edge, watched }
    }

    #[cfg(not(windows))]
    fn read() -> Look { Look::default() }
}

/// Ctrl and the mouse reached the stretch of the top edge above `panel`.
fn reached(panel: Panel) {
    match panel {
        Panel::Terminal => crate::open_docked(),
        Panel::Now => {
            if is_open() { return; }
            let Some((prefs, language)) = crate::try_with_app_value(|app| (app.state.preferences.info_bar, app.state.language)) else { return };
            if prefs.enabled && prefs.mouse_edge { open(prefs, language, true); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use edge::{Event, Look, Watcher};

    #[test]
    fn switches_keep_one_part_on_and_ignore_unknown_ids() {
        let mut prefs = Prefs { enabled: true, values: false, system: false, ..Default::default() };
        assert!(change(&mut prefs, "infobar:clock", false));
        assert!(!prefs.clock && prefs.date);
        assert!(!change(&mut prefs, "infobar:date", false), "The last part stays on.");
        assert!(prefs.date);
        assert!(change(&mut prefs, "infobar:clock", true));
        assert!(change(&mut prefs, "infobar:mouse", false) && !prefs.mouse_edge);
        assert!(change(&mut prefs, "infobar:enabled", false) && !prefs.enabled);
        assert!(!change(&mut prefs, "infobar:weather", true));
        assert!(!change(&mut prefs, "feature:notebook", true));
    }

    #[test]
    fn the_page_shows_the_place_and_parts_only_while_it_is_on_and_the_mouse_always() {
        let bindings = crate::shortcuts::Bindings::default();
        let off = rows(&Prefs::default(), &bindings, Language::De, "");
        assert_eq!(off.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["infobar:mouse", "infobar:enabled"]);
        let on = Prefs { enabled: true, ..Default::default() };
        let found = rows(&on, &bindings, Language::De, "");
        let ids: Vec<String> = found.iter().map(|row| row.id.to_string()).collect();
        assert_eq!(ids, ["infobar:mouse", "infobar:enabled", "infobar-toggle", "", "infobar:clock", "infobar:date", "infobar:system", "infobar:values"]);
        let place = found.iter().find(|row| row.control == RowControl::Segmented).unwrap();
        assert_eq!((place.heading.as_str(), place.preference, place.value.as_str()), ("Jetzt", PreferenceKey::InfoNowSlot, "Mitte"));
        let only_date = Prefs { clock: false, values: false, system: false, ..on };
        let date = rows(&only_date, &bindings, Language::De, "").into_iter().find(|row| row.id == "infobar:date").unwrap();
        assert_eq!(date.detail.as_str(), tr(LAST_PART, Language::De));
        // Searching finds a part by its words, and leaves the shortcut to the keyboard page.
        let found = rows(&on, &bindings, Language::En, &crate::engine::parse::fold("info bar current time"));
        assert_eq!(found.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["infobar:clock"]);
    }

    #[test]
    fn older_settings_keep_what_is_still_there() {
        let read: crate::settings::Preferences = serde_json::from_str(r#"{"start-view":"entry","info-bar":{"enabled":true,"clock":false,"calendar":true,"agenda-slot":"right"}}"#).unwrap();
        assert!(read.info_bar.enabled && !read.info_bar.clock && read.info_bar.values);
        assert_eq!(read.info_bar.now_slot, Slot::Center);
        let written = serde_json::to_string(&crate::settings::Preferences { info_bar: Prefs { enabled: true, now_slot: Slot::Left, ..Default::default() }, ..Default::default() }).unwrap();
        let back: crate::settings::Preferences = serde_json::from_str(&written).unwrap();
        assert_eq!(back.info_bar.now_slot, Slot::Left);
    }

    #[test]
    fn date_and_time_read_naturally() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(date_text(date, Language::De), "Dienstag, 1. Dezember 2026");
        assert_eq!(date_text(date, Language::En), "Tuesday, December 1, 2026");
        assert_eq!(time_text(NaiveTime::from_hms_opt(7, 5, 59).unwrap()), "07:05");
    }

    #[test]
    fn things_at_the_edge_stand_at_their_places_and_side_by_side_when_they_share_one() {
        // A screen 1920 wide, 12 from the sides, 10 between.
        assert_eq!(arrange(0, 1920, 12, 10, &[(Slot::Center, 400), (Slot::Right, 700)]), [760, 1208]);
        assert_eq!(arrange(0, 1920, 12, 10, &[(Slot::Left, 400), (Slot::Left, 700)]), [12, 422]);
        assert_eq!(arrange(0, 1920, 12, 10, &[(Slot::Center, 400), (Slot::Center, 700)]), [405, 815]);
        assert_eq!(arrange(-1920, 1920, 12, 10, &[(Slot::Right, 400), (Slot::Center, 0)]), [-412, 0], "One not there takes no room.");
    }

    #[test]
    fn a_stretch_of_the_edge_counts_once_per_arrival_and_only_with_ctrl() {
        let mut watcher = Watcher::default();
        let edge = |ctrl, panel| Look { ctrl, at_edge: panel, ..Default::default() };
        assert_eq!(watcher.step(&edge(false, Some(0))), [], "Without Ctrl the edge is just an edge.");
        assert_eq!(watcher.step(&edge(true, Some(0))), [Event::Reached(0)]);
        assert_eq!(watcher.step(&edge(true, Some(0))), [], "Staying there opens nothing more.");
        assert_eq!(watcher.step(&edge(true, Some(1))), [Event::Reached(1)], "On to the terminal's stretch.");
        assert_eq!(watcher.step(&edge(true, None)), []);
        assert_eq!(watcher.step(&edge(true, Some(1))), [Event::Reached(1)], "Back again: once more.");
    }

    #[test]
    fn a_panel_opened_at_the_edge_stays_only_while_the_mouse_is_on_it() {
        let mut watcher = Watcher::default();
        let look = |watched: Vec<(usize, bool)>| Look { watched, ..Default::default() };
        assert_eq!(watcher.step(&look(vec![(0, true)])), []);
        assert_eq!(watcher.step(&look(vec![(0, false)])), [Event::Left(0)]);
        assert_eq!(watcher.step(&look(vec![(0, false)])), [], "Said once.");
        assert_eq!(Watcher::default().step(&Look::default()), [], "Opened by its shortcut it stays until Esc or a click elsewhere.");
    }

    #[test]
    fn it_comes_down_from_above_and_hides_its_top_corners_above_the_screen() {
        let screen = Screen { left: -2560, top: -200, width: 2560, height: 1440, scale: 1.5 };
        let spot = spot(screen, -1580, 600, 156, 12);
        assert_eq!((spot.start, spot.end), (-200 - 156, -200 - 12), "From all above the screen to just its top corners above.");
        assert_eq!(spot.bottom, -200 + 144);
        assert_eq!(spot.overhang(), 12);
    }
}
