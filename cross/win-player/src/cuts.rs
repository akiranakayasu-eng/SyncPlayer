//! The Cut of the chosen layer's footage, in Properties (CutsView.swift): make it, then the rectangle's
//! numbers and the outline editor. A movie has at most one Cut. A Cut is a rectangle of the movie frame and, inside it, an
//! outline of corners and Bezier curves; a layer can show a Cut instead of the whole movie.
//! A submodule of panels.rs.
use super::*;
use crate::show::{flatten_points, Cut, CutPath, CutPoint};
use egui::{pos2, vec2, Pos2, Rect, Stroke};
use std::collections::BTreeSet;

const I_SCISSORS: &str = "\u{eae0}";
const I_PEN: &str = "\u{e3ac}";
const I_CURSOR: &str = "\u{e1dc}";
const I_WAND: &str = "\u{e6b6}";
const I_ADD_POINT: &str = "\u{e3d6}";
const I_POINT_OFF: &str = "\u{e32c}";
const I_SWAP_IN_OUT: &str = "\u{e18c}";
/// The crop mark: not the preview's "fit" arrows, which mean something else (Mac, Akira 2026-12-04).
const I_FIT: &str = "\u{e1d4}";
const I_CLEAR: &str = "\u{e69a}";
/// Phosphor rectangle-dashed: the frame back to the whole movie (Mac #169).
const I_WHOLE_FRAME: &str = "\u{e3f2}";
pub(super) const I_HAND: &str = "\u{e57c}";
/// arrow-clockwise: the pointer just outside a corner of the box (a turn).
const I_TURN: &str = "\u{e036}";
const MAX_ZOOM: f32 = 16.0;
/// Zoomed out down to half the window (Mac, Akira 2026-12-04); the picture can then be moved inside it.
const MIN_ZOOM: f32 = 0.5;

/// How near (points) a press must be to take a point or a handle.
const NEAR: f32 = 8.0;
const CYAN: Color32 = Color32::from_rgb(0, 220, 230);

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Tool { Move, #[default] Pen }

/// What a held press is dragging: a point, one of its handles, the handles of a new pen point, the
/// whole outline, the picked points together, a box around points, the view (Ctrl), a handle of the
/// transform box (0 top left, then clockwise to 7 left) or a turn of it, or nothing (a Shift-click).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip { Point(usize), Out(usize), In(usize), Pen(usize), Shape, Points, Marquee, Pan, Scale(usize), Rotate, Idle }

#[derive(Default)]
pub struct CutUi {
    /// The Cut (id) of the footage shown last (another one: the editor starts again).
    pub selected: Option<String>,
    pub tool: Tool,
    /// The point picked last.
    pub picked: Option<usize>,
    /// Every picked point (Shift-click, a box, Ctrl+A; as Illustrator).
    pub picks: BTreeSet<usize>,
    /// The picks before a box drag with Shift, and the box.
    marquee: (BTreeSet<usize>, Option<Rect>),
    /// A press without a drag: with the pen it deletes the point; on one of several picked points it picks only that one.
    pen_tap: Option<usize>,
    tap_reduce: Option<usize>,
    /// A Shift-press on a point under the transform box: without a drag it adds or takes away the point.
    tap_toggle: Option<usize>,
    /// Where the right-click menu was opened (the spot its items work on).
    menu_at: Option<Pos2>,
    /// The outline was pressed just now: Delete and Ctrl+A are its own (taken by `draw`).
    pub(super) pressed_here: bool,
    /// The view of the picture: how far it is zoomed in (0 or 1: all of it) and moved.
    pub zoom: f32,
    pub pan: egui::Vec2,
    /// The press under way: what it holds, the Cut as it was then, and where it began.
    drag: Option<(Grip, Cut, Pos2)>,
    /// Where the view was when a drag of it began.
    pan_from: egui::Vec2,
    /// The dimmed part drawn over the picture, and what it was made for.
    overlay: Option<(String, egui::TextureHandle)>,
    /// The window's own playback (Mac #149): where it is (None: it follows the show's position),
    /// whether it runs, and when it was last moved on. Nothing of it is sent anywhere.
    pub own_at: Option<f64>,
    pub own_playing: bool,
    own_tick: Option<std::time::Instant>,
    /// The hand tool: a left drag moves the view instead of editing.
    pub hand: bool,
    /// The background switch was pressed: the preview's setting goes to the next one (taken by `draw`).
    pub next_background: bool,
    /// The path being edited (0: the first one; Mac #158 `ap`). The editor works on `Cut::viewing(ap)`.
    pub ap: usize,
}

impl CutUi {
    /// Picks one point (None: none); `add` (Shift) takes it into or out of the picks instead.
    fn pick(&mut self, i: Option<usize>, add: bool) {
        match i {
            None => if !add { self.picks.clear(); self.picked = None; },
            Some(i) if add => if self.picks.remove(&i) { self.picked = self.picks.iter().next().copied(); } else { self.picks.insert(i); self.picked = Some(i); },
            Some(i) => { self.picks = [i].into(); self.picked = Some(i); }
        }
    }
    /// The position the window's picture is read at: its own, moved on while it plays, else the show's.
    pub fn shown_position(&mut self, show: f64) -> f64 {
        let now = std::time::Instant::now();
        if self.own_playing {
            let by = self.own_tick.map(|t| now.duration_since(t).as_secs_f64()).unwrap_or(0.0);
            self.own_at = Some(self.own_at.unwrap_or(show) + by);
        }
        self.own_tick = Some(now);
        self.own_at.unwrap_or(show)
    }
    /// The play / stop of the window alone: from the show's position the first time, then on from
    /// where it stopped.
    pub fn toggle_own_play(&mut self, show: f64) {
        if !self.own_playing && self.own_at.is_none() { self.own_at = Some(show); }
        self.own_playing = !self.own_playing;
        self.own_tick = Some(std::time::Instant::now());
    }
    /// The window's own playback back to its start (it keeps playing or stays stopped).
    pub fn rewind_own(&mut self) {
        // a hair past 0: the very start reads as "nothing played yet" (thumbs::spot)
        self.own_at = Some(0.02);
        self.own_tick = Some(std::time::Instant::now());
    }
    /// The window's own position set by hand (Mac #185: typed seconds or the bar); it keeps playing or
    /// stays stopped, and nothing is sent.
    pub fn set_own(&mut self, at: f64) {
        self.own_at = Some(at.max(0.02));
        self.own_tick = Some(std::time::Instant::now());
    }
    /// Back to following the show's position.
    pub fn follow_show(&mut self) { (self.own_at, self.own_playing, self.own_tick) = (None, false, None); }
    pub fn select_all(&mut self, points: usize) { self.picks = (0..points).collect(); self.picked = points.checked_sub(1); }
    /// How many times the window the picture is drawn (0, as at first, means 1).
    pub fn zoomed(&self) -> f32 { if self.zoom <= 0.0 { 1.0 } else { self.zoom } }
    /// Zooms to `to` keeping the spot under `anchor` (from the window's top left) where it is.
    fn set_zoom(&mut self, to: f32, anchor: egui::Vec2, window: egui::Vec2) {
        let (now, to) = (self.zoomed(), to.clamp(MIN_ZOOM, MAX_ZOOM));
        let spot = (anchor - self.pan) / now;
        self.zoom = to;
        self.pan = clamp_pan(anchor - spot * to, to, window);
    }
}

/// The view moved no further than keeps the window covered (zoomed in), or the picture inside the
/// window (zoomed out).
fn clamp_pan(pan: egui::Vec2, zoom: f32, window: egui::Vec2) -> egui::Vec2 {
    let range = |w: f32| { let e = w * (1.0 - zoom); (e.min(0.0), e.max(0.0)) };
    let ((x0, x1), (y0, y1)) = (range(window.x), range(window.y));
    vec2(pan.x.clamp(x0, x1), pan.y.clamp(y0, y1))
}

/// How much one wheel event zooms the Cut window, or None when it moves the view instead (Mac #144):
/// a mouse wheel (counted in lines or pages) always zooms, a touchpad (counted in points) only with
/// Ctrl or Alt held.
pub fn wheel_zoom(unit: egui::MouseWheelUnit, delta: egui::Vec2, ctrl_alt: bool) -> Option<f32> {
    let amount = if delta.y != 0.0 { delta.y } else { delta.x };
    if amount == 0.0 { return None; }
    match unit {
        egui::MouseWheelUnit::Point if ctrl_alt => Some((amount / 200.0).exp()),
        egui::MouseWheelUnit::Point => None,
        _ => Some(1.2f32.powf(amount.clamp(-3.0, 3.0))),
    }
}

fn put(out: &mut Vec<Action>, clip: &str, cut: Cut) { out.push(Action::Edit(Change::SetCut { clip: clip.to_string(), cut: Box::new(cut) })); }

#[allow(clippy::too_many_arguments)]
pub fn section(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, c: &ClipView, still: Option<egui::TextureId>) {
    let cut = c.cuts.first();
    if e.cuts.selected.as_ref() != cut.map(|k| &k.id) {
        e.cuts.selected = cut.map(|k| k.id.clone());
        (e.cuts.picked, e.cuts.drag) = (None, None);
        e.cuts.picks.clear();
        (e.cuts.zoom, e.cuts.pan) = (1.0, egui::Vec2::ZERO);
        e.cuts.follow_show();
        e.cuts.ap = 0;
        // An outline that is there already is for moving its points: start with the arrow.
        if cut.is_some_and(|k| !k.closed_paths().is_empty()) { e.cuts.tool = Tool::Move; }
    }
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(icon(I_SCISSORS, 12.0).color(weak(ui))).selectable(false));
        if cut.is_some() {
            let n = c.cut_uses.first().copied().unwrap_or(0);
            ui.label(RichText::new(if p.japanese { format!("使うレイヤー ×{n}") } else { format!("Layers ×{n}") }).small().color(weak(ui)));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(k) = cut {
                if tool(ui, I_MINUS, true, l(p, "Cut を消す（この映像を使うレイヤーは映像全体に戻る）", "Delete the Cut (layers using this movie show the whole movie again)")) {
                    out.push(Action::Edit(Change::RemoveCut { clip: c.id.clone(), cut: k.id.clone() }));
                }
            } else if tool(ui, I_PLUS, true, l(p, "この映像に Cut（一部分を切り出す形）を作る。作るとすぐ、この映像を使うレイヤーに反映される", "Make a Cut (a part of the movie, shaped as you like) for this movie. It shows at once on every layer using this movie")) {
                let taken = v.clips.iter().flat_map(|c| c.cuts.iter().map(|k| k.id.as_str()));
                let id = edit::new_cut_id(taken);
                e.cuts.pick(None, false);
                e.cuts.tool = Tool::Pen;
                out.push(Action::Edit(Change::AddCut { clip: c.id.clone(), id }));
            }
        });
    });
    let Some(k) = cut else {
        ui.add(egui::Label::new(RichText::new(l(p, "＋で Cut を作る。長方形で切り出し、多角形やベジェ曲線で形も切れる。作ると、この映像を使うレイヤーにすぐ反映される。",
            "Press + to make a Cut: a rectangle of the frame, shaped with polygon corners and Bezier curves. It shows at once on layers using this movie.")).small().color(weak(ui))).wrap());
        return;
    };    let mut name = k.name.clone();
    if ui.add(egui::TextEdit::singleline(&mut name).hint_text("Name").desired_width(ui.available_width())).changed() {
        put(out, &c.id, Cut { name, ..k.clone() });
    }
    let tip = l(p, "この Cut の長方形（映像の枠に対する割合、左上が 0）", "The Cut's rectangle (fraction of the movie frame, 0 = top left)");
    let rows: [(&str, f64, f64, f64, fn(&mut Cut, f64)); 4] = [("X", k.x, 0.0, 0.0, |c, v| c.x = v), ("Y", k.y, 0.0, 0.0, |c, v| c.y = v),
        ("W", k.w, 1.0, 100.0, |c, v| c.w = v), ("H", k.h, 1.0, 100.0, |c, v| c.h = v)];
    for (label, now, min, default, change) in rows {
        let r = ui.scope(|ui| slider_row(ui, t, p, label, now * 100.0, min..=100.0, default, 0.2, 1, " %", 100.0));
        if let Some(value) = r.inner {
            let mut cut = k.clone();
            change(&mut cut, value);
            cut.clamp();
            if cut != *k { put(out, &c.id, cut); }
        }
        r.response.on_hover_text(tip);
    }
    let video = c.info.map(|(w, h, ..)| w as f64 / h.max(1) as f64).unwrap_or(16.0 / 9.0);
    editor(ui, v, p, t, &mut e.cuts, out, &c.id, k, video, c.length, still);
    ui.add(egui::Label::new(RichText::new(l(p, "別の形も欲しいときは、レイヤーを複製（右クリック → 複製）する。複製したレイヤーは Cut もコピーされ、別々に編集できる。",
        "For another shape, duplicate the layer (right-click, Duplicate). The copy gets its own copy of the Cut.")).small().color(weak(ui))).wrap());
}

/// Draws and edits a Cut's outline on its part of the picture. Pen tool (Adobe's way): click for a
/// corner, click and drag for a curve. Arrow tool: drag points and handles.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn editor(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, s: &mut CutUi, out: &mut Vec<Action>, clip: &str, full: &Cut, video: f64, length: f64, still: Option<egui::TextureId>) {
    // one path at a time (Mac #158): the editor's Cut has the active path as its shape; changes go back into it
    // (not written back: a new path's number is kept until the show has it, a frame later)
    let ap = s.ap.min(full.path_count() - 1);
    let view = full.viewing(ap);
    let cut = &view;
    let set = |out: &mut Vec<Action>, clip: &str, next: Cut| put(out, clip, full.merged(ap, next));
    let has_closed = !full.closed_paths().is_empty();
    if s.picked.is_some_and(|i| i >= cut.shape.len()) { s.picked = None; }
    s.picks.retain(|&i| i < cut.shape.len());
    ui.horizontal_wrapped(|ui| {
        for (tool_, glyph, tip) in [(Tool::Move, I_CURSOR, l(p, "矢印: 点とハンドルをドラッグで動かす。空きをドラッグした枠で点を選ぶ", "Arrow: drag points and handles; drag a box on empty space to pick points")),
            (Tool::Pen, I_PEN, l(p, "ペン: クリックで角、ドラッグで曲線の点を足す。点をクリックすると消える（Alt でハンドルを片方だけ）", "Pen: click for a corner, drag for a curve point, click a point to delete it (Alt moves one handle)"))] {
            if ui.selectable_label(s.tool == tool_, icon(glyph, 13.0)).on_hover_text(tip).clicked() { s.tool = tool_; }
        }
        ui.separator();
        if tool(ui, I_ADD_POINT, cut.shape.len() >= 2, l(p, "線の途中に点を足す（線の上をクリック・右クリックでも）。点を選んでいれば、その次の線の真ん中に足す", "Add a point on the line (click the line or right-click). With a point selected, adds one in the middle of the next line")) {
            let mut c = cut.clone();
            let seg = s.picked.unwrap_or(c.shape.len() - 1).min(c.shape.len() - if c.open { 2 } else { 1 });
            let i = insert_point(&mut c, seg, 0.5);
            s.pick(Some(i), false);
            set(out, clip, c);
        }
        if tool(ui, I_WAND, !s.picks.is_empty() && cut.shape.len() >= 2, l(p, "選んだ点を角と曲線で切り替える", "Switch the selected points between corner and curve")) {
            set(out, clip, toggle_smooth_all(cut, &s.picks));
        }
        if tool(ui, I_POINT_OFF, !s.picks.is_empty(), l(p, "選んだ点を消す（Delete キー・右クリックでも）。3 点から 1 つ消すと形は消えて長方形に戻る（Ctrl+Z で戻せる）", "Delete the selected point (also the Delete key or a right-click). Deleting one of 3 points removes the outline (Ctrl+Z brings it back)")) {
            let left = delete_points(cut, &s.picks);
            if left.shape.is_empty() { s.ap = 0; }
            set(out, clip, left);
            s.pick(None, false);
        }
        if tool(ui, I_SWAP_IN_OUT, has_closed, l(p, "内と外を入れ替える", "Swap inside and outside")) { set(out, clip, Cut { invert: !cut.invert, ..cut.clone() }); }
        if tool(ui, I_FIT, has_closed && !cut.invert, l(p, "枠を形にぴったり合わせる（すべての閉じたパスを囲む。レイヤーの枠・四隅・メッシュが形に合う）", "Fit the frame to the shape (around every closed path; the layer's frame, corners and mesh then sit on the shape)")) {
            s.pick(None, false);
            let mut c = full.clone();
            c.fit_rect_to_shape();
            put(out, clip, c);
        }
        if tool(ui, I_WHOLE_FRAME, !full.is_whole_frame(), l(p, "枠を映像全体に戻す（「枠を形にぴったり合わせる」を取り消す。形は映像の中の同じ場所に残る）", "Put the frame back to the whole movie (undoes \"Fit the frame to the shape\"; the paths stay where they are in the movie)")) {
            reset_frame(s, out, clip, full);
        }
        if tool(ui, I_CLEAR, !cut.shape.is_empty() || !full.more.is_empty(), l(p, "パス（形）を全部消して長方形に戻す（Ctrl+Z で戻せる）", "Delete every path (back to the rectangle; Ctrl+Z brings it back)")) {
            delete_all_paths(p, s, out, clip, full);
        }
        ui.separator();
        // as in the preview (Mac): the zoom, the hand, the background; the wheel zooms
        // "View": only how the editor shows the picture, not the Cut nor the layer's Scale (Mac #156)
        let z = s.zoomed();
        let words = if (z - 1.0).abs() < 0.001 { l(p, "表示 全体", "View: all").to_string() } else if p.japanese { format!("表示 {:.0} %", z * 100.0) } else { format!("View {:.0} %", z * 100.0) };
        ui.label(RichText::new(words).small()).on_hover_text(l(p,
            "編集窓の見え方だけ。Cut の形や Layers の大きさ（Scale）は変わらない。ホイールで拡大・縮小（50%〜1600%）、手のひらツールかホイールのボタンで動かす",
            "Only how this editor shows the picture. The Cut's shape and the layer's Scale do not change. The wheel zooms (50 %–1600 %); the hand tool or the middle button moves"));
        let text = if s.hand { icon(I_HAND, 13.0).color(t.select) } else { icon(I_HAND, 13.0) };
        let hand = ui.add(egui::Button::new(text).frame(s.hand).min_size(vec2(24.0, 20.0)))
            .on_hover_text(l(p, "手のひらツール。左ドラッグで見る所を動かす。ダブルクリックで全体を表示", "Hand tool. A left drag moves the view. Double-click to show all"));
        if hand.double_clicked() { s.hand = !s.hand; (s.zoom, s.pan) = (1.0, egui::Vec2::ZERO); }
        else if hand.clicked() { s.hand = !s.hand; }
        let (sq, r) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::click());
        let sq = Rect::from_center_size(sq.center(), vec2(12.0, 12.0));
        super::paint_background(ui.painter(), sq, sq, p.preview_bg);
        ui.painter().rect_stroke(sq, 0.0, Stroke::new(1.0, if r.hovered() { t.select } else { t.weak }), egui::StrokeKind::Outside);
        let now = [l(p, "黒", "black"), l(p, "白", "white"), l(p, "透明グリッド", "transparency grid")][(p.preview_bg as usize).min(2)];
        let tip = if p.japanese { format!("背景: {now}（押すと切り替え。プレビューと同じ設定）") } else { format!("Background: {now} (click to switch; the same as the preview)") };
        if r.on_hover_text(tip).clicked() { s.next_background = true; }
        if tool(ui, I_RESET, (s.zoomed() - 1.0).abs() > 0.001 || s.pan != egui::Vec2::ZERO, l(p, "表示を全体に戻す（100%、移動もやめる）", "Reset the view (100 %, no pan)")) {
            (s.zoom, s.pan) = (1.0, egui::Vec2::ZERO);
        }
    });
    // the window's own position (Mac #185): the seconds (click to type, Return sets), a bar to drag,
    // the movie's length; with the window's play and back-to-start, and nothing is sent anywhere
    ui.horizontal(|ui| {
        // play / stop and back to the start sit beside the bar (Mac #195)
        // the window's own play / stop (Mac #149): not the show's, so a follower can use it and nothing is sent
        if tool(ui, if s.own_playing { I_PAUSE } else { I_PLAY }, true, l(p, "この窓の中だけで再生・停止。全体の再生やフォロワーとは無関係（何も送らない）。編集中の形のまま映りを見られる", "Play / stop inside this window only. Independent of the show's playback and the followers (nothing is sent). Watch the picture through the shape while you edit")) {
            s.toggle_own_play(v.position);
        }
        // back to the start of this window's own playback (Mac #156); it never follows the show's position by a button
        if tool(ui, I_SKIP_BACK, true, l(p, "この窓の再生を最初（0 秒）に戻す", "Back to the start (0 s) of this window's playback")) {
            s.rewind_own();
        }
        if s.own_playing { ui.ctx().request_repaint_after(std::time::Duration::from_millis(100)); }
        let len = length.max(0.0);
        let at = s.own_at.unwrap_or(v.position);
        let mut x = if len > 0.05 { at % len } else { at.max(0.0) };
        let typed = ui.add(egui::DragValue::new(&mut x).range(0.0..=len.max(0.01)).speed(0.0).fixed_decimals(2).suffix(" s").update_while_editing(false))
            .on_hover_text(l(p, "この窓の再生位置（押して秒数を打ち、Return で決める）。全体の再生やフォロワーには何も送らない", "This window's position (click to type seconds, Return sets). Nothing is sent to the show or the followers"));
        let total = crate::timefmt::time_string(len);
        let room = (ui.available_width() - 14.0 - total.chars().count() as f32 * 7.0).max(40.0);
        ui.spacing_mut().slider_width = room;
        let slid = ui.add(egui::Slider::new(&mut x, 0.0..=len.max(0.01)).show_value(false))
            .on_hover_text(l(p, "ドラッグでこの窓の再生位置を動かす（全体の再生には関係しない）", "Drag to move this window's position (the show's playback is not touched)"));
        ui.label(RichText::new(total).monospace().small());
        if typed.changed() || slid.changed() { s.set_own(x); }
    });
    let aspect = (video * cut.w / cut.h).clamp(0.2, 5.0) as f32;
    let mut size = vec2(ui.available_width(), ui.available_width() / aspect);
    if size.y > 260.0 { size = vec2(260.0 * aspect, 260.0); }
    let (window, r) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    // Over the picture (Mac #144): a mouse wheel zooms about the pointer; a touchpad's two-finger
    // scroll moves a zoomed view, and zooms with Ctrl (or Alt); a pinch zooms.
    if let Some(over) = r.hover_pos() {
        let (pinch, events) = ui.input(|i| (i.zoom_delta(), i.events.clone()));
        let mut taken = false;
        if pinch != 1.0 { s.set_zoom(s.zoomed() * pinch, over - window.min, window.size()); taken = true; }
        for ev in events {
            let egui::Event::MouseWheel { unit, delta, modifiers, .. } = ev else { continue };
            if let Some(by) = wheel_zoom(unit, delta, modifiers.command || modifiers.alt) {
                s.set_zoom(s.zoomed() * by, over - window.min, window.size());
                taken = true;
            } else if (s.zoomed() - 1.0).abs() > 0.001 && delta != egui::Vec2::ZERO {
                s.pan = clamp_pan(s.pan + delta, s.zoomed(), window.size());
                taken = true;
            }
        }
        // taken here: the column does not scroll with it
        if taken || (s.zoomed() - 1.0).abs() > 0.001 { ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO); }
    }
    // the wheel pressed in (the middle button) and dragged moves the view (Mac #144)
    if r.dragged_by(egui::PointerButton::Middle) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let moved = r.drag_delta();
        if moved != egui::Vec2::ZERO { s.pan = clamp_pan(s.pan + moved, s.zoomed(), window.size()); }
    }
    s.pan = clamp_pan(s.pan, s.zoomed(), window.size());
    // the whole picture, `zoom` times the window: points are measured on it
    let area = Rect::from_min_size(window.min + s.pan, window.size() * s.zoomed());
    let at = |x: f64, y: f64| pos2(area.min.x + x as f32 * area.width(), area.min.y + y as f32 * area.height());

    // the right-click menu, as the Mac's: its point and line are the spot that was clicked
    if r.secondary_clicked() { s.menu_at = r.interact_pointer_pos(); s.pressed_here = true; }
    r.context_menu(|ui| menu(ui, p, s, out, clip, full, ap, area));

    // the press: begins on the box, goes on wherever the pointer goes
    let (pressed, down, pointer, alt, shift, ctrl) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos(), i.modifiers.alt, i.modifiers.shift, i.modifiers.command));
    if let Some(pointer) = pointer {
        if pressed && r.contains_pointer() && s.drag.is_none() {
            s.pressed_here = true;
            (s.pen_tap, s.tap_reduce, s.tap_toggle) = (None, None, None);
            let mut start = cut.clone();
            let grip = if ctrl || s.hand {
                s.pan_from = s.pan;
                Grip::Pan
            } else if s.tool == Tool::Pen && cut.open && cut.shape.len() >= 3 && on_screen((cut.shape[0].x, cut.shape[0].y), area).distance(pointer) <= NEAR {
                // the pen on the first point of an open path closes it (Illustrator): it cuts from now on
                set(out, clip, Cut { open: false, ..cut.clone() });
                s.pick(None, false);
                out.push(Action::Notify(l(p, "パスを閉じました。ペンで別の所をクリックすると、別のパスを描けます", "Path closed. Click elsewhere with the pen to draw another path").to_string()));
                Grip::Idle
            } else if let Some(grip) = xform_hit(cut, &s.picks, pointer, area) {
                // the box is taken before the points; a click (no drag) on a point under it still picks as before
                if let Some(Grip::Point(i)) = hit(cut, &s.picks, pointer, area) {
                    if shift { s.tap_toggle = Some(i); } else { s.tap_reduce = Some(i); }
                }
                grip
            } else if let Some(grip) = hit(cut, &s.picks, pointer, area) {
                match grip {
                    // Shift-click adds or takes away a point
                    Grip::Point(i) if shift => { s.pick(Some(i), true); Grip::Idle }
                    // the whole selection is dragged; a plain click keeps only this point
                    Grip::Point(i) if s.picks.contains(&i) && s.picks.len() > 1 => { s.tap_reduce = Some(i); Grip::Points }
                    Grip::Point(i) => {
                        s.pick(Some(i), false);
                        if s.tool == Tool::Pen && (cut.is_closed() || cut.open) { s.pen_tap = Some(i); }
                        grip
                    }
                    _ => grip,
                }
            } else if let Some((j, i)) = other_point(full, ap, pointer, area) {
                // a point of another path: that path is the one edited from now on, and the point is picked
                s.ap = j;
                start = full.viewing(j);
                s.pick(Some(i), false);
                Grip::Point(i)
            } else if let Some((seg, at_t)) = line_hit(cut, pointer, area) {
                // on the line: a point is added there (pen or arrow); a drag right away moves it
                let i = insert_point(&mut start, seg, at_t);
                s.pick(Some(i), false);
                set(out, clip, start.clone());
                Grip::Point(i)
            } else if let Some(j) = closed_path_at(full, ap, pointer, area) {
                // inside a closed path: a drag moves that whole path (it becomes the one edited)
                if j != ap { s.ap = j; start = full.viewing(j); s.pick(None, false); }
                else if !shift { s.pick(None, false); }
                Grip::Shape
            } else if s.tool == Tool::Pen {
                let (x, y) = unit(pointer, area);
                let point = CutPoint { x, y, out: None, inn: None };
                if cut.is_closed() {
                    // the path edited is closed: a new path starts here (open until its first point is clicked)
                    let mut c = full.clone();
                    c.more.push(CutPath { points: vec![point], open: true });
                    s.ap = c.path_count() - 1;
                    start = c.viewing(s.ap);
                    put(out, clip, c);
                    s.pick(Some(0), false);
                    Grip::Pen(0)
                } else {
                    if start.shape.is_empty() { start.open = true; }   // the first path starts open too
                    start.shape.push(point);
                    let i = start.shape.len() - 1;
                    s.pick(Some(i), false);
                    set(out, clip, start.clone());
                    Grip::Pen(i)
                }
            } else {
                // empty space with the arrow: a box that picks the points inside it (Shift adds)
                s.marquee = (if shift { s.picks.clone() } else { BTreeSet::new() }, None);
                if !shift { s.pick(None, false); }
                Grip::Marquee
            };
            s.drag = Some((grip, start, pointer));
        } else if let Some((grip, start, from)) = &s.drag {
            let (grip, from) = (*grip, *from);
            let moved = pointer - from;
            if down && moved != vec2(0.0, 0.0) {
                if grip == Grip::Pan {
                    s.pan = clamp_pan(s.pan_from + moved, s.zoomed(), window.size());
                } else if grip == Grip::Marquee {
                    let r = Rect::from_two_pos(from, pointer);
                    s.marquee.1 = Some(r);
                    s.picks = s.marquee.0.iter().copied().chain(start.shape.iter().enumerate().filter(|(_, q)| r.contains(at(q.x, q.y))).map(|(i, _)| i)).collect();
                    s.picked = s.picks.iter().next_back().copied();
                } else if grip != Grip::Idle {
                    let next = match grip {
                        Grip::Scale(_) | Grip::Rotate => transformed(start, &s.picks, grip, from, pointer, area, shift, alt),
                        _ => dragged(start, grip, &s.picks, ((moved.x / area.width()) as f64, (moved.y / area.height()) as f64), unit(pointer, area), alt),
                    };
                    if next != *cut { set(out, clip, next); }
                }
            }
        }
    }
    if !down {
        if let Some((_, _, from)) = s.drag.take() {
            if pointer.map(|q| q.distance(from) < 3.0).unwrap_or(true) {
                if let Some(i) = s.pen_tap {
                    let left = delete_points(cut, &[i].into());
                    if left.shape.is_empty() { s.ap = 0; }
                    set(out, clip, left);
                    s.pick(None, false);
                }
                else if let Some(i) = s.tap_reduce { s.pick(Some(i), false); }
                else if let Some(i) = s.tap_toggle { s.pick(Some(i), true); }
            }
        }
        (s.pen_tap, s.tap_reduce, s.tap_toggle, s.marquee.1) = (None, None, None, None);
    }
    // the pointer shows what a press would do, already when it is only over it (Mac #158)
    let over = match &s.drag {
        Some((grip, _, _)) => Some((*grip, true)),
        None if r.hovered() && !r.dragged_by(egui::PointerButton::Middle) => pointer.and_then(|q| if s.hand || ctrl { Some(Grip::Pan) } else { xform_hit(cut, &s.picks, q, area) }).map(|g| (g, false)),
        None => None,
    };
    if let Some((grip, dragging)) = over {
        if let Some(icon) = pointer_for(grip, dragging) { ui.ctx().set_cursor_icon(icon); }
        if grip == Grip::Rotate {
            // no turning arrow among the system pointers: one is drawn where the pointer is
            if let Some(q) = pointer {
                let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("cut-turn-pointer")));
                let font = egui::FontId::new(18.0, egui::FontFamily::Name(crate::fonts::ICONS.into()));
                for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
                    top.text(q + d, egui::Align2::CENTER_CENTER, I_TURN, font.clone(), Color32::BLACK);
                }
                top.text(q, egui::Align2::CENTER_CENTER, I_TURN, font, Color32::WHITE);
            }
        }
    }

    let picture = ui.painter_at(window);
    let painter = ui.painter_at(window.expand(5.0));
    picture.rect_filled(window, 4.0, Color32::BLACK);
    if let Some(tex) = still {
        let uv = Rect::from_min_size(pos2(cut.x as f32, cut.y as f32), vec2(cut.w as f32, cut.h as f32));
        picture.image(tex, area, uv, Color32::WHITE);
    }
    if has_closed {
        // outside every closed path dimmed (inside, when swapped; Mac #158)
        let key = format!("{:?}{:?}{}{}{video:.4}{:.4}", full.shape, full.more, full.open, full.invert, full.w / full.h);
        if s.overlay.as_ref().map(|o| o.0 != key).unwrap_or(true) {
            let (w, h, mask) = full.mask_picture(video, 384);
            let dim: Vec<u8> = mask.chunks(4).flat_map(|px| [0, 0, 0, ((255 - px[0]) as u32 * 150 / 255) as u8]).collect();
            let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &dim);
            s.overlay = Some((key, ui.ctx().load_texture("cut-outline", image, egui::TextureOptions::LINEAR)));
        }
        if let Some((_, tex)) = &s.overlay { picture.image(tex.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
    }
    // the other paths: thin lines and small points (press one to edit it); open ones yellow
    for j in (0..full.path_count()).filter(|&j| j != ap) {
        let q = full.path(j);
        if q.points.len() < 2 { continue; }
        let line: Vec<Pos2> = flatten_points(&q.points, q.open, 1.0, 1.0).into_iter().map(|(x, y)| at(x, y)).collect();
        let stroke = Stroke::new(1.0, if q.open { Color32::YELLOW.gamma_multiply(0.8) } else { Color32::from_white_alpha(215) });
        painter.add(if q.open { egui::Shape::line(line, stroke) } else { egui::Shape::closed_line(line, stroke) });
        for pt in &q.points {
            painter.rect(Rect::from_center_size(at(pt.x, pt.y), vec2(5.0, 5.0)), 0.0, Color32::from_white_alpha(205), Stroke::new(0.5, Color32::BLACK), egui::StrokeKind::Middle);
        }
    }
    // the path edited: white when closed, yellow while open (it does not cut yet)
    if cut.shape.len() >= 2 {
        let line: Vec<Pos2> = cut.flatten(1.0, 1.0).into_iter().map(|(x, y)| at(x, y)).collect();
        let stroke = Stroke::new(1.5, if cut.open { Color32::YELLOW } else { Color32::WHITE });
        painter.add(if cut.open { egui::Shape::line(line, stroke) } else { egui::Shape::closed_line(line, stroke) });
    }
    // with the pen, the first point of an open path closes it: a green ring shows it
    if s.tool == Tool::Pen && cut.open && cut.shape.len() >= 3 {
        painter.circle_stroke(at(cut.shape[0].x, cut.shape[0].y), 8.0, Stroke::new(2.0, Color32::from_rgb(60, 200, 90)));
    }
    for (i, point) in cut.shape.iter().enumerate() {
        let here = at(point.x, point.y);
        if s.picks.contains(&i) {
            for (x, y) in [point.out, point.inn].into_iter().flatten() {
                painter.line_segment([here, at(x, y)], Stroke::new(1.0, CYAN));
                painter.circle_filled(at(x, y), 3.5, CYAN);
            }
        }
        let square = Rect::from_center_size(here, vec2(8.0, 8.0));
        painter.rect(square, 0.0, if s.picks.contains(&i) { CYAN } else { Color32::WHITE }, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Middle);
    }
    // the box around the picked points (Illustrator's bounding box): a handle scales them (Shift keeps
    // the proportions, Alt scales about the centre), a drag just outside a corner turns them
    if let Some(b) = xform_box(cut, &s.picks, area).filter(|_| s.marquee.1.is_none()) {
        painter.rect_stroke(b, 0.0, Stroke::new(1.0, CYAN), egui::StrokeKind::Middle);
        for h in xform_handles(b) { painter.rect(Rect::from_center_size(h, vec2(8.0, 8.0)), 0.0, Color32::WHITE, Stroke::new(1.0, CYAN), egui::StrokeKind::Middle); }
    }
    if let Some(m) = s.marquee.1 {
        painter.rect(m, 0.0, Color32::from_rgba_unmultiplied(0, 220, 230, 30), Stroke::new(1.0, CYAN), egui::StrokeKind::Middle);
    }
    // where a click would add a point (+ on the line) or, with the pen, delete one (- on the point)
    if let Some(q) = r.hover_pos().filter(|&q| s.drag.is_none() && cut.shape.len() >= 2 && xform_hit(cut, &s.picks, q, area).is_none()) {
        let point = hit(cut, &s.picks, q, area);
        if let (None, Some((seg, at_t))) = (point, line_hit(cut, q, area)) {
            let (x, y) = segment_point(cut, seg, at_t);
            let c = at(x, y);
            painter.circle(c, 6.0, Color32::from_rgb(60, 200, 90), Stroke::new(1.0, Color32::BLACK));
            painter.line_segment([c - vec2(3.5, 0.0), c + vec2(3.5, 0.0)], Stroke::new(1.5, Color32::BLACK));
            painter.line_segment([c - vec2(0.0, 3.5), c + vec2(0.0, 3.5)], Stroke::new(1.5, Color32::BLACK));
        } else if let (Tool::Pen, Some(Grip::Point(i))) = (s.tool, point.filter(|&g| !(cut.open && g == Grip::Point(0)))) {
            let c = at(cut.shape[i].x, cut.shape[i].y);
            painter.circle_filled(c, 7.0, Color32::from_rgb(220, 60, 50));
            painter.line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], Stroke::new(1.8, Color32::WHITE));
        }
    }
    let words = if !has_closed { l(p, "ペンで点を打ち、最初の点をクリックすると閉じて形（クローズパス）になる。開いたままの線（オープンパス）は切り抜きに使わない。閉じたあとにペンで別の所をクリックすると、別のパスを描ける",
        "Click points with the pen, then click the first point to close the path. An open path is not used for the cut. After closing, click elsewhere with the pen to draw another path").to_string() }
        else if p.japanese { format!("{} 点。形の中をドラッグで形ごと動かす。矢印で空きをドラッグした枠・Shift クリック・Ctrl+A で点を複数選べる。線の上をクリックで点を足す（ペンで点をクリックすると消える）。ハンドルで曲線", cut.shape.len()) }
        else { format!("{} points. Drag inside the shape to move all of it. With the arrow, drag a box on empty space, Shift-click or press Ctrl+A to pick several points. Click the line to add a point (with the pen, click a point to delete it). Drag handles for curves", cut.shape.len()) };
    ui.add(egui::Label::new(RichText::new(words).size(t.small).color(weak(ui))).wrap());
}

/// The items of the outline's right-click menu (CutsView.swift `contextItems`).
#[allow(clippy::too_many_arguments)]
fn menu(ui: &mut Ui, p: &Prefs, s: &mut CutUi, out: &mut Vec<Action>, clip: &str, full: &Cut, ap: usize, area: Rect) {
    let view = full.viewing(ap);
    let cut = &view;
    let set = |out: &mut Vec<Action>, clip: &str, next: Cut| put(out, clip, full.merged(ap, next));
    let Some(at) = s.menu_at else { return };
    let point = match hit(cut, &BTreeSet::new(), at, area) { Some(Grip::Point(i)) => Some(i), _ => None };
    let line = if point.is_none() { line_hit(cut, at, area) } else { None };
    let has = !cut.shape.is_empty();
    let item = |ui: &mut Ui, on: bool, text: &str| {
        let yes = ui.add_enabled(on, egui::Button::new(text)).clicked();
        if yes { ui.close(); }
        yes
    };
    if item(ui, line.is_some(), l(p, "ここに点を追加", "Add a Point Here")) {
        if let Some((seg, t)) = line {
            let mut c = cut.clone();
            let i = insert_point(&mut c, seg, t);
            s.pick(Some(i), false);
            set(out, clip, c);
        }
    }
    // on a point that is not among the picked ones, the item is for it alone
    let take = |s: &mut CutUi| if let Some(i) = point { if !s.picks.contains(&i) { s.pick(Some(i), false); } };
    if item(ui, point.is_some(), l(p, "この頂点を削除", "Delete This Point")) {
        take(s);
        let left = delete_points(cut, &s.picks);
        if left.shape.is_empty() { s.ap = 0; }
        set(out, clip, left);
        s.pick(None, false);
    }
    if item(ui, point.is_some(), l(p, "この頂点を角と曲線で切り替える", "Switch This Point Between Corner and Curve")) {
        take(s);
        set(out, clip, toggle_smooth_all(cut, &s.picks));
    }
    if item(ui, has, l(p, "すべての点を選ぶ", "Select All Points")) { s.select_all(cut.shape.len()); }
    if item(ui, !full.is_whole_frame(), l(p, "枠を映像全体に戻す", "Reset the Frame to the Whole Movie")) { reset_frame(s, out, clip, full); }
    if item(ui, has, l(p, "このパスを削除", "Delete This Path")) {
        s.pick(None, false);
        s.ap = 0;
        let mut c = full.clone();
        if ap == 0 { (c.shape, c.open) = (vec![], false); } else if ap - 1 < c.more.len() { c.more.remove(ap - 1); }
        c.normalize_paths();
        put(out, clip, c);
        out.push(Action::Notify(l(p, "このパスを消しました（Ctrl+Z で戻せます）", "This path deleted (Ctrl+Z brings it back)").to_string()));
    }
    if item(ui, has || !full.more.is_empty(), l(p, "パス（形）を全部削除", "Delete Every Path")) { delete_all_paths(p, s, out, clip, full); }
    if item(ui, !full.closed_paths().is_empty(), l(p, "内と外を入れ替える", "Swap Inside and Outside")) { set(out, clip, Cut { invert: !cut.invert, ..cut.clone() }); }
}

/// The frame back to the whole movie, the paths staying in place (Mac #169 resetRectToFrame).
fn reset_frame(s: &mut CutUi, out: &mut Vec<Action>, clip: &str, full: &Cut) {
    s.pick(None, false);
    let mut c = full.clone();
    c.reset_rect_to_frame();
    put(out, clip, c);
}

/// Every path goes (back to the rectangle), as the Mac's deleteAllPaths.
fn delete_all_paths(p: &Prefs, s: &mut CutUi, out: &mut Vec<Action>, clip: &str, full: &Cut) {
    s.pick(None, false);
    s.ap = 0;
    put(out, clip, Cut { shape: vec![], open: false, more: vec![], invert: false, ..full.clone() });
    out.push(Action::Notify(l(p, "パスを全部消しました（Ctrl+Z で戻せます）", "Every path deleted (Ctrl+Z brings it back)").to_string()));
}

/// A point of a path other than the one edited under the press: (path, point).
pub fn other_point(full: &Cut, ap: usize, at: Pos2, area: Rect) -> Option<(usize, usize)> {
    (0..full.path_count()).filter(|&j| j != ap).find_map(|j| {
        full.path(j).points.iter().enumerate().rev().find(|(_, q)| on_screen((q.x, q.y), area).distance(at) <= NEAR).map(|(i, _)| (j, i))
    })
}

/// The closed path whose inside is under the press; the one edited is looked at first.
pub fn closed_path_at(full: &Cut, ap: usize, at: Pos2, area: Rect) -> Option<usize> {
    std::iter::once(ap).chain((0..full.path_count()).filter(|&j| j != ap)).find(|&j| inside(&full.viewing(j), at, area))
}

/// A press as fractions of the box, kept inside it.
fn unit(at: Pos2, area: Rect) -> (f64, f64) {
    ((((at.x - area.min.x) / area.width().max(1.0)) as f64).clamp(0.0, 1.0), (((at.y - area.min.y) / area.height().max(1.0)) as f64).clamp(0.0, 1.0))
}

/// What is under a press (the handles of the picked points first, then the points, front first).
pub fn hit(cut: &Cut, picks: &BTreeSet<usize>, at: Pos2, area: Rect) -> Option<Grip> {
    let near = |x: f64, y: f64| pos2(area.min.x + x as f32 * area.width(), area.min.y + y as f32 * area.height()).distance(at) <= NEAR;
    for (&k, p) in picks.iter().filter_map(|k| cut.shape.get(*k).map(|p| (k, p))) {
        if p.out.is_some_and(|(x, y)| near(x, y)) { return Some(Grip::Out(k)); }
        if p.inn.is_some_and(|(x, y)| near(x, y)) { return Some(Grip::In(k)); }
    }
    cut.shape.iter().enumerate().rev().find(|(_, p)| near(p.x, p.y)).map(|(i, _)| Grip::Point(i))
}

/// The box (on screen) around the picked points, when there are two or more (CutsView.swift xformBox).
pub fn xform_box(cut: &Cut, picks: &BTreeSet<usize>, area: Rect) -> Option<Rect> {
    let at: Vec<Pos2> = picks.iter().filter_map(|&i| cut.shape.get(i)).map(|p| on_screen((p.x, p.y), area)).collect();
    if at.len() < 2 { return None; }
    let b = at.iter().fold(Rect::NOTHING, |mut b, &p| { b.extend_with(p); b });
    Some(Rect::from_min_size(b.min, vec2(b.width().max(1.0), b.height().max(1.0))))
}

/// The 8 handles: 0 top left, 1 top, 2 top right, 3 right, 4 bottom right, 5 bottom, 6 bottom left, 7 left.
pub fn xform_handles(b: Rect) -> [Pos2; 8] {
    [b.left_top(), b.center_top(), b.right_top(), b.right_center(), b.right_bottom(), b.center_bottom(), b.left_bottom(), b.left_center()]
}

/// A handle of the box under the press, or just outside a corner (7 to 22 points): a turn.
pub fn xform_hit(cut: &Cut, picks: &BTreeSet<usize>, at: Pos2, area: Rect) -> Option<Grip> {
    let b = xform_box(cut, picks, area)?;
    let handles = xform_handles(b);
    if let Some(i) = handles.iter().position(|h| h.distance(at) <= 7.0) { return Some(Grip::Scale(i)); }
    let outside = !b.expand(1.0).contains(at);
    [0, 2, 4, 6].iter().any(|&i| { let d = handles[i].distance(at); d > 7.0 && d <= 22.0 && outside }).then_some(Grip::Rotate)
}

/// The system pointer for what a press does (Mac #158): the box's sides and corners scale (two-way
/// arrows), the hand moves the view (open, closed while dragging). A turn hides it: its arrow is drawn.
pub fn pointer_for(grip: Grip, dragging: bool) -> Option<egui::CursorIcon> {
    use egui::CursorIcon as C;
    Some(match grip {
        Grip::Pan => if dragging { C::Grabbing } else { C::Grab },
        Grip::Scale(0 | 4) => C::ResizeNwSe,
        Grip::Scale(2 | 6) => C::ResizeNeSw,
        Grip::Scale(1 | 5) => C::ResizeVertical,
        Grip::Scale(_) => C::ResizeHorizontal,
        Grip::Rotate => C::None,
        _ => return None,
    })
}

/// The picked points and their handles scaled or turned, from the Cut as it was at the press; the
/// results are kept inside the frame (CutsView.swift applyXform).
#[allow(clippy::too_many_arguments)]
pub fn transformed(start: &Cut, picks: &BTreeSet<usize>, grip: Grip, from: Pos2, to: Pos2, area: Rect, shift: bool, alt: bool) -> Cut {
    let mut cut = start.clone();
    let Some(b) = xform_box(start, picks, area) else { return cut };
    let (middle, handles) = (b.center(), xform_handles(b));
    let map: Box<dyn Fn(Pos2) -> Pos2> = match grip {
        Grip::Scale(h) if h < 8 => {
            let corner = h % 2 == 0;
            let (upright, sideways) = (h == 1 || h == 5, h == 3 || h == 7);
            // the opposite handle stays (Alt: the centre)
            let anchor = if alt { middle } else { handles[(h + 4) % 8] };
            let grabbed = handles[h];
            let by = |to: f32, a: f32, g: f32| if (g - a).abs() > 0.5 { (to - a) / (g - a) } else { 1.0 };
            let mut sx = if corner || sideways { by(to.x, anchor.x, grabbed.x) } else { 1.0 };
            let mut sy = if corner || upright { by(to.y, anchor.y, grabbed.y) } else { 1.0 };
            if shift {
                let u = if corner { if sx.abs() > sy.abs() { sx } else { sy } } else if upright { sy } else { sx };
                (sx, sy) = if corner { (u.abs().copysign(sx), u.abs().copysign(sy)) } else { (u, u) };
            }
            let a = pos2(if upright { middle.x } else { anchor.x }, if sideways { middle.y } else { anchor.y });
            Box::new(move |p: Pos2| pos2(a.x + (p.x - a.x) * sx, a.y + (p.y - a.y) * sy))
        }
        Grip::Rotate => {
            let mut angle = (to - middle).angle() - (from - middle).angle();
            if shift { let step = std::f32::consts::PI / 12.0; angle = (angle / step).round() * step; }
            let (sin, cos) = angle.sin_cos();
            Box::new(move |p: Pos2| { let d = p - middle; pos2(middle.x + d.x * cos - d.y * sin, middle.y + d.x * sin + d.y * cos) })
        }
        _ => return cut,
    };
    let go = |p: (f64, f64)| unit(map(on_screen(p, area)), area);
    for &i in picks {
        if let Some(p) = cut.shape.get_mut(i) {
            (p.x, p.y) = go((p.x, p.y));
            p.out = p.out.map(go);
            p.inn = p.inn.map(go);
        }
    }
    cut
}

fn on_screen(p: (f64, f64), area: Rect) -> Pos2 { pos2(area.min.x + p.0 as f32 * area.width(), area.min.y + p.1 as f32 * area.height()) }

/// The four Bezier points of the line from point seg to the next.
fn controls(cut: &Cut, seg: usize) -> [(f64, f64); 4] {
    let (a, b) = (&cut.shape[seg], &cut.shape[(seg + 1) % cut.shape.len()]);
    [(a.x, a.y), a.out.unwrap_or((a.x, a.y)), b.inn.unwrap_or((b.x, b.y)), (b.x, b.y)]
}

fn lerp(p: (f64, f64), q: (f64, f64), t: f64) -> (f64, f64) { (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t) }

pub(crate) fn segment_point(cut: &Cut, seg: usize, t: f64) -> (f64, f64) {
    let [a, b, c, d] = controls(cut, seg);
    let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
    lerp(lerp(ab, bc, t), lerp(bc, cd, t), t)
}

/// The spot of the outline's line nearest the press (within 7 points): (segment, how far along it).
pub fn line_hit(cut: &Cut, at: Pos2, area: Rect) -> Option<(usize, f64)> {
    if cut.shape.len() < 2 { return None; }
    let mut best = None;
    let mut near = 7.0;
    // an open path has no side from its last point back to the first
    for seg in 0..cut.shape.len() - usize::from(cut.open) {
        for k in 1..32 {
            let t = k as f64 / 32.0;
            let (x, y) = segment_point(cut, seg, t);
            let d = pos2(area.min.x + x as f32 * area.width(), area.min.y + y as f32 * area.height()).distance(at);
            if d < near { (near, best) = (d, Some((seg, t))); }
        }
    }
    best
}

/// A point added on the line, the outline keeping its form (de Casteljau). Returns its number.
pub fn insert_point(cut: &mut Cut, seg: usize, t: f64) -> usize {
    let t = t.clamp(0.02, 0.98);
    let j = (seg + 1) % cut.shape.len();
    let (has_out, has_in) = (cut.shape[seg].out.is_some(), cut.shape[j].inn.is_some());
    let [a, b, c, d] = controls(cut, seg);
    let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
    let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
    let m = lerp(abc, bcd, t);
    let curved = has_out || has_in;
    if has_out { cut.shape[seg].out = Some(ab); }
    if has_in { cut.shape[j].inn = Some(cd); }
    cut.shape.insert(seg + 1, CutPoint { x: m.0, y: m.1, out: curved.then_some(bcd), inn: curved.then_some(abc) });
    seg + 1
}

/// Whether the press is inside the outline (even-odd).
pub fn inside(cut: &Cut, at: Pos2, area: Rect) -> bool {
    if !cut.is_closed() || !area.contains(at) { return false; }
    let (x, y) = (((at.x - area.min.x) / area.width()) as f64, ((at.y - area.min.y) / area.height()) as f64);
    let poly = cut.flatten(1.0, 1.0);
    (0..poly.len()).filter(|&i| {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        (p.1 <= y) != (q.1 <= y) && p.0 + (y - p.1) / (q.1 - p.1) * (q.0 - p.0) > x
    }).count() % 2 == 1
}

/// Moves these points with their handles, as far as all of them stay inside the frame (a handle
/// already outside does not pull the rest along).
fn shift_points(cut: &mut Cut, ids: &BTreeSet<usize>, by: (f64, f64)) {
    let all: Vec<(f64, f64)> = ids.iter().filter_map(|&i| cut.shape.get(i)).flat_map(|p| [Some((p.x, p.y)), p.out, p.inn].into_iter().flatten()).collect();
    if all.is_empty() { return; }
    let room = |v: f64, of: fn(&(f64, f64)) -> f64| {
        let lo = all.iter().map(of).fold(f64::INFINITY, f64::min);
        let hi = all.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        v.clamp((-lo).min(0.0), (1.0 - hi).max(0.0))
    };
    let (dx, dy) = (room(by.0, |p| p.0), room(by.1, |p| p.1));
    let go = |(a, b): (f64, f64)| (a + dx, b + dy);
    for &i in ids {
        if let Some(p) = cut.shape.get_mut(i) {
            (p.x, p.y) = go((p.x, p.y));
            p.out = p.out.map(go);
            p.inn = p.inn.map(go);
        }
    }
}

/// The Cut after a drag by y (fractions of the box) of grip, the pointer now at 	o; lt
/// moves one handle alone.
pub fn dragged(start: &Cut, grip: Grip, picks: &BTreeSet<usize>, by: (f64, f64), to: (f64, f64), alt: bool) -> Cut {
    let mut cut = start.clone();
    match grip {
        Grip::Point(i) => if let Some(p) = cut.shape.get_mut(i) {
            let (x, y) = ((p.x + by.0).clamp(0.0, 1.0), (p.y + by.1).clamp(0.0, 1.0));
            let (dx, dy) = (x - p.x, y - p.y);
            (p.x, p.y) = (x, y);
            p.out = p.out.map(|(a, b)| (a + dx, b + dy));
            p.inn = p.inn.map(|(a, b)| (a + dx, b + dy));
        },
        // smooth: the other handle mirrors it
        Grip::Out(i) => if let Some(p) = cut.shape.get_mut(i) {
            p.out = Some(to);
            if !alt { p.inn = Some((2.0 * p.x - to.0, 2.0 * p.y - to.1)); }
        },
        Grip::In(i) => if let Some(p) = cut.shape.get_mut(i) {
            p.inn = Some(to);
            if !alt { p.out = Some((2.0 * p.x - to.0, 2.0 * p.y - to.1)); }
        },
        // dragging out of a new point pulls its curve handles out
        Grip::Pen(i) => if by.0.abs() + by.1.abs() > 0.01 {
            if let Some(p) = cut.shape.get_mut(i) {
                p.out = Some(to);
                p.inn = Some((2.0 * p.x - to.0, 2.0 * p.y - to.1));
            }
        },
        Grip::Shape => { let all = (0..cut.shape.len()).collect(); shift_points(&mut cut, &all, by); }
        Grip::Points => shift_points(&mut cut, picks, by),
        // the box's drags are `transformed`
        Grip::Marquee | Grip::Pan | Grip::Scale(_) | Grip::Rotate | Grip::Idle => {}
    }
    cut
}

pub fn toggle_smooth(cut: &Cut, i: usize) -> Cut {
    let mut c = cut.clone();
    let n = c.shape.len();
    if i >= n || n < 2 { return c; }
    if c.shape[i].out.is_some() || c.shape[i].inn.is_some() {
        (c.shape[i].out, c.shape[i].inn) = (None, None);
    } else {
        // an open path has no side before its first point or after its last one
        let (a, b) = if c.open { (c.shape[i.saturating_sub(1)].clone(), c.shape[(i + 1).min(n - 1)].clone()) } else { (c.shape[(i + n - 1) % n].clone(), c.shape[(i + 1) % n].clone()) };
        let p = c.shape[i].clone();
        let (dx, dy) = ((b.x - a.x) / 6.0, (b.y - a.y) / 6.0);
        c.shape[i].out = Some((p.x + dx, p.y + dy));
        c.shape[i].inn = Some((p.x - dx, p.y - dy));
    }
    c
}

/// All picked points go the way the first one needs: curves become corners, or corners curves.
pub fn toggle_smooth_all(cut: &Cut, picks: &BTreeSet<usize>) -> Cut {
    let curved = |p: &CutPoint| p.out.is_some() || p.inn.is_some();
    let Some(to_corner) = picks.iter().next().and_then(|&i| cut.shape.get(i)).map(curved) else { return cut.clone() };
    picks.iter().fold(cut.clone(), |c, &i| if c.shape.get(i).is_some_and(|p| curved(p) == to_corner) { toggle_smooth(&c, i) } else { c })
}

pub fn delete_points(cut: &Cut, picks: &BTreeSet<usize>) -> Cut {
    let mut c = cut.clone();
    for &i in picks.iter().rev() { if i < c.shape.len() { c.shape.remove(i); } }
    // fewer than 3 points is no closed path; an open one goes with its last point
    if !c.open && c.shape.len() < 3 { c.shape.clear(); }
    if c.shape.is_empty() { c.open = false; }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_zooms_out_to_half_and_moves_inside_the_window() {
        let window = vec2(400.0, 200.0);
        let mut s = CutUi::default();
        assert_eq!(s.zoomed(), 1.0);
        s.set_zoom(0.1, window / 2.0, window);
        assert_eq!(s.zoomed(), MIN_ZOOM);
        // the half-size picture stays inside the window, wherever it is moved
        assert_eq!(clamp_pan(vec2(-50.0, 500.0), MIN_ZOOM, window), vec2(0.0, 100.0));
        assert_eq!(clamp_pan(vec2(120.0, 30.0), MIN_ZOOM, window), vec2(120.0, 30.0));
        // zoomed in it still covers the window
        assert_eq!(clamp_pan(vec2(10.0, -500.0), 2.0, window), vec2(0.0, -200.0));
    }

    #[test]
    fn a_mouse_wheel_zooms_and_a_touchpad_moves() {
        use egui::MouseWheelUnit::{Line, Page, Point};
        assert!(wheel_zoom(Line, vec2(0.0, 1.0), false).unwrap() > 1.0);
        assert!(wheel_zoom(Line, vec2(0.0, -1.0), false).unwrap() < 1.0);
        assert!(wheel_zoom(Page, vec2(0.0, 1.0), false).is_some());
        assert_eq!(wheel_zoom(Point, vec2(0.0, 30.0), false), None);
        assert!(wheel_zoom(Point, vec2(0.0, 30.0), true).unwrap() > 1.0);
        assert_eq!(wheel_zoom(Line, vec2(0.0, 0.0), false), None);
    }

    fn square() -> Cut {
        let p = |x, y| CutPoint { x, y, out: None, inn: None };
        Cut { id: "k1".into(), name: "Cut 1".into(), x: 0.0, y: 0.0, w: 0.5, h: 0.5, invert: false, open: false, more: vec![], shape: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)] }
    }

    #[test]
    fn the_box_of_the_picked_points_scales_and_turns_them() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let mut c = square();
        c.shape[0].out = Some((0.3, 0.2));
        let all: BTreeSet<usize> = (0..4).collect();
        // the box is 20..80: handles, then just outside a corner, nothing inside or far off
        assert_eq!(xform_box(&c, &all, area), Some(Rect::from_min_max(pos2(20.0, 20.0), pos2(80.0, 80.0))));
        assert_eq!(xform_box(&c, &[0].into(), area), None, "one point has no box");
        assert_eq!(xform_hit(&c, &all, pos2(82.0, 83.0), area), Some(Grip::Scale(4)));
        assert_eq!(xform_hit(&c, &all, pos2(50.0, 18.0), area), Some(Grip::Scale(1)));
        assert_eq!(xform_hit(&c, &all, pos2(90.0, 90.0), area), Some(Grip::Rotate));
        // the pointer over them (Mac #158)
        use egui::CursorIcon as C;
        assert_eq!(pointer_for(Grip::Scale(4), false), Some(C::ResizeNwSe));
        assert_eq!(pointer_for(Grip::Scale(2), false), Some(C::ResizeNeSw));
        assert_eq!(pointer_for(Grip::Scale(1), false), Some(C::ResizeVertical));
        assert_eq!(pointer_for(Grip::Scale(7), false), Some(C::ResizeHorizontal));
        assert_eq!(pointer_for(Grip::Rotate, false), Some(C::None));
        assert_eq!(pointer_for(Grip::Pan, false), Some(C::Grab));
        assert_eq!(pointer_for(Grip::Pan, true), Some(C::Grabbing));
        assert_eq!(pointer_for(Grip::Point(0), false), None);
        assert_eq!(xform_hit(&c, &all, pos2(70.0, 70.0), area), None);
        assert_eq!(xform_hit(&c, &all, pos2(99.0, 99.0), area), None);
        let near = |c: &Cut, i: usize, x: f64, y: f64| assert!((c.shape[i].x - x).abs() < 1e-4 && (c.shape[i].y - y).abs() < 1e-4, "{i}: {:?} not {x} {y}", c.shape[i]);
        let go = |grip, from: (f32, f32), to: (f32, f32), shift, alt| transformed(&c, &all, grip, pos2(from.0, from.1), pos2(to.0, to.1), area, shift, alt);
        // the bottom right corner: the top left stays, the handle goes along
        let s = go(Grip::Scale(4), (80.0, 80.0), (50.0, 65.0), false, false);
        near(&s, 0, 0.2, 0.2); near(&s, 2, 0.5, 0.65);
        assert!((s.shape[0].out.unwrap().0 - 0.25).abs() < 1e-4);
        // Shift: the larger of the two for both
        near(&go(Grip::Scale(4), (80.0, 80.0), (50.0, 65.0), true, false), 2, 0.65, 0.65);
        // Alt: about the centre
        let a = go(Grip::Scale(4), (80.0, 80.0), (65.0, 65.0), false, true);
        near(&a, 0, 0.35, 0.35); near(&a, 2, 0.65, 0.65);
        // a side changes one direction; with Shift the other follows about its middle
        let side = go(Grip::Scale(3), (80.0, 50.0), (50.0, 10.0), false, false);
        near(&side, 2, 0.5, 0.8);
        near(&go(Grip::Scale(3), (80.0, 50.0), (50.0, 10.0), true, false), 2, 0.5, 0.65);
        // results stay in the frame
        near(&go(Grip::Scale(4), (80.0, 80.0), (500.0, 500.0), false, false), 2, 1.0, 1.0);
        // a quarter turn about the centre; Shift keeps to 15 degrees
        let r = go(Grip::Rotate, (90.0, 50.0), (50.0, 90.0), false, false);
        near(&r, 0, 0.8, 0.2); near(&r, 1, 0.8, 0.8);
        near(&go(Grip::Rotate, (90.0, 50.0), (90.0, 53.0), true, false), 0, 0.2, 0.2); // under half a step: no turn
        // points that are not picked stay
        let two = transformed(&c, &[0, 1].into(), Grip::Scale(5), pos2(50.0, 20.0), pos2(50.0, 50.0), area, false, false);
        near(&two, 2, 0.8, 0.8);
    }

    #[test]
    fn points_and_handles_are_taken_and_dragged() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let mut c = square();
        let none = BTreeSet::new();
        assert_eq!(hit(&c, &none, pos2(21.0, 22.0), area), Some(Grip::Point(0)));
        assert_eq!(hit(&c, &none, pos2(50.0, 50.0), area), None);
        c = toggle_smooth(&c, 0);
        let (ox, oy) = c.shape[0].out.unwrap();
        assert_eq!(hit(&c, &[0].into(), pos2(ox as f32 * 100.0, oy as f32 * 100.0), area), Some(Grip::Out(0)));
        // a point takes its handles along; a handle mirrors unless alt
        let moved = dragged(&c, Grip::Point(0), &none, (0.1, 0.0), (0.0, 0.0), false);
        assert!((moved.shape[0].x - 0.3).abs() < 1e-9 && (moved.shape[0].out.unwrap().0 - ox - 0.1).abs() < 1e-9);
        let h = dragged(&c, Grip::Out(0), &none, (0.0, 0.0), (0.4, 0.3), false);
        let m = h.shape[0].inn.unwrap();
        assert!((m.0 - 0.0).abs() < 1e-9 && (m.1 - 0.1).abs() < 1e-9, "{m:?}");
        assert_eq!(dragged(&c, Grip::Out(0), &none, (0.0, 0.0), (0.4, 0.3), true).shape[0].inn, c.shape[0].inn);
        assert_eq!(toggle_smooth(&c, 0).shape[0].out, None);
        // fewer than 3 points is no outline
        assert!(delete_points(&c, &[0, 1].into()).shape.is_empty());
        assert_eq!(delete_points(&c, &[0].into()).shape.len(), 3);
    }

    #[test]
    fn the_shape_and_picked_points_move_together_and_stay_in_the_frame() {
        let mut c = toggle_smooth(&square(), 0);
        let all = dragged(&c, Grip::Shape, &BTreeSet::new(), (0.1, 5.0), (0.0, 0.0), false);
        // the points and the handles by the same amount; down as far as the lowest allows
        let (dx, dy) = (all.shape[0].x - c.shape[0].x, all.shape[0].y - c.shape[0].y);
        assert!((dx - 0.1).abs() < 1e-9 && (dy - 0.2).abs() < 1e-9, "{dx} {dy}");
        assert!((all.shape[0].out.unwrap().0 - c.shape[0].out.unwrap().0 - dx).abs() < 1e-9);
        assert!((all.shape[2].y - 1.0).abs() < 1e-9);
        let two = dragged(&c, Grip::Points, &[1, 2].into(), (0.1, 0.0), (0.0, 0.0), false);
        assert!((two.shape[1].x - 0.9).abs() < 1e-9 && (two.shape[2].x - 0.9).abs() < 1e-9 && two.shape[0] == c.shape[0] && two.shape[3] == c.shape[3]);
        // a handle left outside the frame does not drag the shape by itself
        c.shape[0].out = Some((-0.1, 0.2));
        assert_eq!(dragged(&c, Grip::Shape, &BTreeSet::new(), (0.0, 0.0), (0.0, 0.0), false), c);
        // corner / curve for all the picks goes the way of the first
        let curves = toggle_smooth_all(&square(), &[1, 2].into());
        assert!(curves.shape[1].out.is_some() && curves.shape[2].out.is_some() && curves.shape[0].out.is_none());
        let back = toggle_smooth_all(&toggle_smooth(&curves, 2), &[1, 2].into());
        assert!(back.shape.iter().all(|p| p.out.is_none() && p.inn.is_none()));
    }

    #[test]
    fn a_point_is_added_on_the_line_without_changing_the_outline() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let c = toggle_smooth(&square(), 1);
        assert_eq!(line_hit(&c, pos2(50.0, 80.0), area).map(|h| h.0), Some(2));
        assert_eq!(line_hit(&c, pos2(50.0, 50.0), area), None);
        assert!(inside(&c, pos2(50.0, 50.0), area) && !inside(&c, pos2(5.0, 50.0), area));
        let mut more = c.clone();
        assert_eq!(insert_point(&mut more, 0, 0.5), 1);
        assert_eq!(more.shape.len(), 5);
        // the curve goes where it went: the two halves meet the old line
        for k in 1..8 {
            let t = k as f64 / 8.0;
            let was = segment_point(&c, 0, t * 0.5);
            let now = segment_point(&more, 0, t);
            assert!((was.0 - now.0).abs() < 1e-9 && (was.1 - now.1).abs() < 1e-9, "{was:?} {now:?}");
        }
    }

    #[test]
    fn the_frame_fits_the_shape_without_moving_it() {
        let mut c = square();
        let before: Vec<(f64, f64)> = c.shape.iter().map(|p| (c.x + p.x * c.w, c.y + p.y * c.h)).collect();
        c.fit_rect_to_shape();
        assert!((c.x - 0.1).abs() < 1e-9 && (c.w - 0.3).abs() < 1e-9, "{c:?}");
        for (p, was) in c.shape.iter().zip(before) { assert!((c.x + p.x * c.w - was.0).abs() < 1e-9 && (c.y + p.y * c.h - was.1).abs() < 1e-9); }
        assert!(c.shape.iter().all(|p| (p.x == 0.0 || (p.x - 1.0).abs() < 1e-9) && (p.y == 0.0 || (p.y - 1.0).abs() < 1e-9)));
    }
}
