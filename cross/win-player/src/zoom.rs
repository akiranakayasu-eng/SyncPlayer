//! The preview's zoom and pan, like After Effects' Composition panel (OutputWindow.swift
//! `AspectBox` :16: `setZoom` :119, `focus` :137, `panBy` :150, the wheel :157), the bar under the
//! preview (ControlView.swift `PreviewBar` :1268) and picking a layer by pressing on the picture
//! (AppModel.swift `pickLayer` :1805).
use crate::show::Look;
use crate::warp::{self, Homography, Place};
use egui::{vec2, Pos2, Rect, Vec2};

pub const RANGE: (f32, f32) = (0.05, 4.0);
/// The picture is never made wider than this (points).
const MAX_SIDE: f32 = 6144.0;
/// A strip of the picture always stays inside the view, so it can't be dragged away.
const KEEP: f32 = 60.0;

/// None = fit; else 1.0 = 100 % (one pixel of the Screen's display is one pixel here).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Zoom { pub level: Option<f32>, pub pan: Vec2 }

/// What the geometry needs: the room, the picture's width over height, the Screen's own width in
/// pixels, and this window's pixels per point.
#[derive(Debug, Clone, Copy)]
pub struct Frame { pub room: Rect, pub aspect: f32, pub screen_px: f32, pub ppp: f32 }

impl Frame {
    fn fit_size(&self) -> Vec2 {
        // a 16 pt margin around the fitted picture, where a rectangle pick or an empty click can start (Mac, Akira 2026-12-07)
        let r = self.room.shrink(16.0).size();
        let (mut w, mut h) = (r.x, r.x / self.aspect);
        if h > r.y { (w, h) = (r.y * self.aspect, r.y); }
        vec2(w.max(1.0), h.max(1.0))
    }
    /// The zoom the fitted picture is at.
    pub fn fit_level(&self) -> f32 { self.fit_size().x * self.ppp / self.screen_px.max(1.0) }
    pub fn max_level(&self) -> f32 { RANGE.1.min(MAX_SIDE * self.ppp / self.screen_px.max(1.0)) }
    fn size(&self, level: Option<f32>) -> Vec2 {
        match level {
            None => self.fit_size(),
            Some(z) => { let w = self.screen_px * z.min(self.max_level()) / self.ppp; vec2(w, w / self.aspect) }
        }
    }
}

impl Zoom {
    pub fn current(&self, f: &Frame) -> f32 { self.level.unwrap_or_else(|| f.fit_level()) }

    /// Where the picture lies (keeps the pan within reach).
    pub fn picture(&mut self, f: &Frame) -> Rect {
        let size = f.size(self.level);
        if self.level.is_none() { self.pan = Vec2::ZERO; }
        let most = ((size + f.room.size()) / 2.0 - Vec2::splat(KEEP)).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-most, most);
        Rect::from_center_size(f.room.center() + self.pan, size)
    }

    /// A new level (None = fit), keeping the picture's point under `at` where it is.
    pub fn set(&mut self, level: Option<f32>, at: Option<Pos2>, f: &Frame) {
        let Some(z) = level else { *self = Zoom::default(); return };
        let z = z.clamp(RANGE.0, f.max_level());
        let k = z / self.current(f).max(0.0001);
        let mid = f.room.center();
        let c = at.unwrap_or(mid);
        let off = c - (mid + self.pan);
        self.pan = c - mid - off * k;
        self.level = Some(z);
    }

    /// The part `part` of the picture ([left, bottom, right, top], y up) fills `fill` of the view,
    /// centred, with the rest around it.
    pub fn focus(&mut self, part: [f32; 4], fill: f32, f: &Frame) {
        let (w, h) = (part[2] - part[0], part[3] - part[1]);
        if w <= 0.001 || h <= 0.001 { return; }
        let wide = fill * f.room.width() * f.ppp / (w * f.screen_px);
        let tall = fill * f.room.height() * f.ppp * f.aspect / (h * f.screen_px);
        let z = wide.min(tall).clamp(RANGE.0, f.max_level());
        let size = f.size(Some(z));
        let (mx, my) = ((part[0] + part[2]) / 2.0, (part[1] + part[3]) / 2.0);
        // the part's middle goes to the view's middle (y up in the picture, down on the window)
        self.pan = vec2(size.x * (0.5 - mx), size.y * (my - 0.5));
        self.level = Some(z);
    }

    pub fn pan_by(&mut self, by: Vec2, f: &Frame) {
        if self.level.is_none() { self.level = Some(f.fit_level()); }
        self.pan += by;
    }

    pub fn words(&self, japanese: bool) -> String {
        match self.level { None => if japanese { "全体".into() } else { "Fit".into() }, Some(z) => format!("{:.0} %", z * 100.0) }
    }
}

/// A point of the window as a fraction of the picture, y up.
pub fn fraction(picture: Rect, at: Pos2) -> (f64, f64) {
    (((at.x - picture.left()) / picture.width()) as f64, ((picture.bottom() - at.y) / picture.height()) as f64)
}

/// True when the point `at` (fractions of the Screen, y up) is on what a layer shows: inside its
/// movie after the crop (the mesh bends are not looked at, as on the Mac).
pub fn on_layer(look: &Look, view: f64, video: f64, at: (f64, f64)) -> bool {
    let q = warp::corners(look, view, video);
    let (h, place) = (Homography::new(&q), Place::new(look, &q, view));
    let (u0, u1, v0, v1) = (look.crop_l, 1.0 - look.crop_r, look.crop_b, 1.0 - look.crop_t);
    if u1 <= u0 || v1 <= v0 { return false; }
    // straight edges stay straight under a corner pin and a move: the shown part is these four
    let quad: Vec<(f64, f64)> = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)].iter().map(|p| place.map(h.map(p.0, p.1))).collect();
    let mut inside = false;
    for i in 0..4 {
        let (a, b) = (quad[i], quad[(i + 3) % 4]);
        if (a.1 > at.1) != (b.1 > at.1) && at.0 < (b.0 - a.0) * (at.1 - a.1) / (b.1 - a.1) + a.0 { inside = !inside; }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn frame() -> Frame { Frame { room: Rect::from_min_size(Pos2::ZERO, vec2(832.0, 632.0)), aspect: 2.0, screen_px: 1600.0, ppp: 1.0 } }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_and_fit_goes_back() {
        let f = frame();
        let mut z = Zoom::default();
        assert_eq!(z.picture(&f).size(), vec2(800.0, 400.0));
        assert_eq!((f.fit_level(), f.max_level()), (0.5, 3.84));
        let at = pos2(600.0, 250.0);
        let before = fraction(z.picture(&f), at);
        z.set(Some(1.0), Some(at), &f);
        let after = fraction(z.picture(&f), at);
        assert!((before.0 - after.0).abs() < 1e-4 && (before.1 - after.1).abs() < 1e-4, "{before:?} {after:?}");
        assert_eq!((z.picture(&f).width(), z.words(false).as_str()), (1600.0, "100 %"));
        // never dragged out of sight
        z.pan_by(vec2(100_000.0, -100_000.0), &f);
        let p = z.picture(&f);
        assert!(f.room.right() - p.left() >= 59.0 && p.bottom() - f.room.top() >= 59.0, "{p:?}");
        z.set(Some(99.0), None, &f);
        assert_eq!(z.level, Some(3.84));
        z.set(None, None, &f);
        assert_eq!((z.level, z.pan), (None, Vec2::ZERO));
    }

    #[test]
    fn a_layer_is_fitted_with_the_rest_around_it() {
        let f = frame();
        let mut z = Zoom::default();
        // the top right quarter
        z.focus([0.5, 0.5, 1.0, 1.0], 0.9, &f);
        let p = z.picture(&f);
        let middle = pos2(p.left() + 0.75 * p.width(), p.bottom() - 0.75 * p.height());
        assert!((middle - f.room.center()).length() < 0.5, "{middle:?}");
        assert!((p.width() * 0.5 - 0.9 * 832.0).abs() < 1.0, "{}", p.width());
    }

    #[test]
    fn a_press_finds_the_layer_by_what_it_shows() {
        let mut look = Look::default();
        (look.scale, look.pos_x) = (0.5, 0.2);
        // half size, moved right: from 0.45 to 0.95 across
        assert!(on_layer(&look, 16.0 / 9.0, 16.0 / 9.0, (0.5, 0.5)));
        assert!(!on_layer(&look, 16.0 / 9.0, 16.0 / 9.0, (0.4, 0.5)));
        look.crop_l = 0.5;
        assert!(!on_layer(&look, 16.0 / 9.0, 16.0 / 9.0, (0.5, 0.5)), "cropped away");
        assert!(on_layer(&look, 16.0 / 9.0, 16.0 / 9.0, (0.8, 0.5)));
    }
}
