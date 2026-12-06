//! Show sharing (docs/protocol.md "Show sharing", decided 2026-12-01): as the master this PC serves
//! its open show on TCP 47802 (with the show's movies and masks, `GET /footage`) and names it in the beacon; as a follower it fetches the master's show
//! when its `rev` changes and opens it, with the movies looked up by name in the folder of this PC's
//! own show. This PC's own show file is never written by it.
use crate::{App, Loaded};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::mpsc;
use syncplayer_proto::share::{self, ShowRef, ShowServer, SHOW_PORT};

#[derive(Default)]
pub struct Sharing {
    /// Serving (while the master).
    server: Option<ShowServer>,
    /// The doc changed since it was last handed to the server.
    pub dirty: bool,
    /// The fetch under way.
    fetching: Option<mpsc::Receiver<Result<(ShowRef, Vec<u8>), String>>>,
    /// The master's show this PC has open (rev), if it has one open.
    pub have: Option<String>,
    /// A rev that could not be fetched or opened: not again until it changes or the time comes.
    failed: Option<(String, f64)>,
    next_fetch: f64,
    /// The rev the followed master announced last.
    last_heard: Option<String>,
    /// Where this PC's own show is (the movies of a received show are looked for there).
    pub own_folder: Option<PathBuf>,
}

/// Where a received show is kept: %APPDATA%\SyncPlayer\received\<id>.syncshow.
fn received_path(id: &str) -> PathBuf {
    let base = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SyncPlayer")).unwrap_or_else(crate::log_folder);
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(64).collect();
    base.join("received").join(format!("{}.syncshow", if safe.is_empty() { "show".into() } else { safe }))
}

pub fn is_received(p: &std::path::Path) -> bool {
    // Compared as the real folders: an opened show's path has been resolved, %APPDATA% has not.
    match (p.parent(), received_path("x").parent()) { (Some(a), Some(b)) => real(a) == real(b), _ => false }
}

/// The path as an opened show has it (main.rs Loaded::read): links resolved, and where Windows
/// really keeps this app's AppData when it keeps it elsewhere.
fn real(p: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(p).map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or_else(|_| p.to_path_buf())
}

/// The fetched bytes as they are kept: paths are cut to file names here too, so whatever answers
/// on the network cannot make this PC look at another place (a path to another machine, say).
fn safe_copy(bytes: &[u8]) -> Result<Vec<u8>, String> {
    std::str::from_utf8(bytes).ok().and_then(share::shareable).ok_or_else(|| "not a show".to_string())
}

/// The seat to stay in when a show arrives and none is remembered for it (AppModel.swift
/// receiveShow): in the same show this PC's seat by id, whatever it is called now; else the seat
/// of the same name. Gives its id and name there, and whether it is the same seat by id.
fn seat_to_keep(now: &serde_json::Value, id: &str, name: &str, received: &[u8]) -> Option<(String, String, bool)> {
    let mut new: serde_json::Value = serde_json::from_slice(received).ok()?;
    crate::edit::normalize(&mut new).ok();
    let same = now["id"].as_str().is_some() && now["id"] == new["id"];
    let seats = new["seats"].as_array()?;
    let by_id = seats.iter().find(|s| same && !id.is_empty() && s["id"] == id);
    let found = by_id.or_else(|| seats.iter().find(|s| s["name"] == name))?;
    Some((found["id"].as_str()?.to_string(), found["name"].as_str()?.to_string(), by_id.is_some()))
}

impl Sharing {
    /// The port followers ask on, while serving.
    pub fn port(&self) -> Option<u16> { self.server.as_ref().map(|s| s.port) }
    pub fn set_devices(&self, l: &syncplayer_proto::share::DeviceList) { if let Some(s) = &self.server { s.set_devices(l); } }
}

impl App {
    /// A show was opened here by hand or at start: its folder is where received shows find movies.
    pub fn note_own_show(&mut self) {
        if !is_received(&self.path) {
            self.sharing.own_folder = self.path.parent().map(PathBuf::from);
            self.sharing.have = None;
            crate::show::set_footage_folders(vec![]);
            // Opened by hand while following: keep it until the master's show changes again.
            if let Some(r) = self.sharing.last_heard.clone() { self.sharing.failed = Some((r, f64::INFINITY)); }
        }
    }

    /// As the master: start serving, and keep the beacon's `sh` up to date.
    pub fn share_tick(&mut self) {
        if !self.sync { self.sharing.server = None; return; }   // sync off: no TCP service
        let Some(m) = &mut self.master else {
            if self.sharing.server.is_some() { self.sharing.server = None; }
            return;
        };
        if self.sharing.server.is_none() {
            match ShowServer::start(SHOW_PORT) {
                Ok(s) => { self.sharing.server = Some(s); self.sharing.dirty = true; }
                Err(_) => { m.sh = None; return; } // port taken: followers keep their own shows
            }
        }
        if !self.sharing.dirty { return; }
        self.sharing.dirty = false;
        let id = self.doc["id"].as_str().map(String::from).unwrap_or_else(|| self.path.display().to_string());
        let footage = crate::getfootage::offered(&self.doc, &self.path);
        m.sh = self.sharing.server.as_ref().and_then(|s| { s.set_footage(footage); s.set(&id, &self.doc.to_string()) });
    }

    /// As a follower: the followed master's beacon named its show.
    pub fn share_heard(&mut self, sh: Option<&ShowRef>, ip: IpAddr, now: f64) {
        if self.master.is_some() || self.args.local { return; }
        let Some(sh) = sh else { return };
        self.sharing.last_heard = Some(sh.rev.clone());
        self.footage.addr = Some(SocketAddr::new(ip, sh.port));
        if self.sharing.have.as_deref() == Some(sh.rev.as_str()) || self.sharing.fetching.is_some() || now < self.sharing.next_fetch { return; }
        if let Some((rev, until)) = &self.sharing.failed { if *rev == sh.rev && now < *until { return; } }
        self.sharing.next_fetch = now + 1.0; // at most once a second
        let (tx, rx) = mpsc::channel();
        let r = sh.clone();
        std::thread::spawn(move || { let _ = tx.send(share::fetch(SocketAddr::new(ip, r.port), &r).map(|b| (r, b))); });
        self.sharing.fetching = Some(rx);
    }

    /// A fetch that finished: keep the copy and open it (the seat chosen for it before stays).
    pub fn share_poll(&mut self, now: f64) {
        if !self.sync { return; }
        let Some(rx) = &self.sharing.fetching else { return };
        let got = match rx.try_recv() {
            Ok(g) => g,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("fetch ended".into()),
        };
        self.sharing.fetching = None;
        if self.master.is_some() { return; }
        let (r, bytes) = match got {
            Ok(x) => x,
            Err(_) => { self.sharing.next_fetch = now + 2.0; return; } // retry after 2 s
        };
        let path = received_path(&r.id);
        let opened = safe_copy(&bytes)
            .and_then(|b| {
                std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| std::fs::write(&path, &b)).map_err(|e| e.to_string())?;
                Ok(b)
            })
            .and_then(|b| {
                // the seat is remembered under the same path as the opened show has
                let path = real(&path);
                if self.sharing.own_folder.is_none() && !is_received(&self.path) { self.sharing.own_folder = self.path.parent().map(PathBuf::from); }
                crate::show::set_footage_folders(crate::getfootage::folders(self.sharing.own_folder.as_ref()));
                // the seat chosen for this copy before, else the one this PC is in now
                let keep = if crate::memory::seat_for(&path).is_none() { seat_to_keep(&self.doc, &self.seat_id, &self.seat_name, &b) } else { None };
                // a seat taken only for its name is not remembered, as on the Mac
                if let (Some((id, name, true)), false, Some(true) | None) = (&keep, self.args.local, self.seat_chosen) { crate::memory::remember(&path, id, name); }
                Loaded::read(&path, keep.as_ref().map(|k| k.0.as_str()), self.args.w, self.args.h)
            });
        match opened {
            Ok(l) => {
                let first = self.sharing.have.is_none();
                self.sharing.have = Some(r.rev.clone());
                self.sharing.failed = None;
                // Another show than the one open: the master's seat for this PC counts again.
                if crate::seats::apply_assign_again(&self.doc, &l.doc) { self.last_assign = None; }
                self.take_show(l, true);
                if first {
                    let t = self.tr("マスターのショーを受け取って開きました", "Opened the master's show");
                    self.notify(t.into());
                }
            }
            Err(e) => {
                self.sharing.failed = Some((r.rev.clone(), now + 30.0));
                let t = format!("{}: {e}", self.tr("マスターのショーを開けませんでした", "Could not open the master's show"));
                self.notify(t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn received_files_are_named_by_show_id() {
        let p = received_path("A1-b_2/../x");
        assert_eq!(p.file_name().unwrap(), "A1-b_2____x.syncshow");
        assert!(is_received(&p));
        assert!(!is_received(std::path::Path::new("C:/shows/a.syncshow")));
        assert!(!is_received(std::path::Path::new("C:/shows/received/a.syncshow")));
    }

    #[test]
    fn a_received_show_keeps_only_file_names() {
        let got = safe_copy(br#"{"id":"S","clips":[{"id":"c","path":"\\\\other\\share\\a.mp4"}],"seats":[]}"#).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&got).unwrap();
        assert_eq!(v["clips"][0]["path"], "a.mp4");
        assert!(safe_copy(b"not a show").is_err());
    }

    /// A Screen moved to another seat on the master (Mac #133): the seat that arrives with it shows
    /// as many Screens as it has now, by their ids (the windows follow those, screens.rs).
    #[test]
    fn a_seat_that_gains_or_loses_a_screen_shows_that_many() {
        let screen = |id: &str| serde_json::json!({ "id": id, "name": id, "layers": [] });
        let show = |a: &[&str], b: &[&str]| serde_json::json!({ "id": "S", "clips": [ { "id": "c", "path": "not-there.mp4" } ], "seats": [
            { "id": "1", "name": "A", "outputs": a.iter().map(|i| screen(i)).collect::<Vec<_>>() },
            { "id": "2", "name": "B", "outputs": b.iter().map(|i| screen(i)).collect::<Vec<_>>() } ] });
        let shown = |doc: serde_json::Value| {
            let l = Loaded::build(PathBuf::from("x.syncshow"), doc, Some("B"), 640, 360).unwrap();
            let ids: Vec<String> = l.screens.iter().map(|s| s.id.clone()).collect();
            assert_eq!(l.layers.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), ids);
            ids
        };
        assert_eq!(shown(show(&["w", "x", "y"], &["z"])), ["z"]);
        let mut doc = show(&["w", "x", "y"], &["z"]);
        crate::edit::apply(&mut doc, &crate::edit::Change::MoveScreen { screen: "y".into(), seat: "2".into() }).unwrap();
        assert_eq!(shown(doc.clone()), ["z", "y"]);
        crate::edit::apply(&mut doc, &crate::edit::Change::MoveScreen { screen: "z".into(), seat: "1".into() }).unwrap();
        assert_eq!(shown(doc), ["y"]);
    }

    /// Another seat looked at (Mac #148/#173): its Screens and layers come too, windowless, while
    /// this seat's stay what plays; its own movies are not counted as this seat's.
    #[test]
    fn another_seat_s_screens_are_shown_beside_this_seat_s() {
        let doc = serde_json::json!({ "id": "S", "clips": [ { "id": "c", "path": "not-there.mp4" } ], "seats": [
            { "id": "1", "name": "A", "outputs": [ { "id": "a1", "name": "a1", "layers": [ { "id": "la", "clipID": "c" } ] } ] },
            { "id": "2", "name": "B", "outputs": [ { "id": "b1", "name": "b1", "layers": [ { "id": "lb", "clipID": "c" } ] }, { "id": "b2", "name": "b2", "layers": [] } ] } ] });
        let l = Loaded::build_viewing(PathBuf::from("x.syncshow"), doc.clone(), Some("A"), Some("2"), 640, 360).unwrap();
        assert_eq!(l.screens.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["a1"]);
        let o = l.other.as_ref().unwrap();
        assert_eq!((o.seat_name.as_str(), o.screens.iter().map(|s| s.id.as_str()).collect::<Vec<_>>()), ("B", vec!["b1", "b2"]));
        assert_eq!(o.outputs[0].layers[0].id, "lb");
        assert_eq!(l.layers.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["a1", "b1", "b2"]);
        // this PC's own seat asked for: nothing else
        assert!(Loaded::build_viewing(PathBuf::from("x.syncshow"), doc, Some("A"), Some("1"), 640, 360).unwrap().other.is_none());
    }

    #[test]
    fn the_seat_stays_when_the_same_show_comes_back() {
        let now = serde_json::json!({ "id": "S" });
        let new = br#"{"id":"S","clips":[],"seats":[{"id":"1","name":"A"},{"id":"2","name":"Left"},{"id":"3","name":"B"}]}"#;
        let kept = |now: &serde_json::Value, id: &str, name: &str| seat_to_keep(now, id, name, new);
        // renamed on the master (and another seat took the old name): still this seat
        assert_eq!(kept(&now, "2", "B"), Some(("2".into(), "Left".into(), true)));
        // the seat is gone: one of the same name, else none
        assert_eq!(kept(&now, "9", "A"), Some(("1".into(), "A".into(), false)));
        assert_eq!(kept(&now, "9", "C"), None);
        // another show: by name only
        assert_eq!(kept(&serde_json::json!({ "id": "T" }), "2", "B"), Some(("3".into(), "B".into(), false)));
    }
}
