//! Dragging the crop frame on the preview (Mac #391, CropEdit.swift): the handle dragged and the picture place (u, v; v up)
//! it is dragged to give new crop sides. Handles: 0 bottom-left, 1 bottom-right, 2 top-right, 3 top-left, 4 bottom,
//! 5 right, 6 top, 7 left.

/// The crop's range (as Properties' numbers); never less than MIN_SIDE of the picture is left.
pub const MAX_CROP: f64 = 0.5;
pub const MIN_SIDE: f64 = 0.02;

fn left(k: usize) -> bool { k == 0 || k == 3 || k == 7 }
fn right(k: usize) -> bool { k == 1 || k == 2 || k == 5 }
fn bottom(k: usize) -> bool { k == 0 || k == 1 || k == 4 }
fn top(k: usize) -> bool { k == 2 || k == 3 || k == 6 }

/// The crop sides (left, right, top, bottom) as fractions of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sides { pub l: f64, pub r: f64, pub t: f64, pub b: f64 }

/// The picture place of each handle for the crop.
pub fn handles(s: Sides) -> [(f64, f64); 8] {
    let (l, r, b, t) = (s.l, 1.0 - s.r, s.b, 1.0 - s.t);
    let (mx, my) = ((l + r) / 2.0, (b + t) / 2.0);
    [(l, b), (r, b), (r, t), (l, t), (mx, b), (r, my), (mx, t), (l, my)]
}

/// `start`: the crop when the drag began; `uv`: where the pointer is on the picture now. `keep` (Shift, corners only): the
/// shown part keeps its shape (`video` = the picture's width / height); `centre` (Alt): the opposite side moves the other way.
pub fn apply(k: usize, uv: (f64, f64), s: Sides, keep: bool, centre: bool, video: f64) -> Sides {
    let (cx, cy) = ((s.l + 1.0 - s.r) / 2.0, (s.b + 1.0 - s.t) / 2.0);
    let (mut u0, mut u1, mut v0, mut v1) = (s.l, 1.0 - s.r, s.b, 1.0 - s.t);
    if left(k) { u0 = uv.0; if centre { u1 = 2.0 * cx - uv.0 } }
    if right(k) { u1 = uv.0; if centre { u0 = 2.0 * cx - uv.0 } }
    if bottom(k) { v0 = uv.1; if centre { v1 = 2.0 * cy - uv.1 } }
    if top(k) { v1 = uv.1; if centre { v0 = 2.0 * cy - uv.1 } }
    if keep && k < 4 && video > 0.0 {
        let (w0, h0) = ((1.0 - s.l - s.r) * video, 1.0 - s.t - s.b);
        if h0 > 1e-9 {
            let h = ((u1 - u0) * video / (w0 / h0)).max(MIN_SIDE);
            if centre { (v0, v1) = (cy - h / 2.0, cy + h / 2.0) } else if bottom(k) { v0 = v1 - h } else { v1 = v0 + h }
        }
    }
    let c = |x: f64| x.clamp(0.0, MAX_CROP);
    let mut t = Sides { l: c(u0), r: c(1.0 - u1), b: c(v0), t: c(1.0 - v1) };
    if 1.0 - t.l - t.r < MIN_SIDE { if left(k) { t.l = 1.0 - t.r - MIN_SIDE } else { t.r = 1.0 - t.l - MIN_SIDE } }
    if 1.0 - t.b - t.t < MIN_SIDE { if bottom(k) { t.b = 1.0 - t.t - MIN_SIDE } else { t.t = 1.0 - t.b - MIN_SIDE } }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    const NONE: Sides = Sides { l: 0.0, r: 0.0, t: 0.0, b: 0.0 };
    fn near(a: f64, b: f64) -> bool { (a - b).abs() < 1e-9 }

    /// Mac CropEditTests: a side follows the pointer, Alt moves the opposite one, Shift keeps the shape, limits hold.
    #[test]
    fn the_crop_frame_follows_its_handles() {
        let s = apply(7, (0.2, 0.5), NONE, false, false, 16.0 / 9.0);
        assert!(near(s.l, 0.2) && near(s.r, 0.0) && near(s.t, 0.0) && near(s.b, 0.0));
        let s = apply(5, (0.9, 0.5), NONE, false, true, 16.0 / 9.0);
        assert!(near(s.r, 0.1) && near(s.l, 0.1));
        let s = apply(2, (0.8, 0.9), NONE, true, false, 2.0);
        assert!(near(s.r, 0.2) && near(s.t, 0.2), "{s:?}");
        let s = apply(0, (0.9, 0.9), NONE, false, false, 1.0);
        assert!(near(s.l, 0.5) && near(s.b, 0.5), "{s:?}");
        let s = apply(1, (0.0, 0.5), Sides { l: 0.5, ..NONE }, false, false, 1.0);
        assert!(near(1.0 - s.l - s.r, MIN_SIDE) && near(s.l, 0.5), "{s:?}");
        let h = handles(Sides { l: 0.1, r: 0.2, t: 0.3, b: 0.4 })[5];
        assert!(near(h.0, 0.8) && near(h.1, 0.55), "{h:?}");
    }
}
