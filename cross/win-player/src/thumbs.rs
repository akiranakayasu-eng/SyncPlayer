//! A still picture of a movie for the footage details (the Mac shows a small player there; a still
//! for now). ffmpeg reads one frame on another thread, so nothing waits for it.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

/// Width the still is read at.
const WIDTH: u32 = 480;

enum State { Reading, Ready(egui::TextureHandle), Failed }

pub struct Thumbs {
    /// The very first frame (Footage icons, Mac #424) rather than one a little way in.
    first: bool,
    cache: HashMap<PathBuf, State>,
    send: Sender<(PathBuf, Option<egui::ColorImage>)>,
    got: Receiver<(PathBuf, Option<egui::ColorImage>)>,
}

/// One frame a little way in (so a fade from black is not all that shows).
fn read(path: &std::path::Path, first: bool) -> Option<egui::ColorImage> {
    let m = crate::decoder::Media::probe(path).ok()?;
    let side = if first { ICON_WIDTH } else { WIDTH };
    let (w, h) = crate::decoder::decode_size(&m, side, side);
    frame(path, if first { 0.0 } else { (m.len * 0.1).min(1.0) }, w, h)
}

/// Width the Footage icons are read at (they are shown at most 200 pt wide).
const ICON_WIDTH: u32 = 320;

/// The frame at `at` seconds, scaled to w × h.
fn frame(path: &std::path::Path, at: f64, w: u32, h: u32) -> Option<egui::ColorImage> {
    let at = format!("{at:.3}");
    let mut cmd = std::process::Command::new(crate::decoder::tool("ffmpeg"));
    cmd.args(["-v", "error", "-nostdin", "-ss", &at, "-i"]).arg(path)
        .args(["-frames:v", "1", "-vf", &format!("scale={w}:{h}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); } // no console window
    let out = cmd.output().ok()?;
    (out.stdout.len() == (w * h * 4) as usize).then(|| egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &out.stdout))
}

impl Default for Thumbs {
    fn default() -> Self {
        let (send, got) = channel();
        Thumbs { first: false, cache: HashMap::new(), send, got }
    }
}

impl Thumbs {
    /// First frames, for the Footage icons (Mac #424).
    pub fn first_frames() -> Thumbs { Thumbs { first: true, ..Default::default() } }

    /// The still of `path` if it is ready; else starts reading it, unless `read_new` is false (while playing
    /// nothing new is read, Mac #424).
    pub fn get_or_wait(&mut self, ctx: &egui::Context, path: &str, read_new: bool) -> Option<(egui::TextureId, [f32; 2])> {
        if !read_new {
            self.take_ready(ctx);
            return match self.cache.get(&PathBuf::from(path)) { Some(State::Ready(t)) => Some((t.id(), [t.size()[0] as f32, t.size()[1] as f32])), _ => None };
        }
        self.get(ctx, path)
    }

    fn take_ready(&mut self, ctx: &egui::Context) {
        while let Ok((p, img)) = self.got.try_recv() {
            let state = match img {
                Some(i) => State::Ready(ctx.load_texture("still", i, egui::TextureOptions::LINEAR)),
                None => State::Failed,
            };
            self.cache.insert(p, state);
        }
    }

    /// The still of `path` if it is ready; else starts reading it.
    pub fn get(&mut self, ctx: &egui::Context, path: &str) -> Option<(egui::TextureId, [f32; 2])> {
        while let Ok((p, img)) = self.got.try_recv() {
            let state = match img {
                Some(i) => State::Ready(ctx.load_texture("still", i, egui::TextureOptions::LINEAR)),
                None => State::Failed,
            };
            self.cache.insert(p, state);
        }
        let key = PathBuf::from(path);
        match self.cache.get(&key) {
            Some(State::Ready(t)) => Some((t.id(), [t.size()[0] as f32, t.size()[1] as f32])),
            Some(_) => None,
            None => {
                self.cache.insert(key.clone(), State::Reading);
                let (send, first) = (self.send.clone(), self.first);
                std::thread::spawn(move || { let img = read(&key, first); let _ = send.send((key, img)); });
                None
            }
        }
    }
}

/// Width the Cut editor's picture is read at (it can be zoomed in).
const LIVE_WIDTH: u32 = 960;
/// No more often than this (as the Mac's follows the playing position).
const EVERY: std::time::Duration = std::time::Duration::from_millis(120);

/// Where in the movie the Cut editor looks: the playing position, wrapped by the movie's own length;
/// before anything played, a little way in like the stills.
pub fn spot(position: f64, length: f64) -> f64 {
    if length <= 0.05 { return 0.0; }
    if position <= 0.01 { return (length * 0.1).min(1.0); }
    (position % length).min(length - 0.05)
}

/// One movie's picture at the playing position: one ffmpeg at a time, the last picture stays meanwhile.
pub struct Live {
    path: PathBuf,
    at: f64,
    asked: Option<std::time::Instant>,
    reading: bool,
    texture: Option<egui::TextureHandle>,
    /// Widest the picture is read at.
    width: u32,
    send: Sender<(PathBuf, Option<egui::ColorImage>)>,
    got: Receiver<(PathBuf, Option<egui::ColorImage>)>,
}

impl Default for Live {
    fn default() -> Self { Live::of_width(LIVE_WIDTH) }
}

impl Live {
    /// A player whose picture is read at most `width` wide (the "Replace Clip" preview is small).
    pub fn of_width(width: u32) -> Self {
        let (send, got) = channel();
        Live { path: PathBuf::new(), at: -1.0, asked: None, reading: false, texture: None, width, send, got }
    }

    /// `size` is the movie's picture (None: not read yet, nothing to ask for).
    pub fn get(&mut self, ctx: &egui::Context, path: &str, size: Option<(u32, u32)>, position: f64, length: f64) -> Option<egui::TextureId> {
        if self.path != std::path::Path::new(path) { (self.path, self.at, self.texture) = (PathBuf::from(path), -1.0, None); }
        while let Ok((of, img)) = self.got.try_recv() {
            self.reading = false;
            let Some(img) = img.filter(|_| of == self.path) else { continue };
            match &mut self.texture {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture("cut-picture", img, egui::TextureOptions::LINEAR)),
            }
        }
        let want = spot(position, length);
        if let (Some((mw, mh)), false) = (size, self.reading) {
            if (want - self.at).abs() > 0.03 && self.asked.is_none_or(|t| t.elapsed() >= EVERY) {
                let w = mw.min(self.width).max(2) & !1;
                let h = ((w as u64 * mh.max(1) as u64 / mw.max(1) as u64) as u32).max(2) & !1;
                (self.at, self.asked, self.reading) = (want, Some(std::time::Instant::now()), true);
                let (send, key, ctx) = (self.send.clone(), self.path.clone(), ctx.clone());
                std::thread::spawn(move || { let img = frame(&key, want, w, h); let _ = send.send((key, img)); ctx.request_repaint(); });
            }
        }
        self.texture.as_ref().map(|t| t.id())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cut_editor_looks_at_the_playing_position() {
        assert_eq!(super::spot(0.0, 60.0), 1.0);
        assert_eq!(super::spot(0.0, 4.0), 0.4);
        assert_eq!(super::spot(12.5, 10.0), 2.5);
        assert_eq!(super::spot(9.99, 10.0), 9.95);
        assert_eq!(super::spot(5.0, 0.0), 0.0);
    }
}
