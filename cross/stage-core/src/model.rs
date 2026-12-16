use crate::homography::Homography;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct P2 {
    pub x: f64,
    pub y: f64,
}

impl P2 {
    pub const fn new(x: f64, y: f64) -> P2 { P2 { x, y } }
    pub const ZERO: P2 = P2 { x: 0.0, y: 0.0 };
    fn finite(&self) -> bool { self.x.is_finite() && self.y.is_finite() }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    NotFinite,
    BadMesh,
}

/// A surface on the Stage: four corners (TL, TR, BR, BL) plus an optional mesh of offsets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    pub corners: [P2; 4],
    pub mesh_cols: usize,
    pub mesh_rows: usize,
    /// `(cols+1)*(rows+1)` offsets from where the four corners put the nodes, row by row.
    pub mesh: Vec<P2>,
}

/// A projector: its frame covers the quad `corners` of the Stage (TL, TR, BR, BL of the frame).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    pub corners: [P2; 4],
    /// Edge blend widths (fraction of the output): left, right, top, bottom.
    pub blend: [f64; 4],
    pub gamma: f64,
}

fn catmull(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * p1) + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

impl Surface {
    pub fn quad(corners: [P2; 4]) -> Surface {
        Surface { corners, mesh_cols: 1, mesh_rows: 1, mesh: vec![P2::ZERO; 4] }
    }

    /// Checks finiteness and the mesh size.
    pub fn validate(&self) -> Result<(), Error> {
        if !self.corners.iter().chain(self.mesh.iter()).all(P2::finite) {
            return Err(Error::NotFinite);
        }
        if self.mesh_cols < 1 || self.mesh_rows < 1 || self.mesh.len() != (self.mesh_cols + 1) * (self.mesh_rows + 1) {
            return Err(Error::BadMesh);
        }
        Ok(())
    }

    pub fn homography(&self) -> Homography { Homography::new(&self.corners) }

    pub fn has_mesh(&self) -> bool { self.mesh_cols > 1 || self.mesh_rows > 1 }

    /// Where surface point (u, v) lands on the Stage.
    pub fn stage_point(&self, u: f64, v: f64) -> P2 {
        let p = self.homography().map(u, v);
        let o = self.mesh_offset(u, v);
        P2 { x: p.x + o.x, y: p.y + o.y }
    }

    /// Stage position of mesh node (i, j).
    pub fn node_position(&self, i: usize, j: usize) -> P2 {
        let k = j * (self.mesh_cols + 1) + i;
        let p = self.homography().map(i as f64 / self.mesh_cols as f64, j as f64 / self.mesh_rows as f64);
        P2 { x: p.x + self.mesh[k].x, y: p.y + self.mesh[k].y }
    }

    /// Smooth (Catmull-Rom) mesh offset at (u, v). Zero when the mesh is missing, mis-sized or all zero.
    pub fn mesh_offset(&self, u: f64, v: f64) -> P2 {
        let (cols, rows) = (self.mesh_cols, self.mesh_rows);
        if cols < 1 || rows < 1 || self.mesh.len() != (cols + 1) * (rows + 1) || self.mesh.iter().all(|p| p.x == 0.0 && p.y == 0.0) {
            return P2::ZERO;
        }
        let (fx, fy) = (u * cols as f64, v * rows as f64);
        let ix = (fx.floor().max(0.0) as usize).min(cols - 1);
        let iy = (fy.floor().max(0.0) as usize).min(rows - 1);
        let (tx, ty) = (fx - ix as f64, fy - iy as f64);
        let node = |i: i64, j: i64| -> P2 {
            let ii = i.clamp(0, cols as i64) as usize;
            let jj = j.clamp(0, rows as i64) as usize;
            self.mesh[jj * (cols + 1) + ii]
        };
        let mut out = [0.0f64; 2];
        for (k, slot) in out.iter_mut().enumerate() {
            let pick = |p: P2| if k == 0 { p.x } else { p.y };
            let mut col = [0.0f64; 4];
            for (r, c) in col.iter_mut().enumerate() {
                let j = iy as i64 - 1 + r as i64;
                let ix = ix as i64;
                *c = catmull(pick(node(ix - 1, j)), pick(node(ix, j)), pick(node(ix + 1, j)), pick(node(ix + 2, j)), tx);
            }
            *slot = catmull(col[0], col[1], col[2], col[3], ty);
        }
        P2 { x: out[0], y: out[1] }
    }

    /// The surface point (u, v) under Stage point `q`, mesh bend included (a few fixed-point steps).
    /// `None` for a degenerate quad. The result may lie outside 0..1 (the point is off the surface);
    /// use [`Surface::surface_point_inside`] to get `None` there.
    pub fn surface_point_at(&self, q: P2) -> Option<P2> {
        if !q.finite() { return None; }
        let h = self.homography();
        let mut uv = h.unmap(q.x, q.y)?;
        if self.has_mesh() {
            for _ in 0..12 {
                let o = self.mesh_offset(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0));
                let n = h.unmap(q.x - o.x, q.y - o.y)?;
                let done = ((n.x - uv.x).powi(2) + (n.y - uv.y).powi(2)).sqrt() < 1e-7;
                uv = n;
                if done { break; }
            }
        }
        Some(uv)
    }

    /// Like [`Surface::surface_point_at`], but `None` when the point is outside the surface.
    pub fn surface_point_inside(&self, q: P2) -> Option<P2> {
        let uv = self.surface_point_at(q)?;
        let eps = 1e-9;
        if uv.x >= -eps && uv.x <= 1.0 + eps && uv.y >= -eps && uv.y <= 1.0 + eps { Some(uv) } else { None }
    }
}

impl Screen {
    pub fn new(corners: [P2; 4]) -> Screen { Screen { corners, blend: [0.0; 4], gamma: 2.2 } }

    pub fn full() -> Screen {
        Screen::new([P2::new(0.0, 0.0), P2::new(1.0, 0.0), P2::new(1.0, 1.0), P2::new(0.0, 1.0)])
    }

    pub fn homography(&self) -> Homography { Homography::new(&self.corners) }

    /// Stage point -> this projector's frame (0..1). `None` for a degenerate quad.
    pub fn stage_to_frame(&self, q: P2) -> Option<P2> { self.homography().unmap(q.x, q.y) }

    /// Projector frame point -> Stage point.
    pub fn frame_to_stage(&self, f: P2) -> P2 { self.homography().map(f.x, f.y) }
}
