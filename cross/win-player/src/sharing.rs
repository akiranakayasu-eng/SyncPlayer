//! Show sharing (docs/protocol.md "Show sharing", decided 2026-12-01): as the master this PC serves
//! its open show on TCP 47802 and names it in the beacon; as a follower it fetches the master's show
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

fn is_received(p: &std::path::Path) -> bool {
    p.parent().and_then(|d| d.file_name()).map(|n| n == "received").unwrap_or(false)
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
        m.sh = self.sharing.server.as_ref().and_then(|s| s.set(&id, &self.doc.to_string()));
    }

    /// As a follower: the followed master's beacon named its show.
    pub fn share_heard(&mut self, sh: Option<&ShowRef>, ip: IpAddr, now: f64) {
        if self.master.is_some() || self.args.local { return; }
        let Some(sh) = sh else { return };
        self.sharing.last_heard = Some(sh.rev.clone());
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
        let opened = std::fs::create_dir_all(path.parent().unwrap_or(&path)).map_err(|e| e.to_string())
            .and_then(|_| std::fs::write(&path, &bytes).map_err(|e| e.to_string()))
            .and_then(|_| {
                if self.sharing.own_folder.is_none() && !is_received(&self.path) { self.sharing.own_folder = self.path.parent().map(PathBuf::from); }
                crate::show::set_footage_folders(self.sharing.own_folder.iter().cloned().collect());
                Loaded::read(&path, None, self.args.w, self.args.h)
            });
        match opened {
            Ok(l) => {
                let first = self.sharing.have.is_none();
                self.sharing.have = Some(r.rev.clone());
                self.sharing.failed = None;
                self.take_show(l);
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
    }
}
