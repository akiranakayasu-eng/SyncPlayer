//! The open show's file in the running player: changes are written to it half a second after the
//! last one, as the Mac writes the opened .syncshow (AppModel.swift scheduleSave :513, saveNow :520),
//! after a copy of the file as it was has been put in %APPDATA%\SyncPlayer\backups.
use crate::edit::{self, Change};
use crate::{decoder, panels, App, Loaded};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const AFTER: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Store {
    /// The show as last read from or written to the file.
    pub base: Value,
    /// When the next write is due.
    due: Option<Instant>,
    backed_up: HashSet<PathBuf>,
    pub history: edit::History,
}

impl Store {
    pub fn new(base: Value) -> Store { Store { base, ..Default::default() } }
    /// Another show or seat: undo starts again from here.
    pub fn restart(&mut self, base: Value) {
        self.base = base;
        self.due = None;
        self.history = Default::default();
    }
}

pub fn backups_folder() -> Option<PathBuf> {
    Some(crate::storage::base().join("backups"))
}

impl App {
    /// One change made on this PC: applied, remembered for undo, and written soon.
    pub fn change(&mut self, c: Change) {
        let before = self.doc.clone();
        let mut after = self.doc.clone();
        if let Err(e) = edit::apply(&mut after, &c) { let t = format!("{}: {e}", self.tr("できませんでした", "Not done")); return self.notify(t); }
        if after == before { return; }
        self.did_change(&c);
        if self.set_doc(after) { self.store.history.record(before, &edit::step_name(&c), Instant::now()); }
    }

    /// Shows `doc` and plans its writing. Movies that stay keep playing. false: it could not be shown.
    pub fn set_doc(&mut self, doc: Value) -> bool {
        // This PC's seat by id: renamed, it goes on under its new name; removed, the first one.
        let seats = doc["seats"].as_array();
        let id = seats.and_then(|a| a.iter().find(|s| s["id"] == self.seat_id.as_str()).or_else(|| a.first())).and_then(|s| s["id"].as_str()).map(String::from);
        // the seat looked at stays while it is there (Mac #173)
        let view = self.other.as_ref().map(|o| o.seat_id.clone());
        match Loaded::build_viewing(self.path.clone(), doc, id.as_deref(), view.as_deref(), self.args.w, self.args.h) {
            Ok(l) => {
                self.update_show(l);
                self.store.due = Some(Instant::now() + AFTER);
                true
            }
            Err(e) => { let t = format!("{}: {e}", self.tr("できませんでした", "Not done")); self.notify(t); false }
        }
    }

    /// Shows and edits another seat's Screens here (None or this PC's seat: its own again), while
    /// this PC goes on playing its own seat (Mac #148/#173). Nothing is written.
    pub fn view_seat(&mut self, id: Option<String>) {
        let id = id.filter(|i| *i != self.seat_id);
        if id == self.other.as_ref().map(|o| o.seat_id.clone()) { return; }
        let own = self.seat_id.clone();
        match Loaded::build_viewing(self.path.clone(), self.doc.clone(), Some(&own), id.as_deref(), self.args.w, self.args.h) {
            Ok(l) => {
                self.update_show(l);
                self.selected = self.shown_screens().first().map(|s| s.id.clone()).unwrap_or_default();
                (self.handle, self.handle_drag, self.cut_path_on, self.cut_drag) = (0, None, false, None);
                self.cut_picks.clear();
                let t = match &self.other {
                    Some(o) => if self.prefs.japanese { format!("Seat「{}」の Screen を編集します（再生はこの PC の Seat のまま）", o.seat_name) } else { format!("Editing seat \"{}\"'s screens (this PC keeps playing its own seat)", o.seat_name) },
                    None => self.tr("この PC の Seat に戻りました", "Back to this PC's seat"),
                };
                self.notify(t);
            }
            Err(e) => { let t = format!("{}: {e}", self.tr("できませんでした", "Not done")); self.notify(t); }
        }
    }

    pub fn undo(&mut self, redo: bool) {
        let now = self.doc.clone();
        let next = if redo { self.store.history.redo(&now) } else { self.store.history.undo(&now) };
        match next {
            Some(d) => if self.set_doc(d) {
                let t = if redo { self.tr("やり直しました", "Redone") } else { self.tr("1 つ前に戻しました（Ctrl+Shift+Z でやり直す）", "Undone (Ctrl+Shift+Z to redo)") };
                self.notify(t);
            },
            None => {
                let t = if redo { self.tr("やり直すものがありません", "Nothing to redo") } else { self.tr("これより前には戻せません", "Nothing more to undo") };
                self.notify(t);
            }
        }
    }

    /// A change that follows by itself (the loop following a clip's length): saved, not an undo step.
    pub fn set_quietly(&mut self, doc: Value) {
        self.doc = doc;
        self.store.due = Some(Instant::now() + AFTER);
    }

    pub fn save_when_due(&mut self) {
        if self.store.due.map(|t| Instant::now() >= t).unwrap_or(false) { self.save_now(); }
    }

    /// Writes the changes not yet written.
    pub fn save_now(&mut self) {
        if self.store.due.take().is_none() || self.args.no_save { return; }
        let path = self.path.clone();
        // Changed elsewhere since this PC read or wrote it: keep the other seats' changes.
        let mut doc = self.doc.clone();
        if let Ok(mut disk) = edit::read(&path) {
            if edit::normalize(&mut disk).is_ok() && disk["id"] == doc["id"] {
                // by id: this PC's seat may have another name here or in the file
                let mine = edit::for_file(&doc, &self.seat_id);
                if edit::for_file(&self.store.base, &self.seat_id) != edit::for_file(&disk, &self.seat_id) && disk != mine {
                    doc = edit::merge_from_disk(&self.store.base, &doc, &disk, &self.seat_id);
                }
            }
        }
        if !self.store.backed_up.contains(&path) && path.is_file() {
            // No copy, no writing: the file as it was must not be lost.
            match backups_folder().ok_or("no APPDATA".to_string()).and_then(|b| edit::back_up(&path, &b)) {
                Ok(_) => { self.store.backed_up.insert(path.clone()); }
                Err(e) => { let t = format!("{}: {e}", self.tr("控えを作れないので書いていません", "Not written: no backup could be made")); return self.notify(t); }
            }
        }
        match edit::write(&path, &edit::for_file(&doc, &self.seat_id)) {
            Ok(()) => {
                if doc != self.doc { let d = doc.clone(); self.set_doc(d); self.store.due = None; }
                self.store.base = doc;
            }
            Err(e) => { let t = format!("{}: {e}", self.tr("ショーのファイルに書けません", "Can't write the show file")); self.notify(t); }
        }
    }

    /// Writes the show under another name and goes on with that file (Ctrl+S; the Mac's ⌘S).
    pub fn save_as(&mut self, mut to: PathBuf) {
        if to.extension().map(|e| !e.eq_ignore_ascii_case("syncshow")).unwrap_or(true) { to.set_extension("syncshow"); }
        self.save_now(); // the file open until now keeps what was done to it
        let mut doc = self.doc.clone();
        let folder = to.parent().map(Path::to_path_buf).unwrap_or_default();
        if self.path.parent() != Some(folder.as_path()) {
            // In another folder: movies and masks must still be found from there.
            if let Ok(sh) = crate::show::ShowFile::parse(&doc.to_string(), &self.path) {
                edit::repath(&mut doc, |p| sh.find(p), &folder);
            }
        }
        let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match edit::write(&to, &edit::for_file(&doc, &self.seat_id)) {
            Ok(()) => {
                self.path = to;
                self.store.base = doc.clone();
                self.set_doc(doc);
                self.store.due = None;
                self.store.backed_up.insert(self.path.clone()); // just made here
                if !self.args.local {
                    crate::memory::remember_show(&self.path);
                    if self.seat_chosen != Some(false) { crate::memory::remember(&self.path, &self.seat_id, &self.seat_name); }
                }
                let t = format!("{}: {name}", self.tr("保存", "Saved"));
                self.notify(t);
            }
            Err(e) => { let t = format!("{}: {e}", self.tr("保存できませんでした", "Could not save")); self.notify(t); }
        }
    }

    /// A copy of the show in use, in %APPDATA%\SyncPlayer\backups, before something that cannot be taken
    /// back (Mac #209 backUpShow): `tag`-<seconds>.syncshow.
    fn keep_copy(&self, tag: &str) -> Result<PathBuf, String> {
        let dir = backups_folder().unwrap_or_else(|| std::env::temp_dir().join("SyncPlayer").join("backups"));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let to = dir.join(format!("{tag}-{secs}.syncshow"));
        edit::write(&to, &self.doc)?;
        Ok(to)
    }

    /// Clear This Show (Mac #209): layers, Slices, seat settings and sounds go, the Footage stays; one undo step.
    pub fn clear_show(&mut self) {
        if let Err(e) = self.keep_copy("before-clear") { let t = format!("{}: {e}", self.tr("控えを作れないのでクリアしていません", "Not cleared: no copy could be kept")); return self.notify(t); }
        self.view_seat(None);
        let seat = self.seat_id.clone();
        self.change(Change::ClearShow { seat });
        self.selected = self.shown_screens().first().map(|s| s.id.clone()).unwrap_or_default();
        let t = self.tr("クリアしました（Ctrl+Z で元に戻す）", "Cleared (Ctrl+Z to undo)");
        self.notify(t);
    }

    /// New Show (Mac #209): an empty show in its own file (%APPDATA%\SyncPlayer\shows); the show in use is
    /// written, kept as a copy, and its file is left as it is. Undo starts again from here.
    pub fn new_show(&mut self) {
        self.save_now();
        if let Err(e) = self.keep_copy("before-new") { let t = format!("{}: {e}", self.tr("控えを作れないので新規にしていません", "No new show: no copy could be kept")); return self.notify(t); }
        self.view_seat(None);
        let doc = edit::emptied(&self.doc, &self.seat_id, false);
        let dir = crate::storage::base().join("shows");
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let to = dir.join(format!("new-{secs}.syncshow"));
        match std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display())).and_then(|_| edit::write(&to, &doc)) {
            Ok(()) => {
                self.path = to;
                self.store.restart(doc.clone());
                self.store.backed_up.insert(self.path.clone()); // made here
                self.set_doc(doc);
                self.store.due = None;
                self.selected = self.shown_screens().first().map(|s| s.id.clone()).unwrap_or_default();
                if !self.args.local {
                    crate::memory::remember_show(&self.path);
                    if self.seat_chosen != Some(false) { crate::memory::remember(&self.path, &self.seat_id, &self.seat_name); }
                }
                // A new show starts as No-Sync (Mac #431, Akira 2026-12-08); the saved passphrase stays, so Sync can be
                // chosen again in Sync Settings. Also replaces --sync given at launch, as choosing No-Sync does.
                let was_sync = crate::sync_wanted(&self.args, &self.prefs);
                if was_sync {
                    self.prefs.sync = false; crate::control::save_prefs(&self.prefs);
                    (self.args.sync, self.args.master, self.args.follower) = (Some(false), false, false);
                    self.apply_sync();
                }
                let t = if was_sync { self.tr("新規ショーを作りました（Sync は No-Sync に戻しました）", "Made a new show (Sync is back to No-Sync)") }
                    else { self.tr("新規ショーを作りました", "Made a new show") };
                self.notify(t);
            }
            Err(e) => { let t = format!("{}: {e}", self.tr("新規ショーを作れませんでした", "Could not make a new show")); self.notify(t); }
        }
    }

    /// Movies chosen in the file dialog: added (each with a layer), or put in place of `replace`.
    pub fn take_movies(&mut self, files: Vec<PathBuf>, replace: Option<String>) {
        let folder = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        let (good, bad): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| decoder::Media::probe_cached(f).is_ok());
        let paths: Vec<String> = good.iter().map(|f| edit::path_for_show(f, &folder)).collect();
        if !paths.is_empty() {
            let n = paths.len();
            let replace_done = replace.is_some();
            match replace {
                Some(clip) => self.change(Change::ReplaceClip { clip, path: paths[0].clone() }),
                None => self.change(Change::AddClips { paths }),
            }
            let t = match (replace_done, self.prefs.japanese) {
                (true, true) => "映像を入れ替えました（Ctrl+Z で戻せる）".to_string(),
                (true, false) => "Replaced the clip (Ctrl+Z to undo)".to_string(),
                (false, true) => format!("映像を Footage に {n} つ足しました。Layers へは右クリックの「新しいレイヤーに出す」かドラッグで（Ctrl+Z で戻せる）"),
                (false, false) => format!("Added {n} clip(s) to Footage. Put them in Layers with right-click “Add as New Layer” or by dragging (Ctrl+Z to undo)"),
            };
            self.notify(t);
        }
        if !bad.is_empty() {
            let t = format!("{}: {}", self.tr("映像として開けません", "Not a movie that opens"),
                bad.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().to_string()).collect::<Vec<_>>().join(", "));
            self.notify(t);
        }
    }

    pub fn clip_length(&self, id: &str) -> f64 {
        self.clip_views.iter().find(|(i, _)| i == id).map(|(_, c): &(String, panels::ClipView)| c.length).unwrap_or(0.0)
    }
}
