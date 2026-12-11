//! Layer geometry, ported from the Mac app (Sources/SyncPlayer/Warp.swift, GPU.vertices): the movie
//! fills the layer's four corners (corner pin, a projective map), a Catmull-Rom mesh adds offsets,
//! and position / scale / rotation move the whole layer on the Screen. Coordinates are fractions of
//! the Screen with y pointing up (0 = bottom), as on the Mac.
use crate::show::Look;

pub const N: usize = 48; // grid subdivisions, as GPU.N

/// Corners (BL, BR, TR, TL) that fit a picture of `video` aspect inside a Screen of `view` aspect.
pub fn fit_corners(view: f64, video: f64) -> [f64; 8] {
    let (mut w, mut h) = (1.0, 1.0);
    if video > 0.0 && view > 0.0 {
        if video > view { h = view / video } else { w = video / view }
    }
    let (x0, y0) = ((1.0 - w) / 2.0, (1.0 - h) / 2.0);
    [x0, y0, x0 + w, y0, x0 + w, y0 + h, x0, y0 + h]
}

pub fn corners(s: &Look, view: f64, video: f64) -> [f64; 8] { s.corners.unwrap_or_else(|| fit_corners(view, video)) }

/// Projective map of the unit square onto the quad (Heckbert's square-to-quad).
pub struct Homography { a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, g: f64, h: f64 }

impl Homography {
    pub fn new(q: &[f64; 8]) -> Self {
        let [x0, y0, x1, y1, x2, y2, x3, y3] = *q;
        let (dx1, dx2, dx3) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
        let (dy1, dy2, dy3) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
        let den = dx1 * dy2 - dx2 * dy1;
        if (dx3.abs() < 1e-12 && dy3.abs() < 1e-12) || den.abs() < 1e-12 {
            Homography { a: x1 - x0, b: x3 - x0, c: x0, d: y1 - y0, e: y3 - y0, f: y0, g: 0.0, h: 0.0 }
        } else {
            let g = (dx3 * dy2 - dx2 * dy3) / den;
            let h = (dx1 * dy3 - dx3 * dy1) / den;
            Homography { a: x1 - x0 + g * x1, b: x3 - x0 + h * x3, c: x0, d: y1 - y0 + g * y1, e: y3 - y0 + h * y3, f: y0, g, h }
        }
    }
    pub fn map(&self, u: f64, v: f64) -> (f64, f64) {
        let w = self.g * u + self.h * v + 1.0;
        ((self.a * u + self.b * v + self.c) / w, (self.d * u + self.e * v + self.f) / w)
    }
    /// The picture place (u, v) a point of the quad comes from (the inverse; None when the quad is degenerate).
    pub fn unmap(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        // the matrix [a b c; d e f; g h 1] inverted by its adjugate
        let (a, b, c, d, e, f, g, h) = (self.a, self.b, self.c, self.d, self.e, self.f, self.g, self.h);
        let (ia, ib, ic) = (e - f * h, c * h - b, b * f - c * e);
        let (id, ie, i_f) = (f * g - d, a - c * g, c * d - a * f);
        let (ig, ih, ii) = (d * h - e * g, b * g - a * h, a * e - b * d);
        let w = ig * x + ih * y + ii;
        if w.abs() < 1e-12 { return None; }
        Some(((ia * x + ib * y + ic) / w, (id * x + ie * y + i_f) / w))
    }
}

/// The picture place (u, v; 0…1 across the movie, v up) under a point `at` of the Screen (Mac `pictureUV`; the mesh is
/// left out), for dragging the crop frame and the pivot.
pub fn picture_uv(s: &Look, view: f64, video: f64, at: (f64, f64)) -> Option<(f64, f64)> {
    let q = corners(s, view, video);
    Homography::new(&q).unmap_place(&Place::new(s, &q, view), at)
}

impl Homography {
    fn unmap_place(&self, p: &Place, at: (f64, f64)) -> Option<(f64, f64)> { let b = p.unmap(at); self.unmap(b.0, b.1) }
}

/// Where a picture place (u, v) lands on the Screen (the mesh left out).
pub fn screen_of(s: &Look, view: f64, video: f64, uv: (f64, f64)) -> (f64, f64) {
    let q = corners(s, view, video);
    Place::new(s, &q, view).map(Homography::new(&q).map(uv.0, uv.1))
}

/// The pivot put at picture place `uv` (None = back to the middle of the corners) without the picture moving: the position
/// makes up for the pivot's move (Mac #392 `withPivot`). The pivot stays within -1…2 of the picture.
pub fn with_pivot(s: &Look, uv: Option<(f64, f64)>, view: f64, video: f64) -> Look {
    let q = corners(s, view, video);
    let mut t = s.clone();
    t.pivot = uv.map(|(u, v)| (u.clamp(-1.0, 2.0), v.clamp(-1.0, 2.0)));
    if t.pivot == s.pivot { return t; }
    let (p0, p1) = (Place::new(s, &q, view), Place::new(&t, &q, view));
    let back = p1.turn((p1.c.0 - p0.c.0, p1.c.1 - p0.c.1));
    let d = (p0.c.0 - p1.c.0 + back.0, p0.c.1 - p1.c.1 + back.1);
    (t.pos_x, t.pos_y) = (s.pos_x + d.0, s.pos_y + d.1);
    t
}

/// The point scale and rotation turn about, on the Screen (the pivot, else the middle of the corners, then moved).
pub fn pivot_on_screen(s: &Look, view: f64, video: f64) -> (f64, f64) {
    let q = corners(s, view, video);
    let p = Place::new(s, &q, view);
    (p.c.0 + p.pos.0, p.c.1 + p.pos.1)
}

fn catmull(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * p1) + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn mesh_point(s: &Look, m: &[f64], i: i64, j: i64) -> (f64, f64) {
    let (cols, rows) = (s.mesh_cols as i64, s.mesh_rows as i64);
    let k = ((j.clamp(0, rows) * (cols + 1) + i.clamp(0, cols)) * 2) as usize;
    (m[k], m[k + 1])
}

/// The automatic (Catmull-Rom) slope of the mesh offsets at point (i, j): along the columns and the
/// rows, per cell. An end uses the one neighbour it has (Warp.swift `autoTangents`).
pub fn auto_tangents(s: &Look, m: &[f64], i: i64, j: i64) -> ((f64, f64), (f64, f64)) {
    let p = |a: i64, b: i64| mesh_point(s, m, a, b);
    let (r, l, t, b) = (p(i + 1, j), p(i - 1, j), p(i, j + 1), p(i, j - 1));
    (((r.0 - l.0) / 2.0, (r.1 - l.1) / 2.0), ((t.0 - b.0) / 2.0, (t.1 - b.1) / 2.0))
}

/// The place in the picture that mesh position (u, v) holds: (u, v) itself, or with "mesh follows the
/// Cut's shape" on, a smooth lattice whose edge is the outline (Warp.swift `canvas`).
pub fn canvas(s: &Look, u: f64, v: f64) -> (f64, f64) {
    let Some(f) = s.fit_nodes() else { return (u, v) };
    let (cols, rows) = (s.mesh_cols as i64, s.mesh_rows as i64);
    let (fx, fy) = (u * cols as f64, v * rows as f64);
    let ix = (fx.floor() as i64).clamp(0, cols - 1);
    let iy = (fy.floor() as i64).clamp(0, rows - 1);
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let node = |i: i64, j: i64, k: usize| f[((j.clamp(0, rows) * (cols + 1) + i.clamp(0, cols)) * 2) as usize + k];
    let mut out = [0.0; 2];
    for (k, o) in out.iter_mut().enumerate() {
        let mut col = [0.0; 4];
        for (r, c) in col.iter_mut().enumerate() {
            let j = iy - 1 + r as i64;
            *c = catmull(node(ix - 1, j, k), node(ix, j, k), node(ix + 1, j, k), node(ix + 2, j, k), tx);
        }
        *o = catmull(col[0], col[1], col[2], col[3], ty).clamp(0.0, 1.0);
    }
    (out[0], out[1])
}

/// Where mesh point (i, j) sits in the picture before any offset (Warp.swift `nodeBase`).
pub fn node_base(s: &Look, i: i64, j: i64) -> (f64, f64) {
    if let Some(f) = s.fit_nodes() {
        let k = ((j * (s.mesh_cols as i64 + 1) + i) * 2) as usize;
        return (f[k], f[k + 1]);
    }
    (i as f64 / s.mesh_cols as f64, j as f64 / s.mesh_rows as f64)
}

/// The slope of the corner pin's own grid at point (i, j), per cell (Warp.swift `baseTangents`).
pub fn base_tangents(s: &Look, h: &Homography, i: i64, j: i64) -> ((f64, f64), (f64, f64)) {
    let (cols, rows) = (s.mesh_cols as i64, s.mesh_rows as i64);
    let (i0, i1, j0, j1) = ((i - 1).max(0), (i + 1).min(cols), (j - 1).max(0), (j + 1).min(rows));
    let at = |a: i64, b: i64| { let p = node_base(s, a, b); h.map(p.0, p.1) };
    let (r, l, t, b) = (at(i1, j), at(i0, j), at(i, j1), at(i, j0));
    let (nu, nv) = ((i1 - i0) as f64, (j1 - j0) as f64);
    (((r.0 - l.0) / nu, (r.1 - l.1) / nu), ((t.0 - b.0) / nv, (t.1 - b.1) / nv))
}

/// Every point's automatic handles, in the layout of `Look::mesh_tan`.
pub fn auto_tangent_array(s: &Look, m: &[f64]) -> Vec<f64> {
    let mut out = vec![];
    for j in 0..=s.mesh_rows as i64 {
        for i in 0..=s.mesh_cols as i64 {
            let (u, v) = auto_tangents(s, m, i, j);
            out.extend_from_slice(&[u.0, u.1, v.0, v.1]);
        }
    }
    out
}

/// Mesh offset from stored handles: a bicubic Hermite patch per cell (the twist is the automatic
/// smooth one), so with the automatic handles it is the Catmull-Rom surface.
fn hermite_offset(s: &Look, m: &[f64], tan: &[f64], u: f64, v: f64) -> (f64, f64) {
    let (cols, rows) = (s.mesh_cols as i64, s.mesh_rows as i64);
    let (fx, fy) = (u * cols as f64, v * rows as f64);
    let ix = (fx.floor() as i64).clamp(0, cols - 1);
    let iy = (fy.floor() as i64).clamp(0, rows - 1);
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let tu = |i: i64, j: i64| { let k = ((j * (cols + 1) + i) * 4) as usize; (tan[k], tan[k + 1]) };
    let tv = |i: i64, j: i64| { let k = ((j * (cols + 1) + i) * 4) as usize; (tan[k + 2], tan[k + 3]) };
    let tw = |i: i64, j: i64| {
        let p = |a: i64, b: i64| mesh_point(s, m, a, b);
        let (a, b, c, d) = (p(i + 1, j + 1), p(i - 1, j + 1), p(i + 1, j - 1), p(i - 1, j - 1));
        (((a.0 - b.0) - (c.0 - d.0)) / 4.0, ((a.1 - b.1) - (c.1 - d.1)) / 4.0)
    };
    let basis = |t: f64| { let (t2, t3) = (t * t, t * t * t); ([2.0 * t3 - 3.0 * t2 + 1.0, -2.0 * t3 + 3.0 * t2], [t3 - 2.0 * t2 + t, t3 - t2]) };
    let ((vx, dx), (vy, dy)) = (basis(tx), basis(ty));
    let mut out = (0.0, 0.0);
    for a in 0..2usize {
        for b in 0..2usize {
            let (i, j) = (ix + a as i64, iy + b as i64);
            let (p, du, dv, w) = (mesh_point(s, m, i, j), tu(i, j), tv(i, j), tw(i, j));
            let (wp, wu, wv, ww) = (vx[a] * vy[b], dx[a] * vy[b], vx[a] * dy[b], dx[a] * dy[b]);
            out.0 += p.0 * wp + du.0 * wu + dv.0 * wv + w.0 * ww;
            out.1 += p.1 * wp + du.1 * wu + dv.1 * wv + w.1 * ww;
        }
    }
    out
}

/// Smooth mesh offset at canvas point (u,v): Catmull-Rom, or the stored Bezier handles.
pub fn mesh_offset(s: &Look, m: &[f64], u: f64, v: f64) -> (f64, f64) {
    if let Some(t) = s.tangents() { return hermite_offset(s, m, t, u, v); }
    let (cols, rows) = (s.mesh_cols as i64, s.mesh_rows as i64);
    if m.iter().all(|x| *x == 0.0) { return (0.0, 0.0); }
    let (fx, fy) = (u * cols as f64, v * rows as f64);
    let ix = (fx.floor() as i64).clamp(0, cols - 1);
    let iy = (fy.floor() as i64).clamp(0, rows - 1);
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let node = |i: i64, j: i64, k: usize| {
        let (ci, cj) = (i.clamp(0, cols), j.clamp(0, rows));
        m[((cj * (cols + 1) + ci) * 2) as usize + k]
    };
    let mut out = [0.0; 2];
    for (k, o) in out.iter_mut().enumerate() {
        let mut col = [0.0; 4];
        for (r, c) in col.iter_mut().enumerate() {
            let j = iy - 1 + r as i64;
            *c = catmull(node(ix - 1, j, k), node(ix, j, k), node(ix + 1, j, k), node(ix + 2, j, k), tx);
        }
        *o = catmull(col[0], col[1], col[2], col[3], ty);
    }
    (out[0], out[1])
}

/// Fit / Fill / Centre of one layer (Mac #386, LayerFit.swift).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaceAction { Fit, Fill, Centre }

/// The box (width, height, middle; fractions of the Screen) around where the four corners land.
pub fn placed_box(s: &Look, view: f64, video: f64) -> Option<(f64, f64, (f64, f64))> {
    let q = corners(s, view, video);
    let p = Place::new(s, &q, view);
    let pts: Vec<(f64, f64)> = (0..4).map(|k| p.map((q[k * 2], q[k * 2 + 1]))).collect();
    let (x0, x1) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, c| (a.0.min(c.0), a.1.max(c.0)));
    let (y0, y1) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, c| (a.0.min(c.1), a.1.max(c.1)));
    (x1.is_finite() && y1.is_finite()).then(|| (x1 - x0, y1 - y0, ((x0 + x1) / 2.0, (y0 + y1) / 2.0)))
}

/// Fit: the largest size that fits inside the Screen; Fill: the smallest that covers it (nothing is cut); Centre: the
/// middle on the Screen's middle, size as it is. Fit and Fill also centre. Corners, mesh and rotation are kept (Mac #386).
pub fn fitted(s: &Look, a: PlaceAction, view: f64, video: f64) -> Look {
    let mut t = s.clone();
    (t.pos_x, t.pos_y) = (0.0, 0.0);
    if a != PlaceAction::Centre {
        let mut u = t.clone();
        u.scale = 1.0;
        let Some((w, h, _)) = placed_box(&u, view, video).filter(|b| b.0 > 1e-9 && b.1 > 1e-9) else { return s.clone() };
        let f = if a == PlaceAction::Fit { (1.0 / w).min(1.0 / h) } else { (1.0 / w).max(1.0 / h) };
        t.scale = f.max(0.01);
    }
    let Some((_, _, mid)) = placed_box(&t, view, video) else { return s.clone() };
    (t.pos_x, t.pos_y) = (0.5 - mid.0, 0.5 - mid.1);
    t
}

/// Flip left-right or top-bottom by swapping the corners (BL, BR, TR, TL); again = back (Mac #387).
pub fn flipped(s: &Look, horizontal: bool, view: f64, video: f64) -> [f64; 8] {
    let q = corners(s, view, video);
    let order = if horizontal { [1, 0, 3, 2] } else { [3, 2, 1, 0] };
    let mut out = [0.0; 8];
    for (k, i) in order.into_iter().enumerate() { (out[k * 2], out[k * 2 + 1]) = (q[i * 2], q[i * 2 + 1]); }
    out
}

/// Position, scale and rotation of the whole layer (turns about the pivot, else the middle of the four corners;
/// position is a fraction of the Screen's width / height).
pub struct Place { c: (f64, f64), pos: (f64, f64), a: f64, cs: f64, sn: f64, sc: f64 }

impl Place {
    pub fn new(s: &Look, q: &[f64; 8], view: f64) -> Self {
        let th = s.rotation * std::f64::consts::PI / 180.0;
        Place {
            // The pivot (Mac #392): a place in the picture, mapped by the corner pin; absent = the middle of the corners.
            c: match s.pivot {
                Some((u, v)) => Homography::new(q).map(u, v),
                None => ((q[0] + q[2] + q[4] + q[6]) / 4.0, (q[1] + q[3] + q[5] + q[7]) / 4.0),
            },
            pos: (s.pos_x, s.pos_y),
            a: if view > 0.0 { view } else { 16.0 / 9.0 },
            cs: th.cos(), sn: th.sin(), sc: s.scale.max(0.01),
        }
    }
    /// The scale and rotation of a step on the Screen.
    pub fn turn(&self, d: (f64, f64)) -> (f64, f64) {
        let (x, y) = (d.0 * self.a, d.1);
        ((x * self.cs - y * self.sn) * self.sc / self.a, (x * self.sn + y * self.cs) * self.sc)
    }
    /// The inverse of scale and rotation, for a step on the Screen.
    pub fn unturn(&self, d: (f64, f64)) -> (f64, f64) {
        let (x, y) = (d.0 * self.a / self.sc, d.1 / self.sc);
        ((x * self.cs + y * self.sn) / self.a, -x * self.sn + y * self.cs)
    }
    /// The other way: a point of the Screen back to before the move, turn and scale.
    pub fn unmap(&self, p: (f64, f64)) -> (f64, f64) {
        let d = self.unturn((p.0 - self.pos.0 - self.c.0, p.1 - self.pos.1 - self.c.1));
        (self.c.0 + d.0, self.c.1 + d.1)
    }
    pub fn map(&self, p: (f64, f64)) -> (f64, f64) {
        let (x, y) = ((p.0 - self.c.0) * self.a, p.1 - self.c.1);
        let tx = (x * self.cs - y * self.sn) * self.sc / self.a;
        let ty = (x * self.sn + y * self.cs) * self.sc;
        (self.c.0 + tx + self.pos.0, self.c.1 + ty + self.pos.1)
    }
}

/// Newton's method on a map of the plane: the x with f(x) = target, from `start` (a numeric
/// Jacobian; steps limited so a fold cannot throw it far).
fn solve(f: impl Fn((f64, f64)) -> (f64, f64), target: (f64, f64), start: (f64, f64)) -> (f64, f64) {
    let mut x = start;
    for _ in 0..40 {
        let y = f(x);
        let r = (target.0 - y.0, target.1 - y.1);
        if r.0.abs() + r.1.abs() < 1e-10 { break; }
        let e = 1e-6;
        let (fx, fy) = (f((x.0 + e, x.1)), f((x.0, x.1 + e)));
        let (a, b, c, d) = ((fx.0 - y.0) / e, (fy.0 - y.0) / e, (fx.1 - y.1) / e, (fy.1 - y.1) / e);
        let det = a * d - b * c;
        if det.abs() < 1e-14 { break; }
        let (mut dx, mut dy) = ((d * r.0 - b * r.1) / det, (-c * r.0 + a * r.1) / det);
        let len = dx.hypot(dy);
        if len > 0.25 { (dx, dy) = (dx * 0.25 / len, dy * 0.25 / len); }
        x = (x.0 + dx, x.1 + dy);
    }
    x
}

/// The mesh position whose place in the picture is `c` (the inverse of `canvas`).
pub fn mesh_param(s: &Look, c: (f64, f64)) -> (f64, f64) {
    if s.fit_nodes().is_none() { return c; }
    solve(|q| canvas(s, q.0.clamp(0.0, 1.0), q.1.clamp(0.0, 1.0)), c, c)
}

/// Where a place of the picture (u, v as fractions, v up) shows on the Screen: through the corner
/// pin, the mesh and the layer's place (the same as `vertices`), for drawing a Cut's paths there.
pub fn picture_to_screen(s: &Look, view: f64, video: f64, c: (f64, f64)) -> (f64, f64) {
    let q = corners(s, view, video);
    let (h, p, m) = (Homography::new(&q), Place::new(s, &q, view), s.mesh_offsets());
    let uv = mesh_param(s, c);
    let o = h.map(c.0, c.1);
    let d = mesh_offset(s, &m, uv.0, uv.1);
    p.map((o.0 + d.0, o.1 + d.1))
}

/// The place of the picture shown at `at` on the Screen (the inverse of `picture_to_screen`, by
/// Newton's method from `near`, a place close to it: the point being dragged), Mac #167.
pub fn screen_to_picture(s: &Look, view: f64, video: f64, at: (f64, f64), near: (f64, f64)) -> (f64, f64) {
    solve(|c| picture_to_screen(s, view, video, c), at, near)
}

/// Grid vertices (output x,y + source u,v) for one layer's look, (N+1)² of them, row by row.
pub fn vertices(s: &Look, view: f64, video: f64) -> Vec<[f32; 4]> {
    let q = corners(s, view, video);
    let h = Homography::new(&q);
    let p = Place::new(s, &q, view);
    let m = s.mesh_offsets();
    let mut out = Vec::with_capacity((N + 1) * (N + 1));
    for j in 0..=N {
        for i in 0..=N {
            let (u, v) = (i as f64 / N as f64, j as f64 / N as f64);
            let c = canvas(s, u, v);   // the picture's own (u, v): the same, or following a Cut's shape
            let o = h.map(c.0, c.1);
            let d = mesh_offset(s, &m, u, v);
            let o = p.map((o.0 + d.0, o.1 + d.1));
            out.push([o.0 as f32, o.1 as f32, c.0 as f32, c.1 as f32]);
        }
    }
    out
}

/// Triangle indices for the grid, as GPU.indexBuffer.
pub fn indices() -> Vec<u32> {
    let mut idx = Vec::with_capacity(N * N * 6);
    for j in 0..N {
        for i in 0..N {
            let a = (j * (N + 1) + i) as u32;
            let (b, c) = (a + 1, a + (N + 1) as u32);
            let d = c + 1;
            idx.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_place_of_the_picture_goes_to_the_screen_and_back() {
        let mut s = Look::default();
        s.rotation = 20.0;
        s.scale = 0.8;
        s.pos_x = 0.05;
        s.corners = Some([0.1, 0.1, 0.9, 0.15, 0.85, 0.9, 0.12, 0.8]);
        s.mesh_cols = 2;
        s.mesh_rows = 2;
        s.mesh = vec![0.0; 18];
        s.mesh[8] = 0.05;   // the middle point pushed right
        s.mesh[9] = -0.03;
        for c in [(0.5, 0.5), (0.2, 0.7), (0.9, 0.1), (0.33, 0.41)] {
            let at = picture_to_screen(&s, 16.0 / 9.0, 16.0 / 9.0, c);
            let back = screen_to_picture(&s, 16.0 / 9.0, 16.0 / 9.0, at, (c.0 + 0.08, c.1 - 0.06));
            assert!((back.0 - c.0).abs() < 1e-6 && (back.1 - c.1).abs() < 1e-6, "{c:?} {back:?}");
        }
        // with nothing set the picture fills the Screen as `vertices` draws it
        let plain = Look::default();
        let v = vertices(&plain, 16.0 / 9.0, 16.0 / 9.0);
        let k = (N / 2) * (N + 1) + N / 4;
        let (x, y) = picture_to_screen(&plain, 16.0 / 9.0, 16.0 / 9.0, (v[k][2] as f64, v[k][3] as f64));
        assert!((x - v[k][0] as f64).abs() < 1e-5 && (y - v[k][1] as f64).abs() < 1e-5);
    }
    #[test]
    fn a_shape_following_lattice_moves_the_pictures_points() {
        let mut s = Look::default();
        assert_eq!(canvas(&s, 0.3, 0.7), (0.3, 0.7));
        s.mesh_fit_on = true;
        // the regular lattice squeezed into the left half of the picture
        let (c, r) = (s.mesh_cols, s.mesh_rows);
        s.mesh_fit = (0..=r).flat_map(|j| (0..=c).flat_map(move |i| [i as f64 / c as f64 * 0.5, j as f64 / r as f64])).collect();
        let p = canvas(&s, 1.0, 1.0);
        assert!((p.0 - 0.5).abs() < 1e-9 && (p.1 - 1.0).abs() < 1e-9);
        let q = canvas(&s, 0.5, 0.5);
        assert!((q.0 - 0.25).abs() < 1e-9 && (q.1 - 0.5).abs() < 1e-9);
        assert_eq!(node_base(&s, c as i64, 0), (0.5, 0.0));
        // the grid's corner vertex carries the picture point, not (1, 1)
        let v = vertices(&s, 16.0 / 9.0, 16.0 / 9.0);
        assert_eq!(v[(N + 1) * (N + 1) - 1][2..], [0.5, 1.0]);
        // a stored lattice that does not fit the mesh is ignored
        s.mesh_fit.pop();
        assert_eq!(canvas(&s, 0.3, 0.7), (0.3, 0.7));
    }
    #[test]
    fn fit_and_identity() {
        // 16:9 movie on a 16:9 Screen fills it; corners of the grid are the Screen's corners.
        let v = vertices(&Look::default(), 16.0 / 9.0, 16.0 / 9.0);
        assert_eq!(v[0], [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(v[(N + 1) * (N + 1) - 1], [1.0, 1.0, 1.0, 1.0]);
        // square movie: pillarbox
        let q = fit_corners(16.0 / 9.0, 1.0);
        assert!((q[0] - (1.0 - 9.0 / 16.0) / 2.0).abs() < 1e-12);
    }
    /// With the automatic handles the Bezier surface is the Catmull-Rom one (so entering Bezier mode changes nothing).
    #[test]
    fn automatic_handles_give_the_catmull_rom_surface() {
        let mut s = Look::default();
        s.mesh = (0..50).map(|i| ((i * 7 % 11) as f64 - 5.0) * 0.004).collect();
        let m = s.mesh_offsets();
        let mut b = s.clone();
        b.mesh_tan = auto_tangent_array(&s, &m);
        assert!(b.tangents().is_some());
        for i in 0..=10 {
            for j in 0..=10 {
                let (u, v) = (i as f64 / 10.0, j as f64 / 10.0);
                let (p, q) = (mesh_offset(&s, &m, u, v), mesh_offset(&b, &m, u, v));
                assert!((p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9, "{u} {v}: {p:?} {q:?}");
            }
        }
    }
    #[test]
    fn homography_hits_corners() {
        let q = [0.1, 0.2, 0.9, 0.1, 0.8, 0.9, 0.2, 0.7];
        let h = Homography::new(&q);
        for (k, (u, v)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].iter().enumerate() {
            let p = h.map(*u, *v);
            assert!((p.0 - q[k * 2]).abs() < 1e-9 && (p.1 - q[k * 2 + 1]).abs() < 1e-9);
        }
    }
    #[test]
    fn fit_fill_centre_and_flip() {
        // Mac #386 #387: a 2:1 movie on a 16:9 Screen. Fit: as wide as the Screen; Fill: as tall; both centred.
        let (view, video) = (16.0 / 9.0, 2.0);
        let mut s = Look::default();
        s.pos_x = 0.2; s.scale = 0.3;
        let fit = fitted(&s, PlaceAction::Fit, view, video);
        let (w, h, m) = placed_box(&fit, view, video).unwrap();
        assert!((w - 1.0).abs() < 1e-9 && h < 1.0 && (m.0 - 0.5).abs() < 1e-9 && (m.1 - 0.5).abs() < 1e-9, "{w} {h} {m:?}");
        let fill = fitted(&s, PlaceAction::Fill, view, video);
        let (w, h, _) = placed_box(&fill, view, video).unwrap();
        assert!((h - 1.0).abs() < 1e-9 && w > 1.0, "{w} {h}");
        let c = fitted(&s, PlaceAction::Centre, view, video);
        assert!((c.scale - 0.3).abs() < 1e-12 && (placed_box(&c, view, video).unwrap().2 .0 - 0.5).abs() < 1e-9);
        let f = flipped(&s, true, view, video);
        let q = corners(&s, view, video);
        assert_eq!((f[0], f[2]), (q[2], q[0]));
        let mut t = s.clone();
        t.corners = Some(f);
        assert_eq!(flipped(&t, true, view, video), q, "again = back");
    }
    #[test]
    fn the_picture_place_goes_both_ways_and_a_moved_pivot_keeps_the_picture() {
        // Mac PivotTests: moving the pivot leaves every corner where it was; picture_uv undoes screen_of.
        let mut s = Look::default();
        s.corners = Some([0.1, 0.2, 0.9, 0.1, 0.8, 0.9, 0.2, 0.7]);
        s.rotation = 30.0; s.scale = 0.7; s.pos_x = 0.05;
        let (view, video) = (16.0 / 9.0, 16.0 / 9.0);
        for uv in [(0.0, 0.0), (0.3, 0.8), (1.0, 1.0)] {
            let at = screen_of(&s, view, video, uv);
            let back = picture_uv(&s, view, video, at).unwrap();
            assert!((back.0 - uv.0).abs() < 1e-9 && (back.1 - uv.1).abs() < 1e-9, "{uv:?} {back:?}");
        }
        let t = with_pivot(&s, Some((0.2, 0.3)), view, video);
        assert_eq!(t.pivot, Some((0.2, 0.3)));
        for uv in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let (a, b) = (screen_of(&s, view, video, uv), screen_of(&t, view, video, uv));
            assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9, "{a:?} {b:?}");
        }
        let p = pivot_on_screen(&t, view, video);
        let want = screen_of(&t, view, video, (0.2, 0.3));
        assert!((p.0 - want.0).abs() < 1e-9 && (p.1 - want.1).abs() < 1e-9);
        let back = with_pivot(&t, None, view, video);
        assert!(back.pivot.is_none() && (back.pos_x - s.pos_x).abs() < 1e-9 && (back.pos_y - s.pos_y).abs() < 1e-9);
    }
    #[test]
    fn a_pivot_on_a_corner_keeps_that_corner_still() {
        // Mac #392: turning about a pivot at the bottom-left of the picture leaves that corner where it is.
        let mut s = Look::default();
        s.rotation = 90.0; s.scale = 0.5; s.pivot = Some((0.0, 0.0));
        let v = vertices(&s, 1.0, 1.0);
        assert!(v[0][0].abs() < 1e-5 && v[0][1].abs() < 1e-5, "{:?}", v[0]);
        // no pivot = the middle, as before
        s.pivot = None;
        let w = vertices(&s, 1.0, 1.0);
        assert!((w[0][0] - 0.75).abs() < 1e-5 && (w[0][1] - 0.25).abs() < 1e-5, "{:?}", w[0]);
    }
    #[test]
    fn place_moves_and_turns() {
        let mut s = Look::default();
        s.pos_x = 0.1; s.rotation = 90.0;
        let v = vertices(&s, 1.0, 1.0);
        // bottom-left corner of a full square layer turned 90° CCW about the middle lands bottom-right, then moves 0.1.
        let p = v[0];
        assert!((p[0] - 1.1).abs() < 1e-5 && (p[1] - 0.0).abs() < 1e-5, "{p:?}");
    }
}
