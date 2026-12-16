//! The day view's two pages (entries on the front, the rating chart and activities on the back; F1 → Allgemein).
use super::*;

impl Form {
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

    /// The features the day view works with: on one of its two pages a day shows only that page's parts (the front
    /// its entries, the back the rating, day values and activities). What F1 switched off stays off.
    pub(super) fn pane_features(&self) -> crate::features::Features {
        use crate::features::{Module, View};
        let features = self.preferences.features;
        let off: &[Module] = match self.day_page() {
            day_pane::Page::Chart => &[Module::Title, Module::Entries, Module::Note],
            day_pane::Page::Entries => &[Module::Rating, Module::Scales, Module::Activities],
            day_pane::Page::Combined => return features,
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
    fn the_notepad_takes_the_window_and_the_day_view_waits() {
        let path = std::env::temp_dir().join(format!("j-terminal-notepad-{}.sqlite3", uuid::Uuid::new_v4()));
        let store = Store::open(&path).unwrap();
        let journal = Journal { vault: path.parent().unwrap().to_path_buf(), store };
        let mut form = Form::at(Some(journal), Language::De, d("2026-11-18"), 13 * 60);
        form.shown();
        form.open_notepad();
        assert!(form.notepad_modal());
        assert!(form.view().day.heading.is_empty(), "The notepad takes the window.");
        assert_eq!(form.day_key(day_pane::K::Down, day_pane::Mods::default()), Effect::default());
        form.finish_notepad(false);
        assert!(!form.notepad_modal() && !form.view().day.heading.is_empty(), "Closed, the day view is back.");
        drop(form);
        for suffix in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(format!("{}{suffix}", path.display())); }
    }
}