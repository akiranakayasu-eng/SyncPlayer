//! The Seat Map (SeatMapView.swift): every seat of the show at a glance, with the machine in it,
//! its offset, version, role and kind. Its own window, read only. On the master it shows every
//! follower; on a follower only this PC (the master alone hears all of them). A second tab, Debug,
//! has the control window's status per clip (as the Mac).
use crate::fonts::ICONS;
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

/// A seat of the show: its Screens' names and how many layers they have together.
#[derive(Debug, Clone, PartialEq)]
pub struct SeatInfo { pub name: String, pub screens: Vec<String>, pub layers: usize }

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

pub struct MapView { pub seats: Vec<SeatInfo>, pub machines: Vec<Machine>, pub is_master: bool,
    /// A follower with the master's list of every machine (devices.rs): it sees the whole picture too.
    pub listed: bool, pub japanese: bool, pub status: Vec<crate::panels::StatusLine> }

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

pub fn draw(root: &mut Ui, v: &MapView, list: &mut bool, tab: &mut u8, cols: &mut [f32; COLS]) {
    let t = theme::theme(root.visuals().dark_mode);
    let l = |ja: &'static str, en: &'static str| if v.japanese { ja } else { en };
    root.painter().rect_filled(root.max_rect(), 0.0, t.gap);
    let frame = egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(10)).outer_margin(egui::Margin::same(3)).corner_radius(CornerRadius::same(t.radius));
    egui::Panel::top("map top").show_separator_line(false).frame(frame).show(root, |ui| header(ui, v, &t, list));
    egui::CentralPanel::default().frame(frame).show(root, |ui| {
        if !v.is_master && !v.listed {
            ui.label(RichText::new(l("この PC だけを出しています。マスターから一覧が来ない（マスターが古い版か、まだ受け取っていない）。全部の Seat はマスターの Seat Map で見る。",
                "Showing this PC only: no list from the master (an older version, or not received yet). Open the Seat Map on the master to see every seat.")).small().color(t.weak));
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            for (k, name) in ["Seat Map", "Debug"].iter().enumerate() {
                if ui.selectable_label(*tab == k as u8, *name).clicked() { *tab = k as u8; }
            }
        });
        ui.add_space(6.0);
        if *tab == 1 {
            crate::panels::status_list(ui, &v.status, &t);
        } else {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if *list { rows(ui, v, &t, cols) } else { cards(ui, v, &t) }
                loose(ui, v, &t);
            });
        }
    });
}

fn header(ui: &mut Ui, v: &MapView, t: &Theme, list: &mut bool) {
    let (filled, err, issues) = summary(&v.seats, &v.machines);
    let stat = |ui: &mut Ui, title: &str, value: String, bad: bool| {
        ui.label(RichText::new(title).color(t.weak));
        ui.label(RichText::new(value).monospace().strong().color(if bad { t.warn } else { t.text }));
        ui.add_space(10.0);
    };
    ui.horizontal(|ui| {
        stat(ui, "Seats", v.seats.len().to_string(), false);
        // A follower hears only itself: the other seats are not "offline", they are unknown.
        let heard = v.is_master || v.listed;
        stat(ui, "Online", if heard { format!("{filled}/{}", v.seats.len()) } else { "—".into() }, heard && filled < v.seats.len());
        stat(ui, "Max error", err.map(|e| format!("{e:.1} ms")).unwrap_or("—".into()), err.unwrap_or(0.0) > ERR_LIMIT);
        if issues > 0 {
            ui.label(glyph(I_WARNING, 14.0).color(t.warn));
            ui.label(RichText::new(issues.to_string()).strong().color(t.warn));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (a, b) = if v.japanese { ("札で並べる", "一覧で並べる") } else { ("Cards", "List") };
            if ui.selectable_label(*list, glyph(I_LIST, 15.0)).on_hover_text(b).clicked() { *list = true; }
            if ui.selectable_label(!*list, glyph(I_CARDS, 15.0)).on_hover_text(a).clicked() { *list = false; }
        });
    });
}

const CARD: f32 = 220.0;

fn cards(ui: &mut Ui, v: &MapView, t: &Theme) {
    let columns = ((ui.available_width() / (CARD + 12.0)).floor() as usize).max(1);
    let width = ui.available_width() / columns as f32 - 12.0;
    for (row, seats) in v.seats.chunks(columns).enumerate() {
        ui.horizontal_top(|ui| {
            for (k, seat) in seats.iter().enumerate() { card(ui, v, t, row * columns + k, seat, width); }
        });
        ui.add_space(8.0);
    }
}

fn card(ui: &mut Ui, v: &MapView, t: &Theme, index: usize, seat: &SeatInfo, width: f32) {
    let here: Vec<&Machine> = v.machines.iter().filter(|m| m.seat.as_ref() == Some(&seat.name)).collect();
    let master = here.iter().any(|m| m.master);
    let issue = here.iter().any(|m| m.issue.is_some());
    let edge = if issue { t.warn } else if master { t.master_text } else { t.active };
    egui::Frame::new().fill(if here.is_empty() { Color32::TRANSPARENT } else { t.header })
        .stroke(egui::Stroke::new(if master || issue { 2.0 } else { 1.0 }, edge))
        .corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::same(8))
        .show(ui, |ui| ui.vertical(|ui| {
            ui.set_width(width - 20.0);
            ui.horizontal(|ui| {
                if master { ui.label(glyph(I_CROWN, 13.0).color(t.master_text)); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("Seat {}", index + 1)).small().color(t.weak));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&seat.name).strong()).truncate());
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
                    dot(ui, if m.issue.is_some() { t.warn } else { t.good });
                    let (g, name) = kind(m.os.as_deref());
                    ui.label(glyph(g, 13.0)).on_hover_text(name);
                    let mine = if !m.this_pc { "" } else if v.japanese { "（この PC）" } else { " (this PC)" };
                    ui.add(egui::Label::new(RichText::new(format!("{}{mine}", m.name)).small()).truncate());
                });
                ui.add(egui::Label::new(RichText::new(format!("{}   {}   Layers {}", err_text(m, v.japanese), m.ver, seat.layers)).monospace().size(10.5).color(t.weak)).truncate());
                if let Some(w) = &m.issue { ui.label(RichText::new(w).small().color(t.warn)); }
            }
        }));
}

/// The seat's Screens as small 16:9 boxes (S1, S2 …), dim when no machine is in the seat.
fn screen_boxes(ui: &mut Ui, v: &MapView, t: &Theme, seat: &SeatInfo, on: bool) {
    ui.horizontal(|ui| {
        if seat.screens.is_empty() { ui.label(RichText::new(if v.japanese { "Screen なし" } else { "No screens" }).small().color(t.weak)); }
        for (i, name) in seat.screens.iter().take(6).enumerate() {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(40.0, 22.5), egui::Sense::hover());
            ui.painter().rect(r, 3.0, if on { t.select.gamma_multiply(0.35) } else { t.well }, egui::Stroke::new(1.0, t.active), egui::StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("S{}", i + 1), egui::FontId::proportional(10.0), t.text);
            resp.on_hover_text(name);
        }
        if seat.screens.len() > 6 { ui.label(RichText::new(format!("+{}", seat.screens.len() - 6)).small().color(t.weak)); }
    });
}

/// The list's column widths (0 = as wide as its words) are kept in `Prefs::seat_cols`; drag the line
/// at the right of a column name to change one, double-click it for the automatic width.
pub const COLS: usize = 7;

fn seen_id() -> egui::Id { egui::Id::new("seat list column widths seen") }

/// One cell of the list: as wide as the column is set to (the words cut with …), and its width noted.
fn cell(ui: &mut Ui, cols: &[f32; COLS], seen: &mut [f32; COLS], i: usize, add: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        if cols[i] > 0.0 {
            ui.set_min_width(cols[i]);
            ui.set_max_width(cols[i]);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        }
        add(ui);
        seen[i] = seen[i].max(ui.min_rect().width());
    });
}

fn column_title(ui: &mut Ui, t: &Theme, cols: &mut [f32; COLS], seen: &[f32; COLS], i: usize, title: &str, japanese: bool) {
    let shown = if cols[i] > 0.0 { cols[i] } else { seen[i].max(30.0) };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let label = ui.add(egui::Label::new(RichText::new(title).color(t.weak)).truncate());
        let fill = (shown - label.rect.width() - 8.0).max(0.0);
        ui.add_space(fill);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(8.0, 16.0), egui::Sense::click_and_drag());
        let r = r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).on_hover_text(if japanese { "ドラッグで列の幅を変える。ダブルクリックで自動の幅に戻す" } else { "Drag to change the column width. Double-click for the automatic width" });
        ui.painter().line_segment([egui::pos2(rect.center().x, rect.top() + 2.0), egui::pos2(rect.center().x, rect.bottom() - 2.0)], egui::Stroke::new(1.0, t.weak));
        if r.double_clicked() { cols[i] = 0.0; }
        else if r.dragged() { cols[i] = (shown + r.drag_delta().x).max(36.0); }
    });
}

fn rows(ui: &mut Ui, v: &MapView, t: &Theme, cols: &mut [f32; COLS]) {
    let seen_before: [f32; COLS] = ui.ctx().data(|d| d.get_temp(seen_id())).unwrap_or([0.0; COLS]);
    let mut seen = [0.0f32; COLS];
    egui::Grid::new("seat list").num_columns(COLS).spacing([14.0, 6.0]).striped(true).show(ui, |ui| {
        let titles = ["Seat", if v.japanese { "機器" } else { "Machine" }, if v.japanese { "種類" } else { "Kind" }, "Role", "Error", "Version", "Screens"];
        for (i, title) in titles.iter().enumerate() { column_title(ui, t, cols, &seen_before, i, title, v.japanese); }
        ui.end_row();
        let cw = *cols;
        for seat in &v.seats {
            let here: Vec<&Machine> = v.machines.iter().filter(|m| m.seat.as_ref() == Some(&seat.name)).collect();
            if here.is_empty() {
                cell(ui, &cw, &mut seen, 0, |ui| { ui.label(RichText::new(&seat.name).color(t.weak)); });
                cell(ui, &cw, &mut seen, 1, |ui| { ui.horizontal(|ui| { dot(ui, t.weak); ui.label(RichText::new("—").color(t.weak)); }); });
                for i in 2..6 { cell(ui, &cw, &mut seen, i, |ui| { ui.label(RichText::new("—").color(t.weak)); }); }
                cell(ui, &cw, &mut seen, 6, |ui| { ui.label(RichText::new(seat.screens.len().to_string()).color(t.weak)); });
                ui.end_row();
            }
            for m in here {
                cell(ui, &cw, &mut seen, 0, |ui| { ui.horizontal(|ui| {
                    if m.master { ui.label(glyph(I_CROWN, 12.0).color(t.master_text)); }
                    ui.label(&seat.name);
                    if m.clash { crate::warnhelp::warning(ui, RichText::new("⚠").color(t.warn), "same seat", t.warn, v.japanese); }
                }); });
                cell(ui, &cw, &mut seen, 1, |ui| { ui.horizontal(|ui| { dot(ui, if m.issue.is_some() { t.warn } else { t.good }); ui.label(&m.name); }); });
                cell(ui, &cw, &mut seen, 2, |ui| { ui.label(kind(m.os.as_deref()).1); });
                cell(ui, &cw, &mut seen, 3, |ui| { ui.label(if m.master { "Master" } else { "Follower" }); });
                cell(ui, &cw, &mut seen, 4, |ui| { ui.label(RichText::new(if m.master { "—".into() } else { err_text(m, v.japanese) }).monospace()); });
                cell(ui, &cw, &mut seen, 5, |ui| match &m.issue { Some(w) => crate::warnhelp::warning(ui, RichText::new(w).color(t.warn), w, t.warn, v.japanese), None => { ui.label(&m.ver); } });
                cell(ui, &cw, &mut seen, 6, |ui| { ui.label(seat.screens.len().to_string()); });
                ui.end_row();
            }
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
            ui.label(RichText::new(why).color(t.weak));
            if let Some(w) = &m.issue { ui.label(RichText::new(w).color(t.warn)); }
        });
    }
}

impl App {
    /// This PC's first problem in a few words: sent with its pings, and shown on its own card.
    pub fn own_problem(&self) -> Option<String> {
        self.missing.first().cloned().or_else(|| self.footage.warn()).or_else(|| self.sound.problem.as_ref().filter(|_| self.sound.on).map(|p| self.problem_words(p)))
    }

    pub fn seat_infos(&self) -> Vec<SeatInfo> {
        let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
        list(&self.doc["seats"]).iter().map(|s| {
            let outputs = list(&s["outputs"]);
            SeatInfo { name: s["name"].as_str().unwrap_or("?").to_string(),
                screens: outputs.iter().map(|o| o["name"].as_str().unwrap_or("Screen").to_string()).collect(),
                layers: outputs.iter().map(|o| list(&o["layers"]).len()).sum() }
        }).collect()
    }

    pub fn map_view(&self) -> MapView {
        let seats = self.seat_infos();
        let is_master = self.master.is_some();
        let err = (!is_master && self.shown.is_some()).then_some(self.tick_err * 1000.0);
        let mut all = vec![Machine { name: self.args.name.clone(), os: Some("win".into()), master: is_master, this_pc: true, err,
            ver: crate::VERSION.into(), warn: self.own_problem(), seat: Some(self.seat_name.clone()), issue: None }];
        if let Some(m) = &self.master {
            all.extend(m.peers(self.host()).into_iter().map(|p| Machine { name: p.name, os: p.os, master: false, this_pc: false, err: p.err,
                ver: p.ver, warn: p.warn, seat: p.seat, issue: None }));
        } else {
            // a follower: the other machines from the master's list (devices.rs)
            all.extend(self.listed_machines());
        }
        let japanese = self.prefs.japanese;
        let now = self.host();
        let peers = self.master.as_ref().map(|m| m.peers(now)).unwrap_or_default();
        MapView { machines: judge(&seats, all, crate::VERSION, japanese), seats, is_master, listed: !is_master && self.has_list(), japanese, status: self.status_lines(now, &peers) }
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
                if let (Some(c), Some(g)) = (&mut self.seat_map, &self.gpu) {
                    c.set_pace(false, true); // words once a second, so the Screens keep their time
                    c.paint_ui(g, self.prefs.theme, |ui| draw(ui, &view, &mut list, &mut tab, &mut cols));
                }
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
        ["A", "B", "C"].iter().map(|n| SeatInfo { name: n.to_string(), screens: vec!["Screen 1".into()], layers: 2 }).collect()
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
        let v = MapView { machines: judge(&seats(), sample(), "1.0", false), seats: seats(), is_master: true, listed: false, japanese: false, status };
        let (mut as_list, mut at) = (list, tab);
        let mut out = None;
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(760.0, 500.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| draw(ui, &v, &mut as_list, &mut at, &mut [0.0; COLS])));
        }
        assert_eq!((as_list, at), (list, tab), "nothing was pressed");
        let mut words = vec![];
        fn walk(s: &Shape, out: &mut Vec<String>) {
            match s { Shape::Text(t) => out.push(t.galley.text().to_string()), Shape::Vec(v) => for s in v { walk(s, out) }, _ => {} }
        }
        for c in &out.unwrap().shapes { walk(&c.shape, &mut words); }
        words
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
    fn the_debug_tab_has_the_status_instead_of_the_map() {
        let words = shown(false, 1);
        for want in ["Seat Map", "Debug", "2/3", "movie.mp4: 60.0 s  error +0.00 ms"] {
            assert!(words.iter().any(|w| w == want), "'{want}' is not shown in {words:?}");
        }
        assert!(!words.iter().any(|w| w == "Machines without a seat"), "{words:?}");
    }
}
