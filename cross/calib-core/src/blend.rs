use crate::graycode::Decoded;

/// Edge blend widths as a fraction of the projector frame: left, right, top, bottom (as in stage-core's `Screen.blend`).
pub type Blend = [f64; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct BlendFit {
    pub a: Blend,
    pub b: Blend,
    /// Camera pixels seen by both projectors.
    pub overlap_pixels: usize,
}

fn pct(v: &mut Vec<f64>, q: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// The blend of one projector from the projector pixels that are also seen by the other.
fn one(coords: &[(u32, u32)], w: u32, h: u32) -> Result<Blend, String> {
    let mut xs: Vec<f64> = coords.iter().map(|c| c.0 as f64 + 0.5).collect();
    let mut ys: Vec<f64> = coords.iter().map(|c| c.1 as f64 + 0.5).collect();
    let (x0, x1) = (pct(&mut xs.clone(), 0.02), pct(&mut xs, 0.98));
    let (y0, y1) = (pct(&mut ys.clone(), 0.02), pct(&mut ys, 0.98));
    let (fw, fh) = (w as f64, h as f64);
    let (spanx, spany) = ((x1 - x0) / fw, (y1 - y0) / fh);
    let mut out = [0.0; 4];
    if spany > 0.7 && spanx <= 0.7 {
        // overlap is a vertical band: a left or right blend
        if (x0 + x1) / 2.0 < fw / 2.0 { out[0] = x1 / fw } else { out[1] = (fw - x0) / fw }
    } else if spanx > 0.7 && spany <= 0.7 {
        if (y0 + y1) / 2.0 < fh / 2.0 { out[2] = y1 / fh } else { out[3] = (fh - y0) / fh }
    } else {
        return Err("overlap is not a band along one edge (corner or whole frame): not decided".into());
    }
    Ok(out)
}

/// Edge blend widths for two projectors seen by one camera. `a` and `b` are the decoded Gray code results of the
/// two projectors (same camera size); `a_size` / `b_size` are the projector resolutions.
/// The overlap is the set of camera pixels both projectors light. `Err` when there is too little overlap
/// (fewer than `min_pixels`) or it is not a band along one edge.
pub fn fit_blend(a: &Decoded, a_size: (u32, u32), b: &Decoded, b_size: (u32, u32), min_pixels: usize) -> Result<BlendFit, String> {
    if a.cam_w != b.cam_w || a.cam_h != b.cam_h || a.proj.len() != b.proj.len() { return Err("camera sizes differ".into()); }
    let (mut ca, mut cb) = (Vec::new(), Vec::new());
    for (pa, pb) in a.proj.iter().zip(b.proj.iter()) {
        if let (Some(x), Some(y)) = (pa, pb) { ca.push(*x); cb.push(*y); }
    }
    if ca.len() < min_pixels.max(1) { return Err(format!("overlap too small: {} pixels", ca.len())); }
    Ok(BlendFit { a: one(&ca, a_size.0, a_size.1)?, b: one(&cb, b_size.0, b_size.1)?, overlap_pixels: ca.len() })
}
