//! Footage sharing, follower side (docs/protocol.md "Footage sharing"): the master lists the movies
//! and masks of its open show (`GET /footage`) and hands each out on the same TCP port as the show
//! (`GET /footage/<name>`, with `Range`). This is the part every non-Mac follower copies: the list,
//! one file brought to `<name>.part` and checked against its SHA-256 before it gets its name.
//! Only std (and serde_json for the list). All of it blocks: call it off the UI thread.
use crate::share::{hex, Sha256};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

/// Largest list that is accepted, and its most files.
pub const MAX_LIST: usize = 256 * 1024;
pub const MAX_FILES: usize = 500;
/// A connection with no byte for this long is given up (the master closes after the same time).
const IDLE_SECS: u64 = 10;

/// One row of the master's list. `sha256` is absent while the master is still computing it.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteFile { pub name: String, pub size: u64, pub sha256: Option<String> }

/// Why a file did not arrive.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// The master has 4 transfers going: ask again after this many seconds.
    Busy(u64),
    /// The master no longer offers this name (the list is old).
    Gone,
    /// What came did not match the list (the partial file is deleted).
    Corrupt,
    /// The caller's progress function said stop (the partial file is kept).
    Cancelled,
    /// Anything else (network, disk). The partial file is kept, so the next try continues it.
    Other(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Busy(s) => write!(f, "master busy, again in {s} s"),
            Failure::Gone => write!(f, "master does not offer it"),
            Failure::Corrupt => write!(f, "damaged"),
            Failure::Cancelled => write!(f, "stopped"),
            Failure::Other(e) => write!(f, "{e}"),
        }
    }
}

/// A plain file name: no path, nothing hidden, nothing that Windows or a shell would read as more
/// than a name, and not one of this follower's own temporary endings.
pub fn safe_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 200 && !n.starts_with('.') && !n.ends_with(' ') && !n.ends_with('.')
        && !n.contains("..") && !n.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
        && !n.to_lowercase().ends_with(".part") && !n.to_lowercase().ends_with(".new")
}

/// The list as the master sent it; a name that is not plain, and a second file of one name, are left out.
pub fn parse_list(body: &[u8]) -> Result<Vec<RemoteFile>, String> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let rows = v["files"].as_array().ok_or("no files")?;
    let mut out: Vec<RemoteFile> = vec![];
    for r in rows.iter().take(MAX_FILES) {
        let (Some(name), Some(size)) = (r["name"].as_str(), r["size"].as_u64()) else { continue };
        if !safe_name(name) || out.iter().any(|f| f.name == name) { continue; }
        let sha256 = r["sha256"].as_str().filter(|h| h.len() == 64 && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))).map(String::from);
        out.push(RemoteFile { name: name.to_string(), size, sha256 });
    }
    Ok(out)
}

/// `GET /footage` from the master (the beacon's source address and `sh.port`).
pub fn list(master: SocketAddr) -> Result<Vec<RemoteFile>, String> {
    parse_list(&crate::share::get(master, "/footage", MAX_LIST)?)
}

/// SHA-256 of a file as 64 lower-case hex characters, read in pieces.
pub fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut s = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 { break; }
        s.update(&buf[..n]);
    }
    Ok(hex(&s.finish()))
}

fn encode(name: &str) -> String {
    name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// What the answer's first lines said.
#[derive(Debug, PartialEq)]
struct Head { status: u16, length: Option<u64>, range_from: Option<u64>, retry: Option<u64> }

fn parse_head(text: &str) -> Option<Head> {
    let mut lines = text.lines();
    let first = lines.next()?;
    let mut w = first.split_whitespace();
    if !w.next()?.starts_with("HTTP/1.") { return None; }
    let status: u16 = w.next()?.parse().ok()?;
    let mut h = Head { status, length: None, range_from: None, retry: None };
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match k.as_str() {
            "content-length" => h.length = v.parse().ok(),
            "content-range" => h.range_from = v.strip_prefix("bytes ").and_then(|r| r.split(['-', '/']).next()).and_then(|a| a.trim().parse().ok()),
            "retry-after" => h.retry = v.parse().ok(),
            _ => {}
        }
    }
    Some(h)
}

/// Brings `file` from the master to `part`, then (size and SHA-256 right) renames it to `dest`.
/// A `part` left by a break is continued with `Range`. `limit` is the most bytes per second to
/// take (the sync traffic and the picture on screen come first). `progress` gets the bytes this
/// file has now; it answers false to stop.
pub fn download(master: SocketAddr, file: &RemoteFile, part: &Path, dest: &Path, limit: Option<f64>, progress: &mut dyn FnMut(u64) -> bool) -> Result<(), Failure> {
    let other = |e: std::io::Error| Failure::Other(e.to_string());
    let Some(want) = file.sha256.as_deref() else { return Err(Failure::Other("no hash yet".into())) };
    if !safe_name(&file.name) { return Err(Failure::Other("bad name".into())); }
    let mut have = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if have > file.size { let _ = std::fs::remove_file(part); have = 0; }
    if have < file.size {
        let s = TcpStream::connect_timeout(&master, Duration::from_secs(3)).map_err(other)?;
        let mut s = crate::sp2_net::client(s).map_err(other)?;
        let idle = Some(Duration::from_secs(IDLE_SECS));
        s.set_read_timeout(idle).map_err(other)?;
        s.set_write_timeout(idle).map_err(other)?;
        let range = if have > 0 { format!("Range: bytes={have}-\r\n") } else { String::new() };
        s.write_all(format!("GET /footage/{} HTTP/1.0\r\n{range}\r\n", encode(&file.name)).as_bytes()).map_err(other)?;
        // the head, then whatever of the body came with it
        let mut buf = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        let end = loop {
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break p + 4; }
            if buf.len() > 16 * 1024 { return Err(Failure::Other("long header".into())); }
            let n = s.read(&mut chunk).map_err(other)?;
            if n == 0 { return Err(Failure::Other("closed".into())); }
            buf.extend_from_slice(&chunk[..n]);
        };
        let head = parse_head(&String::from_utf8_lossy(&buf[..end])).ok_or_else(|| Failure::Other("not HTTP".into()))?;
        match head.status {
            200 | 206 => {}
            503 => return Err(Failure::Busy(head.retry.unwrap_or(5).clamp(1, 60))),
            404 => return Err(Failure::Gone),
            416 => { let _ = std::fs::remove_file(part); return Err(Failure::Other("range refused, starting again".into())); }
            c => return Err(Failure::Other(format!("answer {c}"))),
        }
        // 200 to a Range request = the master sent it all: start the file again
        let from = if head.status == 206 { head.range_from.unwrap_or(u64::MAX) } else { 0 };
        if head.status == 206 && from != have { return Err(Failure::Other("wrong range".into())); }
        let mut out = if from == 0 {
            std::fs::File::create(part).map_err(other)?
        } else {
            std::fs::OpenOptions::new().append(true).open(part).map_err(other)?
        };
        let mut got = from;
        let remaining = file.size - from;
        if head.length.map(|l| l != remaining).unwrap_or(false) {
            // the file on the master is not the one listed: what we hold is of no use
            let _ = std::fs::remove_file(part);
            return Err(Failure::Corrupt);
        }
        let started = Instant::now();
        let mut taken = 0u64;
        let mut pending: Vec<u8> = buf[end..].to_vec();
        loop {
            if !pending.is_empty() {
                if got + pending.len() as u64 > file.size { let _ = std::fs::remove_file(part); return Err(Failure::Corrupt); }
                out.write_all(&pending).map_err(other)?;
                got += pending.len() as u64;
                taken += pending.len() as u64;
                pending.clear();
                if !progress(got) { return Err(Failure::Cancelled); }
                if let Some(l) = limit.filter(|l| *l > 0.0) {
                    let due = Duration::from_secs_f64(taken as f64 / l);
                    if let Some(wait) = due.checked_sub(started.elapsed()) { std::thread::sleep(wait.min(Duration::from_secs(2))); }
                }
            }
            if got >= file.size { break; }
            let n = s.read(&mut chunk).map_err(other)?;
            if n == 0 { break; }
            pending.extend_from_slice(&chunk[..n]);
        }
        out.flush().map_err(other)?;
        drop(out);
        if got < file.size { return Err(Failure::Other(format!("cut at {got} of {}", file.size))); }
    }
    let ok = std::fs::metadata(part).map(|m| m.len() == file.size).unwrap_or(false) && hash_file(part).map(|h| h == want).unwrap_or(false);
    if !ok { let _ = std::fs::remove_file(part); return Err(Failure::Corrupt); }
    std::fs::rename(part, dest).map_err(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn data(n: usize) -> Vec<u8> { (0..n).map(|i| ((i * 31 + i / 7) % 251) as u8).collect() }
    fn sha_of(d: &[u8]) -> String { hex(&crate::share::sha256(d)) }

    /// A master that answers `GET /footage/<name>` for one file, as the Mac master does.
    /// `mode`: 0 = right, 1 = 503, 2 = 404, 3 = the bytes differ from the listed hash, 4 = cuts the connection half way.
    fn serve(content: Vec<u8>, mode: u8) -> (SocketAddr, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let h = std::thread::spawn(move || {
            let mut seen = vec![];
            let (mut c, _) = l.accept().unwrap();
            let mut req = Vec::new();
            let mut b = [0u8; 1024];
            while !req.windows(4).any(|w| w == b"\r\n\r\n") { let n = c.read(&mut b).unwrap(); if n == 0 { break; } req.extend_from_slice(&b[..n]); }
            let text = String::from_utf8_lossy(&req).to_string();
            seen.push(text.lines().next().unwrap_or("").to_string());
            let from = text.lines().find_map(|l| l.strip_prefix("Range: bytes=").and_then(|r| r.trim_end_matches('-').parse::<usize>().ok())).unwrap_or(0);
            seen.push(format!("from {from}"));
            match mode {
                1 => { c.write_all(b"HTTP/1.0 503 Service Unavailable\r\nRetry-After: 7\r\nContent-Length: 0\r\n\r\n").unwrap(); }
                2 => { c.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n").unwrap(); }
                _ => {
                    let mut body = content[from..].to_vec();
                    if mode == 3 { if let Some(x) = body.first_mut() { *x ^= 0xff; } }
                    let head = if from > 0 {
                        format!("HTTP/1.0 206 Partial Content\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\nX-SHA256: x\r\n\r\n", content.len() - 1, content.len(), body.len())
                    } else { format!("HTTP/1.0 200 OK\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n\r\n", body.len()) };
                    c.write_all(head.as_bytes()).unwrap();
                    if mode == 4 { body.truncate(body.len() / 2); }
                    for piece in body.chunks(5000) { if c.write_all(piece).is_err() { break; } }
                }
            }
            seen
        });
        (addr, h)
    }

    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("footage-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn rf(name: &str, d: &[u8]) -> RemoteFile { RemoteFile { name: name.into(), size: d.len() as u64, sha256: Some(sha_of(d)) } }

    #[test]
    fn a_file_comes_whole_and_gets_its_name_only_after_the_check() {
        let d = data(300_000);
        let (addr, h) = serve(d.clone(), 0);
        let dir = scratch("whole");
        let (part, dest) = (dir.join("a b.mp4.part"), dir.join("a b.mp4"));
        let mut last = 0;
        download(addr, &rf("a b.mp4", &d), &part, &dest, None, &mut |n| { last = n; true }).unwrap();
        assert_eq!(last, 300_000);
        assert_eq!(std::fs::read(&dest).unwrap(), d);
        assert!(!part.exists());
        assert_eq!(h.join().unwrap()[0], "GET /footage/a%20b.mp4 HTTP/1.0");
    }

    #[test]
    fn a_break_is_continued_with_range() {
        let d = data(200_000);
        let (addr, h) = serve(d.clone(), 0);
        let dir = scratch("resume");
        let (part, dest) = (dir.join("m.mov.part"), dir.join("m.mov"));
        std::fs::write(&part, &d[..70_000]).unwrap();
        download(addr, &rf("m.mov", &d), &part, &dest, None, &mut |_| true).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), d);
        assert_eq!(h.join().unwrap()[1], "from 70000");
    }

    #[test]
    fn a_cut_connection_keeps_the_part_and_a_wrong_copy_is_thrown_away() {
        let d = data(100_000);
        let (addr, h) = serve(d.clone(), 4);
        let dir = scratch("cut");
        let (part, dest) = (dir.join("c.mp4.part"), dir.join("c.mp4"));
        let r = download(addr, &rf("c.mp4", &d), &part, &dest, None, &mut |_| true);
        assert!(matches!(r, Err(Failure::Other(_))), "{r:?}");
        h.join().unwrap();
        assert_eq!(std::fs::metadata(&part).unwrap().len(), 50_000);
        assert!(!dest.exists());
        // the rest comes next time
        let (addr, _h) = serve(d.clone(), 0);
        download(addr, &rf("c.mp4", &d), &part, &dest, None, &mut |_| true).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), d);
        // bytes that do not match the list: refused, nothing under the real name, part deleted
        let (addr, h) = serve(d.clone(), 3);
        let (part2, dest2) = (dir.join("w.mp4.part"), dir.join("w.mp4"));
        assert_eq!(download(addr, &rf("w.mp4", &d), &part2, &dest2, None, &mut |_| true), Err(Failure::Corrupt));
        h.join().unwrap();
        assert!(!part2.exists() && !dest2.exists());
    }

    #[test]
    fn busy_gone_and_no_hash_yet() {
        let d = data(1000);
        let dir = scratch("busy");
        let (part, dest) = (dir.join("b.mp4.part"), dir.join("b.mp4"));
        let (addr, h) = serve(d.clone(), 1);
        assert_eq!(download(addr, &rf("b.mp4", &d), &part, &dest, None, &mut |_| true), Err(Failure::Busy(7)));
        h.join().unwrap();
        let (addr, h) = serve(d.clone(), 2);
        assert_eq!(download(addr, &rf("b.mp4", &d), &part, &dest, None, &mut |_| true), Err(Failure::Gone));
        h.join().unwrap();
        let no_hash = RemoteFile { name: "b.mp4".into(), size: 1000, sha256: None };
        assert!(matches!(download(addr, &no_hash, &part, &dest, None, &mut |_| true), Err(Failure::Other(_))));
    }

    #[test]
    fn the_speed_limit_slows_a_file_down() {
        let d = data(200_000);
        let (addr, _h) = serve(d.clone(), 0);
        let dir = scratch("slow");
        let t = Instant::now();
        download(addr, &rf("s.mp4", &d), &dir.join("s.mp4.part"), &dir.join("s.mp4"), Some(400_000.0), &mut |_| true).unwrap();
        assert!(t.elapsed() >= Duration::from_millis(400), "{:?}", t.elapsed());
    }

    #[test]
    fn names_are_plain() {
        for ok in ["a.mp4", "ショー 1.mov", "mask-2.png"] { assert!(safe_name(ok), "{ok}"); }
        for bad in ["", "../a.mp4", "a/b.mp4", "a\\b.mp4", ".hidden", "C:x.mp4", "a.mp4.part", "a.NEW", "a\0.mp4", "x.mp4 ", "a:b"] { assert!(!safe_name(bad), "{bad:?}"); }
        assert_eq!(encode("a b/ショ.mp4"), "a%20b%2F%E3%82%B7%E3%83%A7.mp4");
    }

    #[test]
    fn the_list_is_read_with_and_without_hashes() {
        let l = parse_list(br#"{"v":1,"files":[{"name":"a.mp4","size":10,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"},
            {"name":"b.mp4","size":5},{"name":"../x","size":1},{"name":"a.mp4","size":99},{"name":"c.mp4","size":3,"sha256":"XYZ"}]}"#).unwrap();
        assert_eq!(l.iter().map(|f| (f.name.as_str(), f.size, f.sha256.is_some())).collect::<Vec<_>>(), [("a.mp4", 10, true), ("b.mp4", 5, false), ("c.mp4", 3, false)]);
        assert!(parse_list(b"nope").is_err());
    }

    #[test]
    fn answers_are_read() {
        let h = parse_head("HTTP/1.0 206 Partial Content\r\nContent-Range: bytes 100-199/200\r\nContent-Length: 100\r\n\r\n").unwrap();
        assert_eq!(h, Head { status: 206, length: Some(100), range_from: Some(100), retry: None });
        assert_eq!(parse_head("HTTP/1.0 503 x\r\nretry-after: 5\r\n").unwrap().retry, Some(5));
        assert!(parse_head("SSH-2.0").is_none());
    }
}
