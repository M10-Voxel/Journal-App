//! German and English copy for the settings window, in sidebar and reading order.
use crate::{settings::Page, PreferenceKey};
use super::Language;

pub type Text = [&'static str; 2];
pub fn tr(text: Text, language: Language) -> &'static str {
    text[match language { Language::De => 0, Language::En => 1 }]
}

pub const BACK: Text = ["Zurück", "Back"];
pub const FORWARD: Text = ["Vorwärts", "Forward"];
pub const MINIMIZE: Text = ["Minimieren", "Minimize"];
pub const CLOSE: Text = ["Schließen", "Close"];
pub const KEYBOARD: Text = ["Tastatur", "Keyboard"];
pub const GLOBAL_KEY: Text = ["Globales Tastenkürzel", "Global shortcut"];
pub const GLOBAL_DETAIL: Text = ["Öffne J-TerminaL aus jeder Anwendung.", "Open J-TerminaL from any application."];
pub const WRITE_ERROR: Text = ["Einstellung konnte nicht gespeichert werden.", "Could not save the setting."];

impl Page {
    pub fn copy(self) -> (Text, Text, &'static str) {
        match self {
            Self::General => (["Allgemein", "General"], ["Fenster, Sprache und Bedienung.", "Window, language and controls."], "settings"),
            Self::Keyboard => (KEYBOARD, ["Lege die Tastenkürzel für das Terminal fest.", "Customize your terminal shortcuts."], "keyboard"),
            Self::Entry => (["Eintragsformular", "Entry form"], ["Passe die Eingabe neuer Journaleinträge an.", "Choose how you enter new journal entries."], "square-pen"),
            Self::Calendar => (["Kalender", "Calendar"], ["Wähle, welche Orientierungshilfen im Kalender erscheinen.", "Choose which guides appear in the calendar."], "calendar-days"),
            Self::Notebook => (["Notizblock", "Notebook"], ["Lege fest, wie du deine Notizen öffnest und bearbeitest.", "Choose how you open and edit notes."], "book-open-text"),
            Self::Features => (["Funktionen", "Features"], ["Was das Terminal zeigt. Ausgeschaltetes bleibt gespeichert und kommt beim Einschalten zurück.", "What the terminal shows. What is switched off stays saved and comes back when switched on."], "toggle-right"),
            Self::InfoBar => crate::infobar::PAGE,
            Self::Activities => (["Aktivitäten", "Activities"], ["Deine tägliche Checkliste, wie in der Journal-App.", "Your daily checklist, as in the Journal app."], "activity"),
            Self::Values => (["Tageswerte", "Day values"], ["Tagesbewertung und eigene Werte wie Stress oder Schlaf.", "The daily rating and values of your own such as stress or sleep."], "gauge"),
            Self::Sync => (["Synchronisierung", "Sync"], ["Mit Google Drive zwischen deinen Geräten abgleichen, wie in der Journal-App.", "Sync between your devices through Google Drive, as in the Journal app."], "cloud-sync"),
            Self::Mail => (["E-Mail", "Email"], super::mail::PAGE_DETAIL, "mail"),
        }
    }
}

// ----- F1 → Funktionen (the app's FeatureSettings) -----
use crate::features::{Module, View};
pub const FEATURE_CALENDAR: (Text, Text) = (["Kalender", "Calendar"], ["Immer an.", "Always on."]);
pub const FEATURE_NOTEBOOK: (Text, Text) = (["Notizen", "Notes"], ["Der Notizblock mit allen Zetteln (Strg+N).", "The notebook with all its notes (Ctrl+N)."]);
pub const VIEW_DETAIL: Text = ["Links neben dem Kalender; Strg+Tab wechselt zwischen den Ansichten.", "At the left beside the calendar; Ctrl+Tab switches between the views."];
pub const NOTEBOOK_OFF: Text = ["Der Notizblock ist in F1 → Funktionen ausgeschaltet.", "The notebook is switched off in F1 → Features."];
pub const LAST_VIEW: Text = ["Eine Ansicht bleibt immer an.", "One view always stays on."];
pub const LAST_PART: Text = ["Mindestens ein Bereich bleibt an.", "At least one part stays on."];
pub fn view_name(view: View) -> Text {
    [["Tag", "Day"], ["Woche", "Week"], ["Monat", "Month"], ["Quartal", "Quarter"], ["Jahr", "Year"]][view.index()]
}
pub fn view_title(view: View) -> Text {
    [["Tagesansicht", "Day view"], ["Wochenansicht", "Week view"], ["Monatsansicht", "Month view"], ["Quartalsansicht", "Quarter view"], ["Jahresansicht", "Year view"]][view.index()]
}
/// What a part is called in a view, and what it does there (a period's values and checklist differ from a day's).
pub fn module_text(module: Module, view: View) -> (Text, Text) {
    let day = view == View::Day;
    match module {
        Module::Entries => (["Einträge", "Entries"], if day { ["Aufgaben, Ereignisse und Notizen des Tages", "The day's tasks, events and notes"] } else { ["Eine eigene Liste mit Aufgaben und Notizen für den Zeitraum", "A list of its own with tasks and notes for the period"] }),
        Module::Note => (["Notiz", "Note"], ["Ein freier Text", "A free text"]),
        Module::Title => (["Titel", "Title"], if day { ["Ein Name für den Tag", "A name for the day"] } else { ["Ein Name für den Zeitraum, wie beim Tag", "A name for the period, as for a day"] }),
        Module::Rating => (["Bewertung", "Rating"], if day { ["Wie war der Tag?", "How was the day?"] } else { ["Eine eigene Bewertung des Zeitraums", "A rating of the period itself"] }),
        Module::Scales => (if day { ["Tageswerte", "Day values"] } else { ["Werte", "Values"] }, if day { ["Eigene Werte wie Stress oder Schlaf", "Values of your own such as stress or sleep"] } else { ["Eigene Werte für den Zeitraum, unabhängig von den Tagen", "Values of your own for the period, apart from its days"] }),
        Module::Activities => (["Checkliste", "Checklist"], if day { ["Aktivitäten mit Zeit und Timer", "Activities with time and timer"] } else { ["Zählt die Zeit der Tage zusammen; der Haken gilt für heute", "Adds up the days' time; the tick is today's"] }),
        Module::Evaluation => (["Auswertung", "Evaluation"], ["Verlauf der Tageswerte und Aktivitäten im Überblick", "The course of the day values and the activities at a glance"]),
        Module::Board => (["Pinnwand", "Pinboard"], if day { ["Zettel, Bilder und Links des Tages", "The day's notes, images and links"] } else { ["Eine eigene Pinnwand; Zettel lassen sich darauf anheften", "A board of its own; notes can be pinned to it"] }),
    }
}

/// An option of F1 in words. How it is kept and which control it gets: `Preferences::field` (settings.rs).
pub struct OptionText {
    pub key: PreferenceKey,
    pub title: Text,
    pub detail: Text,
    /// A choice's values in the order of its `settings::Choices`, a switch's two names (off first), or the names of a
    /// number's unit. Empty for a plain switch, a number without a unit or a typed field.
    pub choices: &'static [Text],
}

pub struct Group {
    pub page: Page,
    pub heading: Text,
    pub options: &'static [OptionText],
}

use PreferenceKey::*;
const NO_HEADING: Text = ["", ""];
/// The options of F1 by page and group, in reading order. Whether one is offered now: `Preferences::shown`.
pub const GROUPS: &[Group] = &[
    Group { page: Page::General, heading: ["Design", "Design"], options: &[
        OptionText { key: Look, title: ["Aussehen", "Look"],
            detail: ["Gilt für das Terminal als Fenster. Angedockt sieht es aus wie Raycast.", "For the terminal as a window. Docked, it looks like Raycast."],
            choices: &[["Raycast", "Raycast"], ["Journal", "Journal"], ["Journal (Nacht)", "Journal (night)"], ["Nebula", "Nebula"]] },
        OptionText { key: NebulaColor, title: ["Nebula-Primärfarbe", "Nebula primary color"],
            detail: ["Farbton und Helligkeit im Farbwähler einstellen oder einen Hex-Code eingeben.", "Choose the hue and brightness visually or enter a hex color."],
            choices: &[] },
        OptionText { key: Tickets, title: ["Tickets über dem Kalender", "Tickets above the calendar"],
            detail: ["Die nächsten Termine und Mails als Tickets neben dem Monat.", "The next events and mails as tickets beside the month."],
            choices: &[] },
    ] },
    Group { page: Page::General, heading: ["Fenster", "Window"], options: &[
        OptionText { key: TerminalStyle, title: ["Terminal-Stil", "Terminal style"],
            detail: ["Als Fenster oder oben am Bildschirmrand angedockt (Strg+Alt+Leertaste). Angedockt zeigt die Tagesansicht zuerst die Einträge. Strg und die Maus am oberen Rand öffnen es dort.",
                "As a window, or docked at the top edge of the screen (Ctrl+Alt+Space). Docked, the day view opens on entries. Ctrl and the mouse at the top edge open it there."],
            choices: &[["Fenster", "Window"], ["Oben angedockt", "Docked at the top"]] },
        OptionText { key: DockSlot, title: ["Position am oberen Rand", "Place on the top edge"],
            detail: ["Wo das angedockte Terminal aufgeht.", "Where the docked terminal opens."],
            choices: &[["Links", "Left"], ["Mitte", "Middle"], ["Rechts", "Right"]] },
        OptionText { key: WindowPosition, title: ["Fensterposition", "Window position"],
            detail: ["Öffnet das Terminal auf dem Bildschirm mit dem Mauszeiger.", "Place the terminal on the display that contains the pointer."],
            choices: &[["Oben zentriert", "Top center"], ["Bildschirmmitte", "Center of screen"]] },
    ] },
    Group { page: Page::General, heading: ["Darstellung", "Appearance"], options: &[
        OptionText { key: Language, title: ["Sprache", "Language"], detail: ["Anzeigesprache für J-TerminaL.", "Display language for J-TerminaL."],
            choices: &[["Wie im Journal", "Follow Journal"], ["Deutsch", "Deutsch"], ["English", "English"]] },
        OptionText { key: Orientation, title: ["Ausrichtung", "Orientation"],
            detail: ["Formular und Kalender nebeneinander (horizontal), übereinander (vertikal, für einen hochkant stehenden Bildschirm) oder je nach Bildschirmbreite.",
                "Form and calendar side by side (horizontal), one above the other (vertical, for a screen standing upright) or by the screen's width."],
            choices: &[["Automatisch", "Automatic"], ["Horizontal", "Horizontal"], ["Vertikal", "Vertical"]] },
        OptionText { key: DayPages, title: ["Tagesansicht", "Day view"],
            detail: ["Auf zwei Seiten stehen die Einträge vorn, der Bewertungsverlauf und die Aktivitäten auf der Rückseite. Mit Bild↓ und Bild↑ blättern.",
                "With two pages, entries appear on the front and the rating chart and activities on the back. Turn pages with PgDn and PgUp."],
            choices: &[["Eine Seite", "One page"], ["Zwei Seiten", "Two pages"]] },
        OptionText { key: DayAnimation, title: ["Blätteranimation", "Page turn animation"],
            detail: ["Beim Wechsel zwischen Einträgen und Bewertungen die Seite umblättern. Ausgeschaltet wechselt die Ansicht sofort.",
                "Animate the page turn between entries and ratings. Turn this off to switch instantly."],
            choices: &[] },
        OptionText { key: Keycaps, title: ["Tastenkürzel in der Fußzeile", "Shortcut hints in the footer"],
            detail: ["Zeigt neben jeder Aktion die zugehörigen Tasten.", "Show the assigned keys beside each action."], choices: &[] },
    ] },
    Group { page: Page::General, heading: ["Öffnen", "Opening"], options: &[
        OptionText { key: StartView, title: ["Startansicht", "Opening view"],
            detail: ["Wähle die Ansicht für den nächsten Aufruf. Ein offener Entwurf bleibt erhalten.", "Choose the view shown when you open the terminal. An open draft is preserved."],
            choices: &[["Tagesansicht", "Day view"], ["Eintragsformular", "Entry form"]] },
        OptionText { key: ReturnToday, title: ["Beim Öffnen zu heute springen", "Return to today when opening"],
            detail: ["Zeigt beim nächsten Aufruf den aktuellen Tag.", "Show the current day the next time you open the terminal."], choices: &[] },
        OptionText { key: Reopen, title: ["Beim erneuten Öffnen", "When opened again"],
            detail: ["Startansicht oder dort weitermachen, wo du warst (Formular, Notizblock, Pinnwand, Auswertung).", "The opening view, or carry on where you were (form, notebook, board, analysis)."],
            choices: &[["Zur Startansicht", "Opening view"], ["Weitermachen", "Carry on"]] },
        OptionText { key: ReopenAfter, title: ["Zurück zur Startansicht nach", "Back to the opening view after"],
            detail: ["So lange bleibt die Ansicht nach dem Schließen erhalten. ←/→ ändern, Ziffern tippen, Enter wechselt die Einheit.",
                "How long the view is kept after closing. ←/→ to change, type digits, Enter switches the unit."],
            choices: &[["Sekunden", "Seconds"], ["Minuten", "Minutes"]] },
    ] },
    Group { page: Page::Entry, heading: NO_HEADING, options: &[
        OptionText { key: ParseTitles, title: ["Angaben im Titel erkennen", "Recognize details in titles"],
            detail: ["Übernimmt beim Verlassen des Titels Datum, Uhrzeit, Typ, Tag und Wiederholung in die passenden Felder.", "Move dates, times, types, tags and repeats into their fields when you leave the title."], choices: &[] },
    ] },
    Group { page: Page::Calendar, heading: NO_HEADING, options: &[
        OptionText { key: WeekNumbers, title: ["Kalenderwochen anzeigen", "Show week numbers"],
            detail: ["Zeigt die Wochennummer jeweils am Wochenanfang.", "Show the week number at the beginning of each week."], choices: &[] },
        OptionText { key: Weekends, title: ["Wochenenden hervorheben", "Highlight weekends"],
            detail: ["Hebt Samstage und Sonntage im Kalender farblich hervor.", "Distinguish Saturdays and Sundays in the calendar."], choices: &[] },
        OptionText { key: NowLine, title: ["Aktuelle Uhrzeit markieren", "Show current time"],
            detail: ["Markiert die aktuelle Minute in der heutigen Tageszeile.", "Mark the current minute in today's row."], choices: &[] },
    ] },
    Group { page: Page::Notebook, heading: NO_HEADING, options: &[
        OptionText { key: NoteMode, title: ["Gespeicherte Notizen öffnen", "Open saved notes in"],
            detail: ["Wählt die Ansicht beim Öffnen einer Notiz aus der Liste.", "Choose the view used when opening a note from the list."],
            choices: &[["Leseansicht", "Reader"], ["Editor", "Editor"]] },
    ] },
];

/// The notes under a choice's values: such a choice is shown as cards (the designs, as the app's).
pub fn choice_notes(key: PreferenceKey) -> &'static [Text] {
    match key {
        Look => &[["Ruhig und dunkel, mit Glas", "Calm and dark, with glass"], ["Lavendelpapier und Handschrift", "Lavender paper and handwriting"],
            ["Dunkles Papier, helle Tinte", "Dark paper, pale ink"], ["Terminalleisten, marmorierte Karten", "Terminal bars, marbled tickets"]],
        _ => &[],
    }
}

pub const NEBULA_COLOR_ERROR: Text = ["Gib eine Farbe als #RRGGBB ein.", "Enter a color as #RRGGBB."];

pub const APPLY_COLOR: Text = ["Anwenden", "Apply"];
