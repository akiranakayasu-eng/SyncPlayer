//! Editing the chosen layer's corners and mesh in the running player: the keys (AppModel.swift
//! `key` :2108), the points on the Screen window and in the preview, and their drawing
//! (EditOverlay.swift `draw`).
use crate::edit::{Change, Field};
use crate::handles::{Geometry, Mode, Moved};
use crate::show::Look;
use crate::App;
use crate::panels::MeshOp;

thread_local! {
    /// A copied mesh point: offset (x, y) and its four handle numbers.
    static MESH_CLIP: std::cell::RefCell<Option<(f64, f64, [f64; 4])>> = const { std::cell::RefCell::new(None) };
}
pub fn mesh_clip_present() -> bool { MESH_CLIP.with(|c| c.borrow().is_some()) }

/// What is drawn over the picture while editing: points as fractions of the Screen, y up.
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    pub mode: Mode,
    pub lines: Vec<Vec<(f32, f32)>>,
    pub points: Vec<(f32, f32)>,
    pub chosen: usize,
    /// Bezier mode: the points from this one on are handle ends (drawn in another colour).
    pub knobs_from: Option<usize>,
    /// The frame that is always on a chosen layer when no mode is on (the Mac's transform frame):
    /// not an edit mode, so no icon lights and no point is marked as the chosen one.
    pub always: bool,
}

/// The chosen layer's Cut paths drawn on the preview (Mac #167): every place is a fraction of the
/// Screen, y up, through the layer's place, corners and mesh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutOverlay {
    /// Every path as a line, and whether it is open (a closed path cuts: white; an open one: yellow).
    pub paths: Vec<(Vec<(f32, f32)>, bool)>,
    /// The points: path, point, place, picked.
    pub points: Vec<(usize, usize, (f32, f32), bool)>,
    /// The handle ends of the picked points: path, point, out (else in), end, the point's place.
    pub handles: Vec<(usize, usize, bool, (f32, f32), (f32, f32))>,
    /// Places along every side, for a click on the line: path, side, t, place.
    pub sides: Vec<(usize, usize, f64, (f32, f32))>,
}

/// What a press on the preview took of the Cut's paths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CutTarget { Point(usize, usize), Out(usize, usize), In(usize, usize), Side(usize, usize, f64) }

/// What a left drag on the preview's picture is doing while editing (EditOverlay.swift `Gesture`):
/// inside the layer it moves, just outside a corner it turns, ⇧ or ⌥ on a point scales.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// `pos0`: the layer's position when the drag began (the snapping is measured from it).
    Move { start: (f64, f64), last: (f64, f64), pos0: (f64, f64) },
    Rotate { look0: f64, last: f64, total: f64 },
    Scale { look0: f64, dist0: f64 },
    /// The transform frame (Mac #379): a uniform scale with frame point `a` (at `anchor`) held still; the
    /// pressed point began at `h0`.
    Fit { a: usize, anchor: (f64, f64), h0: (f64, f64), look0: f64, dist0: f64 },
    /// Ctrl on a frame corner: that corner alone (a corner pin), from `p0` where it was.
    Pin { k: usize, start: (f64, f64), p0: (f64, f64) },
    /// An edge handle: the edge k (corners k and k + 1) goes across with the pointer, the opposite edge stays.
    Edge { k: usize, last: (f64, f64) },
    /// Ctrl on an edge handle: both ends of the edge move with the pointer.
    EdgePin { k: usize, last: (f64, f64) },
}

/// A press on the frame around several picked layers (Mac #435): inside moves them all; a corner scales them
/// about the opposite corner (`anchor`); just outside a corner turns them about the frame's middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GroupGrab { Move, Scale((f64, f64)), Turn((f64, f64)) }

/// That drag going on: the grab, where it began, each layer's id, position, size, turn and middle when it began,
/// and for a turn the pointer's last angle and the turn so far.
#[derive(Debug, Clone)]
pub struct Group { grab: GroupGrab, start: (f64, f64), dist0: f64, last: f64, total: f64, drag: u64, layers: Vec<(String, Look, (f64, f64))> }

/// Where a layer goes when the group is moved by `d`, scaled by `f` about `o`, or turned by `deg` about `c`
/// (the turn made in pixels: x times the Screen's aspect first). Returns position, size and turn.
pub fn group_moved(look: &Look, middle: (f64, f64), grab: GroupGrab, d: (f64, f64), f: f64, deg: f64, aspect: f64) -> (f64, f64, f64, f64) {
    match grab {
        GroupGrab::Move => (look.pos_x + d.0, look.pos_y + d.1, look.scale, look.rotation),
        GroupGrab::Scale(o) => {
            let m2 = (o.0 + (middle.0 - o.0) * f, o.1 + (middle.1 - o.1) * f);
            (look.pos_x + m2.0 - middle.0, look.pos_y + m2.1 - middle.1, (look.scale * f).max(0.01), look.rotation)
        }
        GroupGrab::Turn(c) => {
            let a = if aspect > 0.0 { aspect } else { 16.0 / 9.0 };
            let th = deg.to_radians();
            let (vx, vy) = ((middle.0 - c.0) * a, middle.1 - c.1);
            let m2 = (c.0 + (vx * th.cos() - vy * th.sin()) / a, c.1 + vx * th.sin() + vy * th.cos());
            (look.pos_x + m2.0 - middle.0, look.pos_y + m2.1 - middle.1, look.scale, look.rotation + deg)
        }
    }
}

/// How a press on a frame point takes it (Mac #379; the Mac's ⌘ is Ctrl here).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameGrab {
    /// A corner: scale about the opposite corner, proportions kept. Shift on an edge handle: the same
    /// about the opposite edge's middle.
    Fit,
    /// Alt: scale about the middle.
    Centre,
    /// Ctrl: a corner alone / an edge's two corners.
    Pin,
    /// An edge handle: stretch one side.
    Edge,
}

/// 「Screen に対して均等配置」(Mac #379): in a row, in a column, or in a grid of so many columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spread { Horizontal, Vertical, Grid(usize) }

/// The corners (BL, BR, TR, TL; fractions of the Screen, y up) of the largest rectangle of the movie's
/// aspect that fits in the cell (x, y bottom, w, h) of a Screen of aspect `view`, centred (AppModel.fitRect).
pub fn fit_rect(cell: (f64, f64, f64, f64), video: f64, view: f64) -> [f64; 8] {
    let (cx, cy, cw, ch) = cell;
    let ratio = video.max(0.01) / view.max(0.01);
    let (mut w, mut h) = (cw, cw / ratio);
    if h > ch { h = ch; w = ch * ratio; }
    let (x0, y0) = (cx + (cw - w) / 2.0, cy + (ch - h) / 2.0);
    [x0, y0, x0 + w, y0, x0 + w, y0 + h, x0, y0 + h]
}

/// Where each of `n` layers goes (their box middles `at`, in the same order): its cell (x, y bottom, w, h),
/// in the Mac's order: a row left to right, a column top down, a grid by rows from the top, a short
/// last row centred.
pub fn spread_cells(at: &[(f64, f64)], kind: Spread) -> Vec<(usize, (f64, f64, f64, f64))> {
    let n = at.len();
    if n == 0 { return vec![]; }
    let mut idx: Vec<usize> = (0..n).collect();
    let (cols, rows) = match kind {
        Spread::Horizontal => { idx.sort_by(|a, b| at[*a].0.total_cmp(&at[*b].0)); (n, 1) }
        Spread::Vertical => { idx.sort_by(|a, b| at[*b].1.total_cmp(&at[*a].1)); (1, n) }
        Spread::Grid(c) => {
            let cols = c.clamp(1, n);
            let rows = n.div_ceil(cols);
            idx.sort_by(|a, b| at[*b].1.total_cmp(&at[*a].1));
            let mut ordered = vec![];
            for r in 0..rows {
                let mut row: Vec<usize> = idx[r * cols..((r + 1) * cols).min(n)].to_vec();
                row.sort_by(|a, b| at[*a].0.total_cmp(&at[*b].0));
                ordered.extend(row);
            }
            idx = ordered;
            (cols, rows)
        }
    };
    let (cw, ch) = (1.0 / cols as f64, 1.0 / rows as f64);
    idx.into_iter().enumerate().map(|(k, i)| {
        let (r, c) = (k / cols, k % cols);
        let in_row = if r == rows - 1 { n - (rows - 1) * cols } else { cols };
        let x0 = ((cols - in_row) as f64 / 2.0 + c as f64) * cw;
        let y1 = 1.0 - r as f64 * ch;
        (i, (x0, y1 - ch, cw, ch))
    }).collect()
}

/// The shift that puts one of `vals` on a target within `tol`, and the guide to draw (an object
/// target; grid lines are already on screen). `grid`: the grid's step when it snaps; `objects`: the
/// Screen's and the other layers' edges and middles when they snap (EditOverlay.snapShift).
pub fn snap_shift(vals: &[f64], tol: f64, grid: Option<f64>, objects: Option<&[(f64, f64)]>) -> Option<(f64, Option<f64>)> {
    if tol <= 0.0 || vals.is_empty() { return None; }
    let mut best: Option<(f64, Option<f64>)> = None;
    let mut offer = |t: f64, guide: bool| {
        for v in vals {
            let d = t - v;
            if d.abs() <= tol && best.is_none_or(|b| d.abs() < b.0.abs()) { best = Some((d, guide.then_some(t))); }
        }
    };
    if let Some(st) = grid.filter(|s| *s > 0.0) { for v in vals { offer((v / st).round() * st, false); } }
    if let Some(spans) = objects {
        for t in [0.0, 0.5, 1.0] { offer(t, true); }
        for (lo, hi) in spans { for t in [*lo, (lo + hi) / 2.0, *hi] { offer(t, true); } }
    }
    best
}

const LINE: [f32; 4] = [1.0, 0.84, 0.04, 0.85];
const POINT: [f32; 4] = [1.0, 0.84, 0.04, 1.0];
const CHOSEN: [f32; 4] = [1.0, 0.27, 0.23, 1.0];
const EDGE: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const KNOB: [f32; 4] = [0.2, 0.8, 0.95, 1.0];

/// Triangles for the Screen window (`size` in pixels): [x, y, r, g, b, a] with x, y as fractions.
pub fn triangles(d: &Drawing, size: (f32, f32), scale: f32) -> Vec<[f32; 6]> {
    let mut out = vec![];
    let (w, h) = (size.0.max(1.0), size.1.max(1.0));
    let mut put = |x: f32, y: f32, c: [f32; 4]| out.push([x / w, y / h, c[0], c[1], c[2], c[3]]);
    let width = 1.5 * scale;
    for run in &d.lines {
        for s in run.windows(2) {
            let (a, b) = ((s[0].0 * w, s[0].1 * h), (s[1].0 * w, s[1].1 * h));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-6 { continue; }
            let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
            for (x, y) in [(a.0 + nx, a.1 + ny), (a.0 - nx, a.1 - ny), (b.0 + nx, b.1 + ny), (b.0 + nx, b.1 + ny), (a.0 - nx, a.1 - ny), (b.0 - nx, b.1 - ny)] {
                put(x, y, LINE);
            }
        }
    }
    for (k, p) in d.points.iter().enumerate() {
        let chosen = k == d.chosen;
        let knob = d.knobs_from.map(|n| k >= n).unwrap_or(false);
        let r = if chosen { 9.0 } else if knob { 4.5 } else { 6.0 } * scale;
        let c = (p.0 * w, p.1 * h);
        for (radius, color) in [(r + scale, EDGE), (r, if chosen { CHOSEN } else if knob { KNOB } else { POINT })] {
            for i in 0..16 {
                let at = |i: i32| { let a = i as f32 / 16.0 * std::f32::consts::TAU; (c.0 + radius * a.cos(), c.1 + radius * a.sin()) };
                put(c.0, c.1, color);
                put(at(i).0, at(i).1, color);
                put(at(i + 1).0, at(i + 1).1, color);
            }
        }
    }
    out
}

impl App {
    /// What lies over a Screen: names (N, here or on the master), layer names (T), the keys (H).
    pub fn words_for(&self, id: &str) -> crate::marks::Words {
        let mut w = crate::marks::Words::default();
        let Some(screen) = self.screens.iter().find(|s| s.id == id) else { return w };
        let window = self.wins.iter().find(|x| x.id == id).map(|x| &x.window);
        let from_master = self.master.is_none() && self.f.master_ident && self.f.master_alive(self.host());
        if self.show_ident || from_master {
            // the display the window is really on; when that differs from the setting, both
            let real = window.and_then(|w| w.current_monitor()).and_then(|m| self.displays.iter().position(|d| d.x == m.position().x && d.y == m.position().y));
            let set = screen.display + 1;
            let display = match real {
                Some(r) if r + 1 != set => if self.prefs.japanese { format!("Display {}（設定は {set}）", r + 1) } else { format!("Display {} (set to {set})", r + 1) },
                _ => format!("Display {set}"),
            };
            w.ident = Some(format!("{}\n{display}\n{}", self.args.name, screen.name));
        }
        if self.show_labels {
            let aspect = window.map(|w| { let s = w.inner_size(); s.width.max(1) as f64 / s.height.max(1) as f64 }).unwrap_or(16.0 / 9.0);
            w.labels = self.layer_labels(id, aspect);
        }
        if self.show_help {
            let mut lines = self.status.clone();
            lines.push(crate::keys::help_text(self.prefs.japanese));
            w.help = Some(lines.join("\n"));
        }
        w
    }

    /// The names of a Screen's visible layers and where they lie, for a picture of this shape.
    pub fn layer_labels(&self, id: &str, aspect: f64) -> Vec<crate::marks::Label> {
        let (Some(screen), Some(output)) = (self.any_screen(id), self.any_output(id)) else { return vec![] };
        screen.looks.iter().filter_map(|(layer, clip, look, cut)| {
            let v = output.layers.iter().find(|l| &l.id == layer).filter(|l| l.visible)?;
            let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64 * cut).unwrap_or(0.0);
            let at = crate::marks::box_of(&Geometry { look, view: aspect, video, anchor: 0 }.handles(Mode::Mesh))?;
            Some(crate::marks::Label { name: v.name.clone(), file: v.clip.clone(), at })
        }).collect()
    }

    /// A press on the picture at `at` (fractions of the Screen, y up): the frontmost visible layer
    /// there becomes the chosen one; an empty spot keeps the choice.
    pub fn pick_layer(&mut self, at: (f64, f64)) {
        let hit = self.top_layer_at(at);
        // An empty spot: nothing stays chosen (Akira 2026-12-03, like Illustrator).
        let Some((id, name)) = hit else {
            if self.chosen_layer().is_some() {
                if let Some(c) = &mut self.control { c.deselect_layer(); }
                self.handle = 0;
                self.gesture = None;
                self.dirty = true;
            }
            return;
        };
        if self.chosen_layer().map(|c| c.0 == id).unwrap_or(false) { return; }
        let Some(c) = &mut self.control else { return };
        c.choose_layer(id);
        self.handle = 0;
        self.dirty = true;
        let t = format!("{}: {name}", self.tr("レイヤー", "Layer"));
        self.notify(t);
    }

    /// The layer on top (the stack is tried from the front down, along each one's own shape) where
    /// `at` is (fractions of the Screen, y up): its id and name.
    pub fn top_layer_at(&self, at: (f64, f64)) -> Option<(String, String)> {
        let aspect = self.view_aspect();
        let output = self.shown_outputs().get(self.screen_index())?;
        let screen = self.chosen_screen()?;
        // `outputs` lists front first
        // a locked layer is not picked in the Preview (Mac #389)
        output.layers.iter().filter(|l| l.visible && l.opacity > 0.01 && !l.locked).find(|l| {
            screen.looks.iter().find(|x| x.0 == l.id).map(|(_, clip, look, cut)| {
                let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64 * cut).unwrap_or(16.0 / 9.0);
                crate::zoom::on_layer(look, aspect, video, at)
            }).unwrap_or(false)
        }).map(|l| (l.id.clone(), l.name.clone()))
    }

    /// The chosen layer's box on the Screen, and whether its grid is on.
    pub fn chosen_box(&self) -> (Option<[f32; 4]>, bool) {
        let Some((_, look, video)) = self.chosen_layer() else { return (None, false) };
        let points = Geometry { look: &look, view: self.view_aspect(), video, anchor: 0 }.handles(Mode::Mesh);
        (crate::marks::box_of(&points), look.show_grid)
    }

    /// G: the check grid on the chosen layer (kept in the show, as the Mac's).
    pub fn toggle_grid(&mut self) {
        let Some((layer, look, _)) = self.chosen_layer() else { let t = self.tr("レイヤーを選んでください", "Select a layer"); return self.notify(t) };
        self.change(Change::Grid { layer, on: !look.show_grid });
    }

    /// L: the layer behind the chosen one (round to the front).
    pub fn next_layer(&mut self) {
        let Some(output) = self.shown_outputs().get(self.screen_index()) else { return };
        if output.layers.is_empty() { return; }
        let Some(chosen) = self.chosen_layer().map(|c| c.0) else { return };
        let k = output.layers.iter().position(|l| l.id == chosen).map(|k| k + 1).unwrap_or(0) % output.layers.len();
        let (id, name) = (output.layers[k].id.clone(), output.layers[k].name.clone());
        let Some(c) = &mut self.control else { return };
        c.choose_layer(id);
        self.handle = 0;
        self.dirty = true;
        let t = format!("{}: {name}", self.tr("レイヤー", "Layer"));
        self.notify(t);
    }

    /// The chosen layer: the one chosen in the control window, else the front one.
    pub fn chosen_layer(&self) -> Option<(String, Look, f64)> {
        let wanted = self.control.as_ref().and_then(|c| c.chosen_layer_id());
        if wanted.as_deref() == Some("") { return None; }   // nothing chosen on purpose
        let looks = &self.chosen_screen()?.looks;
        let (id, clip, look, cut) = wanted.and_then(|w| looks.iter().find(|l| l.0 == w))
            // back first in the file: the front layer is the last
            .or_else(|| looks.last())?;
        let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64 * cut).unwrap_or(0.0);
        Some((id.clone(), look.clone(), video))
    }

    /// The Screen's width over height.
    pub fn view_aspect(&self) -> f64 {
        self.screen_window().map(|w| { let s = w.inner_size(); s.width.max(1) as f64 / s.height.max(1) as f64 }).unwrap_or(16.0 / 9.0)
    }

    /// What the preview draws over the picture: the edit mode's points, or with none on, the
    /// transform frame of the chosen layer (Akira 2026-12-03: the frame is always there).
    pub fn preview_drawing(&self) -> Option<Drawing> {
        self.drawing_in(self.mode_now(), self.edit_mode == Mode::None)
    }

    /// The edit mode in force on the preview: the one chosen, else the corners of a chosen layer.
    pub fn mode_now(&self) -> Mode {
        if self.edit_mode != Mode::None { self.edit_mode } else if self.chosen_layer().is_some() { Mode::Corners } else { Mode::None }
    }

    pub fn edit_drawing(&self) -> Option<Drawing> {
        if self.edit_mode == Mode::None { return None; }
        self.drawing_in(self.edit_mode, false)
    }

    fn drawing_in(&self, mode: Mode, always: bool) -> Option<Drawing> {
        if mode == Mode::None { return None; }
        let (_, look, video) = self.chosen_layer()?;
        let g = Geometry { look: &look, view: self.view_aspect(), video, anchor: self.anchor };
        let f = |p: (f64, f64)| (p.0 as f32, p.1 as f32);
        // the frame (no edit mode): its corners and the middles of its edges (Mac #379)
        let points: Vec<(f32, f32)> = if always && mode == Mode::Corners { g.frame() } else { g.handles(mode) }.into_iter().map(f).collect();
        let chosen = self.handle.min(points.len().saturating_sub(1));
        let mut lines: Vec<Vec<(f32, f32)>> = g.lines(mode).into_iter().map(|r| r.into_iter().map(f).collect()).collect();
        let mut knobs_from = None;
        if mode == Mode::Bezier {
            let n = (look.mesh_cols + 1) * (look.mesh_rows + 1);
            if points.len() == n + 4 {
                // the handle lines through the picked point, like Illustrator's smooth point
                lines.push(vec![points[n], points[n + 2]]);
                lines.push(vec![points[n + 1], points[n + 3]]);
                knobs_from = Some(n);
            }
        }
        Some(Drawing { mode, lines, points, chosen, knobs_from, always })
    }

    pub fn set_edit_mode(&mut self, mode: Mode) {
        if mode != Mode::None && self.chosen_layer().is_none() { let t = self.tr("レイヤーがありません", "No layer"); return self.notify(t); }
        self.edit_mode = if self.edit_mode == mode { Mode::None } else { mode };
        self.handle = 0;
        self.anchor = 0;
        self.handle_drag = None;
        self.gesture = None;
        if self.edit_mode != Mode::None {
            // show where it is controlled: Properties ▸ Layer (Mac #307)
            self.prefs.right_tab = 0;
            self.prefs.prop_tab = 0;
            let what = match self.edit_mode {
                Mode::Corners => self.tr("変形を編集中（素材の中をドラッグで移動、角の外で回転）", "Transform (drag inside to move, outside a corner to turn)"),
                Mode::Bezier => self.tr("Bezier を編集中（点を押すとハンドルが出る）", "Editing the mesh with Bezier handles (pick a point to show them)"),
                _ => self.tr("曲面メッシュを編集中", "Editing the mesh"),
            };
            let how = self.tr("点をドラッグ、Tab で次の点、矢印で 1 px（Shift で 10 px）、Esc で終わる", "drag a point, Tab: next, arrows 1 px (Shift 10), Esc ends");
            self.notify(format!("{what}: {how}"));
        }
        self.dirty = true;
        self.overlay_dirty = true;
        self.windows_dirty = true; // the pointer shows on a full screen while points are edited
    }

    /// Point `k` moved by `d`, a fraction of the Screen (y up).
    pub fn move_point(&mut self, k: usize, d: (f64, f64)) {
        let Some((id, look, video)) = self.chosen_layer() else { return };
        let g = Geometry { look: &look, view: self.view_aspect(), video, anchor: self.anchor };
        match g.moved(self.mode_now(), k, d) {
            Some(Moved::Corners(c)) => self.change(Change::Corners { layer: id, corners: Some(c) }),
            Some(Moved::Mesh(m)) => self.change(Change::Mesh { layer: id, mesh: m }),
            Some(Moved::Tan(t)) => self.change(Change::MeshTan { layer: id, tan: t }),
            None => {}
        }
    }

    /// An arrow while editing: the chosen point by 1 pixel of the Screen (10 with shift).
    pub fn nudge(&mut self, dx: f64, dy: f64) {
        let Some(w) = self.screen_window() else { return };
        let size = w.inner_size().to_logical::<f64>(w.scale_factor());
        let px = if self.shift { 10.0 } else { 1.0 };
        self.move_point(self.handle, (dx * px / size.width.max(1.0), dy * px / size.height.max(1.0)));
    }

    /// Arrows after a click in the preview (Mac #384): the picked layers (else the chosen one) move by whole pixels of
    /// the Screen's display (Shift: 10); keys in quick succession are one undo step. Locked layers stay (Mac #389).
    pub fn nudge_layers(&mut self, dx: f64, dy: f64) {
        let Some(c) = &self.control else { return };
        let ids = c.nudge_targets();
        let size = self.screen_window().and_then(|w| w.current_monitor()).map(|m| m.size()).filter(|s| s.width > 0 && s.height > 0)
            .map(|s| (s.width as f64, s.height as f64)).unwrap_or((1920.0, 1080.0));
        let px = if self.shift { 10.0 } else { 1.0 };
        let Some(screen) = self.chosen_screen() else { return };
        let layers: Vec<(String, f64, f64, f64, f64)> = screen.looks.iter().filter(|x| ids.contains(&x.0) && !self.is_locked(&x.0))
            .map(|(id, _, look, _)| (id.clone(), look.pos_x + dx * px / size.0, look.pos_y + dy * px / size.1, look.scale, look.rotation)).collect();
        if layers.is_empty() { return; }
        // one name for every nudge: quick keys merge into one undo step
        self.change(Change::Group { drag: u64::MAX, layers });
    }

    pub fn next_point(&mut self, step: i64) {
        let Some(d) = self.preview_drawing() else { return };
        let n = d.points.len() as i64;
        if n > 0 { self.choose_point(((d.chosen as i64 + step + n) % n) as usize); }
    }

    /// Point `k` becomes the chosen one; in Bezier mode a mesh point (not a handle end) also gets its handles shown.
    pub fn choose_point(&mut self, k: usize) {
        self.handle = k;
        if self.edit_mode == Mode::Bezier {
            let n = self.chosen_layer().map(|c| (c.1.mesh_cols + 1) * (c.1.mesh_rows + 1)).unwrap_or(0);
            if k < n { self.anchor = k; }
        }
        self.dirty = true;
    }

    /// V: the selection (arrow) tool, the default; the hand tool off.
    pub fn select_tool(&mut self) {
        if !self.hand { return; }
        self.hand = false;
        self.gesture = None;
        self.dirty = true;
        let t = self.tr("選択ツール: 左ドラッグで素材を動かす", "Selection tool: a left drag moves a layer");
        self.notify(t.to_string());
    }

    /// P: the hand tool.
    pub fn toggle_hand(&mut self) {
        self.hand = !self.hand;
        self.gesture = None;
        self.dirty = true;
        let t = if self.hand { self.tr("手のひらツール: 左ドラッグでプレビューを動かす", "Hand tool: a left drag moves the preview") } else { self.tr("手のひらツールを終えました", "Hand tool off") };
        self.notify(t.to_string());
    }

    /// A left press on the preview's picture at `at` (fractions, y up) while editing: inside the
    /// chosen layer it begins a move; on another layer that layer is chosen and moved; just outside
    /// a corner (`reach`, a fraction of the picture's height) it begins a turn; `scale` (⇧ or ⌥ on
    /// a point) begins a scale about the layer's middle. Like Illustrator's selection tool.
    pub fn press_layer(&mut self, at: (f64, f64), reach: f64, scale: bool) {
        self.gesture = None;
        let aspect = self.view_aspect();
        // snapping reaches 6 px of the preview (the turn zone is 40)
        if reach > 0.0 { let ty = reach * 6.0 / 40.0; self.snap_tol = (ty / aspect.max(0.01), ty); }
        // Nothing chosen (or a locked one, chosen in the Layers list; Mac #389): a press on a layer chooses it and
        // begins to move it; elsewhere nothing.
        if self.chosen_layer().map_or(true, |c| self.is_locked(&c.0)) {
            if self.top_layer_at(at).is_some() { self.pick_layer(at); if self.chosen_layer().is_some() { self.gesture = Some(self.move_gesture(at)); } }
            return;
        }
        let Some((_, look, video)) = self.chosen_layer() else { return };
        let dist = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0) * aspect).hypot(a.1 - b.1);
        let corners = Geometry { look: &look, view: aspect, video, anchor: self.anchor }.handles(Mode::Corners);
        let middle = corners.iter().fold((0.0, 0.0), |s, c| (s.0 + c.0 / 4.0, s.1 + c.1 / 4.0));
        if scale { self.gesture = Some(Gesture::Scale { look0: look.scale, dist0: dist(at, middle).max(1e-3) }); return; }
        // The layer on top where the pointer is decides: the chosen one moves; another is chosen and
        // moved. Over no layer, just outside a corner of the chosen one turns it; elsewhere
        // clears the choice.
        let chosen = self.chosen_layer().map(|c| c.0);
        match self.top_layer_at(at) {
            Some((id, _)) if Some(&id) == chosen.as_ref() => self.gesture = Some(self.move_gesture(at)),
            // another layer on top: just outside a corner of the chosen one, its own turn zone wins
            Some(_) if !crate::zoom::on_layer(&look, aspect, video, at) && corners.iter().any(|c| dist(*c, at) < reach) => {
                self.gesture = Some(Gesture::Rotate { look0: look.rotation, last: Self::angle(middle, at, aspect), total: 0.0 });
            }
            Some(_) => { self.pick_layer(at); self.gesture = Some(self.move_gesture(at)); }
            None if corners.iter().any(|c| dist(*c, at) < reach) => {
                self.gesture = Some(Gesture::Rotate { look0: look.rotation, last: Self::angle(middle, at, aspect), total: 0.0 });
            }
            None => self.pick_layer(at),
        }
    }

    /// The chosen layer's crop handles on the Screen (Mac #391), while one unlocked layer is chosen.
    pub fn crop_frame(&self) -> Option<[(f32, f32); 8]> {
        let (id, look, video) = self.chosen_layer()?;
        if self.is_locked(&id) { return None; }
        let video = if video > 0.0 { video } else { 16.0 / 9.0 };
        let sides = crate::crop::Sides { l: look.crop_l, r: look.crop_r, t: look.crop_t, b: look.crop_b };
        Some(crate::crop::handles(sides).map(|uv| { let p = crate::warp::screen_of(&look, self.view_aspect(), video, uv); (p.0 as f32, p.1 as f32) }))
    }

    /// Where the chosen layer turns and scales about, on the Screen (Mac #392).
    pub fn pivot_point(&self) -> Option<(f32, f32)> {
        let (id, look, video) = self.chosen_layer()?;
        if self.is_locked(&id) { return None; }
        let p = crate::warp::pivot_on_screen(&look, self.view_aspect(), if video > 0.0 { video } else { 16.0 / 9.0 });
        Some((p.0 as f32, p.1 as f32))
    }

    pub fn crop_press(&mut self, k: usize) {
        self.crop_hold = self.chosen_layer().map(|(_, l, _)| (k, crate::crop::Sides { l: l.crop_l, r: l.crop_r, t: l.crop_t, b: l.crop_b }));
    }

    /// The crop handle held dragged to `at` (Mac #391): Shift keeps the shown part's shape, Alt crops from the middle.
    pub fn crop_drag(&mut self, at: (f64, f64), shift: bool, alt: bool) {
        let (Some((k, start)), Some((id, look, video))) = (self.crop_hold, self.chosen_layer()) else { return };
        if self.is_locked(&id) { return; }
        let video = if video > 0.0 { video } else { 16.0 / 9.0 };
        let Some(uv) = crate::warp::picture_uv(&look, self.view_aspect(), video, at) else { return };
        let s = crate::crop::apply(k, uv, start, shift, alt, video);
        if (s.l, s.r, s.t, s.b) != (look.crop_l, look.crop_r, look.crop_t, look.crop_b) { self.change(Change::Crop { layer: id, sides: [s.l, s.r, s.t, s.b] }); }
    }

    /// The pivot dragged to `at` on the Screen (Mac #392): the picture does not move.
    pub fn pivot_drag(&mut self, at: (f64, f64)) {
        let Some((id, look, video)) = self.chosen_layer() else { return };
        if self.is_locked(&id) { return; }
        let (view, video) = (self.view_aspect(), if video > 0.0 { video } else { 16.0 / 9.0 });
        let Some(uv) = crate::warp::picture_uv(&look, view, video, at) else { return };
        let t = crate::warp::with_pivot(&look, Some(uv), view, video);
        if t != look { self.change(Change::Pivot { layer: id, pivot: t.pivot, x: t.pos_x, y: t.pos_y }); }
    }

    /// Double-click on the pivot: back to the middle (the picture does not move).
    pub fn pivot_reset(&mut self) {
        let Some((id, look, video)) = self.chosen_layer() else { return };
        if look.pivot.is_none() || self.is_locked(&id) { return; }
        let t = crate::warp::with_pivot(&look, None, self.view_aspect(), if video > 0.0 { video } else { 16.0 / 9.0 });
        self.change(Change::Pivot { layer: id, pivot: None, x: t.pos_x, y: t.pos_y });
    }

    /// Fit / Fill / Centre of the chosen layer (Mac #386): its place and size, one step.
    pub fn place_layer(&mut self, a: crate::warp::PlaceAction) {
        let Some((id, look, video)) = self.chosen_layer() else { return };
        let t = crate::warp::fitted(&look, a, self.view_aspect(), if video > 0.0 { video } else { 16.0 / 9.0 });
        if t != look { self.change(Change::Place { layer: id, x: t.pos_x, y: t.pos_y, scale: t.scale }); }
    }

    /// Flip the chosen layer (Mac #387): its corners swapped; again = back.
    pub fn flip_layer(&mut self, horizontal: bool) {
        let Some((id, look, video)) = self.chosen_layer() else { return };
        let c = crate::warp::flipped(&look, horizontal, self.view_aspect(), if video > 0.0 { video } else { 16.0 / 9.0 });
        self.change(Change::Corners { layer: id, corners: Some(c) });
    }

    /// Alt held when a move drag starts in the preview (Mac #390, Illustrator): a copy of the layer (just in front, chosen)
    /// is the one that moves; the original stays where it was. Not for a locked layer (Mac #389).
    pub fn copy_for_drag(&mut self) {
        if !matches!(self.gesture, Some(Gesture::Move { .. })) { return; }
        let Some((id, _, _)) = self.chosen_layer() else { return };
        if self.is_locked(&id) { return; }
        let copy = crate::edit::new_id();
        self.change(Change::DuplicateLayer { layer: id, id: copy.clone() });
        if let Some(c) = &mut self.control { c.choose_layer(copy); }
        self.dirty = true;
    }

    /// A move of the chosen layer from `at` (its position now is where the snapping measures from).
    fn move_gesture(&self, at: (f64, f64)) -> Gesture {
        let pos0 = self.chosen_layer().map(|c| (c.1.pos_x, c.1.pos_y)).unwrap_or_default();
        Gesture::Move { start: at, last: at, pos0 }
    }

    /// A press on the transform frame's point `k` (0–3 corners, 4–7 edge middles; Mac #379). `tol`: 6 px of
    /// the preview, as fractions of the Screen, for the snapping.
    pub fn press_frame(&mut self, k: usize, grab: FrameGrab, at: (f64, f64), tol: (f64, f64)) {
        self.gesture = None;
        self.snap_tol = tol;
        let Some((id, look, video)) = self.chosen_layer() else { return };
        if self.is_locked(&id) { return; }   // Mac #389
        let aspect = self.view_aspect();
        let f = Geometry { look: &look, view: aspect, video, anchor: self.anchor }.frame();
        let Some(&h) = f.get(k) else { return };
        let dist = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0) * aspect).hypot(a.1 - b.1);
        let middle = f.iter().take(4).fold((0.0, 0.0), |s, c| (s.0 + c.0 / 4.0, s.1 + c.1 / 4.0));
        self.gesture = Some(match grab {
            FrameGrab::Pin if k < 4 => { self.handle = k; Gesture::Pin { k, start: at, p0: h } }
            FrameGrab::Pin => Gesture::EdgePin { k: k - 4, last: at },
            FrameGrab::Centre => Gesture::Scale { look0: look.scale, dist0: dist(h, middle).max(1e-3) },
            FrameGrab::Edge if k >= 4 => Gesture::Edge { k: k - 4, last: at },
            _ => {
                let a = if k < 4 { (k + 2) % 4 } else { (k - 4 + 2) % 4 + 4 };
                Gesture::Fit { a, anchor: f[a], h0: h, look0: look.scale, dist0: dist(h, f[a]).max(1e-3) }
            }
        });
    }

    /// The other visible layers' spans across (x) or up (y), for the snapping.
    fn other_spans(&self, chosen: &str, across: bool) -> Vec<(f64, f64)> {
        self.boxes_of(true).into_iter().filter(|(id, _)| id != chosen)
            .filter_map(|(_, q)| crate::marks::box_of(&q.iter().map(|p| (p.0 as f64, p.1 as f64)).collect::<Vec<_>>()))
            .map(|b| if across { (b[0] as f64, b[2] as f64) } else { (b[1] as f64, b[3] as f64) }).collect()
    }

    /// The shift that snaps one of `vals` (across, else up), with the grid and the objects as the switches
    /// say (Ctrl held: the opposite), and its guide.
    fn snap(&self, chosen: &str, vals: &[f64], across: bool) -> Option<(f64, Option<f64>)> {
        let rev = self.snap_rev;
        let step = (self.prefs.grid_percent as f64 / 100.0).max(0.002) * if across { 1.0 } else { self.view_aspect() };
        let grid = (self.prefs.preview_grid && self.prefs.snap_grid != rev).then_some(step);
        let spans = (self.prefs.snap_objects != rev).then(|| {
            let mut s = self.other_spans(chosen, across);
            // the thirds of the composition guides while they are shown (Mac #383)
            if self.prefs.guide_thirds { s.extend(crate::panels::THIRDS.map(|t| (t, t))); }
            // the guide lines of this Screen while the rulers are shown (Mac #382)
            if self.prefs.rulers {
                if let Some(g) = self.chosen_screen().and_then(|sc| self.prefs.guides.get(&sc.id)) {
                    s.extend((if across { &g.v } else { &g.h }).iter().map(|x| (*x, *x)));
                }
            }
            s
        });
        editing_snap(vals, if across { self.snap_tol.0 } else { self.snap_tol.1 }, grid, spans.as_deref())
    }

    /// Each visible layer of the shown Screen with its four placed corners (BL, BR, TR, TL), front first: the
    /// preview's rectangle selection and the snapping use them.
    /// Locked layers (Mac #389) are left out: the rectangle selection and the group frame do not take them.
    pub fn layer_boxes(&self) -> Vec<(String, [(f32, f32); 4])> { self.boxes_of(false) }

    /// Whether the layer is locked in the Preview (Mac #389).
    pub fn is_locked(&self, id: &str) -> bool {
        self.shown_outputs().get(self.screen_index()).is_some_and(|o| o.layers.iter().any(|l| l.id == id && l.locked))
    }

    /// `with_locked`: also the locked layers (the snapping still lines up with them).
    fn boxes_of(&self, with_locked: bool) -> Vec<(String, [(f32, f32); 4])> {
        let aspect = self.view_aspect();
        let (Some(output), Some(screen)) = (self.shown_outputs().get(self.screen_index()), self.chosen_screen()) else { return vec![] };
        output.layers.iter().filter(|l| l.visible && (with_locked || !l.locked)).filter_map(|l| {
            let (_, clip, look, cut) = screen.looks.iter().find(|x| x.0 == l.id)?;
            let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64 * cut).unwrap_or(16.0 / 9.0);
            let c = Geometry { look, view: aspect, video, anchor: 0 }.handles(Mode::Corners);
            (c.len() == 4).then(|| (l.id.clone(), [0, 1, 2, 3].map(|k| (c[k].0 as f32, c[k].1 as f32))))
        }).collect()
    }

    /// 「Screen に対して均等配置（縦横比を保つ）」(Mac #379): each of the layers fitted in its cell at its own
    /// aspect, centred; their place, size, turn, corners and mesh are set anew; one undo step.
    pub fn spread(&mut self, ids: Vec<String>, kind: Spread) {
        let aspect = self.view_aspect();
        let Some(screen) = self.chosen_screen() else { return };
        let items: Vec<(String, f64, (f64, f64))> = screen.looks.iter().filter(|x| ids.contains(&x.0)).filter_map(|(id, clip, look, cut)| {
            let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64 * cut).filter(|v| *v > 0.0).unwrap_or(16.0 / 9.0);
            let b = crate::marks::box_of(&Geometry { look, view: aspect, video, anchor: 0 }.handles(Mode::Mesh))?;
            Some((id.clone(), video, (((b[0] + b[2]) / 2.0) as f64, ((b[1] + b[3]) / 2.0) as f64)))
        }).collect();
        let n = items.len();
        if n < 2 { return; }
        let at: Vec<(f64, f64)> = items.iter().map(|i| i.2).collect();
        let layers = spread_cells(&at, kind).into_iter().map(|(i, cell)| (items[i].0.clone(), fit_rect(cell, items[i].1, aspect))).collect();
        self.change(Change::Spread { layers });
        let t = if self.prefs.japanese { format!("{n} つのレイヤーを均等に並べました（Ctrl+Z で戻せる）") } else { format!("Distributed {n} layers evenly (Ctrl+Z undoes)") };
        self.notify(t);
    }

    /// The angle of `at` about `middle` in degrees, in the Screen's own proportions.
    /// A press on the frame around the picked layers `ids` (Mac #435): what each is now is kept, and every step of
    /// the drag is worked out from it, so nothing drifts.
    pub fn press_group(&mut self, ids: Vec<String>, grab: GroupGrab, at: (f64, f64)) {
        self.gesture = None;
        self.group = None;
        let aspect = self.view_aspect();
        let Some(screen) = self.chosen_screen() else { return };
        // locked layers stay where they are (Mac #389), even when picked in the Layers list
        let layers: Vec<(String, Look, (f64, f64))> = screen.looks.iter().filter(|x| ids.contains(&x.0) && !self.is_locked(&x.0)).map(|(id, clip, look, cut)| {
            let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64 * cut).filter(|v| *v > 0.0).unwrap_or(16.0 / 9.0);
            let c = Geometry { look, view: aspect, video, anchor: 0 }.handles(Mode::Corners);
            let n = c.len().max(1) as f64;
            (id.clone(), look.clone(), c.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n)))
        }).collect();
        if layers.len() < 2 { return; }
        let dist = |p: (f64, f64), q: (f64, f64)| ((p.0 - q.0) * aspect).hypot(p.1 - q.1);
        let (dist0, last) = match grab {
            GroupGrab::Scale(o) => (dist(at, o).max(1e-3), 0.0),
            GroupGrab::Turn(c) => (1.0, Self::angle(c, at, aspect)),
            GroupGrab::Move => (1.0, 0.0),
        };
        self.group_drags += 1;
        self.group = Some(Group { grab, start: at, dist0, last, total: 0.0, drag: self.group_drags, layers });
    }

    /// The pointer moved while the group's frame is held. Shift: a move keeps to one axis, a turn to 15°.
    fn drag_group(&mut self, at: (f64, f64), shift: bool) {
        let aspect = self.view_aspect();
        let Some(g) = self.group.as_mut() else { return };
        let mut d = (at.0 - g.start.0, at.1 - g.start.1);
        if shift && g.grab == GroupGrab::Move { if (d.0 * aspect).abs() >= d.1.abs() { d.1 = 0.0 } else { d.0 = 0.0 } }
        let f = match g.grab { GroupGrab::Scale(o) => (((at.0 - o.0) * aspect).hypot(at.1 - o.1) / g.dist0).max(0.02), _ => 1.0 };
        let mut deg = 0.0;
        if let GroupGrab::Turn(c) = g.grab {
            let now = Self::angle(c, at, aspect);
            let mut step = now - g.last;
            if step > 180.0 { step -= 360.0 } else if step < -180.0 { step += 360.0 }
            (g.last, g.total) = (now, g.total + step);
            deg = if shift { (g.total / 15.0).round() * 15.0 } else { g.total };
        }
        let layers = g.layers.iter().map(|(id, look, m)| { let (x, y, s, r) = group_moved(look, *m, g.grab, d, f, deg, aspect); (id.clone(), x, y, s, r) }).collect();
        let drag = g.drag;
        self.change(Change::Group { drag, layers });
    }

    fn angle(middle: (f64, f64), at: (f64, f64), aspect: f64) -> f64 {
        ((at.1 - middle.1).atan2((at.0 - middle.0) * aspect)).to_degrees()
    }

    /// The pointer moved while a gesture is held. ⇧: a move keeps to one axis, a turn to 15°.
    pub fn drag_layer(&mut self, at: (f64, f64), shift: bool, ctrl: bool) {
        if self.group.is_some() { return self.drag_group(at, shift); }
        let Some(g) = self.gesture else { return };
        let Some((layer, look, video)) = self.chosen_layer() else { return };
        let aspect = self.view_aspect();
        let geo = Geometry { look: &look, view: aspect, video, anchor: self.anchor };
        let corners = geo.handles(Mode::Corners);
        let middle = corners.iter().fold((0.0, 0.0), |s, c| (s.0 + c.0 / 4.0, s.1 + c.1 / 4.0));
        // Ctrl held: the snapping switches the other way for this drag (the Mac's ⌃)
        self.snap_rev = ctrl;
        self.guides = (vec![], vec![]);
        match g {
            Gesture::Move { start, last, pos0 } => {
                let mut d = (at.0 - start.0, at.1 - start.1);
                let lock = shift.then(|| ((at.0 - start.0) * aspect).abs() >= (at.1 - start.1).abs());
                if let Some(across) = lock { if across { d.1 = 0.0 } else { d.0 = 0.0 } }
                // the layer's box (edges and middle) snaps to the grid, the other layers and the Screen
                let off = (pos0.0 + d.0 - look.pos_x, pos0.1 + d.1 - look.pos_y);
                let (xs, ys): (Vec<f64>, Vec<f64>) = corners.iter().map(|c| (c.0, c.1)).unzip();
                let span = |v: &[f64], o: f64| { let (lo, hi) = (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)); [lo + o, (lo + hi) / 2.0 + o, hi + o] };
                if lock != Some(false) { if let Some((s, g)) = self.snap(&layer, &span(&xs, off.0), true) { d.0 += s; if let Some(g) = g { self.guides.0 = vec![g as f32]; } } }
                if lock != Some(true) { if let Some((s, g)) = self.snap(&layer, &span(&ys, off.1), false) { d.1 += s; if let Some(g) = g { self.guides.1 = vec![g as f32]; } } }
                self.gesture = Some(Gesture::Move { start, last: at, pos0 });
                let (x, y) = (pos0.0 + d.0, pos0.1 + d.1);
                if (x, y) != (look.pos_x, look.pos_y) { self.change(Change::Position { layer, x, y }); }
            }
            Gesture::Fit { a, anchor, h0, look0, dist0 } => {
                let dist = |p: (f64, f64), q: (f64, f64)| ((p.0 - q.0) * aspect).hypot(p.1 - q.1);
                let mut r = dist(at, anchor) / dist0;
                if r > 0.001 {
                    // the handle moves along the line from the anchor: its place snaps on either axis
                    let mut best: Option<(f64, f64, Option<f32>, Option<f32>)> = None;   // (shift in px-ish, r, guide x, guide y)
                    if (h0.0 - anchor.0).abs() > 1e-4 {
                        if let Some((s, g)) = self.snap(&layer, &[anchor.0 + (h0.0 - anchor.0) * r], true) { best = Some((s.abs() / self.snap_tol.0.max(1e-9), r + s / (h0.0 - anchor.0), g.map(|g| g as f32), None)); }
                    }
                    if (h0.1 - anchor.1).abs() > 1e-4 {
                        if let Some((s, g)) = self.snap(&layer, &[anchor.1 + (h0.1 - anchor.1) * r], false) {
                            let px = s.abs() / self.snap_tol.1.max(1e-9);
                            if best.is_none_or(|b| px < b.0) { best = Some((px, r + s / (h0.1 - anchor.1), None, g.map(|g| g as f32))); }
                        }
                    }
                    if let Some((_, r2, gx, gy)) = best.filter(|b| b.1 > 0.001) {
                        r = r2;
                        self.guides = (gx.into_iter().collect(), gy.into_iter().collect());
                    }
                }
                // the anchor's point stays: the position follows the new size
                let scale = (look0 * r).max(0.01);
                let Some((x, y)) = fit_place(&look, video, aspect, a, anchor, scale) else { return };
                self.change(Change::Place { layer, x, y, scale });
            }
            Gesture::Pin { k, start, p0 } => {
                let mut want = (p0.0 + at.0 - start.0, p0.1 + at.1 - start.1);
                if let Some((s, g)) = self.snap(&layer, &[want.0], true) { want.0 += s; if let Some(g) = g { self.guides.0 = vec![g as f32]; } }
                if let Some((s, g)) = self.snap(&layer, &[want.1], false) { want.1 += s; if let Some(g) = g { self.guides.1 = vec![g as f32]; } }
                let Some(c) = corners.get(k) else { return };
                let d = (want.0 - c.0, want.1 - c.1);
                if d != (0.0, 0.0) { self.change(Change::Corners { layer, corners: Some(edge_moved(&geo, &corners, &[k], d)) }); }
            }
            Gesture::Edge { k, last } | Gesture::EdgePin { k, last } => {
                let d = (at.0 - last.0, at.1 - last.1);
                let pin = matches!(g, Gesture::EdgePin { .. });
                self.gesture = Some(if pin { Gesture::EdgePin { k, last: at } } else { Gesture::Edge { k, last: at } });
                let (i, j) = (k, (k + 1) % 4);
                let m = if pin { d } else { across_edge(&corners, k, d, aspect) };
                if m != (0.0, 0.0) { self.change(Change::Corners { layer, corners: Some(edge_moved(&geo, &corners, &[i, j], m)) }); }
            }
            Gesture::Rotate { look0, last, total } => {
                let now = Self::angle(middle, at, aspect);
                let mut d = now - last;
                if d > 180.0 { d -= 360.0 } else if d < -180.0 { d += 360.0 }
                let sum = total + d;
                self.gesture = Some(Gesture::Rotate { look0, last: now, total: sum });
                let mut r = look0 + sum;
                if shift { r = (r / 15.0).round() * 15.0; }
                self.change(Change::Number { layer, field: Field::Rotation, value: r });
            }
            Gesture::Scale { look0, dist0 } => {
                let now = ((at.0 - middle.0) * aspect).hypot(at.1 - middle.1);
                self.change(Change::Number { layer, field: Field::Scale, value: (look0 * now / dist0).max(0.01) });
            }
        }
    }

    /// 0: while editing, the corners or the mesh as they were at first; else position, size, turn.
    pub fn reset_chosen(&mut self) {
        let Some((layer, _, _)) = self.chosen_layer() else { let t = self.tr("レイヤーを選んでください", "Select a layer"); return self.notify(t) };
        // one mesh mode with handles: 0 puts back the points and the handles
        if self.edit_mode == Mode::Bezier { self.change(Change::Mesh { layer: layer.clone(), mesh: vec![] }); }
        let change = match self.edit_mode {
            Mode::Corners => Change::Corners { layer, corners: None },
            Mode::Mesh => Change::Mesh { layer, mesh: vec![] },
            Mode::Bezier => Change::MeshTan { layer, tan: vec![] },
            Mode::None => Change::ResetTransform { layer },
        };
        self.change(change);
    }

    /// The Mesh right-click menu (Akira 2026-12-03); the same items as the Mac's.
    pub fn mesh_op(&mut self, op: MeshOp) {
        let Some((layer, look, _)) = self.chosen_layer() else { return };
        let m = look.mesh_offsets();
        let n = (look.mesh_cols + 1) * (look.mesh_rows + 1);
        let auto = crate::warp::auto_tangent_array(&look, &m);
        // the handles with point k back to the automatic curve
        let tan_reset = |k: usize| { let mut t = look.tangents().map(|t| t.to_vec()).unwrap_or_else(|| auto.clone()); if k < n { t[k * 4..k * 4 + 4].copy_from_slice(&auto[k * 4..k * 4 + 4]); } t };
        match op {
            MeshOp::ResetPoint(k) if k < n => {
                let mut m2 = m.clone(); m2[k * 2] = 0.0; m2[k * 2 + 1] = 0.0;
                self.change(Change::Mesh { layer: layer.clone(), mesh: m2 });
                if look.tangents().is_some() { self.change(Change::MeshTan { layer, tan: tan_reset(k) }); }
            }
            MeshOp::ResetPointHandles(k) if k < n && look.tangents().is_some() => self.change(Change::MeshTan { layer, tan: tan_reset(k) }),
            MeshOp::CopyPoint(k) if k < n => {
                let t = look.tangents().map(|t| t.to_vec()).unwrap_or(auto);
                MESH_CLIP.with(|c| *c.borrow_mut() = Some((m[k * 2], m[k * 2 + 1], [t[k * 4], t[k * 4 + 1], t[k * 4 + 2], t[k * 4 + 3]])));
            }
            MeshOp::PastePoint(k) if k < n => {
                let Some((dx, dy, tan)) = MESH_CLIP.with(|c| *c.borrow()) else { return };
                let mut m2 = m.clone(); m2[k * 2] = dx; m2[k * 2 + 1] = dy;
                let mut t = look.tangents().map(|t| t.to_vec()).unwrap_or(auto);
                t[k * 4..k * 4 + 4].copy_from_slice(&tan);
                self.change(Change::Mesh { layer: layer.clone(), mesh: m2 });
                self.change(Change::MeshTan { layer, tan: t });
            }
            MeshOp::ResetHandles => self.change(Change::MeshTan { layer, tan: vec![] }),
            MeshOp::ResetMesh => { self.change(Change::Mesh { layer: layer.clone(), mesh: vec![] }); self.change(Change::MeshTan { layer, tan: vec![] }); }
            MeshOp::Size(points) => self.change(Change::MeshSize { layer, points }),
            _ => {}
        }
        self.dirty = true;
    }

    /// + − (size) and [ ] (turn); with shift in larger steps.
    pub fn bump(&mut self, field: Field, up: bool) {
        let Some((layer, look, _)) = self.chosen_layer() else { let t = self.tr("レイヤーを選んでください", "Select a layer"); return self.notify(t) };
        let value = match field {
            Field::Scale => { let f = if self.shift { 1.1 } else { 1.01 }; if up { look.scale * f } else { look.scale / f } }
            _ => { let s = if self.shift { 5.0 } else { 0.5 }; look.rotation + if up { s } else { -s } }
        };
        self.change(Change::Number { layer, field, value });
    }

    /// The chosen layer's Slice: the layer (its owner, Mac #196), the Slice, the layer's look, the Screen's and the picture's aspect.
    fn chosen_cut(&self) -> Option<(String, crate::show::Cut, Look, f64, f64)> {
        let (id, look, video) = self.chosen_layer()?;
        let screen = &self.chosen_screen()?.id;
        let l = self.shown_outputs().iter().find(|o| &o.id == screen)?.layers.iter().find(|l| l.id == id)?;
        let cut_id = l.cut.as_ref()?;
        let cut = self.clip_views.iter().find(|(k, _)| k == &l.clip_id)?.1.cuts.iter().find(|c| &c.id == cut_id)?.clone();
        Some((l.id.clone(), cut, look, self.view_aspect(), video))
    }

    /// The Cut paths over the preview while their mode is on (Mac #167).
    pub fn cut_overlay(&self) -> Option<CutOverlay> {
        if !self.cut_path_on { return None; }
        let (_, cut, look, view, video) = self.chosen_cut()?;
        // the Cut's own place (y down) is the layer's picture (v up)
        let at = |x: f64, y: f64| { let s = crate::warp::picture_to_screen(&look, view, video, (x, 1.0 - y)); (s.0 as f32, s.1 as f32) };
        let mut o = CutOverlay::default();
        for j in 0..cut.path_count() {
            let q = cut.path(j);
            if q.points.is_empty() { continue; }
            let one = crate::show::Cut { shape: q.points.clone(), open: q.open, more: vec![], ..cut.clone() };
            let n = q.points.len();
            let sides = if q.open || n < 2 { n.saturating_sub(1) } else { n };
            let mut line = vec![];
            for side in 0..sides {
                // each side in steps, so the bend of the mesh shows
                for k in 0..24 {
                    let t = k as f64 / 24.0;
                    let (x, y) = crate::panels::cuts::segment_point(&one, side, t);
                    let place = at(x, y);
                    line.push(place);
                    if k > 0 { o.sides.push((j, side, t, place)); }
                }
            }
            if q.open || sides == 0 { let l = &q.points[n - 1]; line.push(at(l.x, l.y)); } else { line.push(line[0]); }
            o.paths.push((line, q.open));
            for (i, pt) in q.points.iter().enumerate() {
                let (place, picked) = (at(pt.x, pt.y), self.cut_picks.contains(&(j, i)));
                o.points.push((j, i, place, picked));
                if picked {
                    for (out, h) in [(true, pt.out), (false, pt.inn)] {
                        if let Some((hx, hy)) = h { o.handles.push((j, i, out, at(hx, hy), place)); }
                    }
                }
            }
        }
        Some(o)
    }

    /// The Cut paths mode of the preview on or off (Mac #167).
    pub fn toggle_cut_paths(&mut self) {
        if !self.cut_path_on && self.chosen_cut().is_none() {
            let t = self.tr("Slice のあるレイヤーを選んでください", "Choose a layer with a Slice");
            return self.notify(t);
        }
        self.cut_path_on = !self.cut_path_on;
        self.cut_picks.clear();
        self.cut_drag = None;
        if self.cut_path_on {
            let t = self.tr("Slice のパスを編集中: 点とハンドルをドラッグ、Shift で複数選ぶ、Delete で点を消す、線をクリックで点を足す。新しいパスは Slice の編集窓のペンで",
                "Editing the Slice's paths: drag points and handles, Shift picks several, Delete removes points, click the line to add one. New paths: the pen of the Slice editor");
            self.notify(t);
        }
        self.dirty = true;
    }

    /// A press on a point, a handle or a side of the Cut's paths in the preview.
    pub fn cut_grab(&mut self, target: CutTarget, shift: bool) {
        let Some((layer, mut cut, ..)) = self.chosen_cut() else { return };
        let target = match target {
            // on the line: a point is added there, the outline keeping its form, and taken
            CutTarget::Side(j, side, t) => {
                let mut v = cut.viewing(j);
                if side >= v.shape.len() { return; }
                let i = crate::panels::cuts::insert_point(&mut v, side, t);
                cut = cut.merged(j, v);
                self.cut_picks = self.cut_picks.iter().map(|&(a, b)| if a == j && b >= i { (a, b + 1) } else { (a, b) }).collect();
                self.change(Change::SetCut { layer, cut: Box::new(cut.clone()) });
                CutTarget::Point(j, i)
            }
            t => t,
        };
        if let CutTarget::Point(j, i) = target {
            if shift { if !self.cut_picks.remove(&(j, i)) { self.cut_picks.insert((j, i)); } }
            else if !self.cut_picks.contains(&(j, i)) { self.cut_picks = [(j, i)].into(); }
        }
        let place = |j: usize, f: &dyn Fn(&crate::show::CutPoint) -> Option<(f64, f64)>| cut.path(j).points.iter().nth(match target {
            CutTarget::Point(_, i) | CutTarget::Out(_, i) | CutTarget::In(_, i) | CutTarget::Side(_, i, _) => i,
        }).and_then(f);
        let from = match target {
            CutTarget::Point(j, _) => place(j, &|p| Some((p.x, p.y))),
            CutTarget::Out(j, _) => place(j, &|p| p.out),
            CutTarget::In(j, _) => place(j, &|p| p.inn),
            CutTarget::Side(..) => None,
        };
        self.cut_drag = from.map(|f| (target, cut, f));
        self.dirty = true;
    }

    /// The pointer moved on the preview while a Cut point or handle is held: it goes under the
    /// pointer, found back through the layer's place, corners and mesh (Newton's method).
    pub fn cut_drag_to(&mut self, at: (f64, f64)) {
        let Some((target, start, from)) = self.cut_drag.clone() else { return };
        let Some((layer, now, look, view, video)) = self.chosen_cut() else { return };
        let c = crate::warp::screen_to_picture(&look, view, video, at, (from.0, 1.0 - from.1));
        let to = (c.0, 1.0 - c.1);
        let by = (to.0 - from.0, to.1 - from.1);
        use crate::panels::cuts::{dragged, Grip};
        let mut cut = start.clone();
        match target {
            CutTarget::Point(j, i) => {
                // every picked point moves with it (on its own path), or this one alone
                let mut by_path: std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>> = Default::default();
                if self.cut_picks.contains(&(j, i)) { for &(a, b) in &self.cut_picks { by_path.entry(a).or_default().insert(b); } }
                else { by_path.entry(j).or_default().insert(i); }
                for (k, set) in by_path {
                    if k >= cut.path_count() { continue; }
                    let moved = dragged(&cut.viewing(k), Grip::Points, &set, by, to, false);
                    cut = cut.merged(k, moved);
                }
            }
            CutTarget::Out(j, i) | CutTarget::In(j, i) => {
                let grip = if matches!(target, CutTarget::Out(..)) { Grip::Out(i) } else { Grip::In(i) };
                let moved = dragged(&cut.viewing(j), grip, &Default::default(), by, (to.0.clamp(-1.0, 2.0), to.1.clamp(-1.0, 2.0)), self.alt);
                cut = cut.merged(j, moved);
            }
            CutTarget::Side(..) => return,
        }
        if cut != now { self.change(Change::SetCut { layer, cut: Box::new(cut) }); }
    }

    /// Delete with points picked on the preview: they go (a closed path under 3 points goes).
    pub fn cut_delete(&mut self) {
        let Some((layer, mut cut, ..)) = self.chosen_cut() else { return };
        if self.cut_picks.is_empty() { return; }
        let mut by_path: std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>> = Default::default();
        for &(a, b) in &self.cut_picks { by_path.entry(a).or_default().insert(b); }
        // the last path first: a path that goes does not move the numbers of those before it
        for (k, set) in by_path.into_iter().rev() {
            if k >= cut.path_count() { continue; }
            let left = crate::panels::cuts::delete_points(&cut.viewing(k), &set);
            cut = cut.merged(k, left);
        }
        self.cut_picks.clear();
        self.cut_drag = None;
        self.change(Change::SetCut { layer, cut: Box::new(cut) });
    }

    /// A press on the Screen window at `at` (pixels): true when it took a point.
    pub fn grab_point(&mut self, at: (f64, f64)) -> bool {
        if self.edit_mode == Mode::None { return false; }
        let (Some(w), Some((_, look, video))) = (self.screen_window(), self.chosen_layer()) else { return false };
        let s = w.inner_size();
        let g = Geometry { look: &look, view: self.view_aspect(), video, anchor: self.anchor };
        match g.hit(self.edit_mode, at, (s.width as f64, s.height as f64), 18.0 * w.scale_factor()) {
            Some(k) => {
                self.choose_point(k);
                // ⇧ or ⌥ on a point (not a handle's end): the whole layer is scaled, as in the preview
                let handle_end = self.edit_mode == Mode::Bezier && k >= (look.mesh_cols + 1) * (look.mesh_rows + 1);
                if (self.shift || self.alt) && !handle_end {
                    self.press_layer(on_screen(at, (s.width, s.height)), 0.0, true);
                } else {
                    self.handle_drag = Some(at);
                }
                true
            }
            None => false,
        }
    }

    /// The pointer moved on the Screen window while a point is held.
    pub fn drag_point(&mut self, at: (f64, f64)) {
        let Some(w) = self.screen_window() else { return };
        let s = w.inner_size();
        let Some(from) = self.handle_drag else {
            // a scale begun on a point of this window
            if matches!(self.gesture, Some(Gesture::Scale { .. })) { self.drag_layer(on_screen(at, (s.width, s.height)), false, false); }
            return;
        };
        self.handle_drag = Some(at);
        self.move_point(self.handle, ((at.0 - from.0) / s.width.max(1) as f64, -(at.1 - from.1) / s.height.max(1) as f64));
    }
}

/// The position that keeps frame point `a` at `anchor` when the layer's size becomes `scale` (a frame corner's
/// drag, Mac #379 EditOverlay.fit).
pub fn fit_place(look: &Look, video: f64, view: f64, a: usize, anchor: (f64, f64), scale: f64) -> Option<(f64, f64)> {
    let mut next = look.clone();
    next.scale = scale;
    let now = *Geometry { look: &next, view, video, anchor: 0 }.frame().get(a)?;
    Some((look.pos_x + anchor.0 - now.0, look.pos_y + anchor.1 - now.1))
}

/// The part of a move `d` that goes across edge k (corners k and k + 1), measured in the Screen's own
/// proportions (EditOverlay.stretchEdge).
pub fn across_edge(corners: &[(f64, f64)], k: usize, d: (f64, f64), view: f64) -> (f64, f64) {
    let (i, j) = (k, (k + 1) % 4);
    let e = ((corners[j].0 - corners[i].0) * view, corners[j].1 - corners[i].1);
    let len = e.0.hypot(e.1);
    if len < 1e-9 { return (0.0, 0.0); }
    let n = (-e.1 / len, e.0 / len);
    let t = d.0 * view * n.0 + d.1 * n.1;
    (n.0 * t / view, n.1 * t)
}

/// The corners to store when the placed corners `ks` move by `d` (the others stay).
fn edge_moved(g: &Geometry, corners: &[(f64, f64)], ks: &[usize], d: (f64, f64)) -> [f64; 8] {
    let mut on = corners.to_vec();
    for k in ks { if let Some(p) = on.get_mut(*k) { *p = (p.0 + d.0, p.1 + d.1); } }
    g.landing(&on)
}

fn editing_snap(vals: &[f64], tol: f64, grid: Option<f64>, objects: Option<&[(f64, f64)]>) -> Option<(f64, Option<f64>)> { snap_shift(vals, tol, grid, objects) }

/// A place on a Screen window in pixels (y down) as fractions of it, y up.
fn on_screen(at: (f64, f64), size: (u32, u32)) -> (f64, f64) {
    (at.0 / size.0.max(1) as f64, 1.0 - at.1 / size.1.max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: f64 = 16.0 / 9.0;
    fn placed(look: &Look) -> Vec<(f64, f64)> { Geometry { look, view: VIEW, video: VIEW, anchor: 0 }.handles(Mode::Corners) }
    fn near(a: f64, b: f64) -> bool { (a - b).abs() < 1e-6 }

    /// Mac #435 GroupTransformTests: a move adds to the position; a scale about a point moves the middle toward it and
    /// multiplies the size; a turn of 90° about a point carries the middle round it (in pixels) and adds to the turn.
    #[test]
    fn a_group_moves_scales_and_turns_each_layer() {
        let look = Look { pos_x: 0.1, pos_y: 0.0, scale: 0.5, ..Look::default() };
        let mid = |l: &Look| { let c = placed(l); (c.iter().map(|p| p.0).sum::<f64>() / 4.0, c.iter().map(|p| p.1).sum::<f64>() / 4.0) };
        let m = mid(&look);
        let (x, y, s, r) = group_moved(&look, m, GroupGrab::Move, (0.2, -0.1), 1.0, 0.0, VIEW);
        assert!(near(x, 0.3) && near(y, -0.1) && near(s, 0.5) && near(r, 0.0));
        let o = (0.0, 0.0);
        let (x, y, s, _) = group_moved(&look, m, GroupGrab::Scale(o), (0.0, 0.0), 2.0, 0.0, VIEW);
        let moved = mid(&Look { pos_x: x, pos_y: y, scale: s, ..look.clone() });
        assert!(near(s, 1.0));
        assert!(near(moved.0, m.0 * 2.0) && near(moved.1, m.1 * 2.0), "{moved:?} {m:?}");
        let c = (0.5, 0.5);
        let (x, y, _, r) = group_moved(&look, m, GroupGrab::Turn(c), (0.0, 0.0), 1.0, 90.0, VIEW);
        let turned = mid(&Look { pos_x: x, pos_y: y, ..look.clone() });
        let (vx, vy) = ((m.0 - c.0) * VIEW, m.1 - c.1);
        assert!(near((turned.0 - c.0) * VIEW, -vy) && near(turned.1 - c.1, vx), "{turned:?}");
        assert!(near(r, 90.0));
    }

    /// Mac FrameDragTests: the frame has its corners and edge middles.
    #[test]
    fn the_frame_has_corners_and_edge_middles() {
        let look = Look::default();
        let f = Geometry { look: &look, view: VIEW, video: VIEW, anchor: 0 }.frame();
        assert_eq!(f.len(), 8);
        assert!(near(f[4].0, (f[0].0 + f[1].0) / 2.0) && near(f[4].1, (f[0].1 + f[1].1) / 2.0));
    }

    /// A corner scales about the opposite corner, proportions kept, no corner pin made.
    #[test]
    fn a_corner_scales_about_the_opposite_corner() {
        let mut look = Look::default();
        look.scale = 0.5;
        let before = placed(&look);
        let (x, y) = fit_place(&look, VIEW, VIEW, 0, before[0], 0.8).unwrap();
        let mut after_look = look.clone();
        (after_look.pos_x, after_look.pos_y, after_look.scale) = (x, y, 0.8);
        let after = placed(&after_look);
        assert!(near(after[0].0, before[0].0) && near(after[0].1, before[0].1), "the held corner stays: {before:?} {after:?}");
        let (wb, hb) = ((before[1].0 - before[0].0) * VIEW, before[3].1 - before[0].1);
        let (wa, ha) = ((after[1].0 - after[0].0) * VIEW, after[3].1 - after[0].1);
        assert!(near(wa / ha, wb / hb) && near(wa / wb, 1.6));
        assert!(after_look.corners.is_none());
    }

    /// An edge handle stretches its side only.
    #[test]
    fn an_edge_stretches_one_side_only() {
        let look = Look::default();
        let before = placed(&look);
        let g = Geometry { look: &look, view: VIEW, video: VIEW, anchor: 0 };
        // the right edge (corners 1–2), 0.1 to the right, a little up as well: only the sideways part counts
        let m = across_edge(&before, 1, (0.1, 0.05), VIEW);
        assert!(near(m.0, 0.1) && near(m.1, 0.0), "{m:?}");
        let mut next = look.clone();
        next.corners = Some(edge_moved(&g, &before, &[1, 2], m));
        let after = placed(&next);
        assert!(near(after[0].0, before[0].0) && near(after[3].0, before[3].0));
        assert!(near(after[1].0, before[1].0 + 0.1) && near(after[2].0, before[2].0 + 0.1));
        assert!(near(after[1].1, before[1].1));
    }

    /// Mac testGridAndObjectSnap: within reach of a grid line, or another layer's middle.
    #[test]
    fn snapping_to_the_grid_and_the_other_layers() {
        let tol = 6.0 / 1600.0;
        let s = snap_shift(&[0.3 + 3.0 / 1600.0], tol, Some(0.1), None).unwrap();
        assert!(near(s.0, -3.0 / 1600.0) && s.1.is_none(), "grid lines draw no guide");
        assert!(snap_shift(&[0.3 + 20.0 / 1600.0], tol, Some(0.1), None).is_none());
        assert!(snap_shift(&[0.3 + 3.0 / 1600.0], tol, None, None).is_none(), "snapping off");
        let o = snap_shift(&[0.3 + 2.0 / 1600.0], tol, None, Some(&[(0.2, 0.4)])).unwrap();
        assert!(near(o.1.unwrap(), 0.3), "the other layer's middle, with its guide");
        let e = snap_shift(&[0.998], tol, None, Some(&[])).unwrap();
        assert!(near(e.1.unwrap(), 1.0), "the Screen's edge");
    }

    /// Mac DistributeTests: a 16:9 picture in a tall cell, a portrait one in a wide cell.
    #[test]
    fn a_layer_fits_its_cell_at_its_own_aspect() {
        let c = fit_rect((0.0, 0.0, 1.0 / 3.0, 1.0), VIEW, VIEW);
        let (w, h) = (c[2] - c[0], c[5] - c[1]);
        assert!(near(w, 1.0 / 3.0) && near(w * VIEW / h, VIEW) && near((c[1] + c[5]) / 2.0, 0.5));
        let c = fit_rect((0.5, 0.0, 0.5, 1.0), 9.0 / 16.0, VIEW);
        let (w, h) = (c[2] - c[0], c[5] - c[1]);
        assert!(near(h, 1.0) && near(w * VIEW / h, 9.0 / 16.0) && near((c[0] + c[2]) / 2.0, 0.75));
    }

    #[test]
    fn spreading_in_a_row_a_column_and_a_grid() {
        let at = [(0.8, 0.5), (0.1, 0.2), (0.5, 0.9)];
        // a row: left to right, equal cells
        let row = spread_cells(&at, Spread::Horizontal);
        assert_eq!(row.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2, 0]);
        assert!(row.iter().enumerate().all(|(k, c)| near(c.1 .0, k as f64 / 3.0) && near(c.1 .2, 1.0 / 3.0) && near(c.1 .3, 1.0)));
        // a column: top down
        let col = spread_cells(&at, Spread::Vertical);
        assert_eq!(col.iter().map(|c| c.0).collect::<Vec<_>>(), [2, 0, 1]);
        assert!(near(col[0].1 .1, 2.0 / 3.0));
        // a 2-column grid of 3: the short last row is centred
        let grid = spread_cells(&at, Spread::Grid(2));
        let last = grid.last().unwrap().1;
        assert!(near(last.0 + last.2 / 2.0, 0.5) && near(last.1, 0.0), "{grid:?}");
    }
    #[test]
    fn lines_and_points_become_triangles_inside_their_place() {
        let d = Drawing { mode: Mode::Corners, lines: vec![vec![(0.0, 0.0), (1.0, 0.0)]], points: vec![(0.5, 0.5), (0.2, 0.2)], chosen: 0, knobs_from: None, always: false };
        let t = triangles(&d, (1000.0, 500.0), 1.0);
        assert_eq!(t.len(), 6 + 2 * 2 * 16 * 3);
        // the chosen point is red and larger
        let red = t.iter().filter(|v| v[2] == CHOSEN[0] && v[3] == CHOSEN[1]).count();
        assert_eq!(red, 48);
        assert!(t.iter().all(|v| v[0] >= -0.02 && v[0] <= 1.02));
    }
}
