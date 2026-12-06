//! Show sharing (docs/protocol.md, "Show sharing"): the master serves its open show on TCP 47802
//! (`GET /show`), and announces `sh` {id, rev, size, port} in its beacon; a follower whose copy has
//! another `rev` fetches it. The same server answers `GET /devices` and, for the footage of the show,
//! `GET /footage…` (serve_footage.rs). Only std is used (no HTTP or hash crates), so every OS port can copy it.
use crate::serve_footage::{self, Catalog};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SHOW_PORT: u16 = 47802;
/// Largest show that is served or accepted.
pub const MAX_SHOW: usize = 1 << 20;

/// What the beacon says about the master's show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShowRef {
    pub id: String,
    pub rev: String,
    pub size: u64,
    pub port: u16,
}

/// Largest device list that is served or accepted, and its most rows.
pub const MAX_DEVICES: usize = 64 * 1024;
pub const MAX_DEVICE_ROWS: usize = 200;

/// One machine in the master's list (docs/protocol.md "Device list"): the master first, then every
/// follower heard in the last 3 s, from its last ping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    #[serde(default)]
    pub ver: String,
    /// ms, the follower's own offset; none for the master
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub err: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceList {
    #[serde(default = "one")]
    pub v: u32,
    pub devices: Vec<DeviceInfo>,
}
fn one() -> u32 { 1 }

/// First 16 hex characters of the SHA-256 of the bytes.
pub fn rev_of(bytes: &[u8]) -> String {
    sha256(bytes)[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// The show as it is served: the same JSON with every movie and mask path cut to its file name.
pub fn shareable(show_json: &str) -> Option<Vec<u8>> {
    let mut v: Value = serde_json::from_str(show_json).ok()?;
    fn base(p: &str) -> String { p.rsplit(['/', '\\']).next().unwrap_or(p).to_string() }
    if let Some(clips) = v.get_mut("clips").and_then(Value::as_array_mut) {
        for c in clips {
            if let Some(p) = c.get("path").and_then(Value::as_str).map(base) { c["path"] = Value::String(p); }
        }
    }
    if let Some(seats) = v.get_mut("seats").and_then(Value::as_array_mut) {
        for s in seats {
            for o in s.get_mut("outputs").and_then(Value::as_array_mut).into_iter().flatten() {
                for l in o.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten() {
                    if let Some(p) = l.get("mask").and_then(Value::as_str).map(base) { l["mask"] = Value::String(p); }
                }
            }
        }
    }
    let out = serde_json::to_vec(&v).ok()?;
    (out.len() <= MAX_SHOW).then_some(out)
}

/// Serves the latest show bytes on TCP `port` until dropped.
pub struct ShowServer {
    current: Arc<Mutex<Option<(String, Vec<u8>)>>>, // (show id, bytes)
    devices: Arc<Mutex<Option<Vec<u8>>>>,           // the device list's JSON
    footage: Arc<Catalog>,
    stop: Arc<AtomicBool>,
    pub port: u16,
}

impl ShowServer {
    pub fn start(port: u16) -> std::io::Result<ShowServer> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let current: Arc<Mutex<Option<(String, Vec<u8>)>>> = Arc::new(Mutex::new(None));
        let devices: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let busy = Arc::new(AtomicUsize::new(0));
        let footage: Arc<Catalog> = Arc::default();
        let (cur, dev, foot, st) = (current.clone(), devices.clone(), footage.clone(), stop.clone());
        std::thread::spawn(move || {
            while !st.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((sock, _)) => {
                        if busy.load(Ordering::SeqCst) >= MAX_CONNECTIONS { continue; } // drop
                        busy.fetch_add(1, Ordering::SeqCst);
                        let (cur, dev, foot, busy) = (cur.clone(), dev.clone(), foot.clone(), busy.clone());
                        std::thread::spawn(move || {
                            if let Ok(sock) = crate::sp2_net::server(sock) { let _ = answer(sock, &cur, &dev, &foot); }
                            busy.fetch_sub(1, Ordering::SeqCst);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        });
        Ok(ShowServer { current, devices, footage, stop, port })
    }

    /// Sets the show to serve (the saved .syncshow text) and returns what the beacon should say,
    /// or None when it cannot be shared (not JSON, too big).
    pub fn set(&self, show_id: &str, show_json: &str) -> Option<ShowRef> {
        let bytes = shareable(show_json)?;
        let r = ShowRef { id: show_id.to_string(), rev: rev_of(&bytes), size: bytes.len() as u64, port: self.port };
        *self.current.lock().unwrap() = Some((show_id.to_string(), bytes));
        Some(r)
    }

    pub fn clear(&self) { *self.current.lock().unwrap() = None; }

    /// The footage on offer: (file name, file on this machine) of every movie and mask of the open show.
    pub fn set_footage(&self, files: Vec<(String, std::path::PathBuf)>) { self.footage.set(files); }

    /// Sets the device list `GET /devices` answers (cut to 200 rows).
    pub fn set_devices(&self, list: &DeviceList) {
        let mut l = list.clone();
        l.devices.truncate(MAX_DEVICE_ROWS);
        *self.devices.lock().unwrap() = serde_json::to_vec(&l).ok().filter(|b| b.len() <= MAX_DEVICES);
    }
}

impl Drop for ShowServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.footage.stop.store(true, Ordering::SeqCst);
    }
}

/// Time left until `end`, or a TimedOut error once it has passed (a socket timeout of 0 is refused).
fn left(end: Instant) -> std::io::Result<Duration> {
    let d = end.saturating_duration_since(Instant::now());
    if d < Duration::from_millis(1) { Err(std::io::ErrorKind::TimedOut.into()) } else { Ok(d) }
}

/// Reads with one deadline for the whole connection (not per read), so a slow peer cannot hold it.
fn read_until(sock: &mut TcpStream, end: Instant, out: &mut Vec<u8>, max: usize, done: impl Fn(&[u8]) -> bool) -> std::io::Result<()> {
    let mut buf = [0u8; 16 * 1024];
    while !done(&out[..]) && out.len() < max {
        sock.set_read_timeout(Some(left(end)?))?;
        let n = sock.read(&mut buf)?;
        if n == 0 { break; }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(())
}

/// Writes all of `data` before the deadline.
fn write_by(sock: &mut TcpStream, end: Instant, mut data: &[u8]) -> std::io::Result<()> {
    while !data.is_empty() {
        sock.set_write_timeout(Some(left(end)?))?;
        let n = sock.write(data)?;
        if n == 0 { return Err(std::io::ErrorKind::WriteZero.into()); }
        data = &data[n..];
    }
    Ok(())
}

/// A `/show` or `/devices` connection must be over within CONN_SECS (docs/protocol.md: the master
/// closes after 3 s); footage takes as long as it takes (serve_footage.rs).
const CONN_SECS: u64 = 3;
/// Connections at once: 4 may be footage downloads, and the rest still answers.
const MAX_CONNECTIONS: usize = 8;

fn answer(mut sock: TcpStream, cur: &Mutex<Option<(String, Vec<u8>)>>, dev: &Mutex<Option<Vec<u8>>>, footage: &Catalog) -> std::io::Result<()> {
    let end = Instant::now() + Duration::from_secs(CONN_SECS);
    sock.set_nonblocking(false)?;
    let mut req = Vec::new();
    let ended = |r: &[u8]| r.windows(4).any(|w| w == b"\r\n\r\n") || r.windows(2).any(|w| w == b"\n\n");
    read_until(&mut sock, end, &mut req, 4096, ended)?;
    let line = String::from_utf8_lossy(&req);
    let mut first = line.lines().next().unwrap_or("").split_whitespace();
    if let (Some(m @ ("GET" | "HEAD")), Some(target)) = (first.next(), first.next()) {
        if target == "/footage" || target.starts_with("/footage/") || target.starts_with("/footage?") {
            return serve_footage::answer(&mut sock, m, target, &line, footage);
        }
    }
    let is = |path: &str| line.starts_with(&format!("GET {path} ")) || line.starts_with(&format!("GET {path}\r")) || line.starts_with(&format!("GET {path}\n"));
    let body = if is("/show") { cur.lock().unwrap().as_ref().map(|(_, b)| b.clone()) }
        else if is("/devices") { dev.lock().unwrap().clone() } else { None };
    let mut out = Vec::new();
    match body {
        Some(b) => {
            out.extend_from_slice(format!("HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).as_bytes());
            out.extend_from_slice(&b);
        }
        None => out.extend_from_slice(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    }
    write_by(&mut sock, end, &out)?;
    sock.flush()
}

/// `GET path` from addr; the body (at most `max` bytes).
pub(crate) fn get(addr: SocketAddr, path: &str, max: usize) -> Result<Vec<u8>, String> {
    // One deadline for the whole fetch (as the Mac and iOS do), so a slow master cannot stall it.
    let end = Instant::now() + Duration::from_secs(5);
    let s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| e.to_string())?;
    let mut s = crate::sp2_net::client(s).map_err(|e| e.to_string())?;
    write_by(&mut s, end, format!("GET {path} HTTP/1.0\r\n\r\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    read_until(&mut s, end, &mut all, max + 4096, |_| false).map_err(|e| e.to_string())?;
    let body = parse_response(&all)?;
    if body.len() > max { return Err("too big".into()); }
    Ok(body.to_vec())
}

/// Fetches the master's device list (`dv` = the port its beacon names). Blocking, off the UI thread.
pub fn fetch_devices(master: SocketAddr, port: u16) -> Result<DeviceList, String> {
    let body = get(SocketAddr::new(master.ip(), port), "/devices", MAX_DEVICES)?;
    let mut l: DeviceList = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    l.devices.truncate(MAX_DEVICE_ROWS);
    Ok(l)
}

/// Fetches the show the beacon announced from the master at `master` (the beacon's source IP).
/// Checks size and rev. Blocking (up to about 3 s); call it off the UI thread.
pub fn fetch(master: SocketAddr, r: &ShowRef) -> Result<Vec<u8>, String> {
    if r.size as usize > MAX_SHOW { return Err("show too big".into()); }
    let body = get(SocketAddr::new(master.ip(), r.port), "/show", MAX_SHOW)?;
    if body.len() as u64 != r.size || rev_of(&body) != r.rev { return Err("show changed or damaged".into()); }
    Ok(body)
}

fn parse_response(all: &[u8]) -> Result<&[u8], String> {
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no header")?;
    let head = String::from_utf8_lossy(&all[..end]);
    if !head.starts_with("HTTP/1.0 200") && !head.starts_with("HTTP/1.1 200") { return Err(head.lines().next().unwrap_or("").to_string()); }
    Ok(&all[end + 4..])
}

/// SHA-256 (FIPS 180-4), small and dependency-free.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut s = Sha256::new();
    s.update(data);
    s.finish()
}

/// SHA-256 over pieces (a movie is hashed while it is read, never held whole in memory).
pub struct Sha256 { h: [u32; 8], buf: [u8; 64], used: usize, total: u64 }

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn compress(h: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for i in 0..16 { w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]); }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        hh = g; g = f; f = e; e = d.wrapping_add(t1); d = c; c = b; b = a; a = t1.wrapping_add(t2);
    }
    for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) { *x = x.wrapping_add(y); }
}

impl Sha256 {
    pub fn new() -> Sha256 {
        Sha256 { h: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], buf: [0; 64], used: 0, total: 0 }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total = self.total.wrapping_add(data.len() as u64);
        if self.used > 0 {
            let n = (64 - self.used).min(data.len());
            self.buf[self.used..self.used + n].copy_from_slice(&data[..n]);
            self.used += n;
            data = &data[n..];
            if self.used < 64 { return; }
            let block = self.buf;
            compress(&mut self.h, &block);
            self.used = 0;
        }
        let mut blocks = data.chunks_exact(64);
        for b in &mut blocks { compress(&mut self.h, b); }
        let rest = blocks.remainder();
        self.buf[..rest.len()].copy_from_slice(rest);
        self.used = rest.len();
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.total.wrapping_mul(8);
        let mut pad = vec![0x80u8];
        while (self.used + pad.len()) % 64 != 56 { pad.push(0); }
        pad.extend_from_slice(&bits.to_be_bytes());
        let total = self.total;
        self.update(&pad);
        self.total = total;
        let mut out = [0u8; 32];
        for (i, x) in self.h.iter().enumerate() { out[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes()); }
        out
    }
}

impl Default for Sha256 { fn default() -> Self { Sha256::new() } }

/// 64 lower-case hex characters.
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_values() {
        let hex = |b: [u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1000];
        assert_eq!(hex(sha256(&long)), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
        assert_eq!(rev_of(b"abc"), "ba7816bf8f01cfea");
        // in pieces of every awkward size, the same as at once
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 + 3) as u8).collect();
        for step in [1usize, 3, 55, 56, 57, 63, 64, 65, 200] {
            let mut s = Sha256::new();
            for c in data.chunks(step) { s.update(c); }
            assert_eq!(s.finish(), sha256(&data), "step {step}");
        }
        assert_eq!(super::hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn shareable_cuts_paths_to_names() {
        let s = r#"{"id":"S","clips":[{"id":"c1","path":"/Users/x/Movies/a.mp4"},{"id":"c2","path":"movies\\b.mov"}],
                    "seats":[{"id":"s1","name":"A","outputs":[{"layers":[{"clipID":"c1","mask":"/Users/x/m.png"}]}]}]}"#;
        let v: Value = serde_json::from_slice(&shareable(s).unwrap()).unwrap();
        assert_eq!(v["clips"][0]["path"], "a.mp4");
        assert_eq!(v["clips"][1]["path"], "b.mov");
        assert_eq!(v["seats"][0]["outputs"][0]["layers"][0]["mask"], "m.png");
        assert!(shareable("not json").is_none());
    }

    #[test]
    fn serve_and_fetch() {
        let srv = ShowServer::start(0).unwrap();
        let r = srv.set("S", r#"{"id":"S","clips":[],"seats":[]}"#).unwrap();
        let at: SocketAddr = ([127, 0, 0, 1], 9).into();
        let got = fetch(at, &r).unwrap();
        assert_eq!(rev_of(&got), r.rev);
        // A wrong rev (the show changed in between) is refused.
        let mut stale = r.clone();
        stale.rev = "0000000000000000".into();
        assert!(fetch(at, &stale).is_err());
        // Nothing open: 404.
        srv.clear();
        assert!(fetch(at, &r).is_err());
        // The device list: none yet, then what was set (as the Mac writes it).
        assert!(fetch_devices(at, srv.port).is_err());
        srv.set_devices(&DeviceList { v: 1, devices: vec![
            DeviceInfo { name: "M".into(), os: Some("win".into()), seat: Some("A".into()), ver: "0.1.0-win".into(), err: None, warn: None, master: Some(true) },
            DeviceInfo { name: "iPad .166".into(), os: Some("ios".into()), seat: Some("B".into()), ver: "0.2.2-ios".into(), err: Some(0.1), warn: None, master: None },
        ] });
        let l = fetch_devices(at, srv.port).unwrap();
        assert_eq!(l.devices.len(), 2);
        assert_eq!(l.devices[0].master, Some(true));
        // A Mac's list (Swift JSONEncoder: absent optionals left out) reads too.
        let mac: DeviceList = serde_json::from_str(r#"{"v":1,"devices":[{"name":"Pro","os":"mac","ver":"0.3.9","master":true},{"name":"W","ver":"0.1.0-win","err":0.2}]}"#).unwrap();
        assert_eq!(mac.devices[1].err, Some(0.2));
    }

    #[test]
    fn a_slow_client_is_closed_within_the_connection_deadline() {
        let srv = ShowServer::start(0).unwrap();
        srv.set("S", r#"{"id":"S","clips":[],"seats":[]}"#).unwrap();
        let mut c = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(6))).unwrap();
        let t = Instant::now();
        // A byte every 0.5 s never ends the request; the server must give up after about 3 s in all.
        let mut closed = false;
        for _ in 0..12 {
            if c.write_all(b"G").is_err() { closed = true; break; }
            std::thread::sleep(Duration::from_millis(500));
            if t.elapsed() > Duration::from_secs(5) { break; }
        }
        if !closed { let mut b = [0u8; 64]; closed = matches!(c.read(&mut b), Ok(0) | Err(_)); }
        assert!(closed && t.elapsed() < Duration::from_secs(6), "held for {:?}", t.elapsed());
        // A bare-LF request (as some tools send) is answered too.
        let mut c = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
        c.write_all(b"GET /show HTTP/1.0\n\n").unwrap();
        let mut all = Vec::new();
        c.read_to_end(&mut all).unwrap();
        assert!(all.starts_with(b"HTTP/1.0 200"));
    }
}
