//! The Seat Map (SeatMapView.swift): every seat of the show at a glance, with the machine in it,
//! its offset, version, role and kind. Seats are added, copied, renamed, deleted and switched here
//! (on a follower only switched: the master owns the show). It is a tab under the preview and also
//! its own window, whose second tab, Debug, has the control window's status per clip.
use crate::edit::{self, Change};
use crate::fonts::ICONS;
use crate::panels::{Action, Edit, Prefs};
use crate::theme::Theme;
use crate::{theme, ui, App};
use egui::{Color32, CornerRadius, RichText, Ui};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

/// Above this (ms) a machine's card turns orange.
const ERR_LIMIT: f64 = 1.0;

const I_CROWN: &str = "\u{e614}";
const I_PC: &str = "\u{e560}";
const I_LAPTOP: &str = "\u{e586}";
const I_TABLET: &str = "\u{e1e6}";
const I_SERVER: &str = "\u{e2a0}";
const I_CARDS: &str = "\u{e464}";
const I_LIST: &str = "\u{e2f2}";
const I_WARNING: &str = "\u{e4e0}";
const I_PLUS: &str = "\u{e3d4}";
const I_SWITCH: &str = "\u{e094}";
const I_TRASH: &str = "\u{e4a6}";
const I_MORE: &str = "\u{e1fe}";
const I_INFO: &str = "\u{e2ce}";
const I_PENCIL: &str = "\u{e3b4}";

/// A seat of the show: its Screens' names and how many layers they have together.
#[derive(Debug, Clone, PartialEq)]
pub struct SeatInfo { pub id: String, pub name: String, pub screens: Vec<String>, pub layers: usize,
    /// The seat's colour (theme::LABELS index; None = Orange): its follower's chosen rows (Mac #334).
    pub color: Option<u8> }

/// A machine, as it is heard (or as this PC is).
#[derive(Debug, Clone, Default)]
pub struct Machine {
    pub name: String,
    /// "mac", "win", "ios", "linux"; None: not told.
    pub os: Option<String>,
    pub master: bool,
    pub this_pc: bool,
    /// ms; None: not known (or the master itself).
    pub err: Option<f64>,
    pub ver: String,
    /// Its first problem in a few words.
    pub warn: Option<String>,
    pub seat: Option<String>,
    /// Something to look at.
    pub issue: Option<String>,
    /// Another machine is in the same seat (marked even when `issue` is something else).
    pub clash: bool,
}

/// Works out what is to be looked at, as `devices` does (SeatMapView.swift :51). `all`: this PC
/// first, then the followers the master hears. `own_version`: this player's.
pub fn judge(seats: &[SeatInfo], mut all: Vec<Machine>, own_version: &str, japanese: bool) -> Vec<Machine> {
    let t = |ja: &str, en: &str| if japanese { ja.to_string() } else { en.to_string() };
    let off = |e: f64| if japanese { format!("ずれ {e:.1} ms") } else { format!("{e:.1} ms off") };
    for m in all.iter_mut() {
        m.err = m.err.map(f64::abs);
        // A machine that names no seat has not chosen one: it is listed apart, not put in the only seat.
        let big = m.err.filter(|e| *e > ERR_LIMIT);
        m.issue = if m.this_pc {
            m.warn.clone().or(if m.master { None } else { big.map(off) })
        } else if m.ver == "?" {
            Some(t("古い版", "old version"))
        // Mac and iOS have their own version numbers; another Windows player should be the same.
        } else if m.os.as_deref() == Some("win") && m.ver != own_version {
            Some(if japanese { format!("版 {}", m.ver) } else { format!("version {}", m.ver) })
        } else {
            m.warn.clone().or(big.map(off))
        };
    }
    if seats.len() > 1 {
        let named: Vec<String> = all.iter().filter_map(|m| m.seat.clone()).collect();
        for m in all.iter_mut() {
            let twice = m.seat.as_ref().map(|s| named.iter().filter(|n| *n == s).count() > 1).unwrap_or(false);
            m.clash = twice;
            if twice && m.issue.is_none() { m.issue = Some(t("同じ Seat に 2 台（予備機なら問題なし）", "two in one seat (fine for a spare)")); }
        }
    }
    all
}

/// The numbers at the top: seats with a machine, the largest error, machines that need a look.
pub fn summary(seats: &[SeatInfo], all: &[Machine]) -> (usize, Option<f64>, usize) {
    let filled = seats.iter().filter(|s| all.iter().any(|m| m.seat.as_ref() == Some(&s.name))).count();
    let err = all.iter().filter_map(|m| m.err).fold(None, |a: Option<f64>, e| Some(a.map_or(e, |a| a.max(e))));
    let issues = all.iter().filter(|m| m.issue.is_some() || !in_show(seats, m)).count();
    (filled, err, issues)
}

fn in_show(seats: &[SeatInfo], m: &Machine) -> bool { m.seat.as_ref().map(|n| seats.iter().any(|s| &s.name == n)).unwrap_or(false) }

/// A row of the table of connected machines in Setup (ControlView.swift "Connected Macs" :1831).
#[derive(Debug, Clone, PartialEq)]
pub struct PeerRow { pub name: String, pub seat: Option<String>, pub clash: bool, pub err: Option<f64>, pub note: String, pub bad: bool }

/// `peers`: the followers the master hears. `own_seat`: this PC's; `several`: the show has more
/// than one seat.
pub fn peer_rows(peers: &[crate::master::Peer], own_seat: &str, several: bool, own_version: &str, japanese: bool) -> Vec<PeerRow> {
    peers.iter().map(|p| {
        let clash = several && p.seat.as_ref().map(|s| peers.iter().filter(|o| o.seat.as_ref() == Some(s)).count() + (s == own_seat) as usize > 1).unwrap_or(false);
        // Mac and iPad number their versions apart: only another Windows player is compared.
        let other = p.os.as_deref() == Some("win") && p.ver != own_version;
        let (note, bad) = if p.ver == "?" { (if japanese { "⚠ 古い版".to_string() } else { "⚠ old version".to_string() }, true) }
            else if other { (if japanese { format!("⚠ 版 {}", p.ver) } else { format!("⚠ version {}", p.ver) }, true) }
            else if let Some(w) = &p.warn { (format!("⚠ {w}"), true) }
            else { ("OK".to_string(), false) };
        PeerRow { name: p.name.clone(), seat: p.seat.clone(), clash, err: p.err.map(f64::abs), note, bad }
    }).collect()
}

#[derive(Clone)]
pub struct MapView { pub seats: Vec<SeatInfo>, pub machines: Vec<Machine>, pub is_master: bool,
    /// This PC's seat (name).
    pub own: String,
    /// A follower with the master's list of every machine (devices.rs): it sees the whole picture too.
    pub listed: bool,
    /// The seat (name) whose Screens and Layers the control window shows: this PC's, or another one looked at.
    pub shown: String, pub japanese: bool, pub status: Vec<crate::panels::StatusLine> }

fn glyph(g: &str, size: f32) -> RichText { RichText::new(g).family(egui::FontFamily::Name(ICONS.into())).size(size) }

fn kind(os: Option<&str>) -> (&'static str, &'static str) {
    match os {
        Some("win") => (I_PC, "Windows"),
        Some("ios") => (I_TABLET, "iOS"),
        Some("linux") => (I_SERVER, "Linux"),
        Some("mac") => (I_LAPTOP, "Mac"),
        _ => (I_LAPTOP, "Mac?"),
    }
}

fn dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

fn err_text(m: &Machine, japanese: bool) -> String {
    if m.master { return if japanese { "基準".into() } else { "ref".into() }; }
    m.err.map(|e| format!("{e:.1} ms")).unwrap_or("—".into())
}

pub fn draw(root: &mut Ui, v: &MapView, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, list: &mut bool, tab: &mut u8, cols: &mut [f32; COLS]) {
    let t = theme::theme(root.visuals().dark_mode);
    root.painter().rect_filled(root.max_rect(), 0.0, t.gap);
    let frame = egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(10)).outer_margin(egui::Margin::same(3)).corner_radius(CornerRadius::same(t.radius));
    egui::Panel::top("map top").show_separator_line(false).frame(frame).show(root, |ui| header(ui, v, &t, e, out, list));
    egui::CentralPanel::default().frame(frame).show(root, |ui| {
        notes(ui, v, &t, out);
        ui.horizontal(|ui| {
            for (k, name) in ["Seat Map", "Debug"].iter().enumerate() {
                if crate::panels::tab_button(ui, *tab == k as u8, *name).clicked() { *tab = k as u8; }
            }
        });
        ui.add_space(6.0);
        if *tab == 1 {
            crate::panels::status_list(ui, &v.status, &t, p.debug_wrap);
        } else {
            body(ui, v, &t, p, e, out, *list, cols);
        }
    });
}

/// The map as a tab of the control window, under the preview (no tabs of its own).
pub fn embedded(ui: &mut Ui, v: &MapView, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, list: &mut bool, cols: &mut [f32; COLS]) {
    let t = theme::theme(ui.visuals().dark_mode);
    header(ui, v, &t, e, out, list);
    notes(ui, v, &t, out);
    body(ui, v, &t, p, e, out, *list, cols);
}

/// A follower cannot change the show's seats (the master's show replaces its own): said where the
/// buttons are, with the switch to become the master. Without the master's list, that too.
fn notes(ui: &mut Ui, v: &MapView, t: &Theme, out: &mut Vec<Action>) {
    let l = |ja: &'static str, en: &'static str| if v.japanese { ja } else { en };
    if !v.is_master {
        egui::Frame::new().fill(t.warn.gamma_multiply(0.15)).inner_margin(egui::Margin::same(6)).corner_radius(CornerRadius::same(t.radius)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(glyph(I_INFO, 14.0).color(t.warn));
                ui.label(RichText::new(l("この PC はフォロワーです。Seat の追加・複製・名前・削除は、マスターにして行います。",
                    "This PC is a follower. Add, copy, rename and delete seats as the master.")).small());
                if ui.button(RichText::new(format!("{I_CROWN} {}", l("マスターにする", "Make master"))).small().strong()).clicked() { out.push(Action::SetMaster(true)); }
            });
        });
        ui.add_space(4.0);
    }
    if !v.is_master && !v.listed {
        ui.label(RichText::new(l("この PC だけを出しています。マスターから一覧が来ない（マスターが古い版か、まだ受け取っていない）。全部の Seat はマスターの Seat Map で見る。",
            "Showing this PC only: no list from the master (an older version, or not received yet). Open the Seat Map on the master to see every seat.")).small().color(t.weak));
        ui.add_space(4.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn body(ui: &mut Ui, v: &MapView, t: &Theme, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, list: bool, cols: &mut [f32; COLS]) {
    // the list scrolls sideways too when its columns are wider than the place
    let area = if list { egui::ScrollArea::both() } else { egui::ScrollArea::vertical() };
    area.id_salt("map body").auto_shrink(false).show(ui, |ui| {
        if list { rows(ui, v, t, p, e, out, cols) } else { cards(ui, v, t, p, e, out) }
        loose(ui, v, t);
    });
}

fn add_seat(e: &mut Edit, out: &mut Vec<Action>) {
    let id = edit::new_id();
    e.map_selected = Some(id.clone());
    out.push(Action::Edit(Change::AddSeat { id }));
}

/// A seat's actions: the ⋯ menu and the right-click menu share them.
fn seat_menu(ui: &mut Ui, v: &MapView, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, seat: &SeatInfo) {
    let l = |ja: &'static str, en: &'static str| if v.japanese { ja } else { en };
    if seat.name != v.shown && ui.button(l("この Seat の Screen を表示", "Show This Seat's Screens")).clicked() {
        out.push(Action::ViewSeat((seat.name != v.own).then(|| seat.id.clone())));
        ui.close();
    }
    ui.menu_button(l("Seat の色", "Seat Colour"), |ui| color_items(ui, v, out, seat));
    if ui.add_enabled(v.is_master, egui::Button::new(l("名前を変える", "Rename"))).clicked() { e.renaming = Some((seat.id.clone(), seat.name.clone(), true)); ui.close(); }
    if ui.add_enabled(v.is_master, egui::Button::new(l("複製", "Duplicate"))).clicked() {
        let id = edit::new_id();
        e.map_selected = Some(id.clone());
        out.push(Action::Edit(Change::DuplicateSeat { seat: seat.id.clone(), id }));
        ui.close();
    }
    if ui.add_enabled(seat.name != v.own, egui::Button::new(l("この PC をこの Seat にする", "Make This PC This Seat"))).clicked() {
        crate::seats::ask_switch(p, &v.own, e, out, &seat.name);
        ui.close();
    }
    ui.separator();
    if ui.add_enabled(v.is_master && v.seats.len() > 1, egui::Button::new(l("Seat を消す…", "Delete Seat…"))).clicked() {
        crate::seats::ask_delete(p, e, out, &seat.name, &seat.id);
        ui.close();
    }
}

/// The seat's colour: what its follower's chosen rows are drawn in (After Effects' label colours, Mac #334).
/// Chosen on the master (a follower's request to the master is not made on Windows yet).
fn color_items(ui: &mut Ui, v: &MapView, out: &mut Vec<Action>, seat: &SeatInfo) {
    let now = seat.color.unwrap_or(theme::DEFAULT_LABEL);
    for (i, (ja, en, ..)) in theme::LABELS.iter().enumerate() {
        let i = i as u8;
        let mut job = egui::text::LayoutJob::default();
        let font = egui::TextStyle::Button.resolve(ui.style());
        job.append("● ", 0.0, egui::TextFormat::simple(font.clone(), theme::label_color(i)));
        job.append(&format!("{}{}", if i == now { "✓ " } else { "" }, if v.japanese { ja } else { en }), 0.0, egui::TextFormat::simple(font, ui.visuals().text_color()));
        if ui.add_enabled(v.is_master, egui::Button::new(job)).clicked() {
            if i != now { out.push(Action::Edit(Change::SeatColor { seat: seat.id.clone(), color: i })); }
            ui.close();
        }
    }
}

/// The dot before a seat's name: its colour; a click chooses it (on the master).
fn color_dot(ui: &mut Ui, v: &MapView, out: &mut Vec<Action>, seat: &SeatInfo) {
    let c = theme::label_color(seat.color.unwrap_or(theme::DEFAULT_LABEL));
    let tip = if v.japanese { "この Seat の色（フォロワーの画面の色）。押すと選べる（標準は橙）" } else { "This seat's colour (its follower's window). Click to choose (default: orange)" };
    let _ = ui.menu_button(RichText::new("●").color(c), |ui| color_items(ui, v, out, seat)).response.on_hover_text(tip);
}

/// The ⇄ (this PC becomes the seat) and the bin, as on a card and at the end of a row.
/// The pencil that shows this seat's Screens and Layers in the control window (Mac #381, Akira 2026-12-07): seats are
/// switched only here. The one shown is filled.
fn show_button(ui: &mut Ui, v: &MapView, out: &mut Vec<Action>, seat: &SeatInfo) {
    let shown = seat.name == v.shown;
    let tip = match (shown, v.japanese) {
        (true, true) => "この Seat の Screen とレイヤーを表示中", (true, false) => "This seat's screens and layers are shown",
        (false, true) => "この Seat の Screen とレイヤーを表示して直す（再生はこの PC の Seat のまま）",
        (false, false) => "Show and edit this seat's screens and layers (this PC keeps playing its own seat)",
    };
    if ui.add(egui::Button::selectable(shown, glyph(I_PENCIL, 13.0))).on_hover_text(tip).clicked() && !shown {
        out.push(Action::ViewSeat((seat.name != v.own).then(|| seat.id.clone())));
    }
}

fn seat_buttons(ui: &mut Ui, v: &MapView, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, seat: &SeatInfo) {
    let l = |ja: &'static str, en: &'static str| if v.japanese { ja } else { en };
    show_button(ui, v, out, seat);
    if ui.add_enabled(seat.name != v.own, egui::Button::new(glyph(I_SWITCH, 13.0))).on_hover_text(l("この PC をこの Seat にする（Screen・レイヤー・音がこの Seat のものになる）", "Make this PC this seat (its screens, layers and sound)")).clicked() {
        crate::seats::ask_switch(p, &v.own, e, out, &seat.name);
    }
    if ui.add_enabled(v.is_master && v.seats.len() > 1, egui::Button::new(glyph(I_TRASH, 13.0))).on_hover_text(l("この Seat を消す（Ctrl+Z で戻せる）", "Delete this seat (Ctrl+Z brings it back)")).clicked() {
        crate::seats::ask_delete(p, e, out, &seat.name, &seat.id);
    }
}

/// The seat's name, or the field it is being typed in. A double click renames (on the master).
fn seat_name(ui: &mut Ui, v: &MapView, e: &mut Edit, out: &mut Vec<Action>, seat: &SeatInfo, text: RichText) -> Option<egui::Response> {
    if e.renaming.as_ref().map(|r| r.0 == seat.id).unwrap_or(false) {
        if let Some(name) = crate::panels::name_field(ui, e, &seat.name) {
            let name = name.trim().to_string();
            if v.seats.iter().any(|s| s.id != seat.id && s.name == name) {
                out.push(Action::Notice(if v.japanese { format!("Seat「{name}」はもうあります") } else { format!("There is already a seat \"{name}\"") }));
            } else if !name.is_empty() && name != seat.name { out.push(Action::Edit(Change::RenameSeat { seat: seat.id.clone(), name })); }
        }
        return None;
    }
    let r = ui.add(egui::Label::new(text).truncate().selectable(false).sense(egui::Sense::click()));
    if r.double_clicked() && v.is_master { e.renaming = Some((seat.id.clone(), seat.name.clone(), true)); }
    Some(r.on_hover_text(if v.japanese { "ダブルクリックで名前を変える" } else { "Double-click to rename" }))
}

/// One line, never wrapped (as the Mac's, Akira 2026-12-04): when the full words do not fit, the
/// names of the numbers and the word on "+ Seat" go; narrower still, the line scrolls sideways.
fn header(ui: &mut Ui, v: &MapView, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, list: &mut bool) {
    let (filled, err, issues) = summary(&v.seats, &v.machines);
    // A follower hears only itself: the other seats are not "offline", they are unknown.
    let heard = v.is_master || v.listed;
    let stats = [
        ("Seats", v.seats.len().to_string(), false),
        ("Online", if heard { format!("{filled}/{}", v.seats.len()) } else { "\u{2014}".into() }, heard && filled < v.seats.len()),
        ("Max error", err.map(|e| format!("{e:.1} ms")).unwrap_or("\u{2014}".into()), err.unwrap_or(0.0) > ERR_LIMIT),
    ];
    let value = |text: &str, bad: bool| RichText::new(text).monospace().strong().color(if bad { t.warn } else { t.text });
    let wide = |ui: &Ui, text: egui::WidgetText| text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body).size().x;
    let gap = ui.spacing().item_spacing.x;
    let need = |ui: &Ui, compact: bool| {
        let (mut w, gap) = (0.0, if compact { COMPACT_GAP } else { gap });
        for (title, text, bad) in &stats {
            if !compact { w += wide(ui, (*title).into()) + gap; }
            w += wide(ui, value(text, *bad).into()) + gap + if compact { COMPACT_SPACE } else { STAT_SPACE } + gap;
        }
        if issues > 0 { w += wide(ui, glyph(I_WARNING, 14.0).into()) + wide(ui, RichText::new(issues.to_string()).strong().into()) + 2.0 * gap; }
        w + if compact { COMPACT_BUTTONS } else { HEADER_BUTTONS }
    };
    let compact = need(ui, false) > ui.available_width();
    let width = if compact { need(ui, true).max(ui.available_width()) } else { ui.available_width() };
    let height = ui.spacing().interact_size.y;
    egui::ScrollArea::horizontal().id_salt("map header").auto_shrink([false, true]).show(ui, |ui| {
        ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_width(width);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if compact { ui.spacing_mut().item_spacing.x = COMPACT_GAP; }
            for (title, text, bad) in &stats {
                if !compact { ui.label(RichText::new(*title).color(t.weak)); }
                let r = ui.label(value(text, *bad));
                if compact { r.on_hover_text(*title); }
                ui.add_space(if compact { COMPACT_SPACE } else { STAT_SPACE });
            }
            if issues > 0 {
                ui.label(glyph(I_WARNING, 14.0).color(t.warn));
                ui.label(RichText::new(issues.to_string()).strong().color(t.warn));
            }
            header_buttons(ui, v, e, out, list, compact);
        });
    });
}

/// What the list / cards switches and "+ Seat" (or "+") need, and the room after each number.
const HEADER_BUTTONS: f32 = 140.0;
const COMPACT_BUTTONS: f32 = 90.0;
const STAT_SPACE: f32 = 10.0;
const COMPACT_SPACE: f32 = 2.0;
const COMPACT_GAP: f32 = 4.0;

fn header_buttons(ui: &mut Ui, v: &MapView, e: &mut Edit, out: &mut Vec<Action>, list: &mut bool, compact: bool) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let (a, b) = if v.japanese { ("札で並べる", "一覧で並べる") } else { ("Cards", "List") };
        if crate::panels::tab_button(ui, *list, glyph(I_LIST, 15.0)).on_hover_text(b).clicked() { *list = true; }
        if crate::panels::tab_button(ui, !*list, glyph(I_CARDS, 15.0)).on_hover_text(a).clicked() { *list = false; }
        let tip = match (v.is_master, v.japanese) { (true, true) => "Seat を足す（PC をもう 1 台使うとき）", (true, false) => "Add a seat (for another PC)",
            (false, true) => "マスターにすると使える", (false, false) => "Available when this PC is the master" };
        let words = if compact { I_PLUS.to_string() } else { format!("{I_PLUS} Seat") };
        let add = ui.add_enabled(v.is_master, egui::Button::new(RichText::new(words).strong()));
        if add.on_hover_text(tip).on_disabled_hover_text(tip).clicked() { add_seat(e, out); }
    });
}


const CARD: f32 = 220.0;

fn cards(ui: &mut Ui, v: &MapView, t: &Theme, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    let columns = ((ui.available_width() / (CARD + 12.0)).floor() as usize).max(1);
    let width = ui.available_width() / columns as f32 - 12.0;
    // the dashed card that adds a seat comes after the last one (master only)
    let n = v.seats.len() + v.is_master as usize;
    for row in 0..n.div_ceil(columns) {
        ui.horizontal_top(|ui| {
            for k in row * columns..((row + 1) * columns).min(n) {
                match v.seats.get(k) {
                    Some(seat) => card(ui, v, t, p, e, out, k, seat, width),
                    None => {
                        let words = format!("{I_PLUS}\n{}", if v.japanese { "Seat を足す" } else { "Add seat" });
                        let add = egui::Button::new(RichText::new(words).color(t.weak)).fill(Color32::TRANSPARENT).stroke(egui::Stroke::new(1.0, t.weak)).min_size(egui::vec2(width - 4.0, 80.0));
                        if ui.add(add).clicked() { add_seat(e, out); }
                    }
                }
            }
        });
        ui.add_space(8.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn card(ui: &mut Ui, v: &MapView, t: &Theme, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, index: usize, seat: &SeatInfo, width: f32) {
    let here: Vec<&Machine> = v.machines.iter().filter(|m| m.seat.as_ref() == Some(&seat.name)).collect();
    let master = here.iter().any(|m| m.master);
    let issue = here.iter().any(|m| m.issue.is_some());
    let edge = if issue { t.warn } else if master { t.master_text } else { t.active };
    let frame = egui::Frame::new().fill(if here.is_empty() { Color32::TRANSPARENT } else { t.header })
        .stroke(egui::Stroke::new(if master || issue { 2.0 } else { 1.0 }, edge))
        .corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::same(8))
        .show(ui, |ui| ui.vertical(|ui| {
            ui.set_width(width - 20.0);
            // one line each, cut with … when the card is narrow (as the Mac's)
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button(glyph(I_MORE, 13.0), |ui| seat_menu(ui, v, p, e, out, seat));
                    // a narrow card keeps its name: the pencil is then in the ⋯ and right-click menus
                    if width >= 220.0 { show_button(ui, v, out, seat); }
                    if ui.add_enabled(v.is_master && v.seats.len() > 1, egui::Button::new(glyph(I_TRASH, 13.0)).frame(false)).clicked() {
                        crate::seats::ask_delete(p, e, out, &seat.name, &seat.id);
                    }
                    ui.label(RichText::new(format!("Seat {}", index + 1)).small().color(t.weak));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // the crown at the right of the name
                        let mut room = ui.available_width() - if master { 20.0 } else { 0.0 };
                        if room >= DOT_ROOM + 40.0 { color_dot(ui, v, out, seat); room -= DOT_ROOM; }
                        ui.scope(|ui| { ui.set_max_width(room.max(20.0)); seat_name(ui, v, e, out, seat, RichText::new(&seat.name).strong()); });
                        if master { ui.label(glyph(I_CROWN, 13.0).color(t.master_text)); }
                    });
                });
            });
            screen_boxes(ui, v, t, seat, !here.is_empty());
            if here.is_empty() {
                ui.horizontal(|ui| {
                    dot(ui, t.weak);
                    let words = match (v.is_master || v.listed, v.japanese) { (true, true) => "機器なし", (true, false) => "No machine", (false, true) => "マスターで見る", (false, false) => "See it on the master" };
                    ui.label(RichText::new(words).small().color(t.weak));
                });
            }
            for m in &here {
                ui.horizontal(|ui| {
                    dot(ui, if m.issue.is_some() { t.warn } else { machine_color(ui, v, m) });
                    let (g, name) = kind(m.os.as_deref());
                    ui.label(glyph(g, 13.0)).on_hover_text(name);
                    let mine = if !m.this_pc { "" } else if v.japanese { "（この PC）" } else { " (this PC)" };
                    ui.add(egui::Label::new(RichText::new(format!("{}{mine}", m.name)).small()).truncate());
                });
                ui.add(egui::Label::new(RichText::new(format!("{}   {}   Layers {}", err_text(m, v.japanese), m.ver, seat.layers)).monospace().size(10.5).color(t.weak)).truncate());
                if let Some(w) = &m.issue { crate::warnhelp::warning(ui, RichText::new(w).small().color(t.warn), w, t.warn, v.japanese); }
                if m.clash && m.issue.as_deref().map(|w| crate::warnhelp::kind_of(w) != crate::warnhelp::Kind::SeatClash).unwrap_or(false) {
                    let w = if v.japanese { "同じ Seat に 2 台（予備機なら問題なし）" } else { "two in one seat (fine for a spare)" };
                    crate::warnhelp::warning(ui, RichText::new(w).small().color(t.warn), w, t.warn, v.japanese);
                }
            }
            if seat.name != v.own {
                let tip = if v.japanese { "この PC をこの Seat にする（Screen・レイヤー・音がこの Seat のものになる）" } else { "Make this PC this seat (its screens, layers and sound)" };
                if ui.add(egui::Button::new(glyph(I_SWITCH, 13.0))).on_hover_text(tip).clicked() { crate::seats::ask_switch(p, &v.own, e, out, &seat.name); }
            }
        }));
    // a right click anywhere on the card
    ui.interact(frame.response.rect, ui.scope_id().with(("seat card", &seat.id)), egui::Sense::click()).context_menu(|ui| seat_menu(ui, v, p, e, out, seat));
}


/// A fine machine's dot: green for the master, its seat's colour (orange by default) for a follower (Akira 2026-12-07).
fn machine_color(ui: &Ui, v: &MapView, m: &Machine) -> Color32 {
    let label = m.seat.as_ref().and_then(|s| v.seats.iter().find(|i| &i.name == s)).and_then(|i| i.color);
    theme::role_color(ui.visuals().dark_mode, m.master, label)
}

/// The seat's Screens as small 16:9 boxes (S1, S2 …), dim when no machine is in the seat.
fn screen_boxes(ui: &mut Ui, v: &MapView, t: &Theme, seat: &SeatInfo, on: bool) {
    ui.horizontal(|ui| {
        if seat.screens.is_empty() { ui.label(RichText::new(if v.japanese { "Screen なし" } else { "No screens" }).small().color(t.weak)); }
        let step = 40.0 + ui.spacing().item_spacing.x;
        let fit = ((ui.available_width() / step) as usize).max(1);
        let shown = if seat.screens.len() <= fit.min(6) { seat.screens.len() } else { fit.saturating_sub(1).clamp(1, 6) };
        for (i, name) in seat.screens.iter().take(shown).enumerate() {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(40.0, 22.5), egui::Sense::hover());
            ui.painter().rect(r, 3.0, if on { t.select.gamma_multiply(0.35) } else { t.well }, egui::Stroke::new(1.0, t.active), egui::StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("S{}", i + 1), egui::FontId::proportional(10.0), t.text);
            resp.on_hover_text(name);
        }
        if seat.screens.len() > shown { ui.label(RichText::new(format!("+{}", seat.screens.len() - shown)).small().color(t.weak)); }
    });
}

/// The list's column widths (0 = as wide as the words) are kept in `Prefs::seat_cols`; drag the line at
/// the right of a column name to change one, double-click it for the automatic width.
pub const COLS: usize = 7;
/// Room kept in the Seat column for the crown and the warning, and the least left for the name.
const CROWN_ROOM: f32 = 20.0;
const WARN_ROOM: f32 = 19.0;
const NAME_LEAST: f32 = 12.0;
/// The seat's colour dot before its name (a small menu button), with its spacing; left out when the name has no room.
const DOT_ROOM: f32 = 30.0;

fn seen_id() -> egui::Id { egui::Id::unique("seat list column widths seen") }

#[allow(clippy::too_many_arguments)]
fn rows(ui: &mut Ui, v: &MapView, t: &Theme, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, cols: &mut [f32; COLS]) {
    // one grid row for each seat and machine; the chosen seat's rows are one band
    let lines: Vec<(&SeatInfo, Option<&Machine>, bool)> = v.seats.iter().flat_map(|seat| {
        let here: Vec<&Machine> = v.machines.iter().filter(|m| m.seat.as_ref() == Some(&seat.name)).collect();
        if here.is_empty() { vec![(seat, None, true)] } else { here.into_iter().enumerate().map(|(k, m)| (seat, Some(m), k == 0)).collect() }
    }).collect();
    let chosen = e.map_selected.clone();
    let lit: Vec<bool> = lines.iter().map(|(s, ..)| chosen.as_ref() == Some(&s.id)).collect();
    let band = t.select.gamma_multiply(0.35);
    let seen_before: [f32; COLS] = ui.ctx().data(|d| d.get_temp(seen_id())).unwrap_or([0.0; COLS]);
    let mut seen = [0.0f32; COLS];
    egui::Grid::new("seat list").num_columns(COLS + 1).spacing([14.0, 4.0])
        .with_row_color(move |row, _| (row > 0 && lit.get(row - 1).copied().unwrap_or(false)).then_some(band))
        .show(ui, |ui| {
            let titles = ["Seat", if v.japanese { "機器" } else { "Machine" }, if v.japanese { "種類" } else { "Kind" }, "Role", "Error", "Version", "Screens"];
            for (i, title) in titles.iter().enumerate() { crate::cols::title(ui, &mut cols[i], seen_before[i], RichText::new(*title).color(t.weak), v.japanese); }
            ui.label("");
            ui.end_row();
            let cw = *cols;
            for (seat, m, first) in &lines {
                let ink = if m.is_some() { t.text } else { t.weak };
                let mut cells: Vec<egui::Response> = vec![];
                crate::cols::cell(ui, cw[0], &mut seen[0], |ui| { ui.horizontal(|ui| {
                    // the column set narrow: the name gives way, the icons stay inside it
                    let icons = m.map(|m| m.master as u8 as f32 * CROWN_ROOM + m.clash as u8 as f32 * WARN_ROOM).unwrap_or(0.0);
                    let name = RichText::new(&seat.name).color(ink);
                    let dot = cw[0] <= 0.0 || cw[0] - icons >= DOT_ROOM + 40.0;
                    if dot { color_dot(ui, v, out, seat); }
                    let icons = icons + if dot { DOT_ROOM } else { 0.0 };
                    if cw[0] > 0.0 { ui.scope(|ui| { ui.set_max_width((cw[0] - icons).max(NAME_LEAST)); cells.extend(seat_name(ui, v, e, out, seat, name)); }); }
                    else { cells.extend(seat_name(ui, v, e, out, seat, name)); }
                    if m.map(|m| m.master).unwrap_or(false) { ui.label(glyph(I_CROWN, 12.0).color(t.master_text)); }
                    if m.map(|m| m.clash).unwrap_or(false) { crate::warnhelp::warning(ui, RichText::new("⚠").color(t.warn), "same seat", t.warn, v.japanese); }
                }); });
                let cell = |ui: &mut Ui, text: RichText| ui.add(egui::Label::new(text).selectable(false).sense(egui::Sense::click()));
                match m {
                    Some(m) => {
                        crate::cols::cell(ui, cw[1], &mut seen[1], |ui| { ui.horizontal(|ui| { dot(ui, if m.issue.is_some() { t.warn } else { machine_color(ui, v, m) }); cells.push(cell(ui, RichText::new(&m.name))); }); });
                        crate::cols::cell(ui, cw[2], &mut seen[2], |ui| cells.push(cell(ui, RichText::new(kind(m.os.as_deref()).1))));
                        crate::cols::cell(ui, cw[3], &mut seen[3], |ui| cells.push(cell(ui, RichText::new(if m.master { "Master" } else { "Follower" }))));
                        crate::cols::cell(ui, cw[4], &mut seen[4], |ui| cells.push(cell(ui, RichText::new(if m.master { "—".into() } else { err_text(m, v.japanese) }).monospace())));
                        // a warning opens its explanation (warnhelp.rs), and still picks the row
                        crate::cols::cell(ui, cw[5], &mut seen[5], |ui| cells.push(match &m.issue { Some(w) => crate::warnhelp::warning(ui, RichText::new(w).color(t.warn), w, t.warn, v.japanese), None => cell(ui, RichText::new(&m.ver)) }));
                    }
                    None => {
                        crate::cols::cell(ui, cw[1], &mut seen[1], |ui| { ui.horizontal(|ui| { dot(ui, t.weak); cells.push(cell(ui, RichText::new("—").color(t.weak))); }); });
                        for i in 2..6 { crate::cols::cell(ui, cw[i], &mut seen[i], |ui| cells.push(cell(ui, RichText::new("—").color(t.weak)))); }
                    }
                }
                crate::cols::cell(ui, cw[6], &mut seen[6], |ui| cells.push(cell(ui, RichText::new(seat.screens.len().to_string()).color(ink))));
                ui.horizontal(|ui| if *first { seat_buttons(ui, v, p, e, out, seat) });
                for r in cells {
                    if r.clicked() || r.secondary_clicked() { e.map_selected = Some(seat.id.clone()); }
                    r.context_menu(|ui| seat_menu(ui, v, p, e, out, seat));
                }
                ui.end_row();
            }
        });
    ui.ctx().data_mut(|d| d.insert_temp(seen_id(), seen));
}


fn loose(ui: &mut Ui, v: &MapView, t: &Theme) {
    let out: Vec<&Machine> = v.machines.iter().filter(|m| !in_show(&v.seats, m)).collect();
    if out.is_empty() { return; }
    ui.add_space(8.0);
    ui.label(RichText::new(if v.japanese { "Seat の無い機器" } else { "Machines without a seat" }).strong().color(t.weak));
    for m in out {
        ui.horizontal(|ui| {
            dot(ui, t.warn);
            ui.label(glyph(kind(m.os.as_deref()).0, 13.0));
            ui.label(&m.name);
            let why = match &m.seat {
                Some(s) if v.japanese => format!("Seat「{s}」は展示に無い"),
                Some(s) => format!("seat \"{s}\" is not in this show"),
                None if v.japanese => "Seat 未選択（Seat を言っていない。古い版か、別の展示も）".into(),
                None => "no seat chosen (names no seat: an old version or another show)".into(),
            };
            ui.add(egui::Label::new(RichText::new(why).color(t.weak)).truncate());
            if let Some(w) = &m.issue { crate::warnhelp::warning(ui, RichText::new(w).color(t.warn), w, t.warn, v.japanese); }
        });
    }
}

impl App {
    /// This PC's first problem in a few words: sent with its pings, and shown on its own card.
    pub fn own_problem(&self) -> Option<String> {
        self.missing.first().cloned().or_else(|| self.footage.warn()).or_else(|| self.cues.warn(self.host())).or_else(|| self.sound_problem().filter(|_| self.sound_on).map(|p| self.problem_words(p)))
    }

    pub fn seat_infos(&self) -> Vec<SeatInfo> {
        // (id and name from the open show)
        let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
        list(&self.doc["seats"]).iter().map(|s| {
            let outputs = list(&s["outputs"]);
            SeatInfo { id: s["id"].as_str().unwrap_or("").to_string(), name: s["name"].as_str().unwrap_or("?").to_string(),
                screens: outputs.iter().map(|o| o["name"].as_str().unwrap_or("Screen").to_string()).collect(),
                layers: outputs.iter().map(|o| list(&o["layers"]).len()).sum(), color: theme::seat_label(s) }
        }).collect()
    }

    pub fn map_view(&self) -> MapView {
        let seats = self.seat_infos();
        let is_master = self.master.is_some();
        let err = (!is_master && self.shown.is_some()).then_some(self.tick_err * 1000.0);
        let mut all = vec![Machine { name: self.args.name.clone(), os: Some("win".into()), master: is_master, this_pc: true, err,
            ver: crate::VERSION.into(), warn: self.own_problem(), seat: Some(self.seat_name.clone()), issue: None, clash: false }];
        if let Some(m) = &self.master {
            all.extend(m.peers(self.host()).into_iter().map(|p| Machine { name: p.name, os: p.os, master: false, this_pc: false, err: p.err,
                ver: p.ver, warn: p.warn, seat: p.seat, issue: None, clash: false }));
        } else {
            // a follower: the other machines from the master's list (devices.rs)
            all.extend(self.listed_machines());
        }
        let japanese = self.prefs.japanese;
        let now = self.host();
        let peers = self.master.as_ref().map(|m| m.peers(now)).unwrap_or_default();
        MapView { machines: judge(&seats, all, crate::VERSION, japanese), seats, is_master, own: self.seat_name.clone(), listed: !is_master && self.has_list(), japanese,
            shown: self.other.as_ref().map(|o| o.seat_name.clone()).unwrap_or(self.seat_name.clone()), status: self.status_lines(now, &peers) }
    }

    /// True when a full-screen Screen is on that display (by the monitor the window is on).
    fn display_is_covered(&self, at: Option<winit::monitor::MonitorHandle>) -> bool {
        at.is_some() && self.wins.iter().any(|w| w.window.fullscreen().is_some() && w.window.current_monitor() == at)
    }

    /// Ctrl+Shift+M and the button in Setup: shows the Seat Map. Never over a full screen: it goes
    /// to a display without one, and with no such display it is not opened (Mac showSeatMapWindow).
    pub fn show_seat_map(&mut self, el: &ActiveEventLoop) {
        self.want_seat_map = false;
        let Some(g) = &self.gpu else { return };
        if self.seat_map.is_none() {
            match ui::Control::new_window(el, g, "SyncPlayer — Seat Map", (760.0, 500.0), (480.0, 320.0)) {
                Ok(c) => self.seat_map = Some(c),
                Err(e) => return self.notify(e),
            }
        }
        let at = self.seat_map.as_ref().and_then(|c| c.monitor());
        if self.display_is_covered(at) {
            let free = el.available_monitors().find(|m| !self.display_is_covered(Some(m.clone())));
            let Some(free) = free else {
                if let Some(c) = &mut self.seat_map { c.set_visible(false, false); }
                let t = self.tr("Seat Map は全画面の Screen と同じディスプレイには出せません（ほかのディスプレイが無い）。全画面をやめると開けます",
                    "The Seat Map can't open over a full-screen display (no other display). Leave full screen to open it");
                return self.notify(t);
            };
            if let Some(c) = &self.seat_map { c.move_to(free.position().x + 60, free.position().y + 60); }
        }
        if let Some(c) = &mut self.seat_map { c.set_visible(true, false); }
    }

    /// It stays open into the show, except on a display that has become a full screen's.
    pub fn hide_covered_seat_map(&mut self) {
        let covered = self.seat_map.as_ref().map(|c| c.visible() && self.display_is_covered(c.monitor())).unwrap_or(false);
        if covered { if let Some(c) = &mut self.seat_map { c.set_visible(false, false); } }
    }

    pub fn seat_map_event(&mut self, el: &ActiveEventLoop, ev: WindowEvent) {
        let (Some(c), Some(g)) = (&mut self.seat_map, &self.gpu) else { return };
        c.on_event(g, &ev);
        match ev {
            WindowEvent::CloseRequested => c.set_visible(false, false),
            WindowEvent::RedrawRequested => {
                let view = self.map_view();
                let mut list = self.prefs.seat_list;
                let mut tab = self.prefs.seat_tab;
                let mut cols = self.prefs.seat_cols;
                let mut e = std::mem::take(&mut self.map_edit);
                let p = self.prefs.clone();
                let mut out = vec![];
                if let (Some(c), Some(g)) = (&mut self.seat_map, &self.gpu) {
                    c.set_pace(false, true); // words once a second, so the Screens keep their time
                    c.paint_ui(g, p.theme, |ui| {
                        out.clear();
                        draw(ui, &view, &p, &mut e, &mut out, &mut list, &mut tab, &mut cols);
                        crate::settings::question(ui, &p, &mut e, &mut out);
                    });
                }
                self.map_edit = e;
                for a in out { self.apply(a); }
                if (list, tab, cols) != (self.prefs.seat_list, self.prefs.seat_tab, self.prefs.seat_cols) {
                    (self.prefs.seat_list, self.prefs.seat_tab, self.prefs.seat_cols) = (list, tab, cols);
                    crate::control::save_prefs(&self.prefs);
                }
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
    use egui::{pos2, Rect, Shape};

    fn seats() -> Vec<SeatInfo> {
        ["A", "B", "C"].iter().map(|n| SeatInfo { id: n.to_lowercase(), name: n.to_string(), screens: vec!["Screen 1".into()], layers: 2, color: None }).collect()
    }
    fn machine(name: &str, os: &str, seat: Option<&str>, err: Option<f64>, ver: &str) -> Machine {
        Machine { name: name.into(), os: Some(os.into()), seat: seat.map(String::from), err, ver: ver.into(), ..Default::default() }
    }
    fn sample() -> Vec<Machine> {
        let mut me = machine("pc", "win", Some("A"), None, "1.0");
        (me.this_pc, me.master) = (true, true);
        vec![me, machine("air", "mac", Some("B"), Some(-0.4), "0.3.9"), machine("ipad", "ios", Some("B"), Some(0.2), "0.3.9-ios"),
            machine("old", "win", Some("Z"), Some(3.0), "0.9"), machine("quiet", "mac", None, Some(2.5), "0.3.9")]
    }

    #[test]
    fn the_table_of_machines_marks_a_shared_seat_and_what_is_wrong() {
        let peer = |name: &str, os: &str, ver: &str, seat: &str, warn: Option<&str>| crate::master::Peer { name: name.into(), ver: ver.into(), err: Some(-0.5), seat: Some(seat.into()), at: 0.0, os: Some(os.into()), warn: warn.map(String::from) };
        let rows = peer_rows(&[peer("air", "mac", "0.3.9", "A", None), peer("pc2", "win", "0.9", "B", None), peer("pc3", "win", "1.0", "B", Some("missing mask"))], "A", true, "1.0", false);
        assert_eq!(rows.iter().map(|r| (r.clash, r.note.as_str(), r.bad)).collect::<Vec<_>>(),
            [(true, "OK", false), (true, "⚠ version 0.9", true), (true, "⚠ missing mask", true)]);
        assert_eq!(rows[0].err, Some(0.5));
        assert!(!peer_rows(&[peer("air", "mac", "0.3.9", "A", None)], "A", false, "1.0", false)[0].clash);
    }

    #[test]
    fn what_needs_a_look_is_marked() {
        let j = judge(&seats(), sample(), "1.0", false);
        let issues: Vec<Option<&str>> = j.iter().map(|m| m.issue.as_deref()).collect();
        assert_eq!(issues, [None, Some("two in one seat (fine for a spare)"), Some("two in one seat (fine for a spare)"), Some("version 0.9"), Some("2.5 ms off")]);
        // Seats with a machine: A and B; the largest error counts its size, not its sign
        assert_eq!(summary(&seats(), &j), (2, Some(3.0), 4));
        // a one-seat show: a follower that names no seat is not put in that seat (it has not chosen one)
        let one = &seats()[..1];
        assert_eq!(judge(one, vec![machine("m", "mac", None, Some(0.1), "1")], "1.0", false)[0].seat.as_deref(), None);
    }

    /// The words the window shows with this tab.
    fn shown(list: bool, tab: u8) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        crate::theme::apply(&ctx);
        let status = vec![crate::panels::StatusLine { text: "movie.mp4: 60.0 s  error +0.00 ms".into(), level: 1, fix: None }];
        let v = MapView { machines: judge(&seats(), sample(), "1.0", false), seats: seats(), is_master: true, own: "A".into(), shown: "A".into(), listed: false, japanese: false, status };
        let (mut as_list, mut at) = (list, tab);
        let mut out = None;
        let (mut e, mut asked) = (crate::panels::Edit::default(), vec![]);
        let p = crate::panels::tests::Ui2::new().prefs;
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(760.0, 500.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| draw(ui, &v, &p, &mut e, &mut asked, &mut as_list, &mut at, &mut [0.0; COLS])));
        }
        assert!(asked.is_empty(), "{asked:?}");
        assert_eq!((as_list, at), (list, tab), "nothing was pressed");
        let mut words = vec![];
        fn walk(s: &Shape, out: &mut Vec<String>) {
            match s { Shape::Text(t) => out.push(t.galley.text().to_string()), Shape::Vec(v) => for s in v { walk(s, out) }, _ => {} }
        }
        for c in &out.unwrap().shapes { walk(&c.shape, &mut words); }
        words
    }

    /// The words (and icons) of the tab under the preview, with where they are seen and how many
    /// lines each took, for a map with long names in a place `width` wide.
    fn laid_out(width: f32, list: bool, japanese: bool, column: f32) -> Vec<(String, Rect, usize)> {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        crate::theme::apply(&ctx);
        let long = "Left projector wall";
        let mut named = seats();
        named[0].name = long.into();
        named[0].screens = (1..=6).map(|n| format!("Screen {n}")).collect();
        let mut me = machine("NAKA-MOUSE-DESKTOP", "win", Some(long), None, "0.2.0-win");
        (me.this_pc, me.master, me.warn) = (true, true, Some("missing mask".into()));
        let all = vec![me, machine("air", "mac", Some(long), Some(-12.4), "0.3.9"), machine("quiet", "mac", None, Some(2.5), "0.3.9")];
        let v = MapView { machines: judge(&named, all, "0.2.0-win", japanese), seats: named, is_master: true, own: "A".into(), shown: "A".into(), listed: false, japanese, status: vec![] };
        let (mut e, mut asked, mut as_list) = (crate::panels::Edit::default(), vec![], list);
        let p = crate::panels::tests::Ui2::new().prefs;
        let mut out = None;
        for _ in 0..4 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(width, 700.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| embedded(ui, &v, &p, &mut e, &mut asked, &mut as_list, &mut [column; COLS])));
        }
        fn walk(s: &Shape, clip: Rect, out: &mut Vec<(String, Rect, usize)>) {
            match s {
                Shape::Text(t) => {
                    let seen = t.galley.rect.translate(t.pos.to_vec2()).intersect(clip);
                    if seen.is_positive() { out.push((t.galley.text().to_string(), seen, t.galley.rows.len())) }
                }
                Shape::Vec(v) => for s in v { walk(s, clip, out) },
                _ => {}
            }
        }
        let mut words = vec![];
        for c in &out.unwrap().shapes { walk(&c.shape, c.clip_rect, &mut words); }
        words
    }

    fn nothing_over_anything(words: &[(String, Rect, usize)], at: &str) {
        for (i, a) in words.iter().enumerate() {
            for b in &words[i + 1..] {
                let both = a.1.intersect(b.1);
                assert!(!(both.width() > 1.0 && both.height() > 2.0), "{at}: {:?} {:?} over {:?} {:?}", a.0, a.1, b.0, b.1);
            }
        }
    }

    /// Mac #143: from the list, the cards switch brings the cards back (and the other way), narrow to wide.
    #[test]
    fn the_list_and_cards_switches_go_both_ways() {
        for width in (240..=1200).step_by(40) {
            for from_list in [true, false] {
                let ctx = egui::Context::default();
                ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
                crate::theme::apply(&ctx);
                let v = MapView { machines: judge(&seats(), sample(), "1.0", false), seats: seats(), is_master: true, own: "A".into(), shown: "A".into(), listed: false, japanese: false, status: vec![] };
                let (mut e, mut asked, mut as_list) = (crate::panels::Edit::default(), vec![], from_list);
                let p = crate::panels::tests::Ui2::new().prefs;
                let target = if from_list { I_CARDS } else { I_LIST };
                let mut at = None;
                let mut frame = |events: Vec<egui::Event>, as_list: &mut bool, e: &mut crate::panels::Edit, asked: &mut Vec<Action>| {
                    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(width as f32, 600.0))), events, ..Default::default() };
                    ctx.run_ui(raw, |ui| embedded(ui, &v, &p, e, asked, as_list, &mut [0.0; COLS]))
                };
                for _ in 0..4 {
                    let out = frame(vec![], &mut as_list, &mut e, &mut asked);
                    fn find(s: &Shape, clip: Rect, want: &str, at: &mut Option<egui::Pos2>) {
                        match s {
                            Shape::Text(t) if t.galley.text() == want => {
                                let r = t.galley.rect.translate(t.pos.to_vec2()).intersect(clip);
                                if r.is_positive() { *at = Some(r.center()); }
                            }
                            Shape::Vec(v) => for s in v { find(s, clip, want, at) },
                            _ => {}
                        }
                    }
                    at = None;
                    for c in &out.shapes { find(&c.shape, c.clip_rect, target, &mut at); }
                }
                let at = at.unwrap_or_else(|| panic!("width {width}: no {} switch in sight", if from_list { "cards" } else { "list" }));
                let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                frame(vec![egui::Event::PointerMoved(at)], &mut as_list, &mut e, &mut asked);
                frame(vec![button(true)], &mut as_list, &mut e, &mut asked);
                frame(vec![button(false)], &mut as_list, &mut e, &mut asked);
                frame(vec![], &mut as_list, &mut e, &mut asked);
                assert_eq!(as_list, !from_list, "width {width}, from list {from_list}");
            }
        }
    }

    #[test]
    fn the_seat_map_keeps_one_header_line_and_nothing_overlaps_from_narrow_to_wide() {
        let plus = |s: &str| s.starts_with(I_PLUS) && !s.contains('\n');
        for japanese in [true, false] {
            for list in [false, true] {
                for width in (160..=1200).step_by(4) {
                    let words = laid_out(width as f32, list, japanese, 0.0);
                    let at = format!("width {width}, list {list}, japanese {japanese}");
                    nothing_over_anything(&words, &at);
                    for (s, _, lines) in &words { assert!(*lines == 1 || s.contains('\n'), "{at}: {s:?} took {lines} lines"); }
                    // "2" seats .. "+": one line at the top
                    let first = words.iter().map(|w| w.1.top()).fold(f32::MAX, f32::min);
                    for (s, r, _) in words.iter().filter(|w| plus(&w.0)) { assert!(r.top() < first + 8.0, "{at}: {s:?} left the header line: {r:?}"); }
                    // wide: the names are there; narrow: only the numbers and "+"
                    if width >= 600 { assert!(words.iter().any(|w| w.0 == "Max error") && words.iter().any(|w| w.0 == format!("{I_PLUS} Seat")), "{at}"); }
                    if width <= 300 { assert!(!words.iter().any(|w| w.0 == "Max error" || w.0 == format!("{I_PLUS} Seat")), "{at}"); }
                    if width >= 240 { assert!(words.iter().any(|w| w.0 == I_PLUS || plus(&w.0)), "{at}: no + in sight"); }
                }
            }
        }
    }

    #[test]
    fn a_narrow_seat_column_shortens_the_name_and_keeps_the_icons_inside_it() {
        for column in [60.0, 90.0, 140.0] {
            let words = laid_out(1100.0, true, false, column);
            nothing_over_anything(&words, &format!("column {column}"));
            let seat = words.iter().find(|w| w.0 == "Seat").unwrap().1.left();
            let name = words.iter().find(|w| w.0 == "Left projector wall").unwrap().1;
            let crown = words.iter().find(|w| w.0 == I_CROWN).unwrap().1;
            let warning = words.iter().find(|w| w.0 == "\u{26a0}").unwrap().1;
            assert!(name.right() <= crown.left() + 0.5, "column {column}: {name:?} {crown:?}");
            assert!(warning.right() <= seat + column + 1.0, "column {column}: the icons run out: {warning:?}, column from {seat}");
        }
    }

    #[test]
    fn the_map_shows_every_seat_and_the_machines_without_one() {
        for list in [false, true] {
            let words = shown(list, 0);
            for want in ["Seat Map", "Debug", "2/3", "3.0 ms", "C", "Machines without a seat", "quiet", "seat \"Z\" is not in this show"] {
                assert!(words.iter().any(|w| w == want), "list {list}: '{want}' is not shown in {words:?}");
            }
            assert!(!words.iter().any(|w| w.starts_with("movie.mp4")), "the status belongs to the Debug tab");
        }
    }

    #[test]
    fn seats_are_added_here_by_the_master_and_a_follower_can_only_become_one() {
        for list in [false, true] {
            let words = shown(list, 0);
            assert!(words.iter().any(|w| w.ends_with(" Seat")), "the + Seat button: {words:?}");
            assert!(!words.iter().any(|w| w.contains("This PC is a follower")), "{words:?}");
        }
    }

    #[test]
    fn the_debug_tab_has_the_status_instead_of_the_map() {
        let words = shown(false, 1);
        for want in ["Seat Map", "Debug", "2/3", "movie.mp4: 60.0 s  error +0.00 ms"] {
            assert!(words.iter().any(|w| w == want), "'{want}' is not shown in {words:?}");
        }
        assert!(!words.iter().any(|w| w == "Machines without a seat"), "{words:?}");
    }
}
