//! The corner-pin and mesh points of the chosen layer: where they are on the Screen, what moving
//! one changes, and the lines drawn while editing. A port of EditOverlay.swift (`handles` :44,
//! `move` :63, `draw` :142) and Warp.swift (`Place` :96, `cornersLanding` :134). Points are
//! fractions of the Screen with y up, as on the Mac.
use crate::show::Look;
use crate::warp::{self, Homography, Place};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode { #[default] None, Corners, Mesh, Bezier }

/// What a moved point changes.
#[derive(Debug, Clone, PartialEq)]
pub enum Moved { Corners([f64; 8]), Mesh(Vec<f64>), Tan(Vec<f64>) }

/// `anchor`: Bezier mode shows the handles of this mesh point (the last one picked).
pub struct Geometry<'a> { pub look: &'a Look, pub view: f64, pub video: f64, pub anchor: usize }

impl Geometry<'_> {
    fn corners(&self) -> [f64; 8] { warp::corners(self.look, self.view, self.video) }

    pub fn handles(&self, mode: Mode) -> Vec<(f64, f64)> {
        let q = self.corners();
        let place = Place::new(self.look, &q, self.view);
        match mode {
            Mode::None => vec![],
            Mode::Corners => (0..4).map(|k| place.map((q[k * 2], q[k * 2 + 1]))).collect(),
            Mode::Mesh | Mode::Bezier => {
                let h = Homography::new(&q);
                let m = self.look.mesh_offsets();
                let (cols, rows) = (self.look.mesh_cols, self.look.mesh_rows);
                let mut out = vec![];
                for j in 0..=rows {
                    for i in 0..=cols {
                        let k = (j * (cols + 1) + i) * 2;
                        let b = warp::node_base(self.look, i as i64, j as i64);
                        let p = h.map(b.0, b.1);
                        out.push(place.map((p.0 + m[k], p.1 + m[k + 1])));
                    }
                }
                if mode == Mode::Bezier {
                    // The picked point's handles after the points: column +, row +, then their
                    // mirrored ends (column −, row −), each a third of the way along the slope.
                    let n = out.len();
                    let a = self.anchor.min(n - 1);
                    let (i, j) = ((a % (cols + 1)) as i64, (a / (cols + 1)) as i64);
                    let (su, sv) = self.slope(&h, &m, i, j);
                    let (du, dv) = (place.turn(su), place.turn(sv));
                    let node = out[a];
                    let end = |d: (f64, f64), sign: f64| (node.0 + sign * d.0 / 3.0, node.1 + sign * d.1 / 3.0);
                    out.extend([end(du, 1.0), end(dv, 1.0), end(du, -1.0), end(dv, -1.0)]);
                }
                out
            }
        }
    }

    /// The curve's slope at mesh point (i, j) per cell: the corner pin's own plus the handle (or the
    /// automatic one).
    fn slope(&self, h: &Homography, m: &[f64], i: i64, j: i64) -> ((f64, f64), (f64, f64)) {
        let (bu, bv) = warp::base_tangents(self.look, h, i, j);
        let (tu, tv) = match self.look.tangents() {
            Some(t) => { let k = ((j * (self.look.mesh_cols as i64 + 1) + i) * 4) as usize; ((t[k], t[k + 1]), (t[k + 2], t[k + 3])) }
            None => warp::auto_tangents(self.look, m, i, j),
        };
        ((bu.0 + tu.0, bu.1 + tu.1), (bv.0 + tv.0, bv.1 + tv.1))
    }

    /// The corners to store so that the layer's four corners land at `on` (BL, BR, TR, TL on the Screen;
    /// Warp.swift `cornersLanding`).
    pub fn landing(&self, on: &[(f64, f64)]) -> [f64; 8] {
        let flat = Place::new(self.look, &[0.0; 8], self.view);
        let mid = on.iter().take(4).fold((0.0, 0.0), |a, p| (a.0 + p.0 / 4.0, a.1 + p.1 / 4.0));
        let c = (mid.0 - self.look.pos_x, mid.1 - self.look.pos_y);
        let mut out = [0.0; 8];
        for (i, q) in on.iter().take(4).enumerate() {
            let u = flat.unturn((q.0 - mid.0, q.1 - mid.1));
            (out[i * 2], out[i * 2 + 1]) = (c.0 + u.0, c.1 + u.1);
        }
        out
    }

    /// The transform frame's points (Mac #379): the four corners, then the middles of the edges
    /// (k between corners k and k + 1).
    pub fn frame(&self) -> Vec<(f64, f64)> {
        let c = self.handles(Mode::Corners);
        let mut out = c.clone();
        for k in 0..4 { let (a, b) = (c[k], c[(k + 1) % 4]); out.push(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)); }
        out
    }

    /// Point `k` moved by `d` on the Screen.
    pub fn moved(&self, mode: Mode, k: usize, d: (f64, f64)) -> Option<Moved> {
        match mode {
            Mode::None => None,
            // Points are dragged on the Screen; the corners that land there are stored (the others
            // stay where they are).
            Mode::Corners => {
                let mut on = self.handles(Mode::Corners);
                let p = on.get_mut(k)?;
                *p = (p.0 + d.0, p.1 + d.1);
                Some(Moved::Corners(self.landing(&on)))
            }
            Mode::Bezier if k >= (self.look.mesh_cols + 1) * (self.look.mesh_rows + 1) => {
                // A handle end: put its end where it was dragged to (the other end mirrors it).
                let n = (self.look.mesh_cols + 1) * (self.look.mesh_rows + 1);
                let q = self.corners();
                let (h, place, m) = (Homography::new(&q), Place::new(self.look, &q, self.view), self.look.mesh_offsets());
                let cols = self.look.mesh_cols;
                let a = self.anchor.min(n - 1);
                let (i, j) = ((a % (cols + 1)) as i64, (a / (cols + 1)) as i64);
                let (su, sv) = self.slope(&h, &m, i, j);
                let which = k - n;
                let (sign, rows_dir) = (if which < 2 { 1.0 } else { -1.0 }, which % 2 == 1);
                let turned = place.turn(if rows_dir { sv } else { su });
                let cur = (turned.0 / 3.0 * sign, turned.1 / 3.0 * sign);
                let e = place.unturn((cur.0 + d.0, cur.1 + d.1));
                let total = (e.0 * 3.0 * sign, e.1 * 3.0 * sign);
                let (bu, bv) = warp::base_tangents(self.look, &h, i, j);
                let base = if rows_dir { bv } else { bu };
                let mut t = self.look.tangents().map(|t| t.to_vec()).unwrap_or_else(|| warp::auto_tangent_array(self.look, &m));
                let at = (j as usize * (cols + 1) + i as usize) * 4 + if rows_dir { 2 } else { 0 };
                t[at] = total.0 - base.0;
                t[at + 1] = total.1 - base.1;
                Some(Moved::Tan(t))
            }
            Mode::Mesh | Mode::Bezier => {
                let mut m = self.look.mesh_offsets();
                if k * 2 + 1 >= m.len() { return None; }
                let e = Place::new(self.look, &self.corners(), self.view).unturn(d);
                m[k * 2] += e.0;
                m[k * 2 + 1] += e.1;
                Some(Moved::Mesh(m))
            }
        }
    }

    /// The warped outline and (in mesh mode) the mesh lines, each as a run of points.
    pub fn lines(&self, mode: Mode) -> Vec<Vec<(f64, f64)>> {
        if mode == Mode::None { return vec![]; }
        const STEPS: usize = 32;
        let q = self.corners();
        let (h, place, m) = (Homography::new(&q), Place::new(self.look, &q, self.view), self.look.mesh_offsets());
        let at = |u: f64, v: f64| {
            let c = warp::canvas(self.look, u, v);
            let o = h.map(c.0, c.1);
            let d = warp::mesh_offset(self.look, &m, u, v);
            place.map((o.0 + d.0, o.1 + d.1))
        };
        let (cols, rows) = if mode == Mode::Mesh || mode == Mode::Bezier { (self.look.mesh_cols, self.look.mesh_rows) } else { (1, 1) };
        let along = |t: usize| t as f64 / STEPS as f64;
        (0..=cols).map(|i| (0..=STEPS).map(|t| at(i as f64 / cols as f64, along(t))).collect())
            .chain((0..=rows).map(|j| (0..=STEPS).map(|t| at(along(t), j as f64 / rows as f64)).collect()))
            .collect()
    }

    /// The point within `reach` of `at` (both in pixels of a Screen drawn `size` large, y down).
    pub fn hit(&self, mode: Mode, at: (f64, f64), size: (f64, f64), reach: f64) -> Option<usize> {
        self.handles(mode).iter().enumerate()
            .map(|(k, p)| (k, ((p.0 * size.0 - at.0).powi(2) + ((1.0 - p.1) * size.1 - at.1).powi(2)).sqrt()))
            .filter(|(_, d)| *d < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: (f64, f64), b: (f64, f64)) -> bool { (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9 }

    /// A turned, scaled and moved layer: a dragged corner lands where it is dragged and the other
    /// three stay.
    #[test]
    fn a_dragged_corner_lands_there_and_the_others_stay() {
        let mut look = Look::default();
        (look.pos_x, look.pos_y, look.scale, look.rotation) = (0.1, -0.05, 0.7, 30.0);
        let g = Geometry { look: &look, view: 16.0 / 9.0, video: 4.0 / 3.0, anchor: 0 };
        let before = g.handles(Mode::Corners);
        let Some(Moved::Corners(c)) = g.moved(Mode::Corners, 2, (0.03, 0.02)) else { panic!() };
        let mut after = look.clone();
        after.corners = Some(c);
        let now = Geometry { look: &after, view: g.view, video: g.video, anchor: 0 }.handles(Mode::Corners);
        for k in 0..4 {
            let want = if k == 2 { (before[k].0 + 0.03, before[k].1 + 0.02) } else { before[k] };
            assert!(close(now[k], want), "corner {k}: {:?} {:?}", now[k], want);
        }
    }
    #[test]
    fn a_dragged_mesh_point_moves_by_that_much() {
        let mut look = Look::default();
        (look.scale, look.rotation) = (0.8, 15.0);
        let g = Geometry { look: &look, view: 16.0 / 9.0, video: 16.0 / 9.0, anchor: 0 };
        let before = g.handles(Mode::Mesh);
        assert_eq!(before.len(), 25);
        let Some(Moved::Mesh(m)) = g.moved(Mode::Mesh, 12, (0.02, -0.04)) else { panic!() };
        let mut after = look.clone();
        after.mesh = m;
        let now = Geometry { look: &after, view: g.view, video: g.video, anchor: 0 }.handles(Mode::Mesh);
        assert!(close(now[12], (before[12].0 + 0.02, before[12].1 - 0.04)));
        assert!(close(now[0], before[0]));
    }
    #[test]
    fn a_dragged_bezier_handle_bends_the_curve_and_the_point_stays() {
        let mut look = Look::default();
        (look.scale, look.rotation) = (0.8, 15.0);
        let g = Geometry { look: &look, view: 16.0 / 9.0, video: 16.0 / 9.0, anchor: 12 };
        let before = g.handles(Mode::Bezier);
        assert_eq!(before.len(), 25 + 4);
        let Some(Moved::Tan(t)) = g.moved(Mode::Bezier, 25, (0.02, 0.01)) else { panic!() };
        let mut after = look.clone();
        after.mesh_tan = t;
        let now = Geometry { look: &after, view: g.view, video: g.video, anchor: 12 }.handles(Mode::Bezier);
        assert!(close(now[12], before[12]), "the point stays");
        assert!(close(now[25], (before[25].0 + 0.02, before[25].1 + 0.01)), "the end lands where it was dragged");
        assert!(close(now[27], (2.0 * now[12].0 - now[25].0, 2.0 * now[12].1 - now[25].1)), "the other end mirrors it");
    }
    #[test]
    fn a_press_finds_the_point_under_it() {
        let look = Look::default();
        let g = Geometry { look: &look, view: 16.0 / 9.0, video: 16.0 / 9.0, anchor: 0 };
        // bottom-left of the Screen is at the bottom of a window drawn y down
        assert_eq!(g.hit(Mode::Corners, (3.0, 717.0), (1280.0, 720.0), 18.0), Some(0));
        assert_eq!(g.hit(Mode::Corners, (640.0, 360.0), (1280.0, 720.0), 18.0), None);
        assert_eq!(g.lines(Mode::Corners).len(), 4);
        assert_eq!(g.lines(Mode::Mesh).len(), 10);
    }
}
