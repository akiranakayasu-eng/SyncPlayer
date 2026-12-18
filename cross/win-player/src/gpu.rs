//! Drawing with wgpu (Direct3D 12 / Vulkan on Windows), ported from the Mac's Metal renderer
//! (Sources/SyncPlayer/Renderer.swift): every layer is a 49×49 grid warped by its look, drawn back
//! to front with premultiplied alpha; the fragment shader does crop, feather, the Screen's edge
//! blend, the mask image and opacity exactly as the Mac's `fmain`. Presents with vsync (Fifo).
use crate::show::{Blend, Look};
use crate::warp;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

const SHADER: &str = r#"
struct U { crop: vec4f, blend: vec4f, p: vec4f, q: vec4f, r: vec4f };
// p = (gamma, hasTex, opacity, mask: 0 none / 1 / 2 inverted), q = (feather, grid, cut outline: 0 / 1, 0),
// r = a Cut's part of the movie frame (x, y, w, h from the top left; 0,0,1,1 = all)
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var mtex: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var ktex: texture_2d<f32>;

struct VOut { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) op: vec2f };

@vertex fn vmain(@location(0) v: vec4f) -> VOut {
    var o: VOut;
    o.pos = vec4f(v.xy * 2.0 - 1.0, 0.0, 1.0);
    o.uv = v.zw;
    o.op = v.xy;
    return o;
}

@fragment fn fmain(i: VOut) -> @location(0) vec4f {
    let uv = i.uv;
    let st = vec2f(uv.x, 1.0 - uv.y);
    let c0 = textureSample(tex, s, u.r.xy + st * u.r.zw);
    let mk = textureSample(mtex, s, u.r.xy + st * u.r.zw);   // the mask image lies over the whole movie frame
    let ck = textureSample(ktex, s, st);                     // a Cut's outline: its own picture's coordinates
    // crop: x=L y=R z=T w=B (uv y points up). Cropped parts show what is behind.
    if (uv.x < u.crop.x || uv.x > 1.0 - u.crop.y || uv.y > 1.0 - u.crop.z || uv.y < u.crop.w) { discard; }
    var c = vec4f(0.1, 0.1, 0.1, 1.0);
    if (u.p.y > 0.5) { c = vec4f(c0.rgb, 1.0); }
    // the check grid, as the Mac's: tenths and diagonals in white, the centre lines in red
    let gw = max(fwidth(uv * 10.0), vec2f(1e-5));
    let uw = max(fwidth(uv), vec2f(1e-5));
    if (u.q.y > 0.5) {
        let d = abs(fract(uv * 10.0 - 0.5) - 0.5) / gw;
        let line = 1.0 - min(min(d.x, d.y), 1.0);
        let dc = abs(uv - 0.5) / uw;
        let center = 1.0 - min(min(dc.x, dc.y) / 2.0, 1.0);
        let diag = 1.0 - min(min(abs(uv.x - uv.y), abs(uv.x + uv.y - 1.0)) / max(uw.x * 1.5, 1e-5), 1.0);
        c = vec4f(mix(c.rgb, vec3f(1.0), max(line, diag) * 0.85), c.a);
        c = vec4f(mix(c.rgb, vec3f(1.0, 0.2, 0.2), center), c.a);
    }
    var f = 1.0;
    let feather = u.q.x;
    if (feather > 0.0) {
        let dx = min(uv.x - u.crop.x, 1.0 - u.crop.y - uv.x);
        let dy = min(uv.y - u.crop.w, 1.0 - u.crop.z - uv.y);
        f *= smoothstep(0.0, feather, dx) * smoothstep(0.0, feather, dy);
    }
    let p = i.op;
    let ig = 1.0 / max(u.p.x, 0.1);
    if (u.blend.x > 0.0) { f *= pow(smoothstep(0.0, 1.0, clamp(p.x / u.blend.x, 0.0, 1.0)), ig); }
    if (u.blend.y > 0.0) { f *= pow(smoothstep(0.0, 1.0, clamp((1.0 - p.x) / u.blend.y, 0.0, 1.0)), ig); }
    if (u.blend.z > 0.0) { f *= pow(smoothstep(0.0, 1.0, clamp((1.0 - p.y) / u.blend.z, 0.0, 1.0)), ig); }
    if (u.blend.w > 0.0) { f *= pow(smoothstep(0.0, 1.0, clamp(p.y / u.blend.w, 0.0, 1.0)), ig); }
    if (u.p.w > 0.5) {
        let m = dot(mk.rgb, vec3f(0.2126, 0.7152, 0.0722));   // premultiplied: clear = black
        f *= select(m, 1.0 - m, u.p.w > 1.5);
    }
    // A Cut's outline, white inside. It works together with a mask image.
    if (u.q.z > 0.5) { f *= dot(ck.rgb, vec3f(0.2126, 0.7152, 0.0722)); }
    let a = clamp(u.p.z, 0.0, 1.0) * f;
    return vec4f(c.rgb * a, a);
}
"#;

/// One picture on the GPU (a clip's frame, a mask, the status text).
struct Tex { tex: wgpu::Texture, view: wgpu::TextureView, w: u32, h: u32 }

/// What to draw for one layer.
/// Picture places kept after the movies' own, one for each cue layer playing at once.
pub const CUE_SLOTS: usize = 8;

pub struct LayerSpec {
    pub clip: usize, pub look: Look, pub opacity: f64, pub mask: Option<(u32, u32, Vec<u8>)>, pub mask_invert: bool,
    /// The part of the movie frame this layer shows (x, y, w, h from the top left); [0, 0, 1, 1] = all.
    pub region: [f32; 4],
    /// A Cut's outline as a picture over that part (white inside).
    pub cut: Option<(u32, u32, Vec<u8>)>,
}

struct LayerGpu {
    spec: LayerSpec,
    ubuf: wgpu::Buffer,
    vbuf: Option<(wgpu::Buffer, (u32, u32, u32, u32, u32))>, // key: view size, video size, cut shape
    bind: Option<(wgpu::BindGroup, u64)>,               // key: clip texture generation
    mask: Option<Tex>,
    cut: Option<Tex>,
}

/// One Screen's window on the GPU: its surface and what is drawn into it. The movies' pictures are
/// shared by all of them. Without a window: another seat's Screen, drawn only into the preview
/// ("edit another seat's screens", Mac #148/#173).
struct Target {
    id: String,
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    /// The show's layers, then (from `show_n`) the cue layers drawn over them (docs/design/cue-runtime.md).
    layers: Vec<LayerGpu>,
    show_n: usize,
    overlay: Option<(Tex, wgpu::Buffer, wgpu::Buffer, wgpu::BindGroup)>,
    /// Coloured triangles over the Screen (the editing points): vertices, how many.
    mark_buf: Option<(wgpu::Buffer, u32)>,
}

pub struct Gpu {
    targets: Vec<Target>,
    format: wgpu::TextureFormat,
    alpha_mode: wgpu::CompositeAlphaMode,
    /// Mailbox where it can be (several Screens must not wait for each other's refresh).
    mailbox: bool,
    /// Shared with the control window (ui.rs).
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    ibuf: wgpu::Buffer,
    icount: u32,
    blank: Tex,
    clips: Vec<Option<(Tex, u64)>>, // texture and its generation
    tex_gen: u64,
    /// The Screen drawn again, small, for the control window: (texture, its view, size, generation).
    preview: Option<(wgpu::Texture, wgpu::TextureView, (u32, u32), u64)>,
    preview_gen: u64,
    marks: wgpu::RenderPipeline,
    /// Words over the Screens (made when first needed).
    words: Option<crate::marks::Painter>,
    pub adapter_name: String,
}

fn make_tex(device: &wgpu::Device, w: u32, h: u32, label: &str) -> Tex {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    Tex { tex, view, w, h }
}

fn upload(queue: &wgpu::Queue, t: &Tex, rgba: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &t.tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.w * 4), rows_per_image: Some(t.h) },
        wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 },
    );
}

fn uniforms(look: &Look, blend: &Blend, has_tex: bool, opacity: f64, mask: f32, cut: bool, region: [f32; 4]) -> [f32; 20] {
    [look.crop_l as f32, look.crop_r as f32, look.crop_t as f32, look.crop_b as f32,
     blend.l as f32, blend.r as f32, blend.t as f32, blend.b as f32,
     blend.gamma as f32, if has_tex { 1.0 } else { 0.0 }, opacity as f32, mask,
     look.feather as f32, if look.show_grid { 1.0 } else { 0.0 }, if cut { 1.0 } else { 0.0 }, 0.0,
     region[0], region[1], region[2], region[3]]
}

impl Gpu {
    pub fn new(id: &str, window: Arc<Window>, clips: usize) -> Result<Gpu, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).map_err(|e| format!("surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })).map_err(|e| format!("no GPU adapter: {e}"))?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("win-player"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        })).map_err(|e| format!("GPU device: {e}"))?;
        let caps = surface.get_capabilities(&adapter);
        // Plain (not sRGB) 8-bit, as the Mac's bgra8Unorm: values go to the screen as they are.
        let format = caps.formats.iter().copied().find(|f| *f == wgpu::TextureFormat::Bgra8Unorm)
            .or_else(|| caps.formats.iter().copied().find(|f| !f.is_srgb()))
            .unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1), height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            color_space: wgpu::SurfaceColorSpace::Auto,
            desired_maximum_frame_latency: 1,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let (alpha_mode, mailbox) = (config.alpha_mode, caps.present_modes.contains(&wgpu::PresentMode::Mailbox));
        let first = Target { id: id.to_string(), window: Some(window), surface: Some(surface), config, layers: vec![], show_n: 0, overlay: None, mark_buf: None };

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("layers"), source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let tex_entry = |b| wgpu::BindGroupLayoutEntry {
            binding: b, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("layer"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None } },
                tex_entry(1), tex_entry(2),
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering) },
                tex_entry(4),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layer"), bind_group_layouts: &[Some(&bgl)], immediate_size: 0,
        });
        let blend = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("layers"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("vmain"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4] })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("fmain"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: blend, alpha: blend }),
                    write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let mark_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("marks"), source: wgpu::ShaderSource::Wgsl(r#"
struct VOut { @builtin(position) pos: vec4f, @location(0) c: vec4f };
@vertex fn vmain(@location(0) p: vec2f, @location(1) c: vec4f) -> VOut { var o: VOut; o.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0); o.c = c; return o; }
@fragment fn fmain(i: VOut) -> @location(0) vec4f { return vec4f(i.c.rgb * i.c.a, i.c.a); }
"#.into()) });
        let marks = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: None,
            vertex: wgpu::VertexState { module: &mark_shader, entry_point: Some("vmain"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 24, step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4] })] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: &mark_shader, entry_point: Some("fmain"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: blend, alpha: blend }), write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default()
        });
        let idx = warp::indices();
        let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grid"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        let blank = make_tex(&device, 1, 1, "blank");
        upload(&queue, &blank, &[0, 0, 0, 255]);
        let mut g = Gpu { targets: vec![first], format, alpha_mode, mailbox, instance, adapter, device, queue, pipeline, bgl, sampler, ibuf, icount: idx.len() as u32, blank,
            clips: vec![], tex_gen: 0, preview: None, preview_gen: 0, marks, words: None, adapter_name };
        g.set_clips(clips);
        Ok(g)
    }

    fn target(&mut self, id: &str) -> Option<&mut Target> { self.targets.iter_mut().find(|t| t.id == id) }

    /// One target for each (Screen id, window), in this order.
    pub fn sync_targets(&mut self, want: &[(String, Arc<Window>)]) -> Result<(), String> {
        let mut old: Vec<Option<Target>> = std::mem::take(&mut self.targets).into_iter().map(Some).collect();
        let mut problem = None;
        // the windowless ones (another seat's Screens) stay; sync_offscreen keeps them
        for o in old.iter_mut() { if o.as_ref().is_some_and(|t| t.window.is_none()) { self.targets.extend(o.take()); } }
        for (id, window) in want {
            let kept = old.iter_mut().find(|o| o.as_ref().map(|t| &t.id == id && t.window.as_ref().is_some_and(|w| w.id() == window.id())).unwrap_or(false)).and_then(Option::take);
            if let Some(t) = kept { self.targets.push(t); continue; }
            match self.instance.create_surface(window.clone()) {
                Ok(surface) => {
                    let size = window.inner_size();
                    let config = wgpu::SurfaceConfiguration {
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format: self.format,
                        width: size.width.max(1), height: size.height.max(1),
                        present_mode: wgpu::PresentMode::Fifo, color_space: wgpu::SurfaceColorSpace::Auto,
                        desired_maximum_frame_latency: 1, alpha_mode: self.alpha_mode, view_formats: vec![],
                    };
                    surface.configure(&self.device, &config);
                    self.targets.push(Target { id: id.clone(), window: Some(window.clone()), surface: Some(surface), config, layers: vec![], show_n: 0, overlay: None, mark_buf: None });
                }
                Err(e) => problem = Some(format!("surface: {e}")),
            }
        }
        drop(old);
        // One Screen waits for its display's refresh (as before); several must not wait in turn.
        let windows = self.targets.iter().filter(|t| t.surface.is_some()).count();
        let mode = if windows > 1 && self.mailbox { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::Fifo };
        for t in &mut self.targets {
            let Some(surface) = &t.surface else { continue };
            if t.config.present_mode != mode { t.config.present_mode = mode; surface.configure(&self.device, &t.config); }
        }
        match problem { Some(p) => Err(p), None => Ok(()) }
    }

    /// Windowless targets for another seat's Screens (id, width, height), drawn only into the
    /// preview; the ones not asked for go. Their layers are set as a window's are.
    pub fn sync_offscreen(&mut self, want: &[(String, u32, u32)]) {
        self.targets.retain(|t| t.window.is_some() || want.iter().any(|w| w.0 == t.id));
        for (id, w, h) in want {
            if let Some(t) = self.targets.iter_mut().find(|t| &t.id == id) {
                if t.window.is_none() { (t.config.width, t.config.height) = ((*w).max(16), (*h).max(16)); }
                continue;
            }
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format: self.format,
                width: (*w).max(16), height: (*h).max(16),
                present_mode: wgpu::PresentMode::Fifo, color_space: wgpu::SurfaceColorSpace::Auto,
                desired_maximum_frame_latency: 1, alpha_mode: self.alpha_mode, view_formats: vec![],
            };
            self.targets.push(Target { id: id.clone(), window: None, surface: None, config, layers: vec![], show_n: 0, overlay: None, mark_buf: None });
        }
    }

    pub fn has_target(&self, id: &str) -> bool { self.targets.iter().any(|t| t.id == id) }

    /// Another number of movies: their pictures start again, and every Screen's layers are set anew.
    pub fn set_clips(&mut self, clips: usize) {
        for t in &mut self.targets { t.layers.clear(); t.show_n = 0; }
        // `CUE_SLOTS` more picture places follow the movies' own, for the cue layers
        self.clips = (0..clips + CUE_SLOTS).map(|_| None).collect();
    }

    pub fn clear_layers(&mut self) { for t in &mut self.targets { t.layers.clear(); t.show_n = 0; } }

    fn make_layers(&self, layers: Vec<LayerSpec>) -> Vec<LayerGpu> {
        let (device, queue) = (&self.device, &self.queue);
        layers.into_iter().map(|spec| {
            let mask = spec.mask.as_ref().map(|(w, h, px)| { let t = make_tex(device, *w, *h, "mask"); upload(queue, &t, px); t });
            let cut = spec.cut.as_ref().map(|(w, h, px)| { let t = make_tex(device, *w, *h, "cut"); upload(queue, &t, px); t });
            LayerGpu {
                ubuf: device.create_buffer(&wgpu::BufferDescriptor { label: Some("u"), size: 80,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
                spec, vbuf: None, bind: None, mask, cut,
            }
        }).collect()
    }

    /// New layers over the same movies (a change to the show): their pictures stay on the GPU. The cue layers
    /// over them stay as they are.
    pub fn set_layers(&mut self, id: &str, layers: Vec<LayerSpec>) {
        let made = self.make_layers(layers);
        if let Some(t) = self.target(id) {
            let cues = t.layers.split_off(t.show_n.min(t.layers.len()));
            t.show_n = made.len();
            t.layers = made;
            t.layers.extend(cues);
        }
    }

    /// The cue layers drawn over a Screen's own, back first (replaces the ones before).
    pub fn set_cues(&mut self, id: &str, layers: Vec<LayerSpec>) {
        let made = self.make_layers(layers);
        if let Some(t) = self.target(id) {
            t.layers.truncate(t.show_n);
            t.layers.extend(made);
        }
    }

    /// New opacities for a Screen's cue layers, in the order they were set (a live value or a fade moves them every frame).
    pub fn set_cue_opacity(&mut self, id: &str, opacity: &[f64]) {
        if let Some(t) = self.target(id) {
            let n = t.show_n.min(t.layers.len());
            for (l, o) in t.layers[n..].iter_mut().zip(opacity) { l.spec.opacity = *o; }
        }
    }

    pub fn resize(&mut self, id: &str, w: u32, h: u32) {
        if w == 0 || h == 0 { return; }
        let Some(k) = self.targets.iter().position(|t| t.id == id) else { return };
        let t = &mut self.targets[k];
        t.config.width = w; t.config.height = h;
        if let Some(surface) = &t.surface { surface.configure(&self.device, &t.config); }
    }

    /// The editing marks over the Screen ([x, y, r, g, b, a], x and y as fractions); empty: none.
    pub fn set_marks(&mut self, id: &str, v: &[[f32; 6]]) {
        let buf = (!v.is_empty()).then(|| (self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("marks"), contents: bytemuck::cast_slice(v), usage: wgpu::BufferUsages::VERTEX }), v.len() as u32));
        if let Some(t) = self.target(id) { t.mark_buf = buf; }
    }

    /// New frame of a clip (w×h RGBA).
    pub fn set_frame(&mut self, clip: usize, w: u32, h: u32, rgba: &[u8]) {
        let fits = matches!(&self.clips[clip], Some((t, _)) if t.w == w && t.h == h);
        if !fits { self.tex_gen += 1; self.clips[clip] = Some((make_tex(&self.device, w, h, "frame"), self.tex_gen)); }
        upload(&self.queue, &self.clips[clip].as_ref().unwrap().0, rgba);
    }

    fn bind_group(&self, tex: &wgpu::TextureView, mask: &wgpu::TextureView, cut: &wgpu::TextureView, ubuf: &wgpu::Buffer) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layer"), layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(tex) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(mask) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(cut) },
            ],
        })
    }

    /// Status text (w×h RGBA, opaque) at the top left, `None` to hide it.
    pub fn set_overlay(&mut self, id: &str, img: Option<(u32, u32, Vec<u8>)>) {
        let Some((w, h, px)) = img else { if let Some(t) = self.target(id) { t.overlay = None; } return };
        let t = make_tex(&self.device, w, h, "overlay");
        upload(&self.queue, &t, &px);
        let ubuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("u"),
            contents: bytemuck::cast_slice(&uniforms(&Look::default(), &Blend::default(), true, 1.0, 0.0, false, [0.0, 0.0, 1.0, 1.0])),
            usage: wgpu::BufferUsages::UNIFORM });
        let bind = self.bind_group(&t.view, &self.blank.view, &self.blank.view, &ubuf);
        let vbuf = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("overlay"),
            size: ((warp::N + 1) * (warp::N + 1) * 16) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        if let Some(target) = self.target(id) { target.overlay = Some((t, ubuf, vbuf, bind)); }
    }

    pub fn render(&mut self, id: &str, blend: &Blend, words: &crate::marks::Words) {
        let Some(k) = self.targets.iter().position(|t| t.id == id) else { return };
        let Some(surface) = &self.targets[k].surface else { return };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, &self.targets[k].config); return;
            }
            _ => return,
        };
        let (vw, vh) = (self.targets[k].config.width, self.targets[k].config.height);
        let view_aspect = vw as f64 / vh as f64;
        self.prepare(k, blend);
        if let Some((t, _, vbuf, _)) = &self.targets[k].overlay {
            // Pixel-exact rectangle 8 px from the top left (Screen coordinates, y up).
            let (x0, x1) = (8.0 / vw as f64, (8 + t.w) as f64 / vw as f64);
            let (y1, y0) = (1.0 - 8.0 / vh as f64, 1.0 - (8 + t.h) as f64 / vh as f64);
            let look = Look { corners: Some([x0, y0, x1, y0, x1, y1, x0, y1]), ..Look::default() };
            let verts = warp::vertices(&look, view_aspect, 0.0);
            self.queue.write_buffer(vbuf, 0, bytemuck::cast_slice(&verts));
        }
        let target = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.draw(k, &mut enc, &target, true);
        if !words.is_empty() {
            let scale = self.targets[k].window.as_ref().map(|w| w.scale_factor()).unwrap_or(1.0) as f32;
            let format = self.format;
            let painter = self.words.get_or_insert_with(|| crate::marks::Painter::new(&self.device, format));
            painter.paint(&self.device, &self.queue, &mut enc, &target, (vw, vh), scale, words);
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
    }


    /// Per layer: vertices for this Screen and movie size, uniforms, bind group.
    fn prepare(&mut self, n: usize, blend: &Blend) {
        let (vw, vh) = (self.targets[n].config.width, self.targets[n].config.height);
        let view_aspect = vw as f64 / vh as f64;
        for k in 0..self.targets[n].layers.len() {
            let ci = self.targets[n].layers[k].spec.clip;
            let (tw, th, tgen) = match self.clips.get(ci) { Some(Some((t, g))) => (t.w, t.h, *g), _ => (0, 0, 0) };
            let reg = self.targets[n].layers[k].spec.region;
            let key = (vw, vh, tw, th, ((reg[2] / reg[3].max(0.001)) * 1000.0) as u32);
            if self.targets[n].layers[k].vbuf.as_ref().map(|v| v.1) != Some(key) {
                let video = if th > 0 { tw as f64 / th as f64 * (reg[2] / reg[3].max(0.001)) as f64 } else { 0.0 };
                let verts = warp::vertices(&self.targets[n].layers[k].spec.look, view_aspect, video);
                let b = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("grid"), contents: bytemuck::cast_slice(&verts), usage: wgpu::BufferUsages::VERTEX });
                self.targets[n].layers[k].vbuf = Some((b, key));
            }
            let l = &self.targets[n].layers[k];
            let mask_mode = if l.mask.is_some() { if l.spec.mask_invert { 2.0 } else { 1.0 } } else { 0.0 };
            let u = uniforms(&l.spec.look, blend, tw > 0, l.spec.opacity, mask_mode, l.cut.is_some(), l.spec.region);
            self.queue.write_buffer(&l.ubuf, 0, bytemuck::cast_slice(&u));
            if l.bind.as_ref().map(|b| b.1) != Some(tgen) {
                let tv = self.clips.get(ci).and_then(|c| c.as_ref()).map(|c| &c.0.view).unwrap_or(&self.blank.view);
                let mv = l.mask.as_ref().map(|m| &m.view).unwrap_or(&self.blank.view);
                let kv = l.cut.as_ref().map(|m| &m.view).unwrap_or(&self.blank.view);
                let bg = self.bind_group(tv, mv, kv, &l.ubuf);
                self.targets[n].layers[k].bind = Some((bg, tgen));
            }
        }
    }


    /// Draws the layers (and, on the Screen, the status text) into `target`.
    fn draw(&self, n: usize, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, with_overlay: bool) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("layers"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target, depth_slice: None, resolve_target: None,
                // the preview (no overlay) starts clear: its background is painted behind it by the control window
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(if with_overlay { wgpu::Color::BLACK } else { wgpu::Color::TRANSPARENT }), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint32);
        for l in &self.targets[n].layers {
            if l.spec.opacity <= 0.0 { continue; }
            let (Some((vb, _)), Some((bg, _))) = (&l.vbuf, &l.bind) else { continue };
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_bind_group(0, bg, &[]);
            pass.draw_indexed(0..self.icount, 0, 0..1);
        }
        if let (true, Some((_, _, vb, bg))) = (with_overlay, &self.targets[n].overlay) {
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_bind_group(0, bg, &[]);
            pass.draw_indexed(0..self.icount, 0, 0..1);
        }
        if let (true, Some((vb, n))) = (with_overlay, &self.targets[n].mark_buf) {
            pass.set_pipeline(&self.marks);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.draw(0..*n, 0..1);
        }
    }

    /// The Screen's picture (without the status text) in a small texture of the same shape, at most
    /// `max_w` wide. Returns its view, size and a number that changes when the texture is new.
    pub fn render_preview(&mut self, id: &str, blend: &Blend, max_w: u32) -> Option<(wgpu::TextureView, (u32, u32), u64)> {
        let n = self.targets.iter().position(|t| t.id == id)?;
        let (vw, vh) = (self.targets[n].config.width.max(1), self.targets[n].config.height.max(1));
        // at most 960 as the window is, wider only when asked (a zoomed preview)
        let w = if max_w <= 960 { max_w.min(vw) } else { max_w.min(4096) }.max(16);
        let h = ((w as u64 * vh as u64) / vw as u64).max(1) as u32;
        if self.preview.as_ref().map(|p| p.2) != Some((w, h)) {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("preview"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.preview_gen += 1;
            self.preview = Some((tex, view, (w, h), self.preview_gen));
        }
        self.prepare(n, blend);
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("preview") });
        let (_, view, size, generation) = self.preview.as_ref().unwrap();
        self.draw(n, &mut enc, view, false);
        let out = (view.clone(), *size, *generation);
        self.queue.submit([enc.finish()]);
        Some(out)
    }
}
/// `load_mask`, remembered while the file stays the same (a change to the show builds the layers
/// again, also while a number is dragged).
pub fn load_mask_cached(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), String> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    type Mask = Result<(u32, u32, Vec<u8>), String>;
    static SEEN: Mutex<Option<HashMap<std::path::PathBuf, (Option<std::time::SystemTime>, Mask)>>> = Mutex::new(None);
    let when = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    if let Ok(g) = SEEN.lock() {
        if let Some((w, r)) = g.as_ref().and_then(|m| m.get(path)) { if *w == when { return r.clone(); } }
    }
    let r = load_mask(path);
    if let Ok(mut g) = SEEN.lock() { g.get_or_insert_with(HashMap::new).insert(path.to_path_buf(), (when, r.clone())); }
    r
}

/// A mask image as premultiplied RGBA (as the Mac draws it into a premultipliedLast context).
pub fn load_mask(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| format!("mask {}: {e}", path.display()))?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut px = img.into_raw();
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] { *c = ((*c as u32 * a + 127) / 255) as u8; }
    }
    Ok((w, h, px))
}
