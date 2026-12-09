//! Sound: one clip of the show, played in time with the same schedule as the pictures (the Mac's
//! Transport.swift setAudio: the chosen clip alone is heard, the others are silent).
//!
//! The clip's whole sound is read once with ffmpeg into memory (about 11 MB a minute), so a loop
//! has no seam and a jump needs no seek. The output (cpal, WASAPI shared mode, the Windows default
//! device) asks for a block and says when it will be heard; `Mixer` gives the samples due at that
//! time. The sound card's clock is not the schedule's, so small errors are taken out by playing a
//! little faster or slower (at most 0.4 %), and large ones by jumping there.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use syncplayer_proto::Schedule;

/// A clip's sound: stereo, interleaved, at the output's rate, starting at the movie's time 0.
pub struct Pcm { pub rate: u32, pub samples: Vec<i16> }

impl Pcm {
    #[cfg(test)]
    fn frames(&self) -> usize { self.samples.len() / 2 }
    fn at(&self, i: usize) -> (f32, f32) {
        if i * 2 + 1 >= self.samples.len() { return (0.0, 0.0); }
        (self.samples[i * 2] as f32 / 32768.0, self.samples[i * 2 + 1] as f32 / 32768.0)
    }
}

/// Reads the sound of `path`. `first_pts=0` keeps it in place against the picture when the sound
/// track starts later (or earlier) than the movie.
pub fn decode(path: &Path, rate: u32) -> Result<Pcm, String> {
    let mut cmd = std::process::Command::new(crate::decoder::tool("ffmpeg"));
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"]).arg(path)
        .args(["-map", "0:a:0?", "-vn", "-sn", "-af", "aresample=async=1:first_pts=0", "-ac", "2", "-ar", &rate.to_string(), "-f", "s16le", "-"]);
    let out = crate::decoder::quiet(&mut cmd).stdin(std::process::Stdio::null()).output().map_err(|e| format!("ffmpeg: {e}"))?;
    if out.stdout.is_empty() { return Err("no sound".into()); }
    Ok(Pcm { rate, samples: out.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect() })
}

/// What the sound follows: the pictures' schedule, the clock offset, and the length of one loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Feed { pub schedule: Schedule, pub offset: f64, pub span: f64 }

impl Feed {
    /// The timeline (not wrapped) heard at local time `h`; None = silence (stopped, or before the
    /// scheduled start).
    pub fn wanted(&self, h: f64) -> Option<f64> {
        if !self.schedule.playing || h + self.offset < self.schedule.anchor_host { return None; }
        Some(self.schedule.timeline(h, self.offset))
    }
}

/// An error above this (seconds) is taken out by jumping; below, by playing faster or slower.
const JUMP: f64 = 0.060;
const JUMP_SMOOTHED: f64 = 0.025;
const SLEW_MAX: f64 = 0.004;
const FADE: f64 = 0.003;

#[derive(Default)]
pub struct Mixer {
    /// Where the next frame is read, in frames of the timeline (not wrapped).
    cursor: Option<f64>,
    smoothed: f64,
    gain: f64,
    /// Playing minus wanted, seconds (+ = the sound is ahead).
    pub error: f64,
    pub jumps: u32,
}

impl Mixer {
    /// Fills `out` (stereo) for a block whose first frame should be at timeline `want` (seconds).
    /// A clip shorter than the loop (`span`) is silent until the next one starts.
    pub fn fill(&mut self, out: &mut [(f32, f32)], pcm: &Pcm, want: Option<f64>, span: f64) {
        let rate = pcm.rate as f64;
        let span_frames = (span * rate).max(1.0);
        let Some(want) = want else {
            out.fill((0.0, 0.0));
            (self.cursor, self.error, self.smoothed) = (None, 0.0, 0.0);
            return;
        };
        let want = want * rate;
        let mut jump = self.cursor.is_none();
        if let Some(c) = self.cursor {
            let e = c - want;
            self.smoothed = 0.9 * self.smoothed + 0.1 * e;
            if e.abs() > JUMP * rate || self.smoothed.abs() > JUMP_SMOOTHED * rate { jump = true; self.jumps += 1; }
        }
        if jump { (self.cursor, self.smoothed, self.gain) = (Some(want), 0.0, 0.0); }
        let mut at = self.cursor.unwrap_or(want);
        self.error = (at - want) / rate;
        // an error is taken out over about a second
        let step = 1.0 - (self.smoothed / rate).clamp(-SLEW_MAX, SLEW_MAX);
        let up = 1.0 / (FADE * rate).max(1.0);
        for o in out.iter_mut() {
            let p = at.rem_euclid(span_frames);
            let i = p.floor() as usize;
            let k = (p - i as f64) as f32;
            let (a, b) = (pcm.at(i), pcm.at(i + 1));
            self.gain = (self.gain + up).min(1.0);
            let g = self.gain as f32;
            *o = ((a.0 + (b.0 - a.0) * k) * g, (a.1 + (b.1 - a.1) * k) * g);
            at += step;
        }
        self.cursor = Some(at);
    }
}

#[derive(Default)]
struct Shared {
    input: Mutex<(Option<Feed>, Option<Arc<Pcm>>)>,
    /// f32 bits: error and output delay in milliseconds; NaN = no sound at the moment.
    error_ms: AtomicU32,
    delay_ms: AtomicU32,
    jumps: AtomicU32,
    /// f32 bits: the left and the right channel's volume, 0...1 (Mac #483: L and R apart).
    volume: AtomicU32,
    volume_r: AtomicU32,
    /// The stream cannot go on (the output device was taken away or another became the default).
    lost: AtomicBool,
}

/// How the sound is doing now.
#[derive(Debug, Clone, Copy)]
pub struct Meter { pub error_ms: f32, pub delay_ms: f32, pub jumps: u32 }

/// The sound of this PC, run from the player's loop.
pub struct Sound {
    pub on: bool,
    start: Instant,
    shared: Arc<Shared>,
    stream: Option<(cpal::Stream, u32)>,
    retry_at: f64,
    /// The sound read last (or being read): its file and rate, and what came of it.
    have: Option<(PathBuf, u32)>,
    pcm: Option<Arc<Pcm>>,
    loading: Option<Receiver<Result<Pcm, String>>>,
    /// Why nothing is heard although sound is on.
    pub problem: Option<Problem>,
    /// The output device this seat wants, by name (None = the Windows default).
    device: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Problem { NoDevice(String), NoSound(String) }

impl Sound {
    pub fn new(on: bool, start: Instant) -> Sound {
        let shared = Arc::new(Shared::default());
        shared.error_ms.store(f32::NAN.to_bits(), Ordering::Relaxed);
        shared.volume.store(1.0f32.to_bits(), Ordering::Relaxed);
        shared.volume_r.store(1.0f32.to_bits(), Ordering::Relaxed);
        Sound { on, start, shared, stream: None, retry_at: 0.0, have: None, pcm: None, loading: None, problem: None, device: None }
    }

    /// The volume of the left channel and of the right (None = the left's), 0...1, and the output device (by name).
    /// A new device reopens the stream.
    pub fn set_output(&mut self, volume: f64, volume_r: Option<f64>, device: Option<String>) {
        let (l, r) = gains(volume, volume_r);
        self.shared.volume.store(l.to_bits(), Ordering::Relaxed);
        self.shared.volume_r.store(r.to_bits(), Ordering::Relaxed);
        if device != self.device { self.device = device; self.stream = None; self.retry_at = 0.0; self.have = None; }
    }

    pub fn reading(&self) -> bool { self.loading.is_some() }

    /// The file of the sound was replaced: read it again.
    pub fn forget(&mut self) { self.have = None; }

    pub fn meter(&self) -> Option<Meter> {
        let e = f32::from_bits(self.shared.error_ms.load(Ordering::Relaxed));
        (self.stream.is_some() && e.is_finite()).then(|| Meter { error_ms: e,
            delay_ms: f32::from_bits(self.shared.delay_ms.load(Ordering::Relaxed)), jumps: self.shared.jumps.load(Ordering::Relaxed) })
    }

    /// `clip`: the file whose sound is wanted. `feed`: what the pictures follow. Returns the
    /// problem when one has just appeared.
    pub fn tick(&mut self, clip: Option<&Path>, feed: Option<Feed>, now: f64) -> Option<Problem> {
        let before = self.problem.clone();
        if !self.on {
            // A silent PC holds no audio device.
            self.stream = None;
            self.problem = None;
            self.retry_at = 0.0;
            self.shared.error_ms.store(f32::NAN.to_bits(), Ordering::Relaxed);
            return None;
        }
        if self.shared.lost.swap(false, Ordering::SeqCst) { self.stream = None; self.retry_at = now + 0.5; }
        if self.stream.is_none() && now >= self.retry_at {
            match open(self.shared.clone(), self.start, self.device.as_deref()) {
                Ok(s) => { self.stream = Some(s); if matches!(self.problem, Some(Problem::NoDevice(_))) { self.problem = None; } }
                Err(e) => { self.retry_at = now + 3.0; self.problem = Some(Problem::NoDevice(e)); }
            }
        }
        let rate = self.stream.as_ref().map(|s| s.1);
        if let (Some(clip), Some(rate)) = (clip, rate) {
            if self.have.as_ref().map(|(p, r)| p != clip || *r != rate).unwrap_or(true) {
                self.have = Some((clip.to_path_buf(), rate));
                self.pcm = None;
                self.problem = None;
                let (tx, rx) = channel();
                let path = clip.to_path_buf();
                std::thread::spawn(move || { let _ = tx.send(decode(&path, rate)); });
                self.loading = Some(rx); // a reading still going on for another clip is dropped
            }
        }
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(Ok(p)) => { self.pcm = Some(Arc::new(p)); self.loading = None; }
                Ok(Err(e)) => { self.problem = Some(Problem::NoSound(e)); self.loading = None; }
                Err(TryRecvError::Disconnected) => self.loading = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let wanted = if clip.is_some() { self.pcm.clone() } else { None };
        if let Ok(mut i) = self.shared.input.lock() { *i = (feed, wanted); }
        if self.problem != before { self.problem.clone() } else { None }
    }
}

/// The gains of the left and the right channel: the right has the left's while it has none of its own (Mac
/// SeatSound.levelR).
pub fn gains(volume: f64, volume_r: Option<f64>) -> (f32, f32) {
    let l = volume.clamp(0.0, 1.0);
    (l as f32, volume_r.map(|r| r.clamp(0.0, 1.0)).unwrap_or(l) as f32)
}

/// The right channel's own output, as the show names it: "system-default" is the system's output even when the left
/// has a device (Mac SeatSound.systemOutput).
pub const SYSTEM_OUTPUT: &str = "system-default";

/// Where L and R play when they go to different outputs (Mac Transport, #484): Some((left's device, right's device),
/// None = the system's output), else None (one stream plays both). `device_r` None = the same as the left.
pub fn split_outputs(device: Option<&str>, device_r: Option<&str>) -> Option<(Option<String>, Option<String>)> {
    let named = |d: Option<&str>| d.filter(|d| !d.is_empty() && *d != SYSTEM_OUTPUT).map(String::from);
    let right = device_r?;
    let (l, r) = (named(device), named(Some(right)));
    (l != r).then_some((l, r))
}

fn device_name(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|d| d.name().to_string())
}

/// The names of the sound outputs of this PC (for the seat's output menu).
pub fn output_names() -> Vec<String> {
    cpal::default_host().output_devices().map(|it| it.filter_map(|d| device_name(&d)).collect()).unwrap_or_default()
}

fn open(shared: Arc<Shared>, start: Instant, want: Option<&str>) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    // A device the seat names but this PC does not have: the default output (a show from another PC).
    let named = want.and_then(|w| host.output_devices().ok().and_then(|mut it| it.find(|d| device_name(d).as_deref() == Some(w))));
    let device = named.or_else(|| host.default_output_device()).ok_or("no output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, config.config(), shared, start),
        cpal::SampleFormat::I16 => build::<i16>(&device, config.config(), shared, start),
        cpal::SampleFormat::I32 => build::<i32>(&device, config.config(), shared, start),
        cpal::SampleFormat::U16 => build::<u16>(&device, config.config(), shared, start),
        f => Err(format!("sample format {f} is not supported")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, config.sample_rate()))
}

fn build<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: cpal::StreamConfig, shared: Arc<Shared>, start: Instant) -> Result<cpal::Stream, String> {
    let channels = (config.channels as usize).max(1);
    let rate = config.sample_rate;
    let (mut mixer, mut block) = (Mixer::default(), Vec::<(f32, f32)>::with_capacity(8192));
    let mut input: (Option<Feed>, Option<Arc<Pcm>>) = (None, None);
    let lost = shared.clone();
    device.build_output_stream(config, move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
        let now = start.elapsed().as_secs_f64();
        let t = info.timestamp();
        let delay = t.playback.saturating_duration_since(t.callback).as_secs_f64();
        // never waits for the player's loop: the last values go on
        if let Ok(i) = shared.input.try_lock() { input = i.clone(); }
        block.clear();
        block.resize(data.len() / channels, (0.0, 0.0));
        let mut sounding = false;
        if let (Some(feed), Some(pcm)) = (&input.0, &input.1) {
            // a sound read for another device's rate waits to be read again
            if pcm.rate == rate {
                let want = feed.wanted(now + delay);
                mixer.fill(&mut block, pcm, want, feed.span);
                let (gl, gr) = (f32::from_bits(shared.volume.load(Ordering::Relaxed)), f32::from_bits(shared.volume_r.load(Ordering::Relaxed)));
                if gl < 1.0 || gr < 1.0 { for f in block.iter_mut() { *f = (f.0 * gl, f.1 * gr); } }
                sounding = want.is_some();
            }
        }
        shared.error_ms.store(if sounding { (mixer.error * 1000.0) as f32 } else { f32::NAN }.to_bits(), Ordering::Relaxed);
        shared.delay_ms.store(((delay * 1000.0) as f32).to_bits(), Ordering::Relaxed);
        shared.jumps.store(mixer.jumps, Ordering::Relaxed);
        for (frame, (l, r)) in data.chunks_mut(channels).zip(block.iter()) {
            for (k, s) in frame.iter_mut().enumerate() {
                let v = if channels == 1 { (l + r) / 2.0 } else if k == 0 { *l } else if k == 1 { *r } else { 0.0 };
                *s = T::from_sample(v);
            }
        }
    }, move |e: cpal::Error| {
        if matches!(e.kind(), cpal::ErrorKind::StreamInvalidated | cpal::ErrorKind::DeviceNotAvailable) { lost.lost.store(true, Ordering::SeqCst); }
    }, None).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mac #483 / #484: L and R have their own volumes, and may go to two outputs.
    #[test]
    fn left_and_right_have_their_own_volume_and_output() {
        assert_eq!(gains(0.5, Some(1.0)), (0.5, 1.0));
        assert_eq!(gains(0.5, None), (0.5, 0.5), "no right volume: the left's");
        assert_eq!(gains(1.7, Some(-1.0)), (1.0, 0.0));
        // one stream while the right has no output of its own, or the same one
        assert_eq!(split_outputs(Some("HDMI"), None), None);
        assert_eq!(split_outputs(Some("HDMI"), Some("HDMI")), None);
        assert_eq!(split_outputs(None, Some(SYSTEM_OUTPUT)), None);
        // two: the left on its device, the right on another or on the system's output
        assert_eq!(split_outputs(Some("HDMI"), Some("USB")), Some((Some("HDMI".into()), Some("USB".into()))));
        assert_eq!(split_outputs(Some("HDMI"), Some(SYSTEM_OUTPUT)), Some((Some("HDMI".into()), None)));
        assert_eq!(split_outputs(None, Some("USB")), Some((None, Some("USB".into()))));
    }
    const RATE: u32 = 48_000;

    /// Sample k of the left channel holds k (so what is read says where it was read from).
    fn ramp(frames: usize) -> Pcm { Pcm { rate: RATE, samples: (0..frames).flat_map(|k| [(k % 30000) as i16, 0]).collect() } }
    fn read_at(o: (f32, f32)) -> f64 { o.0 as f64 * 32768.0 }

    #[test]
    fn it_reads_where_the_schedule_is_and_loops_with_it() {
        let pcm = ramp(RATE as usize / 2); // 0.5 s in a loop of 1 s
        let mut m = Mixer::default();
        let mut out = vec![(0.0, 0.0); 480];
        m.fill(&mut out, &pcm, Some(0.25), 1.0);
        assert!((read_at(out[479]) - 12479.0).abs() < 1.5, "{}", read_at(out[479]));
        assert_eq!(m.jumps, 0);
        // past the clip's end: silent until the loop starts again
        m.fill(&mut out, &pcm, Some(0.75), 1.0);
        assert!(out.iter().all(|o| *o == (0.0, 0.0)));
        // a block across the loop point reads the start again (frame 480 - 240 of the next loop)
        let mut m = Mixer::default();
        m.fill(&mut out, &pcm, Some(3.0 - 0.005), 1.0);
        assert!((read_at(out[479]) - 239.0).abs() < 1.5, "{}", read_at(out[479]));
    }

    #[test]
    fn stopped_is_silent_and_a_far_jump_is_followed_at_once() {
        let pcm = ramp(RATE as usize * 10);
        let mut m = Mixer::default();
        let mut out = vec![(0.0, 0.0); 480];
        m.fill(&mut out, &pcm, Some(0.1), 10.0);
        m.fill(&mut out, &pcm, None, 10.0);
        assert!(out.iter().all(|o| *o == (0.0, 0.0)));
        m.fill(&mut out, &pcm, Some(0.2), 10.0);
        m.fill(&mut out, &pcm, Some(5.0), 10.0);
        assert_eq!(m.jumps, 1);
        assert_eq!(m.error, 0.0);
        assert!(read_at(out[0]).abs() < 400.0, "it fades in after a jump");
    }

    /// A sound card 200 ppm fast and times that waver by 2 ms: the sound stays within 2 ms of the
    /// schedule without a jump.
    #[test]
    fn a_fast_sound_card_is_held_to_the_schedule() {
        let pcm = ramp(RATE as usize * 120);
        let mut m = Mixer::default();
        let mut out = vec![(0.0, 0.0); 480];
        let mut worst = 0.0f64;
        for n in 0..6000 {
            // 60 s: each block of 480 frames takes a little less than 10 ms
            let t = n as f64 * 480.0 / (RATE as f64 * 1.0002);
            let waver = if n % 2 == 0 { 0.001 } else { -0.001 };
            m.fill(&mut out, &pcm, Some(t + if n > 0 { waver } else { 0.0 }), 120.0);
            if n > 500 { worst = worst.max((m.cursor.unwrap() / RATE as f64 - 480.0 / RATE as f64 - t).abs()); }
        }
        assert_eq!(m.jumps, 0);
        assert!(worst < 0.002, "{worst}");
    }

    #[test]
    fn nothing_is_heard_before_the_scheduled_start_or_while_stopped() {
        let s = Schedule { epoch: 1, playing: true, anchor_host: 100.0, anchor_media: 2.0, cycle: None };
        let f = Feed { schedule: s.clone(), offset: 90.0, span: 10.0 };
        assert_eq!(f.wanted(9.0), None);
        assert_eq!(f.wanted(11.0), Some(3.0));
        let stopped = Feed { schedule: Schedule { playing: false, ..s }, ..f };
        assert_eq!(stopped.wanted(11.0), None);
    }

    /// A tone starting at 1.000 s in a movie is read at 1.000 s (needs ffmpeg).
    #[test]
    fn the_sound_is_read_in_place() {
        let file = std::env::temp_dir().join(format!("win-player-audio-test-{}.mp4", std::process::id()));
        let made = std::process::Command::new(crate::decoder::tool("ffmpeg")).args(["-hide_banner", "-loglevel", "error", "-y",
            "-f", "lavfi", "-i", "color=black:size=64x64:rate=30:duration=2",
            "-f", "lavfi", "-i", "aevalsrc='if(gte(t,1),0.5*sin(2*PI*1000*t),0)':s=44100:d=2",
            "-c:v", "libx264", "-c:a", "aac"]).arg(&file).status();
        if !made.map(|s| s.success()).unwrap_or(false) { return; }
        let pcm = decode(&file, RATE);
        let _ = std::fs::remove_file(&file);
        let pcm = pcm.unwrap();
        let onset = (0..pcm.frames()).find(|i| pcm.at(*i).0.abs() > 0.1).unwrap() as f64 / RATE as f64;
        assert!((onset - 1.0).abs() < 0.003, "{onset}");
    }
}
