//! Editing the chosen layer's corners and mesh in the running player: the keys (AppModel.swift
//! `key` :2108), the points on the Screen window and in the preview, and their drawing
//! (EditOverlay.swift `draw`).
use crate::edit::{Change, Field};
use crate::handles::{Geometry, Mode, Moved};
use crate::show::Look;
use crate::App;

/// What is drawn over the picture while editing: points as fractions of the Screen, y up.
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    pub mode: Mode,
    pub lines: Vec<Vec<(f32, f32)>>,
    pub points: Vec<(f32, f32)>,
    pub chosen: usize,
}

const LINE: [f32; 4] = [1.0, 0.84, 0.04, 0.85];
const POINT: [f32; 4] = [1.0, 0.84, 0.04, 1.0];
const CHOSEN: [f32; 4] = [1.0, 0.27, 0.23, 1.0];
const EDGE: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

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
        let r = if chosen { 9.0 } else { 6.0 } * scale;
        let c = (p.0 * w, p.1 * h);
        for (radius, color) in [(r + scale, EDGE), (r, if chosen { CHOSEN } else { POINT })] {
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
        let (Some(screen), Some(output)) = (self.screens.iter().find(|s| s.id == id), self.outputs.iter().find(|o| o.id == id)) else { return vec![] };
        screen.looks.iter().filter_map(|(layer, clip, look)| {
            let v = output.layers.iter().find(|l| &l.id == layer).filter(|l| l.visible)?;
            let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64).unwrap_or(0.0);
            let at = crate::marks::box_of(&Geometry { look, view: aspect, video }.handles(Mode::Mesh))?;
            Some(crate::marks::Label { name: v.name.clone(), file: v.clip.clone(), at })
        }).collect()
    }

    /// The chosen layer's warped outline, for the preview (B).
    pub fn chosen_outline(&self) -> Vec<Vec<(f32, f32)>> {
        if !self.prefs.show_selection || self.edit_mode != Mode::None { return vec![]; }
        let Some((_, look, video)) = self.chosen_layer() else { return vec![] };
        Geometry { look: &look, view: self.view_aspect(), video }.lines(Mode::Corners).into_iter()
            .map(|r| r.into_iter().map(|p| (p.0 as f32, p.1 as f32)).collect()).collect()
    }

    /// A press on the picture at `at` (fractions of the Screen, y up): the frontmost visible layer
    /// there becomes the chosen one; an empty spot keeps the choice.
    pub fn pick_layer(&mut self, at: (f64, f64)) {
        let aspect = self.view_aspect();
        let Some(output) = self.outputs.get(self.screen_index()) else { return };
        let Some(screen) = self.screens.get(self.screen_index()) else { return };
        // `outputs` lists front first
        let hit = output.layers.iter().filter(|l| l.visible && l.opacity > 0.01).find(|l| {
            screen.looks.iter().find(|x| x.0 == l.id).map(|(_, clip, look)| {
                let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64).unwrap_or(16.0 / 9.0);
                crate::zoom::on_layer(look, aspect, video, at)
            }).unwrap_or(false)
        }).map(|l| (l.id.clone(), l.name.clone()));
        let Some((id, name)) = hit else { return };
        if self.chosen_layer().map(|c| c.0 == id).unwrap_or(false) { return; }
        let Some(c) = &mut self.control else { return };
        c.choose_layer(id);
        self.handle = 0;
        self.dirty = true;
        let t = format!("{}: {name}", self.tr("レイヤー", "Layer"));
        self.notify(t);
    }

    /// The chosen layer's box on the Screen, and whether its grid is on.
    pub fn chosen_box(&self) -> (Option<[f32; 4]>, bool) {
        let Some((_, look, video)) = self.chosen_layer() else { return (None, false) };
        let points = Geometry { look: &look, view: self.view_aspect(), video }.handles(Mode::Mesh);
        (crate::marks::box_of(&points), look.show_grid)
    }

    /// G: the check grid on the chosen layer (kept in the show, as the Mac's).
    pub fn toggle_grid(&mut self) {
        let Some((layer, look, _)) = self.chosen_layer() else { let t = self.tr("レイヤーを選んでください", "Select a layer"); return self.notify(t) };
        self.change(Change::Grid { layer, on: !look.show_grid });
    }

    /// L: the layer behind the chosen one (round to the front).
    pub fn next_layer(&mut self) {
        let Some(output) = self.outputs.get(self.screen_index()) else { return };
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
        let looks = &self.screens.get(self.screen_index())?.looks;
        let (id, clip, look) = wanted.and_then(|w| looks.iter().find(|l| l.0 == w))
            // back first in the file: the front layer is the last
            .or_else(|| looks.last())?;
        let video = clip.and_then(|k| self.clips.get(k)).map(|c| c.w as f64 / c.h.max(1) as f64).unwrap_or(0.0);
        Some((id.clone(), look.clone(), video))
    }

    /// The Screen's width over height.
    pub fn view_aspect(&self) -> f64 {
        self.screen_window().map(|w| { let s = w.inner_size(); s.width.max(1) as f64 / s.height.max(1) as f64 }).unwrap_or(16.0 / 9.0)
    }

    pub fn edit_drawing(&self) -> Option<Drawing> {
        if self.edit_mode == Mode::None { return None; }
        let (_, look, video) = self.chosen_layer()?;
        let g = Geometry { look: &look, view: self.view_aspect(), video };
        let f = |p: (f64, f64)| (p.0 as f32, p.1 as f32);
        let points: Vec<(f32, f32)> = g.handles(self.edit_mode).into_iter().map(f).collect();
        let chosen = self.handle.min(points.len().saturating_sub(1));
        Some(Drawing { mode: self.edit_mode, lines: g.lines(self.edit_mode).into_iter().map(|r| r.into_iter().map(f).collect()).collect(), points, chosen })
    }

    pub fn set_edit_mode(&mut self, mode: Mode) {
        if mode != Mode::None && self.chosen_layer().is_none() { let t = self.tr("レイヤーがありません", "No layer"); return self.notify(t); }
        self.edit_mode = if self.edit_mode == mode { Mode::None } else { mode };
        self.handle = 0;
        self.handle_drag = None;
        if self.edit_mode != Mode::None {
            let what = if self.edit_mode == Mode::Corners { self.tr("四隅の変形を編集中", "Editing the corner pin") } else { self.tr("曲面メッシュを編集中", "Editing the mesh") };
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
        let g = Geometry { look: &look, view: self.view_aspect(), video };
        match g.moved(self.edit_mode, k, d) {
            Some(Moved::Corners(c)) => self.change(Change::Corners { layer: id, corners: Some(c) }),
            Some(Moved::Mesh(m)) => self.change(Change::Mesh { layer: id, mesh: m }),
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
        let Some(d) = self.edit_drawing() else { return };
        let n = d.points.len() as i64;
        if n > 0 { self.handle = ((d.chosen as i64 + step + n) % n) as usize; self.dirty = true; }
    }

    /// 0: while editing, the corners or the mesh as they were at first; else position, size, turn.
    pub fn reset_chosen(&mut self) {
        let Some((layer, _, _)) = self.chosen_layer() else { let t = self.tr("レイヤーを選んでください", "Select a layer"); return self.notify(t) };
        self.change(match self.edit_mode {
            Mode::Corners => Change::Corners { layer, corners: None },
            Mode::Mesh => Change::Mesh { layer, mesh: vec![] },
            Mode::None => Change::ResetTransform { layer },
        });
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

    /// A press on the Screen window at `at` (pixels): true when it took a point.
    pub fn grab_point(&mut self, at: (f64, f64)) -> bool {
        if self.edit_mode == Mode::None { return false; }
        let (Some(w), Some((_, look, video))) = (self.screen_window(), self.chosen_layer()) else { return false };
        let s = w.inner_size();
        let g = Geometry { look: &look, view: self.view_aspect(), video };
        match g.hit(self.edit_mode, at, (s.width as f64, s.height as f64), 18.0 * w.scale_factor()) {
            Some(k) => { self.handle = k; self.handle_drag = Some(at); self.dirty = true; true }
            None => false,
        }
    }

    /// The pointer moved on the Screen window while a point is held.
    pub fn drag_point(&mut self, at: (f64, f64)) {
        let (Some(from), Some(w)) = (self.handle_drag, self.screen_window()) else { return };
        let s = w.inner_size();
        self.handle_drag = Some(at);
        self.move_point(self.handle, ((at.0 - from.0) / s.width.max(1) as f64, -(at.1 - from.1) / s.height.max(1) as f64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_and_points_become_triangles_inside_their_place() {
        let d = Drawing { mode: Mode::Corners, lines: vec![vec![(0.0, 0.0), (1.0, 0.0)]], points: vec![(0.5, 0.5), (0.2, 0.2)], chosen: 0 };
        let t = triangles(&d, (1000.0, 500.0), 1.0);
        assert_eq!(t.len(), 6 + 2 * 2 * 16 * 3);
        // the chosen point is red and larger
        let red = t.iter().filter(|v| v[2] == CHOSEN[0] && v[3] == CHOSEN[1]).count();
        assert_eq!(red, 48);
        assert!(t.iter().all(|v| v[0] >= -0.02 && v[0] <= 1.02));
    }
}
