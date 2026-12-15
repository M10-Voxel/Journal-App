//! F1: the device's own preferences (`j-terminal-settings.json`) and the rows of the settings window.
//!
//! **A new option** (docs/plan.md, "Neue Einstellung in F1"):
//! 1. `Preferences`: the field, and its value in `Default`.
//! 2. `PreferenceKey` (ui/settings-controls.slint): its key, at the end.
//! 3. `Preferences::field`: where it is kept, and so its control (switch, choice, number, text). The compiler asks.
//! 4. `texts::settings::GROUPS`: its page, title, description and choices.
//! 5. If needed: `Preferences::shown` (only offered while another option is set) and `App::apply_preference` in
//!    main.rs (an effect beyond drawing anew).
//!
//! Reading, setting, the row and the round-trip test follow from these; nothing else names the option.
use std::{fs, io, ops::RangeInclusive, path::Path};
use serde::{Deserialize, Serialize};
use crate::{
    engine::parse::fold, shortcuts, texts::{settings::{self as copy, tr, Text}, Language},
    PreferenceKey, RowControl, SettingsCategory, SettingsRow, SettingsWindow,
};
use slint::ComponentHandle;

/// A preference that is one of a fixed list of values, in the order its choices are written in F1.
pub trait Choices: Copy + PartialEq + 'static {
    const ORDER: &'static [Self];
}

/// A kept choice as F1 sees it: its place in the list, set by place.
pub trait Pick {
    fn place(&self) -> usize;
    fn count(&self) -> usize;
    fn pick(&mut self, place: usize) -> Option<()>;
}

impl<T: Choices> Pick for T {
    fn place(&self) -> usize { T::ORDER.iter().position(|value| value == self).unwrap_or(0) }
    fn count(&self) -> usize { T::ORDER.len() }
    fn pick(&mut self, place: usize) -> Option<()> { *self = *T::ORDER.get(place)?; Some(()) }
}

/// Where an option of F1 is kept in `Preferences`, and so how its row looks and what it takes.
pub enum Field<'a> {
    /// On or off: a switch, or two named choices (off first) when its text has choices.
    Switch(&'a mut bool),
    /// One of a list, in the order of its text's choices. A few short ones stand side by side (segments), choices with
    /// notes as cards (`texts::settings::choice_notes`), the rest open as a list.
    Choice(&'a mut dyn Pick),
    /// A whole number within its bounds: ←/→ change it, digits are typed. `unit`: the option that says what it counts
    /// (its names are the number's `choices` in its text), shown beside it; Enter changes it.
    Amount { value: &'a mut u32, bounds: RangeInclusive<u32>, unit: Option<PreferenceKey> },
    /// Typed into a field that Enter takes (the row's `id`): shown as `show` writes it, taken by `take`; refused, the
    /// row says `invalid`. An empty text is the default. `color`: a `#RRGGBB` colour (with the picker and a swatch).
    Text { id: &'static str, show: fn(&Preferences) -> String, take: fn(&mut Preferences, &str) -> Option<()>, invalid: Text, color: bool },
}

/// Up to this many choices, this long together, stand side by side in their row (the Journal app's segmented
/// control); more or longer ones open as a list.
const SEGMENTS: usize = 3;
const SEGMENT_CHARS: usize = 32;

/// How a row of choices without notes is shown: a few short ones side by side (segments), the rest as a list that
/// opens. Also for the rows of pages of their own (the email page).
pub fn choice_control(choices: &[&str]) -> RowControl {
    let short = choices.len() <= SEGMENTS && choices.iter().map(|choice| choice.chars().count()).sum::<usize>() <= SEGMENT_CHARS;
    if short { RowControl::Segmented } else { RowControl::Choice }
}

/// `#RRGGBB` (or without `#`) as its red, green and blue.
pub fn rgb_of(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.trim();
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) { return None; }
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StartView { #[default] Day, Entry }

/// How the window is laid out: side by side (form and calendar beside each other), one above the other (for a
/// screen standing upright), or chosen by the screen's width.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation { #[default] Auto, Horizontal, Vertical }

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayLanguage { #[default] Journal, German, English }

/// How the terminal opens: as a window (centred or near the top), or docked at the top edge of the screen, at its own
/// place there (`dock_slot`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TerminalStyle { #[default] Window, Docked }

/// How the terminal looks as a window (F1 → Aussehen): after Raycast, or the Journal app's journal look on lavender
/// paper, light or at night. Docked it always looks as Raycast (`Theme.look`, theme.slint).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Look { #[default] Raycast, Journal, JournalNight, Nebula }

impl Look {
    pub const ALL: [Look; 4] = [Look::Raycast, Look::Journal, Look::JournalNight, Look::Nebula];
}

impl Choices for StartView { const ORDER: &'static [Self] = &[StartView::Day, StartView::Entry]; }
impl Choices for Orientation { const ORDER: &'static [Self] = &[Orientation::Auto, Orientation::Horizontal, Orientation::Vertical]; }
impl Choices for DisplayLanguage { const ORDER: &'static [Self] = &[DisplayLanguage::Journal, DisplayLanguage::German, DisplayLanguage::English]; }
impl Choices for TerminalStyle { const ORDER: &'static [Self] = &[TerminalStyle::Window, TerminalStyle::Docked]; }
impl Choices for Look { const ORDER: &'static [Self] = &Look::ALL; }
impl Choices for crate::infobar::Slot { const ORDER: &'static [Self] = &crate::infobar::Slot::ALL; }
impl Choices for crate::drive::schedule::Moment { const ORDER: &'static [Self] = &crate::drive::schedule::MOMENTS; }

pub const NEBULA_DEFAULT_COLOR: [u8; 3] = [0xa6, 0x6c, 0xf0];
pub const NEBULA_COLOR_ROW: &str = "appearance:nebula-color";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "kebab-case")]
pub struct Preferences {
    pub start_view: StartView,
    pub center_window: bool,
    pub return_today: bool,
    pub language: DisplayLanguage,
    pub keycaps: bool,
    pub parse_titles: bool,
    pub week_numbers: bool,
    pub weekends: bool,
    pub now_line: bool,
    pub edit_notes: bool,
    /// The calendar's day column, dragged wider or narrower with the mouse (None: the theme's width).
    pub calendar_label_width: Option<u16>,
    /// The notepad beside the calendar, dragged wider at its edge (None: the theme's width).
    pub notepad_width: Option<u16>,
    /// The notepad takes the whole window (F11 or the actions); the calendar is hidden meanwhile.
    pub notepad_wide: bool,
    /// Opened again: where it was (false: the start view).
    pub reopen_stay: bool,
    /// How long it stays where it was after being hidden, in seconds or minutes (`reopen_minutes`).
    pub reopen_after: u32,
    pub reopen_minutes: bool,
    pub orientation: Orientation,
    pub day_pages: bool,
    pub day_animation: bool,
    /// F1 → Funktionen: the notebook and the views with their parts (as the app's, kept here on this device).
    pub features: crate::features::Features,
    /// The switches were changed here: from then on they are J-TerminaL's own. Until then the boards follow the app
    /// (its `board-scopes` file, which tells which views have a board).
    pub features_set: bool,
    /// F1 → Synchronisierung: when this device syncs with Google Drive by itself, and how often (`interval`).
    pub sync_moment: crate::drive::schedule::Moment,
    pub sync_minutes: u32,
    /// F1 → Info-Leiste: the bar at the top edge of the screen and what it shows.
    pub info_bar: crate::infobar::Prefs,
    /// F1 → Allgemein: the terminal as a window or docked at the top edge, and where there.
    pub style: TerminalStyle,
    pub dock_slot: crate::infobar::Slot,
    /// F1 → Allgemein → Aussehen: the window's design.
    pub look: Look,
    pub nebula_color: Option<[u8; 3]>,
    /// Nebula: the tickets of the next events above the calendar.
    pub nebula_tickets: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { start_view: StartView::Day, center_window: false, return_today: true,
            language: DisplayLanguage::Journal, keycaps: true, parse_titles: true,
            week_numbers: true, weekends: true, now_line: true, edit_notes: false, calendar_label_width: None,
            notepad_width: None, notepad_wide: false, reopen_stay: false, reopen_after: 5, reopen_minutes: true, orientation: Orientation::Auto, day_pages: false, day_animation: true,
            features: crate::features::Features::default(), features_set: false,
            sync_moment: crate::drive::schedule::Moment::Manual, sync_minutes: crate::drive::schedule::DEFAULT_MINUTES,
            info_bar: crate::infobar::Prefs::default(), style: TerminalStyle::Window, dock_slot: crate::infobar::Slot::Center,
            look: Look::Raycast, nebula_color: None, nebula_tickets: true }
    }
}

impl Preferences {
    pub fn load(path: Option<&Path>) -> io::Result<Self> {
        let Some(path) = path else { return Ok(Self::default()); };
        match fs::read(path) {
            Ok(data) => {
                let mut read: Self = serde_json::from_slice(&data)?;
                read.features = read.features.normalized();
                read.sync_minutes = read.sync_minutes.clamp(crate::drive::schedule::MIN_MINUTES, crate::drive::schedule::MAX_MINUTES);
                Ok(read)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Whether the window, hidden for `away`, opens where it was (else at the start view).
    pub fn keeps_place(&self, away: Option<std::time::Duration>) -> bool {
        let unit = if self.reopen_minutes { 60 } else { 1 };
        self.reopen_stay && away.is_some_and(|away| away.as_secs() < u64::from(self.reopen_after) * unit)
    }

    /// Nebula's primary colour as F1 writes it (`#RRGGBB`, its default while none is chosen).
    pub fn nebula_hex(&self) -> String {
        let [r, g, b] = self.nebula_color.unwrap_or(NEBULA_DEFAULT_COLOR);
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    /// Takes `#RRGGBB` (the `#` may be left out); empty goes back to the default. None: not a colour.
    pub fn set_nebula_color(&mut self, input: &str) -> Option<()> {
        self.nebula_color = if input.trim().is_empty() { None } else { Some(rgb_of(input)?) };
        Some(())
    }

    /// The design the terminal is drawn in now (`Theme.look`): its own as a window, Raycast's docked.
    pub fn effective_look(&self) -> Look {
        if self.style == TerminalStyle::Docked { Look::Raycast } else { self.look }
    }

    pub fn effective_language(&self, journal: Language) -> Language {
        match self.language { DisplayLanguage::Journal => journal, DisplayLanguage::German => Language::De, DisplayLanguage::English => Language::En }
    }

    /// Where each option of F1 is kept, and so its control and the values it takes. **The one list to extend for a new
    /// option** (its words go into `texts::settings::GROUPS`); reading, setting and its row follow from here.
    pub fn field(&mut self, key: PreferenceKey) -> Option<Field<'_>> {
        use crate::drive::schedule::{MAX_MINUTES, MIN_MINUTES};
        use {Field::*, PreferenceKey as K};
        Some(match key {
            // F1 → Allgemein
            K::TerminalStyle => Choice(&mut self.style),
            K::DockSlot => Choice(&mut self.dock_slot),
            K::WindowPosition => Switch(&mut self.center_window),
            K::Look => Choice(&mut self.look),
            K::NebulaColor => Text { id: NEBULA_COLOR_ROW, show: Self::nebula_hex, take: Self::set_nebula_color, invalid: copy::NEBULA_COLOR_ERROR, color: true },
            K::Tickets => Switch(&mut self.nebula_tickets),
            K::Language => Choice(&mut self.language),
            K::Orientation => Choice(&mut self.orientation),
            K::DayPages => Switch(&mut self.day_pages),
            K::DayAnimation => Switch(&mut self.day_animation),
            K::Keycaps => Switch(&mut self.keycaps),
            K::StartView => Choice(&mut self.start_view),
            K::ReturnToday => Switch(&mut self.return_today),
            K::Reopen => Switch(&mut self.reopen_stay),
            K::ReopenAfter => Amount { value: &mut self.reopen_after, bounds: 1..=999, unit: Some(K::ReopenUnit) },
            K::ReopenUnit => Switch(&mut self.reopen_minutes),
            // F1 → Eintragsformular, Kalender, Notizblock
            K::ParseTitles => Switch(&mut self.parse_titles),
            K::WeekNumbers => Switch(&mut self.week_numbers),
            K::Weekends => Switch(&mut self.weekends),
            K::NowLine => Switch(&mut self.now_line),
            K::NoteMode => Switch(&mut self.edit_notes),
            // Rows of their own pages: F1 → Info-Leiste (infobar.rs), F1 → Synchronisierung (drive_settings.rs)
            K::InfoNowSlot => Choice(&mut self.info_bar.now_slot),
            K::SyncMoment => Choice(&mut self.sync_moment),
            K::SyncMinutes => Amount { value: &mut self.sync_minutes, bounds: MIN_MINUTES..=MAX_MINUTES, unit: None },
            // The switches of F1 → Funktionen and Info-Leiste go by their row's id (`change_feature`).
            K::None | K::Feature => return None,
        })
    }

    /// Whether an option is offered now: some only matter while another one is set.
    pub fn shown(&self, key: PreferenceKey) -> bool {
        use PreferenceKey as K;
        match key {
            // How long it stays only matters while it stays at all.
            K::ReopenAfter | K::ReopenUnit => self.reopen_stay,
            K::DayAnimation => self.day_pages,
            // Where it docks only while it docks; the window's position and look only as a window.
            K::DockSlot => self.style == TerminalStyle::Docked,
            K::WindowPosition | K::Look => self.style != TerminalStyle::Docked,
            K::NebulaColor | K::Tickets => self.effective_look() == Look::Nebula,
            _ => true,
        }
    }

    /// An option's value as its row has it: a switch's 0 or 1, a choice's place, the number.
    pub fn index(&self, key: PreferenceKey) -> i32 {
        let mut copy = *self;
        match copy.field(key) {
            Some(Field::Switch(on)) => i32::from(*on),
            Some(Field::Choice(choice)) => choice.place() as i32,
            Some(Field::Amount { value, .. }) => i32::try_from(*value).unwrap_or(i32::MAX),
            Some(Field::Text { .. }) | None => 0,
        }
    }

    /// Sets an option from its row (`index` as `Preferences::index` gives it). None: not one of its values.
    pub fn change(&mut self, key: PreferenceKey, index: i32) -> Option<()> {
        match self.field(key)? {
            Field::Switch(on) => *on = match index { 0 => false, 1 => true, _ => return None },
            Field::Choice(choice) => choice.pick(usize::try_from(index).ok()?)?,
            Field::Amount { value, bounds, .. } => *value = u32::try_from(index).ok().filter(|n| bounds.contains(n))?,
            Field::Text { .. } => return None,
        }
        Some(())
    }

    /// The option that says what a number counts (`Field::Amount`'s unit).
    pub fn unit(&self, key: PreferenceKey) -> Option<PreferenceKey> {
        match Self::default().field(key) { Some(Field::Amount { unit, .. }) => unit, _ => None }
    }

    /// Whether an option differs from its default (a number also by its unit).
    pub fn differs(&self, key: PreferenceKey) -> bool {
        let default = Self::default();
        let mut copy = *self;
        let own = match copy.field(key) {
            Some(Field::Text { show, .. }) => show(self) != show(&default),
            _ => self.index(key) != default.index(key),
        };
        own || self.unit(key).is_some_and(|unit| self.index(unit) != default.index(unit))
    }

    /// An option back to its default (a number with its unit; a text by taking it empty). None: not an option.
    pub fn reset(&mut self, key: PreferenceKey) -> Option<()> {
        let default = Self::default();
        match self.field(key)? {
            Field::Text { take, .. } => take(self, "")?,
            _ => self.change(key, default.index(key))?,
        }
        if let Some(unit) = self.unit(key) { self.change(unit, default.index(unit))?; }
        Some(())
    }

    /// Sets an option typed into its field; refused, what its row says.
    pub fn change_text(&mut self, key: PreferenceKey, input: &str) -> Result<(), Text> {
        let Some(Field::Text { take, invalid, .. }) = self.field(key) else { return Err(copy::WRITE_ERROR) };
        take(self, input).ok_or(invalid)
    }

    /// The option whose text field is the row `id` (`Field::Text`).
    pub fn text_option(id: &str) -> Option<PreferenceKey> {
        copy::GROUPS.iter().flat_map(|group| group.options).map(|option| option.key)
            .find(|key| matches!(Self::default().field(*key), Some(Field::Text { id: known, .. }) if known == id))
    }

    /// The row of an option as it is kept now, with its words: `choices` (a choice's values, a switch's two names, a
    /// number's units) and `notes` under them (then shown as cards).
    pub fn row(&self, key: PreferenceKey, title: &str, detail: &str, choices: &[&str], notes: &[&str]) -> SettingsRow {
        let index = self.index(key);
        let names = crate::strings(choices.iter().map(|choice| choice.to_string()));
        let row = SettingsRow { preference: key, action: title.into(), detail: detail.into(), index, changed: self.differs(key), ..Default::default() };
        let mut copy = *self;
        match copy.field(key) {
            Some(Field::Amount { bounds, unit, .. }) => SettingsRow {
                control: RowControl::Amount, value: index.to_string().into(),
                minimum: i32::try_from(*bounds.start()).unwrap_or(1), maximum: i32::try_from(*bounds.end()).unwrap_or(i32::MAX),
                unit_key: unit.unwrap_or(PreferenceKey::None), unit: unit.map_or(0, |unit| self.index(unit)), choices: names, ..row },
            Some(Field::Text { id, show, color, .. }) => {
                let value = show(self);
                let swatch = rgb_of(&value).filter(|_| color).map_or_else(Default::default, |[r, g, b]| slint::Color::from_rgb_u8(r, g, b));
                SettingsRow { control: RowControl::Text, id: id.into(), value: value.into(), color_field: color, swatch, ..row }
            }
            Some(Field::Switch(_)) if choices.is_empty() => SettingsRow { control: RowControl::Toggle, ..row },
            _ => {
                let control = if !notes.is_empty() { RowControl::Cards } else { choice_control(choices) };
                SettingsRow { control, value: choices.get(index as usize).copied().unwrap_or_default().into(), choices: names,
                    notes: crate::strings(notes.iter().map(|note| note.to_string())), ..row }
            }
        }
    }
}

/// Replace the complete configuration only after serialization and writing have succeeded.
pub fn write_json(path: &Path, values: &impl Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(values)?;
    if let Some(directory) = path.parent() { fs::create_dir_all(directory)?; }
    let scratch = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    if let Err(error) = fs::write(&scratch, bytes).and_then(|()| fs::rename(&scratch, path)) {
        let _ = fs::remove_file(scratch);
        return Err(error);
    }
    Ok(())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Page { #[default] General, Keyboard, Entry, Calendar, Notebook, Features, InfoBar, Activities, Values, Sync, Mail }
const PAGES: [Page; 11] = [Page::General, Page::Keyboard, Page::Entry, Page::Calendar, Page::Notebook, Page::Features, Page::InfoBar, Page::Activities, Page::Values, Page::Sync, Page::Mail];

impl Page {
    /// The page of the period data it shows (its own panel instead of options).
    pub fn period(self) -> Option<crate::period_settings::Page> {
        match self { Page::Activities => Some(crate::period_settings::Page::Activities), Page::Values => Some(crate::period_settings::Page::Values), _ => None }
    }
}

#[derive(Default)]
pub struct Location { pub page: Page, pub query: String }

pub struct Navigation { locations: Vec<Location>, current: usize }
impl Default for Navigation {
    fn default() -> Self { Self { locations: vec![Location::default()], current: 0 } }
}
impl Navigation {
    pub fn location(&self) -> &Location { &self.locations[self.current] }
    pub fn search(&mut self, text: &str) { self.locations[self.current].query = text.to_owned(); }
    pub fn back(&self) -> bool { self.current > 0 }
    pub fn forward(&self) -> bool { self.current + 1 < self.locations.len() }
    pub fn visit(&mut self, index: i32) {
        let Some(&page) = PAGES.get(index as usize) else { return };
        if self.location().page == page && self.location().query.is_empty() { return; }
        self.locations.truncate(self.current + 1);
        self.locations.push(Location { page, query: String::new() });
        self.current += 1;
    }
    pub fn travel(&mut self, forward: bool) {
        if forward && self.forward() { self.current += 1; }
        if !forward && self.back() { self.current -= 1; }
    }
}

pub fn icon(window: &SettingsWindow, name: &str, size: f32) -> slint::Image {
    let px = (size * window.window().scale_factor()).round().max(1.0) as u32;
    crate::raster_icon(name, px)
}

pub fn categories(window: &SettingsWindow, language: Language) -> slint::ModelRc<SettingsCategory> {
    let theme = window.global::<crate::Theme>();
    PAGES.iter().map(|page| {
        let (name, description, symbol) = page.copy();
        SettingsCategory { name: tr(name, language).into(), description: tr(description, language).into(),
            icon: icon(window, symbol, theme.get_settings_icon_size()),
            hero_icon: icon(window, symbol, theme.get_settings_hero_symbol()) }
    }).collect::<Vec<_>>().as_slice().into()
}

pub fn rows(location: &Location, prefs: &Preferences, bindings: &shortcuts::Bindings, language: Language) -> Vec<SettingsRow> {
    let query = fold(location.query.trim());
    let searching = !query.is_empty();
    let mut rows = Vec::new();
    if location.page == Page::General && !searching {
        rows.push(SettingsRow { control: RowControl::Featured, id: "window-toggle".into(), action: tr(copy::GLOBAL_KEY, language).into(),
            detail: tr(copy::GLOBAL_DETAIL, language).into(), value: shortcuts::keys(bindings, "window-toggle", language).into(),
            changed: bindings.system_hotkey() != bindings.default_system_hotkey(), starts_group: true, ..Default::default() });
    }
    for group in copy::GROUPS.iter().filter(|group| searching || group.page == location.page) {
        let page = tr(group.page.copy().0, language);
        let heading = tr(group.heading, language);
        let mut first = true;
        for option in group.options.iter().filter(|option| prefs.shown(option.key)) {
            let (title, detail) = (tr(option.title, language), tr(option.detail, language));
            let choices: Vec<_> = option.choices.iter().map(|t| tr(*t, language)).collect();
            let notes: Vec<_> = copy::choice_notes(option.key).iter().map(|t| tr(*t, language)).collect();
            if searching && !matches(&query, &format!("{page} {heading} {title} {detail} {} {}", choices.join(" "), notes.join(" "))) { continue; }
            rows.push(SettingsRow { starts_group: first, heading: if first { found_heading(searching, page, heading) } else { Default::default() },
                ..prefs.row(option.key, title, detail, &choices, &notes) });
            first = false;
        }
    }
    if location.page == Page::Features || searching { rows.extend(feature_rows(&prefs.features, language, &query)); }
    if location.page == Page::InfoBar || searching { rows.extend(crate::infobar::rows(&prefs.info_bar, bindings, language, &query)); }
    if location.page == Page::Keyboard || searching {
        rows.extend(shortcuts::rows(bindings, language, &location.query).into_iter().map(|row| SettingsRow {
            starts_group: !row.heading.is_empty(), heading: row.heading.into(), id: row.id.into(),
            action: row.action.into(), value: row.keys.into(), changed: row.changed,
            control: if row.id.is_empty() { RowControl::Fixed } else { RowControl::Shortcut }, ..Default::default()
        }));
    }
    rows
}

/// Whether `words` have every term of the (folded) search `query`.
pub fn matches(query: &str, words: &str) -> bool {
    let haystack = fold(words);
    query.split_whitespace().all(|term| haystack.contains(term))
}

/// The heading over a group: searching, it also names its page ("Allgemein · Darstellung"), as the results come from
/// all pages.
pub fn found_heading(searching: bool, page: &str, heading: &str) -> slint::SharedString {
    match (searching, heading.is_empty()) {
        (false, _) => heading.into(),
        (true, true) => page.into(),
        (true, false) => format!("{page} · {heading}").into(),
    }
}

/// One switch of F1 → Funktionen (by its id, `change_feature`).
struct FeatureSwitch<'a> {
    id: String,
    title: &'a str,
    detail: &'a str,
    on: bool,
    /// A part of a view: a tick box under its view's switch.
    part: bool,
    /// What cannot be switched now (the calendar, the last view on, a view's last part): muted.
    locked: bool,
}

impl FeatureSwitch<'_> {
    /// Its row, `first` in its group under `heading`.
    fn row(&self, heading: slint::SharedString, first: bool) -> SettingsRow {
        SettingsRow { preference: PreferenceKey::Feature, control: if self.part { RowControl::Check } else { RowControl::Toggle },
            id: self.id.as_str().into(), starts_group: first, heading: if first { heading } else { Default::default() },
            action: self.title.into(), detail: self.detail.into(), index: self.on.into(), disabled: self.locked, ..Default::default() }
    }
}

/// The switches of F1 → Funktionen, as the app's `FeatureSettings`: the calendar (always on) and the notebook, then each
/// view with its switch and, while it is on, its parts as tick boxes. What cannot be switched off now is muted.
/// `query`: only the switches whose words have it (searching all pages).
fn feature_rows(features: &crate::features::Features, language: Language, query: &str) -> Vec<SettingsRow> {
    use crate::features::{modules_of, View};
    let mut rows = Vec::new();
    let page = tr(Page::Features.copy().0, language);
    let fits = |words: &str| query.is_empty() || matches(query, &format!("{page} {words}"));
    let searching = !query.is_empty();
    for (id, (title, detail), on, locked) in [("calendar", copy::FEATURE_CALENDAR, true, true), ("notebook", copy::FEATURE_NOTEBOOK, features.notebook, false)] {
        let (title, detail) = (tr(title, language), tr(detail, language));
        if !fits(&format!("{title} {detail}")) { continue; }
        let switch = FeatureSwitch { id: format!("feature:{id}"), title, detail, on, part: false, locked };
        rows.push(switch.row(found_heading(searching, page, ""), rows.is_empty()));
    }
    let last = features.views_on().len() == 1;
    for view in View::ALL {
        let on = features.is_on(view);
        let name = tr(copy::view_name(view), language);
        let (title, detail) = (tr(copy::view_title(view), language), if last && on { tr(copy::LAST_VIEW, language) } else { tr(copy::VIEW_DETAIL, language) });
        let mut first = true;
        if fits(&format!("{name} {title} {detail}")) {
            let switch = FeatureSwitch { id: format!("feature:{}", view.key()), title, detail, on, part: false, locked: last && on };
            rows.push(switch.row(found_heading(searching, page, name), true));
            first = false;
        }
        if !on { continue; }
        let parts_on = modules_of(view).filter(|module| features.has(view, *module)).count();
        for module in modules_of(view) {
            let has = features.has(view, module);
            let only = has && parts_on == 1;
            let (title, detail) = copy::module_text(module, view);
            let (title, detail) = (tr(title, language), if only { tr(copy::LAST_PART, language) } else { tr(detail, language) });
            if !fits(&format!("{name} {title} {detail}")) { continue; }
            let switch = FeatureSwitch { id: format!("feature:{}:{}", view.key(), module.key()), title, detail, on: has, part: true, locked: only };
            rows.push(switch.row(found_heading(searching, page, name), first));
            first = false;
        }
    }
    rows
}

/// A switch of F1 → Funktionen by its id; false when it changes nothing (the last view, a view's last part).
pub fn change_feature(features: &mut crate::features::Features, id: &str, on: bool) -> bool {
    use crate::features::{Module, View};
    let mut parts = id.strip_prefix("feature:").unwrap_or_default().split(':');
    let next = match (parts.next(), parts.next()) {
        (Some("notebook"), None) => crate::features::Features { notebook: on, ..*features },
        (Some(view), module) => {
            let Some(view) = View::ALL.into_iter().find(|known| known.key() == view) else { return false };
            match module.map(Module::from_key) {
                None => features.with_view(view, on),
                Some(Some(module)) => features.with_module(view, module, on),
                Some(None) => return false,
            }
        }
        _ => return false,
    };
    let changed = next != *features;
    *features = next;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn all_controls_round_trip_in_an_older_profile() {
        let path = std::env::temp_dir().join(format!("j-terminal-preferences-{}.json", uuid::Uuid::new_v4()));
        assert_eq!(Preferences::load(Some(&path)).unwrap(), Preferences::default());
        fs::write(&path, br#"{"hide-on-blur":false,"save-delay":"two-seconds","start-view":"entry"}"#).unwrap();
        let mut prefs = Preferences::load(Some(&path)).unwrap();
        assert_eq!(prefs, Preferences { start_view: StartView::Entry, ..Default::default() });
        for key in all_keys() {
            // What it takes and what it refuses, by where it is kept.
            let (taken, refused): (Vec<i32>, Vec<i32>) = match prefs.field(key).unwrap() {
                Field::Switch(_) => (vec![0, 1], vec![-1, 2]),
                Field::Choice(choice) => ((0..choice.count() as i32).collect(), vec![-1, choice.count() as i32]),
                Field::Amount { bounds, .. } => {
                    let (low, high) = (*bounds.start() as i32, *bounds.end() as i32);
                    (vec![low, (low + high) / 2, high], vec![low - 1, high + 1])
                }
                Field::Text { .. } => (vec![], vec![0, 1]),
            };
            for index in taken {
                prefs.change(key, index).unwrap();
                assert_eq!(prefs.index(key), index, "{key:?}");
            }
            let previous = prefs;
            for index in refused { assert!(prefs.change(key, index).is_none(), "{key:?} {index}"); }
            assert_eq!(prefs, previous);
        }
        prefs.calendar_label_width = Some(210);
        prefs.set_nebula_color("#49b9a5").unwrap();
        write_json(&path, &prefs).unwrap();
        assert_eq!(Preferences::load(Some(&path)).unwrap(), prefs);
        fs::remove_file(path).unwrap();
    }

    /// The options of F1 → Info-Leiste and Synchronisierung, whose rows those pages make (with their choices' count).
    const ELSEWHERE: [(PreferenceKey, usize); 3] = [
        (PreferenceKey::InfoNowSlot, crate::infobar::SLOTS.len()),
        (PreferenceKey::SyncMoment, crate::texts::sync::MOMENTS.len()),
        (PreferenceKey::SyncMinutes, 0),
    ];

    /// Every option: those of `GROUPS`, the units of their numbers, and those of other pages.
    fn all_keys() -> Vec<PreferenceKey> {
        let prefs = Preferences::default();
        copy::GROUPS.iter().flat_map(|group| group.options).flat_map(|option| [Some(option.key), prefs.unit(option.key)])
            .flatten().chain(ELSEWHERE.iter().map(|(key, _)| *key)).collect()
    }

    /// How many values an option takes from its row's words (a choice's, a switch's two).
    fn values(key: PreferenceKey) -> usize {
        match Preferences::default().field(key) {
            Some(Field::Switch(_)) => 2,
            Some(Field::Choice(choice)) => choice.count(),
            _ => 0,
        }
    }

    #[test]
    fn every_option_is_kept_once_and_has_its_words() {
        let keys = all_keys();
        for (i, key) in keys.iter().enumerate() { assert!(!keys[..i].contains(key), "{key:?} twice."); }
        let mut prefs = Preferences::default();
        let named = copy::GROUPS.iter().flat_map(|group| group.options).map(|option| (option.key, option.choices.len()));
        for (key, choices) in named.chain(ELSEWHERE) {
            // A number's words name its unit's values.
            let units = prefs.unit(key).map_or(0, values);
            let fits = match prefs.field(key).unwrap_or_else(|| panic!("{key:?} is kept nowhere.")) {
                Field::Switch(_) => choices == 0 || choices == 2,
                Field::Choice(choice) => choices == choice.count(),
                Field::Amount { .. } => choices == units,
                Field::Text { .. } => choices == 0,
            };
            assert!(fits, "{key:?}: its words have {choices} choices.");
        }
        for option in copy::GROUPS.iter().flat_map(|group| group.options) {
            assert!(option.title.iter().all(|title| !title.is_empty()), "{:?}", option.key);
            assert!(option.choices.iter().flatten().all(|choice| !choice.is_empty()), "{:?}", option.key);
        }
        assert!(prefs.field(PreferenceKey::Feature).is_none() && prefs.field(PreferenceKey::None).is_none());
    }

    #[test]
    fn a_typed_option_is_taken_or_says_why_not() {
        let mut prefs = Preferences::default();
        assert_eq!(Preferences::text_option(NEBULA_COLOR_ROW), Some(PreferenceKey::NebulaColor));
        assert_eq!(Preferences::text_option("drive:client"), None, "The sync page's fields are its own.");
        assert_eq!(prefs.change_text(PreferenceKey::NebulaColor, " 49b9a5 "), Ok(()));
        assert_eq!((prefs.nebula_color, prefs.nebula_hex().as_str()), (Some([0x49, 0xb9, 0xa5]), "#49B9A5"));
        assert_eq!(prefs.change_text(PreferenceKey::NebulaColor, "#abc"), Err(copy::NEBULA_COLOR_ERROR));
        assert_eq!(prefs.nebula_color, Some([0x49, 0xb9, 0xa5]), "Refused, the colour stays.");
        assert_eq!(prefs.change_text(PreferenceKey::NebulaColor, ""), Ok(()));
        assert_eq!(prefs.nebula_color, None);
        assert!(prefs.change_text(PreferenceKey::Look, "1").is_err(), "A choice is not typed.");
        // Its row: only with Nebula's look, a field with the colour, right after the look.
        let general = Location::default();
        let bindings = shortcuts::Bindings::default();
        let keys = |prefs: &Preferences| rows(&general, prefs, &bindings, Language::De).into_iter().map(|row| row.preference).collect::<Vec<_>>();
        assert!(!keys(&prefs).contains(&PreferenceKey::NebulaColor));
        prefs.look = Look::Nebula;
        let found = keys(&prefs);
        let look = found.iter().position(|key| *key == PreferenceKey::Look).unwrap();
        assert_eq!(found[look + 1], PreferenceKey::NebulaColor);
        let color = rows(&general, &prefs, &bindings, Language::De).into_iter().find(|row| row.preference == PreferenceKey::NebulaColor).unwrap();
        assert_eq!((color.control, color.id.as_str(), color.value.as_str()), (RowControl::Text, NEBULA_COLOR_ROW, "#A66CF0"));
        prefs.style = TerminalStyle::Docked;
        assert!(!keys(&prefs).contains(&PreferenceKey::NebulaColor), "Docked, it looks as Raycast.");
    }

    #[test]
    fn found_options_name_their_page_and_group() {
        let bindings = shortcuts::Bindings::default();
        let found = |query: &str| rows(&Location { query: query.into(), ..Default::default() }, &Preferences::default(), &bindings, Language::De);
        let language = found("Anzeigesprache");
        assert_eq!((language.len(), language[0].heading.as_str()), (1, "Allgemein · Darstellung"));
        let titles = found("Angaben Titel erkennen");
        assert_eq!((titles[0].preference, titles[0].heading.as_str()), (PreferenceKey::ParseTitles, "Eintragsformular"));
        let week = found("Woche Notiz");
        let first = week.iter().find(|row| row.id.starts_with("feature:week")).unwrap();
        assert_eq!((first.starts_group, first.heading.as_str()), (true, "Funktionen · Woche"));
        // On its page the group says only its own name.
        let general = rows(&Location::default(), &Preferences::default(), &bindings, Language::De);
        let headings: Vec<_> = general.iter().filter(|row| !row.heading.is_empty()).map(|row| row.heading.as_str()).collect();
        assert_eq!(headings, ["Design", "Fenster", "Darstellung", "Öffnen"]);
    }

    #[test]
    fn the_nebula_tickets_can_be_switched_off() {
        let location = Location { page: Page::General, query: String::new() };
        let mut prefs = Preferences::default();
        let bindings = shortcuts::Bindings::default();
        assert!(!rows(&location, &prefs, &bindings, Language::De).iter().any(|row| row.preference == PreferenceKey::Tickets), "Only in Nebula.");
        prefs.look = Look::Nebula;
        let shown = rows(&location, &prefs, &bindings, Language::De);
        let at = shown.iter().position(|row| row.preference == PreferenceKey::Tickets).unwrap();
        assert_eq!(shown[at - 1].id, NEBULA_COLOR_ROW, "Beside the Nebula colour.");
        assert_eq!((shown[at].control, shown[at].index), (RowControl::Toggle, 1));
        assert!(prefs.change(PreferenceKey::Tickets, 0).is_some() && !prefs.nebula_tickets);
        let found = rows(&Location { page: Page::Keyboard, query: "Tickets".into() }, &prefs, &bindings, Language::De);
        assert!(found.iter().any(|row| row.preference == PreferenceKey::Tickets && row.starts_group && row.index == 0));
    }

    #[test]
    fn the_feature_switches_follow_the_apps_rules() {
        use crate::features::{Module, View};
        let mut features = crate::features::Features::default();
        let location = Location { page: Page::Features, query: String::new() };
        let prefs = Preferences::default();
        let rows = rows(&location, &prefs, &shortcuts::Bindings::default(), Language::De);
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids[..5], ["feature:calendar", "feature:notebook", "feature:day", "feature:day:title", "feature:day:entries"]);
        // As the app: the calendar always on (muted), a view's parts as tick boxes.
        let row = |rows: &[SettingsRow], id: &str| rows.iter().find(|row| row.id == id).cloned().unwrap();
        let calendar = row(&rows, "feature:calendar");
        assert_eq!((calendar.control, calendar.index, calendar.disabled), (RowControl::Toggle, 1, true));
        assert!(!row(&rows, "feature:day").disabled);
        assert_eq!(row(&rows, "feature:day:title").control, RowControl::Check);
        // Only the day left, with only its title: neither can be switched off, and say so.
        let mut alone = features;
        for view in View::ALL { alone = alone.with_view(view, view == View::Day); }
        for module in crate::features::modules_of(View::Day) { alone = alone.with_module(View::Day, module, module == Module::Title); }
        let only = super::rows(&location, &Preferences { features: alone, ..prefs }, &shortcuts::Bindings::default(), Language::De);
        let (day, title) = (row(&only, "feature:day"), row(&only, "feature:day:title"));
        assert!(day.disabled && title.disabled && !row(&only, "feature:day:entries").disabled);
        assert_eq!((day.detail.as_str(), title.detail.as_str()), (copy::LAST_VIEW[0], copy::LAST_PART[0]));
        assert!(!ids.contains(&"feature:day:evaluation"), "A day has no evaluation.");
        assert!(ids.contains(&"feature:year:board"));
        assert!(change_feature(&mut features, "feature:week:entries", true));
        assert!(features.has(View::Week, Module::Entries));
        assert!(change_feature(&mut features, "feature:month", false));
        assert!(!features.is_on(View::Month));
        assert!(!change_feature(&mut features, "feature:month:note", false) || !features.is_on(View::Month));
        assert!(change_feature(&mut features, "feature:notebook", false) && !features.notebook);
        assert!(!change_feature(&mut features, "feature:unknown", true));
        // Searching finds them by the view and the part.
        let found = super::rows(&Location { page: Page::General, query: "Woche Notiz".into() }, &prefs, &shortcuts::Bindings::default(), Language::De);
        assert!(found.iter().any(|row| row.id == "feature:week:note"));
    }

    #[test]
    fn the_look_is_the_windows_own_and_raycasts_docked() {
        let mut prefs = Preferences { look: Look::JournalNight, ..Default::default() };
        assert_eq!(prefs.effective_look(), Look::JournalNight);
        let general = Location::default();
        let bindings = shortcuts::Bindings::default();
        let look = |prefs: &Preferences| rows(&general, prefs, &bindings, Language::De).into_iter().find(|row| row.preference == PreferenceKey::Look);
        assert_eq!(look(&prefs).map(|row| row.value.to_string()).as_deref(), Some("Journal (Nacht)"));
        prefs.style = TerminalStyle::Docked;
        assert_eq!(prefs.effective_look(), Look::Raycast, "Docked: always Raycast.");
        assert!(look(&prefs).is_none(), "Docked, the look is not offered.");
        // Kept in the profile by name.
        let json = serde_json::to_string(&Preferences { look: Look::Journal, ..Default::default() }).unwrap();
        assert!(json.contains(r#""look":"journal""#));
    }

    #[test]
    fn the_view_is_kept_for_the_time_set() {
        use std::time::Duration;
        let mut prefs = Preferences::default();
        assert!(!prefs.keeps_place(Some(Duration::from_secs(1))), "At first it opens at the start view.");
        prefs.reopen_stay = true;
        assert!(prefs.keeps_place(Some(Duration::from_secs(299))) && !prefs.keeps_place(Some(Duration::from_secs(300))), "Five minutes.");
        prefs.reopen_minutes = false;
        prefs.reopen_after = 20;
        assert!(prefs.keeps_place(Some(Duration::from_secs(19))) && !prefs.keeps_place(Some(Duration::from_secs(20))));
        assert!(!prefs.keeps_place(None), "Never hidden: the start view.");
        // The time and its unit are offered only while it stays.
        let general = Location::default();
        let bindings = shortcuts::Bindings::default();
        let keys = |prefs: &Preferences| rows(&general, prefs, &bindings, Language::De).into_iter().map(|row| row.preference).collect::<Vec<_>>();
        assert!(keys(&prefs).contains(&PreferenceKey::ReopenAfter));
        let amount = rows(&general, &prefs, &bindings, Language::De).into_iter().find(|row| row.preference == PreferenceKey::ReopenAfter).unwrap();
        assert_eq!((amount.control, amount.value.as_str(), amount.minimum, amount.maximum), (RowControl::Amount, "20", 1, 999));
        // Its unit in the same row, as the number's segments.
        let units: Vec<String> = amount.choices.iter().map(|name| name.to_string()).collect();
        assert_eq!((amount.unit_key, amount.unit, units), (PreferenceKey::ReopenUnit, 0, vec!["Sekunden".to_string(), "Minuten".to_string()]));
        assert!(!keys(&prefs).contains(&PreferenceKey::ReopenUnit), "No row of its own.");
        prefs.reopen_stay = false;
        assert!(!keys(&prefs).contains(&PreferenceKey::ReopenAfter));
    }

    #[test]
    fn each_option_gets_the_control_the_app_has() {
        let bindings = shortcuts::Bindings::default();
        let prefs = Preferences { reopen_stay: true, ..Default::default() };
        let general = rows(&Location::default(), &prefs, &bindings, Language::De);
        let control = |key| general.iter().find(|row| row.preference == key).map(|row| row.control);
        // A few short values side by side, a switch with two names too; a plain switch stays one.
        assert_eq!(control(PreferenceKey::Language), Some(RowControl::Segmented));
        assert_eq!(control(PreferenceKey::Reopen), Some(RowControl::Segmented));
        assert_eq!(control(PreferenceKey::Keycaps), Some(RowControl::Toggle));
        // The designs as cards with what each is.
        let look = general.iter().find(|row| row.preference == PreferenceKey::Look).unwrap();
        assert_eq!((look.control, look.choices.row_count(), look.notes.row_count()), (RowControl::Cards, 4, 4));
        assert_eq!(look.notes.row_data(3).unwrap().as_str(), "Terminalleisten, marmorierte Karten");
        // Searching finds a design by what its card says.
        let found = rows(&Location { query: "Handschrift".into(), ..Default::default() }, &prefs, &bindings, Language::De);
        assert_eq!(found.iter().map(|row| row.preference).collect::<Vec<_>>(), [PreferenceKey::Look]);
        // Too many or too long values stay a list.
        let long = prefs.row(PreferenceKey::SyncMoment, "", "", &["Beim Öffnen", "Beim Schließen", "Alle paar Minuten"], &[]);
        assert_eq!(long.control, RowControl::Choice);
        // The colour field shows its colour.
        let nebula = Preferences { look: Look::Nebula, ..prefs };
        let color = rows(&Location::default(), &nebula, &bindings, Language::De).into_iter().find(|row| row.preference == PreferenceKey::NebulaColor).unwrap();
        let [r, g, b] = NEBULA_DEFAULT_COLOR;
        assert_eq!((color.color_field, color.swatch), (true, slint::Color::from_rgb_u8(r, g, b)));
    }

    #[test]
    fn delete_puts_an_option_back_as_it_was_at_first() {
        let first = Preferences::default();
        let mut prefs = Preferences { reopen_stay: true, reopen_after: 20, reopen_minutes: false, look: Look::Nebula, ..first };
        prefs.set_nebula_color("#49b9a5").unwrap();
        for key in [PreferenceKey::Reopen, PreferenceKey::ReopenAfter, PreferenceKey::Look, PreferenceKey::NebulaColor] {
            assert!(prefs.differs(key), "{key:?}");
        }
        assert!(!prefs.differs(PreferenceKey::Language));
        prefs.reopen_after = first.reopen_after;
        assert!(prefs.differs(PreferenceKey::ReopenAfter), "The same number in seconds is not the default.");
        prefs.reset(PreferenceKey::ReopenAfter).unwrap();
        assert_eq!((prefs.reopen_after, prefs.reopen_minutes, prefs.reopen_stay), (first.reopen_after, first.reopen_minutes, true));
        prefs.reset(PreferenceKey::NebulaColor).unwrap();
        assert_eq!((prefs.nebula_color, prefs.differs(PreferenceKey::NebulaColor)), (None, false));
        prefs.reset(PreferenceKey::Look).unwrap();
        prefs.reset(PreferenceKey::Reopen).unwrap();
        assert_eq!(prefs, first);
        assert!(prefs.reset(PreferenceKey::Feature).is_none(), "The feature switches go by their id.");
        // Its row says so (Entf then shows).
        let changed = Preferences { look: Look::Journal, ..first }.row(PreferenceKey::Look, "", "", &["a", "b", "c", "d"], &[]);
        assert!(changed.changed);
    }

    #[test]
    fn back_and_forward_restore_search_and_a_new_visit_discards_the_forward_branch() {
        let mut nav = Navigation::default();
        nav.search("montag");
        nav.visit(Page::Calendar as i32);
        nav.visit(Page::Keyboard as i32);
        nav.travel(false);
        assert_eq!(nav.location().page, Page::Calendar);
        nav.travel(false);
        assert_eq!(nav.location().query, "montag");
        nav.travel(true);
        nav.visit(Page::Notebook as i32);
        assert!(!nav.forward());
        assert_eq!(nav.location().page, Page::Notebook);
    }

    #[test]
    fn search_covers_both_languages_and_all_categories_without_duplicating_the_featured_key() {
        let bindings = shortcuts::Bindings::default();
        for (lang, query) in [(Language::De, "Wochennummer"), (Language::En, "week number")] {
            let location = Location { query: query.into(), ..Default::default() };
            let found = rows(&location, &Preferences::default(), &bindings, lang);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].preference, PreferenceKey::WeekNumbers);
            assert!(found[0].starts_group);
        }
        for query in ["Ctrl+Alt+Space", "Globales Tastenkürzel", "Tasta ausblenden"] {
            let hotkey = Location { query: query.into(), ..Default::default() };
            assert_eq!(rows(&hotkey, &Preferences::default(), &bindings, Language::De).iter().filter(|row| row.id == "window-toggle").count(), 1);
        }
    }
}
