//! Footage sharing, master side (docs/protocol.md "Footage sharing"): what the master offers (the
//! movies and masks of its open show, by file name) and the answers to `GET /footage` and
//! `GET /footage/<name>`. Served by `share::ShowServer` on the show-sharing port. The SHA-256 of
//! each file is computed in the background, gently. Only std (and serde_json for the list).
use crate::footage::safe_name;
use crate::share::{hex, Sha256};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// File downloads at once; one more gets 503 (the list, `/show` and `/devices` still answer).
pub const MAX_DOWNLOADS: usize = 4;
/// A send that makes no progress for this long ends the connection (there is no total limit).
const STALL_SECS: u64 = 10;
const CHUNK: usize = 64 * 1024;

type Stamp = (u64, Option<SystemTime>);

fn stamp(p: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(p).ok()?;
    m.is_file().then(|| (m.len(), m.modified().ok()))
}

#[derive(Default)]
struct Inner {
    /// (name, file on this machine), in the show's order.
    files: Vec<(String, PathBuf)>,
    hashes: HashMap<PathBuf, (Stamp, String)>,
    pending: Vec<PathBuf>,
    current: Option<PathBuf>,
    working: bool,
}

#[derive(Default)]
pub(crate) struct Catalog {
    inner: Arc<Mutex<Inner>>,
    /// The server is going away: hashing and sending end.
    pub(crate) stop: Arc<AtomicBool>,
    downloads: AtomicUsize,
}

struct Found { path: PathBuf, size: u64, sha256: Option<String> }

impl Catalog {
    /// The files to offer. A name that is not plain is left out; of two files with one name only
    /// the first is offered.
    pub(crate) fn set(&self, files: Vec<(String, PathBuf)>) {
        let mut list: Vec<(String, PathBuf)> = vec![];
        for (name, path) in files {
            if safe_name(&name) && !list.iter().any(|(n, _)| n.to_lowercase() == name.to_lowercase()) { list.push((name, path)); }
        }
        let paths: Vec<PathBuf> = list.iter().map(|(_, p)| p.clone()).collect();
        if let Ok(mut i) = self.inner.lock() {
            i.pending.retain(|p| paths.contains(p));
            i.files = list;
        }
        for p in &paths { self.look(p); }
    }

    /// The file as it is now, with its SHA-256 when that is known; if not, it is queued for hashing.
    fn look(&self, path: &Path) -> Option<(u64, Option<String>)> {
        let now = stamp(path)?;
        let mut i = self.inner.lock().ok()?;
        if let Some((at, h)) = i.hashes.get(path) { if *at == now { return Some((now.0, Some(h.clone()))); } }
        if i.current.as_deref() != Some(path) && !i.pending.iter().any(|p| p == path) { i.pending.push(path.to_path_buf()); }
        if !i.working && !i.pending.is_empty() {
            i.working = true;
            let (inner, stop) = (self.inner.clone(), self.stop.clone());
            std::thread::spawn(move || hash_pending(&inner, &stop));
        }
        Some((now.0, None))
    }

    fn find(&self, name: &str) -> Option<Found> {
        let path = self.inner.lock().ok()?.files.iter().find(|(n, _)| n == name).map(|(_, p)| p.clone())?;
        let (size, sha256) = self.look(&path)?;
        Some(Found { path, size, sha256 })
    }

    /// The answer of `GET /footage`.
    pub(crate) fn list_json(&self) -> Vec<u8> {
        let names: Vec<String> = self.inner.lock().map(|i| i.files.iter().map(|(n, _)| n.clone()).collect()).unwrap_or_default();
        let rows: Vec<serde_json::Value> = names.iter().filter_map(|n| {
            let f = self.find(n)?; // a file that is gone is not listed
            Some(match f.sha256 {
                Some(h) => serde_json::json!({ "name": n, "size": f.size, "sha256": h }),
                None => serde_json::json!({ "name": n, "size": f.size }),
            })
        }).collect();
        serde_json::json!({ "v": 1, "files": rows }).to_string().into_bytes()
    }
}

fn hash_pending(inner: &Mutex<Inner>, stop: &AtomicBool) {
    loop {
        let path = {
            let Ok(mut i) = inner.lock() else { return };
            if i.pending.is_empty() || stop.load(Ordering::SeqCst) { i.working = false; i.current = None; return; }
            let p = i.pending.remove(0);
            i.current = Some(p.clone());
            p
        };
        let before = stamp(&path);
        let sha = hash_gently(&path, stop);
        let Ok(mut i) = inner.lock() else { return };
        i.current = None;
        // a file that changed meanwhile gets no hash: the next look queues it again
        if let (Some(at), Some(h)) = (before, sha) { if stamp(&path) == Some(at) { i.hashes.insert(path, (at, h)); } }
    }
}

/// SHA-256 of the whole file, with a short pause after each megabyte so a playing movie is not disturbed.
fn hash_gently(path: &Path, stop: &AtomicBool) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut s = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if stop.load(Ordering::SeqCst) { return None; }
        let n = f.read(&mut buf).ok()?;
        if n == 0 { break; }
        s.update(&buf[..n]);
        std::thread::sleep(Duration::from_millis(1));
    }
    Some(hex(&s.finish()))
}

#[derive(Debug, PartialEq)]
enum Range { Whole, Bad, Part(u64, u64) }

/// `bytes=a-b`, `a-`, `-n`. Several ranges (or another unit) answer the whole file.
fn parse_range(value: Option<&str>, size: u64) -> Range {
    let Some(v) = value else { return Range::Whole };
    let Some(spec) = v.get(..6).filter(|p| p.eq_ignore_ascii_case("bytes=")).map(|_| v[6..].trim()) else { return Range::Whole };
    if spec.contains(',') { return Range::Whole; }
    let Some((a, b)) = spec.split_once('-') else { return Range::Bad };
    if a.is_empty() {
        return match b.parse::<u64>() { Ok(n) if n > 0 && size > 0 => Range::Part(size.saturating_sub(n), size - 1), _ => Range::Bad };
    }
    let Ok(start) = a.parse::<u64>() else { return Range::Bad };
    if start >= size { return Range::Bad; }
    let end = if b.is_empty() { size - 1 } else { match b.parse::<u64>() { Ok(e) => e.min(size - 1), Err(_) => return Range::Bad } };
    if end >= start { Range::Part(start, end) } else { Range::Bad }
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    request.lines().skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
}

fn send(sock: &mut TcpStream, status: &str, extra: &str, body: &[u8], head_only: bool) -> std::io::Result<()> {
    let h = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", body.len());
    sock.write_all(h.as_bytes())?;
    if !head_only { sock.write_all(body)?; }
    sock.flush()
}

/// Frees the download slot however the transfer ends.
struct Slot<'a>(&'a AtomicUsize);
impl Drop for Slot<'_> { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } }

/// One request for `/footage…` (`method` is GET or HEAD, `request` the whole header).
pub(crate) fn answer(sock: &mut TcpStream, method: &str, target: &str, request: &str, cat: &Catalog) -> std::io::Result<()> {
    sock.set_write_timeout(Some(Duration::from_secs(STALL_SECS)))?;
    let head_only = method == "HEAD";
    let path = target.split('?').next().unwrap_or(target);
    if path == "/footage" || path == "/footage/" {
        return send(sock, "200 OK", "Content-Type: application/json\r\n", &cat.list_json(), head_only);
    }
    let Some(f) = path.strip_prefix("/footage/").and_then(decode).and_then(|n| cat.find(&n)) else {
        return send(sock, "404 Not Found", "", b"", head_only);
    };
    let _slot = if head_only {
        None
    } else {
        let before = cat.downloads.fetch_add(1, Ordering::SeqCst);
        let slot = Slot(&cat.downloads);
        if before >= MAX_DOWNLOADS { return send(sock, "503 Service Unavailable", "Retry-After: 5\r\n", b"", false); }
        Some(slot)
    };
    let (status, start, length, mut extra) = match parse_range(header(request, "Range"), f.size) {
        Range::Whole => ("200 OK", 0, f.size, String::new()),
        Range::Bad => return send(sock, "416 Range Not Satisfiable", &format!("Content-Range: bytes */{}\r\n", f.size), b"", head_only),
        Range::Part(a, b) => ("206 Partial Content", a, b - a + 1, format!("Content-Range: bytes {a}-{b}/{}\r\n", f.size)),
    };
    if let Some(h) = &f.sha256 { extra.push_str(&format!("X-SHA256: {h}\r\n")); }
    let Ok(mut file) = std::fs::File::open(&f.path) else { return send(sock, "404 Not Found", "", b"", head_only) };
    file.seek(SeekFrom::Start(start))?;
    let h = format!("HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\n{extra}Connection: close\r\n\r\n");
    sock.write_all(h.as_bytes())?;
    if head_only { return sock.flush(); }
    let mut buf = vec![0u8; CHUNK];
    let mut left = length;
    while left > 0 && !cat.stop.load(Ordering::SeqCst) {
        let want = (CHUNK as u64).min(left) as usize;
        let n = file.read(&mut buf[..want])?;
        if n == 0 { break; } // the file got shorter: closing tells the follower
        sock.write_all(&buf[..n])?;
        left -= n as u64;
    }
    sock.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footage;
    use crate::share::ShowServer;
    use std::net::SocketAddr;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("serve-footage-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn data(n: usize) -> Vec<u8> { (0..n).map(|i| ((i * 31 + i / 7) % 251) as u8).collect() }

    /// The whole answer to a request: (header text, body).
    fn ask(at: SocketAddr, request: &str) -> (String, Vec<u8>) {
        let mut c = TcpStream::connect(at).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        c.write_all(request.as_bytes()).unwrap();
        let mut all = Vec::new();
        c.read_to_end(&mut all).unwrap();
        let p = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        (String::from_utf8_lossy(&all[..p]).to_string(), all[p..].to_vec())
    }

    fn hashed(at: SocketAddr, n: usize) -> Vec<footage::RemoteFile> {
        for _ in 0..200 {
            let l = footage::list(at).unwrap();
            if l.len() == n && l.iter().all(|f| f.sha256.is_some()) { return l; }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("not hashed");
    }

    #[test]
    fn ranges() {
        use Range::*;
        for (v, want) in [(None, Whole), (Some("bytes=0-"), Part(0, 99)), (Some("bytes=10-19"), Part(10, 19)), (Some("bytes=90-500"), Part(90, 99)),
            (Some("bytes=-5"), Part(95, 99)), (Some("bytes=-500"), Part(0, 99)), (Some("bytes=100-"), Bad), (Some("bytes=20-10"), Bad),
            (Some("bytes=-0"), Bad), (Some("bytes=a-"), Bad), (Some("bytes=5"), Bad), (Some("bytes=0-1,5-6"), Whole), (Some("lines=1-2"), Whole)] {
            assert_eq!(parse_range(v, 100), want, "{v:?}");
        }
        assert_eq!(parse_range(Some("bytes=0-"), 0), Bad);
        assert_eq!(decode("a%20%E3%82%B7.mp4").as_deref(), Some("a シ.mp4"));
        assert_eq!(decode("a%2"), None);
        assert_eq!(decode("a%+f"), None);
    }

    #[test]
    fn the_follower_gets_what_the_master_lists_and_nothing_else() {
        let dir = scratch("whole");
        let movie = data(1_500_000);
        std::fs::write(dir.join("a b ショ.mp4"), &movie).unwrap();
        std::fs::write(dir.join("m.png"), b"mask").unwrap();
        std::fs::write(dir.join("secret.txt"), b"not in the show").unwrap();
        let srv = ShowServer::start(0).unwrap();
        let at: SocketAddr = ([127, 0, 0, 1], srv.port).into();
        // nothing offered yet
        assert_eq!(footage::list(at).unwrap(), []);
        srv.set_footage(vec![
            ("a b ショ.mp4".into(), dir.join("a b ショ.mp4")),
            ("m.png".into(), dir.join("m.png")),
            ("M.PNG".into(), dir.join("secret.txt")),
            ("gone.mov".into(), dir.join("gone.mov")),
            ("../x".into(), dir.join("secret.txt")),
        ]);
        let l = hashed(at, 2);
        assert_eq!(l.iter().map(|f| (f.name.as_str(), f.size)).collect::<Vec<_>>(), [("a b ショ.mp4", 1_500_000), ("m.png", 4)]);
        // the follower's own code brings it, and its SHA-256 agrees
        let out = scratch("whole-out");
        footage::download(at, &l[0], &out.join("x.part"), &out.join("x"), None, &mut |_| true).unwrap();
        assert_eq!(std::fs::read(out.join("x")).unwrap(), movie);
        // and continues a part
        std::fs::write(out.join("y.part"), &movie[..400_000]).unwrap();
        let mut first = None;
        footage::download(at, &l[0], &out.join("y.part"), &out.join("y"), None, &mut |n| { first.get_or_insert(n); true }).unwrap();
        assert!(first.unwrap() > 400_000);
        assert_eq!(std::fs::read(out.join("y")).unwrap(), movie);
        // only those names, no paths
        for bad in ["/footage/secret.txt", "/footage/..%2Fsecret.txt", "/footage/gone.mov", "/footage/M.PNG", "/footage/%zz"] {
            assert!(ask(at, &format!("GET {bad} HTTP/1.0\r\n\r\n")).0.starts_with("HTTP/1.1 404"), "{bad}");
        }
    }

    #[test]
    fn head_range_and_the_headers() {
        let dir = scratch("head");
        std::fs::write(dir.join("m.png"), b"0123456789").unwrap();
        let srv = ShowServer::start(0).unwrap();
        srv.set_footage(vec![("m.png".into(), dir.join("m.png"))]);
        let at: SocketAddr = ([127, 0, 0, 1], srv.port).into();
        let sha = hashed(at, 1)[0].sha256.clone().unwrap();
        let (h, b) = ask(at, "HEAD /footage/m.png HTTP/1.0\r\n\r\n");
        assert!(h.starts_with("HTTP/1.1 200") && h.contains("Content-Length: 10\r\n") && h.contains("Accept-Ranges: bytes") && h.contains(&sha) && h.contains("Connection: close"), "{h}");
        assert!(b.is_empty());
        let (h, b) = ask(at, "GET /footage/m.png HTTP/1.1\r\nrange: bytes=2-4\r\n\r\n");
        assert!(h.starts_with("HTTP/1.1 206") && h.contains("Content-Range: bytes 2-4/10\r\n") && h.contains("Content-Length: 3\r\n"), "{h}");
        assert_eq!(b, b"234");
        assert_eq!(ask(at, "GET /footage/m.png HTTP/1.0\r\nRange: bytes=-2\r\n\r\n").1, b"89");
        let (h, b) = ask(at, "GET /footage/m.png HTTP/1.0\r\nRange: bytes=10-\r\n\r\n");
        assert!(h.starts_with("HTTP/1.1 416") && h.contains("Content-Range: bytes */10\r\n") && b.is_empty(), "{h}");
        let (h, b) = ask(at, "HEAD /footage HTTP/1.0\r\n\r\n");
        assert!(h.starts_with("HTTP/1.1 200") && h.contains("application/json") && b.is_empty(), "{h}");
        // a file changed on the master is listed with its new hash, never the old one
        std::fs::write(dir.join("m.png"), b"abc").unwrap();
        let l = footage::list(at).unwrap();
        assert!(l[0].size == 3 && l[0].sha256.as_deref() != Some(sha.as_str()), "{l:?}");
        assert_eq!(hashed(at, 1)[0].sha256.as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }

    #[test]
    fn a_fifth_download_is_told_to_wait_while_the_rest_still_answers() {
        let dir = scratch("busy");
        // larger than what Windows buffers for a reader that does not read
        std::fs::write(dir.join("big.mp4"), vec![7u8; 32 << 20]).unwrap();
        let srv = ShowServer::start(0).unwrap();
        srv.set("S", r#"{"id":"S","clips":[],"seats":[]}"#).unwrap();
        srv.set_footage(vec![("big.mp4".into(), dir.join("big.mp4"))]);
        let at: SocketAddr = ([127, 0, 0, 1], srv.port).into();
        let held: Vec<TcpStream> = (0..MAX_DOWNLOADS).map(|_| {
            let mut c = TcpStream::connect(at).unwrap();
            c.write_all(b"GET /footage/big.mp4 HTTP/1.0\r\n\r\n").unwrap();
            let mut b = [0u8; 12];
            c.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"HTTP/1.1 200");
            c
        }).collect();
        let (h, _) = ask(at, "GET /footage/big.mp4 HTTP/1.0\r\n\r\n");
        assert!(h.starts_with("HTTP/1.1 503") && h.contains("Retry-After: 5"), "{h}");
        assert!(ask(at, "GET /show HTTP/1.0\r\n\r\n").0.starts_with("HTTP/1.0 200"));
        assert_eq!(footage::list(at).unwrap().len(), 1);
        assert!(ask(at, "HEAD /footage/big.mp4 HTTP/1.0\r\n\r\n").0.starts_with("HTTP/1.1 200"));
        // a slot comes free when one ends
        drop(held);
        for _ in 0..100 {
            let mut c = TcpStream::connect(at).unwrap();
            c.write_all(b"GET /footage/big.mp4 HTTP/1.0\r\nRange: bytes=0-0\r\n\r\n").unwrap();
            let mut b = [0u8; 12];
            c.read_exact(&mut b).unwrap();
            if &b == b"HTTP/1.1 206" { return; }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no slot came free");
    }
}
