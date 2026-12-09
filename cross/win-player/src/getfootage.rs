//! Footage sharing, follower side (docs/protocol.md "Footage sharing", decided 2026-12-02): while
//! this PC follows a master whose show it has received, a helper thread asks the master for its
//! list of movies and masks and brings what this PC lacks or has another copy of.
//!
//! - A file comes to `%APPDATA%\SyncPlayer\footage\<name>.part`, is checked (size and SHA-256 of
//!   the list), and only then gets a name: `<name>.new`, never the real name half written.
//! - A file this PC does not have is put in place at once (the show then opens it). A newer copy
//!   of a movie that is playing is fetched slowly (8 MB/s, the picture and the sync come first)
//!   and put in place at the next loop point: the movie's player stops, the file is swapped, the
//!   show is read again and the player starts at the schedule (a stall of about a second is fine).
//! - A file this PC already has (in the footage folder or next to its own show) is not fetched again.
//! - Nothing is ever deleted because the master does not list it.
use crate::{App, Loaded};
use serde_json::Value;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::SystemTime;
use syncplayer_proto::footage::{self as net, Failure, RemoteFile};

/// A movie that is playing is fetched at no more than this (bytes per second).
const SLOW: f64 = 8.0e6;
/// Free space left over after a file (spec: size + 1 GB must fit).
const RESERVE: u64 = 1 << 30;

#[derive(Default)]
struct Shared {
    /// File being fetched: name, bytes so far, size.
    progress: Option<(String, u64, u64)>,
    /// Names whose `<name>.new` is checked and waits to be put in place.
    ready: Vec<String>,
    /// A problem for the ping's `warn` (Japanese, as the Mac's).
    warn: Option<String>,
    /// Some file is still being hashed on the master.
    waiting: bool,
}

#[derive(Default)]
pub struct Footage {
    shared: Arc<Mutex<Shared>>,
    worker: Option<mpsc::Receiver<f64>>,
    stop: Arc<AtomicBool>,
    next_pass: f64,
    /// Where the followed master's footage is asked for: its address and the port of `sh`.
    pub addr: Option<SocketAddr>,
}

impl Footage {
    pub fn warn(&self) -> Option<String> { self.shared.lock().ok().and_then(|s| s.warn.clone()) }

    /// A line for the status text while something is on its way.
    pub fn status(&self) -> Option<String> {
        let s = self.shared.lock().ok()?;
        if let Some((n, got, size)) = &s.progress {
            return Some(format!("footage {n}  {:.0}%  ({:.0} / {:.0} MB)", 100.0 * *got as f64 / (*size).max(1) as f64, *got as f64 / 1e6, *size as f64 / 1e6));
        }
        if !s.ready.is_empty() { return Some(format!("footage waiting for the next loop: {}", s.ready.join(", "))); }
        s.waiting.then(|| "footage: the master is still preparing its list".to_string())
    }

    /// Stops what is going on (this PC is a master, or has another show).
    pub fn stop(&mut self) { self.stop.store(true, Ordering::SeqCst); }
}

/// Where fetched footage is kept: %APPDATA%\SyncPlayer\footage.
pub fn folder() -> PathBuf {
    crate::storage::base().join("footage")
}

/// The folders a received show looks for its movies in: the fetched footage first (it is the
/// master's), then next to this PC's own show.
pub fn folders(own: Option<&PathBuf>) -> Vec<PathBuf> {
    let mut v = vec![folder()];
    v.extend(own.cloned());
    v
}

fn base(p: &str) -> String { p.rsplit(['/', '\\']).next().unwrap_or(p).to_string() }

/// Every movie and mask path the show names (all seats), as written.
fn named(doc: &Value) -> Vec<String> {
    fn masks(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => for (k, x) in m {
                match (k.as_str(), x.as_str()) { ("mask", Some(s)) => out.push(s.to_string()), _ => masks(x, out) }
            },
            Value::Array(a) => for x in a { masks(x, out); },
            _ => {}
        }
    }
    let mut out: Vec<String> = doc["clips"].as_array().map(|a| a.iter().filter_map(|c| c["path"].as_str().map(String::from)).collect()).unwrap_or_default();
    masks(&doc["seats"], &mut out);
    masks(&doc["outputs"], &mut out);
    out
}

/// Every movie and mask file name the show uses (all seats).
pub fn wanted(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = named(doc).iter().map(|p| base(p)).collect();
    out.retain(|n| net::safe_name(n));
    let mut seen = vec![];
    out.retain(|n| { let k = n.to_lowercase(); if seen.contains(&k) { false } else { seen.push(k); true } });
    out
}

/// What this PC offers as the master: (name, file here) of every movie and mask of its open show.
/// A file that is not there yet is looked for next to the show, so it is offered once it arrives.
pub fn offered(doc: &Value, show: &Path) -> Vec<(String, PathBuf)> {
    let Ok(file) = crate::show::ShowFile::parse(&doc.to_string(), show) else { return vec![] };
    let mut out: Vec<(String, PathBuf)> = vec![];
    for p in named(doc) {
        let name = base(&p);
        if !net::safe_name(&name) || out.iter().any(|(n, _)| n.to_lowercase() == name.to_lowercase()) { continue; }
        let here = file.find(&p).unwrap_or_else(|| file.folder.join(&name));
        out.push((name, here));
    }
    out
}

/// SHA-256 of a file, kept while the file stays the same (a pass looks at every file again).
fn hash_of(path: &Path) -> Option<String> {
    static SEEN: Mutex<Option<HashMap<PathBuf, (u64, Option<SystemTime>, String)>>> = Mutex::new(None);
    let m = std::fs::metadata(path).ok()?;
    if !m.is_file() { return None; }
    let key = (m.len(), m.modified().ok());
    if let Ok(g) = SEEN.lock() {
        if let Some((l, t, h)) = g.as_ref().and_then(|g| g.get(path)) { if (*l, *t) == key { return Some(h.clone()); } }
    }
    let h = net::hash_file(path).ok()?;
    if let Ok(mut g) = SEEN.lock() { g.get_or_insert_with(HashMap::new).insert(path.to_path_buf(), (key.0, key.1, h.clone())); }
    Some(h)
}

fn is_copy(path: &Path, f: &RemoteFile, sha: &str) -> bool {
    std::fs::metadata(path).map(|m| m.is_file() && m.len() == f.size).unwrap_or(false) && hash_of(path).as_deref() == Some(sha)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
}

/// Free bytes for this user on the drive of `dir` (None when Windows does not say).
fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) } != 0).then_some(avail)
}

fn set(shared: &Mutex<Shared>, f: impl FnOnce(&mut Shared)) { if let Ok(mut s) = shared.lock() { f(&mut s); } }

/// One round with the master. Returns in how many seconds to ask again.
fn pass(addr: SocketAddr, names: Vec<String>, own: Option<PathBuf>, shared: &Mutex<Shared>, stop: &AtomicBool) -> f64 {
    let Ok(list) = net::list(addr) else { return 5.0 };
    let dir = folder();
    if std::fs::create_dir_all(&dir).is_err() { return 10.0; }
    let (mut retry, mut warn, mut waiting) = (5.0f64, None::<String>, false);
    for name in &names {
        if stop.load(Ordering::SeqCst) { return 5.0; }
        // not offered: the show's own "missing" report says it is not here
        let Some(rf) = list.iter().find(|f| f.name.eq_ignore_ascii_case(name)) else { continue };
        let Some(sha) = rf.sha256.clone() else { waiting = true; retry = 3.0; continue }; // the master is still hashing
        let (mine, pending) = (dir.join(&rf.name), dir.join(format!("{}.new", rf.name)));
        if is_copy(&mine, rf, &sha) { let _ = std::fs::remove_file(&pending); continue; }
        if is_copy(&pending, rf, &sha) { set(shared, |s| if !s.ready.contains(&rf.name) { s.ready.push(rf.name.clone()) }); continue; }
        let mut here = vec![mine.clone()];
        if let Some(o) = &own { here.extend([o.join(&rf.name), o.join("movies").join(&rf.name), o.join("masks").join(&rf.name)]); }
        if here.iter().any(|p| is_copy(p, rf, &sha)) { continue; }
        // a copy that is there (playing, maybe) is fetched slowly; nothing there, at full speed
        let slow = here.iter().any(|p| p.is_file());
        if let Some(free) = free_bytes(&dir) {
            if free < rf.size.saturating_add(RESERVE) { warn = Some(format!("容量不足: {}", rf.name)); continue; }
        }
        let size = rf.size;
        let result = net::download(addr, rf, &dir.join(format!("{}.part", rf.name)), &pending, slow.then_some(SLOW), &mut |got| {
            set(shared, |s| s.progress = Some((rf.name.clone(), got, size)));
            !stop.load(Ordering::SeqCst)
        });
        set(shared, |s| s.progress = None);
        match result {
            Ok(()) => set(shared, |s| if !s.ready.contains(&rf.name) { s.ready.push(rf.name.clone()) }),
            Err(Failure::Busy(s)) => { retry = s as f64; break; }
            Err(Failure::Corrupt) => { warn = Some(format!("素材が壊れている: {}", rf.name)); }
            Err(Failure::Cancelled) => return 5.0,
            Err(Failure::Gone) | Err(Failure::Other(_)) => { retry = 5.0; }
        }
    }
    set(shared, |s| { s.warn = warn; s.waiting = waiting; });
    retry
}

fn same_file_name(p: &Path, name: &str) -> bool {
    p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(name)).unwrap_or(false)
}

impl App {
    /// Called every tick. `seam`: a loop of the show has just begun.
    pub fn footage_tick(&mut self, now: f64, seam: bool) {
        let following = self.master.is_none() && !self.args.local && self.sync && self.sharing.have.is_some();
        if !following {
            if self.footage.worker.is_some() { self.footage.stop(); }
            return;
        }
        if let Some(rx) = &self.footage.worker {
            match rx.try_recv() {
                Ok(retry) => { self.footage.worker = None; self.footage.next_pass = now + retry; }
                Err(mpsc::TryRecvError::Disconnected) => { self.footage.worker = None; self.footage.next_pass = now + 5.0; }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        } else if now >= self.footage.next_pass {
            if let Some(addr) = self.footage.addr {
                let (tx, rx) = mpsc::channel();
                let shared = self.footage.shared.clone();
                let stop = Arc::new(AtomicBool::new(false));
                self.footage.stop = stop.clone();
                let (names, own) = (wanted(&self.doc), self.sharing.own_folder.clone());
                std::thread::spawn(move || { let r = pass(addr, names, own, &shared, &stop); let _ = tx.send(r); });
                self.footage.worker = Some(rx);
            }
        }
        self.footage_apply(seam);
    }

    /// Puts checked files in place: a file nothing plays at once, a movie that is playing at a loop point.
    fn footage_apply(&mut self, seam: bool) {
        let ready: Vec<String> = self.footage.shared.lock().map(|s| s.ready.clone()).unwrap_or_default();
        if ready.is_empty() { return; }
        let dir = folder();
        let playing = |c: &crate::clip::ClipPlayer, n: &str| same_file_name(&c.media.path, n);
        let due: Vec<String> = ready.into_iter().filter(|n| seam || !self.clips.iter().any(|c| playing(c, n.as_str()))).collect();
        if due.is_empty() { return; }
        // the players of these movies stop first: Windows does not replace a file that ffmpeg has open
        self.clips.retain(|c| !due.iter().any(|n| playing(c, n.as_str())));
        let mut done: Vec<String> = vec![];
        for n in &due {
            match std::fs::rename(dir.join(format!("{n}.new")), dir.join(n)) {
                Ok(()) => done.push(n.clone()),
                Err(_) => {} // still held by something: the next loop point tries again
            }
        }
        set(&self.footage.shared, |s| s.ready.retain(|n| !done.contains(n)));
        // read the show again: a movie that was missing is there, a replaced one starts at the schedule
        for a in &self.audio {
            if a.path.as_deref().map(|p| done.iter().any(|n| same_file_name(p, n))).unwrap_or(false) {
                for (_, v) in self.voices.iter_mut().filter(|(id, _)| id == &a.id || id.strip_suffix(crate::RIGHT_VOICE) == Some(a.id.as_str())) { v.forget(); }
            }
        }
        let seat = self.seat_name.clone();
        match Loaded::read(&self.path.clone(), Some(&seat), self.args.w, self.args.h) {
            Ok(l) => self.update_show(l),
            Err(e) => { let t = format!("{}: {e}", self.tr("素材を読み直せませんでした", "Could not read the show again")); self.notify(t); }
        }
        if !done.is_empty() {
            let t = format!("{}: {}", self.tr("素材を受け取りました", "Received footage"), done.join(", "));
            self.notify(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_a_show_needs_are_its_movies_and_masks() {
        let doc = serde_json::json!({
            "clips": [{ "id": "a", "path": "/Users/x/Movies/a.mp4" }, { "id": "b", "path": "movies\\B.mov" }, { "id": "c", "path": "../evil.mp4" }, { "id": "d", "path": "A.MP4" }],
            "seats": [{ "name": "A", "outputs": [{ "layers": [{ "clipID": "a", "mask": "/m/edge.png" }, { "clipID": "b" }] }] },
                      { "name": "B", "outputs": [{ "layers": [{ "mask": "C:\\x\\edge.png" }, { "mask": "other.png", "maskInvert": true }] }] }]
        });
        assert_eq!(wanted(&doc), ["a.mp4", "B.mov", "evil.mp4", "edge.png", "other.png"]);
    }

    #[test]
    fn the_master_offers_the_files_of_its_show_by_name() {
        let dir = std::env::temp_dir().join(format!("offered-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("movies")).unwrap();
        std::fs::create_dir_all(dir.join("masks")).unwrap();
        std::fs::write(dir.join("movies/a.mp4"), b"movie").unwrap();
        std::fs::write(dir.join("masks/edge.png"), b"mask").unwrap();
        std::fs::write(dir.join("other.mp4"), b"not in the show").unwrap();
        let doc = serde_json::json!({
            "clips": [{ "id": "a", "path": "/Users/x/Movies/a.mp4" }, { "id": "b", "path": "later.mov" }],
            "seats": [{ "name": "A", "outputs": [{ "layers": [{ "clipID": "a", "mask": "masks/edge.png" }] }] }]
        });
        let got = offered(&doc, &dir.join("s.syncshow"));
        assert_eq!(got.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["a.mp4", "later.mov", "edge.png"]);
        assert_eq!(std::fs::read(&got[0].1).unwrap(), b"movie");
        assert_eq!(got[1].1, dir.join("later.mov"));
        assert_eq!(std::fs::read(&got[2].1).unwrap(), b"mask");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fetched_footage_is_looked_for_before_the_own_folder() {
        let own = PathBuf::from("C:/shows");
        let f = folders(Some(&own));
        assert_eq!(f.len(), 2);
        assert_eq!(f[0], folder());
        assert_eq!(f[1], own);
        assert_eq!(folders(None).len(), 1);
    }

    #[test]
    fn the_status_says_what_is_going_on() {
        let f = Footage::default();
        assert_eq!(f.status(), None);
        set(&f.shared, |s| s.progress = Some(("a.mp4".into(), 50_000_000, 100_000_000)));
        assert!(f.status().unwrap().contains("50%"));
        set(&f.shared, |s| { s.progress = None; s.ready.push("a.mp4".into()); });
        assert!(f.status().unwrap().contains("next loop"));
    }

    #[test]
    fn a_file_is_a_copy_only_when_size_and_hash_agree() {
        let dir = std::env::temp_dir().join(format!("getfootage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.bin");
        std::fs::write(&p, b"abc").unwrap();
        let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let rf = RemoteFile { name: "a.bin".into(), size: 3, sha256: Some(sha.into()) };
        assert!(is_copy(&p, &rf, sha));
        assert!(!is_copy(&p, &RemoteFile { size: 4, ..rf.clone() }, sha));
        assert!(!is_copy(&p, &rf, &"0".repeat(64)));
        assert!(!is_copy(&dir.join("none.bin"), &rf, sha));
        // the same name with other bytes is read again, not taken from memory
        // (a new modified time, as a real copy has: two writes in the same clock tick keep the
        // old time on some file systems, and the cache keys on size + modified time)
        std::fs::write(&p, b"abd").unwrap();
        let later = std::fs::metadata(&p).unwrap().modified().unwrap() + std::time::Duration::from_secs(2);
        std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_modified(later).unwrap();
        assert!(!is_copy(&p, &rf, sha));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
