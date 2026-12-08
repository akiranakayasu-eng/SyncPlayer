// Rust-side candidate: ffmpeg child process -> raw frames on a pipe (same shape as cross/win-player decoder.rs).
// Rust 側の候補: ffmpeg を子プロセスで起動し、生のコマをパイプで受ける（Windows の decoder.rs と同じ形）。
// usage: ff-bench <file> <width> <height> [--hw videotoolbox|none] [--pix nv12|rgba] [--loops N]
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Instant;

fn pct(v: &mut Vec<f64>, p: f64) -> f64 {
    if v.is_empty() { return 0.0; }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 * p) as usize).min(v.len() - 1)]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 { eprintln!("usage: ff-bench <file> <w> <h> [--hw X] [--pix X] [--loops N]"); std::process::exit(2); }
    let (file, w, h) = (&a[1], a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap());
    let opt = |k: &str, d: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned().unwrap_or(d.to_string());
    let hw = opt("--hw", "videotoolbox");
    let pix = opt("--pix", "nv12");
    let loops: usize = opt("--loops", "3").parse().unwrap();
    let fsize = match pix.as_str() { "nv12" => w * h * 3 / 2, "rgba" | "bgra" => w * h * 4, _ => panic!("pix") };
    let mut gaps = Vec::new();
    let (mut cold, mut seam, mut frames, mut total) = (0.0f64, 0.0f64, 0usize, 0.0f64);
    let mut per_loop = 0usize;
    for l in 0..loops {
        let t0 = Instant::now();
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error", "-nostdin"]);
        if hw != "none" { cmd.args(["-hwaccel", &hw]); }
        cmd.args(["-i", file, "-an", "-f", "rawvideo", "-pix_fmt", &pix, "-"]);
        let mut child = cmd.stdout(Stdio::piped()).spawn().expect("ffmpeg");
        let mut out = child.stdout.take().unwrap();
        let mut buf = vec![0u8; fsize];
        let mut last = Instant::now();
        let mut n = 0usize;
        while out.read_exact(&mut buf).is_ok() {
            let t = Instant::now();
            if n == 0 {
                let ms = t.duration_since(t0).as_secs_f64() * 1e3;
                if l == 0 { cold = ms } else { seam = seam.max(ms) }
            } else { gaps.push(t.duration_since(last).as_secs_f64() * 1e3); }
            last = t; n += 1;
        }
        let _ = child.wait();
        total += t0.elapsed().as_secs_f64();
        frames += n; if l == 0 { per_loop = n; }
    }
    let mx = gaps.iter().cloned().fold(0.0, f64::max);
    println!("{{\"engine\":\"ffmpeg-{}-{}\",\"file\":\"{}\",\"loops\":{},\"cold_ttff_ms\":{:.1},\"seam_ttff_ms\":{:.1},\"frames_per_loop\":{},\"decode_fps\":{:.1},\"gap_p50_ms\":{:.2},\"gap_p99_ms\":{:.2},\"gap_max_ms\":{:.2}}}",
        hw, pix, std::path::Path::new(file).file_name().unwrap().to_string_lossy(), loops, cold, seam, per_loop,
        frames as f64 / total, pct(&mut gaps.clone(), 0.5), pct(&mut gaps, 0.99), mx);
}
