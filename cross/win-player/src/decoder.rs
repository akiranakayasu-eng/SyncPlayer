//! Video frames from ffmpeg.exe (child process, raw RGBA on its stdout pipe; no C bindings).
//!
//! A decoder is started at a timeline position and then keeps decoding *ahead* (no `-re`): the pipe
//! and a small queue block it once it is far enough ahead. Every frame carries the (unwrapped)
//! timeline time at which it becomes due, so the window only has to show the newest frame whose time
//! has come. Looping is done here: the clip restarts at its origin every loop span (the master's
//! `cycle`, else the clip length); a clip shorter than the cycle holds its last frame until the next
//! cycle (the last frame's `dur` covers the gap). The next ffmpeg (always from frame 0) is started
//! while the current one plays, so the seam costs no start-up time.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// ffmpeg / ffprobe: $SYNCPLAYER_FFMPEG_DIR, else next to this exe, else PATH.
pub fn tool(name: &str) -> PathBuf {
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if let Ok(d) = std::env::var("SYNCPLAYER_FFMPEG_DIR") {
        let p = Path::new(&d).join(&exe);
        if p.is_file() { return p; }
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        let p = d.join(&exe);
        if p.is_file() { return p; }
    }
    PathBuf::from(exe)
}

/// What the timing needs to know about a movie. Frames are taken as evenly spaced at `fps`; a movie
/// whose frame spacing varies (VFR) is made even by ffmpeg's fps filter before its frames are timed.
#[derive(Debug, Clone)]
pub struct Media {
    pub path: PathBuf,
    pub fps: f64,
    /// The rate as ffprobe gave it (e.g. "30000/1001"), for ffmpeg's fps filter.
    pub rate: String,
    /// The frame spacing varies (average rate differs from the stream's base rate).
    pub vfr: bool,
    /// Length in seconds: the container's duration (as the Mac's AVAsset duration), else the stream's.
    pub len: f64,
    /// Coded picture size (its aspect is the one the layer fits, as the Mac uses the pixel buffer's).
    pub width: u32,
    pub height: u32,
    /// ffmpeg name of the YCbCr matrix to convert with (the movie's own; untagged: below 720 lines
    /// BT.601, else BT.709, as the Mac decides).
    pub matrix: &'static str,
}

impl Media {
    /// `probe`, remembered while the file stays the same (a change to the show reads it again and
    /// again, also while a number is dragged).
    pub fn probe_cached(path: &Path) -> Result<Media, String> {
        use std::collections::HashMap;
        use std::time::SystemTime;
        static SEEN: Mutex<Option<HashMap<PathBuf, (Option<SystemTime>, u64, Result<Media, String>)>>> = Mutex::new(None);
        let (when, size) = std::fs::metadata(path).map(|m| (m.modified().ok(), m.len())).unwrap_or((None, 0));
        if let Ok(g) = SEEN.lock() {
            if let Some((w, s, r)) = g.as_ref().and_then(|m| m.get(path)) { if *w == when && *s == size { return r.clone(); } }
        }
        let r = Media::probe(path);
        if let Ok(mut g) = SEEN.lock() { g.get_or_insert_with(HashMap::new).insert(path.to_path_buf(), (when, size, r.clone())); }
        r
    }

    pub fn probe(path: &Path) -> Result<Media, String> {
        let out = quiet(Command::new(tool("ffprobe")).args(["-v", "error", "-select_streams", "v:0",
            "-show_entries", "stream=avg_frame_rate,r_frame_rate,duration,width,height,color_space", "-show_entries", "format=duration",
            "-of", "json"]).arg(path))
            .output().map_err(|e| format!("ffprobe could not start ({e}); is ffmpeg installed?"))?;
        let j: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("ffprobe: {e}"))?;
        Self::from_probe(path, &j)
    }

    /// Reads ffprobe's JSON (stream v:0 and format).
    pub fn from_probe(path: &Path, j: &serde_json::Value) -> Result<Media, String> {
        let st = j.get("streams").and_then(|s| s.get(0)).ok_or(format!("no video in {}", path.display()))?;
        let rate = |k: &str| st.get(k).and_then(|v| v.as_str()).and_then(|r| {
            let (a, b) = r.split_once('/')?;
            let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
            (a > 0.0 && b > 0.0 && a / b > 1.0 && a / b <= 240.0).then(|| (a / b, r.to_string()))
        });
        let (avg, base) = (rate("avg_frame_rate"), rate("r_frame_rate"));
        let vfr = matches!((&avg, &base), (Some(a), Some(b)) if (a.0 - b.0).abs() > b.0 * 0.005);
        // Even spacing at the stream's base rate for a VFR movie, else its (average) rate.
        let (fps, rate) = if vfr { base.unwrap() } else { avg.or(base).unwrap_or((30.0, "30/1".into())) };
        let num = |v: Option<&serde_json::Value>| v.and_then(|d| d.as_str()).and_then(|d| d.parse::<f64>().ok()).filter(|d| *d > 0.0);
        let len = num(j.get("format").and_then(|f| f.get("duration"))).or_else(|| num(st.get("duration")))
            .ok_or(format!("no duration for {}", path.display()))?;
        let width = st.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let height = st.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        if width == 0 || height == 0 { return Err(format!("no picture size for {}", path.display())); }
        let matrix = match st.get("color_space").and_then(|v| v.as_str()).unwrap_or("") {
            "bt709" | "smpte240m" => "bt709",
            "bt470bg" | "smpte170m" | "fcc" => "bt601",
            "bt2020nc" | "bt2020c" => "bt2020",
            _ => if height < 720 { "bt601" } else { "bt709" },
        };
        Ok(Media { path: path.to_path_buf(), fps, rate, vfr, len, width, height, matrix })
    }

    /// Number of frames that start before `limit` seconds.
    /// (A start within 1 ms of the end does not count: durations are rounded, e.g. 4.041667 s at 24/s.)
    fn frames_before(&self, limit: f64) -> i64 { ((limit - 0.001) * self.fps).ceil().max(1.0) as i64 }
}

pub struct Frame {
    /// Timeline time (unwrapped, master seconds) at which this frame is due.
    pub tag: f64,
    /// How long it stays (1/fps, longer for a last frame that holds).
    pub dur: f64,
    pub rgba: Vec<u8>,
}

pub struct Decoder {
    rx: Receiver<Frame>,
    stop: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<Child>>>,
    /// The loop the frames were laid out for (a different master cycle needs a new decoder).
    pub cycle: Option<f64>,
    pub started_at: f64,
}

impl Drop for Decoder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut ch) = self.children.lock() {
            for c in ch.iter_mut() { let _ = c.kill(); let _ = c.wait(); }
            ch.clear();
        }
    }
}

/// Spawns ffmpeg for frames [first, first + count) of the clip, scaled to w×h, as RGBA.
fn spawn(m: &Media, first: i64, count: i64, w: u32, h: u32) -> std::io::Result<Child> {
    let mut cmd = Command::new(tool("ffmpeg"));
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    // Even spacing: seek half a frame before the wanted frame (the accurate seek drops frames before
    // -ss, so the first frame out is exactly frame `first`). Varying spacing (VFR): seek to the
    // frame's time and let the fps filter lay frames on an even grid from there (frame k at k / fps).
    let ss = if m.vfr { first as f64 / m.fps } else { (first as f64 - 0.5) / m.fps };
    if first > 0 { cmd.args(["-ss", &format!("{ss:.6}")]); }
    // VFR: keep the movie's own times (-copyts) so the grid starts at ss itself, not at the first
    // frame that happens to follow it.
    if m.vfr { cmd.arg("-copyts"); }
    cmd.arg("-i").arg(&m.path);
    let even = if m.vfr { format!("fps={}:start_time={ss:.6}:round=near,", m.rate) } else { String::new() };
    let vf = format!("{even}scale={w}:{h}:flags=bilinear:in_color_matrix={},format=rgba", m.matrix);
    cmd.args(["-an", "-sn", "-vf", &vf, "-fps_mode", "passthrough", "-frames:v", &count.to_string(),
        "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    quiet(&mut cmd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
}

impl Decoder {
    /// Starts decoding so that the frame due at timeline `t0` comes first. `cycle` as in the schedule.
    pub fn start(media: Arc<Media>, w: u32, h: u32, t0: f64, cycle: Option<f64>, started_at: f64, queue: usize) -> Decoder {
        let (tx, rx) = sync_channel::<Frame>(queue.max(2));
        let stop = Arc::new(AtomicBool::new(false));
        let children = Arc::new(Mutex::new(Vec::<Child>::new()));
        let (stop2, children2) = (stop.clone(), children.clone());
        let cyc = cycle.filter(|c| *c > 0.0);
        std::thread::spawn(move || {
            let m = &*media;
            let fd = 1.0 / m.fps;
            // Loop span on the timeline, and how much of the clip plays in each span.
            let span = cyc.unwrap_or(m.len);
            let limit = cyc.map(|c| c.min(m.len)).unwrap_or(m.len);
            let total = m.frames_before(limit);
            // Origin (timeline time of clip position 0) of the span holding t0.
            let mut origin = (t0 / span).floor() * span;
            let p0 = (t0 - origin).min(limit);
            let first = ((p0 * m.fps + 1e-6).floor() as i64).clamp(0, total - 1);
            let size = (w * h * 4) as usize;
            // Start a few frames early and drop them: a seek to (near) the very last frame can give
            // nothing, and then the frame to hold would be missing.
            let back = first.min(12);
            let mut seg_first = first - back;
            let mut skip_below = first;
            let mut child = match spawn(m, seg_first, total - seg_first, w, h) { Ok(c) => c, Err(_) => return };
            let mut next: Option<Child> = None;
            let mut pending: Option<Frame> = None;
            let mut pending_early = false;
            loop {
                if stop2.load(Ordering::SeqCst) { break; }
                let mut out = child.stdout.take().unwrap();
                children2.lock().unwrap().push(child);
                // The next span always starts at frame 0: start it now; it waits on its full pipe.
                if next.is_none() { next = spawn(m, 0, total, w, h).ok(); }
                let mut i = seg_first;
                loop {
                    let mut buf = vec![0u8; size];
                    if out.read_exact(&mut buf).is_err() { break; }
                    let f = Frame { tag: origin + i as f64 * fd, dur: fd, rgba: buf };
                    let early = i < skip_below;
                    // An early frame is only kept in case the clip ends before the wanted one.
                    let prev = pending.replace(f);
                    if let Some(p) = prev { if !pending_early && tx.send(p).is_err() { return; } }
                    pending_early = early;
                    i += 1;
                }
                if stop2.load(Ordering::SeqCst) { return; }
                // End of this span: the last frame holds until the next origin.
                origin += span;
                if let Some(mut p) = pending.take() {
                    p.dur = (origin - p.tag).max(fd);
                    if tx.send(p).is_err() { return; }
                }
                pending_early = false;
                if let Ok(mut ch) = children2.lock() { for c in ch.iter_mut() { let _ = c.wait(); } ch.clear(); }
                seg_first = 0;
                skip_below = 0;
                child = match next.take() { Some(c) => c, None => match spawn(m, 0, total, w, h) { Ok(c) => c, Err(_) => return } };
            }
        });
        Decoder { rx, stop, children, cycle: cyc, started_at }
    }

    /// The next decoded frame, if one is ready. Err(()) when the decoder has stopped for good.
    pub fn try_next(&self) -> Result<Option<Frame>, ()> {
        match self.rx.try_recv() {
            Ok(f) => Ok(Some(f)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }
}

/// The size a movie is decoded at: its own, made smaller (aspect kept) to fit in `max_w`×`max_h`.
pub fn decode_size(m: &Media, max_w: u32, max_h: u32) -> (u32, u32) {
    let k = (max_w as f64 / m.width as f64).min(max_h as f64 / m.height as f64).min(1.0);
    let even = |x: f64| ((x.round() as u32) & !1).max(2);
    (even(m.width as f64 * k), even(m.height as f64 * k))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn media(j: &str) -> Media { Media::from_probe(Path::new("x.mp4"), &serde_json::from_str(j).unwrap()).unwrap() }

    #[test]
    fn length_from_the_container_and_even_rate() {
        let m = media(r#"{"streams":[{"avg_frame_rate":"24/1","r_frame_rate":"24/1","duration":"4.000000","width":1280,"height":720}],
            "format":{"duration":"4.041667"}}"#);
        assert_eq!(m.len, 4.041667);
        assert!(!m.vfr);
        assert_eq!(m.fps, 24.0);
        assert_eq!(m.matrix, "bt709");
        assert_eq!(m.frames_before(m.len), 97);
    }

    #[test]
    fn varying_frame_spacing_uses_the_base_rate() {
        let m = media(r#"{"streams":[{"avg_frame_rate":"8960/301","r_frame_rate":"30/1","duration":"10.0","width":1920,"height":1080,
            "color_space":"bt470bg"}],"format":{"duration":"10.033"}}"#);
        assert!(m.vfr);
        assert_eq!(m.fps, 30.0);
        assert_eq!(m.rate, "30/1");
        assert_eq!(m.matrix, "bt601");
    }

    #[test]
    fn decode_size_keeps_aspect_and_even() {
        let m = media(r#"{"streams":[{"avg_frame_rate":"30/1","width":3840,"height":1634}],"format":{"duration":"1"}}"#);
        assert_eq!(decode_size(&m, 1920, 1080), (1920, 816));
    }
}
