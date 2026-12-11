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
    stills: crate::thumbs::Thumbs,
    /// First frames for the Footage icons (Mac #424).
    icons: crate::thumbs::Thumbs,
    /// The Cut editor's picture, following the playing position.
    live: crate::thumbs::Live,
    /// The Footage preview's player picture (Mac #380).
    clip_live: crate::thumbs::Live,
    /// "Replace Clip": the movie under the pointer, played small and silent (Mac #168), and since when.
    hover_live: crate::thumbs::Live,
    hover_since: Option<(String, Instant)>,
    visible: bool,
    last_paint: Instant,
    next_paint: Instant,
    /// The longest wait until the next redraw (short while the preview moves).
    pace: Duration,
    /// The preview's texture in egui: (the player's texture generation, egui's id).
    preview: Option<(u64, egui::TextureId)>,
    /// When the window was last used (the Mac rests it while playing after 10 s without use).
    last_use: Instant,
    /// The pointer while something is dragged (grab.rs).
    hand: Option<winit::window::CustomCursor>,
    /// The look last given to Windows' title bar (Prefs::theme), so it is set only when it changes.
    bar_theme: Option<u8>,
}

/// The title bar's look for the app's look (0 = as Windows, 1 = light, 2 = dark): Windows draws
/// the bar dark when the window is given the dark theme (winit sets DWMWA_USE_IMMERSIVE_DARK_MODE).
pub fn title_bar_theme(theme: u8) -> Option<winit::window::Theme> {
    match theme { 1 => Some(winit::window::Theme::Light), 2 => Some(winit::window::Theme::Dark), _ => None }
}


impl Control {
    pub fn new(el: &ActiveEventLoop, gpu: &Gpu, on_top: bool, size: Option<(u32, u32)>) -> Result<Control, String> {
        let mut c = Self::new_window(el, gpu, &format!("SyncPlayer {} — Control", crate::version_label()), (1100.0, 680.0), (900.0, 600.0))?;
        // --control-size: an exact size in pixels (for screenshots).
        if let Some((w, h)) = size { let _ = c.window.request_inner_size(winit::dpi::PhysicalSize::new(w, h)); }
        // Windows' own menu bar (menu.rs, winmenu.rs), as the Mac's menu bar
        crate::winmenu::attach(&c.window);
        c.set_visible(true, on_top);
        Ok(c)
    }

    /// The next frame now (an item chosen in the menu bar waits for it).
    pub fn paint_soon(&mut self) { self.next_paint = Instant::now(); }

    /// An egui window on the player's GPU device, not yet shown (also the Seat Map's).
    pub fn new_window(el: &ActiveEventLoop, gpu: &Gpu, title: &str, size: (f64, f64), least: (f64, f64)) -> Result<Control, String> {
        let attrs = Window::default_attributes().with_title(title)
            .with_inner_size(LogicalSize::new(size.0, size.1)).with_min_inner_size(LogicalSize::new(least.0, least.1)).with_visible(false);
        let window = Arc::new(el.create_window(attrs).map_err(|e| format!("control window: {e}"))?);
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
        ctx.set_fonts(crate::fonts::definitions(crate::fonts::OFFSETS, crate::fonts::japanese_font()));
        crate::theme::apply(&ctx);
        let input = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, &*window, Some(window.scale_factor() as f32), window.theme(),
            Some(gpu.device.limits().max_texture_dimension_2d as usize));
        let renderer = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions::default());
        let now = Instant::now();
        let hand = crate::grab::closed_hand().map(|s| el.create_custom_cursor(s));
        Ok(Control { window, surface, config, ctx, input, renderer, edit: Edit::default(), stills: Default::default(), icons: crate::thumbs::Thumbs::first_frames(), live: Default::default(), clip_live: Default::default(), hover_live: crate::thumbs::Live::of_width(240), hover_since: None, visible: false, last_paint: now, next_paint: now, pace: IDLE, preview: None, last_use: now, hand, bar_theme: None })
    }

    pub fn monitor(&self) -> Option<winit::monitor::MonitorHandle> { self.window.current_monitor() }

    pub fn move_to(&self, x: i32, y: i32) { self.window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y)); }

    pub fn id(&self) -> WindowId { self.window.id() }

    pub fn visible(&self) -> bool { self.visible }

    pub fn focused(&self) -> bool { self.window.has_focus() }

    pub fn choose_layer(&mut self, id: String) { self.edit.choose(id); }
    /// The arrows nudge layers: the preview was pressed last (Mac #384).
    pub fn preview_keys(&self) -> bool { self.edit.preview_keys }
    /// The layers the arrows nudge: the picked ones, else the chosen one.
    pub fn nudge_targets(&self) -> Vec<String> {
        if self.edit.layer_picks.picks.is_empty() { self.edit.layer.iter().filter(|l| !l.is_empty()).cloned().collect() } else { self.edit.layer_picks.picks.iter().cloned().collect() }
    }
    /// Nothing chosen (an empty spot in the preview was pressed).
    pub fn deselect_layer(&mut self) { self.edit.deselect(); }

    /// How wide the zoomed preview is shown, in pixels (0 = fitted).
    pub fn preview_px(&self) -> u32 { self.edit.preview_px }

    /// Shift+Z: the preview moves to the chosen layer.
    pub fn fit_layer(&mut self) {
        self.edit.fit_layer = true;
        self.wake();
        self.next_paint = self.last_use;
    }

    /// ↑ ↓ typed in this window: true when a list takes them (a layer or footage row was pressed
    /// last), as the Mac's arrowTarget.
    pub fn list_arrow(&mut self, by: i32) -> bool {
        if !self.edit.list_takes_arrows() { return false; }
        self.edit.arrow_step += by;
        self.wake();
        self.next_paint = self.last_use;
        true
    }

    /// A list key typed in this window (Esc, Shift+↑ ↓, Home / End, Ctrl+D, F2 / Enter): true when a list
    /// takes it (a layer or footage row was pressed last; Esc only while a row of it is chosen).
    pub fn list_key(&mut self, cmd: crate::panels::ListCmd) -> bool {
        // Ctrl+L / Ctrl+Alt+L act on the chosen layers wherever they were picked (the preview too; Mac #389)
        let taken = match cmd { crate::panels::ListCmd::Clear => self.edit.list_has_choice(), crate::panels::ListCmd::Lock { .. } | crate::panels::ListCmd::Order { .. } => true, _ => self.edit.list_takes_arrows() };
        if !taken { return false; }
        self.edit.list_cmds.push(cmd);
        self.wake();
        self.next_paint = self.last_use;
        true
    }

    /// Ctrl+V reads files copied in Explorer (Footage pressed last, or no list).
    pub fn pastes_files(&self) -> bool { self.edit.pastes_files() }

    /// Delete was pressed in this window: the row last pressed in the left lists goes (asked).
    pub fn delete_row(&mut self) {
        self.edit.delete_wanted = true;
        self.wake();
        self.next_paint = self.last_use;
    }

    /// Ctrl+A: all the points of the Cut's outline, when that was pressed last.
    pub fn select_all(&mut self) {
        self.edit.select_all_wanted = true;
        self.wake();
        self.next_paint = self.last_use;
    }

    /// Ctrl+C / Ctrl+V (Mac #210): with Layers pressed last, the picked layers are copied and then duplicated.
    pub fn copy_layers(&mut self, paste: bool) {
        if paste { self.edit.paste_wanted = true } else { self.edit.copy_wanted = true }
        self.wake();
        self.next_paint = self.last_use;
    }

    pub fn ask(&mut self, q: crate::settings::Question) {
        self.edit.question = Some(q);
        self.wake();
        self.next_paint = self.last_use;
    }

    /// A Screen behind it was clicked (Mac #373): it no longer stays over the full screens, so the Screen comes in
    /// front; S brings it back over them.
    pub fn let_screens_in_front(&mut self) { self.window.set_window_level(WindowLevel::Normal); }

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

    /// The layer chosen in the list.
    /// Several layers picked: nothing chosen for the preview's frame and handles (Mac #223).
    pub fn chosen_layer_id(&self) -> Option<String> { if self.edit.many_layers() { Some(String::new()) } else { self.edit.chosen_id().map(String::from) } }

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

    pub fn paint(&mut self, gpu: &Gpu, view: &mut View, prefs: &mut Prefs) -> Vec<Action> {
        let mut actions = vec![];
        if !self.visible || self.window.is_minimized() == Some(true) { return actions; }
        // The still of the movie whose details are open.
        // the Footage icons' first frames: only while they are shown, and nothing new is read while playing (Mac #424)
        // also the Layers rows' small pictures (Mac #429), from the same first frames
        if (prefs.left_tab == 1 && prefs.footage_icons) || (prefs.left_tab == 0 && prefs.layer_thumbs) {
            let read_new = !view.playing;
            let got: Vec<(String, (egui::TextureId, [f32; 2]))> = view.clips.iter().filter(|c| !c.broken)
                .filter_map(|c| self.icons.get_or_wait(&self.ctx, &c.path, read_new).map(|t| (c.id.clone(), t))).collect();
            view.thumbs = got.into_iter().collect();
            if view.thumbs.len() < view.clips.len() { self.ctx.request_repaint_after(std::time::Duration::from_millis(250)); }
        }
        view.still = self.edit.details_of(view, prefs).and_then(|c| self.stills.get(&self.ctx, &c.path).map(|(id, size)| (c.id.clone(), id, size)));
        // the Footage preview's player picture while it plays or has been moved (Mac #380)
        let play = self.edit.clip_play.clone();
        view.clip_live = self.edit.details_of(view, prefs).filter(|c| c.id == play.id && play.live() && prefs.clip_tab == 0)
            .and_then(|c| self.clip_live.get(&self.ctx, &c.path, c.info.map(|(w, h, ..)| (w, h)), play.at.max(0.02).min((c.length - 0.05).max(0.02)), c.length).map(|t| (c.id.clone(), t)));
        // the Cut editor's picture: at its own playing position, or the show's (Mac #149)
        let at = self.edit.cuts.shown_position(view.position);
        view.cut_still = self.edit.cut_clip_of(view, prefs).and_then(|c| self.live.get(&self.ctx, &c.path, c.info.map(|(w, h, ..)| (w, h)), at, c.length).map(|id| (c.id.clone(), id)));
        // "Replace Clip" (Mac #168): the movie under the pointer plays small from its start, silent;
        // the menu names it again on every frame it is drawn, so it stops when the menu closes
        let hover = self.edit.replace_hover.take();
        if self.hover_since.as_ref().map(|(id, _)| id) != hover.as_ref() { self.hover_since = hover.clone().map(|id| (id, Instant::now())); }
        view.replace_still = self.hover_since.as_ref().and_then(|(id, since)| {
            let c = view.clips.iter().find(|c| &c.id == id)?;
            let at = since.elapsed().as_secs_f64() + 0.02;
            self.ctx.request_repaint_after(std::time::Duration::from_millis(120));
            self.hover_live.get(&self.ctx, &c.path, c.info.map(|(w, h, ..)| (w, h)), at, c.length).map(|t| (id.clone(), t))
        });
        let view = &*view;
        let mut edit = std::mem::take(&mut self.edit);
        let theme = prefs.theme;
        // the chosen rows: green on the master, the seat's colour on a follower (Mac #334)
        crate::theme::set_role(&self.ctx, (!view.is_master).then(|| view.seat_color.unwrap_or(crate::theme::DEFAULT_LABEL)));
        self.paint_ui(gpu, theme, |ui| { actions.clear(); panels::draw(ui, view, prefs, &mut edit, &mut actions) });
        self.edit = edit;
        // the preview's player stops when its movie is no longer shown (another tab, nothing chosen)
        let shown = self.edit.details_of(view, prefs).map(|c| c.id.clone()).filter(|_| prefs.clip_tab == 0);
        if shown.as_deref() != Some(self.edit.clip_play.id.as_str()) && (self.edit.clip_play.playing || self.edit.clip_play.at > 0.0) {
            self.edit.clip_play.reset();
            actions.push(panels::Action::PreviewSound(None));
        }
        // the menu bar's names follow the language, and its look the window's (dark or light)
        crate::winmenu::refresh(self.ctx.theme() == egui::Theme::Dark);
        actions
    }

    pub fn paint_ui(&mut self, gpu: &Gpu, theme: u8, mut draw: impl FnMut(&mut egui::Ui)) {
        if !self.visible || self.window.is_minimized() == Some(true) { return; }
        self.last_paint = Instant::now();
        if self.bar_theme != Some(theme) { self.window.set_theme(title_bar_theme(theme)); self.bar_theme = Some(theme); }
        self.ctx.set_theme(match theme { 1 => egui::ThemePreference::Light, 2 => egui::ThemePreference::Dark, _ => egui::ThemePreference::System });
        let raw = self.input.take_egui_input(&self.window);
        let full = self.ctx.run_ui(raw, |ui| draw(ui));
        // Only text fields keep the keyboard: a clicked button must not take space away from play / stop.
        if !self.ctx.text_edit_focused() {
            self.ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
        }

        let grabbing = full.platform_output.cursor_icon == egui::CursorIcon::Grabbing;
        self.input.handle_platform_output(&self.window, full.platform_output);
        // egui-winit has just set Windows' four-way arrow for this; put the closed hand over it.
        if let (true, Some(hand)) = (grabbing, &self.hand) { self.window.set_cursor(hand.clone()); }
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
    }
}

#[cfg(test)]
mod tests {
    use super::title_bar_theme;
    use winit::window::Theme;

    #[test]
    fn the_title_bar_follows_the_chosen_look() {
        assert_eq!(title_bar_theme(2), Some(Theme::Dark));
        assert_eq!(title_bar_theme(1), Some(Theme::Light));
        assert_eq!(title_bar_theme(0), None, "as Windows: Windows' own setting decides");
    }
}
