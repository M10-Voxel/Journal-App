//! Docked at the top edge (F1 → Terminal-Stil), the notepad, the board and the analysis open in a window of their
//! own under the terminal (docs/plan.md, section 7): a second `Bar` that shows only that page, under a caption with its
//! name and × (as the settings window's, without minimizing). It can be moved; Windows' own handling of windows
//! (snapping, maximizing, resizing) it has not. The terminal goes on beside it; both stay until Shift+Esc, × or a
//! click elsewhere. Being a `Bar`, it has the same pages and their globals (`BoardUi`, `AnalysisUi`, `TagEditorUi`)
//! of its own: `App::page` is the window the pages are drawn into (this one while it is open, else the terminal).
use super::*;

thread_local! {
    /// The window apart is being made (the backend's attribute hook in `main`).
    pub static CREATING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The window apart, for hiding it with the terminal (`hide_bar`, which runs while the app is borrowed).
    static WINDOW: std::cell::RefCell<Option<slint::Weak<Bar>>> = const { std::cell::RefCell::new(None) };
}

/// Hides the window apart (with the terminal).
pub fn hide() {
    WINDOW.with(|slot| if let Some(window) = slot.borrow().as_ref().and_then(slint::Weak::upgrade) { let _ = window.hide(); });
}

/// The window in front belongs to J-TerminaL (the terminal, the window apart, the settings …).
pub fn foreground_is_ours() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{System::Threading::GetCurrentProcessId, UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId}};
        let window = unsafe { GetForegroundWindow() };
        if window.is_null() { return false; }
        let mut process = 0u32;
        unsafe { GetWindowThreadProcessId(window, &mut process) };
        process == unsafe { GetCurrentProcessId() }
    }
    #[cfg(not(windows))]
    false
}

impl App {
    /// A page wants its own window now: docked, with the board, the analysis or the notepad open.
    pub(super) fn wants_apart(&self) -> bool {
        docked() && (self.board.is_some() || self.analysis.open || self.state.notepad_apart())
    }

    /// The window apart is made (once) and shown under the terminal; the pages are drawn into it from now on.
    pub(super) fn open_apart(&mut self) {
        if let Some(apart) = &self.apart {
            if !apart.window().is_visible() { let _ = apart.show(); }
            return;
        }
        CREATING.with(|creating| creating.set(true));
        let made = Bar::new();
        // The backend's attribute hook runs when the window adapter is made.
        if let Ok(apart) = &made { let _ = apart.window(); }
        CREATING.with(|creating| creating.set(false));
        let apart = match made {
            Ok(apart) => apart,
            Err(error) => { eprintln!("J-TerminaL: Fenster: {error}"); return; }
        };
        connect(&apart);
        connect_apart(&apart);
        apart.set_apart(true);
        apart.set_close_label(texts::settings::tr(texts::settings::CLOSE, self.state.language).into());
        let scale = self.bar.window().scale_factor();
        match_pixels(&apart.global::<Theme>(), scale);
        sharpen_bar_icons(&apart);
        apart.set_icon_arrow_back(icon_image("arrow-left", apart.global::<Theme>().get_label_icon_size(), scale));
        apart.set_notepad_wide(true);
        WINDOW.with(|slot| *slot.borrow_mut() = Some(apart.as_weak()));
        self.page = apart.clone_strong();
        self.tag_window = apart.clone_strong();
        self.place_apart(&apart);
        if let Err(error) = apart.show() { eprintln!("J-TerminaL: Fenster: {error}"); }
        apart.window().with_winit_window(|window| {
            use slint::winit_030::winit::window::WindowButtons;
            window.set_resizable(false);
            window.set_enabled_buttons(WindowButtons::CLOSE);
            window.focus_window();
        });
        self.apart = Some(apart);
    }

    /// The window apart takes the keyboard (a page was just opened in it).
    pub(super) fn focus_apart(&self) {
        if let Some(apart) = &self.apart { apart.window().with_winit_window(|window| window.focus_window()); }
    }

    /// No page wants the window apart any more: it goes, the pages are the terminal's again.
    pub(super) fn release_apart(&mut self) {
        if self.wants_apart() { return; }
        let Some(apart) = self.apart.take() else { return };
        WINDOW.with(|slot| *slot.borrow_mut() = None);
        self.page = self.bar.clone_strong();
        self.tag_window = self.bar.clone_strong();
        let _ = apart.hide();
        // Finish the event that closed it before its native window goes.
        slint::Timer::single_shot(Duration::ZERO, move || drop(apart));
        if self.bar.window().is_visible() {
            self.bar.window().with_winit_window(|window| window.focus_window());
        }
    }

    /// No longer docked: a page open apart closes (the notepad goes back into the terminal).
    pub(super) fn leave_apart(&mut self) {
        if self.apart.is_none() { return; }
        if self.board.is_some() { self.close_board(); }
        if self.analysis.open { self.close_analysis(); }
        self.release_apart();
        self.draw();
    }

    /// Under the docked terminal, centred on its screen, as tall as the screen leaves (at most the theme's).
    fn place_apart(&self, apart: &Bar) {
        let theme = apart.global::<Theme>();
        let (gap_px, width_px) = (theme.get_apart_gap(), theme.get_apart_width());
        self.bar.window().with_winit_window(|launcher| {
            let Some(monitor) = launcher.current_monitor() else { return };
            let area = placement::work_area(screen_for_monitor(monitor));
            let physical = |length: f32| (f64::from(length) * area.scale).round() as i32;
            let gap = physical(gap_px);
            let bottom = area.top + area.height;
            // Where the terminal ends (it may still be on its way out of the edge: then its own height).
            let dock_bottom = launcher.outer_position().ok().filter(|at| at.y > -10_000)
                .map(|at| at.y + launcher.outer_size().height as i32)
                .unwrap_or(area.top + physical(theme.get_dock_height()))
                .clamp(area.top, area.top + area.height / 2);
            let top = dock_bottom + gap;
            let logical = |pixels: i32| (f64::from(pixels.max(1)) / area.scale) as f32;
            apart.set_screen_width(logical(area.width - 2 * gap));
            apart.set_screen_height(logical(bottom - top - gap));
            let width = physical(width_px).min(area.width - 2 * gap);
            apart.window().set_position(slint::PhysicalPosition::new(area.left + (area.width - width) / 2, top));
        });
    }

    /// The window apart changed its size (the board maximized and back): it stays inside the screen.
    pub(super) fn keep_apart_inside(&self) {
        let Some(apart) = &self.apart else { return };
        apart.window().with_winit_window(|window| {
            let Some(monitor) = window.current_monitor() else { return };
            let area = placement::work_area(screen_for_monitor(monitor));
            let (Ok(at), size) = (window.outer_position(), window.outer_size()) else { return };
            let x = at.x.clamp(area.left, (area.left + area.width - size.width as i32).max(area.left));
            let y = at.y.clamp(area.top, (area.top + area.height - size.height as i32).max(area.top));
            if (x, y) != (at.x, at.y) { window.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(x, y)); }
        });
    }
}

/// What differs from the terminal: × and Shift+Esc hide both windows (as `connect` has it); Esc that no field took
/// closes the page; a click outside J-TerminaL hides both.
fn connect_apart(apart: &Bar) {
    // Its calendar is never shown: its sizes are not the terminal's.
    apart.on_calendar_resized(|_, _| {});
    apart.on_cal_resize_labels(|_| {});
    apart.on_escape_fallback(|| with_app(|app| {
        if app.analysis.open { app.close_analysis(); return; }
        if app.board.is_some() { app.close_board(); return; }
        if app.state.notepad_apart() { let effect = app.state.finish_notepad(false); app.effect(effect); }
    }));
    apart.window().on_close_requested(|| {
        with_app(|app| hide_bar(&app.bar));
        slint::CloseRequestResponse::KeepWindowShown
    });
    apart.window().on_winit_window_event(|_, event| {
        if matches!(event, WindowEvent::Resized(_)) {
            slint::Timer::single_shot(Duration::ZERO, || with_app(|app| app.keep_apart_inside()));
        }
        if matches!(event, WindowEvent::Focused(false)) && !PICKING_IMAGE.with(|picking| picking.get()) {
            // The focus goes on to the terminal or away: only away hides both.
            slint::Timer::single_shot(Duration::from_millis(60), || with_app(|app| {
                if PICKING_IMAGE.with(|picking| picking.get()) || foreground_is_ours() { return; }
                hide_bar(&app.bar);
            }));
        }
        EventResult::Propagate
    });
}
