//! What the info panel "Jetzt" at the top edge shows from the journal (infobar.rs): today's values. Read from the same
//! warm data as the window's own day view.
use super::*;

impl Form {
    /// Today's rating and values as the day view's dials show them (only those switched on in F1 → Funktionen).
    pub fn today_dials(&mut self) -> Vec<crate::day_view::Dial> {
        let date = self.today;
        let now = if self.fixed_clock { self.clock_ms } else { day_pane::Ctx::clock() };
        let features = self.preferences.features;
        let cx = day_pane::Ctx { store: self.journal.as_mut().map(|journal| &mut journal.store), snapshot: self.snapshot.as_mut(), date, today: date,
            language: self.language, now, page: day_pane::Page::Combined, view: crate::features::View::Day, features };
        DayPane::default().view(&cx).rows.into_iter()
            .find(|row| row.kind == crate::day_view::RowKind::Dials).map(|row| row.dials).unwrap_or_default()
    }

    pub fn day_page(&self) -> day_pane::Page {
        use crate::features::{Module, View};
        let on = |m| self.preferences.features.has(View::Day, m);
        if !self.preferences.day_pages || self.view != View::Day
            || ![Module::Title, Module::Note, Module::Entries].into_iter().any(on)
            || ![Module::Rating, Module::Scales, Module::Activities].into_iter().any(on) {
            day_pane::Page::Combined
        } else if self.values_page { day_pane::Page::Chart } else { day_pane::Page::Entries }
    }

    pub fn turn_day(&mut self, values: bool) -> Effect {
        if self.day_page() == day_pane::Page::Combined || self.values_page == values
            || self.pane.edit.is_some() || self.pane.side.is_some() || self.searching()
            || self.options.is_some() || self.entry_open || self.notepad_modal() { return Effect::default(); }
        self.browse = None;
        self.values_page = values;
        self.pane.reset();
        let effect = if values {
            let out = self.with_pane(|pane, cx| pane.enter(cx));
            self.pane_effect(out)
        } else { Effect { focus: Some(Pane::Search), ..Effect::default() } };
        Effect { turn_page: true, ..effect }
    }

    /// The features the day view works with: with the terminal docked at the top, a day shows one part at a time
    /// (`DockPart`): its entries (no values, no checklist, as the panel "Jetzt" has them), or only the rating and the
    /// day values, or only the activities. What F1 switched off stays off.
    pub(super) fn pane_features(&self) -> crate::features::Features {
        use crate::features::{Module, View};
        let features = self.preferences.features;
        let off: &[Module] = match self.day_page() {
            day_pane::Page::Chart => &[Module::Title, Module::Entries, Module::Note],
            day_pane::Page::Entries => &[Module::Rating, Module::Scales, Module::Activities],
            day_pane::Page::Combined if self.preferences.style != crate::settings::TerminalStyle::Docked => return features,
            day_pane::Page::Combined => match self.dock_part {
                DockPart::Entries => &[Module::Rating, Module::Scales, Module::Activities],
                DockPart::Values => &[Module::Title, Module::Entries, Module::Activities, Module::Note],
                DockPart::Activities => &[Module::Title, Module::Entries, Module::Rating, Module::Scales, Module::Note],
            },
        };
        off.iter().fold(features, |features, module| features.with_module(View::Day, *module, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repeat::d;
    use journal_core::storage::Store;

    #[test]
    fn todays_values_are_there_and_a_docked_terminal_shows_entries_only() {
        let path = std::env::temp_dir().join(format!("j-terminal-info-{}.sqlite3", uuid::Uuid::new_v4()));
        let store = Store::open(&path).unwrap();
        let journal = Journal { vault: path.parent().unwrap().to_path_buf(), store };
        let mut form = Form::at(Some(journal), Language::De, d("2026-11-18"), 13 * 60);
        form.shown();
        assert!(form.today_dials().iter().any(|dial| dial.label == "Bewertung"), "The rating is on by default.");
        let kinds = |form: &mut Form| form.view().day.rows.iter().map(|row| row.kind).collect::<Vec<_>>();
        assert!(kinds(&mut form).contains(&crate::day_view::RowKind::Dials));
        form.preferences.style = crate::settings::TerminalStyle::Docked;
        assert!(!kinds(&mut form).contains(&crate::day_view::RowKind::Dials), "Docked: no values in the day view.");
        assert!(form.today_dials().iter().any(|dial| dial.label == "Bewertung"), "\"Jetzt\" keeps them.");
        drop(form);
        for suffix in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{}{suffix}", path.display())); }
    }

    #[test]
    fn docked_the_notepad_has_its_own_window_and_the_terminal_goes_on() {
        let path = std::env::temp_dir().join(format!("j-terminal-apart-{}.sqlite3", uuid::Uuid::new_v4()));
        let store = Store::open(&path).unwrap();
        let journal = Journal { vault: path.parent().unwrap().to_path_buf(), store };
        let mut form = Form::at(Some(journal), Language::De, d("2026-11-18"), 13 * 60);
        form.shown();
        // In the window: the notepad takes it.
        form.open_notepad();
        assert!(form.notepad_modal() && !form.notepad_apart());
        assert!(form.view().day.heading.is_empty(), "The notepad takes the window.");
        assert_eq!(form.day_key(day_pane::K::Down, day_pane::Mods::default()), Effect::default());
        form.finish_notepad(false);
        // Docked: the notepad is apart, the day view and the search go on beside it.
        form.preferences.style = crate::settings::TerminalStyle::Docked;
        form.open_notepad();
        assert!(form.notepad_apart() && !form.notepad_modal());
        assert!(!form.view().day.heading.is_empty(), "The terminal still shows the day.");
        form.search_edited("");
        // /Bewertung and /Aktivitäten take the left instead of the entries; Esc in the search goes back.
        let kinds = |form: &mut Form| form.view().day.rows.iter().map(|row| row.kind).collect::<Vec<_>>();
        assert!(!kinds(&mut form).contains(&crate::day_view::RowKind::Dials));
        form.search_edited("/bewertung");
        form.choose_command(0);
        assert_eq!(form.dock_part, DockPart::Values);
        assert!(kinds(&mut form).contains(&crate::day_view::RowKind::Dials), "The rating and the day values are shown.");
        form.search_edited("/aktivit");
        form.choose_command(0);
        assert_eq!(form.dock_part, DockPart::Activities);
        assert!(!kinds(&mut form).contains(&crate::day_view::RowKind::Dials), "Only the activities.");
        form.key(Key::Escape, Mods::default());
        assert_eq!(form.dock_part, DockPart::Entries, "Esc goes back to the entries.");
        assert_eq!(form.key(Key::Escape, Mods::default()).hide, true, "Then Esc hides the window as before.");
        form.search_edited("Zahn");
        assert!(form.searching(), "The search works while the notepad is open apart.");
        assert!(form.notepad().is_some(), "The notepad stays open.");
        for suffix in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{}{suffix}", path.display())); }
    }
}
