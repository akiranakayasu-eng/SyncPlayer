//! Rulers and guide lines on the preview (Mac #382, PreviewGuides.swift) and the units of their numbers (Mac #393,
//! PreviewUnits.swift). Guides are fractions of the Screen's width (vertical lines) and height (horizontal lines, 0 = the
//! bottom); kept per PC and per Screen in the settings, never in the show file, never drawn on a Screen.

/// The guides of one Screen: vertical (x) and horizontal (y) lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Guides { pub v: Vec<f64>, pub h: Vec<f64> }

pub fn clamp(x: f64) -> f64 { x.clamp(0.0, 1.0) }

impl Guides {
    pub fn is_empty(&self) -> bool { self.v.is_empty() && self.h.is_empty() }
    fn lines(&mut self, vertical: bool) -> &mut Vec<f64> { if vertical { &mut self.v } else { &mut self.h } }
    /// A new line; its index.
    pub fn add(&mut self, vertical: bool, at: f64) -> usize { let l = self.lines(vertical); l.push(clamp(at)); l.len() - 1 }
    pub fn set(&mut self, vertical: bool, k: usize, at: f64) { if let Some(x) = self.lines(vertical).get_mut(k) { *x = clamp(at); } }
    pub fn remove(&mut self, vertical: bool, k: usize) { let l = self.lines(vertical); if k < l.len() { l.remove(k); } }

    /// The line under the pointer (`x`, `y` as fractions, y up), within `tol` (fractions across, up); the nearer one on
    /// the screen when a vertical and a horizontal line both pass there (`aspect` = width / height).
    pub fn hit(&self, x: f64, y: f64, tol: (f64, f64), aspect: f64) -> Option<(bool, usize)> {
        let near = |lines: &[f64], at: f64, tol: f64| lines.iter().enumerate().filter(|(_, l)| (*l - at).abs() <= tol)
            .min_by(|a, b| (a.1 - at).abs().total_cmp(&(b.1 - at).abs())).map(|(k, l)| (k, (l - at).abs()));
        match (near(&self.v, x, tol.0), near(&self.h, y, tol.1)) {
            (Some((i, dv)), Some((j, dh))) => Some(if dv * aspect <= dh { (true, i) } else { (false, j) }),
            (Some((i, _)), None) => Some((true, i)),
            (None, Some((j, _))) => Some((false, j)),
            (None, None) => None,
        }
    }

    /// As kept in the settings: `{"v": [...], "h": [...]}`.
    pub fn to_json(&self) -> serde_json::Value { serde_json::json!({ "v": self.v, "h": self.h }) }
    pub fn from_json(v: &serde_json::Value) -> Guides {
        let list = |k: &str| v.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).filter(|x| x.is_finite()).map(clamp).collect()).unwrap_or_default();
        Guides { v: list("v"), h: list("h") }
    }
}

/// The unit of the rulers, guide values and grid spacing (Mac #393): 0 = % of the Screen, 1 = px of the Screen's
/// display. Only the shown number changes; every kept value stays a fraction. (mm: Windows does not report a display's
/// real size here, so only % and px.)
pub const PERCENT: u8 = 0;
pub const PX: u8 = 1;

/// A fraction of the Screen's width (height when `vertical`) in the unit; `px` = the Screen's display (width, height).
pub fn value(fraction: f64, unit: u8, vertical: bool, px: (f64, f64)) -> f64 {
    if unit == PX { fraction * if vertical { px.1 } else { px.0 } } else { fraction * 100.0 }
}

/// The other way: a number typed in the unit (a trailing % or px is allowed) as a fraction, kept inside the Screen.
pub fn fraction(text: &str, unit: u8, vertical: bool, px: (f64, f64)) -> Option<f64> {
    let t = text.trim().trim_end_matches('%').trim_end_matches("px").trim().replace(',', ".");
    let v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite())?;
    let whole = if unit == PX { if vertical { px.1 } else { px.0 } } else { 100.0 };
    (whole > 0.0).then(|| clamp(v / whole))
}

/// A number as shown: % with up to two decimals, px whole (no trailing zeros).
pub fn text(v: f64, unit: u8) -> String {
    if unit == PX { return format!("{}", v.round() as i64); }
    let r = (v * 100.0).round() / 100.0;
    if r == r.round() { format!("{}", r as i64) } else { format!("{r}") }
}

pub fn symbol(unit: u8) -> &'static str { if unit == PX { "px" } else { "%" } }

#[cfg(test)]
mod tests {
    use super::*;

    /// Mac GuideTests / PreviewUnitTests: lines stay inside the Screen, the nearer one is hit, numbers go both ways.
    #[test]
    fn guides_and_units() {
        let mut g = Guides::default();
        assert_eq!(g.add(true, 0.25), 0);
        assert_eq!(g.add(false, 1.4), 0);
        assert_eq!(g.h, [1.0]);
        g.set(true, 0, -0.5);
        assert_eq!(g.v, [0.0]);
        g.set(true, 0, 0.3);
        assert_eq!(g.hit(0.302, 0.5, (0.01, 0.01), 16.0 / 9.0), Some((true, 0)));
        assert_eq!(g.hit(0.5, 0.995, (0.01, 0.01), 16.0 / 9.0), Some((false, 0)));
        assert_eq!(g.hit(0.5, 0.5, (0.01, 0.01), 16.0 / 9.0), None);
        assert_eq!(Guides::from_json(&g.to_json()), g);
        g.remove(false, 0);
        g.remove(true, 0);
        assert!(g.is_empty());
        let px = (1920.0, 1080.0);
        assert_eq!(text(value(0.5, PX, false, px), PX), "960");
        assert_eq!(text(value(0.5, PX, true, px), PX), "540");
        assert_eq!(text(value(1.0 / 3.0, PERCENT, false, px), PERCENT), "33.33");
        assert_eq!(text(value(0.25, PERCENT, false, px), PERCENT), "25");
        assert_eq!(fraction("960 px", PX, false, px), Some(0.5));
        assert_eq!(fraction("50%", PERCENT, true, px), Some(0.5));
        assert_eq!(fraction("150", PERCENT, true, px), Some(1.0));
        assert_eq!(fraction("x", PERCENT, true, px), None);
    }
}
