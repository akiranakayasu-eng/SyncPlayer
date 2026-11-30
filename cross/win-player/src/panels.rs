//! What the control window shows, laid out as the Mac's (Sources/SyncPlayer/ControlView.swift):
//! two rows on top (TopBar, :293), Screens / Footage on the left (Sidebar, :623), the preview and
//! Status in the middle (ControlView, :38), Properties / Setup / Guide on the right (Inspector).
//! This file only draws a `View` (a snapshot of the player) and returns what was asked (`Action`).
use crate::timefmt::{parse_time, time_string};
use egui::{Color32, RichText, Ui};

pub struct StatusLine { pub text: String, pub level: u8, pub fix: Option<String> }
#[derive(Clone)]
pub struct LayerView { pub number: usize, pub name: String, pub clip: String, pub named: bool, pub visible: bool, pub opacity: f64, pub length: f64 }
#[derive(Clone)]
pub struct OutputView { pub name: String, pub layers: Vec<LayerView> }
#[derive(Clone)]
pub struct ClipView { pub id: String, pub name: String, pub path: String, pub length: f64, pub broken: bool }

pub struct View {
    pub seats: Vec<String>,
    pub seat_index: usize,
    pub headline: String,
    /// 1 green (playing in sync), 2 orange (look), else grey (stopped), as StatusBadge.
    pub tone: u8,
    pub is_master: bool,
    /// false with --local: there is no network role to switch.
    pub can_switch_role: bool,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub loop_together: bool,
    /// The clip the loop length follows, or the loop is as long as the longest clip (both off: typed).
    pub loop_clip: Option<String>,
    pub loop_auto: bool,
    /// The Screen's picture and its size (None: resting, or not drawn yet).
    pub preview: Option<(egui::TextureId, [f32; 2])>,
    /// Playing and the window not used for a while: the preview stops (the Mac's `resting`).
    pub resting: bool,
    pub outputs: Vec<OutputView>,
    pub clips: Vec<ClipView>,
    pub status: Vec<StatusLine>,
    /// A show is being opened (the file dialog is up, or movies are being read).
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SetMaster(bool),
    TogglePlay,
    Home,
    JumpBy(f64),
    JumpTo(f64),
    /// Loop every clip together at this length (0 = the longest clip).
    SetLoop(f64),
    SetLoopTogether(bool),
    /// The loop follows this clip's length (None: the longest clip).
    LoopToClip(Option<String>),
    SwitchSeat(String),
    OpenShow,
    ClearCounts,
    /// A message for the status (e.g. a time that could not be read).
    Notice(String),
}

/// What the control window remembers between launches.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub japanese: bool,
    /// 0 = as Windows, 1 = light, 2 = dark.
    pub theme: u8,
    pub hide_left: bool,
    pub hide_status: bool,
    pub hide_right: bool,
    pub left_tab: u8,
    pub right_tab: u8,
}

/// Fields being typed or dragged.
#[derive(Default)]
pub struct Edit {
    time: Option<String>,
    looplen: Option<String>,
    focus_field: bool,
    slider: Option<f64>,
    time_drag: Option<Scrub>,
    loop_drag: Option<Scrub>,
}

/// A number being dragged left / right (the Mac's `Scrub`): 0.1 s a point, a tenth of that with shift.
#[derive(Clone, Copy)]
struct Scrub { from: f64, points: f64, value: f64 }

const MASTER_AMBER: Color32 = Color32::from_rgb(245, 178, 0);

/// The icon font's family name (ui.rs loads Windows' Segoe MDL2 Assets into it).
pub const ICONS: &str = "icons";
const I_PREVIOUS: &str = "\u{e892}";
const I_PLAY: &str = "\u{e768}";
const I_PAUSE: &str = "\u{e769}";
const I_OPEN: &str = "\u{e8b7}";
const I_SAVE: &str = "\u{e74e}";
const I_PACKAGE: &str = "\u{e7b8}";
const I_MUTE: &str = "\u{e74f}";
const I_EYE: &str = "\u{e890}";
const I_DOCK_LEFT: &str = "\u{e90c}";
const I_DOCK_RIGHT: &str = "\u{e90d}";
const I_DOCK_BOTTOM: &str = "\u{e90e}";

fn icon(glyph: &str, size: f32) -> RichText {
    RichText::new(glyph).family(egui::FontFamily::Name(ICONS.into())).size(size)
}

/// L("日本語", "English"), as Lang.swift.
fn l<'a>(p: &Prefs, ja: &'a str, en: &'a str) -> &'a str { if p.japanese { ja } else { en } }

/// Numbers that can be clicked and typed (After Effects blue, UIColors.editable).
fn editable(dark: bool) -> Color32 { if dark { Color32::from_rgb(84, 158, 255) } else { Color32::from_rgb(20, 102, 217) } }

fn weak(ui: &Ui) -> Color32 { ui.visuals().weak_text_color() }

pub fn draw(ui: &mut Ui, v: &View, p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    egui::Panel::top("top").show(ui, |ui| {
        ui.add_space(6.0);
        top_row(ui, v, p, out);
        ui.add_space(6.0);
        transport_row(ui, v, p, e, out);
        ui.add_space(6.0);
    });
    if !p.hide_left {
        egui::Panel::left("left").resizable(true).default_size(250.0).size_range(200.0..=520.0).show(ui, |ui| left(ui, v, p));
    }
    if !p.hide_right {
        egui::Panel::right("right").resizable(false).exact_size(300.0).show(ui, |ui| right(ui, p));
    }
    egui::CentralPanel::default().show(ui, |ui| {
        if !p.hide_status {
            let max = (ui.available_height() - 200.0).max(80.0);
            egui::Panel::bottom("status").resizable(true).default_size(170.0).size_range(70.0..=max).show(ui, |ui| status(ui, v, p, out));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let name = v.outputs.first().map(|o| o.name.clone()).unwrap_or(l(p, "Screen がありません", "No screens").into());
            ui.label(RichText::new(format!("Preview: {name}")).small().color(weak(ui)));
            let rect = ui.available_rect_before_wrap();
            ui.painter().rect_filled(rect, 4.0, Color32::from_gray(if ui.visuals().dark_mode { 14 } else { 40 }));
            let words = |t: &str| ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(12.0), Color32::from_gray(170));
            match v.preview {
                _ if v.resting => { words(l(p, "再生中は休んでいます（マウスかキーで戻る）", "Resting while playing (move the mouse or press a key)")); }
                Some((id, [w, h])) if w > 0.0 && h > 0.0 => {
                    // The whole Screen, fitted ("Fit" on the Mac).
                    let room = rect.shrink(6.0);
                    let k = (room.width() / w).min(room.height() / h);
                    let at = egui::Rect::from_center_size(room.center(), egui::vec2(w * k, h * k));
                    ui.painter().image(id, at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    ui.painter().rect_stroke(at, 0.0, egui::Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Outside);
                }
                _ => { words(l(p, "プレビューを準備しています", "Preparing the preview")); }
            }
        });
    });
}

/// A button for something the Windows version does not do yet: shown in its place, greyed.
fn later(ui: &mut Ui, p: &Prefs, glyph: &str, ja: &str, en: &str) {
    let tip = format!("{}{}", l(p, ja, en), l(p, "（Windows 版はまだ）", " (not in the Windows version yet)"));
    ui.add_enabled(false, egui::Button::new(icon(glyph, 14.0))).on_disabled_hover_text(tip);
}

fn seat_letter(i: usize) -> String {
    if i < 26 { ((b'A' + i as u8) as char).to_string() } else { (i + 1).to_string() }
}

fn badge(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
    let fill = ui.visuals().selection.bg_fill;
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(11.0), ui.visuals().selection.stroke.color);
}

fn top_row(ui: &mut Ui, v: &View, p: &mut Prefs, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        // SeatChip (SeatsView.swift:23): this PC's seat, a menu to switch.
        badge(ui, &seat_letter(v.seat_index));
        let name = v.seats.get(v.seat_index).cloned().unwrap_or_default();
        ui.add_enabled_ui(!v.busy, |ui| {
            ui.menu_button(RichText::new(format!("{name}  ▼")).strong(), |ui| {
                ui.label(RichText::new(l(p, "この PC の Seat", "This PC's seat")).small());
                for (k, s) in v.seats.iter().enumerate() {
                    if ui.selectable_label(k == v.seat_index, format!("{}  {s}", seat_letter(k))).clicked() {
                        if k != v.seat_index { out.push(Action::SwitchSeat(s.clone())); }
                        ui.close();
                    }
                }
            });
        });
        ui.separator();
        // The buttons at the right end first, so a narrow window cuts the headline, not them.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.selectable_label(!p.hide_right, icon(I_DOCK_RIGHT, 14.0)).on_hover_text(l(p, "右の欄を出す・隠す", "Show / hide the right column")).clicked() { p.hide_right = !p.hide_right; }
            if ui.selectable_label(!p.hide_status, icon(I_DOCK_BOTTOM, 14.0)).on_hover_text(l(p, "詳しい状態を出す・隠す", "Show / hide the status panel")).clicked() { p.hide_status = !p.hide_status; }
            if ui.selectable_label(!p.hide_left, icon(I_DOCK_LEFT, 14.0)).on_hover_text(l(p, "左の欄を出す・隠す", "Show / hide the left column")).clicked() { p.hide_left = !p.hide_left; }
            ui.separator();
            later(ui, p, I_PACKAGE, "素材をまとめる", "Collect Files");
            later(ui, p, I_SAVE, "ショーとして保存", "Save Show");
            if ui.add_enabled(!v.busy, egui::Button::new(icon(I_OPEN, 14.0))).on_hover_text(l(p, "ショーを開く（Ctrl+O）", "Open Show (Ctrl+O)")).clicked() { out.push(Action::OpenShow); }
            ui.separator();
            later(ui, p, I_MUTE, "音声", "Audio");
            ui.separator();
            // RoleSwitch (ControlView.swift:206): one fixed word, amber when on.
            let word = RichText::new(l(p, "マスター", "Master"));
            let word = if v.is_master { word.strong().color(if ui.visuals().dark_mode { MASTER_AMBER } else { Color32::from_rgb(140, 92, 0) }) } else { word.color(weak(ui)) };
            ui.label(word);
            if switch(ui, v.is_master, v.can_switch_role).on_hover_text(l(p,
                "入れるとマスター、切るとフォロワー（M キーでも切り替わる）。マスターは全台で 1 台だけ", "On = master, off = follower (M also switches). Only one master.")).clicked() {
                out.push(Action::SetMaster(!v.is_master));
            }
            // StatusBadge (ControlView.swift:276), filling what is left.
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let color = match v.tone { 1 => Color32::from_rgb(52, 199, 89), 2 => Color32::from_rgb(255, 149, 0), _ => Color32::GRAY };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 5.0, color);
                ui.add(egui::Label::new(RichText::new(&v.headline).strong()).truncate()).on_hover_text(&v.headline);
            });
        });
    });
}

/// An on/off switch like macOS's.
fn switch(ui: &mut Ui, on: bool, enabled: bool) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 18.0), sense);
    let track = if on { MASTER_AMBER } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
    ui.painter().rect_filled(rect, 9.0, track);
    let x = if on { rect.right() - 9.0 } else { rect.left() + 9.0 };
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 7.0, Color32::WHITE);
    resp
}

fn transport_row(ui: &mut Ui, v: &View, p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.add_enabled_ui(v.is_master, |ui| {
            let mut b = |ui: &mut Ui, face: RichText, tip: &str, a: Action| {
                if ui.add(egui::Button::new(face).min_size(egui::vec2(30.0, 26.0)))
                    .on_hover_text(tip).on_disabled_hover_text(l(p, "再生と位置はマスターで操作する", "Playback is controlled on the master")).clicked() { out.push(a); }
            };
            b(ui, icon(I_PREVIOUS, 14.0), l(p, "頭へ（R か ↑）", "Go to Start (R or ↑)"), Action::Home);
            b(ui, RichText::new("-5").size(12.0), l(p, "5 秒戻る（← で 1 コマ、shift+← で 1 秒）", "Back 5 s (← 1 frame, shift+← 1 s)"), Action::JumpBy(-5.0));
            b(ui, icon(if v.playing { I_PAUSE } else { I_PLAY }, 18.0), l(p, "再生・停止（space）。全部の機器がいっしょに", "Play / Stop (space), on all machines together"), Action::TogglePlay);
            b(ui, RichText::new("+5").size(12.0), l(p, "5 秒進む（→ で 1 コマ、shift+→ で 1 秒）", "Forward 5 s (→ 1 frame, shift+→ 1 s)"), Action::JumpBy(5.0));
        });
        let blue = editable(ui.visuals().dark_mode);
        let plain = ui.visuals().text_color();
        let shown = e.slider.or(e.time_drag.map(|d| d.value)).unwrap_or(v.position);
        let loop_shown = e.loop_drag.map(|d| d.value).unwrap_or(v.duration);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let follows = v.loop_clip.as_ref().and_then(|id| v.clips.iter().find(|c| &c.id == id)).map(|c| format!(" = {}", c.name)).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.set_max_width(230.0);
                ui.add(egui::Label::new(RichText::new(format!("{} / {}{follows}", l(p, "位置", "Current"), l(p, "ループ", "Loop"))).size(9.0).color(weak(ui))).truncate());
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let color = if v.is_master { blue } else { plain };
                let end = (v.duration - 0.001).max(0.0);
                match time_field(ui, &mut e.time, &mut e.focus_field, &mut e.time_drag, v.position, v.is_master, color, (0.0, end)) {
                    TimeOut::Typed(text) => match parse_time(&text) {
                        Some(t) => out.push(Action::JumpTo(t)),
                        None => out.push(Action::Notice(l(p, "位置は 200（2 秒）や 1:23.5 の形で", "Type the time like 200 (2 s) or 1:23.5").into())),
                    },
                    TimeOut::Dragged(t) => out.push(Action::JumpTo(t)),
                    TimeOut::None => {}
                }
                ui.label(RichText::new("/").monospace());
                match time_field(ui, &mut e.looplen, &mut e.focus_field, &mut e.loop_drag, loop_shown, v.is_master, color, (1.0, 86_400.0)) {
                    TimeOut::Typed(text) => match parse_time(&text) {
                        Some(t) if t > 0.0 && t < 1.0 => out.push(Action::Notice(l(p, "ループが 1 秒より短くなるので入れませんでした。20 秒なら 2000、1 分 30 秒なら 1:30 と打つ",
                            "Not set: shorter than 1 s. Type 2000 for 20 s, or 1:30").into())),
                        Some(t) => out.push(Action::SetLoop(t)),
                        None => out.push(Action::Notice(l(p, "長さは 2000（20 秒）や 1:30 の形で", "Type the length like 2000 (20 s) or 1:30").into())),
                    },
                    TimeOut::Dragged(t) => out.push(Action::SetLoop(t)),
                    TimeOut::None => {}
                }
                // What the loop length follows, switched in one place.
                if v.is_master {
                    ui.menu_button("▼", |ui| {
                        if ui.selectable_label(v.loop_auto, l(p, "いちばん長い映像", "Longest Clip")).clicked() { out.push(Action::LoopToClip(None)); ui.close(); }
                        ui.separator();
                        for c in &v.clips {
                            let len = if c.length > 0.0 { time_string(c.length) } else { l(p, "（長さが読めない）", "(length unknown)").into() };
                            let on = v.loop_clip.as_ref() == Some(&c.id);
                            if ui.add_enabled(c.length > 0.0, egui::Button::selectable(on, format!("{}  {len}", c.name))).clicked() {
                                out.push(Action::LoopToClip(Some(c.id.clone()))); ui.close();
                            }
                        }
                    }).response.on_hover_text(l(p, "ループの長さを合わせる映像を選ぶ", "Choose the clip the loop length follows"));
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut together = v.loop_together;
            if ui.add_enabled(v.is_master, egui::Checkbox::new(&mut together, l(p, "全部いっしょにループ", "Loop Together"))).changed() {
                out.push(Action::SetLoopTogether(together));
            }
            // Drag and release to move every machine there.
            let top = v.duration.max(0.1);
            let mut val = shown.min(top);
            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(60.0);
            let r = ui.add_enabled(v.is_master, egui::Slider::new(&mut val, 0.0..=top).show_value(false));
            if r.dragged() || r.drag_started() { e.slider = Some(val); }
            if r.drag_stopped() { e.slider = None; out.push(Action::JumpTo(val)); }
            else if r.changed() && !r.dragged() { out.push(Action::JumpTo(val)); }
        });
    });
}

enum TimeOut { None, Typed(String), Dragged(f64) }

/// A time shown as text (master only): a click turns it into a field, a drag left / right changes it
/// and sets it on release.
#[allow(clippy::too_many_arguments)]
fn time_field(ui: &mut Ui, edit: &mut Option<String>, focus: &mut bool, drag: &mut Option<Scrub>, value: f64, enabled: bool, color: Color32,
    limit: (f64, f64)) -> TimeOut {
    if !enabled { *edit = None; *drag = None; }
    if let Some(text) = edit {
        let r = ui.add(egui::TextEdit::singleline(text).desired_width(54.0).font(egui::TextStyle::Monospace));
        if *focus {
            // Opened with everything selected, as the Mac's field: typing replaces the time shown.
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
            state.store(ui.ctx(), r.id);
            r.request_focus();
            *focus = false;
            return TimeOut::None;
        }
        if r.lost_focus() {
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let t = edit.take();
            return match t { Some(t) if entered => TimeOut::Typed(t), _ => TimeOut::None };
        }
        return TimeOut::None;
    }
    let shown = time_string(drag.map(|d| d.value).unwrap_or(value));
    let sense = if enabled { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
    let mut r = ui.add_sized([54.0, 16.0], egui::Label::new(RichText::new(&shown).monospace().color(color)).selectable(false).sense(sense));
    if !enabled { return TimeOut::None; }
    r = r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if r.drag_started() { *drag = Some(Scrub { from: value, points: 0.0, value }); }
    if r.dragged() {
        if let Some(d) = drag {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
            d.points += r.drag_delta().x as f64 * fine;
            // Past an end, coming back moves at once.
            d.points = d.points.clamp((limit.0 - d.from) / 0.1 - 1.0, (limit.1 - d.from) / 0.1 + 1.0);
            d.value = (((d.from + d.points * 0.1) / 0.1).round() * 0.1).clamp(limit.0, limit.1);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if r.drag_stopped() {
        if let Some(d) = drag.take() { if (d.value - d.from).abs() >= 0.05 { return TimeOut::Dragged(d.value); } }
    }
    if r.clicked() { *edit = Some(shown); *focus = true; }
    TimeOut::None
}

fn tabs(ui: &mut Ui, current: &mut u8, names: &[&str]) {
    ui.add_space(4.0);
    ui.columns(names.len(), |cols| {
        for (k, name) in names.iter().enumerate() {
            cols[k].vertical_centered_justified(|ui| {
                if ui.selectable_label(*current == k as u8, *name).clicked() { *current = k as u8; }
            });
        }
    });
    ui.add_space(4.0);
}

fn length_text(ui: &mut Ui, seconds: f64) {
    let t = if seconds > 0.0 { time_string(seconds) } else { "—".into() };
    ui.label(RichText::new(t).monospace().small().color(weak(ui)));
}

fn left(ui: &mut Ui, v: &View, p: &mut Prefs) {
    let broken = v.clips.iter().any(|c| c.broken);
    tabs(ui, &mut p.left_tab, &["Screens", if broken { "Footage ⚠" } else { "Footage" }]);
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if p.left_tab == 0 {
            ui.label(RichText::new("Screens").strong());
            for (k, o) in v.outputs.iter().enumerate() {
                let note = if k == 0 { "" } else { l(p, "（この版では映らない）", " (not shown by this version)") };
                let _ = ui.selectable_label(k == 0, format!("{}  {}{note}", k + 1, o.name));
            }
            ui.separator();
            ui.label(RichText::new("Layers").strong());
            let Some(o) = v.outputs.first() else { return };
            if o.layers.is_empty() { ui.label(RichText::new(l(p, "レイヤーがありません", "No layers")).color(weak(ui))); }
            // Numbered from the front (1 = frontmost), as on the Mac.
            for layer in &o.layers {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(layer.number.to_string()).monospace().color(weak(ui)));
                    let eye = if layer.visible { icon(I_EYE, 13.0) } else { RichText::new("—") };
                    ui.label(eye).on_hover_text(if layer.visible { l(p, "見えている", "Visible") } else { l(p, "隠している", "Hidden") });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        length_text(ui, layer.length);
                        if layer.opacity < 1.0 { ui.label(RichText::new(format!("{:.0}%", layer.opacity * 100.0)).small()); }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let tip = if layer.named { format!("{} — {}", layer.name, layer.clip) } else { layer.name.clone() };
                            ui.add(egui::Label::new(&layer.name).truncate()).on_hover_text(tip);
                        });
                    });
                });
            }
        } else {
            for c in &v.clips {
                ui.horizontal(|ui| {
                    if c.broken { ui.colored_label(Color32::from_rgb(255, 69, 58), l(p, "⚠ 開けない", "⚠ can't open")); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        length_text(ui, c.length);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(&c.name).truncate()).on_hover_text(&c.path);
                        });
                    });
                });
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new(l(p, "この版では見るだけです。直すのは Mac で", "View only in this version; edit on the Mac")).small().color(weak(ui)));
    });
}

fn status(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(l(p, "数を 0 に", "Clear")).clicked() { out.push(Action::ClearCounts); }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(l(p, "Status（映像ごと）・緑はよい、橙は見ておく、赤は直す。→ のあとが対処",
                    "Status (per clip) · green OK, orange check, red fix. After → is what to do")).small().color(weak(ui))).truncate());
            });
        });
    });
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        for s in &v.status {
            let color = match s.level { 1 => Color32::from_rgb(52, 199, 89), 2 => Color32::from_rgb(255, 149, 0), 3 => Color32::from_rgb(255, 69, 58), _ => weak(ui) };
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
                if s.level == 0 { ui.painter().circle_stroke(rect.center(), 3.5, egui::Stroke::new(1.0, color)); }
                else { ui.painter().circle_filled(rect.center(), 4.0, color); }
                let t = RichText::new(&s.text).monospace().size(11.0);
                ui.add(egui::Label::new(if s.level >= 2 { t.strong() } else { t }).extend());
            });
            if let Some(fix) = &s.fix { ui.indent("fix", |ui| { ui.add(egui::Label::new(RichText::new(format!("→ {fix}")).size(11.0).color(color)).extend()); }); }
        }
    });
}

fn right(ui: &mut Ui, p: &mut Prefs) {
    tabs(ui, &mut p.right_tab, &["Properties", "Setup", "Guide"]);
    match p.right_tab {
        1 => {
            ui.label(RichText::new(l(p, "この PC の見た目", "This PC's appearance")).strong());
            ui.horizontal(|ui| {
                ui.label(l(p, "色", "Colors"));
                for (k, name) in [l(p, "Windows に合わせる", "System"), l(p, "ライト", "Light"), l(p, "ダーク", "Dark")].into_iter().enumerate() {
                    if ui.selectable_label(p.theme == k as u8, name).clicked() { p.theme = k as u8; }
                }
            });
            ui.horizontal(|ui| {
                ui.label(l(p, "言語", "Language"));
                if ui.selectable_label(p.japanese, "日本語").clicked() { p.japanese = true; }
                if ui.selectable_label(!p.japanese, "English").clicked() { p.japanese = false; }
            });
            ui.add_space(8.0);
            ui.label(RichText::new(l(p, "展示の設定と点検は、これから足します", "Exhibition settings and checks come later")).color(weak(ui)));
        }
        2 => { ui.label(RichText::new(l(p, "Guide は、これから足します", "The Guide comes later")).color(weak(ui))); }
        _ => { ui.label(RichText::new(l(p, "レイヤーと Screen の調整は、これから足します。今は Mac で調整してください",
            "Layer and screen adjustments come later. Adjust on the Mac for now")).color(weak(ui))); }
    }
}
