//! Changing and saving a `.syncshow`. The file's JSON itself is edited, so everything this player
//! does not know about stays as it is. Follows the Mac: Show.swift (what a show is, how paths are
//! read), AppModel.swift (layers :1167, loop :1296, clips :1351, undo :805, saving :498-576).
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn text<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(|x| x.as_str()).unwrap_or("") }

fn list_mut<'a>(v: &'a mut Value, k: &str) -> &'a mut Vec<Value> {
    if !v.get(k).map(|x| x.is_array()).unwrap_or(false) { v[k] = json!([]); }
    v[k].as_array_mut().unwrap()
}

/// A new id, unlike any other (the Mac uses UUIDs; any distinct string reads).
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    format!("{:016X}-{:04X}-{:04X}-WIN", t, std::process::id() & 0xffff, n & 0xffff)
}

/// Brings a show as read into the shape edits expect: seats (a show from before seats gets one),
/// and an id on every seat, Screen and layer. Nothing is written until something is changed.
pub fn normalize(doc: &mut Value) -> Result<(), String> {
    if !doc.is_object() || !doc.get("clips").map(|c| c.is_array()).unwrap_or(false) { return Err("not a SyncPlayer show".into()); }
    let has_seats = doc.get("seats").and_then(|s| s.as_array()).map(|s| !s.is_empty()).unwrap_or(false);
    if !has_seats {
        let mut seat = Map::new();
        seat.insert("name".into(), json!("A"));
        seat.insert("outputs".into(), doc.get("outputs").cloned().unwrap_or(json!([])));
        for k in ["audioClip", "audioOn", "audioVolume", "audioDevice"] { if let Some(v) = doc.get(k) { seat.insert(k.into(), v.clone()); } }
        doc["seats"] = Value::Array(vec![Value::Object(seat)]);
    }
    // Ids by place, so reading the same file twice gives the same ids.
    for (s, seat) in list_mut(doc, "seats").iter_mut().enumerate() {
        if text(seat, "id").is_empty() { seat["id"] = json!(format!("win-seat-{s}")); }
        for (o, out) in list_mut(seat, "outputs").iter_mut().enumerate() {
            if text(out, "id").is_empty() { out["id"] = json!(format!("win-screen-{s}-{o}")); }
            // names given by itself up to 0.3.4 read as Screen, only in files of those versions
            // (no "blend" on the Screen yet), as Show.swift OutputConfig
            if out.get("blend").is_none() {
                if let Some(new) = out.get("name").and_then(|n| n.as_str()).and_then(old_screen_name) { out["name"] = json!(new); }
            }
            for (l, layer) in list_mut(out, "layers").iter_mut().enumerate() {
                if text(layer, "id").is_empty() { layer["id"] = json!(format!("win-layer-{s}-{o}-{l}")); }
            }
        }
    }
    // a show made when a movie could have several Cuts (Show.swift read)
    split_legacy_cuts(doc);
    merge_duplicate_clips(doc);
    enforce_one_cut(doc);
    Ok(())
}

fn has_no_cut(c: &Value) -> bool { c["cuts"].as_array().map(|a| a.is_empty()).unwrap_or(true) }

/// The Footage entry for a file: one entry per file (Mac #194, Akira 2026-12-05). An entry without a Cut is
/// reused; a new one is made only when the file is not there yet.
fn clip_reusing(doc: &mut Value, path: &str) -> String {
    if let Some(c) = clips_of(doc).find(|c| text(c, "path") == path && has_no_cut(c)) { return text(c, "id").to_string(); }
    let id = new_clip_id(list_mut(doc, "clips"));
    list_mut(doc, "clips").push(json!({ "id": id, "path": path }));
    id
}

/// A show that has the same file twice in Footage (Show.swift mergeDuplicateClips, Mac #194): entries without a
/// Cut and with the same path become one; layers, the audio and the loop clip follow. Entries with a Cut stay.
pub fn merge_duplicate_clips(doc: &mut Value) -> bool {
    let mut keep: std::collections::HashMap<String, String> = Default::default();
    let mut remap: std::collections::HashMap<String, String> = Default::default();
    for c in clips_of(doc).filter(|c| has_no_cut(c)) {
        let (id, path) = (text(c, "id").to_string(), text(c, "path").to_string());
        match keep.get(&path) { Some(k) => { remap.insert(id, k.clone()); } None => { keep.insert(path, id); } }
    }
    if remap.is_empty() { return false; }
    list_mut(doc, "clips").retain(|c| !remap.contains_key(text(c, "id")));
    let follow = |v: &mut Value, key: &str| {
        if let Some(n) = v.get(key).and_then(Value::as_str).and_then(|id| remap.get(id)).cloned() { v[key] = json!(n); }
    };
    for seat in list_mut(doc, "seats") { follow(seat, "audioClip"); }
    each_layer(doc, |l| follow(l, "clipID"));
    follow(doc, "loopClip");
    true
}

fn each_layer(doc: &mut Value, mut f: impl FnMut(&mut Value)) {
    for s in doc.get_mut("seats").and_then(Value::as_array_mut).into_iter().flatten() {
        for o in s.get_mut("outputs").and_then(Value::as_array_mut).into_iter().flatten() {
            for l in o.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten() { f(l); }
        }
    }
}

fn clips_of(doc: &Value) -> impl Iterator<Item = &Value> { doc["clips"].as_array().into_iter().flatten() }

/// The movie's Cut (a movie has at most one).
fn clip_cut(doc: &Value, clip: &str) -> Option<Value> {
    clips_of(doc).find(|c| text(c, "id") == clip).and_then(|c| c["cuts"].as_array()).and_then(|a| a.first()).cloned()
}

fn cut_id_of(doc: &Value, clip: &str) -> Option<String> { clip_cut(doc, clip).map(|k| text(&k, "id").to_string()).filter(|id| !id.is_empty()) }

fn set_cut_id(layer: &mut Value, cut: Option<&str>) {
    match cut {
        Some(k) => layer["cutID"] = json!(k),
        None => { layer.as_object_mut().map(|o| o.remove("cutID")); }
    }
}

/// One Cut per movie, and every layer shows its movie's Cut (Show.swift enforceOneCut). A layer
/// that takes up a Cut (or loses it) keeps its corner pin and mesh (Akira 2026-12-04): they are
/// fractions of the picture's own frame, so they still fit when the picture becomes the Cut's part.
/// A mesh that follows the Cut's shape is made again afterwards (meshfit::refresh). true: something
/// changed.
pub fn enforce_one_cut(doc: &mut Value) -> bool {
    let mut changed = false;
    for c in doc.get_mut("clips").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(cuts) = c.get_mut("cuts").and_then(Value::as_array_mut) {
            if cuts.len() > 1 { cuts.truncate(1); changed = true; }
        }
    }
    let want: std::collections::HashMap<String, String> = clips_of(doc)
        .filter_map(|c| Some((text(c, "id").to_string(), cut_id_of(doc, text(c, "id"))?))).collect();
    each_layer(doc, |l| {
        let w = want.get(text(l, "clipID")).map(String::as_str);
        if l.get("cutID").and_then(Value::as_str) != w {
            set_cut_id(l, w);
            changed = true;
        }
    });
    changed
}

/// A copy of a movie's entry (the same file, in the same footage folder) with `cut` as its Cut.
fn copy_of_clip(doc: &mut Value, clip: &str, cut: Option<Value>) -> Option<String> {
    let src = clips_of(doc).find(|c| text(c, "id") == clip)?.clone();
    let id = new_clip_id(list_mut(doc, "clips"));
    let mut copy = json!({ "id": id, "path": src["path"] });
    if let Some(f) = src.get("folder") { copy["folder"] = f.clone(); }
    if let Some(k) = cut { copy["cuts"] = json!([k]); }
    list_mut(doc, "clips").push(copy);
    Some(id)
}

/// Opening a show made when a movie could have several Cuts (Show.swift splitLegacyCuts): the first
/// Cut stays on the movie; layers showing another Cut, or the whole movie, move onto a copy of the
/// movie with that Cut (or none), so nothing looks different. Cuts no layer used are dropped.
fn split_legacy_cuts(doc: &mut Value) {
    let old: Vec<(String, Vec<Value>)> = clips_of(doc)
        .filter_map(|c| Some((text(c, "id").to_string(), c["cuts"].as_array().filter(|a| !a.is_empty())?.clone()))).collect();
    for (clip, cuts) in old {
        let first = text(&cuts[0], "id").to_string();
        // the Cut each layer of this movie shows ("" = the whole movie), other than the first
        let mut keys: Vec<String> = vec![];
        each_layer(doc, |l| {
            if text(l, "clipID") != clip { return; }
            let key = text(l, "cutID").to_string();
            // a Cut that is gone is left to enforce_one_cut, which gives the layer the movie's Cut
            if key == first || (!key.is_empty() && !cuts.iter().any(|k| text(k, "id") == key)) { return; }
            if !keys.contains(&key) { keys.push(key); }
        });
        for key in keys {
            let cut = cuts.iter().find(|k| text(k, "id") == key).cloned();
            let Some(copy) = copy_of_clip(doc, &clip, cut) else { continue };
            each_layer(doc, |l| {
                if text(l, "clipID") == clip && text(l, "cutID") == key { l["clipID"] = json!(copy); }
            });
        }
    }
}

fn seat_mut<'a>(doc: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    list_mut(doc, "seats").iter_mut().find(|s| text(s, "name") == name)
}

fn screen_mut<'a>(doc: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    for s in list_mut(doc, "seats") {
        if let Some(o) = list_mut(s, "outputs").iter_mut().find(|o| text(o, "id") == id) { return Some(o); }
    }
    None
}

/// Keeps the layers of each folder together in the stack: a folder's layers sit where its
/// frontmost one is, in their own order (Show.swift regroupLayers).
fn regroup_layers(o: &mut Value) {
    let a = list_mut(o, "layers");
    if !a.iter().any(|l| !text(l, "folder").is_empty()) { return; }
    let front: Vec<Value> = a.iter().rev().cloned().collect();
    let mut out: Vec<Value> = vec![];
    let mut done: Vec<String> = vec![];
    for l in &front {
        let f = text(l, "folder").to_string();
        if f.is_empty() { out.push(l.clone()); continue; }
        if done.contains(&f) { continue; }
        done.push(f.clone());
        out.extend(front.iter().filter(|m| text(m, "folder") == f).cloned());
    }
    out.reverse();
    *a = out;
}

/// A Screen's (layer id, folder id or ""), front first as the list shows them; the file keeps the
/// back first.
fn front_first(o: &mut Value) -> Vec<(String, String)> {
    list_mut(o, "layers").iter().rev().map(|l| (text(l, "id").to_string(), text(l, "folder").to_string())).collect()
}

/// Puts a Screen's layers in that order and those folders.
fn restack(o: &mut Value, front: &[(String, String)]) {
    let a = list_mut(o, "layers");
    let mut left = std::mem::take(a);
    for (id, folder) in front.iter().rev() {
        let Some(k) = left.iter().position(|l| text(l, "id") == id) else { continue };
        let mut l = left.remove(k);
        if folder.is_empty() { if let Some(m) = l.as_object_mut() { m.remove("folder"); } }
        else { l["folder"] = json!(folder); }
        a.push(l);
    }
    regroup_layers(o);
}

/// The folder changes, on a Screen's layers (`screen` Some) or on the clips of the show (None).
fn apply_folder(doc: &mut Value, c: &Change) -> Result<(), String> {
    let gone = || "that folder is no longer in the show".to_string();
    let screen_of = |c: &Change| -> Option<String> { match c {
        Change::FolderNew { screen, .. } | Change::FolderRename { screen, .. } | Change::FolderToggle { screen, .. }
        | Change::FolderDelete { screen, .. } | Change::FolderMove { screen, .. } => screen.clone(),
        Change::FolderEye { screen, .. } => Some(screen.clone()),
        _ => None } };
    let screen = screen_of(c);
    let (fk, ik) = if screen.is_some() { ("layerFolders", "layers") } else { ("footageFolders", "clips") };
    let holder: &mut Value = match &screen { Some(sid) => screen_mut(doc, sid).ok_or_else(gone)?, None => &mut *doc };
    let clear = |v: &mut Value| { if let Some(m) = v.as_object_mut() { m.remove("folder"); } };
    match c {
        Change::FolderNew { id, name, members, .. } => {
            list_mut(holder, fk).push(json!({ "id": id, "name": name, "open": true }));
            for it in list_mut(holder, ik) { if members.iter().any(|m| m == text(it, "id")) { it["folder"] = json!(id); } }
        }
        Change::FolderRename { folder, name, .. } => {
            let n = name.trim();
            if n.is_empty() { return Err("a folder needs a name".into()); }
            list_mut(holder, fk).iter_mut().find(|f| text(f, "id") == folder).ok_or_else(gone)?["name"] = json!(n);
        }
        Change::FolderToggle { folder, .. } => {
            let f = list_mut(holder, fk).iter_mut().find(|f| text(f, "id") == folder).ok_or_else(gone)?;
            let open = f.get("open").and_then(|v| v.as_bool()).unwrap_or(true);
            f["open"] = json!(!open);
        }
        Change::FolderDelete { folder, .. } => {
            for it in list_mut(holder, ik) { if text(it, "folder") == folder { clear(it); } }
            list_mut(holder, fk).retain(|f| text(f, "id") != folder);
        }
        Change::FolderMove { items, folder, .. } => {
            if let Some(f) = folder { if !list_mut(holder, fk).iter().any(|x| text(x, "id") == f) { return Err(gone()); } }
            for it in list_mut(holder, ik) {
                if !items.iter().any(|i| i == text(it, "id")) { continue; }
                match folder { Some(f) => it["folder"] = json!(f), None => clear(it) }
            }
        }
        Change::FolderEye { folder, .. } => {
            let on = list_mut(holder, ik).iter().filter(|l| text(l, "folder") == folder).all(|l| l.get("visible").and_then(|v| v.as_bool()) == Some(false));
            for l in list_mut(holder, ik) { if text(l, "folder") == folder { l["visible"] = json!(on); } }
        }
        _ => {}
    }
    if screen.is_some() { regroup_layers(holder); }
    Ok(())
}

/// One full screen to a display (AppModel.swift resolveFullClash): when `id` is full screen, the
/// other Screens of its seat on that display go back to windows.
fn one_full_to_a_display(doc: &mut Value, id: &str) {
    for s in list_mut(doc, "seats") {
        let outputs = list_mut(s, "outputs");
        let Some(me) = outputs.iter().find(|o| text(o, "id") == id) else { continue };
        if me["fullscreen"] != json!(true) { return; }
        let display = me["screen"].as_u64().unwrap_or(0);
        for o in outputs.iter_mut() {
            if text(o, "id") != id && o["fullscreen"] == json!(true) && o["screen"].as_u64().unwrap_or(0) == display { o["fullscreen"] = json!(false); }
        }
    }
}

fn layer_mut<'a>(doc: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    for s in list_mut(doc, "seats") {
        for o in list_mut(s, "outputs") {
            if let Some(l) = list_mut(o, "layers").iter_mut().find(|l| text(l, "id") == id) { return Some(l); }
        }
    }
    None
}

fn look_mut<'a>(doc: &'a mut Value, layer: &str) -> Option<&'a mut Value> {
    let l = layer_mut(doc, layer)?;
    if !l.get("look").map(|v| v.is_object()).unwrap_or(false) { l["look"] = json!({}); }
    Some(&mut l["look"])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field { Opacity, PosX, PosY, Scale, Rotation, CropL, CropR, CropT, CropB, Feather }

/// A value of a Screen's edge blend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge { Left, Right, Top, Bottom, Gamma }

/// One change to the show.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Loop together, its length (0 = the longest clip) and the clip it follows.
    Loop { together: bool, length: f64, clip: Option<String> },
    Visible { layer: String, on: bool },
    Number { layer: String, field: Field, value: f64 },
    LayerClip { layer: String, clip: String },
    /// A new layer in front of `screen`, showing `clip`.
    AddLayer { screen: String, clip: String, id: String },
    /// A new layer for each (clip, new id), in that order, so the last one is in front (Mac #122).
    /// One step to undo.
    AddLayers { screen: String, layers: Vec<(String, String)> },
    /// A new Screen for the seat, with a layer showing the show's first movie (AppModel.swift :1126).
    AddScreen { seat: String, id: String, name: String, display: u64 },
    RemoveScreen { screen: String },
    /// A Screen, with its layers and adjustments, goes to another seat (that seat's id) (Mac #133).
    MoveScreen { screen: String, seat: String },
    ScreenDisplay { screen: String, display: u64 },
    ScreenFull { screen: String, on: bool },
    DuplicateLayer { layer: String, id: String },
    RemoveLayer { layer: String },
    /// Toward the front (+1) or the back (-1).
    MoveLayer { layer: String, by: i32 },
    /// A layer dragged in the list onto a layer's row, above it or (`below`) under it; it takes that
    /// row's folder, or none (folders.rs drop_layer).
    DropLayer { layer: String, target: String, below: bool },
    /// A folder dragged, with its layers, onto a layer's row (folders.rs drop_folder).
    DropFolder { folder: String, target: String, below: bool },
    /// Layers dragged out of the folders: above that folder, or (None) to the back (folders.rs drop_out).
    DropOut { screen: String, layers: Vec<String>, above: Option<String> },
    /// A folder dragged to the end of the list (folders.rs folder_to_back).
    FolderToBack { screen: String, folder: String },
    /// The layer's own name; empty = shown by its movie's name again (ControlView.swift :642).
    RenameLayer { layer: String, name: String },
    /// A Screen's name; it cannot be empty (ControlView.swift :656).
    RenameScreen { screen: String, name: String },
    /// Corner pin (BL, BR, TR, TL); None = fit the movie in the Screen again.
    Corners { layer: String, corners: Option<[f64; 8]> },
    /// Mesh offsets; empty = flat again.
    Mesh { layer: String, mesh: Vec<f64> },
    /// The layer's position on the Screen (fractions of its width / height), both at once so a drag is one undo step.
    Position { layer: String, x: f64, y: f64 },
    /// The Bezier handles of the mesh (empty = automatic).
    MeshTan { layer: String, tan: Vec<f64> },
    /// Points per side minus one (2 to 8); the mesh starts flat.
    MeshSize { layer: String, points: u64 },
    ResetTransform { layer: String },
    Grid { layer: String, on: bool },
    /// The mesh follows the Cut's outline, or not (its points' moves start again).
    MeshFit { layer: String, on: bool },
    /// A new seat with one empty Screen, named by the first free letter (AppModel.swift addSeat).
    AddSeat { id: String },
    /// A copy of a seat (its Screens and layers) as a start for a similar place.
    DuplicateSeat { seat: String, id: String },
    RenameSeat { seat: String, name: String },
    RemoveSeat { seat: String },
    /// A Screen's layers in a grid, the front one first (Show.swift arrangeGrid).
    Tile { screen: String },
    Mask { layer: String, path: Option<String> },
    MaskInvert { layer: String, on: bool },
    Blend { screen: String, edge: Edge, value: f64 },
    /// This seat plays sound, and whose (Show.swift audioOn, audioClip).
    AudioOn { seat: String, on: bool },
    AudioClip { seat: String, clip: String },
    /// This seat's sound volume (0...1) and output device (name; None = the system's default).
    AudioVolume { seat: String, volume: f64 },
    AudioDevice { seat: String, device: Option<String> },
    /// New movies (paths as they go into the file); each also gets a layer on `screen`.
    AddClips { screen: String, paths: Vec<String> },
    ReplaceClip { clip: String, path: String },
    /// Folders in the Layers list (`screen` = Some) or the Footage list (None), as the Mac's (Akira 2026-12-04).
    FolderNew { screen: Option<String>, id: String, name: String, members: Vec<String> },
    FolderRename { screen: Option<String>, folder: String, name: String },
    FolderToggle { screen: Option<String>, folder: String },
    /// Its items go out of it (layers stay where they are; movies stay in the show).
    FolderDelete { screen: Option<String>, folder: String },
    /// Items (layer or clip ids) into a folder; None = out of any folder.
    FolderMove { screen: Option<String>, items: Vec<String>, folder: Option<String> },
    /// The folder's eye: shows all its layers when all are hidden, else hides them all.
    FolderEye { screen: String, folder: String },
    /// A movie or mask that was not found, pointed at its file everywhere the show names it.
    Relink { mask: bool, from: String, to: String },
    RemoveClip { clip: String },
    /// Several rows picked in a list, as one step.
    RemoveLayers { layers: Vec<String> },
    RemoveClips { clips: Vec<String> },
    /// A movie from a file for one layer (AppModel.swift addClipsForLayer).
    LayerNewClip { layer: String, path: String },
    /// The movie's Cut (a movie has at most one), with the id `id`: the whole frame at first, and
    /// every layer of the movie shows it at once. Nothing is added to a movie that has one
    /// (CutsView.swift addCut).
    AddCut { clip: String, id: String },
    /// A Cut's name, rectangle, outline and swap, as a whole (updateCut).
    SetCut { clip: String, cut: Box<crate::show::Cut> },
    /// The movie's layers show the whole movie again (removeCut).
    RemoveCut { clip: String, cut: String },
    /// Clear This Show (Mac #209): every layer, Slice, place, size, corner, seat setting and sound goes;
    /// the Footage (movies and folders) stays. `seat` (this PC's) is the one seat left, with one empty Screen.
    ClearShow { seat: String },
}

/// A Cut id no clip of the show has yet (k1, k2 …).
pub fn new_cut_id<'a>(taken: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..).map(|n| format!("k{n}")).find(|id| !taken.clone().any(|t| t == id)).unwrap_or_default()
}

fn clip_mut<'a>(doc: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    list_mut(doc, "clips").iter_mut().find(|c| text(c, "id") == id)
}

fn old_screen_name(name: &str) -> Option<String> {
    for old in ["出力 ", "Output "] {
        if let Some(n) = name.strip_prefix(old) { if n.parse::<u32>().is_ok() { return Some(format!("Screen {n}")); } }
    }
    match name { "出力" | "Output" => Some("Screen".into()), "練習の出力" => Some("練習の Screen".into()), _ => None }
}

/// The first letter no seat has, else a number (Show.swift newSeatName).
fn new_seat_name(doc: &Value) -> String {
    let taken = |n: &str| doc["seats"].as_array().map(|a| a.iter().any(|s| text(s, "name") == n)).unwrap_or(false);
    if let Some(n) = (b'A'..=b'Z').map(|u| (u as char).to_string()).find(|n| !taken(n)) { return n; }
    let mut k = doc["seats"].as_array().map(|a| a.len()).unwrap_or(0) + 1;
    while taken(&k.to_string()) { k += 1; }
    k.to_string()
}

/// `n` cells filling the Screen, row by row from the top left; each is BL, BR, TR, TL with y up.
pub fn grid_corners(n: usize) -> Vec<[f64; 8]> {
    if n == 0 { return vec![]; }
    let cols = (n as f64).sqrt().ceil() as usize;
    let rows = n.div_ceil(cols);
    (0..n).map(|k| {
        let (c, r) = (k % cols, k / cols);
        let (x0, x1) = (c as f64 / cols as f64, (c + 1) as f64 / cols as f64);
        let (top, bottom) = (1.0 - r as f64 / rows as f64, 1.0 - (r + 1) as f64 / rows as f64);
        [x0, bottom, x1, bottom, x1, top, x0, top]
    }).collect()
}

/// A free clip id, as Show.swift newClipID.
fn new_clip_id(clips: &[Value]) -> String {
    let mut n = clips.len() + 1;
    while clips.iter().any(|c| text(c, "id") == format!("c{n}")) { n += 1; }
    format!("c{n}")
}

/// Shows another movie on a layer (Show.swift replaceLayerClip, Mac #168/#183): only the source
/// changes; position, scale, corners, mesh, opacity, the given name and the Cut stay. A layer without
/// a Cut takes the new movie's.
fn replace_layer_clip(doc: &mut Value, layer: &str, clip: &str) {
    let Some((old_clip, cut_id)) = layer_mut(doc, layer).map(|l| (text(l, "clipID").to_string(), text(l, "cutID").to_string())) else { return };
    if old_clip == clip { return; }
    // The layer keeps its Cut too (Mac #183, Akira 2026-12-05 "Cut も Properties"). One Cut per movie
    // holds: onto the new movie when it has none and no other layer shows it, else onto another
    // Footage entry of the same file, so no other layer changes.
    if let Some(mut keep) = clip_cut(doc, &old_clip).filter(|k| !cut_id.is_empty() && text(k, "id") == cut_id) {
        let taken: Vec<String> = clips_of(doc).flat_map(|c| c["cuts"].as_array().into_iter().flatten()).map(|k| text(k, "id").to_string()).collect();
        let kid = new_cut_id(taken.iter().map(String::as_str));
        keep["id"] = json!(kid);
        let mut shared = false;
        each_layer(doc, |l| shared |= text(l, "clipID") == clip && text(l, "id") != layer);
        let target = if clip_cut(doc, clip).is_none() && !shared {
            if let Some(c) = clip_mut(doc, clip) { c["cuts"] = json!([keep]); }
            clip.to_string()
        } else {
            let id = new_clip_id(list_mut(doc, "clips"));
            let Some(from) = clips_of(doc).find(|c| text(c, "id") == clip).cloned() else { return };
            let mut c = json!({ "id": id, "path": from["path"].clone(), "cuts": [keep] });
            if let Some(f) = from.get("folder") { c["folder"] = f.clone(); }
            list_mut(doc, "clips").push(c);
            id
        };
        if let Some(l) = layer_mut(doc, layer) {
            l["clipID"] = json!(target);
            set_cut_id(l, Some(&kid));
        }
        return;
    }
    let now = cut_id_of(doc, clip);
    if let Some(l) = layer_mut(doc, layer) {
        l["clipID"] = json!(clip);
        set_cut_id(l, now.as_deref());
    }
}
fn new_layer(id: &str, clip: &str) -> Value { json!({ "id": id, "clipID": clip, "visible": true, "opacity": 1.0, "maskInvert": false }) }

/// An empty show (Show.make(paths: []) on the Mac): one seat (`seat`, this PC's, keeping its id and
/// name) with one empty "Screen 1"; nothing else is kept. `keep_footage`: the same show (its id) with
/// its Footage, movies and folders, still there (Clear This Show); else a new show (New Show).
pub fn emptied(doc: &Value, seat: &str, keep_footage: bool) -> Value {
    let seats = doc["seats"].as_array();
    let s = seats.and_then(|a| a.iter().find(|s| text(s, "id") == seat).or_else(|| a.first()));
    let id = s.map(|s| text(s, "id").to_string()).filter(|i| !i.is_empty()).unwrap_or_else(|| seat.to_string());
    let name = s.map(|s| text(s, "name").to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "A".into());
    let screen = json!({ "id": new_id(), "name": "Screen 1", "screen": 0, "fullscreen": false, "layers": [],
        "blend": { "l": 0.0, "r": 0.0, "t": 0.0, "b": 0.0, "gamma": 2.2 } });
    let mut d = json!({ "version": 3, "id": new_id(), "clips": [], "loopTogether": true, "loopLength": 0.0,
        "seats": [ { "id": id, "name": name, "outputs": [screen] } ] });
    if keep_footage {
        d["id"] = doc["id"].clone();
        let clips: Vec<Value> = clips_of(doc).map(|c| { let mut c = c.clone(); if let Some(o) = c.as_object_mut() { o.remove("cuts"); } c }).collect();
        d["clips"] = json!(clips);
        if let Some(f) = doc.get("footageFolders") { d["footageFolders"] = f.clone(); }
    }
    d
}

/// Applies one change. Err: it cannot be done (the show is left as it was).
pub fn apply(doc: &mut Value, c: &Change) -> Result<(), String> {
    apply_change(doc, c)?;
    // one Cut per movie, shown by every layer of it, in the same undo step (AppModel.showDidChange)
    enforce_one_cut(doc);
    // a mesh that follows its Cut's shape is made again when what it follows changed (AppModel.showDidChange)
    crate::meshfit::refresh(doc);
    Ok(())
}

fn apply_change(doc: &mut Value, c: &Change) -> Result<(), String> {
    let gone = || "that layer or clip is no longer in the show".to_string();
    let has_clip = |doc: &Value, id: &str| doc["clips"].as_array().map(|a| a.iter().any(|c| text(c, "id") == id)).unwrap_or(false);
    match c {
        Change::Loop { together, length, clip } => {
            doc["loopTogether"] = json!(together);
            doc["loopLength"] = json!(if *length <= 0.0 { 0.0 } else { length.max(0.5) });
            match clip {
                Some(id) => doc["loopClip"] = json!(id),
                None => { doc.as_object_mut().map(|o| o.remove("loopClip")); }
            }
        }
        Change::Visible { layer, on } => layer_mut(doc, layer).ok_or_else(gone)?["visible"] = json!(on),
        Change::Number { layer, field, value } => {
            if !value.is_finite() { return Err("not a number".into()); }
            let l = layer_mut(doc, layer).ok_or_else(gone)?;
            if *field == Field::Opacity { l["opacity"] = json!(value.clamp(0.0, 1.0)); return Ok(()); }
            if !l.get("look").map(|v| v.is_object()).unwrap_or(false) { l["look"] = json!({}); }
            let (key, v) = match field {
                Field::PosX => ("posX", value.clamp(-4.0, 4.0)),
                Field::PosY => ("posY", value.clamp(-4.0, 4.0)),
                Field::Scale => ("scale", value.clamp(0.01, 20.0)),
                Field::Rotation => ("rotation", value.clamp(-3600.0, 3600.0)),
                Field::CropL => ("cropL", value.clamp(0.0, 0.5)),
                Field::CropR => ("cropR", value.clamp(0.0, 0.5)),
                Field::CropT => ("cropT", value.clamp(0.0, 0.5)),
                Field::CropB => ("cropB", value.clamp(0.0, 0.5)),
                Field::Feather => ("feather", value.clamp(0.0, 0.25)),
                Field::Opacity => unreachable!(),
            };
            l["look"][key] = json!(v);
        }
        Change::Corners { layer, corners } => {
            if corners.map(|c| c.iter().any(|v| !v.is_finite())).unwrap_or(false) { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            match corners {
                Some(c) => look["corners"] = json!(c),
                None => { look.as_object_mut().map(|o| o.remove("corners")); }
            }
        }
        Change::Mesh { layer, mesh } => {
            if mesh.iter().any(|v| !v.is_finite()) { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            look["mesh"] = json!(mesh);
            // Reset (empty) also takes the handles back to automatic, as Settings.swift resetMesh.
            if mesh.is_empty() { look.as_object_mut().map(|o| o.remove("meshTan")); }
        }
        Change::Position { layer, x, y } => {
            if !x.is_finite() || !y.is_finite() { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            (look["posX"], look["posY"]) = (json!(x.clamp(-4.0, 4.0)), json!(y.clamp(-4.0, 4.0)));
        }
        Change::MeshTan { layer, tan } => {
            if tan.iter().any(|v| !v.is_finite()) { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            if tan.is_empty() { look.as_object_mut().map(|o| o.remove("meshTan")); } else { look["meshTan"] = json!(tan); }
        }
        Change::MeshSize { layer, points } => {
            // as Settings.swift setMeshSize: another size starts flat
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            let n = (*points).clamp(2, 8);
            (look["meshCols"], look["meshRows"], look["mesh"]) = (json!(n), json!(n), json!([]));
            look.as_object_mut().map(|o| { o.remove("meshTan"); o.remove("meshFit"); });
        }
        // MeshFit.swift setMeshFit: the points' moves start again; the lattice is made after the edit (meshfit::refresh)
        Change::MeshFit { layer, on } => {
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            if look["meshFitOn"].as_bool().unwrap_or(false) != *on {
                (look["meshFitOn"], look["mesh"]) = (json!(on), json!([]));
                look.as_object_mut().map(|o| { o.remove("meshTan"); if !on { o.remove("meshFit"); } });
            }
        }
        Change::Grid { layer, on } => look_mut(doc, layer).ok_or_else(gone)?["showGrid"] = json!(on),
        Change::AddSeat { id } => {
            let name = new_seat_name(doc);
            let screen = json!({ "id": new_id(), "name": "Screen 1", "screen": 0, "fullscreen": false, "layers": [],
                "blend": { "l": 0.0, "r": 0.0, "t": 0.0, "b": 0.0, "gamma": 2.2 } });
            list_mut(doc, "seats").push(json!({ "id": id, "name": name, "outputs": [screen] }));
        }
        Change::DuplicateSeat { seat, id } => {
            let name = new_seat_name(doc);
            let mut copy = list_mut(doc, "seats").iter().find(|s| text(s, "id") == seat).cloned().ok_or_else(gone)?;
            (copy["id"], copy["name"]) = (json!(id), json!(name));
            for o in list_mut(&mut copy, "outputs") {
                o["id"] = json!(new_id());
                for l in list_mut(o, "layers") { l["id"] = json!(new_id()); }
            }
            list_mut(doc, "seats").push(copy);
        }
        Change::RenameSeat { seat, name } => {
            let name = name.trim();
            if name.is_empty() { return Err("a seat needs a name".into()); }
            if list_mut(doc, "seats").iter().any(|s| text(s, "name") == name && text(s, "id") != seat) { return Err("there is already a seat of that name".into()); }
            list_mut(doc, "seats").iter_mut().find(|s| text(s, "id") == seat).ok_or_else(gone)?["name"] = json!(name);
        }
        Change::RemoveSeat { seat } => {
            let seats = list_mut(doc, "seats");
            if !seats.iter().any(|s| text(s, "id") == seat) { return Err(gone()); }
            if seats.len() < 2 { return Err("a show needs at least one seat".into()); }
            seats.retain(|s| text(s, "id") != seat);
        }
        Change::Tile { screen } => {
            let layers = list_mut(screen_mut(doc, screen).ok_or_else(gone)?, "layers");
            let cells = grid_corners(layers.len());
            // the list shows the front layer (last in the file) first: it takes the first cell
            for (k, l) in layers.iter_mut().rev().enumerate() {
                if !l.get("look").map(|v| v.is_object()).unwrap_or(false) { l["look"] = json!({}); }
                (l["look"]["corners"], l["look"]["mesh"]) = (json!(cells[k]), json!([]));
            }
        }
        Change::ResetTransform { layer } => {
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            (look["posX"], look["posY"], look["scale"], look["rotation"]) = (json!(0.0), json!(0.0), json!(1.0), json!(0.0));
        }
        Change::Mask { layer, path } => {
            let l = layer_mut(doc, layer).ok_or_else(gone)?;
            match path {
                Some(p) => l["mask"] = json!(p),
                None => { l.as_object_mut().map(|o| o.remove("mask")); }
            }
        }
        Change::MaskInvert { layer, on } => layer_mut(doc, layer).ok_or_else(gone)?["maskInvert"] = json!(on),
        Change::Blend { screen, edge, value } => {
            if !value.is_finite() { return Err("not a number".into()); }
            // A file of 0.3.4 and before kept the blend on its layers: the Screen takes what is shown
            // now (`was`), then this value.
            for s in list_mut(doc, "seats") {
                let Some(o) = list_mut(s, "outputs").iter_mut().find(|o| text(o, "id") == screen) else { continue };
                if !o.get("blend").map(|b| b.is_object()).unwrap_or(false) {
                    let widest = |k: &str| o["layers"].as_array().map(|a| a.iter().filter_map(|l| l["look"][k].as_f64()).fold(0.0, f64::max)).unwrap_or(0.0);
                    let gamma = o["layers"].as_array().and_then(|a| a.iter().find_map(|l| l["look"]["blendGamma"].as_f64())).unwrap_or(2.2);
                    o["blend"] = json!({ "l": widest("blendL"), "r": widest("blendR"), "t": widest("blendT"), "b": widest("blendB"), "gamma": gamma });
                }
                let (key, v) = match edge {
                    Edge::Left => ("l", value.clamp(0.0, 0.5)),
                    Edge::Right => ("r", value.clamp(0.0, 0.5)),
                    Edge::Top => ("t", value.clamp(0.0, 0.5)),
                    Edge::Bottom => ("b", value.clamp(0.0, 0.5)),
                    Edge::Gamma => ("gamma", value.clamp(0.5, 4.0)),
                };
                o["blend"][key] = json!(v);
                return Ok(());
            }
            return Err(gone());
        }
        Change::LayerClip { layer, clip } => {
            if !has_clip(doc, clip) { return Err(gone()); }
            layer_mut(doc, layer).ok_or_else(gone)?;
            replace_layer_clip(doc, layer, clip);
        }
        Change::AddCut { clip, id } => {
            let c = clip_mut(doc, clip).ok_or_else(gone)?;
            if c["cuts"].as_array().is_some_and(|a| !a.is_empty()) { return Ok(()); }
            c["cuts"] = json!([{ "id": id, "name": "Cut", "x": 0.0, "y": 0.0, "w": 1.0, "h": 1.0, "shape": [], "invert": false }]);
        }
        Change::SetCut { clip, cut } => {
            let mut cut = (**cut).clone();
            let numbers = [cut.x, cut.y, cut.w, cut.h];
            let points = cut.shape.iter().chain(cut.more.iter().flat_map(|q| &q.points)).flat_map(|p| [Some((p.x, p.y)), p.out, p.inn]).flatten();
            if numbers.iter().any(|v| !v.is_finite()) || points.into_iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) { return Err("not a number".into()); }
            cut.clamp();
            cut.normalize_paths();
            let c = clip_mut(doc, clip).ok_or_else(gone)?;
            let v = list_mut(c, "cuts").iter_mut().find(|v| text(v, "id") == cut.id).ok_or_else(gone)?;
            cut.write(v);
        }
        Change::ClearShow { seat } => *doc = emptied(doc, seat, true),
        Change::RemoveCut { clip, cut } => {
            // the layers follow (enforce_one_cut)
            let c = clip_mut(doc, clip).ok_or_else(gone)?;
            list_mut(c, "cuts").retain(|v| text(v, "id") != cut);
            if list_mut(c, "cuts").is_empty() { c.as_object_mut().map(|o| o.remove("cuts")); }
        }
        Change::AddScreen { seat, id, name, display } => {
            let first = doc["clips"].as_array().and_then(|a| a.first()).map(|c| text(c, "id").to_string());
            let layers: Vec<Value> = first.map(|c| new_layer(&new_id(), &c)).into_iter().collect();
            let s = seat_mut(doc, seat).ok_or_else(gone)?;
            list_mut(s, "outputs").push(json!({ "id": id, "name": name, "screen": display, "fullscreen": false, "layers": layers,
                "blend": { "l": 0.0, "r": 0.0, "t": 0.0, "b": 0.0, "gamma": 2.2 } }));
        }
        Change::RemoveScreen { screen } => {
            for s in list_mut(doc, "seats") {
                let outputs = list_mut(s, "outputs");
                if !outputs.iter().any(|o| text(o, "id") == screen) { continue; }
                if outputs.len() < 2 { return Err("a seat needs at least one Screen".into()); }
                outputs.retain(|o| text(o, "id") != screen);
                return Ok(());
            }
            return Err(gone());
        }
        Change::MoveScreen { screen, seat } => {
            let seats = list_mut(doc, "seats");
            let to = seats.iter().position(|s| text(s, "id") == seat).ok_or_else(gone)?;
            let from = (0..seats.len()).find(|&k| list_mut(&mut seats[k], "outputs").iter().any(|o| text(o, "id") == screen)).ok_or_else(gone)?;
            if from == to { return Ok(()); }
            let outputs = list_mut(&mut seats[from], "outputs");
            if outputs.len() < 2 { return Err("a seat needs at least one Screen".into()); }
            let k = outputs.iter().position(|o| text(o, "id") == screen).ok_or_else(gone)?;
            let moved = outputs.remove(k);
            list_mut(&mut seats[to], "outputs").push(moved);
        }
        Change::ScreenDisplay { screen, display } => {
            screen_mut(doc, screen).ok_or_else(gone)?["screen"] = json!(display);
            one_full_to_a_display(doc, screen);
        }
        Change::ScreenFull { screen, on } => {
            let o = screen_mut(doc, screen).ok_or_else(gone)?;
            // a Screen never made full screen is left without the word
            if *on || o.get("fullscreen").is_some() { o["fullscreen"] = json!(on); }
            one_full_to_a_display(doc, screen);
        }
        Change::AddLayer { screen, clip, id } => {
            if !has_clip(doc, clip) { return Err(gone()); }
            list_mut(screen_mut(doc, screen).ok_or("this seat has no Screen")?, "layers").push(new_layer(id, clip));
        }
        Change::AddLayers { screen, layers } => {
            if layers.iter().any(|(clip, _)| !has_clip(doc, clip)) { return Err(gone()); }
            let list = list_mut(screen_mut(doc, screen).ok_or("this seat has no Screen")?, "layers");
            for (clip, id) in layers { list.push(new_layer(id, clip)); }
        }
        Change::DuplicateLayer { layer, id } | Change::RemoveLayer { layer: layer @ id } => {
            let duplicate = matches!(c, Change::DuplicateLayer { .. });
            // a layer with a Cut gets its own entry of the movie with its own copy of the Cut, so
            // the copy's Cut can be edited on its own (AppModel.swift duplicateLayer)
            let with_cut = layer_mut(doc, layer).filter(|l| duplicate && !text(l, "cutID").is_empty()).map(|l| text(l, "clipID").to_string());
            let own = with_cut.and_then(|clip| {
                let mut k = clip_cut(doc, &clip)?;
                let taken: Vec<String> = clips_of(doc).flat_map(|c| c["cuts"].as_array().into_iter().flatten()).map(|k| text(k, "id").to_string()).collect();
                let kid = new_cut_id(taken.iter().map(String::as_str));
                k["id"] = json!(kid);
                Some((copy_of_clip(doc, &clip, Some(k))?, kid))
            });
            let mut removed: Option<String> = None;
            let mut found = false;
            for s in list_mut(doc, "seats") {
                for o in list_mut(s, "outputs") {
                    let a = list_mut(o, "layers");
                    let Some(k) = a.iter().position(|l| text(l, "id") == layer) else { continue };
                    if duplicate {
                        let mut copy = a[k].clone();
                        copy["id"] = json!(id);
                        if let Some((clip, cut)) = &own { copy["clipID"] = json!(clip); copy["cutID"] = json!(cut); }
                        a.insert(k + 1, copy);
                    } else { removed = Some(text(&a.remove(k), "clipID").to_string()); }
                    found = true;
                    break;
                }
                if found { break; }
            }
            if !found { return Err(gone()); }
            if let Some(clip) = removed {
                let mut used = false;
                each_layer(doc, |l| used |= text(l, "clipID") == clip);
                if !used {
                    // the loop followed this layer's movie and no layer shows it any more: stop following,
                    // the length stays as a typed one (AppModel.swift removeLayers)
                    if text(doc, "loopClip") == clip { doc.as_object_mut().map(|o| o.remove("loopClip")); }
                    // no layer uses the movie: its Cut goes with the layer, so a layer made from it again
                    // starts with the whole movie (Mac, 2026-12-05); Ctrl+Z brings both back
                    if let Some(c) = clip_mut(doc, &clip) { c.as_object_mut().map(|o| o.remove("cuts")); }
                }
            }
        }
        Change::MoveLayer { layer, by } => {
            for s in list_mut(doc, "seats") {
                for o in list_mut(s, "outputs") {
                    let a = list_mut(o, "layers");
                    let Some(k) = a.iter().position(|l| text(l, "id") == layer) else { continue };
                    let step = *by as i64;
                    let mut j = k as i64 + step;
                    if j < 0 || j >= a.len() as i64 { return Err("it is already at that end".into()); }
                    // A folder's layers stay together (AppModel.swift moveLayer): the arrows do not take
                    // a layer out of its folder, and they jump a whole folder rather than into it.
                    let folder = |i: i64| a.get(i as usize).map(|l| text(l, "folder").to_string()).unwrap_or_default();
                    let (mine, other) = (folder(k as i64), folder(j));
                    if !mine.is_empty() && other != mine { return Err("フォルダの端です（出すには右クリックの「フォルダから出す」） — at the edge of its folder".into()); }
                    if !other.is_empty() && other != mine {
                        while j + step >= 0 && j + step < a.len() as i64 && folder(j + step) == other { j += step; }
                    }
                    let l = a.remove(k);
                    a.insert(j as usize, l);
                    return Ok(());
                }
            }
            return Err(gone());
        }
        Change::FolderNew { .. } | Change::FolderRename { .. } | Change::FolderToggle { .. } | Change::FolderDelete { .. }
        | Change::FolderMove { .. } | Change::FolderEye { .. } => return apply_folder(doc, c),
        Change::DropOut { screen, layers, above } => {
            let o = screen_mut(doc, screen).ok_or_else(gone)?;
            if let Some(new) = crate::folders::drop_out(&front_first(o), layers, above.as_deref()) { restack(o, &new); }
        }
        Change::FolderToBack { screen, folder } => {
            let o = screen_mut(doc, screen).ok_or_else(gone)?;
            if let Some(new) = crate::folders::folder_to_back(&front_first(o), folder) { restack(o, &new); }
        }
        Change::DropLayer { target, .. } | Change::DropFolder { target, .. } => {
            for s in list_mut(doc, "seats") {
                for o in list_mut(s, "outputs") {
                    let a = list_mut(o, "layers");
                    if !a.iter().any(|l| text(l, "id") == target) { continue; }
                    let shown = front_first(o);
                    let new = match c {
                        Change::DropLayer { layer, below, .. } => {
                            if !shown.iter().any(|x| &x.0 == layer) { return Err(gone()); }
                            crate::folders::drop_layer(&shown, layer, target, *below)
                        }
                        Change::DropFolder { folder, below, .. } => crate::folders::drop_folder(&shown, folder, target, *below),
                        _ => None,
                    };
                    if let Some(new) = new { restack(o, &new); }
                    return Ok(());
                }
            }
            return Err(gone());
        }        Change::RenameLayer { layer, name } => {
            let l = layer_mut(doc, layer).ok_or_else(gone)?;
            match name.trim() {
                "" => { l.as_object_mut().map(|o| o.remove("name")); }
                n => l["name"] = json!(n),
            }
        }
        Change::RenameScreen { screen, name } => {
            let name = name.trim();
            if name.is_empty() { return Err("a Screen needs a name".into()); }
            for s in list_mut(doc, "seats") {
                if let Some(o) = list_mut(s, "outputs").iter_mut().find(|o| text(o, "id") == screen) { o["name"] = json!(name); return Ok(()); }
            }
            return Err(gone());
        }
        Change::AudioVolume { seat, volume } => seat_mut(doc, seat).ok_or_else(gone)?["audioVolume"] = json!(volume.clamp(0.0, 1.0)),
        Change::AudioDevice { seat, device } => {
            let s = seat_mut(doc, seat).ok_or_else(gone)?;
            match device { Some(d) => s["audioDevice"] = json!(d), None => { s.as_object_mut().map(|o| o.remove("audioDevice")); } }
        }
        Change::AudioOn { seat, on } => seat_mut(doc, seat).ok_or_else(gone)?["audioOn"] = json!(on),
        Change::AudioClip { seat, clip } => {
            if !has_clip(doc, clip) { return Err(gone()); }
            seat_mut(doc, seat).ok_or_else(gone)?["audioClip"] = json!(clip);
        }
        Change::AddClips { screen, paths } => {
            for p in paths {
                let id = clip_reusing(doc, p);   // the same file is in Footage once (Mac #194)
                if let Some(o) = screen_mut(doc, screen) { list_mut(o, "layers").push(new_layer(&new_id(), &id)); }
            }
        }
        Change::RemoveLayers { layers } => {
            for layer in layers { apply(doc, &Change::RemoveLayer { layer: layer.clone() })?; }
        }
        Change::RemoveClips { clips } => {
            // worked on a copy, so a refusal part way leaves the show as it was
            let mut done = doc.clone();
            for clip in clips { apply(&mut done, &Change::RemoveClip { clip: clip.clone() })?; }
            *doc = done;
        }
        Change::LayerNewClip { layer, path } => {
            if layer_mut(doc, layer).is_none() { return Err(gone()); }
            let id = clip_reusing(doc, path);   // the same file is in Footage once (Mac #194)
            replace_layer_clip(doc, layer, &id);
        }
        Change::Relink { mask, from, to } => {
            if *mask {
                for s in list_mut(doc, "seats") {
                    for o in list_mut(s, "outputs") {
                        for l in list_mut(o, "layers") { if l["mask"] == json!(from) { l["mask"] = json!(to); } }
                    }
                }
            } else {
                for c in list_mut(doc, "clips") { if c["path"] == json!(from) { c["path"] = json!(to); } }
            }
        }
        Change::ReplaceClip { clip, path } => {
            let c = list_mut(doc, "clips").iter_mut().find(|c| text(c, "id") == clip).ok_or_else(gone)?;
            c["path"] = json!(path);
        }
        Change::RemoveClip { clip } => {
            if !has_clip(doc, clip) { return Err(gone()); }
            if doc["clips"].as_array().map(|a| a.len()).unwrap_or(0) < 2 { return Err("a show needs at least one clip".into()); }
            list_mut(doc, "clips").retain(|c| text(c, "id") != clip);
            for s in list_mut(doc, "seats") {
                if text(s, "audioClip") == clip { s.as_object_mut().map(|o| o.remove("audioClip")); }
                for o in list_mut(s, "outputs") { list_mut(o, "layers").retain(|l| text(l, "clipID") != clip); }
            }
            if text(doc, "loopClip") == clip { doc.as_object_mut().map(|o| o.remove("loopClip")); }
        }
    }
    Ok(())
}

/// The JSON that goes into the file: version 3, and (as the Mac writes them, so older versions can
/// open the file) this machine's seat also at the top.
pub fn for_file(doc: &Value, seat: &str) -> Value {
    let mut d = doc.clone();
    d["version"] = json!(3);
    let mine = d["seats"].as_array().and_then(|a| a.iter().find(|s| text(s, "id") == seat).or_else(|| a.iter().find(|s| text(s, "name") == seat)).or_else(|| a.first())).cloned().unwrap_or(json!({}));
    d["outputs"] = mine.get("outputs").cloned().unwrap_or(json!([]));
    for k in ["audioClip", "audioOn", "audioVolume", "audioDevice"] {
        match mine.get(k) {
            Some(v) => d[k] = v.clone(),
            None => { d.as_object_mut().map(|o| o.remove(k)); }
        }
    }
    d
}

/// Others may write the same file (a shared folder). `base` is what was last read or written here,
/// `mine` what this PC has now, `disk` what the file says now: other seats changed elsewhere are
/// taken, seats and clips added elsewhere are kept (AppModel.swift mergeFromDisk, :536).
pub fn merge_from_disk(base: &Value, mine: &Value, disk: &Value, my_seat: &str) -> Value {
    let arr = |v: &Value, k: &str| v[k].as_array().cloned().unwrap_or_default();
    let find = |a: &[Value], id: &str| a.iter().find(|s| text(s, "id") == id).cloned();
    let (bs, ds) = (arr(base, "seats"), arr(disk, "seats"));
    let mut seats = arr(mine, "seats");
    // this PC's seat (`my_seat`: its id, or its name) is known by id, whatever it is called there
    let my_id = seats.iter().find(|s| text(s, "id") == my_seat).or_else(|| seats.iter().find(|s| text(s, "name") == my_seat)).map(|s| text(s, "id").to_string()).unwrap_or_default();
    for d in &ds {
        let id = text(d, "id");
        if id == my_id { continue; }
        match seats.iter().position(|s| text(s, "id") == id) {
            Some(i) => if find(&bs, id).as_ref() == Some(&seats[i]) { seats[i] = d.clone(); },
            None => if find(&bs, id).is_none() { seats.push(d.clone()); },
        }
    }
    // A seat deleted elsewhere and not changed here goes too; never this PC's seat.
    seats.retain(|s| {
        let id = text(s, "id");
        !(id != my_id && find(&ds, id).is_none() && find(&bs, id).as_ref() == Some(s))
    });
    let mut clips = arr(mine, "clips");
    let bc = arr(base, "clips");
    for c in arr(disk, "clips") {
        if find(&clips, text(&c, "id")).is_none() && find(&bc, text(&c, "id")).is_none() { clips.push(c); }
    }
    let mut out = mine.clone();
    out["seats"] = Value::Array(seats);
    out["clips"] = Value::Array(clips);
    out
}

/// How a file this player adds is written: next to the show or below it, relative with `/` (so the
/// Mac finds it in a copied folder); elsewhere, the full path with `/` (the Mac then looks for the
/// same file name next to the show).
pub fn path_for_show(file: &Path, show_folder: &Path) -> String {
    let slashed = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
    let (f, d) = (slashed(file), slashed(show_folder));
    let d = d.trim_end_matches('/');
    // Windows names compare without case.
    if !d.is_empty() && f.len() > d.len() + 1 && f.to_lowercase().starts_with(&(d.to_lowercase() + "/")) { f[d.len() + 1..].to_string() } else { f }
}

/// For Save As into another folder: every movie and mask found on this PC is written so that it is
/// found from there; ones not found keep what the file said.
pub fn repath(doc: &mut Value, find: impl Fn(&str) -> Option<PathBuf>, new_folder: &Path) {
    let fix = |v: &mut Value, key: &str| {
        let Some(old) = v.get(key).and_then(|p| p.as_str()).map(String::from) else { return };
        // An absolute path from a Mac stays: it is right on that Mac.
        if old.starts_with('/') { return; }
        if let Some(found) = find(&old) { v[key] = json!(path_for_show(&found, new_folder)); }
    };
    for c in list_mut(doc, "clips") { fix(c, "path"); }
    for s in list_mut(doc, "seats") {
        for o in list_mut(s, "outputs") { for l in list_mut(o, "layers") { fix(l, "mask"); } }
    }
}

/// Undo and redo. Changes in quick succession (a number dragged) are one step (AppModel :817).
#[derive(Default)]
pub struct History { undo: Vec<Value>, redo: Vec<Value>, last: Option<(Instant, String)> }

const SAME_STEP: Duration = Duration::from_millis(700);

impl History {
    /// `before`: the show before a change of kind `what` (e.g. one layer's opacity).
    pub fn record(&mut self, before: Value, what: &str, now: Instant) {
        let same = self.last.as_ref().map(|(t, w)| w == what && now.duration_since(*t) <= SAME_STEP).unwrap_or(false);
        if !same || self.undo.is_empty() {
            self.undo.push(before);
            if self.undo.len() > 100 { self.undo.remove(0); }
        }
        self.last = Some((now, what.to_string()));
        self.redo.clear();
    }

    pub fn undo(&mut self, now: &Value) -> Option<Value> {
        let back = self.undo.pop()?;
        self.redo.push(now.clone());
        self.last = None;
        Some(back)
    }

    pub fn redo(&mut self, now: &Value) -> Option<Value> {
        let next = self.redo.pop()?;
        self.undo.push(now.clone());
        self.last = None;
        Some(next)
    }
}

/// What a change is, for putting quick repeats into one undo step. Adding and removing are always
/// steps of their own.
pub fn step_name(c: &Change) -> String {
    match c {
        Change::Loop { .. } => "loop".into(),
        Change::Number { layer, field, .. } => format!("{field:?} {layer}"),
        Change::Corners { layer, corners: Some(_) } => format!("corners {layer}"),
        Change::Mesh { layer, mesh } if !mesh.is_empty() => format!("mesh {layer}"),
        Change::MeshTan { layer, tan } if !tan.is_empty() => format!("meshtan {layer}"),
        Change::Position { layer, .. } => format!("position {layer}"),
        // a drag of a Cut's points or sliders is one step
        Change::SetCut { cut, .. } => format!("cut {}", cut.id),
        Change::Blend { screen, edge, .. } => format!("{edge:?} {screen}"),
        _ => new_id(),
    }
}

/// Reads a show's JSON (a Windows editor may have put a byte order mark first).
pub fn read(path: &Path) -> Result<Value, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("not a SyncPlayer show: {e}"))
}

/// Writes next to the file and renames, so a power cut never leaves half a show.
pub fn write(path: &Path, doc: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(doc).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("syncshow.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("{}: {e}", path.display()) })
}

/// A copy of the show as it was before this run first changed it, in `backups` (one per file name,
/// as the Mac's backups/).
pub fn back_up(path: &Path, backups: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(backups).map_err(|e| format!("{}: {e}", backups.display()))?;
    let to = backups.join(path.file_name().ok_or("no file name")?);
    std::fs::copy(path, &to).map_err(|e| format!("backup of {}: {e}", path.display()))?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        let mut d = json!({ "version": 3, "id": "x", "future": { "keep": 1 },
            "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": "/Users/someone/b.mp4" } ],
            "seats": [ { "name": "A", "outputs": [ { "name": "Screen 1", "layers": [ { "clipID": "c1" } ] } ] },
                       { "name": "B", "audioClip": "c2", "outputs": [ { "name": "Screen 1", "layers": [ { "clipID": "c1", "extra": true }, { "clipID": "c2" } ] } ] } ],
            "loopTogether": true, "loopLength": 0 });
        normalize(&mut d).unwrap();
        d
    }
    fn ids(d: &Value, seat: usize) -> Vec<String> {
        d["seats"][seat]["outputs"][0]["layers"].as_array().unwrap().iter().map(|l| text(l, "clipID").to_string()).collect()
    }
    fn id(d: &Value, seat: usize, k: usize) -> String { text(&d["seats"][seat]["outputs"][0]["layers"][k], "id").to_string() }

    #[test]
    fn what_is_not_understood_stays() {
        let mut d = sample();
        let l = id(&d, 1, 0);
        apply(&mut d, &Change::Number { layer: l, field: Field::Opacity, value: 0.5 }).unwrap();
        let f = for_file(&d, "B");
        assert_eq!(f["future"]["keep"], 1);
        assert_eq!(f["seats"][1]["outputs"][0]["layers"][0]["extra"], true);
        assert_eq!(f["outputs"], f["seats"][1]["outputs"]);
        assert_eq!(f["audioClip"], "c2");
        assert!(for_file(&d, "A").get("audioClip").is_none());
        assert_eq!(f["clips"][1]["path"], "/Users/someone/b.mp4");
    }
    fn layer(d: &Value, i: usize) -> Value { d["seats"][0]["outputs"][0]["layers"][i].clone() }
    fn one_movie_two_layers() -> Value {
        let look = json!({ "corners": [0,0,1,0,1,1,0,1], "mesh": [0.1], "meshTan": [0.1], "scale": 2.0 });
        json!({ "clips": [ { "id": "c1", "path": "a.mp4", "folder": "f" }, { "id": "c2", "path": "b.mp4" } ], "seats": [ { "name": "A", "outputs": [ { "id": "o1", "name": "Screen 1",
            "layers": [ { "id": "l1", "clipID": "c1", "look": look }, { "id": "l2", "clipID": "c1" } ] } ] } ] })
    }
    #[test]
    fn a_movie_has_one_cut_that_all_its_layers_show() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddCut { clip: "c1".into(), id: "k1".into() }).unwrap();
        apply(&mut d, &Change::AddCut { clip: "c1".into(), id: "k2".into() }).unwrap();
        // one Cut, the whole frame; every layer of the movie shows it at once
        let cuts = d["clips"][0]["cuts"].as_array().unwrap();
        assert_eq!((cuts.len(), cuts[0]["id"].as_str(), cuts[0]["w"].as_f64(), cuts[0]["name"].as_str()), (1, Some("k1"), Some(1.0), Some("Cut")));
        assert_eq!((layer(&d, 0)["cutID"].as_str(), layer(&d, 1)["cutID"].as_str()), (Some("k1"), Some("k1")));
        // the corner pin, the mesh and its handles stay as they were
        let shaped = one_movie_two_layers()["seats"][0]["outputs"][0]["layers"][0]["look"].clone();
        assert_eq!(layer(&d, 0)["look"], shaped);
        // a layer that comes to the movie shows its Cut too
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c1".into(), id: "l3".into() }).unwrap();
        assert_eq!(layer(&d, 2)["cutID"], "k1");
        // changed: kept inside the frame, what is not known stays, a half made (open) path is kept
        d["clips"][0]["cuts"][0]["future"] = json!("kept");
        let cut = crate::show::Cut { id: "k1".into(), name: "face".into(), x: 0.9, y: -1.0, w: 0.4, h: 2.0, invert: false, open: true, more: vec![],
            shape: vec![crate::show::CutPoint { x: 0.5, y: 0.5, out: Some((0.6, 0.5)), inn: None }] };
        apply(&mut d, &Change::SetCut { clip: "c1".into(), cut: Box::new(cut) }).unwrap();
        let k = d["clips"][0]["cuts"][0].clone();
        assert_eq!((k["name"].as_str(), k["x"].as_f64(), k["y"].as_f64(), k["h"].as_f64(), k["future"].as_str()), (Some("face"), Some(0.6), Some(0.0), Some(1.0), Some("kept")));
        assert_eq!(k["shape"][0]["ox"], json!(0.6));
        assert!(k["shape"][0].get("ix").is_none());
        assert_eq!(k["open"], json!(true));
        assert!(k.get("paths").is_none(), "no further paths: nothing written");
        let read = crate::show::ShowFile::parse(&d.to_string(), std::path::Path::new("x.syncshow")).unwrap();
        assert_eq!(read.clips[0].cuts[0].shape.len(), 1, "the pen goes on from what is there");
        // deleted: the layers show the whole movie again; no empty list is left behind
        apply(&mut d, &Change::RemoveCut { clip: "c1".into(), cut: "k1".into() }).unwrap();
        assert!(d["seats"][0]["outputs"][0]["layers"].as_array().unwrap().iter().all(|l| l.get("cutID").is_none()));
        assert!(d["clips"][0].get("cuts").is_none());
        assert_eq!(layer(&d, 0)["look"], shaped, "deleting the Cut keeps them too");
    }
    #[test]
    fn a_layer_moved_to_a_movie_with_another_cut_keeps_its_shape_and_a_following_mesh_is_made_again() {
        let part = |x: f64| json!([{ "x": 0, "y": 0 }, { "x": x, "y": 0 }, { "x": x, "y": 1 }, { "x": 0, "y": 1 }]);
        let moved: Vec<f64> = (0..18).map(|i| if i == 8 { 0.1 } else { 0.0 }).collect();
        let look = json!({ "corners": [0,0,1,0,1,1,0,1], "mesh": moved, "meshTan": [0.1], "meshFitOn": true, "meshCols": 2, "meshRows": 2, "meshFit": [] });
        let mut d = json!({ "clips": [ { "id": "c0", "path": "z.mp4" },
                { "id": "c1", "path": "a.mp4", "cuts": [{ "id": "k1", "x": 0, "y": 0, "w": 1, "h": 1, "shape": part(1.0) }] },
                { "id": "c2", "path": "b.mp4", "cuts": [{ "id": "k2", "x": 0, "y": 0, "w": 1, "h": 1, "shape": part(0.5) }] } ],
            "seats": [{ "outputs": [{ "layers": [{ "id": "l1", "clipID": "c1", "cutID": "k1", "look": look.clone() },
                { "id": "l2", "clipID": "c0", "look": look.clone() }] }] }] });
        // a layer with its own Cut keeps it (Mac #183): b.mp4 already has a Cut, so a copy of its entry takes it
        apply(&mut d, &Change::LayerClip { layer: "l1".into(), clip: "c2".into() }).unwrap();
        let l = layer_mut(&mut d, "l1").unwrap().clone();
        let entry = d["clips"].as_array().unwrap().iter().find(|c| c["id"] == l["clipID"]).unwrap().clone();
        assert_ne!(l["clipID"], "c2");
        assert_eq!((entry["path"].as_str(), entry["cuts"][0]["id"].clone()), (Some("b.mp4"), l["cutID"].clone()));
        assert_eq!(entry["cuts"][0]["shape"], part(1.0));
        assert_eq!(d["clips"][2]["cuts"][0]["id"], "k2");
        for key in ["corners", "mesh", "meshTan"] { assert_eq!(l["look"][key], look[key], "{key}"); }
        // a layer without a Cut takes the new movie's, and its following lattice is made again from it
        apply(&mut d, &Change::LayerClip { layer: "l2".into(), clip: "c2".into() }).unwrap();
        let l = layer_mut(&mut d, "l2").unwrap().clone();
        assert_eq!(l["cutID"], "k2");
        for key in ["corners", "mesh", "meshTan"] { assert_eq!(l["look"][key], look[key], "{key}"); }
        // the lattice is the new Cut's: its right edge at the middle of the picture
        assert!((l["look"]["meshFit"][4].as_f64().unwrap() - 0.5).abs() < 1e-6, "{}", l["look"]["meshFit"]);
    }
    #[test]
    fn duplicating_a_layer_with_a_cut_copies_the_movie_entry_and_the_cut() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddCut { clip: "c1".into(), id: "k1".into() }).unwrap();
        d["seats"][0]["outputs"][0]["layers"][0]["look"]["corners"] = json!([0,0,1,0,1,1,0,1]);
        apply(&mut d, &Change::DuplicateLayer { layer: "l1".into(), id: "copy".into() }).unwrap();
        let (copy, new) = (layer(&d, 1), d["clips"][2].clone());
        assert_eq!((copy["id"].as_str(), copy["clipID"].as_str(), copy["cutID"].as_str()), (Some("copy"), new["id"].as_str(), new["cuts"][0]["id"].as_str()));
        assert_eq!((new["path"].as_str(), new["folder"].as_str(), new["cuts"][0]["id"].as_str()), (Some("a.mp4"), Some("f"), Some("k2")));
        // the copy keeps its corners, and its Cut changes on its own
        assert_eq!((layer(&d, 0)["cutID"].as_str(), copy["look"]["corners"].as_array().map(|a| a.len())), (Some("k1"), Some(8)));
        // without a Cut, a duplicate shows the same entry
        apply(&mut d, &Change::RemoveCut { clip: "c1".into(), cut: "k1".into() }).unwrap();
        apply(&mut d, &Change::DuplicateLayer { layer: "l2".into(), id: "plain".into() }).unwrap();
        assert_eq!(d["clips"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn a_show_with_several_cuts_is_split_so_it_looks_the_same() {
        let k = |id: &str, x: f64| json!({ "id": id, "name": id, "x": x, "y": 0.0, "w": 0.5, "h": 0.5, "shape": [], "invert": false });
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4", "folder": "f", "cuts": [k("k1", 0.0), k("k2", 0.5), k("unused", 0.2)] } ],
            "seats": [ { "name": "A", "outputs": [ { "name": "Screen 1", "layers": [
                { "id": "l1", "clipID": "c1", "cutID": "k1" }, { "id": "l2", "clipID": "c1", "cutID": "k2", "look": { "corners": [0,0,1,0,1,1,0,1] } },
                { "id": "l3", "clipID": "c1" }, { "id": "l4", "clipID": "c1", "cutID": "gone" } ] } ] },
              { "name": "B", "outputs": [ { "name": "Screen 1", "layers": [ { "id": "l5", "clipID": "c1", "cutID": "k2" } ] } ] } ] });
        normalize(&mut d).unwrap();
        let clips = d["clips"].as_array().unwrap().clone();
        let cut = |id: &str| clips.iter().find(|c| c["id"] == id).unwrap()["cuts"].clone();
        assert_eq!((clips.len(), cut("c1").as_array().map(|a| a.len()), cut("c1")[0]["id"].as_str()), (3, Some(1), Some("k1")));
        let (l2, l3, l5) = (layer(&d, 1), layer(&d, 2), d["seats"][1]["outputs"][0]["layers"][0].clone());
        // layers of the second Cut share one copy, in any seat, and keep their corners
        assert_eq!((cut(l2["clipID"].as_str().unwrap())[0]["id"].as_str(), l2["clipID"] == l5["clipID"], l2["look"]["corners"].as_array().map(|a| a.len())), (Some("k2"), true, Some(8)));
        // the whole movie goes onto a copy without a Cut
        assert_eq!((l3.get("cutID"), cut(l3["clipID"].as_str().unwrap()).is_null(), l3["clipID"] != "c1"), (None, true, true));
        // a Cut that is gone: the movie's Cut
        assert_eq!((layer(&d, 3)["clipID"].as_str(), layer(&d, 3)["cutID"].as_str()), (Some("c1"), Some("k1")));
        assert!(clips.iter().all(|c| c["path"] == "a.mp4" && c["folder"] == "f"));
        // read again: nothing more happens
        let again = { let mut e = d.clone(); normalize(&mut e).unwrap(); e };
        assert_eq!(again, d);
    }
    #[test]
    fn a_shape_following_mesh_follows_edits_made_here() {
        let mut d = json!({ "clips": [{ "id": "c1", "path": "a.mp4", "cuts": [{ "id": "k", "x": 0, "y": 0, "w": 1, "h": 1,
                "shape": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }, { "x": 0, "y": 1 }] }] }],
            "seats": [{ "outputs": [{ "layers": [{ "id": "l1", "clipID": "c1", "cutID": "k", "look": { "meshFitOn": true, "meshCols": 2, "meshRows": 2, "meshFit": [] } }] }] }] });
        let fit = |d: &Value| d["seats"][0]["outputs"][0]["layers"][0]["look"]["meshFit"].as_array().unwrap().iter().filter_map(Value::as_f64).collect::<Vec<_>>();
        apply(&mut d, &Change::MeshSize { layer: "l1".into(), points: 3 }).unwrap();
        assert_eq!(fit(&d).len(), 32);
        // the switch: off drops the lattice and the points' moves, on makes it again
        d["seats"][0]["outputs"][0]["layers"][0]["look"]["mesh"] = json!([0.1]);
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: true }).unwrap();
        assert_eq!(d["seats"][0]["outputs"][0]["layers"][0]["look"]["mesh"], json!([0.1]), "already on: nothing changes");
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: false }).unwrap();
        let look = &d["seats"][0]["outputs"][0]["layers"][0]["look"];
        assert!(look["meshFitOn"] == json!(false) && look.get("meshFit").is_none() && look["mesh"] == json!([]), "{look}");
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: true }).unwrap();
        assert_eq!(fit(&d).len(), 32);
        let mut k = crate::show::Cut::read(&d["clips"][0]["cuts"][0]).unwrap();
        for p in &mut k.shape { p.x *= 0.5; }
        apply(&mut d, &Change::SetCut { clip: "c1".into(), cut: Box::new(k) }).unwrap();
        assert!(fit(&d).iter().step_by(2).all(|u| *u <= 0.5 + 1e-9) && fit(&d)[6] > 0.49);
        apply(&mut d, &Change::RemoveCut { clip: "c1".into(), cut: "k".into() }).unwrap();
        assert!(fit(&d).is_empty());
    }

    #[test]
    fn replacing_a_layers_clip_takes_the_new_movies_cut() {
        let cut = json!({ "id": "k1", "name": "Cut", "x": 0.25, "y": 0.25, "w": 0.5, "h": 0.5, "invert": false,
            "shape": [ { "x": 0.1, "y": 0.1 }, { "x": 0.9, "y": 0.2 }, { "x": 0.5, "y": 0.9 } ] });
        let other = json!({ "id": "k9", "name": "Cut", "x": 0.0, "y": 0.0, "w": 1.0, "h": 1.0 });
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4", "cuts": [cut] }, { "id": "c2", "path": "b.mp4" },
                { "id": "c3", "path": "c.mp4", "cuts": [other] }, { "id": "c4", "path": "d.mp4" } ],
            "seats": [ { "name": "A", "outputs": [ { "name": "Screen 1", "layers": [ { "id": "l1", "clipID": "c1", "cutID": "k1", "look": { "corners": [0,0,1,0,1,1,0,1] } }, { "id": "l2", "clipID": "c4" } ] } ] } ] });
        let to = |d: &mut Value, clip: &str| apply(d, &Change::LayerClip { layer: "l1".into(), clip: clip.into() }).unwrap();
        // the layer keeps its Cut (Mac #183): no Cut there and nobody else on it, so it is copied there
        to(&mut d, "c2");
        let k = layer(&d, 0)["cutID"].as_str().unwrap().to_string();
        assert_ne!(k, "k1");
        assert_eq!((d["clips"][1]["cuts"][0]["id"].as_str(), &d["clips"][1]["cuts"][0]["shape"]), (Some(k.as_str()), &d["clips"][0]["cuts"][0]["shape"]));
        assert_eq!(layer(&d, 0)["look"]["corners"].as_array().map(|a| a.len()), Some(8));
        // a movie with a Cut of its own: another entry of the same file takes the layer's Cut, the old entry keeps its own
        to(&mut d, "c3");
        let now = layer(&d, 0)["clipID"].as_str().unwrap().to_string();
        let entry = d["clips"].as_array().unwrap().iter().find(|c| c["id"] == now.as_str()).unwrap().clone();
        assert_eq!((entry["path"].as_str(), entry["cuts"][0]["id"] == layer(&d, 0)["cutID"]), (Some("c.mp4"), true));
        assert_eq!(d["clips"][2]["cuts"][0]["id"], "k9");
        // a layer without a Cut takes the movie's (another layer uses it, so nothing is put on it)
        let mut e = d.clone();
        layer_mut(&mut e, "l1").unwrap().as_object_mut().unwrap().remove("cutID");
        apply(&mut e, &Change::LayerClip { layer: "l1".into(), clip: "c4".into() }).unwrap();
        assert_eq!((layer(&e, 0).get("cutID"), e["clips"][3].get("cuts")), (None, None));
        apply(&mut e, &Change::LayerClip { layer: "l1".into(), clip: "c3".into() }).unwrap();
        assert_eq!(layer(&e, 0)["cutID"], "k9");
    }
    #[test]
    fn the_loop_stops_following_a_movie_with_its_last_layer() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::Loop { together: true, length: 4.0, clip: Some("c1".into()) }).unwrap();
        apply(&mut d, &Change::RemoveLayer { layer: "l1".into() }).unwrap();
        assert_eq!(d["loopClip"], "c1", "another layer still shows it");
        apply(&mut d, &Change::RemoveLayers { layers: vec!["l2".into()] }).unwrap();
        assert_eq!((d.get("loopClip"), d["loopLength"].as_f64(), d["clips"].as_array().map(|a| a.len())), (None, Some(4.0), Some(2)));
    }
    #[test]
    fn a_movie_s_cut_goes_with_its_last_layer() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddCut { clip: "c1".into(), id: "k1".into() }).unwrap();
        assert_eq!(layer(&d, 0)["cutID"], "k1");
        // another layer still uses the movie: the Cut stays
        apply(&mut d, &Change::RemoveLayer { layer: "l1".into() }).unwrap();
        assert!(d["clips"][0]["cuts"].as_array().is_some_and(|a| a.len() == 1));
        // the last one goes: the Cut too; a layer made from the movie again has none
        apply(&mut d, &Change::RemoveLayers { layers: vec!["l2".into()] }).unwrap();
        assert!(d["clips"][0].get("cuts").is_none());
        let screen = text(&d["seats"][0]["outputs"][0], "id").to_string();
        apply(&mut d, &Change::AddLayer { screen, clip: "c1".into(), id: "l9".into() }).unwrap();
        assert!(d["seats"][0]["outputs"][0]["layers"].as_array().unwrap().iter().all(|l| l.get("cutID").is_none()));
    }    fn first_screen(d: &Value, seat: usize) -> String { text(&d["seats"][seat]["outputs"][0], "id").to_string() }
    #[test]
    fn a_screen_moves_to_another_seat_with_its_layers() {
        let mut d = sample();
        let (b, a) = (first_screen(&d, 1), text(&d["seats"][0], "id").to_string());
        let to_a = Change::MoveScreen { screen: b.clone(), seat: a.clone() };
        assert!(apply(&mut d, &to_a).is_err(), "a seat keeps one Screen");
        apply(&mut d, &Change::AddScreen { seat: "B".into(), id: "two".into(), name: "Screen 2".into(), display: 1 }).unwrap();
        let moved = d["seats"][1]["outputs"][0].clone();
        apply(&mut d, &to_a).unwrap();
        assert_eq!((d["seats"][0]["outputs"].as_array().unwrap().len(), d["seats"][1]["outputs"].as_array().unwrap().len()), (2, 1));
        assert_eq!(d["seats"][0]["outputs"][1], moved, "as it was, at the end");
        assert_eq!(d["seats"][1]["outputs"][0]["id"], "two");
        let before = d.clone();
        apply(&mut d, &to_a).unwrap();
        assert_eq!(d, before, "already there");
        assert!(apply(&mut d, &Change::MoveScreen { screen: "two".into(), seat: "gone".into() }).is_err());
    }
    #[test]
    fn screens_are_added_moved_and_removed_with_one_full_to_a_display() {
        let mut d = sample();
        let a = first_screen(&d, 1);
        assert!(apply(&mut d, &Change::RemoveScreen { screen: a.clone() }).is_err(), "one Screen stays");
        apply(&mut d, &Change::AddScreen { seat: "B".into(), id: "two".into(), name: "Screen 2".into(), display: 1 }).unwrap();
        assert_eq!(d["seats"][1]["outputs"][1]["layers"][0]["clipID"], "c1");
        let full = |d: &Value, k: usize| d["seats"][1]["outputs"][k]["fullscreen"] == json!(true);
        apply(&mut d, &Change::ScreenFull { screen: a.clone(), on: true }).unwrap();
        apply(&mut d, &Change::ScreenFull { screen: "two".into(), on: true }).unwrap();
        assert!(full(&d, 0) && full(&d, 1), "different displays");
        // moved onto the first one's display: the one just moved stays full
        apply(&mut d, &Change::ScreenDisplay { screen: "two".into(), display: 0 }).unwrap();
        assert!(!full(&d, 0) && full(&d, 1));
        apply(&mut d, &Change::RemoveScreen { screen: a }).unwrap();
        assert_eq!(d["seats"][1]["outputs"].as_array().unwrap().len(), 1);
        // the other seat's Screen is as it was
        assert!(d["seats"][0]["outputs"][0].get("fullscreen").is_none());
    }
    #[test]
    fn the_old_screen_names_read_as_screen() {
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4" } ], "seats": [ { "name": "A", "outputs": [
            { "name": "出力 2" }, { "name": "Output" }, { "name": "練習の出力" }, { "name": "出力 左" }, { "name": "Output 3", "blend": {} } ] } ] });
        normalize(&mut d).unwrap();
        let names: Vec<&str> = d["seats"][0]["outputs"].as_array().unwrap().iter().map(|o| text(o, "name")).collect();
        assert_eq!(names, ["Screen 2", "Screen", "練習の Screen", "出力 左", "Output 3"]);
    }
    #[test]
    fn a_show_from_before_seats_gets_one() {
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4" } ], "outputs": [ { "name": "o", "layers": [ { "clipID": "c1" } ] } ] });
        normalize(&mut d).unwrap();
        assert_eq!(d["seats"][0]["name"], "A");
        assert!(!id(&d, 0, 0).is_empty());
        let again = { let mut e = d.clone(); normalize(&mut e).unwrap(); e };
        assert_eq!(again, d);
        assert!(normalize(&mut json!({ "x": 1 })).is_err());
    }
    #[test]
    fn layers_are_added_moved_copied_and_removed() {
        let mut d = sample();
        let screen = first_screen(&d, 1);
        apply(&mut d, &Change::AddLayer { screen, clip: "c1".into(), id: "n".into() }).unwrap();
        assert_eq!(ids(&d, 1), ["c1", "c2", "c1"]);
        apply(&mut d, &Change::MoveLayer { layer: "n".into(), by: -1 }).unwrap();
        assert_eq!(ids(&d, 1), ["c1", "c1", "c2"]);
        let front = id(&d, 1, 2);
        assert!(apply(&mut d, &Change::MoveLayer { layer: front.clone(), by: 1 }).is_err());
        apply(&mut d, &Change::DuplicateLayer { layer: front.clone(), id: "copy".into() }).unwrap();
        assert_eq!(ids(&d, 1), ["c1", "c1", "c2", "c2"]);
        apply(&mut d, &Change::RemoveLayer { layer: "copy".into() }).unwrap();
        apply(&mut d, &Change::LayerClip { layer: front, clip: "c1".into() }).unwrap();
        assert_eq!(ids(&d, 1), ["c1", "c1", "c1"]);
        assert_eq!(ids(&d, 0), ["c1"], "the other seat is untouched");
    }
    fn ids_of_layers(d: &Value) -> Vec<String> {
        d["seats"][1]["outputs"][0]["layers"].as_array().unwrap().iter().map(|l| text(l, "id").to_string()).collect()
    }
    #[test]
    fn the_arrows_keep_a_folders_layers_together() {
        let mut d = sample();
        let screen = first_screen(&d, 1);
        for id in ["x", "y"] { apply(&mut d, &Change::AddLayer { screen: screen.clone(), clip: "c1".into(), id: id.into() }).unwrap(); }
        // back first: p, q, x, y; q and x in a folder
        let (p, q) = (id(&d, 1, 0), id(&d, 1, 1));
        apply(&mut d, &Change::FolderNew { screen: Some(screen), id: "f".into(), name: "F".into(), members: vec![q.clone(), "x".into()] }).unwrap();
        assert_eq!(ids_of_layers(&d), [p.clone(), q.clone(), "x".into(), "y".into()]);
        assert!(apply(&mut d, &Change::MoveLayer { layer: "x".into(), by: 1 }).is_err(), "not out of its folder");
        assert!(apply(&mut d, &Change::MoveLayer { layer: q.clone(), by: -1 }).is_err());
        apply(&mut d, &Change::MoveLayer { layer: "x".into(), by: -1 }).unwrap();
        assert_eq!(ids_of_layers(&d), [p.clone(), "x".into(), q.clone(), "y".into()], "inside it moves");
        apply(&mut d, &Change::MoveLayer { layer: "y".into(), by: -1 }).unwrap();
        assert_eq!(ids_of_layers(&d), [p.clone(), "y".into(), "x".into(), q.clone()], "over the whole folder");
        apply(&mut d, &Change::MoveLayer { layer: "y".into(), by: 1 }).unwrap();
        assert_eq!(ids_of_layers(&d), [p, "x".into(), q, "y".into()]);
    }
    #[test]
    fn a_layer_is_dragged_to_a_place_and_names_are_set() {
        let mut d = sample();
        let screen = first_screen(&d, 1);
        apply(&mut d, &Change::AddLayer { screen, clip: "c1".into(), id: "n".into() }).unwrap();
        // back first in the file: c1, c2, n(c1). n is in front; drop it under the others
        let (one, two) = (id(&d, 1, 0), id(&d, 1, 1));
        apply(&mut d, &Change::DropLayer { layer: "n".into(), target: one.clone(), below: true }).unwrap();
        assert_eq!(id(&d, 1, 0), "n");
        apply(&mut d, &Change::DropLayer { layer: "n".into(), target: two, below: true }).unwrap();
        assert_eq!(id(&d, 1, 1), "n");
        // into a folder by the row it is dropped on, and the folder moves with both
        let screen = text(&d["seats"][1]["outputs"][0], "id").to_string();
        apply(&mut d, &Change::FolderNew { screen: Some(screen), id: "f".into(), name: "F".into(), members: vec![one.clone()] }).unwrap();
        apply(&mut d, &Change::DropLayer { layer: "n".into(), target: one.clone(), below: false }).unwrap();
        assert_eq!(d["seats"][1]["outputs"][0]["layers"].as_array().unwrap().iter().filter(|l| text(l, "folder") == "f").count(), 2);
        let other = ids_of_layers(&d).into_iter().find(|x| x != "n" && x != &one).unwrap();
        apply(&mut d, &Change::DropFolder { folder: "f".into(), target: other.clone(), below: false }).unwrap();
        assert_eq!(ids_of_layers(&d), [other.clone(), one.clone(), "n".to_string()], "the file keeps the back first");
        apply(&mut d, &Change::DropFolder { folder: "f".into(), target: other.clone(), below: true }).unwrap();
        assert_eq!(ids_of_layers(&d), [one.clone(), "n".to_string(), other]);
        assert!(apply(&mut d, &Change::DropLayer { layer: "n".into(), target: "gone".into(), below: true }).is_err());
        apply(&mut d, &Change::RenameLayer { layer: "n".into(), name: "  Sky ".into() }).unwrap();
        let n = |d: &Value| d["seats"][1]["outputs"][0]["layers"].as_array().unwrap().iter().find(|l| text(l, "id") == "n").unwrap().clone();
        assert_eq!(n(&d)["name"], "Sky");
        apply(&mut d, &Change::RenameLayer { layer: "n".into(), name: "".into() }).unwrap();
        assert!(n(&d).get("name").is_none());
        let screen = text(&d["seats"][1]["outputs"][0], "id").to_string();
        apply(&mut d, &Change::RenameScreen { screen: screen.clone(), name: "Wall".into() }).unwrap();
        assert_eq!(d["seats"][1]["outputs"][0]["name"], "Wall");
        assert!(apply(&mut d, &Change::RenameScreen { screen, name: " ".into() }).is_err());
    }
    #[test]
    fn corners_mesh_crop_mask_and_blend() {
        let mut d = sample();
        let l = id(&d, 1, 0);
        apply(&mut d, &Change::Corners { layer: l.clone(), corners: Some([0.1, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]) }).unwrap();
        apply(&mut d, &Change::MeshSize { layer: l.clone(), points: 99 }).unwrap();
        apply(&mut d, &Change::Number { layer: l.clone(), field: Field::CropL, value: 2.0 }).unwrap();
        apply(&mut d, &Change::Number { layer: l.clone(), field: Field::Feather, value: 0.9 }).unwrap();
        apply(&mut d, &Change::Mask { layer: l.clone(), path: Some("masks/m.png".into()) }).unwrap();
        apply(&mut d, &Change::MaskInvert { layer: l.clone(), on: true }).unwrap();
        let layer = &d["seats"][1]["outputs"][0]["layers"][0];
        assert_eq!((layer["look"]["meshCols"].as_u64(), layer["look"]["cropL"].as_f64(), layer["look"]["feather"].as_f64()), (Some(8), Some(0.5), Some(0.25)));
        assert_eq!((layer["mask"].as_str(), layer["maskInvert"].as_bool()), (Some("masks/m.png"), Some(true)));
        apply(&mut d, &Change::Corners { layer: l.clone(), corners: None }).unwrap();
        apply(&mut d, &Change::Mask { layer: l.clone(), path: None }).unwrap();
        assert!(d["seats"][1]["outputs"][0]["layers"][0]["look"].get("corners").is_none());
        assert!(d["seats"][1]["outputs"][0]["layers"][0].get("mask").is_none());
        // an old file's blend on a layer moves to the Screen
        d["seats"][1]["outputs"][0]["layers"][0]["look"]["blendL"] = json!(0.2);
        let screen = text(&d["seats"][1]["outputs"][0], "id").to_string();
        apply(&mut d, &Change::Blend { screen, edge: Edge::Right, value: 0.1 }).unwrap();
        assert_eq!(d["seats"][1]["outputs"][0]["blend"], json!({ "l": 0.2, "r": 0.1, "t": 0.0, "b": 0.0, "gamma": 2.2 }));
    }
    #[test]
    fn seats_are_added_copied_renamed_and_removed_and_layers_tiled() {
        let mut d = sample();
        apply(&mut d, &Change::AddSeat { id: "new".into() }).unwrap();
        assert_eq!((d["seats"][2]["name"].as_str(), d["seats"][2]["outputs"].as_array().unwrap().len()), (Some("C"), 1));
        let b = text(&d["seats"][1], "id").to_string();
        apply(&mut d, &Change::DuplicateSeat { seat: b.clone(), id: "copy".into() }).unwrap();
        assert_eq!(d["seats"][3]["name"], "D");
        assert_eq!(ids(&d, 3), ids(&d, 1));
        assert_ne!(id(&d, 3, 0), id(&d, 1, 0), "the copy's layers have ids of their own");
        assert!(apply(&mut d, &Change::RenameSeat { seat: b.clone(), name: "A".into() }).is_err());
        apply(&mut d, &Change::RenameSeat { seat: b.clone(), name: " Wall ".into() }).unwrap();
        assert_eq!(d["seats"][1]["name"], "Wall");
        let screen = first_screen(&d, 1);
        apply(&mut d, &Change::Tile { screen }).unwrap();
        // two layers: side by side, the front one (last in the file) on the left
        let corners = |l: usize| d["seats"][1]["outputs"][0]["layers"][l]["look"]["corners"].clone();
        assert_eq!(corners(1), json!([0.0, 0.0, 0.5, 0.0, 0.5, 1.0, 0.0, 1.0]));
        assert_eq!(corners(0), json!([0.5, 0.0, 1.0, 0.0, 1.0, 1.0, 0.5, 1.0]));
        assert_eq!(grid_corners(4)[2], [0.0, 0.0, 0.5, 0.0, 0.5, 0.5, 0.0, 0.5]);
        for seat in ["new", "copy", &b] { apply(&mut d, &Change::RemoveSeat { seat: seat.into() }).unwrap(); }
        let last = text(&d["seats"][0], "id").to_string();
        assert!(apply(&mut d, &Change::RemoveSeat { seat: last }).is_err(), "one seat stays");
    }
    #[test]
    fn several_rows_go_as_one_step_and_a_layer_gets_a_movie_of_its_own() {
        let mut d = sample();
        let before = d.clone();
        assert!(apply(&mut d, &Change::RemoveClips { clips: vec!["c1".into(), "c2".into()] }).is_err(), "one clip stays");
        assert_eq!(d, before);
        let (a, b) = (id(&d, 1, 0), id(&d, 1, 1));
        apply(&mut d, &Change::LayerNewClip { layer: a.clone(), path: "new.mp4".into() }).unwrap();
        assert_eq!((d["clips"][2]["path"].as_str(), ids(&d, 1)[0].as_str()), (Some("new.mp4"), "c3"));
        apply(&mut d, &Change::RemoveLayers { layers: vec![a, b] }).unwrap();
        assert!(ids(&d, 1).is_empty());
        apply(&mut d, &Change::RemoveClips { clips: vec!["c2".into(), "c3".into()] }).unwrap();
        assert_eq!(d["clips"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn sound_is_kept_per_seat_and_mirrored_for_this_one() {
        let mut d = sample();
        apply(&mut d, &Change::AudioOn { seat: "B".into(), on: true }).unwrap();
        apply(&mut d, &Change::AudioClip { seat: "B".into(), clip: "c1".into() }).unwrap();
        assert!(apply(&mut d, &Change::AudioClip { seat: "B".into(), clip: "nope".into() }).is_err());
        let f = for_file(&d, "B");
        assert_eq!((f["audioOn"].as_bool(), f["audioClip"].as_str()), (Some(true), Some("c1")));
        assert!(for_file(&d, "A").get("audioOn").is_none());
    }
    #[test]
    fn a_seat_keeps_its_own_volume_and_output() {
        let mut d = sample();
        assert_eq!(seat_audio(&d, "B"), (1.0, None));
        apply(&mut d, &Change::AudioVolume { seat: "B".into(), volume: 1.7 }).unwrap();
        apply(&mut d, &Change::AudioDevice { seat: "B".into(), device: Some("HDMI".into()) }).unwrap();
        assert_eq!(seat_audio(&d, "B"), (1.0, Some("HDMI".into())));
        apply(&mut d, &Change::AudioVolume { seat: "B".into(), volume: 0.25 }).unwrap();
        assert_eq!(seat_audio(&d, "B").0, 0.25);
        assert_eq!(seat_audio(&d, "A"), (1.0, None), "another seat is not touched");
        let f = for_file(&d, "B");
        assert_eq!((f["audioVolume"].as_f64(), f["audioDevice"].as_str()), (Some(0.25), Some("HDMI")));
        apply(&mut d, &Change::AudioDevice { seat: "B".into(), device: None }).unwrap();
        assert_eq!(seat_audio(&d, "B").1, None);
    }
    #[test]
    fn clearing_keeps_the_footage_and_a_new_show_is_empty() {
        let mut d = sample();
        normalize(&mut d).unwrap();
        d["footageFolders"] = json!([{ "id": "f1", "name": "Act 1", "open": true }]);
        d["clips"][0]["folder"] = json!("f1");
        let me = text(&d["seats"][1], "id").to_string();
        let before = d.clone();
        apply(&mut d, &Change::ClearShow { seat: me.clone() }).unwrap();
        // the movies and folders stay, the same show; one seat (this PC's), one empty Screen; no sound settings
        assert_eq!((&d["id"], &d["clips"], &d["footageFolders"]), (&before["id"], &before["clips"], &before["footageFolders"]));
        let seats = d["seats"].as_array().unwrap();
        assert_eq!((seats.len(), text(&seats[0], "id"), text(&seats[0], "name")), (1, me.as_str(), "B"));
        assert!(seats[0].get("audioClip").is_none());
        let outs = seats[0]["outputs"].as_array().unwrap();
        assert_eq!((outs.len(), text(&outs[0], "name"), outs[0]["layers"].as_array().map(|a| a.len())), (1, "Screen 1", Some(0)));
        let read = crate::show::ShowFile::parse(&d.to_string(), std::path::Path::new("x.syncshow")).unwrap();
        assert_eq!((read.clips.len(), read.seats.len()), (2, 1));
        // a new show: nothing at all, another id
        let n = emptied(&before, &me, false);
        assert_eq!((n["clips"].as_array().map(|a| a.len()), n.get("footageFolders"), n["id"] == before["id"]), (Some(0), None, false));
        assert_eq!(text(&n["seats"][0], "name"), "B");
    }
    #[test]
    fn a_file_is_in_footage_once() {
        // Mac #194: adding a file that is there (without a Cut) reuses its entry
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": "b.mp4", "cuts": [{ "id": "k1", "x": 0, "y": 0, "w": 1, "h": 1 }] } ],
            "seats": [{ "outputs": [{ "id": "o1", "layers": [{ "id": "l1", "clipID": "c1" }] }] }] });
        apply(&mut d, &Change::AddClips { screen: "o1".into(), paths: vec!["a.mp4".into(), "b.mp4".into()] }).unwrap();
        let clips = d["clips"].as_array().unwrap().clone();
        assert_eq!(clips.len(), 3, "a.mp4 reused; b.mp4's entry has a Cut, so a new one: {clips:?}");
        assert_eq!(d["seats"][0]["outputs"][0]["layers"][1]["clipID"], "c1");
        apply(&mut d, &Change::LayerNewClip { layer: "l1".into(), path: "b.mp4".into() }).unwrap();
        assert_eq!(d["clips"].as_array().unwrap().len(), 3, "the Cut-less b.mp4 is reused");
        // a show read with the same file twice: the Cut-less ones become one; layers, audio and loop follow
        let mut e = json!({ "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": "a.mp4" }, { "id": "c3", "path": "a.mp4", "cuts": [{ "id": "k1", "x": 0, "y": 0, "w": 1, "h": 1 }] } ],
            "loopClip": "c2",
            "seats": [{ "audioClip": "c2", "outputs": [{ "layers": [{ "id": "l1", "clipID": "c2" }, { "id": "l2", "clipID": "c3", "cutID": "k1" }] }] }] });
        normalize(&mut e).unwrap();
        let ids: Vec<&str> = e["clips"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["c1", "c3"]);
        assert_eq!((e["loopClip"].as_str(), e["seats"][0]["audioClip"].as_str()), (Some("c1"), Some("c1")));
        assert_eq!((e["seats"][0]["outputs"][0]["layers"][0]["clipID"].as_str(), e["seats"][0]["outputs"][0]["layers"][1]["clipID"].as_str()), (Some("c1"), Some("c3")));
        assert!(!merge_duplicate_clips(&mut e), "read again: nothing more");
    }
    #[test]
    fn clips_are_added_with_a_layer_and_removed_with_theirs() {
        let mut d = sample();
        let screen = first_screen(&d, 1);
        apply(&mut d, &Change::AddClips { screen, paths: vec!["movies/c.mp4".into()] }).unwrap();
        assert_eq!(d["clips"][2]["id"], "c3");
        assert_eq!(ids(&d, 1), ["c1", "c2", "c3"]);
        apply(&mut d, &Change::RemoveClip { clip: "c2".into() }).unwrap();
        assert_eq!(ids(&d, 1), ["c1", "c3"]);
        assert!(d["seats"][1].get("audioClip").is_none());
        apply(&mut d, &Change::RemoveClip { clip: "c3".into() }).unwrap();
        assert!(apply(&mut d, &Change::RemoveClip { clip: "c1".into() }).is_err(), "one clip stays");
    }
    #[test]
    fn the_loop_is_kept_as_the_mac_reads_it() {
        let mut d = sample();
        apply(&mut d, &Change::Loop { together: true, length: 0.2, clip: Some("c1".into()) }).unwrap();
        assert_eq!((d["loopLength"].as_f64(), text(&d, "loopClip")), (Some(0.5), "c1"));
        apply(&mut d, &Change::Loop { together: false, length: 0.0, clip: None }).unwrap();
        assert!(d.get("loopClip").is_none() && d["loopTogether"] == false);
    }
    #[test]
    fn paths_a_mac_can_read() {
        let show = Path::new(r"C:\Shows\Piece");
        assert_eq!(path_for_show(Path::new(r"c:\shows\piece\movies\a.mp4"), show), "movies/a.mp4");
        assert_eq!(path_for_show(Path::new(r"D:\other\a.mp4"), show), "D:/other/a.mp4");
        assert_eq!(path_for_show(Path::new(r"C:\Shows\Piece2\a.mp4"), show), "C:/Shows/Piece2/a.mp4");
        let mut d = sample();
        repath(&mut d, |p| (p == "a.mp4").then(|| PathBuf::from(r"C:\Shows\Piece\a.mp4")), Path::new(r"C:\Shows\Other"));
        assert_eq!(d["clips"][0]["path"], "C:/Shows/Piece/a.mp4");
        assert_eq!(d["clips"][1]["path"], "/Users/someone/b.mp4");
    }
    #[test]
    fn quick_repeats_are_one_undo_step() {
        let mut h = History::default();
        let t = Instant::now();
        let (a, b, c) = (json!(1), json!(2), json!(3));
        h.record(a.clone(), "opacity x", t);
        h.record(b.clone(), "opacity x", t + Duration::from_millis(100));
        assert_eq!(h.undo(&c), Some(a.clone()));
        assert_eq!(h.redo(&a), Some(c.clone()));
        h.record(c.clone(), "opacity x", t + Duration::from_secs(5));
        h.record(json!(4), "loop", t + Duration::from_millis(5100));
        assert_eq!(h.undo(&json!(5)), Some(json!(4)));
        assert_eq!(h.undo(&json!(4)), Some(c));
    }
    #[test]
    fn others_seats_from_the_file_are_kept() {
        let base = sample();
        let mut mine = base.clone();
        apply(&mut mine, &Change::AddLayer { screen: first_screen(&base, 1), clip: "c1".into(), id: "mine".into() }).unwrap();
        let mut disk = base.clone();
        apply(&mut disk, &Change::AddLayer { screen: first_screen(&base, 0), clip: "c2".into(), id: "theirs".into() }).unwrap();
        list_mut(&mut disk, "clips").push(json!({ "id": "c9", "path": "z.mp4" }));
        let m = merge_from_disk(&base, &mine, &disk, "B");
        assert_eq!(ids(&m, 0), ["c1", "c2"]);
        assert_eq!(ids(&m, 1), ["c1", "c2", "c1"]);
        assert_eq!(m["clips"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn this_pcs_seat_is_merged_by_its_id_when_renamed() {
        let mut base = sample();
        normalize(&mut base).unwrap();
        let id = text(&base["seats"][1], "id").to_string();
        // renamed here, its name taken by the other seat; the file has changes to that other seat
        let mut mine = base.clone();
        apply(&mut mine, &Change::RenameSeat { seat: id.clone(), name: "Left".into() }).unwrap();
        mine["seats"][0]["name"] = json!("B");
        let mut disk = base.clone();
        disk["seats"][1]["audioOn"] = json!(true);
        let m = merge_from_disk(&base, &mine, &disk, &id);
        assert_eq!((text(&m["seats"][1], "name"), m["seats"][1].get("audioOn")), ("Left", None), "this PC's seat is not replaced");
        assert_eq!(m["seats"].as_array().unwrap().len(), 2);
        // the top level of the file (for old versions) is this PC's seat, found by id
        let mut doc = m.clone();
        doc["seats"][1]["audioVolume"] = json!(0.25);
        assert_eq!(for_file(&doc, &id)["audioVolume"].as_f64(), Some(0.25));
    }
    #[test]
    fn writing_replaces_the_file_whole_and_a_backup_keeps_the_old_one() {
        let dir = std::env::temp_dir().join(format!("win-player-edit-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let show = dir.join("x.syncshow");
        std::fs::write(&show, "\u{feff}{\"clips\":[]}").unwrap();
        let kept = back_up(&show, &dir.join("backups")).unwrap();
        write(&show, &json!({ "clips": [1] })).unwrap();
        assert_eq!(read(&show).unwrap()["clips"][0], 1);
        assert_eq!(read(&kept).unwrap()["clips"], json!([]));
        assert!(!show.with_extension("syncshow.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// This seat's volume (0...1, default 1) and output device name, as the file has them.
pub fn seat_audio(doc: &Value, seat: &str) -> (f64, Option<String>) {
    let s = doc["seats"].as_array().and_then(|a| a.iter().find(|s| text(s, "name") == seat));
    (s.and_then(|s| s["audioVolume"].as_f64()).map(|v| v.clamp(0.0, 1.0)).unwrap_or(1.0),
     s.and_then(|s| s["audioDevice"].as_str()).filter(|d| !d.is_empty()).map(String::from))
}
