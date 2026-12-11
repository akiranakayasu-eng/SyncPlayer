//! Words over the Screens: the PC's name and display number (N), layer and file names (T), and the
//! key list (H). Drawn with egui (so Japanese reads) onto each Screen after its layers
//! (OutputWindow.swift `layoutIdent` :344, EditOverlay.swift `drawLabels` :221). The same label
//! boxes are drawn over the preview.
use egui::{Color32, FontId, Rect, Ui};

/// A layer's names and the box it takes on the Screen (fractions, y up).
#[derive(Debug, Clone, PartialEq)]
pub struct Label { pub name: String, pub file: String, pub at: [f32; 4] }

/// What lies over one Screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Words {
    /// Large, in the middle.
    pub ident: Option<String>,
    pub labels: Vec<Label>,
    /// Small, along the bottom.
    pub help: Option<String>,
}

impl Words {
    pub fn is_empty(&self) -> bool { self.ident.is_none() && self.labels.is_empty() && self.help.is_none() }
}

/// The box around a layer's points (fractions, y up): [left, bottom, right, top].
pub fn box_of(points: &[(f64, f64)]) -> Option<[f32; 4]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in points { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; }
    (b.iter().all(|v| v.is_finite()) && b[2] > b[0] && b[3] > b[1]).then(|| b.map(|v| v as f32))
}

/// Layer names on their layers, within `screen` (the Screen or the preview's picture).
pub fn labels(painter: &egui::Painter, screen: Rect, list: &[Label]) {
    for l in list {
        let at = |x: f32, y: f32| egui::pos2(screen.left() + x * screen.width(), screen.bottom() - y * screen.height());
        let r = Rect::from_two_pos(at(l.at[0], l.at[1]), at(l.at[2], l.at[3]));
        if r.width() <= 8.0 || r.height() <= 8.0 { continue; }
        let big = (r.height() * 0.16).min(r.width() * 0.09).clamp(9.0, 72.0);
        let name = painter.layout_no_wrap(l.name.clone(), FontId::proportional(big), Color32::WHITE);
        let file = (l.file != l.name).then(|| painter.layout_no_wrap(l.file.clone(), FontId::proportional((big * 0.5).max(9.0)), Color32::from_white_alpha(217)));
        let pad = big * 0.25;
        let wide = name.size().x.max(file.as_ref().map(|f| f.size().x).unwrap_or(0.0));
        let high = name.size().y + file.as_ref().map(|f| f.size().y).unwrap_or(0.0);
        let card = Rect::from_center_size(r.center(), egui::vec2((wide + pad * 2.0).min(r.width() - 4.0), high + pad * 2.0));
        painter.rect_filled(card, big * 0.2, Color32::from_black_alpha(153));
        let clip = painter.with_clip_rect(card.intersect(painter.clip_rect()));
        let top = card.top() + pad;
        let h = name.size().y;
        clip.galley(egui::pos2(card.center().x - name.size().x.min(card.width() - pad * 2.0) / 2.0, top), name, Color32::WHITE);
        if let Some(f) = file { clip.galley(egui::pos2(card.center().x - f.size().x.min(card.width() - pad * 2.0) / 2.0, top + h), f, Color32::WHITE); }
    }
}

/// Everything for one Screen, filling `ui`.
pub fn draw(ui: &mut Ui, w: &Words) {
    let screen = ui.max_rect();
    let painter = ui.painter().clone();
    labels(&painter, screen, &w.labels);
    if let Some(text) = &w.ident {
        // as large as fits: from the height down until the longest line fits
        let mut size = (screen.height() / 7.0).min(screen.width() / 12.0).max(18.0);
        let lay = |size: f32| painter.layout_job({
            let mut j = egui::text::LayoutJob::simple(text.clone(), FontId::proportional(size), Color32::WHITE, f32::INFINITY);
            j.halign = egui::Align::Center;
            j
        });
        let mut g = lay(size);
        while size > 18.0 && g.size().x + size > screen.width() - 20.0 { size *= 0.9; g = lay(size); }
        let card = Rect::from_center_size(screen.center(), g.size() + egui::vec2(size, size * 0.4));
        painter.rect_filled(card, 6.0, Color32::from_black_alpha(180));
        painter.galley(egui::pos2(screen.center().x, card.top() + size * 0.2), g, Color32::WHITE);
    }
    if let Some(text) = &w.help {
        let size = (screen.width() / 90.0).clamp(10.0, 20.0);
        let g = painter.layout(text.clone(), FontId::proportional(size), Color32::from_rgb(120, 255, 140), screen.width() - 36.0);
        let card = Rect::from_min_size(egui::pos2(screen.left() + 10.0, screen.bottom() - g.size().y - 18.0), g.size() + egui::vec2(16.0, 8.0));
        painter.rect_filled(card, 4.0, Color32::from_black_alpha(200));
        painter.galley(card.min + egui::vec2(8.0, 4.0), g, Color32::WHITE);
    }
}

/// egui on the Screens' surfaces.
pub struct Painter { ctx: egui::Context, renderer: egui_wgpu::Renderer }

impl Painter {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Painter {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        Painter { ctx, renderer: egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default()) }
    }

    /// Draws `w` over what `target` (`size` pixels) already holds.
    pub fn paint(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView,
                 size: (u32, u32), scale: f32, w: &Words) {
        let scale = scale.max(0.5);
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0 as f32 / scale, size.1 as f32 / scale))), ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let full = self.ctx.run_ui(input, |ui| draw(ui, w));
        let jobs = self.ctx.tessellate(full.shapes, full.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: full.pixels_per_point };
        for (id, deltas) in &full.textures_delta.set { for d in deltas { self.renderer.update_texture(device, queue, *id, d); } }
        let extra = self.renderer.update_buffers(device, queue, enc, &jobs, &screen);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("words"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
                ..Default::default()
            }).forget_lifetime();
            self.renderer.render(&mut pass, &jobs, &screen);
        }
        if !extra.is_empty() { queue.submit(extra); }
        for id in &full.textures_delta.free { self.renderer.free_texture(id); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Shape;

    #[test]
    fn the_words_are_laid_on_the_screen() {
        assert_eq!(box_of(&[(0.2, 0.1), (0.8, 0.1), (0.8, 0.9), (0.2, 0.9)]), Some([0.2, 0.1, 0.8, 0.9]));
        assert_eq!(box_of(&[(0.5, 0.5)]), None);
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        let w = Words { ident: Some("NAKA-MOUSE\nDisplay 1\n左の壁".into()), help: Some(crate::keys::help_text(true)),
            labels: vec![Label { name: "空".into(), file: "sky.mp4".into(), at: [0.0, 0.0, 0.5, 0.5] }] };
        let mut out = None;
        for _ in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
            out = Some(ctx.run_ui(raw, |ui| draw(ui, &w)));
        }
        let mut texts = vec![];
        for c in &out.unwrap().shapes {
            if let Shape::Text(t) = &c.shape { texts.push((t.galley.text().to_string(), t.pos, t.galley.rect)); }
        }
        let find = |s: &str| texts.iter().find(|t| t.0.starts_with(s)).unwrap_or_else(|| panic!("{s} is not drawn"));
        // the label lies in the bottom-left quarter (y up), the name above the file
        let (name, file) = (find("空"), find("sky.mp4"));
        assert!(name.1.x < 640.0 && name.1.y > 360.0 && file.1.y > name.1.y);
        // the large name is centred
        let ident = find("NAKA-MOUSE");
        let middle = ident.1.x + ident.2.center().x;
        assert!((middle - 640.0).abs() < 2.0, "{middle}");
        // the key list lies along the bottom, below the upper third (it grew with the layer keys of Mac #384–#394)
        assert!(find("[再生]").1.y > 240.0, "{:?}", find("[再生]").1);
    }
}
