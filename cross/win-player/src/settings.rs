//! This PC's own settings: the Settings window (ControlView.swift `SettingsView` :2064, Ctrl+,),
//! the questions before deleting or quitting (AppModel.swift `confirm` :1900, `ConfirmKind` :1924,
//! `confirmQuit` :1951), the exhibition master (:1637, start :320-340) and opening at login (:1653,
//! here the user's Run key in the registry). None of this is in the show.
use crate::panels::{Action, Edit, Prefs};
use crate::{theme, ui, App};
use egui::{RichText, Ui};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

/// What is asked about first (each can be turned off on its own; asked by default).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConfirmKind { Layer, Clip, Screen, Quit, Seat }

impl ConfirmKind {
    pub const ALL: [ConfirmKind; 5] = [ConfirmKind::Layer, ConfirmKind::Clip, ConfirmKind::Screen, ConfirmKind::Seat, ConfirmKind::Quit];
    fn bit(self) -> u8 { 1 << self as u8 }
    fn label(self, japanese: bool) -> &'static str {
        let (ja, en) = match self {
            ConfirmKind::Layer => ("レイヤーを消すとき", "Deleting layers"),
            ConfirmKind::Clip => ("素材から外すとき", "Removing footage"),
            ConfirmKind::Screen => ("Screen を消すとき", "Deleting screens"),
            ConfirmKind::Seat => ("Seat を消すとき", "Deleting seats"),
            ConfirmKind::Quit => ("SyncPlayer を終了するとき（Q・窓の ×）", "Quitting SyncPlayer (Q, the close button)"),
        };
        if japanese { ja } else { en }
    }
    pub fn asked(self, p: &Prefs) -> bool { p.skips & self.bit() == 0 }
    pub fn set_asked(self, p: &mut Prefs, on: bool) { if on { p.skips &= !self.bit() } else { p.skips |= self.bit() } }
}

/// A question that is up, and what happens on yes.
#[derive(Debug, Clone)]
/// `cancel_first`: Enter answers Cancel, so the action needs a click (Mac #222).
pub struct Question { pub kind: Option<ConfirmKind>, pub title: String, pub detail: String, pub ok: String, pub then: Action, pub never_again: bool, pub cancel_first: bool }

/// Asks first, unless that kind was turned off.
pub fn ask(p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, q: Question) {
    if q.kind.map(|k| k.asked(p)).unwrap_or(true) { e.question = Some(q) } else { out.push(q.then) }
}

/// `names` and `ids` of the layers to go (one or several).
pub fn delete_layers(p: &Prefs, names: &[String], ids: Vec<String>) -> Question {
    let ja = p.japanese;
    let title = match names {
        [one] => if ja { format!("レイヤー「{one}」を消しますか？") } else { format!("Delete layer \"{one}\"?") },
        _ => if ja { format!("レイヤー {} つを消しますか？", ids.len()) } else { format!("Delete {} layers?", ids.len()) },
    };
    let change = if ids.len() == 1 { crate::edit::Change::RemoveLayer { layer: ids[0].clone() } } else { crate::edit::Change::RemoveLayers { layers: ids } };
    Question { kind: Some(ConfirmKind::Layer), title,
        detail: pick(ja, "調整（位置・四隅・メッシュ・マスクなど）も消えます。レイヤーの Slice も消えます（Ctrl+Z で戻せます）。映像のファイルは消えません。", "Their adjustments (transform, corners, mesh, mask…) go too, and so does the layer's Slice (Ctrl+Z brings them back). Movie files are kept."),
        ok: pick(ja, "消す", "Delete"), then: Action::Edit(change), never_again: false, cancel_first: false }
}


pub fn delete_screen(p: &Prefs, name: &str, id: &str) -> Question {
    let ja = p.japanese;
    Question { kind: Some(ConfirmKind::Screen),
        title: if ja { format!("Screen「{name}」を消しますか？") } else { format!("Delete screen \"{name}\"?") },
        detail: pick(ja, "この Screen のレイヤーと、その調整（四隅・メッシュなど）も消えます（Ctrl+Z で戻せます）。", "Its layers and their adjustments (corners, mesh…) are deleted too (Ctrl+Z brings them back)."),
        ok: pick(ja, "消す", "Delete"), then: Action::Edit(crate::edit::Change::RemoveScreen { screen: id.into() }), never_again: false, cancel_first: false }
}

/// Several picked Screens deleted as one step (Mac #423).
pub fn delete_screens(p: &Prefs, names: &[String], ids: Vec<String>) -> Question {
    let ja = p.japanese;
    Question { kind: Some(ConfirmKind::Screen),
        title: if ja { format!("Screen {} 個（{}）を消しますか？", ids.len(), names.join("・")) } else { format!("Delete {} screens ({})?", ids.len(), names.join(", ")) },
        detail: pick(ja, "これらの Screen のレイヤーと、その調整（四隅・メッシュなど）も消えます（Ctrl+Z で 1 回で戻せます）。", "Their layers and adjustments (corners, mesh…) are deleted too (one Ctrl+Z brings them back)."),
        ok: pick(ja, "消す", "Delete"), then: Action::Edit(crate::edit::Change::RemoveScreens { screens: ids }), never_again: false, cancel_first: false }
}

pub fn remove_clips(p: &Prefs, names: &[String], ids: Vec<String>) -> Question {
    let ja = p.japanese;
    let title = match names {
        [one] => if ja { format!("「{one}」を素材から外しますか？") } else { format!("Remove \"{one}\" from the footage?") },
        _ => if ja { format!("映像 {} 本をショーから外しますか？", ids.len()) } else { format!("Remove {} clips from the show?", ids.len()) },
    };
    let change = if ids.len() == 1 { crate::edit::Change::RemoveClip { clip: ids[0].clone() } } else { crate::edit::Change::RemoveClips { clips: ids } };
    Question { kind: Some(ConfirmKind::Clip), title,
        detail: pick(ja, "この映像を出しているレイヤーも、どの Seat のものも消えます（Ctrl+Z で戻せます）。映像のファイルは消えません。", "The layers showing it go too, on every seat (Ctrl+Z brings them back). The movie file is kept."),
        ok: pick(ja, "外す", "Remove"), then: Action::Edit(change), never_again: false, cancel_first: false }
}


/// Clear This Show (Mac #209): one undo step, and a copy is kept first.
pub fn clear_show(p: &Prefs) -> Question {
    let ja = p.japanese;
    Question { kind: None, title: pick(ja, "全 Seat・全 Screen をクリアしますか？", "Clear every seat and screen?"),
        detail: pick(ja, "全 Seat・全 Screen の Layer・Slice・位置・拡大・四隅・音・Seat の設定をすべて消します（Footage の素材は残ります）。Ctrl+Z で元に戻せます（控えも保存します）。",
            "Every layer, Slice, position, scale, corner, sound and seat setting of all seats and screens is cleared (the Footage stays). Ctrl+Z brings it back (a copy is also kept)."),
        ok: pick(ja, "すべてクリア", "Clear All"), then: Action::ClearShow, never_again: false, cancel_first: true }
}

/// New Show (Mac #209): cannot be undone; the show in use is kept as a copy and its file is not touched.
pub fn new_show(p: &Prefs) -> Question {
    let ja = p.japanese;
    Question { kind: None, title: pick(ja, "新規ショーを作りますか？", "Make a new show?"),
        detail: pick(ja, "Footage も Layer もない、空のショーになり、Sync は No-Sync に戻ります（保存した合言葉は残ります）。いまのショーは控えを保存します（保存したファイルは変わりません）。この操作は Ctrl+Z で戻せません。",
            "An empty show: no Footage, no layers, and Sync goes back to No-Sync (the saved passphrase stays). The current show is kept as a copy (a saved file is not touched). Ctrl+Z cannot bring it back."),
        ok: pick(ja, "新規ショー", "New Show"), then: Action::NewShow, never_again: false, cancel_first: true }
}

pub fn quit(p: &Prefs) -> Question {
    let ja = p.japanese;
    Question { kind: Some(ConfirmKind::Quit), title: pick(ja, "SyncPlayer を終了しますか？", "Quit SyncPlayer?"),
        detail: pick(ja, "この PC の Screen（全画面も）が閉じ、映像が止まります。ほかの機器はそのまま動きます。", "This PC's screens (full screen too) close and its picture stops. Other machines keep playing."),
        ok: pick(ja, "終了", "Quit"), then: Action::QuitNow, never_again: false, cancel_first: false }
}

fn pick(japanese: bool, ja: &str, en: &str) -> String { if japanese { ja.into() } else { en.into() } }

/// The question over the control window.
pub fn question(root: &mut Ui, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    let Some(mut q) = e.question.take() else { return };
    let mut answer = None;
    let r = egui::Modal::new(egui::Id::unique("question")).show(root.ctx(), |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(&q.title).strong().size(13.5));
        ui.add_space(4.0);
        ui.label(&q.detail);
        ui.add_space(8.0);
        if q.kind.is_some() { ui.checkbox(&mut q.never_again, if p.japanese { "次から確かめない" } else { "Don't ask again" }); }
        ui.add_space(6.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(&q.ok).clicked() { answer = Some(true); }
            let cancel = ui.add(egui::Button::new(if p.japanese { "やめる" } else { "Cancel" }).selected(q.cancel_first));
            if cancel.clicked() { answer = Some(false); }
        });
        // Enter is Cancel where the action must be clicked (Mac #222)
        if q.cancel_first && ui.input(|i| i.key_pressed(egui::Key::Enter)) { answer = Some(false); }
    });
    if r.should_close() && answer.is_none() { answer = Some(false); } // Esc, or a press outside
    match answer {
        Some(true) => {
            if let (true, Some(k)) = (q.never_again, q.kind) { out.push(Action::DontAsk(k)); }
            out.push(q.then);
        }
        Some(false) => {}
        None => e.question = Some(q),
    }
}

// ---- the Settings window

/// The panes of Settings, in the sidebar's order (Mac #398; the Mac's Control pane is for its remote control,
/// which Windows does not have).
pub const PANES: [&str; 4] = ["Appearance", "Playing", "Confirmations", "Sync"];

/// The Settings window laid out sideways as the Mac's (Akira 2026-12-07 「縦長なので、横型にして」): the panes on
/// the left, the chosen one on the right, scrolled inside the window when it is long. Headings are English; a long
/// note is one short line with the rest in its tooltip. `v`: the player now (for Sync), `out`: what was asked.
pub fn draw(root: &mut Ui, p: &mut Prefs, v: &crate::panels::View, out: &mut Vec<crate::panels::Action>) {
    let t = theme::theme(root.visuals().dark_mode);
    let ja = p.japanese;
    let l = |a: &'static str, b: &'static str| if ja { a } else { b };
    let pane_id = egui::Id::new("settings pane");
    let mut pane = root.data(|d| d.get_temp::<usize>(pane_id)).unwrap_or(0).min(PANES.len() - 1);
    root.painter().rect_filled(root.max_rect(), 0.0, t.panel);
    egui::Panel::left("settings side").show_separator_line(true).resizable(false).default_size(160.0).size_range(160.0..=160.0)
        .frame(egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(10))).show(root, |ui| {
        for (k, name) in PANES.iter().enumerate() {
            let r = ui.add_sized([ui.available_width(), 28.0], egui::Button::selectable(pane == k, RichText::new(*name).strong()));
            if r.clicked() { pane = k; }
        }
    });
    root.data_mut(|d| d.insert_temp(pane_id, pane));
    egui::CentralPanel::default().frame(egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(16))).show(root, |ui| {
        ui.label(RichText::new(PANES[pane]).heading().strong());
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt(("settings body", pane)).auto_shrink(false).show(ui, |ui| match pane {
            0 => {
                egui::Grid::new("appearance").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                    ui.label(RichText::new(l("操作の窓の色", "Colors")).color(t.weak));
                    ui.horizontal_wrapped(|ui| {
                        for (k, name) in [l("Windows に合わせる", "System"), l("ライト", "Light"), l("ダーク", "Dark")].into_iter().enumerate() {
                            if crate::panels::tab_button(ui, p.theme == k as u8, name).clicked() { p.theme = k as u8; }
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new("Language / 言語").color(t.weak));
                    ui.horizontal(|ui| {
                        if crate::panels::tab_button(ui, p.japanese, "日本語").clicked() { p.japanese = true; }
                        if crate::panels::tab_button(ui, !p.japanese, "English").clicked() { p.japanese = false; }
                    });
                    ui.end_row();
                });
            }
            1 => {
                ui.label(RichText::new(l("操作の窓を休ませる", "Rest the control window")).color(t.weak));
                ui.horizontal_wrapped(|ui| {
                    for (s, name) in [(10u16, l("10 秒さわらないと", "After 10 s")), (60, l("1 分さわらないと", "After 1 min")), (0, l("休ませない", "Never"))] {
                        if crate::panels::tab_button(ui, p.rest_after == s, name).clicked() { p.rest_after = s; }
                    }
                });
                ui.add(egui::Label::new(RichText::new(l("使っていないと、プレビューを止めて文字の更新を減らす（Screen の映像は止まらない）。", "When unused, the preview stops and text updates slow down (the screens keep playing).")).small().color(t.weak)).wrap())
                    .on_hover_text(l("再生中に操作の窓を使っていないと、プレビューを止め、文字の更新を 1 秒に 1 回にします（Screen の映像は止まりません）。マウスかキーで戻ります。",
                        "While playing and unused, the preview stops and the words update once a second (the screens keep playing). The mouse or a key wakes it."));
            }
            2 => {
                ui.add(egui::Label::new(RichText::new(l("消す前に確かめる", "Ask before")).color(t.weak)))
                    .on_hover_text(l("消しても、どれも Ctrl+Z で戻せます。", "Deletions can be undone with Ctrl+Z either way."));
                for kind in ConfirmKind::ALL {
                    let mut on = kind.asked(p);
                    if ui.checkbox(&mut on, kind.label(ja)).changed() { kind.set_asked(p, on); }
                }
            }
            _ => {
                // the switch starts where Sync is now (as the Sync Settings window)
                let id = egui::Id::new("settings sync");
                let (mut pick, mut armed) = ui.data(|d| d.get_temp::<(bool, bool)>(id)).unwrap_or((v.sync_live, false));
                if crate::panels::sync_body(ui, v, p, out, &mut pick, &mut armed) { armed = false; }
                ui.data_mut(|d| d.insert_temp(id, (pick, armed)));
            }
        });
    });
}

// ---- opening at login

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "SyncPlayer win-player";

mod registry {
    use std::ffi::c_void;
    const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    const REG_SZ: u32 = 1;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
        fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, kind: u32, data: *const c_void, size: u32) -> i32;
        fn RegDeleteKeyValueW(key: isize, sub: *const u16, name: *const u16) -> i32;
    }
    #[cfg(test)]
    pub fn remove_empty_key(sub: &str) {
        #[link(name = "advapi32")]
        unsafe extern "system" { fn RegDeleteKeyW(key: isize, sub: *const u16) -> i32; }
        let sub = wide(sub);
        unsafe { RegDeleteKeyW(HKCU, sub.as_ptr()); }
    }
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

    /// A text value under the current user's key; None: not there.
    pub fn read(sub: &str, name: &str) -> Option<String> {
        let (sub, name) = (wide(sub), wide(name));
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        // 2: only a text value (RRF_RT_REG_SZ)
        let r = unsafe { RegGetValueW(HKCU, sub.as_ptr(), name.as_ptr(), 2, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
        (r == 0).then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
    }

    /// Writes (Some) or removes (None) it.
    pub fn write(sub: &str, name: &str, value: Option<&str>) -> Result<(), String> {
        let (sub, name) = (wide(sub), wide(name));
        let r = match value {
            Some(v) => { let v = wide(v); unsafe { RegSetKeyValueW(HKCU, sub.as_ptr(), name.as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) } }
            None => match unsafe { RegDeleteKeyValueW(HKCU, sub.as_ptr(), name.as_ptr()) } { 2 => 0, r => r }, // not there is fine
        };
        if r == 0 { Ok(()) } else { Err(format!("Windows error {r}")) }
    }
}

/// The command Windows runs at login: this player with no show, which opens the one opened last.
fn login_command(exe: &std::path::Path) -> String { format!("\"{}\"", exe.display()) }

/// True when Windows opens this very player at login.
pub fn opens_at_login() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    registry::read(RUN_KEY, RUN_NAME).map(|c| c.eq_ignore_ascii_case(&login_command(&exe))).unwrap_or(false)
}

fn set_open_at_login(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    registry::write(RUN_KEY, RUN_NAME, on.then(|| login_command(&exe)).as_deref())
}

// ---- in the player

impl App {
    pub fn set_login(&mut self, on: bool) {
        if let Err(e) = set_open_at_login(on) { let t = format!("{}: {e}", self.tr("ログイン時に開く設定ができません", "Can't set Open at Login")); self.notify(t); }
        self.opens_at_login = opens_at_login();
    }

    /// This PC as the exhibition master: on, it becomes the master now (AppModel.swift :1647).
    pub fn set_exhibit_master(&mut self, on: bool) {
        self.prefs.exhibit_master = on;
        crate::control::save_prefs(&self.prefs);
        if on && self.master.is_none() { if let Err(e) = self.become_master() { self.notify(e); } }
    }

    /// The exhibition master plays by itself a few seconds after opening (followers catch up).
    pub fn autoplay_when_due(&mut self, now: f64) {
        if !self.autoplay_at.map(|t| now >= t).unwrap_or(false) { return; }
        self.autoplay_at = None;
        if let Some(m) = &mut self.master {
            if m.schedule.playing { return; }
            m.play(now);
            let t = self.tr("開いたので自動で再生しました", "Opened, so playback started automatically");
            self.notify(t);
        }
    }

    /// Q and a Screen window's close button: asks first (in the control window), unless turned off.
    pub fn request_quit(&mut self, el: &ActiveEventLoop) {
        if self.args.no_ask || !ConfirmKind::Quit.asked(&self.prefs) { self.quit = true; return; }
        if !self.control.as_ref().map(|c| c.visible()).unwrap_or(false) { self.toggle_control(el); }
        let over = self.any_full();
        let q = quit(&self.prefs);
        match &mut self.control {
            Some(c) => { c.set_visible(true, over); c.ask(q); }
            None => self.quit = true, // no window to ask in
        }
    }

    pub fn show_settings(&mut self, el: &ActiveEventLoop) {
        self.want_settings = false;
        let Some(g) = &self.gpu else { return };
        if self.settings_window.is_none() {
            let title = format!("SyncPlayer — {}", self.tr("設定（この PC）", "Settings (this PC)"));
            // sideways and of one size, as the Mac's 700×440 (Mac #398)
            match ui::Control::new_window(el, g, &title, (700.0, 440.0), (700.0, 440.0)) {
                Ok(c) => self.settings_window = Some(c),
                Err(e) => return self.notify(e),
            }
        }
        let over = self.any_full();
        if let Some(c) = &mut self.settings_window { c.set_visible(true, over); }
    }

    pub fn settings_event(&mut self, el: &ActiveEventLoop, ev: WindowEvent) {
        let (Some(c), Some(g)) = (&mut self.settings_window, &self.gpu) else { return };
        c.on_event(g, &ev);
        match ev {
            WindowEvent::CloseRequested => c.set_visible(false, false),
            WindowEvent::RedrawRequested => {
                let mut p = self.prefs.clone();
                let v = self.view();
                let mut out = vec![];
                if let (Some(c), Some(g)) = (&mut self.settings_window, &self.gpu) {
                    c.set_pace(false, false);
                    c.paint_ui(g, p.theme, |ui| draw(ui, &mut p, &v, &mut out));
                }
                if p != self.prefs { self.prefs = p; crate::control::save_prefs(&self.prefs); self.next_status = 0.0; }
                for a in out { self.apply(a); }
            }
            WindowEvent::ModifiersChanged(m) => self.take_modifiers(m.state()),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => self.key(el, &event.logical_key, event.repeat),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_question_is_turned_off_on_its_own() {
        let mut p = crate::panels::tests::Ui2::new().prefs;
        assert!(ConfirmKind::ALL.iter().all(|k| k.asked(&p)));
        ConfirmKind::Screen.set_asked(&mut p, false);
        assert_eq!(ConfirmKind::ALL.map(|k| k.asked(&p)), [true, true, false, true, true]);
        ConfirmKind::Screen.set_asked(&mut p, true);
        assert_eq!(p.skips, 0);
    }

    /// Mac #398: the sideways Settings at its one size (700×440, drawn without a window): in both languages every
    /// pane's words stay inside the window across, the panes are all in the sidebar, and a press on one shows it.
    #[test]
    fn settings_fit_sideways_in_each_pane() {
        use egui::{pos2, Event, PointerButton, Pos2, Rect, Shape};
        let base = crate::panels::tests::Ui2::new();
        for japanese in [false, true] {
            let ctx = egui::Context::default();
            ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
            crate::theme::apply(&ctx);
            let mut p = base.prefs.clone();
            p.japanese = japanese;
            let v = crate::panels::tests::sample_view();
            let mut time = 0.0;
            let mut run = |events: Vec<Event>, p: &mut Prefs| -> Vec<egui::epaint::ClippedShape> {
                time += 0.05;   // a press longer than egui's click time is not a click
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 440.0))), time: Some(time), events, focused: true, ..Default::default() };
                let mut out = vec![];
                ctx.run_ui(raw, |ui| draw(ui, p, &v, &mut out)).shapes
            };
            let texts = |shapes: &[egui::epaint::ClippedShape]| -> Vec<(String, Rect)> {
                fn walk(s: &Shape, out: &mut Vec<(String, Rect)>) {
                    match s {
                        Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                        Shape::Vec(v) => for s in v { walk(s, out) },
                        _ => {}
                    }
                }
                let mut out = vec![];
                for c in shapes { walk(&c.shape, &mut out); }
                out
            };
            run(vec![], &mut p);
            for name in PANES {
                let shapes = run(vec![], &mut p);
                let at = texts(&shapes).into_iter().find(|(w, r)| w == name && r.center().x < 170.0).unwrap_or_else(|| panic!("{name} in the sidebar")).1.center();
                let press = |down| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: down, modifiers: Default::default() };
                run(vec![Event::PointerMoved(at), press(true)], &mut p);
                run(vec![press(false)], &mut p);
                run(vec![Event::PointerMoved(pos2(5.0, 435.0))], &mut p);
                let shapes = run(vec![], &mut p);
                let words = texts(&shapes);
                assert!(words.iter().any(|(w, r)| w == name && r.center().x > 170.0), "{name} is shown (japanese {japanese})");
                for (w, r) in &words {
                    assert!(r.left() >= -0.5 && r.right() <= 700.5, "'{w}' runs off the window across in {name} (japanese {japanese}): {r:?}");
                }
            }
        }
    }

    /// The registry calls, on a key of this test's own (never the Run key).
    #[test]
    fn a_login_command_is_written_read_and_removed() {
        let key = "Software\\SyncPlayer-win-player-test";
        let name = format!("t{}", std::process::id());
        let command = login_command(std::path::Path::new(r"C:\Apps\Sync Player\win-player.exe"));
        assert_eq!(command, "\"C:\\Apps\\Sync Player\\win-player.exe\"");
        assert_eq!(registry::read(key, &name), None);
        registry::write(key, &name, Some(&command)).unwrap();
        assert_eq!(registry::read(key, &name).as_deref(), Some(command.as_str()));
        registry::write(key, &name, None).unwrap();
        assert_eq!(registry::read(key, &name), None);
        registry::write(key, &name, None).unwrap();
        registry::remove_empty_key(key);
    }
}
