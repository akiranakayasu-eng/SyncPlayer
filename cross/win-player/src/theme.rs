//! The control window's looks. The layout is the Mac's in every one; a look sets colours, spacing,
//! corners, text sizes and how section headers and numbers are drawn. Three can be chosen in the
//! Setup tab (none is decided yet): the plain one, A (after After Effects) and B (after Blender).
//! Each has a dark and a light set.
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub const CLASSIC: u8 = 0;
pub const AE: u8 = 1;
pub const BLENDER: u8 = 2;

#[derive(Clone, Copy, PartialEq)]
pub enum Headers {
    /// A bold word.
    Plain,
    /// A filled band across the panel (A).
    Band,
    /// A rounded bar with a triangle that folds the section (B).
    Fold,
}

#[derive(Clone, Copy)]
pub struct Theme {
    /// Panels, the top bar, and what shows between panels.
    pub panel: Color32,
    pub bar: Color32,
    pub gap: Color32,
    /// Around the preview, and behind lists and the status.
    pub well: Color32,
    pub line: Color32,
    pub header: Color32,
    pub text: Color32,
    pub weak: Color32,
    /// Buttons: at rest, under the pointer, pressed. `flat`: no fill at rest (icons only).
    pub button: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub flat: bool,
    /// A chosen row or tab.
    pub select: Color32,
    pub select_text: Color32,
    /// Numbers that can be clicked, typed and dragged.
    pub editable: Color32,
    /// Draw such numbers in a rounded box (B).
    pub number_box: bool,
    pub radius: u8,
    /// Space between panels, and their rounding (B's separate areas).
    pub gap_width: i8,
    pub headers: Headers,
    pub body: f32,
    pub small: f32,
    /// The current time and the loop length (monospace).
    pub time: f32,
    pub spacing: [f32; 2],
    pub padding: [f32; 2],
}

const fn rgb(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

pub fn theme(style: u8, dark: bool) -> Theme {
    match (style, dark) {
        (AE, true) => Theme { panel: rgb(0x232323), bar: rgb(0x232323), gap: rgb(0x121212), well: rgb(0x1a1a1a), line: rgb(0x0f0f0f),
            header: rgb(0x2c2c2c), text: rgb(0xc4c4c4), weak: rgb(0x838383), button: rgb(0x333333), hover: rgb(0x3d3d3d), active: rgb(0x4a4a4a), flat: true,
            select: rgb(0x474747), select_text: rgb(0xf0f0f0), editable: rgb(0x3b9cf5), number_box: false, radius: 2, gap_width: 0,
            headers: Headers::Band, body: 12.5, small: 10.5, time: 19.0, spacing: [6.0, 3.0], padding: [6.0, 2.0] },
        (AE, false) => Theme { panel: rgb(0xdcdcdc), bar: rgb(0xdcdcdc), gap: rgb(0xa8a8a8), well: rgb(0xcfcfcf), line: rgb(0xa8a8a8),
            header: rgb(0xcacaca), text: rgb(0x222222), weak: rgb(0x5e5e5e), button: rgb(0xcfcfcf), hover: rgb(0xc2c2c2), active: rgb(0xb4b4b4), flat: true,
            select: rgb(0xb2b2b2), select_text: rgb(0x000000), editable: rgb(0x0a62c9), number_box: false, radius: 2, gap_width: 0,
            headers: Headers::Band, body: 12.5, small: 10.5, time: 19.0, spacing: [6.0, 3.0], padding: [6.0, 2.0] },
        (BLENDER, true) => Theme { panel: rgb(0x303030), bar: rgb(0x303030), gap: rgb(0x161616), well: rgb(0x262626), line: rgb(0x424242),
            header: rgb(0x3d3d3d), text: rgb(0xe0e0e0), weak: rgb(0x9a9a9a), button: rgb(0x545454), hover: rgb(0x656565), active: rgb(0x767676), flat: false,
            select: rgb(0xe87d0d), select_text: rgb(0x151515), editable: rgb(0xffffff), number_box: true, radius: 5, gap_width: 2,
            headers: Headers::Fold, body: 11.5, small: 10.0, time: 15.0, spacing: [5.0, 3.0], padding: [7.0, 2.0] },
        (BLENDER, false) => Theme { panel: rgb(0xb4b4b4), bar: rgb(0xb4b4b4), gap: rgb(0x6e6e6e), well: rgb(0xa6a6a6), line: rgb(0x8c8c8c),
            header: rgb(0xc2c2c2), text: rgb(0x111111), weak: rgb(0x3f3f3f), button: rgb(0xd9d9d9), hover: rgb(0xe6e6e6), active: rgb(0xf0f0f0), flat: false,
            select: rgb(0xf0912a), select_text: rgb(0x111111), editable: rgb(0x000000), number_box: true, radius: 5, gap_width: 2,
            headers: Headers::Fold, body: 11.5, small: 10.0, time: 15.0, spacing: [5.0, 3.0], padding: [7.0, 2.0] },
        (_, true) => Theme { panel: rgb(0x1b1b1b), bar: rgb(0x1b1b1b), gap: rgb(0x1b1b1b), well: rgb(0x0e0e0e), line: rgb(0x3c3c3c),
            header: rgb(0x2a2a2a), text: rgb(0xd2d2d2), weak: rgb(0x8c8c8c), button: rgb(0x3c3c3c), hover: rgb(0x464646), active: rgb(0x555555), flat: false,
            select: rgb(0x005c80), select_text: rgb(0xc0deff), editable: rgb(0x549eff), number_box: false, radius: 4, gap_width: 0,
            headers: Headers::Plain, body: 13.0, small: 10.0, time: 13.0, spacing: [8.0, 3.0], padding: [4.0, 1.0] },
        (_, false) => Theme { panel: rgb(0xf8f8f8), bar: rgb(0xf8f8f8), gap: rgb(0xf8f8f8), well: rgb(0x282828), line: rgb(0xbebebe),
            header: rgb(0xe8e8e8), text: rgb(0x3c3c3c), weak: rgb(0x828282), button: rgb(0xe6e6e6), hover: rgb(0xdcdcdc), active: rgb(0xa5a5a5), flat: false,
            select: rgb(0x90d1ff), select_text: rgb(0x00536e), editable: rgb(0x1466d9), number_box: false, radius: 4, gap_width: 0,
            headers: Headers::Plain, body: 13.0, small: 10.0, time: 13.0, spacing: [8.0, 3.0], padding: [4.0, 1.0] },
    }
}

/// Writes a look into egui's style for the dark or the light set.
pub fn apply(ctx: &egui::Context, style: u8) {
    for (set, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] {
        let t = theme(style, dark);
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
            for (state, fill) in [(&mut w.inactive, t.button), (&mut w.hovered, t.hover), (&mut w.active, t.active), (&mut w.open, t.hover)] {
                state.bg_fill = fill;
                state.weak_bg_fill = fill;
                state.bg_stroke = Stroke::NONE;
                state.fg_stroke = Stroke::new(1.0, t.text);
                state.corner_radius = radius;
                state.expansion = 0.0;
            }
            w.noninteractive.corner_radius = radius;
            if t.flat { w.inactive.weak_bg_fill = Color32::TRANSPARENT; }
            // The slider's rail and the checkbox keep a visible fill even when buttons are flat.
            w.inactive.bg_fill = if t.flat { t.active } else { t.button };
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
    #[test]
    fn each_look_has_its_own_dark_and_light() {
        for s in [CLASSIC, AE, BLENDER] { assert_ne!(theme(s, true).panel, theme(s, false).panel); }
        assert_ne!(theme(AE, true).panel, theme(BLENDER, true).panel);
    }
}
