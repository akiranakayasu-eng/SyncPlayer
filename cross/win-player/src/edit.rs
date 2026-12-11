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
    // a Slice belongs to its layer now (Mac #196): older shows' movie Cuts go onto their layers
    migrate_cuts_to_layers(doc);
    merge_duplicate_clips(doc);
    Ok(())
}

/// The Footage entry for a file: one entry per file (Mac #194, Akira 2026-12-05). The entry is reused; a new
/// one is made only when the file is not there yet (a Slice belongs to its layer, never to the entry).
fn clip_reusing(doc: &mut Value, path: &str) -> String {
    if let Some(c) = clips_of(doc).find(|c| text(c, "path") == path) { return text(c, "id").to_string(); }
    let id = new_clip_id(list_mut(doc, "clips"));
    list_mut(doc, "clips").push(json!({ "id": id, "path": path }));
    id
}

/// A show that has the same file twice in Footage (Show.swift mergeDuplicateClips, Mac #194): entries with the
/// same path become one; layers, the audio and the loop clip follow. Slices belong to layers, so nothing is lost.
/// "The same path" here is written the same once ./, .. and \ are taken out (`path_key`); with the show's
/// folder at hand, `merge_duplicate_clips_by` also finds copies of one file (Mac #300).
pub fn merge_duplicate_clips(doc: &mut Value) -> bool { merge_duplicate_clips_by(doc, &|p| path_key(p)) }

/// As `merge_duplicate_clips`, two entries being the same movie when `key` gives the same for their paths.
pub fn merge_duplicate_clips_by(doc: &mut Value, key: &dyn Fn(&str) -> String) -> bool {
    let mut keep: std::collections::HashMap<String, String> = Default::default();
    let mut remap: std::collections::HashMap<String, String> = Default::default();
    for c in clips_of(doc) {
        let (id, k) = (text(c, "id").to_string(), key(text(c, "path")));
        match keep.get(&k) { Some(kept) => { if *kept != id { remap.insert(id, kept.clone()); } } None => { keep.insert(k, id); } }
    }
    if remap.is_empty() { return false; }
    list_mut(doc, "clips").retain(|c| !remap.contains_key(text(c, "id")));
    let follow = |v: &mut Value, key: &str| {
        if let Some(n) = v.get(key).and_then(Value::as_str).and_then(|id| remap.get(id)).cloned() { v[key] = json!(n); }
    };
    for seat in list_mut(doc, "seats") {
        follow(seat, "audioClip");
        if let Some(rows) = seat.get_mut("sounds").and_then(Value::as_array_mut) { for r in rows.iter_mut() { follow(r, "clip"); } }
        if seat.get("sounds").is_some() { let list = sounds_of(seat); set_sounds(seat, &list); }   // one row per movie
    }
    each_layer(doc, |l| follow(l, "clipID"));
    follow(doc, "loopClip");
    true
}

/// A path written one way: \ as /, "." and "a/.." taken out (Show.swift fileKey's standardizing).
pub fn path_key(path: &str) -> String {
    let p = path.replace('\\', "/");
    let rooted = p.starts_with('/');
    let mut parts: Vec<&str> = vec![];
    for part in p.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().map(|l| *l != "..").unwrap_or(false) => { parts.pop(); }
            _ => parts.push(part),
        }
    }
    format!("{}{}", if rooted { "/" } else { "" }, parts.join("/"))
}

fn each_layer(doc: &mut Value, mut f: impl FnMut(&mut Value)) {
    for s in doc.get_mut("seats").and_then(Value::as_array_mut).into_iter().flatten() {
        for o in s.get_mut("outputs").and_then(Value::as_array_mut).into_iter().flatten() {
            for l in o.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten() { f(l); }
        }
    }
}

fn clips_of(doc: &Value) -> impl Iterator<Item = &Value> { doc["clips"].as_array().into_iter().flatten() }

/// Every Slice id in the show: each layer's own (`cut`), so an id is unique in the whole show.
fn cut_ids(doc: &Value) -> Vec<String> {
    let mut ids = vec![];
    for s in doc["seats"].as_array().into_iter().flatten() {
        for o in s["outputs"].as_array().into_iter().flatten() {
            for l in o["layers"].as_array().into_iter().flatten() {
                if let Some(id) = l.get("cut").and_then(|k| k.get("id")).and_then(Value::as_str) { ids.push(id.to_string()); }
            }
        }
    }
    ids
}

/// Opening an older show (Show.swift migrateCutsToLayers, Mac #196, Akira 2026-12-05): a Cut used to belong
/// to its movie (`clips[].cuts`, the layer pointing at it by `cutID`). Now a Slice belongs to its layer
/// (`cut`): every layer that showed one gets its own copy with a new id unique in the show, the movies'
/// lists go, and `cutID` goes; nothing looks different. A `cutID` that points at nothing is dropped.
pub fn migrate_cuts_to_layers(doc: &mut Value) {
    let old: std::collections::HashMap<String, Vec<Value>> = clips_of(doc)
        .filter_map(|c| Some((text(c, "id").to_string(), c["cuts"].as_array().filter(|a| !a.is_empty())?.clone()))).collect();
    let mut used: std::collections::HashSet<String> = cut_ids(doc).into_iter().collect();
    let mut n = 1;
    each_layer(doc, |l| {
        let key = text(l, "cutID").to_string();
        if let Some(o) = l.as_object_mut() { o.remove("cutID"); }
        if l.get("cut").is_some_and(Value::is_object) || key.is_empty() { return; }
        let Some(mut k) = old.get(text(l, "clipID")).and_then(|a| a.iter().find(|k| text(k, "id") == key)).cloned() else { return };
        while used.contains(&format!("k{n}")) { n += 1; }
        used.insert(format!("k{n}"));
        k["id"] = json!(format!("k{n}"));
        l["cut"] = k;
    });
    for c in doc.get_mut("clips").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(o) = c.as_object_mut() { o.remove("cuts"); }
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
    /// Ctrl+] / Ctrl+[ (Mac #385): each of `layers` one step to the front (`by` 1) or the back (-1), keeping their
    /// order; one at an edge stays, and a picked block stays together there. Folders as the arrows (MoveLayer).
    StepLayers { layers: Vec<String>, by: i32 },
    /// Ctrl+Shift+] / Ctrl+Shift+[ (Mac #385): `layers` to the very front / back of their Screen, out of any folder, their order kept.
    SendLayers { layers: Vec<String>, front: bool },
    /// Alt-click on an eye (Mac #394, After Effects' Solo): each layer's visibility at once, as one step.
    Visibility { layers: Vec<(String, bool)> },
    /// The crop frame dragged on the preview (Mac #391): left, right, top, bottom as fractions of the picture.
    Crop { layer: String, sides: [f64; 4] },
    /// The pivot dragged on the preview (Mac #392): its picture place (None = the middle) and the position that keeps
    /// the picture where it was.
    Pivot { layer: String, pivot: Option<(f64, f64)>, x: f64, y: f64 },
    /// Lock / unlock layers in the Preview (Mac #389): `locked` is written only when true.
    Lock { layers: Vec<String>, locked: bool },
    Number { layer: String, field: Field, value: f64 },
    LayerClip { layer: String, clip: String },
    /// A new layer in front of `screen`, showing `clip`.
    AddLayer { screen: String, clip: String, id: String },
    /// A new layer for each (clip, new id), in that order, so the last one is in front (Mac #122).
    /// One step to undo.
    /// `at`: dropped on the preview (Mac #361): every new layer's first Position (posX, posY; Screen widths and
    /// heights from the middle, y up), else the middle.
    AddLayers { screen: String, layers: Vec<(String, String)>, at: Option<(f64, f64)> },
    /// A new Screen for the seat, with a layer showing the show's first movie (AppModel.swift :1126).
    AddScreen { seat: String, id: String, name: String, display: u64 },
    RemoveScreen { screen: String },
    /// Several picked Screens as one step (Mac #423); each seat keeps at least one.
    RemoveScreens { screens: Vec<String> },
    /// A Screen, with its layers and adjustments, goes to another seat (that seat's id) (Mac #133).
    MoveScreen { screen: String, seat: String },
    /// A copy of a Screen with its layers, folders and Slices under new ids (Mac #288): next to it in its own seat,
    /// or at the end of `seat`'s; its name gets " 2", " 3"… when the seat has one like it. `ids`: the Screen's,
    /// then one for each of its folders and layers, in order (made by the caller, so the step can be redone).
    DuplicateScreen { screen: String, seat: Option<String>, ids: Vec<String> },
    ScreenDisplay { screen: String, display: u64 },
    ScreenFull { screen: String, on: bool },
    /// Screens' windows hidden or shown again (Mac #419): saved as `hidden`, left out when shown.
    ScreensHidden { screens: Vec<String>, hidden: bool },
    DuplicateLayer { layer: String, id: String },
    /// Several layers duplicated as one step (Mac #210: Ctrl+C / Ctrl+V, the menu with several picked): (layer, copy's id).
    DuplicateLayers { pairs: Vec<(String, String)> },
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
    /// Position and size at once (a frame corner's drag, Mac #379), one undo step for the drag.
    Place { layer: String, x: f64, y: f64, scale: f64 },
    /// 「Screen に対して均等配置」(Mac #379): each layer gets these corners (BL, BR, TR, TL) with its place, size,
    /// turn and mesh set back; one undo step.
    Spread { layers: Vec<(String, [f64; 8])> },
    /// Several picked layers moved, scaled or turned together in the preview (Mac #435): each layer's position,
    /// size and turn. `drag` names the drag, so one drag is one undo step.
    Group { drag: u64, layers: Vec<(String, f64, f64, f64, f64)> },
    Grid { layer: String, on: bool },
    /// The mesh follows the Cut's outline, or not (its points' moves start again).
    MeshFit { layer: String, on: bool },
    /// A new seat with one empty Screen, named by the first free letter (AppModel.swift addSeat).
    AddSeat { id: String },
    /// A copy of a seat (its Screens and layers) as a start for a similar place.
    DuplicateSeat { seat: String, id: String },
    RenameSeat { seat: String, name: String },
    RemoveSeat { seat: String },
    /// The seat's theme colour (an index into theme::LABELS; Orange = none written), as the Mac's Seat.color (#334).
    SeatColor { seat: String, color: u8 },
    /// A Screen's layers in a grid, the front one first (Show.swift arrangeGrid).
    Mask { layer: String, path: Option<String> },
    MaskInvert { layer: String, on: bool },
    Blend { screen: String, edge: Edge, value: f64 },
    /// This seat plays sound, and whose (Show.swift audioOn, audioClip).
    AudioOn { seat: String, on: bool },
    AudioClip { seat: String, clip: String },
    /// This seat's sound volume (0...1) and output device (name; None = the system's default).
    AudioVolume { seat: String, volume: f64 },
    AudioDevice { seat: String, device: Option<String> },
    /// One movie's sound on this seat (Show.swift SeatSound, Mac #402): on/off, volume, output (Some(None) = the
    /// system's default). Only a movie on the seat's layers has a sound; a row is made when first set.
    Sound { seat: String, clip: String, on: Option<bool>, volume: Option<f64>, device: Option<Option<String>> },
    /// One movie's right channel apart (Mac #483 #484): its own volume (Some(None) = back to the left's) and output
    /// (Some(None) = the same as the left; audio::SYSTEM_OUTPUT = the system's output).
    SoundSides { seat: String, clip: String, volume_r: Option<Option<f64>>, device_r: Option<Option<String>> },
    /// New movies (paths as they go into the file), into Footage only: no layer is made (Mac #299, Akira 2026-12-06).
    AddClips { paths: Vec<String> },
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
    /// The layer's Slice (a layer has at most one, Mac #196), with the id `id`: the whole frame at
    /// first. Nothing is added to a layer that has one.
    AddCut { layer: String, id: String },
    /// The layer's Slice: name, rectangle, outline and swap, as a whole (updateCut).
    SetCut { layer: String, cut: Box<crate::show::Cut> },
    /// The layer shows the whole movie again (removeCut).
    RemoveCut { layer: String, cut: String },
    /// Clear This Show (Mac #209): every layer, Slice, place, size, corner, seat setting and sound goes;
    /// the Footage (movies and folders) stays. `seat` (this PC's) is the one seat left, with one empty Screen.
    ClearShow { seat: String },
}

/// A Slice id no layer of the show has yet (k1, k2 …).
pub fn new_cut_id<'a>(taken: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..).map(|n| format!("k{n}")).find(|id| !taken.clone().any(|t| t == id)).unwrap_or_default()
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
    // Only the source changes: position, scale, corners, mesh, opacity and the layer's own Slice all stay
    // (Mac #196: a Slice belongs to its layer).
    if let Some(l) = layer_mut(doc, layer) { l["clipID"] = json!(clip); }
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
    let before: Vec<(String, Vec<String>, Vec<SeatSound>)> = doc["seats"].as_array().map(|a| a.iter().map(|s| (text(s, "id").to_string(), layer_clips(s), sounds_of(s))).collect()).unwrap_or_default();
    apply_change(doc, c)?;
    sounds_follow_layers(doc, &before);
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
        Change::StepLayers { layers, by } => {
            let by = by.signum();
            // the picked layers of the first one's Screen, in the file's order (back first)
            let mine = |doc: &mut Value| -> Option<Vec<String>> {
                for s in list_mut(doc, "seats") {
                    for o in list_mut(s, "outputs") {
                        let a = list_mut(o, "layers");
                        if a.iter().any(|l| layers.first().is_some_and(|f| text(l, "id") == f)) {
                            return Some(a.iter().map(|l| text(l, "id").to_string()).collect());
                        }
                    }
                }
                None
            };
            let all = mine(doc).ok_or_else(gone)?;
            let picked: Vec<String> = all.iter().filter(|id| layers.contains(id)).cloned().collect();
            if by == 0 { return Ok(()); }
            let walk: Vec<String> = if by > 0 { picked.iter().rev().cloned().collect() } else { picked.clone() };
            for id in walk {
                let now = mine(doc).unwrap_or_default();
                let Some(k) = now.iter().position(|x| *x == id) else { continue };
                let j = k as i64 + by as i64;
                // blocked by another picked layer: the block stays together
                if j >= 0 && (j as usize) < now.len() && picked.contains(&now[j as usize]) { continue; }
                // at an edge (or a folder's edge) it stays
                let _ = apply(doc, &Change::MoveLayer { layer: id, by });
            }
        }
        Change::SendLayers { layers, front } => {
            let mut found = false;
            'all: for s in list_mut(doc, "seats") {
                for o in list_mut(s, "outputs") {
                    let a = list_mut(o, "layers");
                    if !a.iter().any(|l| layers.iter().any(|x| x == text(l, "id"))) { continue; }
                    let (mut moving, rest): (Vec<Value>, Vec<Value>) = a.drain(..).partition(|l| layers.iter().any(|x| x == text(l, "id")));
                    for m in &mut moving { if let Some(m) = m.as_object_mut() { m.remove("folder"); } }
                    *a = if *front { rest.into_iter().chain(moving).collect() } else { moving.into_iter().chain(rest).collect() };
                    found = true;
                    break 'all;
                }
            }
            if !found { return Err(gone()); }
        }
        Change::Visibility { layers } => {
            for (layer, on) in layers { layer_mut(doc, layer).ok_or_else(gone)?["visible"] = json!(on); }
        }
        Change::Crop { layer, sides } => {
            if sides.iter().any(|v| !v.is_finite()) { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            for (k, key) in ["cropL", "cropR", "cropT", "cropB"].into_iter().enumerate() { look[key] = json!(sides[k].clamp(0.0, 0.5)); }
        }
        Change::Pivot { layer, pivot, x, y } => {
            if !x.is_finite() || !y.is_finite() || pivot.is_some_and(|p| !p.0.is_finite() || !p.1.is_finite()) { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            match pivot { Some((u, v)) => look["pivot"] = json!([u, v]), None => { look.as_object_mut().map(|o| o.remove("pivot")); } }
            (look["posX"], look["posY"]) = (json!(x.clamp(-4.0, 4.0)), json!(y.clamp(-4.0, 4.0)));
        }
        Change::Lock { layers, locked } => {
            for layer in layers {
                let o = layer_mut(doc, layer).ok_or_else(gone)?.as_object_mut().ok_or_else(gone)?;
                if *locked { o.insert("locked".into(), json!(true)); } else { o.remove("locked"); }
            }
        }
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
            // the moves kept from before a fit would not fit the new lattice (Mac #227)
            look.as_object_mut().map(|o| { o.remove("meshTan"); o.remove("meshFit"); o.remove("meshPre"); o.remove("meshTanPre"); });
        }
        // MeshFit.swift startMeshFit / releaseMeshFit (Mac #227): fitting keeps the points' and handles' moves aside
        // (meshPre, meshTanPre) and starts from the outline; releasing brings them back when they still fit the
        // lattice. The lattice is made after the edit (meshfit::refresh).
        Change::MeshFit { layer, on } => {
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            if look["meshFitOn"].as_bool().unwrap_or(false) != *on {
                let points = |k: &str| look[k].as_u64().unwrap_or(4) as usize + 1;
                let n = points("meshCols") * points("meshRows");
                let o = look.as_object_mut().ok_or_else(gone)?;
                if *on {
                    let (mesh, tan) = (o.get("mesh").cloned().unwrap_or(json!([])), o.get("meshTan").cloned().unwrap_or(json!([])));
                    o.insert("meshPre".into(), mesh);
                    o.insert("meshTanPre".into(), tan);
                    o.insert("mesh".into(), json!([]));
                    o.remove("meshTan");
                } else {
                    let back = |k: &str, len: usize| o.get(k).and_then(|v| v.as_array()).filter(|a| a.len() == len).map(|a| json!(a));
                    let (mesh, tan) = (back("meshPre", n * 2), back("meshTanPre", n * 4));
                    o.insert("mesh".into(), mesh.unwrap_or(json!([])));
                    match tan { Some(t) => { o.insert("meshTan".into(), t); } None => { o.remove("meshTan"); } }
                    for k in ["meshFit", "meshPre", "meshTanPre"] { o.remove(k); }
                }
                o.insert("meshFitOn".into(), json!(on));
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
        Change::SeatColor { seat, color } => {
            let color = *color;
            if color as usize >= crate::theme::LABELS.len() { return Err("no such colour".into()); }
            let s = list_mut(doc, "seats").iter_mut().find(|s| text(s, "id") == seat).ok_or_else(gone)?;
            let o = s.as_object_mut().ok_or_else(gone)?;
            if color == crate::theme::DEFAULT_LABEL { o.remove("color"); } else { o.insert("color".into(), json!(color)); }
        }
        Change::ResetTransform { layer } => {
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            (look["posX"], look["posY"], look["scale"], look["rotation"]) = (json!(0.0), json!(0.0), json!(1.0), json!(0.0));
            look.as_object_mut().map(|o| o.remove("pivot"));
        }
        Change::Place { layer, x, y, scale } => {
            if !x.is_finite() || !y.is_finite() || !scale.is_finite() { return Err("not a number".into()); }
            let look = look_mut(doc, layer).ok_or_else(gone)?;
            (look["posX"], look["posY"], look["scale"]) = (json!(x.clamp(-4.0, 4.0)), json!(y.clamp(-4.0, 4.0)), json!(scale.clamp(0.01, 20.0)));
        }
        Change::Group { layers, .. } => {
            if layers.iter().any(|(_, x, y, s, r)| ![x, y, s, r].iter().all(|v| v.is_finite())) { return Err("not a number".into()); }
            for (layer, x, y, scale, rotation) in layers {
                let look = look_mut(doc, layer).ok_or_else(gone)?;
                (look["posX"], look["posY"], look["scale"], look["rotation"]) = (json!(x.clamp(-4.0, 4.0)), json!(y.clamp(-4.0, 4.0)), json!(scale.clamp(0.01, 20.0)), json!(rotation));
            }
        }
        Change::Spread { layers } => {
            if layers.iter().any(|(_, c)| c.iter().any(|v| !v.is_finite())) { return Err("not a number".into()); }
            for (layer, corners) in layers {
                let look = look_mut(doc, layer).ok_or_else(gone)?;
                (look["posX"], look["posY"], look["scale"], look["rotation"]) = (json!(0.0), json!(0.0), json!(1.0), json!(0.0));
                look["corners"] = json!(corners);
                look.as_object_mut().map(|o| o.remove("pivot"));
                look["mesh"] = json!(Vec::<f64>::new());
                look.as_object_mut().map(|o| o.remove("meshTan"));
            }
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
        Change::AddCut { layer, id } => {
            // a Slice belongs to its layer (Mac #196)
            let l = layer_mut(doc, layer).ok_or_else(gone)?;
            if l.get("cut").is_some_and(Value::is_object) { return Ok(()); }
            l["cut"] = json!({ "id": id, "name": "Slice", "x": 0.0, "y": 0.0, "w": 1.0, "h": 1.0, "shape": [], "invert": false });
        }
        Change::SetCut { layer, cut } => {
            let mut cut = (**cut).clone();
            let numbers = [cut.x, cut.y, cut.w, cut.h];
            let points = cut.shape.iter().chain(cut.more.iter().flat_map(|q| &q.points)).flat_map(|p| [Some((p.x, p.y)), p.out, p.inn]).flatten();
            if numbers.iter().any(|v| !v.is_finite()) || points.into_iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) { return Err("not a number".into()); }
            cut.clamp();
            cut.normalize_paths();
            let l = layer_mut(doc, layer).ok_or_else(gone)?;
            if l.get("cut").map(|k| text(k, "id")) != Some(cut.id.as_str()) { return Err(gone()); }
            cut.write(&mut l["cut"]);
        }
        Change::ClearShow { seat } => *doc = emptied(doc, seat, true),
        Change::RemoveCut { layer, cut } => {
            let l = layer_mut(doc, layer).ok_or_else(gone)?;
            if l.get("cut").map(|k| text(k, "id")) == Some(cut.as_str()) { l.as_object_mut().map(|o| o.remove("cut")); }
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
        Change::RemoveScreens { screens } => {
            let mut found = 0;
            for s in list_mut(doc, "seats") {
                let outputs = list_mut(s, "outputs");
                let here = outputs.iter().filter(|o| screens.iter().any(|x| x == text(o, "id"))).count();
                if here == 0 { continue; }
                if here >= outputs.len() { return Err("a seat needs at least one Screen".into()); }
                outputs.retain(|o| !screens.iter().any(|x| x == text(o, "id")));
                found += here;
            }
            if found == 0 { return Err(gone()); }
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
        Change::DuplicateScreen { screen, seat, ids } => {
            let mut taken = cut_ids(doc);
            let seats = list_mut(doc, "seats");
            let from = (0..seats.len()).find(|&k| list_mut(&mut seats[k], "outputs").iter().any(|o| text(o, "id") == screen)).ok_or_else(gone)?;
            let to = match seat { Some(id) => seats.iter().position(|s| text(s, "id") == id).ok_or_else(gone)?, None => from };
            let k = list_mut(&mut seats[from], "outputs").iter().position(|o| text(o, "id") == screen).ok_or_else(gone)?;
            let mut c = list_mut(&mut seats[from], "outputs")[k].clone();
            let mut fresh = ids.iter();
            let mut next = || fresh.next().cloned().unwrap_or_else(new_id);
            c["id"] = json!(next());
            let mut folders = std::collections::HashMap::new();
            let has_folders = c.get("layerFolders").is_some_and(Value::is_array);
            for f in if has_folders { list_mut(&mut c, "layerFolders").iter_mut() } else { [].iter_mut() } { let n = next(); folders.insert(text(f, "id").to_string(), n.clone()); f["id"] = json!(n); }
            for l in list_mut(&mut c, "layers") {
                l["id"] = json!(next());
                if let Some(n) = folders.get(text(l, "folder")) { l["folder"] = json!(n); }
                if l.get("cut").is_some_and(Value::is_object) {
                    let kid = new_cut_id(taken.iter().map(String::as_str));
                    l["cut"]["id"] = json!(kid);
                    taken.push(kid);
                }
            }
            let names: Vec<String> = list_mut(&mut seats[to], "outputs").iter().map(|o| text(o, "name").to_string()).collect();
            let base = text(&c, "name").to_string();
            let (mut name, mut n) = (base.clone(), 2);
            while names.contains(&name) { name = format!("{base} {n}"); n += 1; }
            c["name"] = json!(name);
            let outputs = list_mut(&mut seats[to], "outputs");
            if to == from { outputs.insert(k + 1, c); } else { outputs.push(c); }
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
        Change::ScreensHidden { screens, hidden } => {
            for screen in screens {
                let o = screen_mut(doc, screen).ok_or_else(gone)?;
                if *hidden { o["hidden"] = json!(true); } else { o.as_object_mut().map(|m| m.remove("hidden")); }
            }
        }
        Change::AddLayer { screen, clip, id } => {
            if !has_clip(doc, clip) { return Err(gone()); }
            list_mut(screen_mut(doc, screen).ok_or("this seat has no Screen")?, "layers").push(new_layer(id, clip));
        }
        Change::AddLayers { screen, layers, at } => {
            if layers.iter().any(|(clip, _)| !has_clip(doc, clip)) { return Err(gone()); }
            let list = list_mut(screen_mut(doc, screen).ok_or("this seat has no Screen")?, "layers");
            for (clip, id) in layers {
                let mut l = new_layer(id, clip);
                if let Some((x, y)) = at { l["look"] = json!({ "posX": x.clamp(-0.5, 0.5), "posY": y.clamp(-0.5, 0.5) }); }
                list.push(l);
            }
        }
        Change::DuplicateLayers { pairs } => {
            for (layer, id) in pairs { apply_change(doc, &Change::DuplicateLayer { layer: layer.clone(), id: id.clone() })?; }
        }
        Change::DuplicateLayer { layer, id } | Change::RemoveLayer { layer: layer @ id } => {
            let duplicate = matches!(c, Change::DuplicateLayer { .. });
            // the copy's Slice is its own copy with a new id, edited on its own (Mac #196)
            let taken = cut_ids(doc);
            let kid = new_cut_id(taken.iter().map(String::as_str));
            let mut removed: Option<String> = None;
            let mut found = false;
            for s in list_mut(doc, "seats") {
                for o in list_mut(s, "outputs") {
                    let a = list_mut(o, "layers");
                    let Some(k) = a.iter().position(|l| text(l, "id") == layer) else { continue };
                    if duplicate {
                        let mut copy = a[k].clone();
                        copy["id"] = json!(id);
                        if copy.get("cut").is_some_and(Value::is_object) { copy["cut"]["id"] = json!(kid); }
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
        Change::Sound { seat, clip, on, volume, device } => {
            let s = seat_mut(doc, seat).ok_or_else(gone)?;
            if !layer_clips(s).contains(clip) { return Err(gone()); }
            let mut list = sounds_of(s);
            let i = match list.iter().position(|r| &r.clip == clip) {
                Some(i) => i,
                None => { list.push(SeatSound { clip: clip.clone(), volume: 1.0, device: None, muted: true, volume_r: None, device_r: None }); list.len() - 1 }
            };
            if let Some(on) = on { list[i].muted = !on; }
            if let Some(v) = volume { list[i].volume = v.clamp(0.0, 1.0); }
            if let Some(d) = device { list[i].device = d.clone().filter(|d| !d.is_empty()); }
            set_sounds(s, &list);
            // a movie switched on is heard only while the seat's sound is on: switching one on switches it on (Mac #402)
            if *on == Some(true) { s["audioOn"] = json!(true); }
        }
        Change::SoundSides { seat, clip, volume_r, device_r } => {
            let s = seat_mut(doc, seat).ok_or_else(gone)?;
            if !layer_clips(s).contains(clip) { return Err(gone()); }
            let mut list = sounds_of(s);
            let i = match list.iter().position(|r| &r.clip == clip) {
                Some(i) => i,
                None => { list.push(SeatSound { clip: clip.clone(), volume: 1.0, device: None, muted: true, volume_r: None, device_r: None }); list.len() - 1 }
            };
            if let Some(v) = volume_r { list[i].volume_r = v.map(|v| v.clamp(0.0, 1.0)); }
            if let Some(d) = device_r { list[i].device_r = d.clone().filter(|d| !d.is_empty()); }
            set_sounds(s, &list);
        }
        Change::AudioClip { seat, clip } => {
            if !has_clip(doc, clip) { return Err(gone()); }
            seat_mut(doc, seat).ok_or_else(gone)?["audioClip"] = json!(clip);
        }
        Change::AddClips { paths } => {
            // Footage is the show's shelf: a movie goes onto a layer only when put there (drag,
            // right-click "Add as New Layer"), never by itself (Mac #299).
            for p in paths { clip_reusing(doc, p); }   // the same file is in Footage once (Mac #194)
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
            // Footage may end up empty: a show needs no movie (Mac #300); the Screens stay and play black.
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
        Change::Place { layer, .. } => format!("place {layer}"),
        Change::Crop { layer, .. } => format!("crop {layer}"),
        Change::Pivot { layer, .. } => format!("pivot {layer}"),
        Change::Group { drag, .. } => format!("group {drag}"),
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
    /// Mac #361: layers dropped on the preview start at the drop's Position, kept within ±0.5.
    #[test]
    fn dropped_layers_start_where_they_land() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddLayers { screen: "o1".into(), layers: vec![("c1".into(), "n1".into())], at: Some((0.25, -0.9)) }).unwrap();
        let l = layer(&d, 2);
        assert_eq!((l["id"].as_str(), l["look"]["posX"].as_f64(), l["look"]["posY"].as_f64()), (Some("n1"), Some(0.25), Some(-0.5)));
    }
    #[test]
    fn each_layer_owns_its_slice() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddCut { layer: "l1".into(), id: "k1".into() }).unwrap();
        apply(&mut d, &Change::AddCut { layer: "l1".into(), id: "k2".into() }).unwrap();
        // one Slice on the layer, the whole frame; the other layer of the same movie is not touched (Mac #196)
        let k = layer(&d, 0)["cut"].clone();
        assert_eq!((k["id"].as_str(), k["w"].as_f64(), k["name"].as_str()), (Some("k1"), Some(1.0), Some("Slice")));
        assert!(layer(&d, 1).get("cut").is_none() && d["clips"][0].get("cuts").is_none());
        // the corner pin, the mesh and its handles stay as they were
        let shaped = one_movie_two_layers()["seats"][0]["outputs"][0]["layers"][0]["look"].clone();
        assert_eq!(layer(&d, 0)["look"], shaped);
        // a layer that comes to the movie shows the whole movie
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c1".into(), id: "l3".into() }).unwrap();
        assert!(layer(&d, 2).get("cut").is_none());
        // changed: kept inside the frame, what is not known stays, a half made (open) path is kept
        d["seats"][0]["outputs"][0]["layers"][0]["cut"]["future"] = json!("kept");
        let cut = crate::show::Cut { id: "k1".into(), name: "face".into(), x: 0.9, y: -1.0, w: 0.4, h: 2.0, invert: false, open: true, more: vec![],
            shape: vec![crate::show::CutPoint { x: 0.5, y: 0.5, out: Some((0.6, 0.5)), inn: None }] };
        assert!(apply(&mut d.clone(), &Change::SetCut { layer: "l2".into(), cut: Box::new(cut.clone()) }).is_err(), "not that layer's Slice");
        apply(&mut d, &Change::SetCut { layer: "l1".into(), cut: Box::new(cut) }).unwrap();
        let k = layer(&d, 0)["cut"].clone();
        assert_eq!((k["name"].as_str(), k["x"].as_f64(), k["y"].as_f64(), k["h"].as_f64(), k["future"].as_str()), (Some("face"), Some(0.6), Some(0.0), Some(1.0), Some("kept")));
        assert_eq!(k["shape"][0]["ox"], json!(0.6));
        assert!(k["shape"][0].get("ix").is_none());
        assert_eq!(k["open"], json!(true));
        assert!(k.get("paths").is_none(), "no further paths: nothing written");
        let read = crate::show::ShowFile::parse(&d.to_string(), std::path::Path::new("x.syncshow")).unwrap();
        let l = &read.seats[0].outputs[0].layers[0];
        assert_eq!((l.cut.as_ref().map(|c| c.shape.len()), l.cut_id.as_deref()), (Some(1), Some("k1")), "the pen goes on from what is there");
        // deleted: the layer shows the whole movie again
        apply(&mut d, &Change::RemoveCut { layer: "l1".into(), cut: "k1".into() }).unwrap();
        assert!(layer(&d, 0).get("cut").is_none());
        assert_eq!(layer(&d, 0)["look"], shaped, "deleting the Slice keeps them too");
    }
    #[test]
    fn replacing_a_layers_movie_keeps_its_slice_and_a_following_mesh_is_made_again() {
        let part = |x: f64| json!([{ "x": 0, "y": 0 }, { "x": x, "y": 0 }, { "x": x, "y": 1 }, { "x": 0, "y": 1 }]);
        let moved: Vec<f64> = (0..18).map(|i| if i == 8 { 0.1 } else { 0.0 }).collect();
        let look = json!({ "corners": [0,0,1,0,1,1,0,1], "mesh": moved, "meshTan": [0.1], "meshFitOn": true, "meshCols": 2, "meshRows": 2, "meshFit": [] });
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": "b.mp4" } ],
            "seats": [{ "outputs": [{ "layers": [{ "id": "l1", "clipID": "c1", "cut": { "id": "k1", "x": 0, "y": 0, "w": 1, "h": 1, "shape": part(0.5) }, "look": look.clone() },
                { "id": "l2", "clipID": "c2", "look": look.clone() }] }] }] });
        apply(&mut d, &Change::LayerClip { layer: "l1".into(), clip: "c2".into() }).unwrap();
        let l = layer(&d, 0);
        // the same entry (no copy is made), the Slice goes with the layer
        assert_eq!((l["clipID"].as_str(), l["cut"]["id"].as_str(), d["clips"].as_array().map(|a| a.len())), (Some("c2"), Some("k1"), Some(2)));
        assert_eq!(l["cut"]["shape"], part(0.5));
        for key in ["corners", "mesh", "meshTan"] { assert_eq!(l["look"][key], look[key], "{key}"); }
        // the following lattice is the Slice's: its right edge at the middle of the picture
        assert!((l["look"]["meshFit"][4].as_f64().unwrap() - 0.5).abs() < 1e-6, "{}", l["look"]["meshFit"]);
        // a layer without a Slice has none after a replace
        apply(&mut d, &Change::LayerClip { layer: "l2".into(), clip: "c1".into() }).unwrap();
        assert!(layer(&d, 1).get("cut").is_none());
    }
    #[test]
    fn duplicating_a_layer_copies_its_slice_with_an_id_of_its_own() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddCut { layer: "l1".into(), id: "k1".into() }).unwrap();
        apply(&mut d, &Change::DuplicateLayer { layer: "l1".into(), id: "copy".into() }).unwrap();
        let copy = layer(&d, 1);
        assert_eq!((copy["id"].as_str(), copy["clipID"].as_str(), copy["cut"]["id"].as_str()), (Some("copy"), Some("c1"), Some("k2")));
        assert_eq!((layer(&d, 0)["cut"]["id"].as_str(), d["clips"].as_array().map(|a| a.len())), (Some("k1"), Some(2)), "the same movie entry");
        assert_eq!(copy["look"]["corners"].as_array().map(|a| a.len()), Some(8));
        // edited on its own
        let mut k = crate::show::Cut::read(&copy["cut"]).unwrap();
        k.w = 0.5;
        apply(&mut d, &Change::SetCut { layer: "copy".into(), cut: Box::new(k) }).unwrap();
        assert_eq!((layer(&d, 0)["cut"]["w"].as_f64(), layer(&d, 1)["cut"]["w"].as_f64()), (Some(1.0), Some(0.5)));
        // deleting a layer takes its Slice with it; the others keep theirs
        apply(&mut d, &Change::RemoveLayer { layer: "copy".into() }).unwrap();
        assert_eq!(layer(&d, 0)["cut"]["id"], "k1");
    }
    #[test]
    fn an_older_show_s_cuts_move_onto_their_layers() {
        let k = |id: &str, x: f64| json!({ "id": id, "name": id, "x": x, "y": 0.0, "w": 0.5, "h": 0.5, "shape": [], "invert": false });
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4", "folder": "f", "cuts": [k("k1", 0.0), k("k2", 0.5), k("unused", 0.2)] } ],
            "seats": [ { "name": "A", "outputs": [ { "name": "Screen 1", "layers": [
                { "id": "l1", "clipID": "c1", "cutID": "k1" }, { "id": "l2", "clipID": "c1", "cutID": "k2", "look": { "corners": [0,0,1,0,1,1,0,1] } },
                { "id": "l3", "clipID": "c1" }, { "id": "l4", "clipID": "c1", "cutID": "gone" } ] } ] },
              { "name": "B", "outputs": [ { "name": "Screen 1", "layers": [ { "id": "l5", "clipID": "c1", "cutID": "k2" } ] } ] } ] });
        // read as it is (the player): the layer shows its old Cut
        let read = crate::show::ShowFile::parse(&d.to_string(), std::path::Path::new("x.syncshow")).unwrap();
        assert_eq!(read.seats[0].outputs[0].layers[1].cut.as_ref().map(|c| c.x), Some(0.5));
        normalize(&mut d).unwrap();
        // one movie entry, no cuts on it, no cutID left
        let clips = d["clips"].as_array().unwrap().clone();
        assert_eq!((clips.len(), clips[0].get("cuts")), (1, None));
        let all: Vec<Value> = [0, 1, 2, 3].iter().map(|i| layer(&d, *i)).chain([d["seats"][1]["outputs"][0]["layers"][0].clone()]).collect();
        assert!(all.iter().all(|l| l.get("cutID").is_none() && l["clipID"] == "c1"));
        // each layer that showed a Cut has its own copy, with an id of its own, the same rectangle
        let (l1, l2, l3, l4, l5) = (&all[0], &all[1], &all[2], &all[3], &all[4]);
        assert_eq!((l1["cut"]["x"].as_f64(), l2["cut"]["x"].as_f64(), l5["cut"]["x"].as_f64()), (Some(0.0), Some(0.5), Some(0.5)));
        assert_ne!(l2["cut"]["id"], l5["cut"]["id"]);
        assert_eq!(l2["look"]["corners"].as_array().map(|a| a.len()), Some(8));
        // the whole movie: none; a Cut that is gone: none
        assert!(l3.get("cut").is_none() && l4.get("cut").is_none());
        // read again: nothing more happens
        let again = { let mut e = d.clone(); normalize(&mut e).unwrap(); e };
        assert_eq!(again, d);
    }
    /// Mac #227: releasing the fit brings back the points and handles from before it; a new mesh size forgets them,
    /// and a show without the keys releases to a flat mesh.
    #[test]
    fn releasing_the_mesh_fit_brings_the_old_points_back() {
        let n = 5 * 5; // meshCols 4: 5 × 5 points
        let mesh: Vec<f64> = (0..n * 2).map(|i| i as f64 * 0.001).collect();
        let tan: Vec<f64> = vec![0.01; n * 4];
        let mut d = json!({ "seats": [{ "outputs": [{ "layers": [{ "id": "l1", "look": { "meshCols": 4, "meshRows": 4, "mesh": mesh, "meshTan": tan } }] }] }] });
        let look = |d: &Value| d["seats"][0]["outputs"][0]["layers"][0]["look"].clone();
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: false }).unwrap();
        assert_eq!(look(&d)["mesh"], json!(mesh), "release without a fit does nothing");
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: true }).unwrap();
        let l = look(&d);
        assert!(l["meshFitOn"] == json!(true) && l["mesh"] == json!([]) && l.get("meshTan").is_none());
        assert_eq!((l["meshPre"].clone(), l["meshTanPre"].clone()), (json!(mesh), json!(tan)));
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: true }).unwrap();
        assert_eq!(look(&d)["meshPre"], json!(mesh), "already on: the kept moves stay");
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: false }).unwrap();
        let l = look(&d);
        assert!(l["meshFitOn"] == json!(false) && l["mesh"] == json!(mesh) && l["meshTan"] == json!(tan), "{l}");
        assert!(["meshFit", "meshPre", "meshTanPre"].iter().all(|k| l.get(*k).is_none()));
        // a new size while fitted forgets them
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: true }).unwrap();
        apply(&mut d, &Change::MeshSize { layer: "l1".into(), points: 3 }).unwrap();
        assert!(look(&d).get("meshPre").is_none());
        apply(&mut d, &Change::MeshFit { layer: "l1".into(), on: false }).unwrap();
        assert_eq!(look(&d)["mesh"], json!([]));
    }

    #[test]
    fn a_shape_following_mesh_follows_edits_made_here() {
        let mut d = json!({ "clips": [{ "id": "c1", "path": "a.mp4" }],
            "seats": [{ "outputs": [{ "layers": [{ "id": "l1", "clipID": "c1", "cut": { "id": "k", "x": 0, "y": 0, "w": 1, "h": 1,
                "shape": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }, { "x": 0, "y": 1 }] }, "look": { "meshFitOn": true, "meshCols": 2, "meshRows": 2, "meshFit": [] } }] }] }] });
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
        let mut k = crate::show::Cut::read(&d["seats"][0]["outputs"][0]["layers"][0]["cut"]).unwrap();
        for p in &mut k.shape { p.x *= 0.5; }
        apply(&mut d, &Change::SetCut { layer: "l1".into(), cut: Box::new(k) }).unwrap();
        assert!(fit(&d).iter().step_by(2).all(|u| *u <= 0.5 + 1e-9) && fit(&d)[6] > 0.49);
        apply(&mut d, &Change::RemoveCut { layer: "l1".into(), cut: "k".into() }).unwrap();
        assert!(fit(&d).is_empty());
    }
    #[test]
    fn the_order_keys_step_and_send_the_picked_layers() {
        // Mac #385: one step keeps the picked ones in order and together; to the front / back takes them out of folders.
        let ids = |d: &Value| d["seats"][0]["outputs"][0]["layers"].as_array().unwrap().iter().map(|l| text(l, "id").to_string()).collect::<Vec<_>>();
        let mut d = json!({ "clips": [ { "id": "c", "path": "a.mp4" } ], "seats": [ { "name": "A", "outputs": [ { "id": "o", "name": "S",
            "layers": [ { "id": "a", "clipID": "c" }, { "id": "b", "clipID": "c" }, { "id": "c", "clipID": "c" }, { "id": "d", "clipID": "c", "folder": "f" } ] } ] } ] });
        apply(&mut d, &Change::StepLayers { layers: vec!["a".into(), "b".into()], by: 1 }).unwrap();
        assert_eq!(ids(&d), ["c", "a", "b", "d"]);
        apply(&mut d, &Change::StepLayers { layers: vec!["c".into(), "a".into()], by: -1 }).unwrap();
        assert_eq!(ids(&d), ["c", "a", "b", "d"], "at the back edge the block stays");
        apply(&mut d, &Change::SendLayers { layers: vec!["d".into(), "c".into()], front: false }).unwrap();
        assert_eq!(ids(&d), ["c", "d", "a", "b"]);
        assert!(d["seats"][0]["outputs"][0]["layers"][1].get("folder").is_none(), "out of its folder");
        apply(&mut d, &Change::SendLayers { layers: vec!["c".into()], front: true }).unwrap();
        assert_eq!(ids(&d), ["d", "a", "b", "c"]);
        apply(&mut d, &Change::Visibility { layers: vec![("a".into(), false), ("b".into(), false)] }).unwrap();
        assert!(d["seats"][0]["outputs"][0]["layers"][1]["visible"] == json!(false) && d["seats"][0]["outputs"][0]["layers"][0].get("visible").is_none());
    }
    #[test]
    fn a_lock_is_written_only_while_on_and_a_reset_drops_the_pivot() {
        // Mac #389: `locked` only when true; Mac #392: Reset (transform) puts the pivot back in the middle.
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::Lock { layers: vec!["l1".into(), "l2".into()], locked: true }).unwrap();
        let layer = |d: &Value, k: usize| d["seats"][0]["outputs"][0]["layers"][k].clone();
        assert!(layer(&d, 0)["locked"] == json!(true) && layer(&d, 1)["locked"] == json!(true));
        let sh = crate::show::ShowFile::parse(&d.to_string(), std::path::Path::new("x.syncshow")).unwrap();
        assert!(sh.seats[0].outputs[0].layers.iter().all(|l| l.locked));
        apply(&mut d, &Change::Lock { layers: vec!["l1".into()], locked: false }).unwrap();
        assert!(layer(&d, 0).get("locked").is_none() && layer(&d, 1)["locked"] == json!(true));
        d["seats"][0]["outputs"][0]["layers"][0]["look"]["pivot"] = json!([0.0, 1.0]);
        apply(&mut d, &Change::ResetTransform { layer: "l1".into() }).unwrap();
        assert!(layer(&d, 0)["look"].get("pivot").is_none());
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
    fn first_screen(d: &Value, seat: usize) -> String { text(&d["seats"][seat]["outputs"][0], "id").to_string() }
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
    /// Mac #288: a duplicate Screen has its own ids (layers, folders, Slices), a name of its own, next to it or in another seat.
    #[test]
    fn a_screen_is_duplicated_with_new_ids() {
        let mut d = sample();
        let a = first_screen(&d, 1);
        let ids: Vec<String> = (0..10).map(|k| format!("n{k}")).collect();
        apply(&mut d, &Change::DuplicateScreen { screen: a.clone(), seat: None, ids: ids.clone() }).unwrap();
        let outs = d["seats"][1]["outputs"].as_array().unwrap().clone();
        assert_eq!(outs.len(), 2);
        assert_eq!(outs[1]["id"], "n0");
        assert_ne!(outs[1]["name"], outs[0]["name"], "a name of its own");
        let old: Vec<&str> = outs[0]["layers"].as_array().unwrap().iter().map(|l| l["id"].as_str().unwrap()).collect();
        assert!(outs[1]["layers"].as_array().unwrap().iter().all(|l| !old.contains(&l["id"].as_str().unwrap())));
        let seat_a = d["seats"][0]["id"].as_str().unwrap().to_string();
        let before = d["seats"][0]["outputs"].as_array().unwrap().len();
        apply(&mut d, &Change::DuplicateScreen { screen: a, seat: Some(seat_a), ids }).unwrap();
        assert_eq!(d["seats"][0]["outputs"].as_array().unwrap().len(), before + 1, "into the other seat");
        assert_eq!(d["seats"][1]["outputs"].as_array().unwrap().len(), 2, "kept where it was");
    }

    /// Mac #419: a Screen's window hidden is saved as `hidden: true`, and shown again leaves no word.
    #[test]
    fn screens_are_hidden_and_shown_in_the_show() {
        let mut d = sample();
        let a = first_screen(&d, 1);
        apply(&mut d, &Change::ScreensHidden { screens: vec![a.clone()], hidden: true }).unwrap();
        assert_eq!(d["seats"][1]["outputs"][0]["hidden"], json!(true));
        apply(&mut d, &Change::ScreensHidden { screens: vec![a], hidden: false }).unwrap();
        assert!(d["seats"][1]["outputs"][0].get("hidden").is_none());
        assert!(apply(&mut d, &Change::ScreensHidden { screens: vec!["gone".into()], hidden: true }).is_err());
    }

    /// Mac #423: several Screens deleted as one step; a seat keeps at least one.
    #[test]
    fn several_screens_go_in_one_step_and_one_stays() {
        let mut d = sample();
        let a = first_screen(&d, 1);
        apply(&mut d, &Change::AddScreen { seat: "B".into(), id: "two".into(), name: "Screen 2".into(), display: 1 }).unwrap();
        apply(&mut d, &Change::AddScreen { seat: "B".into(), id: "three".into(), name: "Screen 3".into(), display: 0 }).unwrap();
        assert!(apply(&mut d, &Change::RemoveScreens { screens: vec![a.clone(), "two".into(), "three".into()] }).is_err(), "one stays");
        apply(&mut d, &Change::RemoveScreens { screens: vec![a, "two".into()] }).unwrap();
        let left: Vec<&str> = d["seats"][1]["outputs"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
        assert_eq!(left, ["three"]);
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
        // the seat's colour (Mac #334): written as an index, Orange writes nothing
        apply(&mut d, &Change::SeatColor { seat: b.clone(), color: 7 }).unwrap();
        assert_eq!(d["seats"][1]["color"], 7);
        apply(&mut d, &Change::SeatColor { seat: b.clone(), color: crate::theme::DEFAULT_LABEL }).unwrap();
        assert!(d["seats"][1].get("color").is_none());
        assert!(apply(&mut d, &Change::SeatColor { seat: b.clone(), color: 16 }).is_err());
        for seat in ["new", "copy", &b] { apply(&mut d, &Change::RemoveSeat { seat: seat.into() }).unwrap(); }
        let last = text(&d["seats"][0], "id").to_string();
        assert!(apply(&mut d, &Change::RemoveSeat { seat: last }).is_err(), "one seat stays");
    }
    #[test]
    fn several_rows_go_as_one_step_and_a_layer_gets_a_movie_of_its_own() {
        let mut d = sample();
        let before = d.clone();
        // all or nothing: a movie that is gone part way leaves the show as it was (every movie may go: Mac #300)
        assert!(apply(&mut d, &Change::RemoveClips { clips: vec!["c1".into(), "gone".into()] }).is_err());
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
    fn several_layers_are_duplicated_as_one_step() {
        let mut d = one_movie_two_layers();
        apply(&mut d, &Change::AddCut { layer: "l1".into(), id: "k1".into() }).unwrap();
        apply(&mut d, &Change::DuplicateLayers { pairs: vec![("l1".into(), "a".into()), ("l2".into(), "b".into())] }).unwrap();
        let ids: Vec<String> = (0..4).map(|i| text(&layer(&d, i), "id").to_string()).collect();
        assert_eq!(ids, ["l1", "a", "l2", "b"], "each copy just in front of its layer");
        assert_ne!(layer(&d, 1)["cut"]["id"], layer(&d, 0)["cut"]["id"], "the Slice is a copy of its own");
        assert!(apply(&mut d.clone(), &Change::DuplicateLayers { pairs: vec![("gone".into(), "c".into())] }).is_err());
    }
    #[test]
    fn a_file_is_in_footage_once() {
        // Mac #194: adding a file that is there reuses its entry (a Slice is the layer's, never the entry's: Mac #196)
        let mut d = json!({ "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": "b.mp4" } ],
            "seats": [{ "outputs": [{ "id": "o1", "layers": [{ "id": "l1", "clipID": "c1", "cut": { "id": "k1", "x": 0, "y": 0, "w": 1, "h": 1 } }] }] }] });
        apply(&mut d, &Change::AddClips { paths: vec!["a.mp4".into(), "b.mp4".into()] }).unwrap();
        let clips = d["clips"].as_array().unwrap().clone();
        assert_eq!(clips.len(), 2, "both reused: {clips:?}");
        assert_eq!(d["seats"][0]["outputs"][0]["layers"].as_array().unwrap().len(), 1, "Footage only: no layer (Mac #299)");
        apply(&mut d, &Change::LayerNewClip { layer: "l1".into(), path: "b.mp4".into() }).unwrap();
        assert_eq!(d["clips"].as_array().unwrap().len(), 2, "b.mp4 is reused");
        assert_eq!(d["seats"][0]["outputs"][0]["layers"][0]["cut"]["id"], "k1", "the layer keeps its Slice");
        // a show read with the same file three times (an older one split for its Cuts): one entry; layers, audio and loop follow
        let mut e = json!({ "clips": [ { "id": "c1", "path": "a.mp4" }, { "id": "c2", "path": "a.mp4" }, { "id": "c3", "path": "a.mp4", "cuts": [{ "id": "k1", "x": 0, "y": 0, "w": 0.5, "h": 1 }] } ],
            "loopClip": "c2",
            "seats": [{ "audioClip": "c2", "outputs": [{ "layers": [{ "id": "l1", "clipID": "c2" }, { "id": "l2", "clipID": "c3", "cutID": "k1" }] }] }] });
        normalize(&mut e).unwrap();
        let ids: Vec<&str> = e["clips"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["c1"]);
        assert_eq!((e["loopClip"].as_str(), e["seats"][0]["audioClip"].as_str()), (Some("c1"), Some("c1")));
        let ls = e["seats"][0]["outputs"][0]["layers"].clone();
        assert_eq!((ls[0]["clipID"].as_str(), ls[1]["clipID"].as_str(), ls[0].get("cut"), ls[1]["cut"]["w"].as_f64()), (Some("c1"), Some("c1"), None, Some(0.5)));
        assert!(!merge_duplicate_clips(&mut e), "read again: nothing more");
    }
    #[test]
    fn one_movie_written_two_ways_is_one_entry() {
        // Mac #300: ./, .. and \ do not make another movie
        assert_eq!(path_key("movies/./a.mp4"), "movies/a.mp4");
        assert_eq!(path_key("movies\\x\\..\\a.mp4"), "movies/a.mp4");
        assert_eq!(path_key("/Users/x/../y/a.mp4"), "/Users/y/a.mp4");
        assert_eq!(path_key("../a.mp4"), "../a.mp4");
        let mut d = json!({ "clips": [ { "id": "c1", "path": "movies/a.mp4" }, { "id": "c2", "path": "movies\\.\\a.mp4" }, { "id": "c3", "path": "b.mp4" } ],
            "loopClip": "c2", "seats": [{ "audioClip": "c2", "outputs": [{ "layers": [{ "id": "l1", "clipID": "c2" }, { "id": "l2", "clipID": "c3" }] }] }] });
        assert!(merge_duplicate_clips(&mut d));
        let ids: Vec<&str> = d["clips"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["c1", "c3"]);
        assert_eq!((d["loopClip"].as_str(), d["seats"][0]["audioClip"].as_str(), d["seats"][0]["outputs"][0]["layers"][0]["clipID"].as_str()), (Some("c1"), Some("c1"), Some("c1")));
        // any key: two copies of one file (same name and size) are one movie
        let mut e = json!({ "clips": [ { "id": "c1", "path": "/Users/x/a.mp4" }, { "id": "c2", "path": "D:/copy/a.mp4" } ], "seats": [{ "outputs": [{ "layers": [{ "id": "l", "clipID": "c2" }] }] }] });
        assert!(merge_duplicate_clips_by(&mut e, &|p: &str| p.rsplit('/').next().unwrap().to_string()));
        assert_eq!(e["seats"][0]["outputs"][0]["layers"][0]["clipID"], "c1");
    }
    #[test]
    fn clips_go_into_footage_only_and_the_last_one_can_go() {
        let mut d = sample();
        let before = ids(&d, 1);
        apply(&mut d, &Change::AddClips { paths: vec!["movies/c.mp4".into()] }).unwrap();
        assert_eq!(d["clips"][2]["id"], "c3");
        assert_eq!(ids(&d, 1), before, "no layer is made (Mac #299)");
        apply(&mut d, &Change::RemoveClip { clip: "c2".into() }).unwrap();
        assert!(!ids(&d, 1).contains(&"c2".to_string()), "its layers go with it");
        assert!(d["seats"][1].get("audioClip").is_none());
        apply(&mut d, &Change::RemoveClip { clip: "c3".into() }).unwrap();
        apply(&mut d, &Change::RemoveClip { clip: "c1".into() }).unwrap();
        assert!(d["clips"].as_array().unwrap().is_empty(), "a show may have no movie (Mac #300)");
        assert!(!d["seats"][1]["outputs"].as_array().unwrap().is_empty(), "the Screens stay");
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
#[allow(dead_code)] // the single-sound fields; the player now plays seat_sounds
pub fn seat_audio(doc: &Value, seat: &str) -> (f64, Option<String>) {
    let s = doc["seats"].as_array().and_then(|a| a.iter().find(|s| text(s, "name") == seat));
    (s.and_then(|s| s["audioVolume"].as_f64()).map(|v| v.clamp(0.0, 1.0)).unwrap_or(1.0),
     s.and_then(|s| s["audioDevice"].as_str()).filter(|d| !d.is_empty()).map(String::from))
}

/// One movie's sound on a seat (Show.swift SeatSound): volume 0...1, output device by name (None = the system's
/// default), and whether it is muted.
#[derive(Debug, Clone, PartialEq)]
pub struct SeatSound { pub clip: String, pub volume: f64, pub device: Option<String>, pub muted: bool,
    /// The right channel's own volume and output (Mac #483 #484; None = the left's). `device_r` may be
    /// audio::SYSTEM_OUTPUT: the system's output while the left has a device of its own.
    pub volume_r: Option<f64>, pub device_r: Option<String> }

/// The movies on a seat's layers, in order, without repeats (Show.swift layerClipIDs).
fn layer_clips(seat: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for o in seat["outputs"].as_array().into_iter().flatten() {
        for l in o["layers"].as_array().into_iter().flatten() {
            let id = text(l, "clipID");
            if !id.is_empty() && !out.iter().any(|x| x == id) { out.push(id.to_string()); }
        }
    }
    out
}

/// A seat's sound rows as the file has them (SeatSound.cleaned): one per movie, the first wins. Before a list
/// was set, the one chosen sound (its movie while a layer shows it, else the first on the layers).
fn sounds_of(seat: &Value) -> Vec<SeatSound> {
    match seat["sounds"].as_array() {
        Some(rows) => {
            let mut out: Vec<SeatSound> = vec![];
            for r in rows {
                let clip = text(r, "clip");
                if clip.is_empty() || out.iter().any(|x| x.clip == clip) { continue; }
                out.push(SeatSound { clip: clip.to_string(), volume: r["volume"].as_f64().map(|v| v.clamp(0.0, 1.0)).unwrap_or(1.0),
                    device: r["device"].as_str().filter(|d| !d.is_empty()).map(String::from), muted: r["muted"].as_bool().unwrap_or(false),
                    volume_r: r["volumeR"].as_f64().map(|v| v.clamp(0.0, 1.0)),
                    device_r: r["deviceR"].as_str().filter(|d| !d.is_empty()).map(String::from) });
            }
            out
        }
        None => {
            let on = layer_clips(seat);
            let chosen = seat["audioClip"].as_str().filter(|c| on.iter().any(|x| x == c)).map(String::from).or_else(|| on.first().cloned());
            chosen.map(|clip| vec![SeatSound { clip, volume: seat["audioVolume"].as_f64().map(|v| v.clamp(0.0, 1.0)).unwrap_or(1.0),
                device: seat["audioDevice"].as_str().filter(|d| !d.is_empty()).map(String::from), muted: false, volume_r: None, device_r: None }]).unwrap_or_default()
        }
    }
}

/// Writes a seat's sound rows; the first is also written to the single-sound fields so older versions play it.
fn set_sounds(seat: &mut Value, list: &[SeatSound]) {
    let rows: Vec<Value> = list.iter().map(|r| {
        let mut v = json!({ "clip": r.clip });
        if r.volume < 1.0 { v["volume"] = json!(r.volume); }
        if let Some(d) = &r.device { v["device"] = json!(d); }
        if r.muted { v["muted"] = json!(true); }
        if let Some(x) = r.volume_r { v["volumeR"] = json!(x); }
        if let Some(d) = &r.device_r { v["deviceR"] = json!(d); }
        v
    }).collect();
    seat["sounds"] = json!(rows);
    let Some(o) = seat.as_object_mut() else { return };
    match list.first() {
        Some(r) => {
            o.insert("audioClip".into(), json!(r.clip));
            if r.volume < 1.0 { o.insert("audioVolume".into(), json!(r.volume)); } else { o.remove("audioVolume"); }
            match &r.device { Some(d) => { o.insert("audioDevice".into(), json!(d)); } None => { o.remove("audioDevice"); } }
        }
        None => { o.remove("audioClip"); o.remove("audioVolume"); o.remove("audioDevice"); }
    }
}

/// Sound only comes from Layers (Akira 2026-12-07): a movie put on a seat's layers gets a sound row, OFF until
/// switched on, and a movie no layer of the seat shows any more loses its row (Show.swift syncSoundsToLayers).
/// `before`: each seat's id, layer movies and sounds before the change (an older show's one sound is worked out
/// from the layers as they were, so taking its movie away does not give another movie's sound instead).
/// A seat whose layer movies did not change is left alone.
fn sounds_follow_layers(doc: &mut Value, before: &[(String, Vec<String>, Vec<SeatSound>)]) {
    for s in list_mut(doc, "seats") {
        let Some((_, was, old)) = before.iter().find(|(id, _, _)| id == text(s, "id")) else { continue };
        let now = layer_clips(s);
        let added: Vec<&String> = now.iter().filter(|c| !was.contains(c)).collect();
        let gone = was.iter().any(|c| !now.contains(c));
        if added.is_empty() && !gone { continue; }
        let mut list = old.clone();
        list.retain(|r| now.contains(&r.clip));
        for c in added { if !list.iter().any(|r| &r.clip == c) { list.push(SeatSound { clip: c.clone(), volume: 1.0, device: None, muted: true, volume_r: None, device_r: None }); } }
        set_sounds(s, &list);
    }
}

/// The sound rows of a seat, one for each movie on its layers in layer order: a movie without a row is
/// shown OFF (Show.swift sounds(of:), limited to movies on the seat's layers).
pub fn seat_sounds(doc: &Value, seat: &str) -> Vec<SeatSound> {
    let Some(s) = doc["seats"].as_array().and_then(|a| a.iter().find(|s| text(s, "name") == seat)) else { return vec![] };
    let have = sounds_of(s);
    layer_clips(s).into_iter().map(|clip| have.iter().find(|r| r.clip == clip).cloned()
        .unwrap_or(SeatSound { clip, volume: 1.0, device: None, muted: true, volume_r: None, device_r: None })).collect()
}

#[cfg(test)]
mod sound_tests {
    use super::*;

    fn show() -> Value {
        json!({ "clips": [ { "id": "c1", "path": "a.mov" }, { "id": "c2", "path": "b.mov" }, { "id": "c3", "path": "c.mov" } ],
                "seats": [ { "id": "s1", "name": "A", "audioClip": "c1", "audioVolume": 0.5,
                             "outputs": [ { "id": "o1", "name": "Screen 1", "layers": [ { "id": "l1", "clipID": "c1" } ] } ] },
                           { "id": "s2", "name": "B", "outputs": [ { "id": "o2", "name": "Screen 1", "layers": [ { "id": "l9", "clipID": "c3" } ] } ] } ] })
    }

    #[test]
    fn sounds_follow_the_layers_and_a_new_one_starts_off() {
        let mut d = show();
        // an older show: its one chosen sound is the one row, ON
        assert_eq!(seat_sounds(&d, "A"), vec![SeatSound { clip: "c1".into(), volume: 0.5, device: None, muted: false, volume_r: None, device_r: None }]);
        // a layer of another movie: its sound appears, OFF; the old sound keeps its volume
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c2".into(), id: "l2".into() }).unwrap();
        let rows = seat_sounds(&d, "A");
        assert_eq!(rows.iter().map(|r| (r.clip.as_str(), r.muted)).collect::<Vec<_>>(), vec![("c1", false), ("c2", true)]);
        assert_eq!(rows[0].volume, 0.5);
        assert_eq!(d["seats"][1].get("sounds"), None, "another seat is not touched");
        // a second layer of the same movie shares the one sound
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c2".into(), id: "l3".into() }).unwrap();
        assert_eq!(seat_sounds(&d, "A").len(), 2);
        // the last layer of a movie removed: its sound goes
        apply(&mut d, &Change::RemoveLayer { layer: "l1".into() }).unwrap();
        assert_eq!(seat_sounds(&d, "A").iter().map(|r| r.clip.as_str()).collect::<Vec<_>>(), vec!["c2"]);
        // older versions still read the first row
        assert_eq!(d["seats"][0]["audioClip"], "c2");
    }

    /// Mac #410 (Akira 2026-12-07): deleting layers (the preview's Delete and the list's, one or several) takes the
    /// movie's sound away once no layer of it is left; while another layer of it stays, the sound stays.
    #[test]
    fn deleting_the_last_layers_of_a_movie_takes_its_sound_away() {
        let mut d = show();
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c2".into(), id: "l2".into() }).unwrap();
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c2".into(), id: "l3".into() }).unwrap();
        apply(&mut d, &Change::Sound { seat: "A".into(), clip: "c2".into(), on: Some(true), volume: None, device: None }).unwrap();
        let on = |d: &Value| seat_sounds(d, "A").into_iter().filter(|r| !r.muted).map(|r| r.clip).collect::<Vec<_>>();
        assert_eq!(on(&d), ["c1", "c2"]);
        // one of the two layers of c2 goes: its sound stays
        apply(&mut d, &Change::RemoveLayers { layers: vec!["l2".into()] }).unwrap();
        assert_eq!(on(&d), ["c1", "c2"]);
        // the last ones go, several at once: no row, so no voice plays it (main.rs follow_sound drops it)
        apply(&mut d, &Change::RemoveLayers { layers: vec!["l1".into(), "l3".into()] }).unwrap();
        assert!(seat_sounds(&d, "A").is_empty());
        assert!(on(&d).is_empty());
    }

    #[test]
    fn a_sound_is_switched_set_and_turns_the_seat_on() {
        let mut d = show();
        apply(&mut d, &Change::AddLayer { screen: "o1".into(), clip: "c2".into(), id: "l2".into() }).unwrap();
        let set = |d: &mut Value, on, volume, device| apply(d, &Change::Sound { seat: "A".into(), clip: "c2".into(), on, volume, device });
        set(&mut d, Some(true), None, None).unwrap();
        assert_eq!(d["seats"][0]["audioOn"], true, "a movie's sound on switches the seat's sound on");
        set(&mut d, None, Some(0.25), Some(Some("HDMI".into()))).unwrap();
        let r = &seat_sounds(&d, "A")[1];
        assert_eq!((r.muted, r.volume, r.device.as_deref()), (false, 0.25, Some("HDMI")));
        set(&mut d, None, None, Some(None)).unwrap();
        assert_eq!(seat_sounds(&d, "A")[1].device, None);
        set(&mut d, Some(false), None, None).unwrap();
        assert!(seat_sounds(&d, "A")[1].muted);
        // a movie on no layer of the seat has no sound
        assert!(apply(&mut d, &Change::Sound { seat: "A".into(), clip: "c3".into(), on: Some(true), volume: None, device: None }).is_err());
    }

    /// Mac #483 #484: the right channel's own volume (volumeR) and output (deviceR), kept in the file as the Mac
    /// writes them; without them both channels follow `volume` / `device`.
    #[test]
    fn the_right_channel_keeps_its_own_volume_and_output() {
        let mut d = show();
        let sides = |d: &mut Value, volume_r, device_r| apply(d, &Change::SoundSides { seat: "A".into(), clip: "c1".into(), volume_r, device_r });
        assert_eq!((seat_sounds(&d, "A")[0].volume_r, seat_sounds(&d, "A")[0].device_r.clone()), (None, None));
        sides(&mut d, Some(Some(1.4)), Some(Some(crate::audio::SYSTEM_OUTPUT.into()))).unwrap();
        let row = d["seats"][0]["sounds"].as_array().unwrap().iter().find(|r| r["clip"] == "c1").unwrap().clone();
        assert_eq!((row["volumeR"].as_f64(), row["deviceR"].as_str()), (Some(1.0), Some("system-default")));
        let r = &seat_sounds(&d, "A")[0];
        assert_eq!((r.volume_r, r.device_r.as_deref()), (Some(1.0), Some("system-default")));
        // a Mac show's row is read as it is
        d["seats"][0]["sounds"] = json!([{ "clip": "c1", "volume": 0.5, "volumeR": 0.8, "device": "HDMI", "deviceR": "USB" }]);
        let r = &seat_sounds(&d, "A")[0];
        assert_eq!((r.volume, r.volume_r, r.device.as_deref(), r.device_r.as_deref()), (0.5, Some(0.8), Some("HDMI"), Some("USB")));
        // joined again: the keys go
        sides(&mut d, Some(None), Some(None)).unwrap();
        let row = &d["seats"][0]["sounds"][0];
        assert!(row.get("volumeR").is_none() && row.get("deviceR").is_none(), "{row}");
        assert_eq!(row["volume"], 0.5, "the left stays");
    }
}
