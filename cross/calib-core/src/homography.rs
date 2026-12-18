/// 3x3 projective map, row-major, normalized so that h[2][2] = 1 where possible.
pub type Homography = [[f64; 3]; 3];

pub fn apply(h: &Homography, x: f64, y: f64) -> Option<(f64, f64)> {
    let w = h[2][0] * x + h[2][1] * y + h[2][2];
    if w.abs() < 1e-12 { return None; }
    Some(((h[0][0] * x + h[0][1] * y + h[0][2]) / w, (h[1][0] * x + h[1][1] * y + h[1][2]) / w))
}

fn normalize(p: &[(f64, f64)]) -> ([[f64; 3]; 3], Vec<(f64, f64)>) {
    let n = p.len() as f64;
    let (cx, cy) = (p.iter().map(|q| q.0).sum::<f64>() / n, p.iter().map(|q| q.1).sum::<f64>() / n);
    let d = p.iter().map(|q| ((q.0 - cx).powi(2) + (q.1 - cy).powi(2)).sqrt()).sum::<f64>() / n;
    let s = if d > 1e-12 { 2f64.sqrt() / d } else { 1.0 };
    let t = [[s, 0.0, -s * cx], [0.0, s, -s * cy], [0.0, 0.0, 1.0]];
    (t, p.iter().map(|q| (s * (q.0 - cx), s * (q.1 - cy))).collect())
}

fn mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 { for j in 0..3 { for k in 0..3 { o[i][j] += a[i][k] * b[k][j]; } } }
    o
}

fn inverse(m: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-14 { return None; }
    let c = |r1: usize, c1: usize, r2: usize, c2: usize| m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1];
    Some([
        [c(1, 1, 2, 2) / det, -c(0, 1, 2, 2) / det, c(0, 1, 1, 2) / det],
        [-c(1, 0, 2, 2) / det, c(0, 0, 2, 2) / det, -c(0, 0, 1, 2) / det],
        [c(1, 0, 2, 1) / det, -c(0, 0, 2, 1) / det, c(0, 0, 1, 1) / det],
    ])
}

fn solve8(mut a: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for c in 0..8 {
        let p = (c..8).max_by(|&i, &j| a[i][c].abs().partial_cmp(&a[j][c].abs()).unwrap())?;
        if a[p][c].abs() < 1e-12 { return None; }
        a.swap(c, p);
        for r in 0..8 {
            if r != c {
                let f = a[r][c] / a[c][c];
                for k in c..9 { a[r][k] -= f * a[c][k]; }
            }
        }
    }
    let mut x = [0.0; 8];
    for i in 0..8 { x[i] = a[i][8] / a[i][i]; }
    Some(x)
}

/// Least-squares homography `dst ~ H src` from at least 4 correspondences (normalized DLT, h33 = 1).
/// `None` when the points are degenerate (e.g. collinear) or contain NaN / inf.
pub fn fit_homography(src: &[(f64, f64)], dst: &[(f64, f64)]) -> Option<Homography> {
    if src.len() != dst.len() || src.len() < 4 { return None; }
    if src.iter().chain(dst.iter()).any(|p| !p.0.is_finite() || !p.1.is_finite()) { return None; }
    let (ts, s) = normalize(src);
    let (td, d) = normalize(dst);
    let mut ata = [[0.0f64; 9]; 8];
    for (p, q) in s.iter().zip(d.iter()) {
        let (x, y, u, v) = (p.0, p.1, q.0, q.1);
        let rows = [[x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u], [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v]];
        for r in rows {
            for i in 0..8 { for j in 0..8 { ata[i][j] += r[i] * r[j]; } ata[i][8] += r[i] * r[8]; }
        }
    }
    let h = solve8(ata)?;
    let hn = [[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], 1.0]];
    let out = mul(&mul(&inverse(&td)?, &hn), &ts);
    let k = out[2][2];
    if k.abs() < 1e-12 { return None; }
    let mut o = out;
    for r in o.iter_mut() { for c in r.iter_mut() { *c /= k; } }
    if o.iter().flatten().any(|v| !v.is_finite()) { return None; }
    Some(o)
}

fn lcg(s: &mut u64) -> u64 { *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); *s >> 33 }

/// RANSAC around [`fit_homography`]. Deterministic (`seed`). `None` unless more than 4 (and at least `min_inliers`) points agree. Returns the refit on all inliers and the inlier flags.
pub fn fit_homography_ransac(src: &[(f64, f64)], dst: &[(f64, f64)], thresh: f64, iters: usize, seed: u64, min_inliers: usize) -> Option<(Homography, Vec<bool>)> {
    let n = src.len();
    if n != dst.len() || n < 4 { return None; }
    let mut s = seed ^ 0x9E3779B97F4A7C15;
    let mut best: Option<(usize, Vec<bool>)> = None;
    let score = |h: &Homography| -> Vec<bool> {
        src.iter().zip(dst.iter()).map(|(p, q)| apply(h, p.0, p.1).map_or(false, |(x, y)| ((x - q.0).powi(2) + (y - q.1).powi(2)).sqrt() <= thresh)).collect()
    };
    for _ in 0..iters {
        let mut idx = [0usize; 4];
        let mut k = 0;
        while k < 4 {
            let c = (lcg(&mut s) % n as u64) as usize;
            if !idx[..k].contains(&c) { idx[k] = c; k += 1; }
        }
        let (a, b): (Vec<_>, Vec<_>) = idx.iter().map(|&i| (src[i], dst[i])).unzip();
        let Some(h) = fit_homography(&a, &b) else { continue };
        let inl = score(&h);
        let c = inl.iter().filter(|x| **x).count();
        if best.as_ref().map_or(true, |(bc, _)| c > *bc) { best = Some((c, inl)); }
    }
    let (c, inl) = best?;
    if c < min_inliers.max(5) { return None; }
    let (a, b): (Vec<_>, Vec<_>) = inl.iter().enumerate().filter(|(_, f)| **f).map(|(i, _)| (src[i], dst[i])).unzip();
    let h = fit_homography(&a, &b)?;
    let inl = score(&h);
    Some((h, inl))
}
