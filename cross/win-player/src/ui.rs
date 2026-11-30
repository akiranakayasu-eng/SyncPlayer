//! The control window itself (a second winit window drawn with egui on the player's wgpu device).
//! It must never hold up the picture or the network, which share this thread: it presents without
//! waiting for the display (AutoNoVsync) and is redrawn only when used, else a few times a second
//! (the Mac rests its control window while playing for the same reason, AppModel.swift `resting`).
use crate::gpu::Gpu;
use crate::panels::{self, Action, Edit, Prefs, View};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId, WindowLevel};

/// Redraw at least this often while shown (the time and the status move).
const IDLE: Duration = Duration::from_millis(200);
/// While the preview moves, and while it rests during playback (words once a second, as the Mac).
const LIVE: Duration = Duration::from_millis(33);
const RESTING: Duration = Duration::from_millis(1000);
/// And never more often than this.
const FASTEST: Duration = Duration::from_millis(16);

pub struct Control {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    ctx: egui::Context,
    input: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    edit: Edit,
    visible: bool,
    /// The look written into egui's style (theme.rs).
    look: Option<u8>,
    last_paint: Instant,
    next_paint: Instant,
    /// The longest wait until the next redraw (short while the preview moves).
    pace: Duration,
    /// The preview's texture in egui: (the player's texture generation, egui's id).
    preview: Option<(u64, egui::TextureId)>,
    /// When the window was last used (the Mac rests it while playing after 10 s without use).
    last_use: Instant,
}

/// Windows' own Japanese font as a fallback (egui's fonts have no Japanese).
fn add_japanese_font(ctx: &egui::Context) {
    let dir = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\";
    let read = |names: &[&str]| names.iter().find_map(|f| std::fs::read(format!("{dir}{f}")).ok());
    let mut fonts = egui::FontDefinitions::default();
    if let Some(bytes) = read(&["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"]) {
        fonts.font_data.insert("jp".into(), Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push("jp".into());
        }
    }
    // Phosphor icons (MIT, assets/PHOSPHOR-LICENSE.txt): the family `panels::ICONS`, and a fallback
    // for icon characters inside ordinary text.
    fonts.font_data.insert("phosphor".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/Phosphor.ttf"))));
    let mut icons = vec!["phosphor".to_string()];
    icons.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(egui::FontFamily::Name(panels::ICONS.into()), icons);
    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("phosphor".into());
    ctx.set_fonts(fonts);
}

impl Control {
    pub fn new(el: &ActiveEventLoop, gpu: &Gpu, on_top: bool, size: Option<(u32, u32)>) -> Result<Control, String> {
        let attrs = Window::default_attributes().with_title("SyncPlayer — Control")
            .with_inner_size(LogicalSize::new(1100.0, 680.0)).with_min_inner_size(LogicalSize::new(900.0, 600.0)).with_visible(false);
        let window = Arc::new(el.create_window(attrs).map_err(|e| format!("control window: {e}"))?);
        // --control-size: an exact size in pixels (for screenshots).
        if let Some((w, h)) = size { let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(w, h)); }
        let surface = gpu.instance.create_surface(window.clone()).map_err(|e| format!("control surface: {e}"))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        // egui draws in gamma space: a plain (not sRGB) format.
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).or_else(|| caps.formats.first().copied())
            .ok_or("the GPU cannot draw the control window")?;
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format,
            width: size.width.max(1), height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoNoVsync,
            color_space: wgpu::SurfaceColorSpace::Auto,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0], view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        let ctx = egui::Context::default();
        add_japanese_font(&ctx);
        let input = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, &*window, Some(window.scale_factor() as f32), window.theme(),
            Some(gpu.device.limits().max_texture_dimension_2d as usize));
        let renderer = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions::default());
        let now = Instant::now();
        let mut c = Control { window, surface, config, ctx, input, renderer, edit: Edit::default(), visible: false, look: None, last_paint: now, next_paint: now, pace: IDLE, preview: None, last_use: now };
        c.set_visible(true, on_top);
        Ok(c)
    }

    pub fn id(&self) -> WindowId { self.window.id() }

    pub fn visible(&self) -> bool { self.visible }

    /// `on_top`: keep it over a full-screen output, as S does on the Mac.
    pub fn set_visible(&mut self, v: bool, on_top: bool) {
        self.visible = v;
        self.window.set_window_level(if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
        self.window.set_visible(v);
        if v { self.window.focus_window(); self.last_use = Instant::now(); self.next_paint = self.last_use; self.window.request_redraw(); }
    }

    /// A field is being typed in: keys belong to it, not to the player.
    pub fn typing(&self) -> bool { self.ctx.text_edit_focused() }

    /// Feeds an event of this window to egui. Returns true when egui used it.
    pub fn on_event(&mut self, gpu: &Gpu, ev: &WindowEvent) -> bool {
        if let WindowEvent::Resized(s) = ev {
            if s.width > 0 && s.height > 0 {
                self.config.width = s.width; self.config.height = s.height;
                self.surface.configure(&gpu.device, &self.config);
            }
        }
        if matches!(ev, WindowEvent::RedrawRequested) { return false; }
        if matches!(ev, WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::KeyboardInput { .. }) {
            self.wake();
        }
        let r = self.input.on_window_event(&self.window, ev);
        if r.repaint { self.next_paint = self.next_paint.min(self.last_paint + FASTEST); }
        r.consumed
    }

    pub fn wake(&mut self) { self.last_use = Instant::now(); }

    pub fn unused_for(&self) -> Duration { self.last_use.elapsed() }

    /// How soon to draw again: `live` while the preview moves, slowly while resting.
    pub fn set_pace(&mut self, live: bool, resting: bool) {
        self.pace = if live { LIVE } else if resting { RESTING } else { IDLE };
    }

    /// egui's id for the player's preview texture (registered again only when the texture is new).
    pub fn preview_id(&mut self, gpu: &Gpu, view: &wgpu::TextureView, generation: u64) -> egui::TextureId {
        if let Some((g, id)) = self.preview { if g == generation { return id; } self.renderer.free_texture(&id); }
        let id = self.renderer.register_native_texture(&gpu.device, view, wgpu::FilterMode::Linear);
        self.preview = Some((generation, id));
        id
    }

    /// Asks for a redraw when one is due.
    pub fn due(&mut self, now: Instant) {
        if self.visible && now >= self.next_paint {
            self.next_paint = now + self.pace;
            self.window.request_redraw();
        }
    }

    pub fn paint(&mut self, gpu: &Gpu, view: &View, prefs: &mut Prefs) -> Vec<Action> {
        let mut actions = vec![];
        if !self.visible || self.window.is_minimized() == Some(true) { return actions; }
        self.last_paint = Instant::now();
        if self.look != Some(prefs.style) { crate::theme::apply(&self.ctx, prefs.style); self.look = Some(prefs.style); }
        self.ctx.set_theme(match prefs.theme { 1 => egui::ThemePreference::Light, 2 => egui::ThemePreference::Dark, _ => egui::ThemePreference::System });
        let raw = self.input.take_egui_input(&self.window);
        let edit = &mut self.edit;
        let full = self.ctx.run_ui(raw, |ui| { actions.clear(); panels::draw(ui, view, prefs, edit, &mut actions) });
        // Only text fields keep the keyboard: a clicked button must not take space away from play / stop.
        if !self.ctx.text_edit_focused() {
            self.ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        }
        self.input.handle_platform_output(&self.window, full.platform_output);
        let delay = full.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay).unwrap_or(self.pace);
        self.next_paint = self.last_paint + delay.min(self.pace).max(FASTEST);

        let jobs = self.ctx.tessellate(full.shapes, full.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [self.config.width, self.config.height], pixels_per_point: full.pixels_per_point };
        // Textures are taken even when this frame cannot be drawn, so none are lost.
        for (id, deltas) in &full.textures_delta.set {
            for delta in deltas { self.renderer.update_texture(&gpu.device, &gpu.queue, *id, delta); }
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Some(f),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&gpu.device, &self.config); self.next_paint = self.last_paint + FASTEST; None
            }
            _ => None,
        };
        if let Some(frame) = frame {
            let target = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("control") });
            let extra = self.renderer.update_buffers(&gpu.device, &gpu.queue, &mut enc, &jobs, &screen);
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("control"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target, depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
                    ..Default::default()
                }).forget_lifetime();
                self.renderer.render(&mut pass, &jobs, &screen);
            }
            gpu.queue.submit(extra.into_iter().chain([enc.finish()]));
            gpu.queue.present(frame);
        }
        for id in &full.textures_delta.free { self.renderer.free_texture(id); }
        actions
    }
}
