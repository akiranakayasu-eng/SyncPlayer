//! What the player remembers between launches (for exhibitions: switch on, and it plays): the last
//! show opened and the seat chosen for each show. Kept in %APPDATA%\SyncPlayer\win-player.json.
use serde_json::{json, Value};
use std::path::PathBuf;

fn file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("SyncPlayer").join("win-player.json"))
}

fn load() -> Value {
    file().and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_else(|| json!({}))
}

fn save(v: &Value) {
    let Some(f) = file() else { return };
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    // Write next to it and rename, so a power cut never leaves half a file.
    let tmp = f.with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap_or_default()).is_ok() { let _ = std::fs::rename(&tmp, &f); }
}

/// The show opened last time (if it still exists).
pub fn last_show() -> Option<PathBuf> {
    load().get("lastShow").and_then(|s| s.as_str()).map(PathBuf::from).filter(|p| p.is_file())
}

/// A seat chosen before: its id (as the Mac keeps it), and its name for memories written by
/// versions that kept only the name, and for shows whose seats have no id of their own.
#[derive(Debug, Clone, PartialEq)]
pub struct Remembered { pub id: Option<String>, pub name: String }

impl Remembered {
    /// Which of `seats` (id, name) it is. By id: a renamed seat stays this one, and a new seat that
    /// takes the old name is not. By name only without an id, or with one made from the seat's
    /// place (edit.rs normalize), which another seat can have after seats are removed.
    pub fn pick<'a>(&self, seats: impl Iterator<Item = (&'a str, &'a str)>) -> Option<usize> {
        let seats: Vec<(&str, &str)> = seats.collect();
        let by_name = || seats.iter().position(|s| s.1 == self.name);
        match self.id.as_deref() {
            None => by_name(),
            Some(id) if id.starts_with("win-seat-") => by_name().or_else(|| seats.iter().position(|s| s.0 == id)),
            Some(id) => seats.iter().position(|s| s.0 == id),
        }
    }
}

/// `seats` has the name (older versions read that), `seatIds` the id beside the name it was
/// written with: a name that differs means an older version has chosen since.
fn remembered(v: &Value, key: &str) -> Option<Remembered> {
    let name = v.get("seats")?.get(key)?.as_str()?.to_string();
    let with = v.get("seatIds").and_then(|s| s.get(key));
    let id = with.filter(|w| w["name"] == name.as_str()).and_then(|w| w["id"].as_str()).filter(|i| !i.is_empty()).map(String::from);
    Some(Remembered { id, name })
}

fn note_seat(v: &mut Value, key: &str, id: &str, name: &str) {
    for k in ["seats", "seatIds"] { if !v.get(k).map(|s| s.is_object()).unwrap_or(false) { v[k] = json!({}); } }
    v["seats"][key] = json!(name);
    v["seatIds"][key] = json!({ "id": id, "name": name });
}

/// The seat chosen last time for this show.
pub fn seat_for(show: &std::path::Path) -> Option<Remembered> {
    remembered(&load(), &show.to_string_lossy())
}

/// Remember the show to open next time, without settling its seat (the question is still open).
pub fn remember_show(show: &std::path::Path) {
    // A copy received from the master is not opened at the next start: this PC's own show is,
    // where the movies are.
    if crate::sharing::is_received(show) { return; }
    let mut v = load();
    v["lastShow"] = json!(show.to_string_lossy().to_string());
    note_recent(&mut v, show);
    save(&v);
}

/// The shows opened or saved lately, newest first (Open Recent Show, Mac #309).
pub fn recent() -> Vec<crate::recent::Entry> { recent_of(&load()) }

fn recent_of(v: &Value) -> Vec<crate::recent::Entry> {
    v.get("recent").and_then(|r| r.as_array()).into_iter().flatten().filter_map(|e| Some(crate::recent::Entry {
        path: PathBuf::from(e.get("path")?.as_str()?), at: e.get("at")?.as_f64()? })).collect()
}

fn note_recent(v: &mut Value, show: &std::path::Path) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let list = crate::recent::noted(recent_of(v), show, now);
    v["recent"] = json!(list.iter().map(|e| json!({ "path": e.path.to_string_lossy(), "at": e.at })).collect::<Vec<_>>());
}

/// Remember this show (by its full path) and its seat.
pub fn remember(show: &std::path::Path, id: &str, name: &str) {
    let mut v = load();
    let key = show.to_string_lossy().to_string();
    if !crate::sharing::is_received(show) { v["lastShow"] = json!(key); note_recent(&mut v, show); }
    note_seat(&mut v, &key, id, name);
    save(&v);
}

/// How the control window was left (language, colors, columns).
/// File ▸ Storage Location: the folder chosen for the app's own files (storage.rs); None = the standard one.
pub fn data_folder() -> Option<String> {
    load().get("dataFolder").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(String::from)
}

pub fn set_data_folder(folder: Option<&std::path::Path>) {
    let mut v = load();
    match folder { Some(f) => v["dataFolder"] = json!(f.to_string_lossy()), None => { if let Some(o) = v.as_object_mut() { o.remove("dataFolder"); } } }
    save(&v);
}

pub fn ui_prefs() -> Value { load().get("ui").cloned().unwrap_or_else(|| json!({})) }

pub fn save_ui_prefs(ui: Value) {
    let mut v = load();
    v["ui"] = ui;
    save(&v);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_seat_is_found_by_its_id() {
        let r = Remembered { id: Some("S2".into()), name: "B".into() };
        // renamed, and another seat took the old name
        assert_eq!(r.pick([("S1", "B"), ("S2", "Left")].into_iter()), Some(1));
        // deleted: a new seat of the same name is another seat
        assert_eq!(r.pick([("S1", "A"), ("S3", "B")].into_iter()), None);
        // a memory with only a name
        let old = Remembered { id: None, name: "B".into() };
        assert_eq!(old.pick([("S1", "A"), ("S3", "B")].into_iter()), Some(1));
        // an id made from the seat's place: the name first
        let placed = Remembered { id: Some("win-seat-1".into()), name: "C".into() };
        assert_eq!(placed.pick([("win-seat-0", "A"), ("win-seat-1", "D"), ("win-seat-2", "C")].into_iter()), Some(2));
        assert_eq!(placed.pick([("win-seat-0", "A"), ("win-seat-1", "Left")].into_iter()), Some(1));
    }

    #[test]
    fn the_memory_keeps_the_name_for_older_versions() {
        let mut v = json!({ "seats": { "old.syncshow": "B" } });
        assert_eq!(remembered(&v, "old.syncshow"), Some(Remembered { id: None, name: "B".into() }));
        note_seat(&mut v, "s.syncshow", "S2", "Left");
        assert_eq!(v["seats"]["s.syncshow"], "Left");
        assert_eq!(remembered(&v, "s.syncshow"), Some(Remembered { id: Some("S2".into()), name: "Left".into() }));
        // an older version chose another seat since: its id is not that of the kept one
        v["seats"]["s.syncshow"] = json!("C");
        assert_eq!(remembered(&v, "s.syncshow"), Some(Remembered { id: None, name: "C".into() }));
        assert_eq!(remembered(&v, "none"), None);
    }
}
