//! The control window's look, after Blender (Akira chose it, 2026-12-01): rounded groups, section
//! bars that fold, orange for what is chosen, small text, numbers in rounded boxes. The layout is
//! the Mac's. A dark and a light set.
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

#[derive(Clone, Copy)]
pub struct Theme {
    /// Panels, and what shows between them.
    pub panel: Color32,
    pub gap: Color32,
    /// Around the preview, and behind text fields.
    pub well: Color32,
    pub line: Color32,
    pub header: Color32,
    pub text: Color32,
    pub weak: Color32,
    /// Buttons and number boxes: at rest, under the pointer, pressed.
    pub button: Color32,
    pub hover: Color32,
    pub active: Color32,
    /// A chosen row or tab.
    pub select: Color32,
    pub select_text: Color32,
    /// Numbers that can be clicked, typed and dragged (in their box).
    pub editable: Color32,
    /// The status marks and their words: fine, look, fix.
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    /// Editing another seat (Mac #191): its tags, band and frame, and their words.
    pub seat_edit: Color32,
    pub seat_edit_text: Color32,
    /// The word "Master" while this PC is the master.
    pub master_text: Color32,
    pub radius: u8,
    /// Space between panels.
    pub gap_width: i8,
    pub body: f32,
    pub small: f32,
    /// The current time and the loop length (monospace).
    pub time: f32,
    pub spacing: [f32; 2],
    pub padding: [f32; 2],
}

const fn rgb(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

/// After Effects' layer label colours, as the Mac's (UIColors.labels, Mac #334): a follower's theme colour is
/// its seat's one (`color` in the show's seat, an index here; none = Orange). Japanese, English, dark, light.
pub const LABELS: [(&str, &str, u32, u32); 16] = [
    ("赤", "Red", 0xe8625c, 0xf08a85), ("黄", "Yellow", 0xe6c43a, 0xf1d56a), ("水", "Aqua", 0x5fd0d0, 0x8fe0e0),
    ("桃", "Pink", 0xf08ac0, 0xf5aed4), ("藤", "Lavender", 0xb9a2e8, 0xd0c0f2), ("橙桃", "Peach", 0xf4b08a, 0xf8caaf),
    ("海泡", "Sea Foam", 0x7fd9b0, 0xa6e6c8), ("青", "Blue", 0x5b8fe8, 0x86adf0), ("緑", "Green", 0x4cc97f, 0x6fd89a),
    ("紫", "Purple", 0x9b5fd9, 0xb68ae6), ("橙", "Orange", 0xe87d0d, 0xf5a040), ("茶", "Brown", 0xa8754a, 0xc09468),
    ("赤紫", "Fuchsia", 0xe85ad1, 0xf088de), ("空", "Cyan", 0x3fb9e8, 0x76d0f0), ("砂", "Sandstone", 0xc8b48a, 0xdccaa8),
    ("深緑", "Dark Green", 0x3a9a5a, 0x5fb87c)];
/// Orange: a seat's colour when none is chosen (Akira 2026-12-07: master green, follower orange by default).
pub const DEFAULT_LABEL: u8 = 10;
/// No label: the master's orange.
const MASTER: u8 = u8::MAX;
static ROLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(MASTER);

/// A label's swatch colour (as drawn in the dark set, as the Mac's dot).
pub fn label_color(i: u8) -> Color32 { LABELS.get(i as usize).map(|c| rgb(c.2)).unwrap_or(Color32::GRAY) }

/// The seat's colour as written in the show (`color`, an index into LABELS), or None.
pub fn seat_label(seat: &serde_json::Value) -> Option<u8> {
    seat.get("color").and_then(|c| c.as_u64()).filter(|&i| (i as usize) < LABELS.len()).map(|i| i as u8)
}

/// The chosen rows, tabs and switches: green on the master, the seat's label colour on a follower
/// (Akira 2026-12-06, Mac #334). Changes the look at once when the role or the colour changes.
pub fn set_role(ctx: &egui::Context, follower_label: Option<u8>) {
    let want = follower_label.filter(|&i| (i as usize) < LABELS.len()).unwrap_or(MASTER);
    if ROLE.swap(want, std::sync::atomic::Ordering::Relaxed) != want { apply(ctx); ctx.request_repaint(); }
}

/// The master's green (its chosen rows, and its dot in the Seat Map; Akira 2026-12-07).
pub fn master_color(dark: bool) -> Color32 { if dark { rgb(0x4cc97f) } else { rgb(0x6fd89a) } }

/// A machine's dot in the Seat Map when it is fine: its role's colour (Akira 2026-12-07, "この緑も master/follower に
/// 合わせて"): the master green, a follower its seat's colour (Orange when none).
pub fn role_color(dark: bool, master: bool, seat_label: Option<u8>) -> Color32 {
    if master { return master_color(dark); }
    let c = LABELS[seat_label.filter(|&i| (i as usize) < LABELS.len()).unwrap_or(DEFAULT_LABEL) as usize];
    rgb(if dark { c.2 } else { c.3 })
}

fn select(dark: bool) -> Color32 {
    match LABELS.get(ROLE.load(std::sync::atomic::Ordering::Relaxed) as usize) {
        Some(c) => rgb(if dark { c.2 } else { c.3 }),
        None => master_color(dark),
    }
}

pub fn theme(dark: bool) -> Theme {
    let t = base(dark);
    Theme { select: select(dark), ..t }
}

fn base(dark: bool) -> Theme {
    if dark {
        Theme { panel: rgb(0x303030), gap: rgb(0x161616), well: rgb(0x262626), line: rgb(0x424242), header: rgb(0x3d3d3d),
            text: rgb(0xe0e0e0), weak: rgb(0x9e9e9e), button: rgb(0x545454), hover: rgb(0x656565), active: rgb(0x767676),
            select: rgb(0xe87d0d), select_text: rgb(0x151515), editable: rgb(0xffffff),
            good: rgb(0x4cd964), warn: rgb(0xffa022), bad: rgb(0xff5a4f), master_text: rgb(0x4cc97f), seat_edit: rgb(0x4cc97f), seat_edit_text: rgb(0x0b2616),
            radius: 5, gap_width: 2, body: 11.5, small: 10.0, time: 15.0, spacing: [5.0, 3.0], padding: [7.0, 2.0] }
    } else {
        // Light: panels a soft grey on a darker one, white-ish boxes, the same orange.
        Theme { panel: rgb(0xd6d6d6), gap: rgb(0x9a9a9a), well: rgb(0xbdbdbd), line: rgb(0xb0b0b0), header: rgb(0xc6c6c6),
            text: rgb(0x151515), weak: rgb(0x4d4d4d), button: rgb(0xf2f2f2), hover: rgb(0xffffff), active: rgb(0xaaaaaa),
            select: rgb(0xf5a040), select_text: rgb(0x151515), editable: rgb(0x0b0b0b),
            good: rgb(0x146c2e), warn: rgb(0x8a4b00), bad: rgb(0xb3140c), master_text: rgb(0x146c2e), seat_edit: rgb(0x1c7f46), seat_edit_text: rgb(0xffffff),
            radius: 5, gap_width: 2, body: 11.5, small: 10.0, time: 15.0, spacing: [5.0, 3.0], padding: [7.0, 2.0] }
    }
}

/// Writes the look into egui's style, for the dark and the light set.
pub fn apply(ctx: &egui::Context) {
    for (set, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] {
        let t = theme(dark);
        ctx.style_mut_of(set, |s| {
            let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            let radius = CornerRadius::same(t.radius);
            v.panel_fill = t.panel;
            v.window_fill = t.panel;
            v.extreme_bg_color = t.well;
            v.faint_bg_color = t.header;
            v.window_stroke = Stroke::new(1.0, t.line);
            v.window_corner_radius = radius;
            v.menu_corner_radius = radius;
            v.selection.bg_fill = t.select;
            v.selection.stroke = Stroke::new(1.0, t.select_text);
            v.weak_text_color = Some(t.weak);
            let w = &mut v.widgets;
            w.noninteractive.bg_fill = t.panel;
            w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
            w.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
            w.noninteractive.corner_radius = radius;
            for (state, fill) in [(&mut w.inactive, t.button), (&mut w.hovered, t.hover), (&mut w.active, t.active), (&mut w.open, t.hover)] {
                state.bg_fill = fill;
                state.weak_bg_fill = fill;
                // A thin edge in light, so white boxes read on the grey.
                state.bg_stroke = if dark { Stroke::NONE } else { Stroke::new(1.0, t.line) };
                state.fg_stroke = Stroke::new(1.0, t.text);
                state.corner_radius = radius;
                state.expansion = 0.0;
            }
            // The slider's rail needs to show against the panel.
            if !dark { w.inactive.bg_fill = t.well; }
            s.visuals = v;
            s.spacing.item_spacing = egui::vec2(t.spacing[0], t.spacing[1]);
            s.spacing.button_padding = egui::vec2(t.padding[0], t.padding[1]);
            for (name, size, family) in [(TextStyle::Body, t.body, FontFamily::Proportional), (TextStyle::Button, t.body, FontFamily::Proportional),
                (TextStyle::Small, t.small, FontFamily::Proportional), (TextStyle::Monospace, t.body - 0.5, FontFamily::Monospace)] {
                s.text_styles.insert(name, FontId::new(size, family));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast between two colours (WCAG's measure, 1 to 21).
    fn contrast(a: Color32, b: Color32) -> f32 {
        let lum = |c: Color32| {
            let f = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// 回帰項目 2: words stand out from what is behind them, dark and light.
    #[test]
    fn words_can_be_read() {
        for dark in [true, false] {
            let t = theme(dark);
            for (what, ink, back, least) in [("text on panel", t.text, t.panel, 7.0), ("text on header", t.text, t.header, 6.0),
                ("number in its box", t.editable, t.button, 4.5), ("chosen row", t.select_text, t.select, 4.5),
                ("weak text on panel", t.weak, t.panel, 4.5), ("fine", t.good, t.panel, 4.0), ("look", t.warn, t.panel, 4.0),
                ("fix", t.bad, t.panel, 3.9), ("Master", t.master_text, t.panel, 4.0)] {
                let c = contrast(ink, back);
                assert!(c >= least, "{what} ({}): contrast {c:.2} < {least}", if dark { "dark" } else { "light" });
            }
            // a follower's chosen row in its seat's colour (Mac #334)
            for (ja, _, d, li) in LABELS {
                let c = contrast(t.select_text, rgb(if dark { d } else { li }));
                assert!(c >= 4.3, "chosen row in {ja}: contrast {c:.2}");
            }
        }
    }

    /// 回帰項目 113: the master's chosen rows are green, a follower's are its seat's colour (Orange when none).
    #[test]
    fn the_role_colours_what_is_chosen() {
        let ctx = egui::Context::default();
        assert_eq!(theme(true).select, rgb(0x4cc97f));
        set_role(&ctx, Some(DEFAULT_LABEL));
        assert_eq!(theme(true).select, rgb(0xe87d0d));
        assert_eq!(theme(false).select, rgb(0xf5a040));
        set_role(&ctx, Some(7));
        assert_eq!(theme(true).select, rgb(0x5b8fe8));
        set_role(&ctx, None);
        assert_eq!(theme(true).select, rgb(0x4cc97f));
        assert_eq!(seat_label(&serde_json::json!({ "color": 3 })), Some(3));
        assert_eq!(seat_label(&serde_json::json!({ "color": 40 })), None);
        assert_eq!(seat_label(&serde_json::json!({})), None);
    }
}
