//! A still picture of a movie for the footage details (the Mac shows a small player there; a still
//! for now). ffmpeg reads one frame on another thread, so nothing waits for it.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

/// Width the still is read at.
const WIDTH: u32 = 480;

enum State { Reading, Ready(egui::TextureHandle), Failed }

pub struct Thumbs {
    cache: HashMap<PathBuf, State>,
    send: Sender<(PathBuf, Option<egui::ColorImage>)>,
    got: Receiver<(PathBuf, Option<egui::ColorImage>)>,
}

/// One frame a little way in (so a fade from black is not all that shows).
fn read(path: &std::path::Path) -> Option<egui::ColorImage> {
    let m = crate::decoder::Media::probe(path).ok()?;
    let (w, h) = crate::decoder::decode_size(&m, WIDTH, WIDTH);
    let at = format!("{:.3}", (m.len * 0.1).min(1.0));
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
        Thumbs { cache: HashMap::new(), send, got }
    }
}

impl Thumbs {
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
                let send = self.send.clone();
                std::thread::spawn(move || { let img = read(&key); let _ = send.send((key, img)); });
                None
            }
        }
    }
}
