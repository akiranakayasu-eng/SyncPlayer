//! The control window's fonts, and the vertical offsets that put every kind of text in the middle
//! of its row (cross/win-player/回帰項目.md, item 1). egui places a row by the metrics of the family's
//! first font, so a fallback font (Japanese, icons) needs its own offset in each family.
use egui::{FontData, FontDefinitions, FontFamily, FontTweak};
use std::sync::Arc;

/// The icon family (Phosphor first).
pub const ICONS: &str = "icons";

/// How far each font is moved down, as a fraction of the font size (measured: see the test below).
#[derive(Clone, Copy)]
pub struct Offsets {
    /// egui's Latin fonts: Ubuntu (proportional) and Hack (monospace).
    pub latin: f32,
    pub mono: f32,
    /// Windows' Japanese font after Latin in the proportional / monospace family.
    pub japanese: f32,
    pub japanese_mono: f32,
    /// Phosphor in its own family / inside ordinary text.
    pub icons: f32,
    pub icons_inline: f32,
}

pub const OFFSETS: Offsets = Offsets { latin: 0.30, mono: 0.295, japanese: 0.30, japanese_mono: 0.30, icons: 0.0, icons_inline: -0.035 };

fn with_offset(mut data: FontData, y: f32) -> Arc<FontData> {
    data.tweak = FontTweak { y_offset_factor: y, ..data.tweak };
    Arc::new(data)
}

/// Windows' own Japanese font (egui's fonts have none).
pub fn japanese_font() -> Option<Vec<u8>> {
    let dir = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\";
    ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"].iter().find_map(|f| std::fs::read(format!("{dir}{f}")).ok())
}

/// Windows' Segoe UI Symbol (arrows and triangles such as ▸, which Yu Gothic and egui's fonts lack).
pub fn symbol_font() -> Option<Vec<u8>> {
    let dir = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\";
    std::fs::read(format!("{dir}seguisym.ttf")).ok()
}

pub fn definitions(o: Offsets, japanese: Option<Vec<u8>>) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, y) in [("Ubuntu-Light", o.latin), ("Hack", o.mono)] {
        if let Some(d) = fonts.font_data.get(name) {
            let d = with_offset((**d).clone(), y);
            fonts.font_data.insert(name.into(), d);
        }
    }
    if let Some(bytes) = japanese {
        for (name, family, y) in [("jp", FontFamily::Proportional, o.japanese), ("jp-mono", FontFamily::Monospace, o.japanese_mono)] {
            fonts.font_data.insert(name.into(), with_offset(FontData::from_owned(bytes.clone()), y));
            fonts.families.entry(family).or_default().push(name.into());
        }
    }
    // Phosphor icons (MIT, assets/PHOSPHOR-LICENSE.txt): the family ICONS, and a fallback for icon
    // characters inside ordinary text.
    let phosphor = || FontData::from_static(include_bytes!("../assets/Phosphor.ttf"));
    fonts.font_data.insert("phosphor".into(), with_offset(phosphor(), o.icons));
    fonts.font_data.insert("phosphor-inline".into(), with_offset(phosphor(), o.icons_inline));
    let mut icons = vec!["phosphor".to_string()];
    icons.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name(ICONS.into()), icons);
    fonts.families.entry(FontFamily::Proportional).or_default().push("phosphor-inline".into());
    // Windows' symbol font last (after Phosphor, whose private-use icons it also has), for marks the others lack (NAKA-MOUSE 2026-12-09: "▸" in a notice was a box)
    if let Some(bytes) = symbol_font() {
        for (name, family, y) in [("sym", FontFamily::Proportional, o.japanese), ("sym-mono", FontFamily::Monospace, o.japanese_mono)] {
            fonts.font_data.insert(name.into(), with_offset(FontData::from_owned(bytes.clone()), y));
            fonts.families.entry(family).or_default().push(name.into());
        }
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, FontId};

    /// For each sample: how far the middle of the drawn pixels is below the middle of the row, in
    /// parts of the font size (negative: the text sits high).
    fn measure(o: Offsets) -> Vec<(&'static str, f32, f32)> {
        let ctx = egui::Context::default();
        ctx.set_fonts(definitions(o, japanese_font()));
        let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
        let proportional = FontFamily::Proportional;
        let mono = FontFamily::Monospace;
        let icons = FontFamily::Name(ICONS.into());
        // capitals and digits, kanji, and square-ish icons: no descenders, so their middle is the
        // middle the eye sees
        let samples: [(&'static str, &str, FontFamily); 7] = [
            ("latin", "HEB0", proportional.clone()), ("mono", "0:12.5", mono.clone()),
            ("japanese", "中国音量", proportional.clone()), ("japanese_mono", "中国音量", mono.clone()),
            ("icons", "\u{e3d0}\u{e39e}\u{e256}\u{e220}", icons), ("icons_inline", "\u{e136}\u{e256}", proportional.clone()),
            ("mixed", "B 中 0", proportional),
        ];
        let mut out = vec![];
        for size in [10.0_f32, 11.5, 12.5, 13.0, 15.0, 19.0] {
            for (name, text, family) in &samples {
                let g = ctx.fonts_mut(|f| f.layout_no_wrap(text.to_string(), FontId::new(size, family.clone()), Color32::WHITE));
                let off = (g.mesh_bounds.center().y - g.rect.center().y) / size;
                out.push((*name, size, off));
            }
        }
        out
    }

    /// Prints the offsets with nothing moved: `cargo test --release font_report -- --nocapture`.
    #[test]
    fn font_report() {
        let zero = Offsets { latin: 0.0, mono: 0.0, japanese: 0.0, japanese_mono: 0.0, icons: 0.0, icons_inline: 0.0 };
        for (title, o) in [("nothing moved", zero), ("as used", OFFSETS)] {
            println!("--- {title}");
            let m = measure(o);
            for name in ["latin", "mono", "japanese", "japanese_mono", "icons", "icons_inline", "mixed"] {
                let v: Vec<(f32, f32)> = m.iter().filter(|x| x.0 == name).map(|x| (x.1, x.2)).collect();
                let mean = v.iter().map(|x| x.1).sum::<f32>() / v.len() as f32;
                println!("{name:14} mean {mean:+.4}  per size (points) {}", v.iter().map(|(s, o)| format!("{s}:{:+.2}", s * o)).collect::<Vec<_>>().join(" "));
            }
        }
    }

    /// 回帰項目 1: text sits in the middle of its row (Japanese, Latin, digits, icons).
    #[test]
    fn text_is_vertically_centred() {
        if japanese_font().is_none() { return; } // not a Windows machine with Japanese fonts
        for (name, size, off) in measure(OFFSETS) {
            let points = off * size;
            assert!(points.abs() <= 0.8, "{name} at {size} pt is {points:+.2} pt from the middle");
        }
    }
}
