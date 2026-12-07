//! The seat's Screens: one window each, on the display the show says, full screen or not
//! (OutputWindow.swift apply :288, windowDidChangeScreen :391; AppModel.swift syncOutputs :961,
//! resolveFullClash :933, screensChanged :1103, toggleFullscreen :1152, moveToNextScreen :1158).
use crate::edit::Change;
use crate::show::{Blend, Look};
use crate::App;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

/// One Screen of the seat as the show has it.
#[derive(Clone)]
pub struct Screen {
    pub id: String,
    pub name: String,
    /// The display it is on: 0 = the main display.
    pub display: usize,
    pub full: bool,
    /// Its window hidden (Mac #419): it keeps playing and following, only not shown.
    pub hidden: bool,
    pub blend: Blend,
    pub layer_info: Vec<String>,
    /// Its layers, back first: (id, which clip, look), for editing their points.
    /// (layer id, clip index, look, a Cut's width over height: the layer's picture is the movie's
    /// aspect times this).
    pub looks: Vec<(String, Option<usize>, Look, f64)>,
}

/// A Screen's window.
pub struct Win {
    pub id: String,
    pub window: Arc<Window>,
    /// (display, full screen) it was last put at.
    placed: Option<(usize, bool)>,
    /// The display its window frame was last set up for.
    windowed_on: Option<usize>,
    /// When it was last moved while a window (a drag by hand to another display).
    pub moved: Option<Instant>,
    /// When the pointer was last told to hide here (see `hide_pointer_here`).
    pointer_hidden_at: Option<Instant>,
    /// The look last given to its title bar (Prefs::theme).
    bar_theme: Option<u8>,
    /// Hidden by the Screens eye (Mac #419), as last told to the window.
    hidden: bool,
}

impl Win {
    pub fn new(id: String, window: Arc<Window>) -> Win { Win { id, window, placed: None, windowed_on: None, moved: None, pointer_hidden_at: None, bar_theme: None, hidden: false } }

    /// The video window's title bar follows the chosen look too (Dark: a dark bar), as the control windows do.
    pub fn follow_theme(&mut self, theme: u8) {
        if self.bar_theme != Some(theme) { self.window.set_theme(crate::ui::title_bar_theme(theme)); self.bar_theme = Some(theme); }
    }
}

/// A connected display.
#[derive(Debug, Clone, PartialEq)]
pub struct Display { pub x: i32, pub y: i32, pub w: u32, pub h: u32, pub scale: f64 }

/// The connected displays: the main one first, then left to right.
pub fn displays(el: &ActiveEventLoop) -> (Vec<Display>, Vec<MonitorHandle>) {
    let main = el.primary_monitor();
    let mut all: Vec<MonitorHandle> = el.available_monitors().collect();
    all.sort_by_key(|m| (Some(m) != main.as_ref(), m.position().x, m.position().y));
    (all.iter().map(|m| Display { x: m.position().x, y: m.position().y, w: m.size().width, h: m.size().height, scale: m.scale_factor() }).collect(), all)
}

/// "Display 2 (1920×1080)", as the Mac's screenShort.
pub fn label(i: usize, d: Option<&Display>, japanese: bool) -> String {
    match d {
        Some(d) => format!("Display {} ({}×{})", i + 1, d.w, d.h),
        None => format!("Display {}{}", i + 1, if japanese { "（つながっていない）" } else { " (not connected)" }),
    }
}

/// Which Screens are full screen now: as the show says (all with --fullscreen / --exhibit), but one
/// to a display. A Screen whose display is not connected shows on the main one.
pub fn full_wanted(screens: &[(usize, bool)], forced: bool, connected: usize) -> Vec<bool> {
    let mut taken = std::collections::HashSet::new();
    screens.iter().map(|(display, full)| {
        let on = if *display < connected { *display } else { 0 };
        (*full || forced) && taken.insert(on)
    }).collect()
}

/// A windowed Screen: its display's shape, small, at the top right (staggered), in pixels.
pub fn windowed_rect(d: &Display, index: usize) -> (i32, i32, u32, u32) {
    let s = d.scale;
    let w = (640.0 * s).min(d.w as f64 / 2.0).max(160.0);
    let h = w * d.h as f64 / d.w.max(1) as f64;
    let step = 40.0 * s * index as f64;
    let x = d.x as f64 + d.w as f64 - w - 30.0 * s - step;
    let y = d.y as f64 + 20.0 * s + step;
    (x.round() as i32, y.round() as i32, w.round() as u32, h.round() as u32)
}

const DRAG_SETTLED: Duration = Duration::from_millis(600);
const DISPLAY_CHECK: Duration = Duration::from_secs(1);

impl App {
    pub fn screen_index(&self) -> usize { self.shown_screens().iter().position(|s| s.id == self.selected).unwrap_or(0) }

    /// The Screens the list, the preview and the editing show: another seat's while it is looked
    /// at (Mac #148/#173), else this seat's.
    pub fn shown_screens(&self) -> &[Screen] { self.other.as_ref().map(|o| o.screens.as_slice()).unwrap_or(&self.screens) }

    pub fn shown_outputs(&self) -> &[crate::panels::OutputView] { self.other.as_ref().map(|o| o.outputs.as_slice()).unwrap_or(&self.outputs) }

    /// The chosen Screen among the shown ones.
    pub fn chosen_screen(&self) -> Option<&Screen> { self.shown_screens().get(self.screen_index()) }

    /// A Screen of this seat or of the one looked at, by id.
    pub fn any_screen(&self, id: &str) -> Option<&Screen> {
        self.screens.iter().chain(self.other.iter().flat_map(|o| &o.screens)).find(|s| s.id == id)
    }

    pub fn any_output(&self, id: &str) -> Option<&crate::panels::OutputView> {
        self.outputs.iter().chain(self.other.iter().flat_map(|o| &o.outputs)).find(|o| o.id == id)
    }

    /// Display, full screen, adding and removing Screens are this seat's only (Mac #173).
    fn own_seat_only(&mut self) -> bool {
        if self.other.is_none() { return false; }
        let t = self.tr("この PC の Seat を見ているときだけできます", "Only while this PC's own seat is shown").to_string();
        self.notify(t);
        true
    }

    pub fn screen_window(&self) -> Option<&Arc<Window>> {
        let id = &self.chosen_screen()?.id;
        self.wins.iter().find(|w| &w.id == id).map(|w| &w.window)
    }

    /// The Screen a window shows.
    pub fn screen_of(&self, id: WindowId) -> Option<String> { self.wins.iter().find(|w| w.window.id() == id).map(|w| w.id.clone()) }

    pub fn any_full(&self) -> bool { self.wins.iter().any(|w| w.window.fullscreen().is_some()) }

    pub fn screen_is_full(&self) -> bool { self.screen_window().map(|w| w.fullscreen().is_some()).unwrap_or(false) }

    pub fn select_screen(&mut self, id: String) {
        if self.selected == id || !self.shown_screens().iter().any(|s| s.id == id) { return; }
        self.selected = id;
        self.handle = 0;
        self.handle_drag = None;
        self.dirty = true;
    }

    /// O: the next Screen.
    pub fn next_screen(&mut self) {
        let n = self.shown_screens().len();
        if n == 0 { return; }
        let k = (self.screen_index() + 1) % n;
        let (id, name) = (self.shown_screens()[k].id.clone(), self.shown_screens()[k].name.clone());
        self.select_screen(id);
        let t = format!("Screen: {name}");
        self.notify(t);
    }

    /// F, a double click, Esc: the selected Screen full screen or not (kept in the show).
    pub fn set_full(&mut self, on: bool) {
        if self.own_seat_only() { return; }
        let Some(s) = self.screens.get(self.screen_index()) else { return };
        let id = s.id.clone();
        // By hand now: --fullscreen / --exhibit no longer force the others.
        self.force_full = false;
        self.windows_dirty = true;
        self.change(Change::ScreenFull { screen: id, on });
    }

    /// A Screen row's own full-screen button (Mac #381).
    pub fn set_full_of(&mut self, screen: String, on: bool) {
        if self.own_seat_only() { return; }
        self.force_full = false;
        self.windows_dirty = true;
        self.change(Change::ScreenFull { screen, on });
    }

    /// The Screens eyes (Mac #419): these Screens' windows hidden or shown again; they keep playing and following.
    pub fn hide_screens(&mut self, ids: Vec<String>, hidden: bool) {
        if self.own_seat_only() || ids.is_empty() { return; }
        self.windows_dirty = true;
        self.change(Change::ScreensHidden { screens: ids, hidden });
    }

    /// Screens ▸ All Screens Full Screen (Mac #370): every Screen of this seat full screen, or all back. Of Screens
    /// on one display only the last stays full (the show's rule).
    pub fn set_all_full(&mut self, on: bool) {
        if self.own_seat_only() { return; }
        let ids: Vec<String> = self.screens.iter().filter(|s| s.full != on).map(|s| s.id.clone()).collect();
        self.force_full = false;
        self.windows_dirty = true;
        for screen in ids { self.change(Change::ScreenFull { screen, on }); }
        let t = if on { self.tr("すべての Screen を全画面にしました（同じディスプレイの Screen は最後の 1 つだけ）", "All screens are full screen (of screens on one display only the last stays)") }
                else { self.tr("すべての Screen の全画面を戻しました", "All screens are back in windows") }.to_string();
        self.notify(t);
    }

    /// D: the selected Screen to the next display.
    pub fn to_next_display(&mut self) {
        if self.own_seat_only() { return; }
        let n = self.displays.len().max(1);
        let Some(s) = self.screens.get(self.screen_index()) else { return };
        let (id, name, to) = (s.id.clone(), s.name.clone(), (s.display + 1) % n);
        self.change(Change::ScreenDisplay { screen: id, display: to as u64 });
        let t = if self.prefs.japanese { format!("{name} を Display {} へ", to + 1) } else { format!("{name} to display {}", to + 1) };
        self.notify(t);
    }

    /// Makes the windows match the Screens: made, closed and put where the show says.
    pub fn sync_windows(&mut self, el: &ActiveEventLoop) {
        self.windows_dirty = false;
        if self.gpu.is_none() { return; }
        let (list, monitors) = displays(el);
        self.displays = list;
        let ids: Vec<String> = self.screens.iter().map(|s| s.id.clone()).collect();
        self.wins.retain(|w| ids.contains(&w.id));
        let mut made = false;
        let mut problem = None;
        for id in &ids {
            if self.wins.iter().any(|w| &w.id == id) { continue; }
            match el.create_window(Window::default_attributes().with_title("SyncPlayer")) {
                Ok(w) => { self.wins.push(Win::new(id.clone(), Arc::new(w))); made = true; }
                Err(e) => problem = Some(format!("window: {e}")),
            }
        }
        self.wins.sort_by_key(|w| ids.iter().position(|i| i == &w.id));
        if let Some(g) = &mut self.gpu {
            let want: Vec<(String, Arc<Window>)> = self.wins.iter().map(|w| (w.id.clone(), w.window.clone())).collect();
            if let Err(e) = g.sync_targets(&want) { problem = Some(e); }
        }
        if let Some(e) = problem { self.notify(e); }
        self.flush_layers();
        // a hidden Screen takes no display (Mac #419)
        let wanted: Vec<(usize, bool)> = self.screens.iter().map(|s| (s.display, s.full && !s.hidden)).collect();
        let full = full_wanted(&wanted, self.force_full, self.displays.len());
        let mut moved = false;
        for (k, s) in self.screens.iter().enumerate() {
            let Some(w) = self.wins.iter_mut().find(|w| w.id == s.id) else { continue };
            let place = (s.display, full[k]);
            // An exhibition screen shows no pointer; nor does a full screen (not while editing points).
            w.window.set_cursor_visible(!(self.args.exhibit || (place.1 && self.edit_mode == crate::handles::Mode::None)));
            w.pointer_hidden_at = None;
            if w.hidden != s.hidden {
                w.window.set_visible(!s.hidden);
                w.hidden = s.hidden;
                moved = true;
            }
            if s.hidden {
                // put away whole: no full screen left behind it, placed afresh when it is shown again
                if w.window.fullscreen().is_some() { w.window.set_fullscreen(None); }
                (w.placed, w.windowed_on) = (None, None);
                continue;
            }
            if w.placed == Some(place) { continue; }
            moved = true;
            let on = if s.display < monitors.len() { s.display } else { 0 };
            if place.1 {
                w.window.set_fullscreen(Some(Fullscreen::Borderless(monitors.get(on).cloned())));
            } else {
                w.window.set_fullscreen(None);
                if w.windowed_on != Some(s.display) {
                    if let Some(d) = self.displays.get(on) {
                        let (x, y, cw, ch) = windowed_rect(d, k);
                        w.window.set_outer_position(PhysicalPosition::new(x, y));
                        let _ = w.window.request_inner_size(PhysicalSize::new(cw, ch));
                        w.windowed_on = Some(s.display);
                    }
                }
            }
            w.placed = Some(place);
            w.moved = None;
        }
        // The control window keeps the keys, unless a full screen now covers things.
        if (made || moved) && !self.any_full() {
            if let Some(c) = &mut self.control { if c.visible() { c.set_visible(true, false); } }
        }
        self.dirty = true;
        self.overlay_dirty = true;
        self.next_status = 0.0;
        self.status.clear(); // the titles are written again
    }

    /// The pointer moved over a Screen that should show none: tell the window again. winit keeps one
    /// hidden/shown state for all windows, and another window of this player (the control window, say)
    /// leaving or entering can turn the pointer on again over a full screen (seen after the player
    /// opened at sign-in with the control window open). At most 5 times a second.
    pub fn hide_pointer_here(&mut self, screen: &str) {
        let Some(w) = self.wins.iter_mut().find(|w| w.id == screen) else { return };
        let full = w.placed.map(|p| p.1).unwrap_or(false);
        if !(self.args.exhibit || (full && self.edit_mode == crate::handles::Mode::None)) { return; }
        let now = Instant::now();
        if w.pointer_hidden_at.map(|t| now.duration_since(t) < std::time::Duration::from_millis(200)).unwrap_or(false) { return; }
        w.pointer_hidden_at = Some(now);
        w.window.set_cursor_visible(false);
    }

    /// Called from the loop: displays plugged or unplugged, and windows dragged to another display.
    pub fn watch_displays(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        let dragged = self.wins.iter().any(|w| w.moved.map(|t| now - t >= DRAG_SETTLED).unwrap_or(false));
        if !dragged && now < self.next_display_check { return; }
        self.next_display_check = now + DISPLAY_CHECK;
        let (list, monitors) = displays(el);
        if !self.displays.is_empty() && list != self.displays {
            for w in &mut self.wins { (w.placed, w.windowed_on, w.moved) = (None, None, None); }
            self.displays = list;
            self.sync_windows(el);
            let n = self.displays.len();
            let t = if self.prefs.japanese { format!("ディスプレイのつながりが変わりました（{n} 枚）") } else { format!("Displays changed ({n} connected)") };
            return self.notify(t);
        }
        // Only a move by hand: the displays are the same, and its own display is connected (a
        // window Windows moved because a display went away keeps its setting).
        let mut to = None;
        for w in &mut self.wins {
            if !w.moved.map(|t| now - t >= DRAG_SETTLED).unwrap_or(false) { continue; }
            w.moved = None;
            let Some((placed, false)) = w.placed else { continue };
            if placed >= list.len() || w.window.is_minimized() == Some(true) { continue; }
            let Some(at) = w.window.current_monitor().and_then(|m| monitors.iter().position(|x| *x == m)) else { continue };
            if at != placed {
                (w.placed, w.windowed_on) = (Some((at, false)), Some(at));
                to = Some((w.id.clone(), at));
            }
        }
        if let Some((screen, display)) = to { self.change(Change::ScreenDisplay { screen, display: display as u64 }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_full_screen_to_a_display() {
        assert_eq!(full_wanted(&[(0, true), (1, true), (1, true), (0, false)], false, 2), [true, true, false, false]);
        // --fullscreen: every Screen, but still one to a display; a missing display shows on the main one
        assert_eq!(full_wanted(&[(1, false), (0, false), (5, false)], true, 2), [true, true, false]);
        assert_eq!(full_wanted(&[(0, false)], false, 1), [false]);
    }

    #[test]
    fn a_window_has_its_displays_shape_and_lies_inside_it() {
        let d = Display { x: 1920, y: -200, w: 2560, h: 1440, scale: 1.5 };
        for k in 0..4 {
            let (x, y, w, h) = windowed_rect(&d, k);
            assert!((w as f64 / h as f64 - 16.0 / 9.0).abs() < 0.01);
            assert!(x >= d.x && y >= d.y && x + w as i32 <= d.x + d.w as i32 && y + h as i32 <= d.y + d.h as i32);
        }
    }
}
