use crate::graycode::Decoded;
use crate::homography::{apply, Homography};

/// Camera position of every mesh node of a projector frame, measured from dense correspondences.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshFit {
    pub cols: usize,
    pub rows: usize,
    /// `(cols+1) * (rows+1)` nodes, row by row; camera pixel position, `None` where the data was too thin.
    pub nodes: Vec<Option<(f64, f64)>>,
    /// Projector pixel position of each node (for reference).
    pub node_proj: Vec<(f64, f64)>,
}

impl MeshFit {
    /// Offsets of the measured nodes from where the homography `h` (projector -> camera) puts them.
    pub fn offsets(&self, h: &Homography) -> Vec<Option<(f64, f64)>> {
        self.nodes.iter().zip(self.node_proj.iter()).map(|(n, p)| {
            let (x, y) = (*n)?;
            let (hx, hy) = apply(h, p.0, p.1)?;
            Some((x - hx, y - hy))
        }).collect()
    }

    /// Largest node offset length (camera pixels) among measured nodes.
    pub fn max_offset(&self, h: &Homography) -> f64 {
        self.offsets(h).into_iter().flatten().map(|o| (o.0 * o.0 + o.1 * o.1).sqrt()).fold(0.0, f64::max)
    }
}

fn solve3(a: [[f64; 4]; 3]) -> Option<[f64; 3]> {
    let mut a = a;
    for c in 0..3 {
        let p = (c..3).max_by(|&i, &j| a[i][c].abs().partial_cmp(&a[j][c].abs()).unwrap())?;
        if a[p][c].abs() < 1e-9 { return None; }
        a.swap(c, p);
        for r in 0..3 {
            if r != c {
                let f = a[r][c] / a[c][c];
                for k in c..4 { a[r][k] -= f * a[c][k]; }
            }
        }
    }
    Some([a[0][3] / a[0][0], a[1][3] / a[1][1], a[2][3] / a[2][2]])
}

/// Measures the camera position of each node of a `cols` x `rows` mesh over a projector of `proj_w` x `proj_h`.
/// Around each node, the projector pixels seen by the camera are fitted with a local affine map (weighted least
/// squares, triangular kernel); the node's value is the fit at the node. The radius starts at the cell size and
/// doubles (up to 3 times) when fewer than `min_pixels` projector pixels are found.
pub fn fit_mesh(d: &Decoded, proj_w: u32, proj_h: u32, cols: usize, rows: usize, min_pixels: usize) -> Result<MeshFit, String> {
    if cols < 1 || rows < 1 || proj_w < 2 || proj_h < 2 { return Err("bad mesh or projector size".into()); }
    if d.proj.len() != (d.cam_w * d.cam_h) as usize { return Err("decoded size mismatch".into()); }
    let (pw, ph) = (proj_w as usize, proj_h as usize);
    // mean camera position per projector pixel
    let mut sum = vec![(0.0f64, 0.0f64, 0u32); pw * ph];
    for (i, p) in d.proj.iter().enumerate() {
        if let Some((x, y)) = *p {
            if (x as usize) < pw && (y as usize) < ph {
                let s = &mut sum[y as usize * pw + x as usize];
                s.0 += (i as u32 % d.cam_w) as f64 + 0.5;
                s.1 += (i as u32 / d.cam_w) as f64 + 0.5;
                s.2 += 1;
            }
        }
    }
    let mut nodes = Vec::new();
    let mut node_proj = Vec::new();
    for j in 0..=rows {
        for i in 0..=cols {
            let (nx, ny) = (proj_w as f64 * i as f64 / cols as f64, proj_h as f64 * j as f64 / rows as f64);
            node_proj.push((nx, ny));
            let base = (proj_w as f64 / cols as f64).max(proj_h as f64 / rows as f64);
            let mut result = None;
            let mut r = base;
            for _ in 0..4 {
                let (x0, x1) = (((nx - r).floor().max(0.0)) as usize, ((nx + r).ceil() as usize).min(pw - 1));
                let (y0, y1) = (((ny - r).floor().max(0.0)) as usize, ((ny + r).ceil() as usize).min(ph - 1));
                // normal equations for cam = a*dx + b*dy + c
                let mut m = [[0.0f64; 3]; 3];
                let (mut bx, mut by) = ([0.0f64; 3], [0.0f64; 3]);
                let mut count = 0usize;
                let (mut wsum, mut cdx, mut cdy) = (0.0f64, 0.0f64, 0.0f64);
                let mut quad = [false; 4]; // (dx<0|dx>=0) x (dy<0|dy>=0): data on every side the projector has
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let s = sum[y * pw + x];
                        if s.2 == 0 { continue; }
                        let (dx, dy) = (x as f64 + 0.5 - nx, y as f64 + 0.5 - ny);
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist > r { continue; }
                        let w = 1.0 - dist / r;
                        let (cx, cy) = (s.0 / s.2 as f64, s.1 / s.2 as f64);
                        let v = [dx, dy, 1.0];
                        for a in 0..3 { for b in 0..3 { m[a][b] += w * v[a] * v[b]; } bx[a] += w * v[a] * cx; by[a] += w * v[a] * cy; }
                        count += 1;
                        wsum += w; cdx += w * dx; cdy += w * dy;
                        quad[(dx >= 0.0) as usize * 2 + (dy >= 0.0) as usize] = true;
                    }
                }
                let (l, rt, t, b) = (nx > 0.5, nx < proj_w as f64 - 0.5, ny > 0.5, ny < proj_h as f64 - 0.5);
                let surrounded = [(false, false, l, t), (false, true, l, b), (true, false, rt, t), (true, true, rt, b)]
                    .iter().enumerate().all(|(k, &(_, _, sx, sy))| !(sx && sy) || quad[k]);
                // the data must be centred on the node, else the node would be extrapolated from one side
                let centred = wsum > 0.0 && (!(l && rt) || (cdx / wsum).abs() <= 0.3 * r) && (!(t && b) || (cdy / wsum).abs() <= 0.3 * r);
                if count >= min_pixels.max(3) && surrounded && centred {
                    let sx = solve3([[m[0][0], m[0][1], m[0][2], bx[0]], [m[1][0], m[1][1], m[1][2], bx[1]], [m[2][0], m[2][1], m[2][2], bx[2]]]);
                    let sy = solve3([[m[0][0], m[0][1], m[0][2], by[0]], [m[1][0], m[1][1], m[1][2], by[1]], [m[2][0], m[2][1], m[2][2], by[2]]]);
                    if let (Some(x), Some(y)) = (sx, sy) {
                        // a node whose position falls outside the camera image was extrapolated: drop it
                        if x[2] >= 0.0 && x[2] <= d.cam_w as f64 && y[2] >= 0.0 && y[2] <= d.cam_h as f64 { result = Some((x[2], y[2])); }
                        break;
                    }
                }
                r *= 2.0;
            }
            nodes.push(result);
        }
    }
    Ok(MeshFit { cols, rows, nodes, node_proj })
}
