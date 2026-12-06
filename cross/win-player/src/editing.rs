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
    Move { start: (f64, f64), last: (f64, f64) },
    Rotate { look0: f64, last: f64, total: f64 },
    Scale { look0: f64, dist0: f64 },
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
        output.layers.iter().filter(|l| l.visible && l.opacity > 0.01).find(|l| {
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
        let points: Vec<(f32, f32)> = g.handles(mode).into_iter().map(f).collect();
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
        // Nothing chosen: a press on a layer chooses it and begins to move it; elsewhere nothing.
        if self.chosen_layer().is_none() {
            if self.top_layer_at(at).is_some() { self.pick_layer(at); if self.chosen_layer().is_some() { self.gesture = Some(Gesture::Move { start: at, last: at }); } }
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
            Some((id, _)) if Some(&id) == chosen.as_ref() => self.gesture = Some(Gesture::Move { start: at, last: at }),
            // another layer on top: just outside a corner of the chosen one, its own turn zone wins
            Some(_) if !crate::zoom::on_layer(&look, aspect, video, at) && corners.iter().any(|c| dist(*c, at) < reach) => {
                self.gesture = Some(Gesture::Rotate { look0: look.rotation, last: Self::angle(middle, at, aspect), total: 0.0 });
            }
            Some(_) => { self.pick_layer(at); self.gesture = Some(Gesture::Move { start: at, last: at }); }
            None if corners.iter().any(|c| dist(*c, at) < reach) => {
                self.gesture = Some(Gesture::Rotate { look0: look.rotation, last: Self::angle(middle, at, aspect), total: 0.0 });
            }
            None => self.pick_layer(at),
        }
    }

    /// The angle of `at` about `middle` in degrees, in the Screen's own proportions.
    fn angle(middle: (f64, f64), at: (f64, f64), aspect: f64) -> f64 {
        ((at.1 - middle.1).atan2((at.0 - middle.0) * aspect)).to_degrees()
    }

    /// The pointer moved while a gesture is held. ⇧: a move keeps to one axis, a turn to 15°.
    pub fn drag_layer(&mut self, at: (f64, f64), shift: bool) {
        let Some(g) = self.gesture else { return };
        let Some((layer, look, video)) = self.chosen_layer() else { return };
        let aspect = self.view_aspect();
        let middle = Geometry { look: &look, view: aspect, video, anchor: self.anchor }.handles(Mode::Corners)
            .iter().fold((0.0, 0.0), |s, c| (s.0 + c.0 / 4.0, s.1 + c.1 / 4.0));
        match g {
            Gesture::Move { start, last } => {
                let mut d = (at.0 - last.0, at.1 - last.1);
                if shift { if ((at.0 - start.0) * aspect).abs() >= (at.1 - start.1).abs() { d.1 = 0.0 } else { d.0 = 0.0 } }
                self.gesture = Some(Gesture::Move { start, last: at });
                if d != (0.0, 0.0) { self.change(Change::Position { layer, x: look.pos_x + d.0, y: look.pos_y + d.1 }); }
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
            if matches!(self.gesture, Some(Gesture::Scale { .. })) { self.drag_layer(on_screen(at, (s.width, s.height)), false); }
            return;
        };
        self.handle_drag = Some(at);
        self.move_point(self.handle, ((at.0 - from.0) / s.width.max(1) as f64, -(at.1 - from.1) / s.height.max(1) as f64));
    }
}

/// A place on a Screen window in pixels (y down) as fractions of it, y up.
fn on_screen(at: (f64, f64), size: (u32, u32)) -> (f64, f64) {
    (at.0 / size.0.max(1) as f64, 1.0 - at.1 / size.1.max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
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
