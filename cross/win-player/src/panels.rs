//! What the control window shows, laid out as the Mac's (Sources/SyncPlayer/ControlView.swift):
//! two rows on top (TopBar, :293), Screens / Footage on the left (Sidebar, :623), the preview and
//! Status in the middle (ControlView, :38), Properties / Setup / Guide on the right (Inspector).
//! This file only draws a `View` (a snapshot of the player) and returns what was asked (`Action`).
//! Colours and spacing come from the look (theme.rs).
#[path = "cuts.rs"]
pub(crate) mod cuts;

use crate::edit::{self, Change, Edge, Field};
use crate::editing::{CutOverlay, CutTarget, Drawing};
use crate::handles::Mode;
use crate::lists::{self, Key as SortKey, Sort};
use crate::theme::{self, Theme};
use crate::timefmt::{parse_time, time_string};
use egui::{Color32, CornerRadius, RichText, Ui};
use syncplayer_proto::layout::{Layout, PanelKind};
use syncplayer_proto::workspaces::{self as ws, HiddenColumns, WorkspaceSet};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct StatusLine { pub text: String, pub level: u8, pub fix: Option<String> }
/// One movie's sound on the shown seat, as the Audio tab and the Layers' speaker show it.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundView { pub clip: String, pub name: String, pub on: bool, pub volume: f64, pub device: Option<String>,
    /// The right channel's own volume and output (None = the left's; Mac #483 #484).
    pub volume_r: Option<f64>, pub device_r: Option<String> }

#[derive(Clone)]
pub struct LayerView { pub folder: Option<String>,
    /// Locked in the Preview (Mac #389): not picked, moved or deleted there; this list still picks it.
    pub locked: bool,
    pub id: String, pub clip_id: String, pub number: usize, pub name: String, pub clip: String, pub named: bool, pub visible: bool, pub opacity: f64, pub length: f64,
    /// Position (fractions of the Screen), scale, rotation (degrees).
    pub pos: [f64; 2], pub scale: f64, pub rotation: f64,
    /// Crop (left, right, top, bottom) and feather as fractions of the movie.
    pub crop: [f64; 4], pub feather: f64,
    pub mask: Option<String>, pub mask_invert: bool,
    /// Mesh points per side minus one; whether the corners are pinned and the mesh bent.
    pub mesh_points: u64, pub pinned: bool, pub curved: bool,
    /// The mesh follows the Cut's outline, and whether it cannot do so cleanly (a deep notch).
    pub mesh_fit_on: bool, pub mesh_fit_trouble: bool,
    /// The mask image is there and reads (true with no mask).
    pub mask_ok: bool,
    /// The Cut it shows (id).
    pub cut: Option<String> }
#[derive(Clone)]
pub struct OutputView { pub folders: Vec<crate::folders::FolderView>, pub id: String, pub name: String, pub layers: Vec<LayerView>,
    /// The display it is on (0 = main) and whether it is full screen there.
    pub display: usize, pub full: bool,
    /// Its window hidden (Mac #419).
    pub hidden: bool,
    /// Edge blend: left, right, top, bottom (fractions) and gamma.
    pub blend: [f64; 5] }
#[derive(Clone)]
pub struct ClipView { pub folder: Option<String>, pub id: String, pub name: String, pub path: String, pub length: f64, pub broken: bool,
    /// Width, height, frames a second, and whether the spacing varies.
    pub info: Option<(u32, u32, f64, bool)>,
    /// The movie's Cuts, and how many layers (of all seats) show each.
    pub cuts: Vec<crate::show::Cut>,
    pub cut_uses: Vec<usize> }

pub struct View {
    /// The crop frame of the chosen layer (C; Mac #391): on, and its eight handles (fractions of the Screen, y up:
    /// BL, BR, TR, TL, bottom, right, top, left).
    pub crop_on: bool,
    pub crop_frame: Option<[(f32, f32); 8]>,
    /// Where the chosen layer turns and scales about (Mac #392), on the Screen; dragged to move it.
    pub pivot: Option<(f32, f32)>,
    pub seats: Vec<String>,
    pub seat_index: usize,
    pub headline: String,
    /// 1 green (playing in sync), 2 orange (look), else grey (stopped), as StatusBadge.
    pub tone: u8,
    pub is_master: bool,
    /// false with --local: there is no network role to switch.
    pub can_switch_role: bool,
    /// Sync is on now (chosen and a passphrase is there); changed in place by Sync Settings.
    pub sync_live: bool,
    /// Other machines heard now (the master: its followers; a follower: the master's list, or the master itself).
    pub others_seen: usize,
    /// This seat's label colour (theme::LABELS index; None = Orange): the follower's chosen rows (Mac #334).
    pub seat_color: Option<u8>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub loop_together: bool,
    /// The clip the loop length follows, or the loop is as long as the longest clip (both off: typed).
    pub loop_clip: Option<String>,
    pub loop_auto: bool,
    /// The Screen's picture and its size (None: resting, or not drawn yet).
    pub preview: Option<(egui::TextureId, [f32; 2])>,
    /// Playing and the window not used for a while: the preview stops (the Mac's `resting`).
    pub resting: bool,
    pub outputs: Vec<OutputView>,
    pub clips: Vec<ClipView>,
    pub footage_folders: Vec<crate::folders::FolderView>,
    pub status: Vec<StatusLine>,
    /// A show is being opened (the file dialog is up, or movies are being read).
    pub busy: bool,
    /// Changes when another show or seat is opened.
    pub serial: u64,
    /// The still picture of the movie whose details are open: (clip id, texture, size).
    pub still: Option<(String, egui::TextureId, [f32; 2])>,
    /// The Footage icons' first frames by movie id, as far as read (Mac #424).
    pub thumbs: HashMap<String, (egui::TextureId, [f32; 2])>,
    /// For the Cut editor: the chosen layer's movie at the playing position (clip id, texture).
    pub cut_still: Option<(String, egui::TextureId)>,
    /// The Footage preview's player picture while it plays or has been moved (clip id, texture; Mac #380).
    pub clip_live: Option<(String, egui::TextureId)>,
    /// "Replace Clip": the movie under the pointer, small and silent (clip id, texture; Mac #168).
    pub replace_still: Option<(String, egui::TextureId)>,
    /// The points being edited, drawn over the preview.
    pub editing: Option<Drawing>,
    /// The shown Screen's visible layers with their four placed corners (BL, BR, TR, TL), front first: the
    /// rectangle selection and the picked layers' boxes (Mac #379).
    pub boxes: Vec<(String, [(f32, f32); 4])>,
    /// The magenta smart guides of the drag going on (x lines, y lines; fractions of the Screen).
    pub guides: (Vec<f32>, Vec<f32>),
    /// The chosen layer's Cut paths while their mode is on (Mac #167), and whether it is on.
    pub cut_overlay: Option<CutOverlay>,
    pub cut_path_on: bool,
    /// This PC plays sound (the seat's switch).
    pub audio_on: bool,
    /// The shown seat's sounds, one for each movie on its layers (Mac #402): sound only comes from Layers.
    pub sounds: Vec<SoundView>,
    /// For Setup: this PC's name and version, the open show's file, whether Windows opens the player
    /// at login, and whether the Screens show the status text.
    pub pc_name: String,
    pub version: String,
    pub show_name: String,
    pub opens_at_login: bool,
    /// File ▸ Open Recent Show (Mac #309).
    pub recent: crate::recent::Menu,
    pub show_info: bool,
    pub show_ident: bool,
    /// The Seat Map, when its tab under the preview is the one shown.
    pub map: Option<crate::seatmap::MapView>,
    /// On a master: the machines it hears.
    pub peers: Vec<crate::seatmap::PeerRow>,
    /// The seats, and whether the question which one this PC is waits.
    pub seat_rows: Vec<crate::seats::SeatRow>,
    /// Another seat whose Screens are shown and edited here (id, name); None: this PC's own
    /// (Mac #148/#173). Playing and the windows stay this PC's seat.
    pub view_seat: Option<(String, String)>,
    pub choose_seat: bool,
    /// The last pre-show check.
    pub checks: Option<Vec<crate::guide::Item>>,
    /// Over the preview: the layers' names (T).
    /// The hand tool is on: a left drag in the preview pans it.
    pub hand: bool,
    /// The chosen layer's box ([left, bottom, right, top]) and grid, T, and the Screen's display
    /// width in pixels (for 100 %).
    pub chosen_box: Option<[f32; 4]>,
    pub grid: bool,
    pub show_labels: bool,
    pub screen_px: f32,
    pub labels: Vec<crate::marks::Label>,
    /// The chosen Screen (place in `outputs`) and the connected displays' names.
    pub screen: usize,
    pub displays: Vec<String>,
}

impl View {
    /// The chosen Screen: the preview, the layers and Properties are its.
    pub fn shown(&self) -> Option<&OutputView> { self.outputs.get(self.screen).or_else(|| self.outputs.first()) }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The Footage preview's sound (Mac #380): the clip, where its player is, and whether it plays; None = no sound.
    /// Only the preview: the show's time does not move.
    PreviewSound(Option<(String, f64, bool)>),
    SetMaster(bool),
    TogglePlay,
    Home,
    JumpBy(f64),
    JumpTo(f64),
    /// Loop every clip together at this length (0 = the longest clip).
    SetLoop(f64),
    SetLoopTogether(bool),
    /// The loop follows this clip's length (None: the longest clip).
    LoopToClip(Option<String>),
    /// A row's menu: the loop follows this clip, or stops following it (toggleLoopToClip).
    ToggleLoopToClip(String),
    SwitchSeat(String),
    /// Show and edit another seat's Screens here (None: back to this PC's own).
    ViewSeat(Option<String>),
    /// Sound on this PC (the seat's switch).
    SetAudio(bool),
    /// One movie's sound on the shown seat: on/off, volume, output (Some(None) = the system's default).
    Sound { clip: String, on: Option<bool>, volume: Option<f64>, device: Option<Option<String>> },
    /// One movie's right channel apart on the shown seat (Mac #483 #484): its volume (Some(None) = the left's) and
    /// output (Some(None) = the left's; audio::SYSTEM_OUTPUT = the system's output).
    SoundSides { clip: String, volume_r: Option<Option<f64>>, device_r: Option<Option<String>> },
    /// Choose a Screen; the chosen one full screen or not (F).
    SelectScreen(String),
    SetFull(bool),
    /// Every Screen of this seat full screen at once, or all back (Mac #370; Akira 2026-12-07).
    SetAllFull(bool),
    /// One Screen full screen or back, from its row (Mac #381).
    ScreenFull(String, bool),
    /// Screens' windows hidden (true) or shown (Mac #419).
    HideScreens(Vec<String>, bool),
    SeatMap,
    Collect,
    Settings,
    DontAsk(ConfirmKind),
    QuitNow,
    /// Clear This Show / New Show, after the question (Mac #209).
    ClearShow,
    NewShow,
    SetExhibitMaster(bool),
    /// Sync on/off (docs/design/sync-onoff-passphrase.md); takes effect at once.
    SetSync(bool),
    /// Keep this room's passphrase on this PC (Sync window); takes effect at once.
    SavePassphrase(String),
    SetOpenAtLogin(bool),
    SetHideControl(bool),
    /// View ▸ Workspace ▸ Export: this JSON to a file the user picks; Import: a file's workspaces added.
    ExportWorkspaces(String),
    ImportWorkspaces,
    ShowInfo(bool),
    ShowIdent(bool),
    ShowLabels(bool),
    ToggleGrid,
    /// A press on the preview's picture, at these fractions of the Screen (y up).
    PickLayer(f64, f64),
    Check,
    ClearCheck,
    OpenPractice,
    OpenUrl(&'static str),
    /// Words to show for a while.
    Notify(String),
    SawReboot(bool),
    ForgetDone,
    /// The answer to "which seat is this PC" (None: later).
    ChoseSeat(Option<String>),
    OpenShow,
    /// File ▸ Open Recent Show (Mac #309): a recent show, or a backup opened as a copy.
    OpenRecent(std::path::PathBuf),
    OpenBackup(std::path::PathBuf),
    /// Save the show under a name (the file dialog).
    SaveAs,
    /// The menu bar (Mac's menus, under the title bar; Akira 2026-12-06): undo (true = redo), the keys window,
    /// quit (with the usual question), Ctrl+C / Ctrl+V / Ctrl+A as the keys do.
    Undo(bool),
    KeyList,
    Quit,
    CopyLayers(bool),
    SelectAll,
    /// Edit ▸ Duplicate / Select None: as the keys (ListCmd).
    ListKey(ListCmd),
    /// File ▸ Storage Location (storage.rs): choose a folder, show it in Explorer, back to the standard one.
    ChooseDataFolder,
    RevealDataFolder,
    StandardDataFolder,
    /// A change to the show (edit.rs).
    Edit(Change),
    /// Movies to add / to put in place of a clip (the file dialog).
    AddClips,
    /// Footage is empty: the practice movies go into it, no layer (Mac #442).
    AddSamples,
    ReplaceClip(String),
    /// Corner / mesh editing on or off.
    EditMode(Mode),
    ChoosePoint(usize),
    /// The right-click menu in Mesh mode (Akira 2026-12-03).
    MeshOp(MeshOp),
    /// The preview, editing: a left drag begins on the picture at (x, y) (fractions, y up); the
    /// third number is 40 pixels as a fraction of the picture's height; true = scale (⇧ or ⌥ on a point).
    PressLayer(f64, f64, f64, bool),
    /// Alt held when a move drag starts in the preview (Mac #390, Illustrator): the layer is copied (in front, chosen) and
    /// the copy moves; the original stays.
    CopyForDrag,
    /// The crop frame's handle pressed / dragged to (x, y; Shift keeps the shape, Alt from the middle) (Mac #391).
    CropPress(usize),
    CropDrag(f64, f64, bool, bool),
    /// The pivot dragged to (x, y), or put back in the middle (Mac #392).
    PivotDrag(f64, f64),
    PivotReset,
    /// The crop frame on the preview on / off (C).
    ToggleCrop,
    /// Fit / Fill / Centre of the chosen layer (Mac #386).
    PlaceLayer(crate::warp::PlaceAction),
    /// Flip the chosen layer left-right (true) or top-bottom (Mac #387).
    FlipLayer(bool),
    /// The pointer is at (x, y) while that drag goes on; shift held.
    /// The pointer while a layer drag goes on: where, Shift (one axis), Ctrl (the snapping the other way; Mac #379).
    DragLayer(f64, f64, bool, bool),
    /// A press on the transform frame's point (0–3 corners, 4–7 edge middles), how it is taken, where, and
    /// the snapping's reach (Mac #379).
    PressFrame(usize, crate::editing::FrameGrab, f64, f64, (f64, f64)),
    /// 「Screen に対して均等配置（縦横比を保つ）」 of these layers (Mac #379).
    Spread(Vec<String>, crate::editing::Spread),
    /// A press on the frame around several picked layers (Mac #435): which ones, how it is taken, where.
    PressGroup(Vec<String>, crate::editing::GroupGrab, f64, f64),
    ReleaseLayer,
    /// The preview's Cut paths (Mac #167): the mode on or off; a press on a point, handle or line
    /// (Shift: picks several); the held one dragged to (x, y) (fractions, y up); let go; Delete.
    CutPathMode,
    CutGrab(CutTarget, bool),
    CutDragTo(f64, f64),
    CutRelease,
    CutDelete,
    /// The hand tool (P).
    ToggleHand,
    /// The selection (arrow) tool (V): the hand tool off.
    SelectTool,
    /// A point moved by a fraction of the Screen (y up).
    MovePoint(usize, (f64, f64)),
    /// A mask image for this layer (the file dialog).
    ChooseMask(String),
    /// Another layer was chosen in the list.
    Chosen,
    ClearCounts,
    /// Show a movie's file in Explorer; choose a file for one layer.
    Reveal(String),
    LayerFromFile(String),
    /// A message for the status (e.g. a time that could not be read).
    Notice(String),
}

/// What the control window remembers between launches.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub japanese: bool,
    /// The preview's background: 0 black, 1 white, 2 transparency grid.
    pub preview_bg: u8,
    /// 0 = as Windows, 1 = light, 2 = dark.
    pub theme: u8,
    pub hide_left: bool,
    pub hide_status: bool,
    pub hide_right: bool,
    pub left_tab: u8,
    pub right_tab: u8,
    /// The tab inside Properties: 0 = Layer, 1 = Screen (Mac #307's ui.propTab).
    pub prop_tab: u8,
    /// The tab under the preview: 0 = Screens, 1 = Seat Map, 2 = Debug.
    pub bottom_tab: u8,
    /// A Seat Map is in sight in the layout now (set each frame, not kept): the map's data is made only then.
    pub seat_map_shown: bool,
    /// The order of each tab row after dragging, "key:2,0,1;key2:…" (see `tabs`).
    pub tab_order: String,
    /// The tab of a movie's details: 0 = Preview, 1 = Info (the Mac's clipDetailTab).
    pub clip_tab: u8,
    /// The footage preview's picture height, 60 to 600 px (the Mac's ui.clipPreviewH; 100 at first), set by the line under it (Mac #380).
    pub clip_height: f32,
    /// Footage as icons (first-frame thumbnails in a grid) instead of the list, and their width, 56 to 200 pt
    /// (Mac #424; kept per PC).
    pub footage_icons: bool,
    pub icon_size: f32,
    /// A small first-frame picture before each Layers row's name (Mac #429; shown at first, kept per PC).
    pub layer_thumbs: bool,
    /// Their height, 16 to 64 pt (24 at first; Mac #438).
    pub layer_thumb_size: f32,
    /// The preview's grid ('), its spacing in % of the Screen's width (1 to 50, 10 at first), and snapping (;) to the
    /// grid and to the other layers and the Screen (Mac #379). Preview only; kept per PC.
    pub preview_grid: bool,
    pub grid_percent: f32,
    pub snap_grid: bool,
    pub snap_objects: bool,
    /// Composition guides on the preview (Mac #383): the centre cross, thirds (snapped to as well), the safe areas.
    /// Preview only; kept per PC.
    pub guide_centre: bool,
    pub guide_thirds: bool,
    pub guide_safe: bool,
    /// Rulers on the preview (Ctrl+R) and the guide lines pulled out of them, per Screen id (Mac #382); the unit of their
    /// numbers and of the grid spacing, 0 = %, 1 = px (Mac #393). Preview only; kept per PC, not in the show.
    pub rulers: bool,
    pub unit: u8,
    pub guides: std::collections::BTreeMap<String, crate::guides::Guides>,
    /// Debug's long lines are wrapped (else cut with …, the whole one on hover).
    pub debug_wrap: bool,
    /// The Seat Map as a list, not cards.
    pub seat_list: bool,
    /// The Seat Map window's tab: 0 = Seat Map, 1 = Debug (the status per clip).
    pub seat_tab: u8,
    /// The Seat Map list's column widths (points; 0 = as wide as the words).
    pub seat_cols: [f32; 7],
    /// The Duration column, one width for both the Layers and Footage lists (Mac #300: their right
    /// edges line up), and the columns of Setup's table of machines (points; 0 = automatic).
    pub duration_col: f32,
    pub peer_cols: [f32; 4],
    /// Seconds unused before the window rests while playing (0 = never), and the questions turned
    /// off (settings.rs ConfirmKind).
    pub rest_after: u16,
    pub skips: u8,
    /// This PC opens as master and plays; it starts without the control window.
    pub exhibit_master: bool,
    /// Sync with other machines (default off): off sends and hears nothing and plays alone.
    pub sync: bool,
    pub hide_control: bool,
    /// Kept in the file for the Mac's sake (the outline switch is gone from the preview).
    pub show_selection: bool,
    /// The status text on the Screens: hidden on windows, shown on full screens (I; the Mac's
    /// infoHidden / infoOnFull). Full screens start without it.
    pub info_hidden: bool,
    pub info_on_full: bool,
    /// The folded sections, the left column's width and the status' height (points).
    pub folded: Vec<String>,
    pub left_width: u16,
    /// This PC's layout of the window as JSON (Mac and Windows share the form, docs/design/layout-schema.md);
    /// empty until it is first changed: today's window is drawn from the widths and tabs above.
    pub layout: String,
    /// This PC's workspaces (proto::workspaces JSON, the Mac's "ui.workspaces"); empty until the layout is first changed.
    pub workspaces: String,
    pub status_height: u16,
    /// What the Guide has ticked (guide.rs Done).
    pub learned: u16,
}

/// What the right-click menu in Mesh mode asks for; a point is a mesh point's number.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshOp { ResetPoint(usize), ResetPointHandles(usize), CopyPoint(usize), PastePoint(usize), ResetHandles, ResetMesh, Size(u64) }

/// Fields being typed or dragged, and folded sections.
/// A rectangle dragged in the preview (Mac #379): where it began on the screen, whether it adds to the
/// picked layers (Shift / Ctrl), what was picked before, and what it picks now.
#[derive(Debug, Clone)]
struct Marquee { from: egui::Pos2, add: bool, base: Vec<String>, hits: Vec<String> }

/// The front visible layer whose placed shape holds `q` (a fraction of the Screen, y up).
fn box_at(v: &View, q: (f64, f64)) -> Option<String> {
    let (x, y) = (q.0 as f32, q.1 as f32);
    v.boxes.iter().find(|(_, c)| {
        let side = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let s: Vec<f32> = (0..4).map(|k| side(c[k], c[(k + 1) % 4])).collect();
        s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
    }).map(|(id, _)| id.clone())
}

/// A quad's box: [left, bottom, right, top].
fn quad_box(c: &[(f32, f32); 4]) -> [f32; 4] {
    let (xs, ys) = (c.map(|p| p.0), c.map(|p| p.1));
    [xs.iter().cloned().fold(f32::INFINITY, f32::min), ys.iter().cloned().fold(f32::INFINITY, f32::min), xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max), ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max)]
}

/// The picked layers of the preview: none, one (a plain choice) or several, the front one first.
fn apply_picks(e: &mut Edit, ids: Vec<String>, out: &mut Vec<Action>) {
    match ids.len() {
        0 => e.deselect(),
        1 => e.choose(ids[0].clone()),
        _ => (e.layer, e.layer_picks, e.chosen_folder) = (Some(ids[0].clone()), Picked { focus: Some(ids[0].clone()), picks: ids.into_iter().collect() }, None),
    }
    e.last_list = Some(List::Layers);
    out.push(Action::Chosen);
}

/// The layers picked now (the chosen one when only one).
fn picked_now(e: &Edit) -> Vec<String> {
    if e.layer_picks.picks.is_empty() { e.chosen_id().filter(|s| !s.is_empty()).map(String::from).into_iter().collect() } else { e.layer_picks.picks.iter().cloned().collect() }
}

/// The Footage preview's height: the range of the line under it, and its first height (Mac #380).
pub const CLIP_H: (f32, f32) = (60.0, 600.0);
pub const CLIP_H_AUTO: f32 = 100.0;
/// The Footage icons' width (Mac #424): 56 to 200 pt, 96 at first and on a double click of the slider.
pub const ICON_SIZE: (f32, f32) = (56.0, 200.0);
pub const ICON_SIZE_AUTO: f32 = 96.0;
/// The Layers rows' pictures: their height's range and first value (Mac #438).
pub const LAYER_THUMB_SIZE: (f32, f32) = (16.0, 40.0); // 40 at most: taller left no room for the name and Duration (Mac 2026-12-08)
pub const LAYER_THUMB_AUTO: f32 = 24.0;

/// The Footage preview's own player (Mac #380 ClipPlayback): apart from the show, whose time it does
/// not move. Sound is off unless switched on.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct ClipPlay {
    pub id: String,
    pub at: f64,
    pub playing: bool,
    pub sound: bool,
    /// The window's time at the last frame while playing.
    last: Option<f64>,
    /// The line under the picture is being dragged: its height when the drag began.
    drag_from: Option<f32>,
}

impl ClipPlay {
    /// "0:01.2" (minutes, seconds, tenths), as the Mac's ClipPlayback.clock.
    pub fn clock(t: f64) -> String {
        let v = t.max(0.0);
        format!("{}:{:04.1}", (v / 60.0) as i64, v % 60.0)
    }
    /// Back to no movie, at the start and paused; the sound switch stays.
    pub fn reset(&mut self) { *self = ClipPlay { sound: self.sound, ..Default::default() }; }
    /// The picture comes from the player, not the still.
    pub fn live(&self) -> bool { self.playing || self.at > 0.01 }
    /// What the sound follows now (None: no sound).
    fn sound_of(&self) -> Option<(String, f64, bool)> { self.sound.then(|| (self.id.clone(), self.at, self.playing)) }
    /// Play / pause; from the end it starts again at the start.
    pub fn toggle(&mut self, length: f64) {
        if self.playing { self.playing = false; return; }
        if length > 0.0 && self.at >= length - 0.05 { self.at = 0.0; }
        self.playing = true;
        self.last = None;
    }
    /// Moves on to the window's time `now`; at the end it pauses there (actionAtItemEnd = .pause).
    pub fn step(&mut self, now: f64, length: f64) {
        if !self.playing { self.last = None; return; }
        if let Some(l) = self.last { self.at += (now - l).max(0.0); }
        self.last = Some(now);
        if length > 0.0 && self.at >= length { self.at = length; self.playing = false; self.last = None; }
    }
}

#[derive(Default)]
pub struct Edit {
    /// After a click in the preview (not while points are edited) the arrows nudge the picked layers (Mac #384);
    /// a press anywhere else ends it.
    pub preview_keys: bool,
    /// A guide line held (vertical?, index), and one whose value is being typed (vertical?, index, the text) (Mac #382).
    pub guide_drag: Option<(bool, usize)>,
    /// The crop handle held (Mac #391), and the pivot held (Mac #392).
    pub crop_held: Option<usize>,
    pub pivot_held: bool,
    pub guide_typing: Option<(bool, usize, String)>,
    /// Alt-click on an eye (Mac #394): the Screen, the layer shown alone, and what was visible before.
    pub solo: Option<(String, String, Vec<(String, bool)>)>,
    /// The Footage preview's player (Mac #380).
    pub clip_play: ClipPlay,
    /// A rectangle being dragged from empty space in the preview (Mac #379).
    marquee: Option<Marquee>,
    /// The picked layer right-clicked in the preview while several are picked: its menu is the group's.
    menu_layer: Option<String>,
    /// Screens picked with Ctrl / Shift (Mac #423); their right-click menu acts on all of them.
    pub screen_picks: Picked,
    /// A box dragged from the empty part under the Screens rows (Mac #434), and whether the Screens list was pressed
    /// last (Ctrl+A then picks every Screen).
    screens_band: Option<Band>,
    screens_keys: bool,
    /// Where the Properties tab strip was drawn (its band runs the panel's height, Mac #444).
    pub(crate) prop_band: Option<egui::Rect>,
    /// A box being dragged from the empty part of Layers or Footage (Mac #192): what was picked before it
    /// (kept with Shift or Ctrl), while the drag goes on.
    band_base: Option<Band>,
    /// "Replace Clip": the movie under the pointer in the open list (set again on every frame it is drawn).
    pub(crate) replace_hover: Option<String>,
    /// Right-click menu in Mesh mode: the mesh point under the pointer when it opened.
    menu_point: Option<usize>,
    /// A movie being dragged toward a Footage folder, or onto the preview (a new layer, Mac #361).
    clip_dragging: Option<String>,
    /// The preview's picture as last drawn (where a dragged movie can be let go).
    preview_picture: Option<egui::Rect>,
    /// The folder whose name is being typed (and the text).
    folder_renaming: Option<(String, String)>,
    /// How tall the preview's bar was (it takes a second row when the middle is narrow).
    bar_height: f32,
    time: Option<String>,
    looplen: Option<String>,
    focus_field: bool,
    slider: Option<f64>,
    time_drag: Option<Scrub>,
    loop_drag: Option<Scrub>,
    folded: HashSet<&'static str>,
    /// The show the choices below belong to.
    serial: u64,
    /// How the Footage list is shown (only the view; not saved). Layers is never sorted.
    clip_sort: Option<Sort>,
    /// The chosen layer and movie (ids).
    layer: Option<String>,
    clip: Option<String>,
    /// A question before something is deleted, or before quitting.
    pub question: Option<crate::settings::Question>,
    /// The seats' list: open, the row picked, a name being typed (in `renaming`),
    /// and the card picked in the chooser.
    /// The row chosen in the Seat Map's list (seat id).
    pub map_selected: Option<String>,
    pub choosing: Option<usize>,
    /// Rows picked with Ctrl or Shift, and ↑ ↓ not yet taken.
    layer_picks: Picked,
    clip_picks: Picked,
    pub arrow_step: i32,
    help_asked: Vec<Action>,
    /// The folded sections have been taken from what was kept.
    folded_loaded: bool,
    /// The preview's zoom, a fit of the chosen layer not yet done, and how wide a zoomed picture
    /// is shown (pixels; 0 = fitted).
    pub zoom: Zoom,
    pub fit_layer: bool,
    pub preview_px: u32,
    /// The left list pressed last (what Delete deletes), and a Delete not yet taken.
    last_list: Option<List>,
    left_rect: Option<egui::Rect>,
    /// The layout while a divider is dragged (kept to the prefs when let go), and the divider with where the
    /// pointer took it.
    layout_live: Option<Layout>,
    layout_drag: Option<(crate::layout_draw::DrawnHandle, f32, Layout)>,
    /// A tab being dragged: its area and its place there.
    tab_drag: Option<(String, usize)>,
    /// The left / right / bottom tab numbers seen last frame (a change made elsewhere shows that panel).
    seen_tabs: Option<(u8, u8, u8)>,
    /// Where each area was drawn this frame.
    pub(crate) area_rects: Vec<(String, egui::Rect)>,
    /// A corner being dragged (its area, which corner, where it started) and what letting go would do.
    corner_drag: Option<(String, crate::layout_draw::Corner, egui::Pos2)>,
    corner_act: Option<crate::layout_draw::CornerAction>,
    /// One area filling the window for a while (Ctrl+Enter); not kept.
    pub(crate) maximized: Option<String>,
    /// The size the layout was last drawn in (what a new set of workspaces and Reset are made for).
    layout_size: (f64, f64),
    /// A question about the workspaces being asked (Add / Rename / Delete / Reset All).
    pub(crate) ws_dialog: Option<WsDialog>,
    pub delete_wanted: bool,
    /// Ctrl+A was typed in the control window.
    pub select_all_wanted: bool,
    /// Ctrl+C / Ctrl+V typed in the control window (Mac #210), and the layers copied.
    pub copy_wanted: bool,
    pub paste_wanted: bool,
    copied: Vec<String>,
    /// Ctrl+C in Footage: the movies copied, for Ctrl+V in Layers (new layers; Mac `copyClips`). A copy in one
    /// list empties the other's.
    copied_clips: Vec<String>,
    /// The list keys typed in the control window, not yet taken (Akira 2026-12-07, Mac #371).
    pub list_cmds: Vec<ListCmd>,
    /// A name being typed in a list: (layer or Screen id, the text, still to be focused).
    pub(crate) renaming: Option<(String, String, bool)>,
    /// The layer or folder being dragged in the Layers list.
    dragging: Option<Dragged>,
    /// A drag down the eye column (Mac #166): the state it gives, and the rows already given it.
    eye_swipe: Option<(bool, HashSet<String>)>,
    /// The Layers folder row picked by a press (highlighted, Delete takes the folder away). It only
    /// counts while no layer is chosen: choosing one drops it.
    chosen_folder: Option<String>,
    /// The point held in the preview.
    point: Option<usize>,
    /// A left drag on the picture (move, turn, scale) is going on; the editing gestures of the App.
    gesturing: bool,
    /// A Cut point or handle is held on the preview (Mac #167).
    cut_held: bool,
    /// The Cuts of the footage whose details are open (cuts.rs).
    pub(crate) cuts: cuts::CutUi,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum List { Layers, Footage, Folder, CutPoints, PreviewCut }

/// The keys every list takes (Akira 2026-12-07 "通常考えられる操作はすべて"; Mac #371): Esc, Shift+↑ ↓,
/// Home / End, Ctrl+D, F2 / Enter. Ctrl+A, Ctrl+C / V, Delete and ↑ ↓ have their own flags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListCmd { Clear, Extend(i32), Edge { last: bool, shift: bool }, Duplicate, Rename,
    /// Ctrl+L: lock the picked layers (unlock them when every one is locked); `all` (Ctrl+Alt+L): unlock every
    /// layer of the Screen (Mac #389). Whichever list was pressed last.
    Lock { all: bool },
    /// Ctrl+] / Ctrl+[ one step to the front / back, with Shift to the very front / back (Mac #385), the picked layers.
    Order { front: bool, edge: bool } }

#[derive(Debug, Clone, PartialEq)]
enum Dragged { Layer(String), Folder(String) }

impl Edit {
    /// The layers the arrows nudge (Mac #384): the picked ones, else the chosen one.
    pub fn nudge_targets(&self) -> Vec<String> {
        if self.layer_picks.picks.is_empty() { self.layer.iter().filter(|l| !l.is_empty()).cloned().collect() } else { self.layer_picks.picks.iter().cloned().collect() }
    }

    pub fn choose(&mut self, layer: String) { (self.layer, self.layer_picks) = (Some(layer), Picked::default()); }

    /// ↑ ↓ belong to a list (a layer or footage row was pressed last).
    pub fn list_takes_arrows(&self) -> bool { matches!(self.last_list, Some(List::Layers) | Some(List::Footage)) }

    /// Esc belongs to the list: a row of it is chosen (else Esc does what it does elsewhere, e.g. ends full screen).
    pub fn list_has_choice(&self) -> bool {
        match self.last_list {
            Some(List::Layers) => self.layer.as_deref().is_some_and(|l| !l.is_empty()) || !self.layer_picks.picks.is_empty(),
            Some(List::Footage) => self.clip.is_some(),
            _ => false,
        }
    }

    /// Ctrl+V reads movie files copied in Explorer into Footage: Footage pressed last, or no list (Mac `pasteFilesIntoFootage`).
    pub fn pastes_files(&self) -> bool { matches!(self.last_list, Some(List::Footage) | None) }

    pub fn chosen_id(&self) -> Option<&str> { self.layer.as_deref() }

    /// Choose nothing, on purpose (an empty spot in the preview, a layer hidden): the chosen id is
    /// the empty text, so the front layer is not taken instead (Akira 2026-12-03, like Illustrator).
    pub fn deselect(&mut self) { (self.layer, self.layer_picks, self.chosen_folder) = (Some(String::new()), Picked::default(), None); }

    /// A press on a Layers folder row: no layer stays chosen.
    fn pick_folder(&mut self, folder: String) {
        self.deselect();
        (self.chosen_folder, self.last_list) = (Some(folder), Some(List::Folder));
    }

    fn folder_chosen(&self) -> Option<&str> { self.chosen_folder.as_deref().filter(|_| self.layer.as_deref() == Some("")) }

    /// The chosen layer of the shown Screen, else the front one.
    /// Two or more layers picked: treated as nothing chosen for anything done to one layer (Mac #223).
    pub fn many_layers(&self) -> bool { self.layer_picks.picks.len() > 1 }

    /// The chosen layer, only while exactly one is picked: Properties, the preview's frame, Slice and mask (Mac #223).
    pub fn one_layer<'a>(&self, v: &'a View) -> Option<&'a LayerView> { if self.many_layers() { None } else { self.chosen_layer(v) } }

    pub fn chosen_layer<'a>(&self, v: &'a View) -> Option<&'a LayerView> {
        let layers = &v.shown()?.layers;
        if self.layer.as_deref() == Some("") { return None; }
        layers.iter().find(|l| Some(&l.id) == self.layer.as_ref()).or_else(|| layers.first())
    }

    /// The movie of the Cut editor, when it is on screen: the chosen layer's, in Properties.
    pub fn cut_clip_of<'a>(&self, v: &'a View, p: &Prefs) -> Option<&'a ClipView> {
        if p.hide_right || p.right_tab == 1 || p.right_tab == 2 || self.folded.contains("cut") { return None; }
        let id = &self.one_layer(v)?.clip_id;
        v.clips.iter().find(|c| &c.id == id && !c.cuts.is_empty())
    }

    /// The movie whose details are open: Footage shows the chosen movie, Screens the chosen layer's.
    pub fn details_of<'a>(&self, v: &'a View, p: &Prefs) -> Option<&'a ClipView> {
        // the Cut editor draws on the picture too
        if p.hide_left || self.folded.contains("details") { return None; }
        let id = if p.left_tab == 1 { self.clip.clone() } else { self.one_layer(v).map(|l| l.clip_id.clone()) }?;
        v.clips.iter().find(|c| c.id == id)
    }
}

/// A number being dragged left / right (the Mac's `Scrub`): 0.1 s a point, a tenth of that with shift.
#[derive(Clone, Copy)]
struct Scrub { from: f64, points: f64, value: f64 }

/// Kept among the folded sections when the Cut section was opened.
const CUT_OPEN: &str = "cut:open";
/// A section bar folds with a press.
const FOLD: bool = true;
/// Every section that folds.
const SECTIONS: &[&str] = &["screens", "layers", "footage", "details", "cut", "transform", "crop", "mask", "warp", "blend", "check", "appearance", "machines", "thispc", "exhibit", "trouble"];

use crate::fonts::ICONS;
use crate::settings::ConfirmKind;
use crate::picks::{self, Picked};
use crate::zoom::{Frame, Zoom};
const I_SKIP_BACK: &str = "\u{e5a4}";
const I_BACK: &str = "\u{e038}";
const I_FORWARD: &str = "\u{e036}";
const I_PLAY: &str = "\u{e3d0}";
const I_PAUSE: &str = "\u{e39e}";
const I_OPEN: &str = "\u{e256}";
const I_SAVE: &str = "\u{e248}";
const I_PACKAGE: &str = "\u{e390}";
/// Phosphor file-plus: New Show; broom: Clear This Show (Mac #209).
const I_NEW_SHOW: &str = "\u{e236}";
const I_CLEAR_SHOW: &str = "\u{e21e}"; // eraser, as on the Mac (#222)
const I_MUTE: &str = "\u{e45a}";
const I_SPEAKER: &str = "\u{e44a}";
/// L and R joined / apart (Phosphor link, link-break) and their outputs (speaker-hifi).
const I_LINK: &str = "\u{e2e2}";
const I_LINK_BREAK: &str = "\u{e2e4}";
const I_SPEAKERS: &str = "\u{ea08}";
/// The Layers lock (Mac #389): lock, lock-open.
const I_LOCK: &str = "\u{e2fa}";
const I_LOCK_OPEN: &str = "\u{e306}";
const I_EYE: &str = "\u{e220}";
const I_EYE_OFF: &str = "\u{e224}";
const I_SCISSORS: &str = "\u{eae0}";
/// Properties' Fit / Fill / Centre and flips (Mac #386 #387): arrows-in-simple, arrows-out-simple (the preview bar's
/// whole-view button is arrows-out), crosshair, flip-horizontal, flip-vertical.
const I_FIT: &str = "\u{e09e}";
/// The preview bar's composition guides (Mac #383): selection-all.
const I_GUIDES: &str = "\u{e746}";
/// The preview bar's rulers (Mac #382): ruler.
const I_RULER: &str = "\u{e6b8}";
/// Properties' crop frame switch (Mac #391): crop.
const I_CROP: &str = "\u{e1d4}";
const I_FILL: &str = "\u{e0a6}";
const I_CENTRE: &str = "\u{e1d6}";
const I_FLIP_H: &str = "\u{ed6a}";
const I_FLIP_V: &str = "\u{ed6c}";
const I_PENCIL: &str = "\u{e3b4}";
const I_BACK_TO: &str = "\u{e08a}";
const I_WRAP: &str = "\u{e484}";
/// Phosphor folder: Reveal Source (Mac #380).
const I_FOLDER: &str = "\u{e24a}";
/// The line where a dragged layer or tab will go (blue, as the Mac's).
const DROP_LINE: Color32 = Color32::from_rgb(10, 132, 255);
/// The empty strip under the Layers list that takes a drop to the back (Mac #132).
const END_STRIP: f32 = 28.0;
const I_CARET_UP: &str = "\u{e13c}";
const I_RESET: &str = "\u{e038}";
const I_PLUS: &str = "\u{e3d4}";
const I_MINUS: &str = "\u{e32a}";
const I_COPY: &str = "\u{e1ca}";
const I_UP: &str = "\u{e08e}";
const I_DOWN: &str = "\u{e03e}";
const I_SWAP: &str = "\u{e094}";
const I_CARET_DOWN: &str = "\u{e136}";
const I_CHECK: &str = "\u{e182}";
const I_CARET_RIGHT: &str = "\u{e13a}";
const I_FILM: &str = "\u{e792}";
// the workspaces' icons (Phosphor download-simple, sliders-horizontal, map-trifold, squares-four)
const I_DOWNLOAD: &str = "\u{e20c}";
const I_SLIDERS: &str = "\u{e434}";
const I_MAP: &str = "\u{e31a}";
const I_SQUARES: &str = "\u{e464}";
// Slice and Show get their own marks here (selection-foreground, projector-screen): the scissors are the Slice
// mark of a layer and ▶ is the play button, both near by
const I_SLICE_WS: &str = "\u{eaf6}";
const I_SHOW_WS: &str = "\u{e658}";
const I_MONITOR: &str = "\u{e32e}";
const I_SIDEBAR: &str = "\u{ec24}";
const I_RIGHT_HALF: &str = "\u{e462}";
const I_BOTTOM: &str = "\u{eb16}";

fn icon(glyph: &str, size: f32) -> RichText {
    RichText::new(glyph).family(egui::FontFamily::Name(ICONS.into())).size(size)
}

/// L("日本語", "English"), as Lang.swift.
pub(crate) fn l<'a>(p: &Prefs, ja: &'a str, en: &'a str) -> &'a str { if p.japanese { ja } else { en } }

fn weak(ui: &Ui) -> Color32 { ui.visuals().weak_text_color() }

/// A panel's frame: a rounded area with a gap around it.
fn area(t: &Theme, margin: i8) -> egui::Frame {
    egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(margin)).outer_margin(egui::Margin::same(t.gap_width / 2 + 1))
        .corner_radius(CornerRadius::same(t.radius))
}

pub fn draw(ui: &mut Ui, v: &View, p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    let t = theme::theme(ui.visuals().dark_mode);
    if !e.folded_loaded {
        e.folded_loaded = true;
        e.folded = SECTIONS.iter().copied().filter(|k| p.folded.iter().any(|f| f == k)).collect();
        // the Cut section starts closed (as the Mac's), so what is kept is that it was opened
        if !p.folded.iter().any(|f| f == CUT_OPEN) { e.folded.insert("cut"); }
    }
    if e.serial != v.serial {
        // Another show or seat: its own order, nothing chosen.
        e.serial = v.serial;
        (e.clip_sort, e.layer, e.clip, e.question) = (None, None, None, None);
        (e.layer_picks, e.clip_picks, e.zoom) = Default::default();
        (e.renaming, e.dragging, e.chosen_folder) = (None, None, None);
    }
    // What shows between panels.
    ui.painter().rect_filled(ui.max_rect(), 0.0, t.gap);
    // The menu bar is Windows' own (menu.rs / winmenu.rs): what it shows next, and what was chosen in it.
    // taken once per frame; a frame egui draws twice pushes the actions again (the list starts empty each pass)
    let first = ui.ctx().current_pass_index() == 0;
    let chosen_id = egui::Id::new("menu chosen");
    let chosen: Vec<crate::menu::Cmd> = if first { let c = crate::menu::take(); ui.data_mut(|d| d.insert_temp(chosen_id, c.clone())); c }
        else { ui.data(|d| d.get_temp(chosen_id)).unwrap_or_default() };
    for c in chosen { run_menu(ui, c, first, v, p, e, out); }
    crate::menu::publish(crate::menu::model(v, p));
    sync_window(ui, v, p, out);
    egui::Panel::top("top").show_separator_line(false).frame(area(&t, 8)).show(ui, |ui| {
        top_row(ui, v, p, &t, e, out);
        ui.add_space(6.0);
        transport_row(ui, v, p, &t, e, out);
    });
    if v.view_seat.is_some() {
        egui::Panel::top("seat band").show_separator_line(false).frame(egui::Frame::new().fill(t.seat_edit).inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ui, |ui| seat_band(ui, v, p, &t, e, out));
    }
    // Under the top bar: the layout tree (Mac stage 2, docs/design/ui-layout-design-v0.md 3): areas with tabs,
    // dividers between them, kept per PC.
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| layout_area(ui, v, p, &t, e, out));
    workspace_dialog(ui, p, e);
    crate::seats::chooser(ui, v, p, e, out);
    out.append(&mut e.help_asked);
    if std::mem::take(&mut e.cuts.next_background) { p.preview_bg = (p.preview_bg + 1) % 3; }
    // which sections are folded is kept (the Mac's ui.fold.*)
    let mut folded: Vec<String> = e.folded.iter().filter(|s| **s != "cut").map(|s| s.to_string()).collect();
    if !e.folded.contains("cut") { folded.push(CUT_OPEN.to_string()); }
    folded.sort();
    p.folded = folded;
    if !ui.input(|i| i.pointer.primary_down()) { e.eye_swipe = None; }
    let step = std::mem::take(&mut e.arrow_step);
    if step != 0 { step_row(v, e, step, out); }
    // A press outside the left column: Delete and ↑ ↓ are no longer the lists'. (The Cut's outline,
    // in the right column, takes them itself just after.)
    if let Some(at) = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten()) {
        if e.left_rect.map(|r| !r.contains(at)).unwrap_or(true) && !egui::Popup::is_any_open(ui.ctx()) && e.question.is_none() && !e.cut_held { e.last_list = None; }
    }
    if std::mem::take(&mut e.cuts.pressed_here) { e.last_list = Some(List::CutPoints); }
    if std::mem::take(&mut e.delete_wanted) && e.question.is_none() { delete_pressed(v, p, e, out); }
    // Ctrl+C / Ctrl+V with Layers pressed last: the picked layers duplicated, as the menu's Duplicate (Mac #210);
    // Ctrl+C in Footage, then Ctrl+V in Layers: those movies as new layers (Mac #371).
    let (copy, paste) = (std::mem::take(&mut e.copy_wanted), std::mem::take(&mut e.paste_wanted));
    if e.last_list == Some(List::Layers) && e.question.is_none() {
        if copy { (e.copied, e.copied_clips) = (picked_layers(v, e), vec![]); }
        if paste {
            let here: Vec<String> = v.shown().map(|o| o.layers.iter().filter(|l| e.copied.contains(&l.id)).map(|l| l.id.clone()).collect()).unwrap_or_default();
            let clips: Vec<String> = v.clips.iter().filter(|c| e.copied_clips.contains(&c.id)).map(|c| c.id.clone()).collect();
            if !here.is_empty() { duplicate_layers(e, out, here); }
            else if !clips.is_empty() { add_layers(p, v, e, out, clips); e.last_list = Some(List::Layers); }
        }
    }
    if e.last_list == Some(List::Footage) && copy {
        let ids = picked_clips(v, e);
        if !ids.is_empty() { (e.copied_clips, e.copied) = (ids, vec![]); }
    }
    // Ctrl+A: every row of the list pressed last, or all the points of the outline.
    if std::mem::take(&mut e.select_all_wanted) {
        match e.last_list {
            Some(List::CutPoints) => if let Some(n) = v.clips.iter().find_map(|c| c.cuts.iter().find(|k| Some(&k.id) == e.cuts.selected.as_ref()).map(|k| k.viewing(e.cuts.ap.min(k.path_count() - 1)).shape.len())) { e.cuts.select_all(n); },
            Some(List::Layers) => {
                let order = layer_order(v, e);
                let chosen = e.chosen_layer(v).map(|l| l.id.clone());
                let all = Picked::all(chosen.as_deref(), &order);
                if all.focus != chosen { out.push(Action::Chosen); }
                (e.layer, e.layer_picks, e.chosen_folder) = (all.focus.clone(), all, None);
            }
            Some(List::Footage) => { let all = Picked::all(e.clip.as_deref(), &clip_order(v, e)); (e.clip, e.clip_picks) = (all.focus.clone(), all); }
            // the Screens list pressed last (Mac #434): every Screen of this seat
            None if e.screens_keys && v.view_seat.is_none() && v.outputs.len() > 1 => {
                e.screen_picks = Picked { focus: v.shown().map(|o| o.id.clone()), picks: v.outputs.iter().map(|o| o.id.clone()).collect() };
            }
            _ => {}
        }
    }
    for cmd in std::mem::take(&mut e.list_cmds) { if e.question.is_none() { list_cmd(v, p, e, out, cmd); } }
    crate::settings::question(ui, p, e, out);
    removed(e, out);
}

/// Layers or movies really going (by whatever way, after the question): the picks are dropped, and
/// their list takes Delete and ↑ ↓ (Mac #119). A cancelled question changes nothing.
fn removed(e: &mut Edit, out: &[Action]) {
    for a in out {
        match a {
            Action::Edit(Change::RemoveLayer { .. } | Change::RemoveLayers { .. }) => (e.layer, e.layer_picks, e.last_list) = (None, Picked::default(), Some(List::Layers)),
            Action::Edit(Change::RemoveClip { .. } | Change::RemoveClips { .. }) => (e.clip, e.clip_picks, e.last_list) = (None, Picked::default(), Some(List::Footage)),
            _ => {}
        }
    }
}

fn preview(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let name = v.shown().map(|o| o.name.clone()).unwrap_or(l(p, "Screen がありません", "No screens").into());
    let name = match &v.view_seat { Some((_, seat)) => format!("Seat {seat} / {name}"), None => name.to_string() };
    header_bar_tagged(ui, t, None, &format!("Preview: {name}"), v.view_seat.as_ref().map(|s| s.1.as_str()));
    let mut rect = ui.available_rect_before_wrap();
    rect.max.y -= e.bar_height.max(BAR_HEIGHT);
    ui.painter().rect_filled(rect, t.radius as f32, t.well);
    let mut frame = None;
    e.preview_picture = None;
    match v.preview {
        _ if v.resting => { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, l(p, "再生中は休んでいます（マウスかキーで戻る）", "Resting while playing (move the mouse or press a key)"), egui::FontId::proportional(12.0), t.text); }
        Some((id, [w, h])) if w > 0.0 && h > 0.0 => {
            let f = Frame { room: rect, aspect: w / h, screen_px: v.screen_px, ppp: ui.ctx().pixels_per_point() };
            frame = Some(f);
            let r = ui.interact(rect, ui.scope_id().with("preview"), egui::Sense::click_and_drag());
            wheel(ui, &r, &f, e);
            if std::mem::take(&mut e.fit_layer) {
                match v.chosen_box { Some(b) => e.zoom.focus(b, 0.9, &f), None => out.push(Action::Notice(l(p, "レイヤーを選んでください", "Select a layer").into())) }
            }
            let at = e.zoom.picture(&f);
            e.preview_picture = Some(at);
            let painter = ui.painter().with_clip_rect(rect);
            paint_background(&painter, at, rect, p.preview_bg);
            painter.image(id, at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            painter.rect_stroke(at, 0.0, egui::Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Outside);
            // a movie from Footage over the picture: it becomes a layer where it is let go (Mac #361)
            if e.clip_dragging.is_some() && ui.input(|i| i.pointer.latest_pos()).is_some_and(|q| at.contains(q)) {
                painter.rect_stroke(at, 0.0, egui::Stroke::new(3.0, t.select), egui::StrokeKind::Inside);
            }
            // how wide the picture is in pixels, so a zoomed one is drawn sharp
            e.preview_px = (e.zoom.level.map(|_| at.width() * f.ppp).unwrap_or(0.0)) as u32;
            crate::marks::labels(&painter, at, &v.labels);
            if p.preview_grid { preview_grid(&painter, at, rect, p.grid_percent); }
            composition_guides(&painter, at, rect, p, t);
            let held = e.point.is_some();
            if v.hand && r.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); }
            // the Cut's paths take presses on their points, handles and lines first (Mac #167)
            let cut_took = match (&v.cut_overlay, v.hand) { (Some(o), false) => cut_paths(ui, o, at, rect, &r, e, out), (Some(o), true) => { draw_cut_paths(ui, o, at, rect); false } _ => false };
            // the crop frame (C) or the pivot of the chosen layer (Mac #391 #392)
            let crop_took = !cut_took && !v.hand && crop_and_pivot(ui, v, e, at, &r, out);
            // the rulers and their guide lines (Ctrl+R; Mac #382) take presses on them first
            let guide_took = !cut_took && rulers_and_guides(ui, v, p, t, e, at, rect, &r, (v.screen_px as f64, (v.screen_px * h / w) as f64), crop_took) || crop_took;
            // a click here: the arrows nudge the picked layers (Mac #384); a press anywhere else ends that
            if ui.input(|i| i.pointer.any_pressed()) { e.preview_keys = r.hovered() && !v.hand && v.editing.as_ref().map_or(true, |d| d.always); }
            // several picked: their group's frame instead of the one layer's (Mac #435)
            if let Some(d) = v.editing.as_ref().filter(|d| !cut_took && !crop_took && !(v.crop_on && v.crop_frame.is_some()) && !(d.always && e.many_layers())) { points(ui, d, at, rect, &r, e, out); }
            if let Some(d) = v.editing.as_ref().filter(|d| matches!(d.mode, Mode::Mesh | Mode::Bezier) && !v.hand) { mesh_menu(ui, v, d, at, &r, p, e, out); }
            else if !v.hand {
                // Mac #152: a right click chooses the layer under the pointer and opens its menu; on one of
                // several picked layers the menu is the group's (Mac #379)
                if r.secondary_clicked() {
                    if let Some(pressed) = r.interact_pointer_pos() {
                        let q = crate::zoom::fraction(at, pressed);
                        let hit = box_at(v, q);
                        if e.many_layers() && hit.as_ref().is_some_and(|h| e.layer_picks.picks.contains(h)) { e.menu_layer = hit; }
                        else {
                            e.menu_layer = None;
                            out.push(Action::PickLayer(q.0, q.1));
                            if v.editing.is_none() { e.last_list = Some(List::Layers); } // Delete takes the layer chosen here, not while its points are edited (Akira 2026-12-07, Mac #366)
                        }
                    }
                }
                let group = e.menu_layer.clone().and_then(|id| v.shown().and_then(|o| o.layers.iter().find(|l| l.id == id).cloned()));
                r.context_menu(|ui| match &group { Some(l) => layer_menu(ui, v, p, e, out, l, None), None => preview_layer_menu(ui, v, p, e, out) });
            }
            if let (Some(d), false) = (&v.editing, v.hand) { if e.gesturing { ui.ctx().set_cursor_icon(gesture_cursor(d, at, &r)); } else { cursor_over(ui, d, at, &r); } }
            // Not a point. A left drag moves the picture only with the hand tool (P), and the middle
            // button always does (Akira 2026-12-02); otherwise, while editing, a left drag moves the
            // layer (inside it), turns it (just outside a corner) or picks another; a press picks.
            if !held && e.point.is_none() && !cut_took && !guide_took {
                let primary = r.dragged_by(egui::PointerButton::Primary);
                if r.dragged_by(egui::PointerButton::Middle) || (v.hand && primary) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if r.drag_delta() != egui::Vec2::ZERO { e.zoom.pan_by(r.drag_delta(), &f); }
                } else if !v.hand {
                    // Shift or Ctrl at the press: a click adds the layer to the picked ones or takes it out, a drag
                    // from empty space adds a rectangle's layers (Mac #379)
                    let add = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl);
                    if r.drag_started_by(egui::PointerButton::Primary) && !e.gesturing && e.marquee.is_none() {
                        if let Some(o) = ui.input(|i| i.pointer.press_origin()) {
                            let q = crate::zoom::fraction(at, o);
                            let hit = box_at(v, q);
                            let on = |c: &(f32, f32)| egui::pos2(at.left() + c.0 * at.width(), at.bottom() - c.1 * at.height());
                            let turn_zone = v.editing.as_ref().is_some_and(|d| d.points.iter().take(4).any(|c| on(c).distance(o) < 40.0));
                            // several picked: their frame moves, scales or turns them all (Mac #435)
                            let group = if add { None } else { group_box(v, e).and_then(|u| group_grab(u, at, o)) };
                            if let Some(grab) = group {
                                out.push(Action::PressGroup(picked_now(e), grab, q.0, q.1));
                                e.gesturing = true;
                            } else if add || (hit.is_none() && !turn_zone) {
                                // a rectangle from empty space (with Shift / Ctrl on a layer the click toggles it, nothing to drag)
                                if hit.is_none() { e.marquee = Some(Marquee { from: o, add, base: if add { picked_now(e) } else { vec![] }, hits: vec![] }); }
                            } else {
                                out.push(Action::PressLayer(q.0, q.1, (40.0 / at.height().max(1.0)) as f64, false));
                                if ui.input(|i| i.modifiers.alt) && hit.is_some() { out.push(Action::CopyForDrag); }
                                if v.editing.is_none() { e.last_list = Some(List::Layers); } // Delete takes the layer chosen here, not while its points are edited (Akira 2026-12-07, Mac #366)
                                e.gesturing = true;
                            }
                        }
                    }
                    if e.gesturing && primary {
                        if let Some(pos) = r.interact_pointer_pos() {
                            let q = crate::zoom::fraction(at, pos);
                            out.push(Action::DragLayer(q.0, q.1, ui.input(|i| i.modifiers.shift), ui.input(|i| i.modifiers.ctrl)));
                        }
                    }
                    if r.clicked() && !e.gesturing {
                        if let Some(pressed) = r.interact_pointer_pos() {
                            let q = crate::zoom::fraction(at, pressed);
                            match box_at(v, q).filter(|_| add) {
                                Some(id) => {
                                    let mut ids = picked_now(e);
                                    if let Some(k) = ids.iter().position(|x| *x == id) { ids.remove(k); } else { ids.push(id); }
                                    let order: Vec<String> = v.boxes.iter().map(|b| b.0.clone()).filter(|b| ids.contains(b)).collect();
                                    apply_picks(e, order, out);
                                }
                                None => {
                                    out.push(Action::PickLayer(q.0, q.1));
                                    if v.editing.is_none() { e.last_list = Some(List::Layers); } // Delete takes the layer chosen here, not while its points are edited (Akira 2026-12-07, Mac #366)
                                }
                            }
                        }
                    }
                }
            }
            if e.gesturing && !ui.input(|i| i.pointer.primary_down()) { e.gesturing = false; out.push(Action::ReleaseLayer); }
            marquee(ui, v, at, rect, e, out);
            picked_boxes(&painter, v, at, e, ui.visuals().selection.bg_fill);
            guides(&painter, v, at);
        }
        _ => { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, l(p, "プレビューを準備しています", "Preparing the preview"), egui::FontId::proportional(12.0), t.text); }
    }
    // editing another seat (Mac #188): an orange frame round the preview
    if v.view_seat.is_some() { ui.painter().rect_stroke(rect, t.radius as f32, egui::Stroke::new(3.0, t.seat_edit), egui::StrokeKind::Inside); }
    ui.advance_cursor_after_rect(rect);
    let bar = ui.scope(|ui| preview_bar(ui, v, p, t, e, frame, out)).response.rect.height();
    if (bar.max(BAR_HEIGHT) - e.bar_height.max(BAR_HEIGHT)).abs() > 0.5 { e.bar_height = bar; ui.ctx().request_repaint(); }
}

const BAR_HEIGHT: f32 = 26.0;
/// The right column (Properties) is never narrower than its rows of tools, so nothing is cut at the
/// left (Mac #154); since Mac #176 it can go down to 260, the Cut tools wrapping and the sliders shrinking.
pub(crate) const RIGHT_LEAST: f32 = 260.0;
/// How wide it starts (its tools fit on one row).
pub(crate) const RIGHT_START: f32 = 380.0;

/// The wheel zooms about the pointer; a touchpad's two-finger scroll moves, a pinch zooms.
fn wheel(ui: &Ui, r: &egui::Response, f: &Frame, e: &mut Edit) {
    let Some(at) = r.hover_pos() else { return };
    let pinch = ui.input(|i| i.zoom_delta());
    if pinch != 1.0 { let z = e.zoom.current(f) * pinch; e.zoom.set(Some(z), Some(at), f); return; }
    let events = ui.input(|i| i.events.clone());
    for ev in events {
        let egui::Event::MouseWheel { unit, delta, .. } = ev else { continue };
        if unit == egui::MouseWheelUnit::Point { e.zoom.pan_by(delta, f); }
        else if delta.y != 0.0 { let z = e.zoom.current(f) * 1.1f32.powf(delta.y.signum()); e.zoom.set(Some(z), Some(at), f); }
    }
}

/// Under the preview (ControlView.swift `PreviewBar` :1268): the zoom and the view switches.
fn preview_bar(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, f: Option<Frame>, out: &mut Vec<Action>) {
    let layer = e.one_layer(v).is_some();
    ui.horizontal_wrapped(|ui| {
        // all of them fit under the preview of the narrowest window (900 wide, both columns)
        ui.spacing_mut().item_spacing.x = 1.0;
        ui.spacing_mut().button_padding = egui::vec2(3.0, 2.0);
        let mut set: Option<Option<f32>> = None;
        ui.add_enabled_ui(f.is_some(), |ui| {
            // A little wider and as tall as the icons beside it (Akira 2026-12-03).
            ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
            ui.menu_button(format!("{}  {I_CARET_DOWN}", e.zoom.words(p.japanese)), |ui| {
                if ui.button(l(p, "全体（画面に合わせる）", "Fit")).clicked() { set = Some(None); ui.close(); }
                if ui.add_enabled(layer, egui::Button::new(l(p, "選んだレイヤーに合わせる（Shift+Z）", "Fit Selected Layer (Shift+Z)"))).clicked() { e.fit_layer = true; ui.close(); }
                ui.separator();
                for z in [0.25f32, 0.5, 1.0, 2.0, 4.0] {
                    let can = f.map(|f| z <= f.max_level() + 0.001).unwrap_or(false);
                    if ui.add_enabled(can, egui::Button::new(format!("{:.0} %", z * 100.0))).clicked() { set = Some(Some(z)); ui.close(); }
                }
            }).response.on_hover_text(l(p, "拡大率。ホイールで拡大・縮小、手のひらツール（P）かホイールのボタンで動かす。100 % は Screen の画素そのまま", "Zoom. The wheel zooms; the hand tool (P) or the middle button moves. 100 % is the screen's own pixels"));
        });
        if let (Some(level), Some(f)) = (set, f) { e.zoom.set(level, None, &f); }
        if bar_icon(ui, t, "\u{e0a2}", e.zoom.level.is_none(), true, l(p, "全体を表示", "Fit")) { e.zoom = Default::default(); }
        if bar_icon(ui, t, "\u{e626}", false, layer, l(p, "選んだレイヤーに合わせる（Shift+Z）", "Fit the selected layer (Shift+Z)")) { e.fit_layer = true; }
        ui.add_space(4.0);
        if bar_icon(ui, t, "\u{e296}", v.grid, layer, l(p, "確認用の格子（G）", "Grid (G)")) { out.push(Action::ToggleGrid); p.right_tab = 0; p.prop_tab = 0; }
        // the preview's own grid ('), its spacing, and snapping (;) (Mac #379)
        if drawn_icon(ui, t, p.preview_grid, l(p, "プレビューの格子（'）。Screen には出ない", "Preview grid ('). Not shown on the Screens"), grid_glyph) { p.preview_grid = !p.preview_grid; }
        if p.preview_grid { grid_percent_menu(ui, p, v.screen_px); }
        if drawn_icon(ui, t, p.snap_grid, l(p, "格子に吸着（;）。ドラッグ中に Ctrl を押すと逆", "Snap to the grid (;). Hold Ctrl while dragging for the opposite"), magnet_glyph) { p.snap_grid = !p.snap_grid; }
        // the composition guides (Mac #383): one icon, a small menu with a switch for each
        let any = p.guide_centre || p.guide_thirds || p.guide_safe;
        ui.menu_button(if any { icon(I_GUIDES, 14.0).color(t.select) } else { icon(I_GUIDES, 14.0) }, |ui| {
            let words = [l(p, "中央の十字", "Centre cross"), l(p, "三分割（吸着の対象にもなる）", "Thirds (snapped to as well)"),
                l(p, "セーフエリア（アクション 93 %・タイトル 90 %）", "Safe areas (action 93 %, title 90 %)")];
            ui.checkbox(&mut p.guide_centre, words[0]);
            ui.checkbox(&mut p.guide_thirds, words[1]);
            ui.checkbox(&mut p.guide_safe, words[2]);
        }).response.on_hover_text(l(p, "ガイド: 中央の十字・三分割・セーフエリア（プレビューだけ。Screen には出ない）", "Guides: centre cross, thirds, safe areas (preview only, not on the Screens)"));
        // the rulers and guide lines (Ctrl+R; Mac #382)
        if bar_icon(ui, t, I_RULER, p.rulers, f.is_some(), l(p, "定規とガイド線（Ctrl+R）。定規からドラッグでガイド、定規へ戻すと消える、ダブルクリックで数値。Screen には出ない", "Rulers and guide lines (Ctrl+R). Drag from a ruler for a guide, drag it back to remove, double-click to type a value. Not shown on the Screens")) { p.rulers = !p.rulers; }
        if drawn_icon(ui, t, p.snap_objects, l(p, "ほかのレイヤーと Screen の端・中心に吸着（スマートガイド）。Ctrl で逆", "Snap to other layers and the Screen's edges and middles (smart guides). Ctrl for the opposite"), guide_glyph) { p.snap_objects = !p.snap_objects; }
        ui.add_space(4.0);
        if bar_icon(ui, t, "\u{e1dc}", !v.hand, f.is_some(), l(p, "選択ツール（V）。素材をドラッグで移動・回転", "Selection tool (V). Drag a layer to move or turn it")) { out.push(Action::SelectTool); }
        background_button(ui, t, p);
        // the hand: a press picks it, a double press shows all (the first press is taken back; Mac, Akira 2026-12-04)
        let text = if v.hand { icon("\u{e57c}", 14.0).color(t.select) } else { icon("\u{e57c}", 14.0) };
        let hand = ui.add_enabled(f.is_some(), egui::Button::new(text).frame(v.hand).min_size(egui::vec2(21.0, 20.0)))
            .on_hover_text(l(p, "手のひらツール（P）。左ドラッグでプレビューを動かす。ダブルクリックで全体を表示", "Hand tool (P). A left drag moves the preview. Double-click to fit"));
        if hand.double_clicked() { e.zoom = Default::default(); out.push(Action::ToggleHand); }
        else if hand.clicked() { out.push(Action::ToggleHand); }
        if bar_icon(ui, t, "\u{e478}", v.show_labels, true, l(p, "レイヤー名とファイル名（T）", "Layer and file names (T)")) { out.push(Action::ShowLabels(!v.show_labels)); }
        if bar_icon(ui, t, "\u{e2a2}", v.show_ident, true, l(p, "PC 名とディスプレイの番号（N）", "PC names and display numbers (N)")) { out.push(Action::ShowIdent(!v.show_ident)); p.right_tab = 1; }
        if bar_icon(ui, t, "\u{e2ce}", v.show_info, true, l(p, "動作確認の文字（I）", "Info text (I)")) { out.push(Action::ShowInfo(!v.show_info)); p.right_tab = 1; }
        ui.add_space(4.0);
        let editing = v.editing.as_ref().filter(|d| !d.always).map(|d| d.mode);
        if bar_icon(ui, t, "\u{ebe6}", editing == Some(Mode::Corners), layer, l(p, "変形（E）。素材の中をドラッグで移動、角の外で回転、角の点で四隅（⇧ か ⌥ で縦横比を保って全体を拡大縮小）", "Transform (E). Drag inside to move, outside a corner to turn, a corner point to pin (Shift or Alt: scale it all, aspect kept)")) { out.push(Action::EditMode(Mode::Corners)); p.right_tab = 0; p.prop_tab = 0; }
        let has_cut = e.one_layer(v).is_some_and(|l| l.cut.is_some());
        if bar_icon(ui, t, I_SCISSORS, v.cut_path_on, has_cut || v.cut_path_on, l(p, "Slice のパス。選んだレイヤーの Slice のパスを絵の上に出し、点とハンドルをドラッグで直す（Shift で複数、Delete で消す、線をクリックで点を足す）。新しいパスは Slice の編集窓のペンで", "Slice paths. Shows the chosen layer's Slice paths on the picture; drag points and handles (Shift: several, Delete: remove, click the line: add a point). New paths: the pen of the Slice editor")) { out.push(Action::CutPathMode); }
        if bar_icon(ui, t, "\u{ec8c}", matches!(editing, Some(Mode::Mesh) | Some(Mode::Bezier)), layer, l(p, "曲面メッシュ（W）。点をドラッグ、押した点のハンドルで曲げる", "Mesh (W). Drag points; bend with the picked point's handles")) { out.push(Action::EditMode(Mode::Bezier)); p.right_tab = 0; p.prop_tab = 0; }
        // no full-screen button here: full screen is each Screen's own, on its Screens row (Mac #412; F still works)
    });
}

/// A small switch under the preview, lit while on.
/// What lies behind the layers on the preview (the Mac's menu): black, white or a transparency
/// grid. Only the preview; the Screens stay black.
fn paint_background(painter: &egui::Painter, at: egui::Rect, room: egui::Rect, mode: u8) {
    match mode {
        1 => { painter.rect_filled(at, 0.0, Color32::WHITE); }
        2 => {
            // light squares, then the dark ones, only those that show
            let cell = 8.0;
            painter.rect_filled(at, 0.0, Color32::from_gray(204));
            let seen = at.intersect(room);
            if seen.width() <= 0.0 || seen.height() <= 0.0 { return; }
            let (x0, y0) = (((seen.left() - at.left()) / cell).floor() as i32, ((seen.top() - at.top()) / cell).floor() as i32);
            let (x1, y1) = (((seen.right() - at.left()) / cell).ceil() as i32, ((seen.bottom() - at.top()) / cell).ceil() as i32);
            for j in y0..y1 {
                for i in x0..x1 {
                    if (i + j) % 2 != 0 { continue; }
                    let r = egui::Rect::from_min_size(egui::pos2(at.left() + i as f32 * cell, at.top() + j as f32 * cell), egui::vec2(cell, cell)).intersect(seen);
                    painter.rect_filled(r, 0.0, Color32::from_gray(140));
                }
            }
        }
        _ => { painter.rect_filled(at, 0.0, Color32::BLACK); }
    }
}

/// The bar's background button: shows the one in use; a press goes to the next.
fn background_button(ui: &mut Ui, t: &Theme, p: &mut Prefs) {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(21.0, 20.0), egui::Sense::click());
    let sq = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    let painter = ui.painter();
    paint_background(painter, sq, sq, p.preview_bg);
    // black and white get an orange edge so they do not melt into the bar (Akira 2026-12-03)
    let edge = if p.preview_bg <= 1 { Color32::from_rgb(255, 149, 0) } else if r.hovered() { t.select } else { t.weak };
    painter.rect_stroke(sq, 0.0, egui::Stroke::new(if p.preview_bg <= 1 { 1.5 } else { 1.0 }, edge), egui::StrokeKind::Outside);
    let now = [l(p, "黒", "black"), l(p, "白", "white"), l(p, "透明グリッド", "transparency grid")][(p.preview_bg as usize).min(2)];
    let tip = format!("{}{}{}", l(p, "背景色（今は ", "Background colour (now "), now, l(p, "）。押すと 黒 → 白 → 透明グリッド の順に変わる。プレビューだけで Screen には出ない", "). Click: black, white, transparency grid. Preview only, not on the Screens"));
    let tip = tip.as_str();
    if r.on_hover_text(tip).clicked() { p.preview_bg = (p.preview_bg + 1) % 3; }
}

/// A bar switch drawn with lines (the icon font has no grid, magnet or guide marks that fit).
fn drawn_icon(ui: &mut Ui, t: &Theme, on: bool, tip: &str, glyph: fn(&egui::Painter, egui::Rect, egui::Stroke)) -> bool {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(21.0, 20.0), egui::Sense::click());
    let painter = ui.painter();
    if on { painter.rect_filled(rect, 3.0, ui.visuals().widgets.inactive.weak_bg_fill); }
    else if r.hovered() { painter.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill); }
    let ink = if on { t.select } else { ui.visuals().text_color() };
    glyph(painter, egui::Rect::from_center_size(rect.center(), egui::vec2(12.0, 12.0)), egui::Stroke::new(1.3, ink));
    r.on_hover_text(tip).clicked()
}

fn grid_glyph(p: &egui::Painter, r: egui::Rect, s: egui::Stroke) {
    p.rect_stroke(r, 1.0, s, egui::StrokeKind::Inside);
    for k in [1.0, 2.0] {
        let x = r.left() + r.width() * k / 3.0;
        let y = r.top() + r.height() * k / 3.0;
        p.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], s);
        p.line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], s);
    }
}

fn magnet_glyph(p: &egui::Painter, r: egui::Rect, s: egui::Stroke) {
    // a horseshoe magnet: two legs and the bend at the bottom
    let (c, rad) = (egui::pos2(r.center().x, r.bottom() - 4.5), 4.5);
    let mut line = vec![egui::pos2(c.x - rad, r.top())];
    for k in 0..=8 { let a = std::f32::consts::PI * (k as f32 / 8.0); line.push(egui::pos2(c.x - rad * a.cos(), c.y + rad * a.sin())); }
    line.push(egui::pos2(c.x + rad, r.top()));
    p.add(egui::Shape::line(line, s));
    for x in [c.x - rad, c.x + rad] { p.line_segment([egui::pos2(x - 1.5, r.top() + 3.0), egui::pos2(x + 1.5, r.top() + 3.0)], s); }
}

fn guide_glyph(p: &egui::Painter, r: egui::Rect, s: egui::Stroke) {
    // two boxes lined up on a middle line
    let x = r.center().x;
    p.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], egui::Stroke::new(s.width, Color32::from_rgb(255, 26, 191)));
    p.rect_stroke(egui::Rect::from_center_size(egui::pos2(x, r.top() + 2.5), egui::vec2(10.0, 4.0)), 0.0, s, egui::StrokeKind::Inside);
    p.rect_stroke(egui::Rect::from_center_size(egui::pos2(x, r.bottom() - 3.0), egui::vec2(6.0, 5.0)), 0.0, s, egui::StrokeKind::Inside);
}

/// The preview grid's spacing as a pulldown of set steps (Mac, Akira 2026-12-07), the same size and look as the
/// zoom's; its words stay readable on the open (selected) fill.
const GRID_STEPS: [f32; 7] = [2.0, 5.0, 10.0, 12.5, 20.0, 25.0, 50.0];
fn grid_percent_menu(ui: &mut Ui, p: &mut Prefs, screen_w: f32) {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
        let open_ink = ui.visuals().selection.stroke.color;
        ui.visuals_mut().widgets.open.fg_stroke.color = open_ink;
        let tip = l(p, "格子の間隔（Screen の幅に対して。単位は % / px）。押して選ぶ", "Grid spacing (of the Screen's width; unit % / px). Press to choose");
        let mut chosen = None;
        let mut unit = p.unit;
        // shown in the unit (Mac #393); the kept value stays a percent of the Screen's width
        let label = |s: f32, unit: u8| {
            let v = crate::guides::value(s as f64 / 100.0, unit, false, (screen_w as f64, 0.0));
            format!("{}{}{}", crate::guides::text(v, unit), if unit == crate::guides::PERCENT { "" } else { " " }, crate::guides::symbol(unit))
        };
        let words = l(p, "単位（定規・ガイド・格子）", "Unit (rulers, guides, grid)");
        ui.menu_button(format!("{}  {I_CARET_DOWN}", label(p.grid_percent, p.unit)), |ui| {
            for s in GRID_STEPS {
                if ui.selectable_label((p.grid_percent - s).abs() < 0.01, label(s, unit)).clicked() { chosen = Some(s); ui.close(); }
            }
            ui.separator();
            ui.label(RichText::new(words).small());
            ui.horizontal(|ui| {
                for u in [crate::guides::PERCENT, crate::guides::PX] { ui.selectable_value(&mut unit, u, crate::guides::symbol(u)); }
            });
        }).response.on_hover_text(tip);
        if let Some(s) = chosen { p.grid_percent = s; }
        p.unit = unit;
    });
}

fn bar_icon(ui: &mut Ui, t: &Theme, glyph: &str, on: bool, enabled: bool, tip: &str) -> bool {
    let text = if on { icon(glyph, 14.0).color(t.select) } else { icon(glyph, 14.0) };
    ui.add_enabled(enabled, egui::Button::new(text).frame(on).min_size(egui::vec2(21.0, 20.0))).on_hover_text(tip).clicked()
}


/// The Cut's paths over the preview (Mac #167): closed white, open yellow; points as squares (picked
/// cyan), the picked points' handles.
fn draw_cut_paths(ui: &Ui, o: &CutOverlay, at: egui::Rect, room: egui::Rect) {
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    let painter = ui.painter().with_clip_rect(room);
    let cyan = Color32::from_rgb(0, 220, 230);
    for (line, open) in &o.paths {
        painter.add(egui::Shape::line(line.iter().map(|q| on(*q)).collect(), egui::Stroke::new(1.5, if *open { Color32::YELLOW } else { Color32::WHITE })));
    }
    for (_, _, _, end, from) in &o.handles {
        painter.line_segment([on(*from), on(*end)], egui::Stroke::new(1.0, cyan));
        painter.circle_filled(on(*end), 3.5, cyan);
    }
    for (_, _, q, picked) in &o.points {
        let sq = egui::Rect::from_center_size(on(*q), egui::vec2(7.0, 7.0));
        painter.rect(sq, 0.0, if *picked { cyan } else { Color32::WHITE }, egui::Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Middle);
    }
}

/// What of the Cut's paths lies under `pos`: a handle end, a point, then a line (within 8 points).
fn cut_target(o: &CutOverlay, at: egui::Rect, pos: egui::Pos2) -> Option<CutTarget> {
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    let near = |q: (f32, f32), r: f32| on(q).distance(pos) <= r;
    if let Some(h) = o.handles.iter().rev().find(|h| near(h.3, 8.0)) { return Some(if h.2 { CutTarget::Out(h.0, h.1) } else { CutTarget::In(h.0, h.1) }); }
    if let Some(p) = o.points.iter().rev().find(|p| near(p.2, 8.0)) { return Some(CutTarget::Point(p.0, p.1)); }
    o.sides.iter().map(|s| (s, on(s.3).distance(pos))).filter(|x| x.1 <= 6.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| CutTarget::Side(s.0, s.1, s.2))
}

/// Draws the Cut's paths and takes a press on them; everything else is left to the preview's own
/// handling (choosing, moving, turning layers, the hand). True while a press is theirs.
fn cut_paths(ui: &mut Ui, o: &CutOverlay, at: egui::Rect, room: egui::Rect, r: &egui::Response, e: &mut Edit, out: &mut Vec<Action>) -> bool {
    draw_cut_paths(ui, o, at, room);
    let was = e.cut_held;
    let (pressed, down, pos, shift) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos(), i.modifiers.shift));
    if pressed && r.hovered() {
        if let Some(target) = pos.and_then(|q| cut_target(o, at, q)) {
            out.push(Action::CutGrab(target, shift));
            (e.cut_held, e.last_list) = (true, Some(List::PreviewCut));
            return true;
        }
    }
    if let Some(q) = pos.filter(|_| r.hovered() && !e.cut_held) {
        if cut_target(o, at, q).is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    }
    if e.cut_held {
        if down {
            if let Some(q) = pos.filter(|_| r.dragged()) { let f = crate::zoom::fraction(at, q); out.push(Action::CutDragTo(f.0, f.1)); }
        } else {
            e.cut_held = false;
            out.push(Action::CutRelease);
        }
    }
    was || e.cut_held
}

/// Right click on the Mesh: a menu for the point under the pointer (or the open ground), after Adobe's
/// point menus. Each item says what it does.
fn mesh_menu(ui: &mut Ui, v: &View, d: &Drawing, at: egui::Rect, r: &egui::Response, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    let meshes = d.knobs_from.unwrap_or(d.points.len());
    if r.secondary_clicked() {
        e.menu_point = ui.input(|i| i.pointer.interact_pos()).and_then(|from|
            d.points.iter().take(meshes).enumerate().map(|(k, q)| (k, on(*q).distance(from))).filter(|x| x.1 < 12.0)
                .min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0));
        if let Some(k) = e.menu_point { out.push(Action::ChoosePoint(k)); }
    }
    let size = ((meshes as f64).sqrt().round() as u64).saturating_sub(1);
    let point = e.menu_point;
    r.context_menu(|ui| {
        let mut op = |ui: &mut Ui, m: MeshOp| { out.push(Action::MeshOp(m)); ui.close(); };
        if let Some(k) = point {
            if ui.button(l(p, "この点を元の位置に戻す", "Reset This Point")).clicked() { op(ui, MeshOp::ResetPoint(k)); }
            if ui.button(l(p, "この点のハンドルを自動に戻す", "Reset This Point's Handles")).clicked() { op(ui, MeshOp::ResetPointHandles(k)); }
            ui.separator();
            if ui.button(l(p, "この点をコピー（位置とハンドル）", "Copy Point (position and handles)")).clicked() { op(ui, MeshOp::CopyPoint(k)); }
            if ui.add_enabled(crate::editing::mesh_clip_present(), egui::Button::new(l(p, "コピーした点を貼り付け", "Paste Point"))).clicked() { op(ui, MeshOp::PastePoint(k)); }
            ui.separator();
        }
        if ui.button(l(p, "全部のハンドルを自動に戻す", "Reset All Handles")).clicked() { op(ui, MeshOp::ResetHandles); }
        if ui.button(l(p, "メッシュ全体を元に戻す", "Reset Whole Mesh")).clicked() { op(ui, MeshOp::ResetMesh); }
        ui.separator();
        ui.menu_button(l(p, "格子の分割数（点が戻る）", "Grid Divisions (resets points)"), |ui| {
            for k in 2..=8u64 {
                if ui.selectable_label(k == size, format!("{k} × {k}")).clicked() && k != size { op(ui, MeshOp::Size(k)); }
            }
        });
        // the layer's own items too, at the end (Mac #152)
        ui.separator();
        preview_layer_menu(ui, v, p, e, out);
    });
}

/// The right-click menu of a layer in the preview (Mac #152): clear its properties, hide or show,
/// duplicate, bring forward or send backward, delete (the movie stays in Footage).
fn preview_layer_menu(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    let Some(layer) = e.one_layer(v).cloned() else {
        ui.label(RichText::new(l(p, "レイヤーの上で右クリックすると、そのレイヤーのメニューが出る", "Right-click a layer for its menu")).small().color(weak(ui)));
        return;
    };
    let id = layer.id.clone();
    ui.menu_button(l(p, "プロパティをクリア", "Clear Properties"), |ui| {
        let mut clear = |ui: &mut Ui, changes: Vec<Change>| { for c in changes { out.push(Action::Edit(c)); } ui.close(); };
        if ui.button(l(p, "位置・大きさ・回転", "Position, Size, Rotation")).clicked() { clear(ui, vec![Change::ResetTransform { layer: id.clone() }]); }
        if ui.button(l(p, "四隅", "Corner Pin")).clicked() { clear(ui, vec![Change::Corners { layer: id.clone(), corners: None }]); }
        if ui.button(l(p, "メッシュ", "Mesh")).clicked() { clear(ui, vec![Change::Mesh { layer: id.clone(), mesh: vec![] }]); }
        ui.separator();
        if ui.button(l(p, "変形すべて", "All Transforms")).clicked() {
            clear(ui, vec![Change::ResetTransform { layer: id.clone() }, Change::Corners { layer: id.clone(), corners: None }, Change::Mesh { layer: id.clone(), mesh: vec![] }]);
        }
    });
    mesh_fit_items(ui, v, p, &layer, out);
    ui.separator();
    if ui.button(if layer.visible { l(p, "隠す", "Hide") } else { l(p, "見せる", "Show") }).clicked() { out.push(Action::Edit(Change::Visible { layer: id.clone(), on: !layer.visible })); ui.close(); }
    if ui.button(l(p, "複製", "Duplicate")).clicked() {
        let copy = edit::new_id();
        e.choose(copy.clone());
        out.push(Action::Edit(Change::DuplicateLayer { layer: id.clone(), id: copy }));
        ui.close();
    }
    ui.separator();
    let last = v.shown().map(|o| o.layers.len()).unwrap_or(0);
    if ui.add_enabled(layer.number > 1, egui::Button::new(l(p, "手前へ", "Bring Forward"))).clicked() { out.push(Action::Edit(Change::MoveLayer { layer: id.clone(), by: 1 })); ui.close(); }
    if ui.add_enabled(layer.number < last, egui::Button::new(l(p, "奥へ", "Send Backward"))).clicked() { out.push(Action::Edit(Change::MoveLayer { layer: id.clone(), by: -1 })); ui.close(); }
    ui.separator();
    if ui.button(l(p, "レイヤーを消す…（Footage の映像は残る）", "Delete Layer… (the movie stays in Footage)")).clicked() { remove_layer(p, v, e, out, &id); ui.close(); }
}

/// The points being edited, over the preview's picture `at`: yellow lines and points, the chosen
/// one red (EditOverlay.swift). A press takes the nearest point, a drag moves it.
fn points(ui: &mut Ui, d: &Drawing, at: egui::Rect, room: egui::Rect, r: &egui::Response, e: &mut Edit, out: &mut Vec<Action>) {
    // no edit mode: the transform frame (Mac #379)
    if d.always && d.points.len() == 8 { return frame_points(ui, d, at, room, r, e, out); }
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    // points may lie outside the picture: the whole preview area takes the presses
    let painter = ui.painter().with_clip_rect(room);
    let yellow = Color32::from_rgb(255, 214, 10);
    let knob = |k: usize| d.knobs_from.map(|n| k >= n).unwrap_or(false);
    for run in &d.lines {
        painter.add(egui::Shape::line(run.iter().map(|q| on(*q)).collect(), egui::Stroke::new(1.0, yellow)));
    }
    for (k, q) in d.points.iter().enumerate() {
        let chosen = k == d.chosen && !d.always;
        let fill = if knob(k) { Color32::from_rgb(52, 204, 242) } else { yellow };
        let radius = if knob(k) { 3.0 } else if chosen { 6.0 } else { 4.0 };
        painter.circle(on(*q), radius, fill, egui::Stroke::new(1.0, Color32::BLACK));
        // the point the arrow keys move has a white ring (Akira 2026-12-03)
        if chosen { painter.circle_stroke(on(*q), radius + 3.0, egui::Stroke::new(2.0, Color32::WHITE)); }
    }
    let nearest = |from: egui::Pos2| d.points.iter().enumerate().map(|(k, q)| (k, on(*q).distance(from))).filter(|x| x.1 < 12.0)
        .min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    if pressed && r.hovered() {
        if let Some(k) = ui.input(|i| i.pointer.interact_pos()).and_then(nearest) {
            if ui.input(|i| i.modifiers.alt || i.modifiers.shift) && !knob(k) {
                // ⇧ or ⌥ on a point scales the whole layer (corners and mesh), its aspect kept, about
                // its middle; without them the point is taken (a pin / mesh point)
                let q = crate::zoom::fraction(at, on(d.points[k]));
                out.push(Action::ChoosePoint(k));
                out.push(Action::PressLayer(q.0, q.1, 0.0, true));
                e.gesturing = true;
            } else { e.point = Some(k); out.push(Action::ChoosePoint(k)); }
        }
    }
    if let Some(k) = e.point {
        let step = r.drag_delta();
        if r.dragged() && step != egui::Vec2::ZERO { out.push(Action::MovePoint(k, ((step.x / at.width()) as f64, (-step.y / at.height()) as f64))); }
        if !ui.input(|i| i.pointer.primary_down()) { e.point = None; }
    }
}

/// The rectangle dragged from empty space (Mac #379): every visible layer whose box it touches is picked (with
/// those picked before when it began with Shift / Ctrl), front first; drawn dashed with a light fill.
fn marquee(ui: &Ui, v: &View, at: egui::Rect, room: egui::Rect, e: &mut Edit, out: &mut Vec<Action>) {
    let Some(m) = e.marquee.clone() else { return };
    let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
    if !down { e.marquee = None; return; }
    let Some(pos) = pos else { return };
    let r = egui::Rect::from_two_pos(m.from, pos);
    let (a, b) = (crate::zoom::fraction(at, r.left_bottom()), crate::zoom::fraction(at, r.right_top()));
    let (x0, y0, x1, y1) = (a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32);
    let ids: Vec<String> = v.boxes.iter().filter(|(id, c)| {
        let q = quad_box(c);
        m.base.contains(id) || (q[0] <= x1 && q[2] >= x0 && q[1] <= y1 && q[3] >= y0)
    }).map(|(id, _)| id.clone()).collect();
    if ids != m.hits {
        e.marquee = Some(Marquee { hits: ids.clone(), ..m });
        apply_picks(e, ids, out);
    }
    let sel = ui.visuals().selection.bg_fill;
    let painter = ui.painter().with_clip_rect(room);
    painter.rect_filled(r, 0.0, sel.gamma_multiply(0.12));
    dashed_rect(&painter, r, sel);
}

/// A dashed frame in the selection colour, over a faint dark edge so it reads on any picture.
fn dashed_rect(painter: &egui::Painter, r: egui::Rect, ink: Color32) {
    let ring = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.add(egui::Shape::line(ring.clone(), egui::Stroke::new(3.0, Color32::from_black_alpha(90))));
    painter.extend(egui::Shape::dashed_line(&ring, egui::Stroke::new(1.0, ink), 4.0, 3.0));
}

/// The picked layers' boxes while several are picked (one layer has its frame instead).
/// The frame around the picked layers when several are (Mac #435): [left, bottom, right, top] as fractions, y up.
fn group_box(v: &View, e: &Edit) -> Option<[f32; 4]> {
    if !e.many_layers() { return None; }
    let b: Vec<[f32; 4]> = v.boxes.iter().filter(|(id, _)| e.layer_picks.picks.contains(id)).map(|(_, c)| quad_box(c)).collect();
    if b.len() < 2 { return None; }
    Some(b.iter().skip(1).fold(b[0], |u, q| [u[0].min(q[0]), u[1].min(q[1]), u[2].max(q[2]), u[3].max(q[3])]))
}

/// What a press at `o` on the group's frame `u` does (Mac #435): within 10 px of a corner it scales (the opposite
/// corner stays), just outside a corner (to 36 px) it turns about the middle, inside it moves; elsewhere nothing.
fn group_grab(u: [f32; 4], at: egui::Rect, o: egui::Pos2) -> Option<crate::editing::GroupGrab> {
    use crate::editing::GroupGrab;
    let corners = [(u[0], u[1]), (u[2], u[1]), (u[2], u[3]), (u[0], u[3])];
    let on = |c: (f32, f32)| egui::pos2(at.left() + c.0 * at.width(), at.bottom() - c.1 * at.height());
    let (k, d) = corners.iter().enumerate().map(|(k, c)| (k, on(*c).distance(o))).min_by(|a, b| a.1.total_cmp(&b.1))?;
    let frame = egui::Rect::from_two_pos(on(corners[0]), on(corners[2]));
    let f = |c: (f32, f32)| (c.0 as f64, c.1 as f64);
    if d < 10.0 { return Some(GroupGrab::Scale(f(corners[(k + 2) % 4]))); }
    if !frame.contains(o) && d < 36.0 { return Some(GroupGrab::Turn(f(((u[0] + u[2]) / 2.0, (u[1] + u[3]) / 2.0)))); }
    frame.contains(o).then_some(GroupGrab::Move)
}

fn picked_boxes(painter: &egui::Painter, v: &View, at: egui::Rect, e: &Edit, ink: Color32) {
    if !e.many_layers() { return; }
    // their frame, with a white square at each corner (Mac #435)
    if let Some(u) = group_box(v, e) {
        let r = egui::Rect::from_min_max(egui::pos2(at.left() + u[0] * at.width(), at.bottom() - u[3] * at.height()), egui::pos2(at.left() + u[2] * at.width(), at.bottom() - u[1] * at.height()));
        painter.rect_stroke(r, 0.0, egui::Stroke::new(3.0, Color32::from_black_alpha(90)), egui::StrokeKind::Middle);
        painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, ink), egui::StrokeKind::Middle);
        for c in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
            let sq = egui::Rect::from_center_size(c, egui::vec2(7.0, 7.0));
            painter.rect(sq, 0.0, Color32::WHITE, egui::Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Middle);
        }
    }
    for (id, c) in &v.boxes {
        if !e.layer_picks.picks.contains(id) { continue; }
        let b = quad_box(c);
        let r = egui::Rect::from_min_max(egui::pos2(at.left() + b[0] * at.width(), at.bottom() - b[3] * at.height()), egui::pos2(at.left() + b[2] * at.width(), at.bottom() - b[1] * at.height()));
        dashed_rect(painter, r, ink);
    }
}

/// The preview's own grid (Mac #379): a line every `percent` of the Screen's width, across and up from the
/// bottom-left corner, the middle lines a little stronger. Never on a Screen.
fn preview_grid(painter: &egui::Painter, at: egui::Rect, room: egui::Rect, percent: f32) {
    let step = (percent / 100.0).max(0.002) * at.width();
    if step < 4.0 { return; }
    let painter = painter.with_clip_rect(at.intersect(room));
    let thin = egui::Stroke::new(1.0, Color32::from_white_alpha(71));
    let mut x = at.left();
    while x <= at.right() + 0.5 { painter.line_segment([egui::pos2(x, at.top()), egui::pos2(x, at.bottom())], thin); x += step; }
    let mut y = at.bottom();
    while y >= at.top() - 0.5 { painter.line_segment([egui::pos2(at.left(), y), egui::pos2(at.right(), y)], thin); y -= step; }
    let mid = egui::Stroke::new(1.0, Color32::from_white_alpha(128));
    painter.line_segment([egui::pos2(at.center().x, at.top()), egui::pos2(at.center().x, at.bottom())], mid);
    painter.line_segment([egui::pos2(at.left(), at.center().y), egui::pos2(at.right(), at.center().y)], mid);
}

/// Rule-of-thirds lines and the safe areas (action 93 %, title 90 %) of the composition guides (Mac #383).
pub const THIRDS: [f64; 2] = [1.0 / 3.0, 2.0 / 3.0];
pub const SAFE: [f32; 2] = [0.93, 0.90];

/// The composition guides (Mac #383), in the selection colour over a dark line so they read on any picture. Preview only.
fn composition_guides(painter: &egui::Painter, at: egui::Rect, room: egui::Rect, p: &Prefs, t: &Theme) {
    if !(p.guide_centre || p.guide_thirds || p.guide_safe) { return; }
    let painter = painter.with_clip_rect(at.intersect(room));
    let under = egui::Stroke::new(3.0, Color32::from_black_alpha(90));
    let ink = egui::Stroke::new(1.0, t.select.gamma_multiply(0.9));
    let line = |a: egui::Pos2, b: egui::Pos2| { painter.line_segment([a, b], under); painter.line_segment([a, b], ink); };
    if p.guide_thirds {
        for f in THIRDS {
            let (x, y) = (at.left() + at.width() * f as f32, at.bottom() - at.height() * f as f32);
            line(egui::pos2(x, at.top()), egui::pos2(x, at.bottom()));
            line(egui::pos2(at.left(), y), egui::pos2(at.right(), y));
        }
    }
    if p.guide_safe {
        for s in SAFE {
            let r = egui::Rect::from_center_size(at.center(), at.size() * s);
            painter.rect_stroke(r, 0.0, under, egui::StrokeKind::Middle);
            // dashed: short runs along each side
            let c = [r.left_bottom(), r.right_bottom(), r.right_top(), r.left_top(), r.left_bottom()];
            for w in c.windows(2) {
                let (a, b) = (w[0], w[1]);
                let n = ((b - a).length() / 7.0).floor().max(1.0) as usize;
                for k in (0..n).step_by(2) {
                    let (s0, s1) = (k as f32 / n as f32, ((k + 1) as f32 / n as f32).min(1.0));
                    painter.line_segment([a + (b - a) * s0, a + (b - a) * s1], ink);
                }
            }
        }
    }
    if p.guide_centre {
        let c = at.center();
        line(egui::pos2(c.x - 12.0, c.y), egui::pos2(c.x + 12.0, c.y));
        line(egui::pos2(c.x, c.y - 12.0), egui::pos2(c.x, c.y + 12.0));
    }
}

/// The crop frame (C; Mac #391): white, eight square handles, a drag on one sets the crop (Shift keeps the shape, Alt from
/// the middle); the transform frame is not shown meanwhile. Else the pivot of the chosen layer (Mac #392): a small cross in
/// a ring, dragged to move it (the picture stays), double-clicked to put it back in the middle. True while one is held.
fn crop_and_pivot(ui: &mut Ui, v: &View, e: &mut Edit, at: egui::Rect, r: &egui::Response, out: &mut Vec<Action>) -> bool {
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    let painter = ui.painter().with_clip_rect(r.rect);
    let (origin, down, mods) = ui.input(|i| (i.pointer.press_origin(), i.pointer.primary_down(), i.modifiers));
    if !down { (e.crop_held, e.pivot_held) = (None, false); }
    let pos = r.interact_pointer_pos();
    if v.crop_on {
        let Some(f) = v.crop_frame else { return false };
        let pts = f.map(on);
        for k in 0..4 {
            let (a, b) = (pts[k], pts[(k + 1) % 4]);
            painter.line_segment([a, b], egui::Stroke::new(3.0, Color32::from_black_alpha(120)));
            painter.line_segment([a, b], egui::Stroke::new(1.0, Color32::WHITE));
        }
        for q in pts {
            let sq = egui::Rect::from_center_size(q, egui::vec2(7.0, 7.0));
            painter.rect_filled(sq, 0.0, Color32::WHITE);
            painter.rect_stroke(sq, 0.0, egui::Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Outside);
        }
        let near = |q: egui::Pos2| pts.iter().enumerate().map(|(k, p)| (k, p.distance(q))).filter(|x| x.1 < 8.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        if r.drag_started_by(egui::PointerButton::Primary) {
            if let Some(k) = origin.and_then(near) { e.crop_held = Some(k); out.push(Action::CropPress(k)); }
        }
        if e.crop_held.is_some() && r.dragged() {
            if let Some(q) = pos { let f = crate::zoom::fraction(at, q); out.push(Action::CropDrag(f.0, f.1, mods.shift, mods.alt)); }
        }
        if let Some(q) = r.hover_pos() { if near(q).is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); } }
        return e.crop_held.is_some() || origin.and_then(near).is_some();
    }
    let frame = v.editing.as_ref().is_some_and(|d| d.always) && !e.many_layers();
    let Some(pv) = v.pivot.filter(|_| frame) else { return false };
    let c = on(pv);
    painter.circle_stroke(c, 4.5, egui::Stroke::new(3.0, Color32::from_black_alpha(120)));
    painter.circle_stroke(c, 4.5, egui::Stroke::new(1.0, Color32::WHITE));
    for (a, b) in [(egui::vec2(-8.0, 0.0), egui::vec2(8.0, 0.0)), (egui::vec2(0.0, -8.0), egui::vec2(0.0, 8.0))] {
        painter.line_segment([c + a, c + b], egui::Stroke::new(1.0, Color32::WHITE));
    }
    let close = |q: egui::Pos2| q.distance(c) < 7.0;
    if r.double_clicked() && pos.is_some_and(close) { out.push(Action::PivotReset); return true; }
    if r.drag_started_by(egui::PointerButton::Primary) && origin.is_some_and(close) { e.pivot_held = true; }
    if e.pivot_held {
        if r.dragged() { if let Some(q) = pos { let f = crate::zoom::fraction(at, q); out.push(Action::PivotDrag(f.0, f.1)); } }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        return true;
    }
    if r.hover_pos().is_some_and(close) { ui.ctx().set_cursor_icon(egui::CursorIcon::Move); }
    false
}

/// The rulers' width along the top and left of the seen picture (Mac #382).
const RULER: f32 = 16.0;

/// Rulers (Ctrl+R) along the top and left of the seen picture, a tick every 5 % with a number every 10 % (in the unit:
/// % or px; Mac #393), and the guide lines of this Screen (Mac #382): a drag from the left ruler pulls a vertical guide,
/// from the top ruler a horizontal one; a guide is dragged to move it, back onto its ruler (or off the picture) to remove
/// it; a double click types its value. True while a guide takes the pointer (the layers are not pressed then).
fn rulers_and_guides(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, at: egui::Rect, room: egui::Rect, r: &egui::Response, px: (f64, f64), busy: bool) -> bool {
    use crate::guides;
    let Some(o) = v.shown() else { return false };
    if !p.rulers || at.width() < 1.0 || at.height() < 1.0 { (e.guide_drag, e.guide_typing) = (None, None); return false; }
    let seen = at.intersect(room);
    if seen.width() < RULER * 2.0 || seen.height() < RULER * 2.0 { return false; }
    let mut g = p.guides.get(&o.id).cloned().unwrap_or_default();
    let before = g.clone();
    let top = egui::Rect::from_min_max(egui::pos2(seen.left() + RULER, seen.top()), egui::pos2(seen.right(), seen.top() + RULER));
    let left = egui::Rect::from_min_max(egui::pos2(seen.left(), seen.top() + RULER), egui::pos2(seen.left() + RULER, seen.bottom()));
    let fx = |x: f32| ((x - at.left()) / at.width()) as f64;
    let fy = |y: f32| ((at.bottom() - y) / at.height()) as f64;
    let tol = (4.0 / at.width() as f64, 4.0 / at.height() as f64);
    let aspect = (at.width() / at.height()) as f64;
    let mut took = false;
    // a drag begun on a ruler pulls a new line; begun on a line moves it
    if r.drag_started_by(egui::PointerButton::Primary) && !v.hand && !busy {
        if let Some(from) = ui.input(|i| i.pointer.press_origin()) {
            if left.contains(from) { e.guide_drag = Some((true, g.add(true, fx(from.x)))); }
            else if top.contains(from) { e.guide_drag = Some((false, g.add(false, fy(from.y)))); }
            else if seen.contains(from) { e.guide_drag = g.hit(fx(from.x), fy(from.y), tol, aspect); }
        }
    }
    // a double click on a line: type its value
    if r.double_clicked() && !v.hand && !busy {
        if let Some((vert, k)) = r.interact_pointer_pos().and_then(|q| g.hit(fx(q.x), fy(q.y), tol, aspect)) {
            let now = if vert { g.v[k] } else { g.h[k] };
            e.guide_typing = Some((vert, k, guides::text(guides::value(now, p.unit, !vert, px), p.unit)));
            took = true;
        }
    }
    // presses on the rulers belong to them
    if ui.input(|i| i.pointer.press_origin()).is_some_and(|q| top.contains(q) || left.contains(q) || seen.contains(q) && (q.x < seen.left() + RULER || q.y < seen.top() + RULER)) { took = true; }
    if let Some((vert, k)) = e.guide_drag {
        took = true;
        ui.ctx().set_cursor_icon(if vert { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
        if let Some(q) = ui.input(|i| i.pointer.latest_pos()) {
            g.set(vert, k, if vert { fx(q.x) } else { fy(q.y) });
            if !ui.input(|i| i.pointer.primary_down()) {
                // let go on its ruler or off the picture: the line is removed
                if (if vert { left.contains(q) } else { top.contains(q) }) || !seen.contains(q) { g.remove(vert, k); }
                e.guide_drag = None;
            }
        }
    } else if !v.hand && r.hover_pos().is_some_and(|q| !top.contains(q) && !left.contains(q) && g.hit(fx(q.x), fy(q.y), tol, aspect).is_some()) {
        let vert = r.hover_pos().and_then(|q| g.hit(fx(q.x), fy(q.y), tol, aspect)).is_some_and(|h| h.0);
        ui.ctx().set_cursor_icon(if vert { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
    }
    // the typed value
    let mut typed_done = false;
    if let Some((vert, k, text)) = e.guide_typing.as_mut() {
        let (vert, k) = (*vert, *k);
        let place = if vert { g.v.get(k).map(|x| egui::pos2(at.left() + at.width() * *x as f32 + 6.0, seen.top() + RULER + 6.0)) }
                    else { g.h.get(k).map(|y| egui::pos2(seen.left() + RULER + 6.0, at.bottom() - at.height() * *y as f32 + 6.0)) };
        match place {
            None => typed_done = true,
            Some(place) => {
                let unit = p.unit;
                egui::Area::new(ui.id().with("guide-value")).fixed_pos(place).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let field = ui.add(egui::TextEdit::singleline(text).desired_width(64.0));
                            if !field.has_focus() && !field.lost_focus() { field.request_focus(); }
                            ui.label(guides::symbol(unit));
                            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if enter || ui.button("OK").clicked() {
                                if let Some(x) = guides::fraction(text, unit, !vert, px) { g.set(vert, k, x); }
                                typed_done = true;
                            } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) { typed_done = true; }
                        });
                    });
                });
            }
        }
    }
    if typed_done { e.guide_typing = None; }
    if g != before {
        if g.is_empty() { p.guides.remove(&o.id); } else { p.guides.insert(o.id.clone(), g.clone()); }
    }
    // the lines, then the rulers over them
    let painter = ui.painter().with_clip_rect(seen);
    let under = egui::Stroke::new(3.0, Color32::from_black_alpha(90));
    let ink = egui::Stroke::new(1.0, t.select);
    for x in &g.v { let x = at.left() + at.width() * *x as f32; for s in [under, ink] { painter.line_segment([egui::pos2(x, seen.top()), egui::pos2(x, seen.bottom())], s); } }
    for y in &g.h { let y = at.bottom() - at.height() * *y as f32; for s in [under, ink] { painter.line_segment([egui::pos2(seen.left(), y), egui::pos2(seen.right(), y)], s); } }
    painter.rect_filled(egui::Rect::from_min_max(seen.min, egui::pos2(seen.right(), seen.top() + RULER)), 0.0, Color32::from_black_alpha(180));
    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(seen.left(), seen.top() + RULER), egui::pos2(seen.left() + RULER, seen.bottom())), 0.0, Color32::from_black_alpha(180));
    let tick = egui::Stroke::new(1.0, Color32::from_white_alpha(150));
    let font = egui::FontId::proportional(8.0);
    for k in 0..=20 {
        let f = k as f32 / 20.0;
        let long = k % 2 == 0;
        let len = if long { RULER * 0.55 } else { RULER * 0.3 };
        let x = at.left() + at.width() * f;
        if x >= top.left() && x <= top.right() {
            painter.line_segment([egui::pos2(x, seen.top()), egui::pos2(x, seen.top() + len)], tick);
            if long && k > 0 && k < 20 {
                painter.text(egui::pos2(x + 2.0, seen.top() + 1.0), egui::Align2::LEFT_TOP, guides::text(guides::value(f as f64, p.unit, false, px), p.unit), font.clone(), Color32::from_white_alpha(220));
            }
        }
        let y = at.bottom() - at.height() * f;
        if y >= left.top() && y <= left.bottom() {
            painter.line_segment([egui::pos2(seen.left(), y), egui::pos2(seen.left() + len, y)], tick);
            if long && k > 0 && k < 20 {
                painter.text(egui::pos2(seen.left() + 1.0, y - 1.0), egui::Align2::LEFT_BOTTOM, guides::text(guides::value(f as f64, p.unit, true, px), p.unit), font.clone(), Color32::from_white_alpha(220));
            }
        }
    }
    took
}

/// The smart guides: a thin magenta line where a drag has snapped to another layer or the Screen.
fn guides(painter: &egui::Painter, v: &View, at: egui::Rect) {
    let ink = egui::Stroke::new(1.0, Color32::from_rgb(255, 26, 191));
    for g in &v.guides.0 { let x = at.left() + g * at.width(); painter.line_segment([egui::pos2(x, at.top()), egui::pos2(x, at.bottom())], ink); }
    for g in &v.guides.1 { let y = at.bottom() - g * at.height(); painter.line_segment([egui::pos2(at.left(), y), egui::pos2(at.right(), y)], ink); }
}

/// The transform frame (Mac #379, Illustrator's selection look): a thin line in the selection colour over a
/// faint dark edge, white squares at the corners and the edge middles, a small cross at the middle. A corner
/// scales about the opposite corner with the proportions kept (Alt: about the middle; Ctrl: that corner
/// alone); an edge handle stretches its side (Shift: proportions kept; Ctrl: the edge's two corners).
fn frame_points(ui: &mut Ui, d: &Drawing, at: egui::Rect, room: egui::Rect, r: &egui::Response, e: &mut Edit, out: &mut Vec<Action>) {
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    let c: Vec<egui::Pos2> = d.points.iter().take(4).map(|q| on(*q)).collect();
    if c.len() < 4 { return; }
    let painter = ui.painter().with_clip_rect(room);
    let sel = ui.visuals().selection.bg_fill;
    painter.add(egui::Shape::closed_line(c.clone(), egui::Stroke::new(3.0, Color32::from_black_alpha(90))));
    painter.add(egui::Shape::closed_line(c.clone(), egui::Stroke::new(1.0, sel)));
    for q in &d.points {
        let sq = egui::Rect::from_center_size(on(*q), egui::vec2(7.0, 7.0));
        painter.rect_filled(sq, 0.0, Color32::WHITE);
        painter.rect_stroke(sq, 0.0, egui::Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Inside);
    }
    let m = egui::pos2((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
    for (w, ink) in [(3.0, Color32::from_black_alpha(90)), (1.0, Color32::WHITE)] {
        painter.line_segment([m - egui::vec2(5.0, 0.0), m + egui::vec2(5.0, 0.0)], egui::Stroke::new(w, ink));
        painter.line_segment([m - egui::vec2(0.0, 5.0), m + egui::vec2(0.0, 5.0)], egui::Stroke::new(w, ink));
    }
    if !(ui.input(|i| i.pointer.primary_pressed()) && r.hovered() && !e.gesturing) { return; }
    let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else { return };
    let Some(k) = d.points.iter().enumerate().map(|(k, q)| (k, on(*q).distance(pos))).filter(|x| x.1 < 9.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0) else { return };
    use crate::editing::FrameGrab;
    let m = ui.input(|i| i.modifiers);
    let grab = if m.ctrl { FrameGrab::Pin } else if m.alt { FrameGrab::Centre } else if k >= 4 && !m.shift { FrameGrab::Edge } else { FrameGrab::Fit };
    let q = crate::zoom::fraction(at, pos);
    out.push(Action::PressFrame(k, grab, q.0, q.1, ((6.0 / at.width().max(1.0)) as f64, (6.0 / at.height().max(1.0)) as f64)));
    e.gesturing = true;
}

/// The cursor over the preview while a layer can be dragged, like Illustrator's: a diagonal
/// resize arrow over a corner point, the move cross inside the layer, a turn mark just outside a
/// corner (egui has no curved arrow, so a crosshair stands for it).
fn cursor_over(ui: &Ui, d: &Drawing, at: egui::Rect, r: &egui::Response) {
    let Some(pos) = r.hover_pos() else { return };
    let on = |q: (f32, f32)| egui::pos2(at.left() + q.0 * at.width(), at.bottom() - q.1 * at.height());
    let corners: Vec<egui::Pos2> = d.points.iter().take(4).map(|q| on(*q)).collect();
    if corners.len() < 4 { return; }
    // the frame: Ctrl pins (a cross); an edge handle stretches across its edge
    if d.always && d.points.len() == 8 {
        let near = |p: &egui::Pos2| p.distance(pos) < 9.0;
        if ui.input(|i| i.modifiers.ctrl) && d.points.iter().any(|q| near(&on(*q))) { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); return; }
        if let Some(k) = (4..8).find(|k| near(&on(d.points[*k]))) {
            let (a, b) = (corners[k - 4], corners[(k - 3) % 4]);
            ui.ctx().set_cursor_icon(if (b.x - a.x).abs() >= (b.y - a.y).abs() { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal });
            return;
        }
    }
    let mid = corners.iter().fold(egui::Vec2::ZERO, |s, c| s + c.to_vec2()) / 4.0;
    if let Some(c) = corners.iter().find(|c| c.distance(pos) < 12.0) {
        let v = *c - mid.to_pos2();
        ui.ctx().set_cursor_icon(if v.x * v.y >= 0.0 { egui::CursorIcon::ResizeNwSe } else { egui::CursorIcon::ResizeNeSw });
        return;
    }
    // inside: the corners taken round their middle
    let mut ring = corners.clone();
    ring.sort_by(|a, b| (a.y - mid.y).atan2(a.x - mid.x).total_cmp(&(b.y - mid.y).atan2(b.x - mid.x)));
    let inside = (0..4).all(|i| { let (a, b) = (ring[i], ring[(i + 1) % 4]); (b.x - a.x) * (pos.y - a.y) - (b.y - a.y) * (pos.x - a.x) >= 0.0 })
        || (0..4).all(|i| { let (a, b) = (ring[i], ring[(i + 1) % 4]); (b.x - a.x) * (pos.y - a.y) - (b.y - a.y) * (pos.x - a.x) <= 0.0 });
    if inside { ui.ctx().set_cursor_icon(egui::CursorIcon::Move); }
    else if corners.iter().any(|c| c.distance(pos) < 40.0) { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair); }
}

/// While a drag is on the cursor keeps the look it began with: moving, or turning.
fn gesture_cursor(d: &Drawing, at: egui::Rect, r: &egui::Response) -> egui::CursorIcon {
    let _ = (d, at, r);
    egui::CursorIcon::Move
}

/// A header band (A) or bar (B). `open`: draws the fold triangle; returns the press.
fn header_bar(ui: &mut Ui, t: &Theme, open: Option<bool>, title: &str) -> egui::Response { header_bar_tagged(ui, t, open, title, None) }

/// A header bar with, while another seat is edited, its "Seat B" tag after the title (Mac #188).
fn header_bar_tagged(ui: &mut Ui, t: &Theme, open: Option<bool>, title: &str, seat: Option<&str>) -> egui::Response {
    let height = t.body + 10.0;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::click());
    let radius = t.radius as f32;
    ui.painter().rect_filled(rect, radius, if r.hovered() && open.is_some() { t.hover } else { t.header });
    let mut x = rect.left() + 8.0;
    if let Some(open) = open {
        let glyph = if open { I_CARET_DOWN } else { I_CARET_RIGHT };
        ui.painter().text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, glyph,
            egui::FontId::new(t.body - 1.0, egui::FontFamily::Name(ICONS.into())), t.weak);
        x += t.body + 4.0;
    }
    let words = ui.painter().with_clip_rect(rect).text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(t.body), t.text);
    if let Some(seat) = seat {
        let painter = ui.painter().with_clip_rect(rect);
        let tag = painter.layout_no_wrap(format!("Seat {seat}"), egui::FontId::proportional(t.body - 2.0), t.seat_edit_text);
        let pill = egui::Rect::from_min_size(egui::pos2(words.right() + 8.0, rect.center().y - tag.size().y / 2.0 - 1.0), tag.size() + egui::vec2(12.0, 2.0));
        painter.rect_filled(pill, 4.0, t.seat_edit);
        painter.galley(pill.min + egui::vec2(6.0, 1.0), tag, t.seat_edit_text);
    }
    r
}

/// The small orange "Seat B" tag while another seat is being edited (Mac #188).
fn seat_tag(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme) {
    let Some((_, name)) = &v.view_seat else { return };
    egui::Frame::new().fill(t.seat_edit).corner_radius(4).inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| ui.add(egui::Label::new(RichText::new(format!("Seat {name}")).small().strong().color(t.seat_edit_text)).selectable(false)))
        .response.on_hover_text(l(p, "いま編集している Seat", "The seat being edited"));
}

/// The top row's badge (Mac #188): "Editing: Seat B" in orange while another seat is edited, else a grey
/// "This PC: Seat A". Nothing while the show has one seat.
/// A word that is a button and looks it (Mac #381, Akira 2026-12-07): filled, edged, lighter under the pointer and
/// pressed in while held. `glyph`: an icon before the word.
fn chip(ui: &mut Ui, glyph: Option<&str>, words: &str, fill: Color32, ink: Color32) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let word = ui.painter().layout_no_wrap(words.to_string(), font.clone(), ink);
    let icon_g = glyph.map(|g| ui.painter().layout_no_wrap(g.to_string(), egui::FontId::new(font.size, egui::FontFamily::Name(ICONS.into())), ink));
    let gap = if icon_g.is_some() { 5.0 } else { 0.0 };
    let inner = egui::vec2(icon_g.as_ref().map(|g| g.size().x).unwrap_or(0.0) + gap + word.size().x, word.size().y);
    let (rect, r) = ui.allocate_exact_size(inner + egui::vec2(18.0, 8.0), egui::Sense::click());
    let held = r.is_pointer_button_down_on();
    let paint = if held { fill.lerp_to_gamma(Color32::BLACK, 0.18) } else if r.hovered() { fill.lerp_to_gamma(Color32::WHITE, 0.18) } else { fill };
    let edge = fill.lerp_to_gamma(if ui.visuals().dark_mode { Color32::WHITE } else { Color32::BLACK }, 0.35);
    let painter = ui.painter();
    painter.rect(rect, 5.0, paint, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let mut at = rect.center() - inner / 2.0 + if held { egui::vec2(0.0, 1.0) } else { egui::Vec2::ZERO };
    if let Some(g) = icon_g {
        let w = g.size().x;
        painter.galley(egui::pos2(at.x, rect.center().y - g.size().y / 2.0 + if held { 1.0 } else { 0.0 }), g, ink);
        at.x += w + gap;
    }
    painter.galley(at, word, ink);
    r
}

fn edit_seat_badge(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, out: &mut Vec<Action>) {
    if v.seat_rows.len() < 2 { return; }
    let own = v.seats.get(v.seat_index).cloned().unwrap_or_default();
    let (words, fill, ink, tip) = match &v.view_seat {
        Some((_, seat)) => (format!("{I_PENCIL} {}{seat}", l(p, "編集中: Seat ", "Editing: Seat ")), t.seat_edit, t.seat_edit_text,
            l(p, "いま編集している Seat。再生とプロジェクターはこの PC の Seat のまま", "The seat being edited. Playback and the projectors stay on this PC's seat")),
        None => (format!("{}{own}", l(p, "この PC: Seat ", "This PC: Seat ")), t.button, t.text, l(p, "この PC が再生している Seat", "The seat this PC plays")),
    };
    // a button: it opens the Seat Map, where seats are switched (Mac #381)
    let tip = format!("{tip}\n{}", l(p, "押すと Seat Map を開く", "Click to open the Seat Map"));
    if chip(ui, None, &words, fill, ink).on_hover_text(tip).clicked() { out.push(Action::SeatMap); }
}

/// The band under the top row while another seat is edited, with the way back (Mac #188).
fn seat_band(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let Some((_, seat)) = &v.view_seat else { return };
    let own = v.seats.get(v.seat_index).cloned().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            seat_back(ui, v, p, t, e, out);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(RichText::new(I_PENCIL).color(t.seat_edit_text));
                ui.label(RichText::new(if p.japanese { format!("Seat {seat} を編集中") } else { format!("Editing Seat {seat}") }).strong().color(t.seat_edit_text));
                let rest = if p.japanese { format!("再生とプロジェクターは、この PC の Seat {own} のまま") } else { format!("Playback and projectors stay on this PC's Seat {own}") };
                ui.add(egui::Label::new(RichText::new(rest).small().color(t.seat_edit_text)).truncate());
            });
        });
    });
}

/// "?" at the right end of a heading while the pointer is over it (ControlView.swift `HelpButton`
/// :1164): opens that part of the manual. `heading`: the heading's area; `at`: where the mark goes.
pub(crate) fn help_mark(ui: &mut Ui, t: &Theme, heading: egui::Rect, at: egui::Rect, url: &'static str, out: &mut Vec<Action>) -> bool {
    if !ui.rect_contains_pointer(heading) { return false; }
    let r = ui.interact(at.expand(3.0), ui.scope_id().with(("help", url)), egui::Sense::click()).on_hover_text("使い方のページのこの部分を開く / Open this part of the guide");
    ui.painter().text(at.center(), egui::Align2::CENTER_CENTER, "\u{e3e8}", egui::FontId::new(t.body + 1.0, egui::FontFamily::Name(ICONS.into())), if r.hovered() { t.select } else { t.weak });
    if r.clicked() { out.push(Action::OpenUrl(url)); }
    r.clicked()
}

/// A titled section; a press on its bar folds it.
fn section(ui: &mut Ui, t: &Theme, e: &mut Edit, key: &'static str, title: &str, body: impl FnOnce(&mut Ui, &mut Edit)) {
    section_tagged(ui, t, e, key, title, None, body)
}

/// A section whose bar carries the "Seat B" tag while another seat is edited (Mac #188).
fn section_tagged(ui: &mut Ui, t: &Theme, e: &mut Edit, key: &'static str, title: &str, seat: Option<&str>, body: impl FnOnce(&mut Ui, &mut Edit)) {
    let open = !e.folded.contains(key);
    let bar = header_bar_tagged(ui, t, Some(open), title, seat);
    let mut asked = false;
    if let Some(url) = crate::guide::manual_part(key) {
        let at = egui::Rect::from_center_size(egui::pos2(bar.rect.right() - 12.0, bar.rect.center().y), egui::vec2(14.0, 14.0));
        let mut out = std::mem::take(&mut e.help_asked);
        asked = help_mark(ui, t, bar.rect, at, url, &mut out);
        e.help_asked = out;
        bar.context_menu(|ui| { if ui.button("使い方を開く / Open the guide").clicked() { e.help_asked.push(Action::OpenUrl(url)); ui.close(); } });
    }
    if bar.clicked() && FOLD && !asked {
        if open { e.folded.insert(key); } else { e.folded.remove(key); }
    }
    if open {
        egui::Frame::new().inner_margin(egui::Margin { left: 6, right: 4, top: 2, bottom: 4 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui, e);
        });
    }
}


/// A show / hide button for a column, lit while it is shown.
fn panel_toggle(ui: &mut Ui, hidden: &mut bool, glyph: RichText, tip: &str) {
    if ui.selectable_label(!*hidden, glyph).on_hover_text(tip).clicked() { *hidden = !*hidden; }
}

/// Sync ▸ Sync Settings… (Mac SyncSettings.swift): the one place Sync / No-Sync is changed, with a confirmation;
/// it takes effect at once (no reopening, Akira 2026-12-06). Opened from the menu bar or Setup.
/// The words for this PC's sync state (as the Mac's Sync Settings): on for this run, or why not.
/// Sync says how many other machines are seen now, so "connected" is never shown alone (Akira 2026-12-07).
fn sync_state(v: &View, p: &Prefs, has_pass: bool) -> String {
    if v.sync_live {
        if v.others_seen == 0 { l(p, "Sync（ほかの機器はまだ見えていない。同じ合言葉の機器を待っている）", "Sync (no other device seen yet; waiting for devices with the same passphrase)").into() }
        else if p.japanese { format!("Sync（ほかの機器 {} 台とつながっている）", v.others_seen) }
        else { format!("Sync (connected to {} other device{})", v.others_seen, if v.others_seen == 1 { "" } else { "s" }) }
    }
    else if p.sync && !has_pass { l(p, "No-Sync（Sync を選んでいますが、合言葉がないので何も出していません）", "No-Sync (Sync is chosen, but there is no passphrase, so nothing goes on the network)").into() }
    else { l(p, "No-Sync（この PC だけで再生。ネットワークに何も出さない）", "No-Sync (plays on this PC only; nothing goes on the network)").into() }
}

/// What Sync puts on the network, so its risk can be judged (Akira 2026-12-07: "ネットワーク利用のリスクに関してわかるように").
fn sync_network_note(p: &Prefs) -> &'static str {
    l(p, "Sync の間は、同じネットワークの機器に向けて合図を出し続けます（UDP のブロードキャストと、機器を見つける mDNS のマルチキャスト。ポート 47800〜47802 と 5353）。合図は合言葉で暗号化され、合言葉の違う機器には読めません。学校や会社のネットワークでは止められていることがあります。",
        "While in Sync, this PC keeps sending signals to the machines on the same network (UDP broadcast, and mDNS multicast to find devices; ports 47800–47802 and 5353). They are encrypted with the passphrase and cannot be read without it. School or company networks may block them.")
}

/// The passphrase part of the Sync window: 0 = the buttons, 1 = confirm a new room, 2 = enter one, 3 = show one.
#[derive(Clone, Default)]
struct PassUi { mode: u8, text: String, shown: String, bad: bool }

fn passphrase_part(ui: &mut Ui, p: &Prefs, has_pass: bool, out: &mut Vec<Action>) {
    let id = egui::Id::new("sync_pass");
    let mut s: PassUi = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    ui.label(RichText::new(l(p, "合言葉", "Passphrase")).strong());
    if has_pass { ui.colored_label(egui::Color32::from_rgb(40, 160, 70), l(p, "設定済み（この PC に、Windows の保護をかけて保存）", "Set (kept on this PC, protected by Windows)")); }
    else { ui.colored_label(egui::Color32::from_rgb(230, 150, 40), l(p, "未設定。Sync には合言葉が要ります", "Not set. Sync needs a passphrase")); }
    let new_room = |s: &mut PassUi, out: &mut Vec<Action>| {
        let pass = crate::passphrase::generate();
        out.push(Action::SavePassphrase(pass.clone()));
        *s = PassUi { mode: 3, shown: pass, ..Default::default() };
    };
    match s.mode {
        1 => {
            ui.colored_label(egui::Color32::from_rgb(230, 150, 40), l(p, "新しい部屋を作りますか？ 今の合言葉は消えます。同じ部屋だったほかの機器とは、新しい合言葉を入れるまでつながりません。",
                "Create a new room? The current passphrase is replaced. Other machines of the old room do not connect until they get the new passphrase."));
            ui.horizontal(|ui| {
                if ui.button(l(p, "作る", "Create")).clicked() { new_room(&mut s, out); }
                if ui.button(l(p, "やめる", "Cancel")).clicked() { s = PassUi::default(); }
            });
        }
        2 => {
            ui.label(l(p, "10 文字（例 K7QM-4XNP-R2）。大文字小文字とハイフンは気にしません。", "10 characters (like K7QM-4XNP-R2). Case and hyphens do not matter."));
            ui.add(egui::TextEdit::singleline(&mut s.text).hint_text("XXXX-XXXX-XX").font(egui::TextStyle::Monospace).desired_width(220.0));
            if s.bad { ui.colored_label(egui::Color32::from_rgb(220, 60, 60), l(p, "合言葉が正しくありません。英数字 10 文字で入れてください。", "That passphrase is not valid. Enter 10 letters or digits.")); }
            ui.horizontal(|ui| {
                if ui.button(l(p, "保存", "Save")).clicked() {
                    if crate::passphrase::is_valid(&s.text) { out.push(Action::SavePassphrase(s.text.clone())); s = PassUi::default(); } else { s.bad = true; }
                }
                if ui.button(l(p, "やめる", "Cancel")).clicked() { s = PassUi::default(); }
            });
        }
        3 => {
            ui.label(RichText::new(&s.shown).monospace().size(24.0).strong());
            ui.label(l(p, "同じ部屋に入れる機器の Sync 設定に、この合言葉を入れます。入れたらすぐ効きます。", "Enter it in Sync Settings on the machines that join this room. It takes effect at once."));
            ui.horizontal(|ui| {
                if ui.button(l(p, "コピーして閉じる", "Copy and close")).clicked() { ui.ctx().copy_text(s.shown.clone()); s = PassUi::default(); }
                if ui.button(l(p, "閉じる", "Close")).clicked() { s = PassUi::default(); }
            });
        }
        _ => {
            ui.horizontal(|ui| {
                if ui.button(l(p, "新しい部屋を作る…", "Create a room…")).clicked() { if has_pass { s.mode = 1; } else { new_room(&mut s, out); } }
                if ui.button(l(p, "合言葉を入れる…", "Enter a passphrase…")).clicked() { s = PassUi { mode: 2, ..Default::default() }; }
                if ui.add_enabled(has_pass, egui::Button::new(l(p, "合言葉を見る…", "Show passphrase…"))).clicked() {
                    if let Some(k) = crate::passphrase::load() { s = PassUi { mode: 3, shown: crate::passphrase::display(&k), ..Default::default() }; }
                }
            });
        }
    }
    ui.add(egui::Label::new(RichText::new(l(p, "同じ部屋の全台に、同じ合言葉を入れる（1 台で「新しい部屋を作る」→ 出た合言葉をほかの機器に入れる）。合言葉が違う機器とは、同じネットワークでもつながらず、何も聞こえない。合言葉は保存するとすぐ効く（開き直さなくてよい）。",
        "Every machine in one room needs the same passphrase (create a room on one machine, then enter the passphrase on the others). Machines with another passphrase do not connect and hear nothing, even on the same network. A passphrase takes effect as soon as it is saved (no reopening).")).small().color(weak(ui))).wrap());
    ui.data_mut(|d| d.insert_temp(id, s));
}

fn sync_window(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>) {
    let id = egui::Id::new("sync_win");
    if let Some((true, mut pick, mut armed)) = ui.data(|d| d.get_temp::<(bool, bool, bool)>(id)) {
        let (mut open, mut close) = (true, false);
        egui::Window::new(l(p, "Sync 設定", "Sync Settings")).id(egui::Id::new("sync_win_w")).collapsible(false).resizable(false).default_width(460.0).max_width(460.0).open(&mut open).show(ui.ctx(), |ui| {
            close = sync_body(ui, v, p, out, &mut pick, &mut armed);
        });
        ui.data_mut(|d| if open && !close { d.insert_temp(id, (true, pick, armed)) } else { d.insert_temp(id, (false, pick, false)) });
    }
}

/// What Sync Settings holds: the state now, the switch, and the room's passphrase. Shown in its own window
/// (Sync ▸ Sync Settings…) and as the Sync pane of Settings (Mac #398). `pick`/`armed`: the switch and whether
/// the change waits for its second press. True: the change was made.
pub fn sync_body(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>, pick: &mut bool, armed: &mut bool) -> bool {
    let mut close = false;
    let has_pass = crate::passphrase::exists();
    ui.label(RichText::new(l(p, "今の状態", "Current state")).strong());
    ui.colored_label(if v.sync_live && v.others_seen > 0 { egui::Color32::from_rgb(40, 160, 70) } else { weak(ui) }, sync_state(v, p, has_pass));
    if v.sync_live { ui.add(egui::Label::new(RichText::new(sync_network_note(p)).small().color(weak(ui))).wrap()); }
    ui.separator();
    ui.label(RichText::new(l(p, "変える", "Change")).strong());
    ui.horizontal(|ui| {
        // A slide switch: No-Sync on the left, Sync on the right (click or drag); the chosen side is a solid blue track.
        let accent = egui::Color32::from_rgb(0, 95, 215);
        ui.label(if *pick { RichText::new("No-Sync").color(weak(ui)) } else { RichText::new("No-Sync").strong() });
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(68.0, 34.0), egui::Sense::click_and_drag());
        if resp.clicked() { *pick = !*pick; *armed = false; }
        else if resp.dragged() {
            let x = resp.interact_pointer_pos().map(|q| q.x).unwrap_or(rect.center().x);
            let want = x > rect.center().x;
            if want != *pick { *pick = want; *armed = false; }
        }
        ui.painter().rect_filled(rect, 17.0, if *pick { accent } else { egui::Color32::from_gray(110) });
        let cx = if *pick { rect.right() - 17.0 } else { rect.left() + 17.0 };
        ui.painter().circle_filled(egui::pos2(cx, rect.center().y), 14.0, egui::Color32::WHITE);
        ui.label(if *pick { RichText::new("Sync").strong() } else { RichText::new("Sync").color(weak(ui)) });
    });
    ui.add(egui::Label::new(RichText::new(l(p, "No-Sync: 何も送らず、何も聞かない。共有ネットワーク（大学など）ではこちら。\nSync: 展示の閉じたネットワークで、つなぐ全台に。",
        "No-Sync: sends and hears nothing; use on shared networks (university).\nSync: on a closed exhibition network, on every machine that takes part.")).small().color(weak(ui))).wrap());
    ui.add_space(4.0);
    if *pick == v.sync_live {
        ui.add_enabled(false, egui::Button::new(l(p, "変更する…", "Change…")));
    } else if !*armed {
        if ui.button(l(p, "変更する…", "Change…")).clicked() { *armed = true; }
    } else {
        ui.colored_label(egui::Color32::from_rgb(230, 150, 40), if *pick {
            l(p, "Sync に変えます。この PC は同じネットワークの機器と自動でつながり、マスターの命令・素材・設定を受け付けます。共有ネットワークでは No-Sync のままに。",
                "Switch to Sync? This PC will connect to machines on the same network by itself and accept the master's commands, footage and settings. On shared networks stay on No-Sync.")
        } else {
            l(p, "No-Sync に変えます。この PC はほかの機器とのつながりを切り、この PC だけで再生します。", "Switch to No-Sync? This PC drops its connection to other devices and plays alone.")
        });
        ui.horizontal(|ui| {
            if ui.button(if *pick { l(p, "Sync にする", "Switch to Sync") } else { l(p, "No-Sync にする", "Switch to No-Sync") }).clicked() {
                out.push(Action::SetSync(*pick)); close = true;
            }
            if ui.button(l(p, "やめる", "Cancel")).clicked() { *armed = false; }
        });
    }
    ui.separator();
    passphrase_part(ui, p, has_pass, out);
    close
}

/// Opens the Sync Settings window. The switch starts where Sync is now (a launch with --sync on is Sync even when the kept choice is No-Sync;
/// NAKA-MOUSE 2026-12-07 showed "Sync" above a switch on No-Sync).
fn open_sync_window(ui: &Ui, v: &View) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new("sync_win"), (true, v.sync_live, false)));
}

/// Carries out an item chosen in the menu bar (menu.rs), with the same confirmations as the buttons.
fn run_menu(ui: &mut Ui, c: crate::menu::Cmd, first: bool, v: &View, p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    use crate::menu::Cmd;
    match c {
        Cmd::Act(a) => out.push(a),
        Cmd::NewShow => if !v.busy { crate::settings::ask(p, e, out, crate::settings::new_show(p)) },
        Cmd::ClearShow => if !v.busy { crate::settings::ask(p, e, out, crate::settings::clear_show(p)) },
        // these change the window itself: once
        Cmd::SyncWindow => if first { open_sync_window(ui, v) },
        Cmd::ToggleLeft => if first { p.hide_left = !p.hide_left },
        Cmd::ToggleRight => if first { p.hide_right = !p.hide_right },
        Cmd::ToggleStatus => if first { p.hide_status = !p.hide_status },
        Cmd::SelectScreen(id) => if v.shown().map(|o| &o.id) != Some(&id) { e.deselect(); out.push(Action::SelectScreen(id)); },
        Cmd::Gather(d, words) => {
            for o in v.outputs.iter().filter(|o| o.display as u64 != d) { out.push(Action::Edit(Change::ScreenDisplay { screen: o.id.clone(), display: d })); }
            out.push(Action::Notify(words));
        }
        Cmd::Workspace(w) => if first { workspace_cmd(p, e, out, w) },
        Cmd::Nothing => {}
    }
}


fn top_row(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        // New Show, Open / Save / Collect, Clear Properties at the far left (Akira 2026-12-03; Mac #222).
            new_show_button(ui, v, p, e, out);
            if ui.add_enabled(!v.busy, egui::Button::new(icon(I_OPEN, 16.0))).on_hover_text(l(p, "ショーを開く（Ctrl+O）", "Open Show (Ctrl+O)")).clicked() { out.push(Action::OpenShow); }
            recent_menu(ui, v, p, out);
            if ui.add_enabled(!v.busy, egui::Button::new(icon(I_SAVE, 16.0))).on_hover_text(l(p, "ショーとして保存（Ctrl+S）。変えた所は、開いているファイルにも自動で書き込まれる", "Save Show As (Ctrl+S). Changes are also written to the open file by themselves")).clicked() { out.push(Action::SaveAs); }
            if ui.add_enabled(!v.busy, egui::Button::new(icon(I_PACKAGE, 16.0))).on_hover_text(l(p, "素材をまとめる（Ctrl+Shift+E）: ショーと映像・マスクを 1 つのフォルダか zip に写す。ほかの機器へ運ぶとき", "Collect Files (Ctrl+Shift+E): copy the show, clips and masks into one folder or zip, to carry to other machines")).clicked() { out.push(Action::Collect); }
            clear_show_button(ui, v, p, e, out);
        ui.separator();
        // the workspaces (Mac WorkspaceTabs, docs/design/ui-layout-design-v0.md 2.4)
        // the headline at the right keeps its whole words: the icons fold into one menu first (NAKA-MOUSE 2026-12-09,
        // 0.4.4 showed only the dot for "Waiting for the master" beside six icons)
        let font = egui::TextStyle::Body.resolve(ui.style());
        let words = ui.painter().layout_no_wrap(v.headline.clone(), font, t.text).size().x;
        ui.scope(|ui| workspace_tabs(ui, p, e, out, RIGHT_ITEMS + words));
        ui.separator();
        // Seats are added and switched in the Seat Map (the tab under the preview, or Ctrl+Shift+M).
        // The buttons at the right end first, so a narrow window cuts the headline, not them.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // the version and commit, always in sight (Akira 2026-12-07: "バージョンがすぐわかるように、ヘッダーに")
            ui.add(egui::Label::new(RichText::new(crate::version_label()).small().color(weak(ui))).selectable(false))
                .on_hover_text(l(p, "この SyncPlayer のバージョン（括弧はコミット番号）", "This SyncPlayer's version (the commit in brackets)"));
            let words = [l(p, "右の欄を出す・隠す", "Show / hide the right column"), l(p, "詳しい状態を出す・隠す", "Show / hide the status panel"),
                l(p, "左の欄を出す・隠す", "Show / hide the left column")].map(String::from);
            panel_toggle(ui, &mut p.hide_right, icon(I_RIGHT_HALF, 16.0), &words[0]);
            panel_toggle(ui, &mut p.hide_status, icon(I_BOTTOM, 16.0), &words[1]);
            panel_toggle(ui, &mut p.hide_left, icon(I_SIDEBAR, 16.0), &words[2]);
            ui.separator();
            // RoleSwitch (ControlView.swift:206): one fixed word, amber when on. In No-Sync this PC plays alone, always
            // as its own master, so the word says No-Sync and the switch stays off-limits (Akira 2026-12-06: "マスターを
            // OFF にできない" when NAKA-MOUSE had no passphrase yet). The switch shows only in Sync (as Mac #344).
            if v.sync_live {
                role_menu(ui, v, p, t, out);
            } else {
                let tip = if p.sync {
                    l(p, "No-Sync: 合言葉がないので、この PC だけで再生しています。Sync ▸ Sync 設定… で合言葉を入れると、すぐ Sync になり、マスター・フォロワーを選べます",
                        "No-Sync: there is no passphrase, so this PC plays alone. Enter one in Sync ▸ Sync Settings… and it switches to Sync at once, with master or follower")
                } else {
                    l(p, "No-Sync: この PC だけで再生しています（マスター・フォロワーはありません）。Sync ▸ Sync 設定… で変えられます",
                        "No-Sync: this PC plays alone (no master or follower). Change it in Sync ▸ Sync Settings…")
                };
                // a grey button with the sync mark (Mac #381)
                let grey = if ui.visuals().dark_mode { Color32::from_gray(78) } else { Color32::from_gray(205) };
                if chip(ui, Some(I_SWAP), "No-Sync", grey, t.text).on_hover_text(tip).clicked() { open_sync_window(ui, v); }
            }
            // StatusBadge (ControlView.swift:276), filling what is left.
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                edit_seat_badge(ui, v, p, t, out);
                let color = match v.tone { 1 => t.good, 2 => t.warn, _ => t.weak };
                let (rect, dot) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 5.0, color);
                // words never cut to "…" (Mac #381): the whole headline, or the dot alone with the words in its tooltip
                let font = egui::TextStyle::Body.resolve(ui.style());
                let need = ui.painter().layout_no_wrap(v.headline.clone(), font, t.text).size().x + 4.0;
                if need <= ui.available_width() {
                    ui.add(egui::Label::new(RichText::new(&v.headline).strong()).extend().selectable(false)).on_hover_text(&v.headline);
                } else { dot.on_hover_text(&v.headline); }
            });
        });
    });
}

/// Open Recent Show (RecentShows.swift, Mac #309): "name — 2026-12-06 12:30", newest first, a check on the
/// show open now; under a line, the automatic backups, opened as a copy.
fn recent_menu(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>) {
    ui.add_enabled_ui(!v.busy, |ui| {
        ui.menu_button(icon(I_CARET_DOWN, 12.0), |ui| recent_items(ui, v, p, out)).response.on_hover_text(l(p, "最近のショーを開く", "Open Recent Show"));
    });
}

/// The recent shows, then the backups (the ▾ beside Open and File ▸ Open Recent Show).
fn recent_items(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>) {
    ui.label(RichText::new(l(p, "最近のショー", "Recent Shows")).small().color(weak(ui)));
    if v.recent.shows.is_empty() { ui.add_enabled(false, egui::Button::new(l(p, "（まだありません）", "(none yet)"))); }
    for r in &v.recent.shows {
        let words = if r.current { format!("✓ {}", r.title) } else { format!("   {}", r.title) };
        if ui.button(words).on_hover_text(r.path.to_string_lossy()).clicked() { out.push(Action::OpenRecent(r.path.clone())); ui.close(); }
    }
    if !v.recent.backups.is_empty() {
        ui.separator();
        ui.label(RichText::new(l(p, "以前の保存（自動バックアップ）", "Earlier saves (automatic backups)")).small().color(weak(ui)));
        for r in &v.recent.backups {
            if ui.button(format!("   {}", r.title)).on_hover_text(l(p, "コピーとして開く（保存しても、このバックアップは変わらない）", "Opens as a copy (saving never changes this backup)")).clicked() {
                out.push(Action::OpenBackup(r.path.clone())); ui.close();
            }
        }
    }
}

/// The Audio tab under the preview (Akira 2026-12-07, as the Mac's): the seat's sound switch, then one row for each
/// movie on the shown seat's layers with its own ON/OFF, volume and output. Sound only comes from Layers: a movie is
/// listed while a layer shows it, so nothing is added, removed or chosen here (a new layer's sound starts OFF).
fn audio_tab(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, out: &mut Vec<Action>) {
    // the whole seat's sound as a band over the movies' rows: a large icon, a bold "Audio" and what it covers, so
    // the two levels read apart (Mac, Akira 2026-12-07)
    egui::Frame::new().fill(t.header).corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let glyph = if v.audio_on { icon(I_SPEAKER, 24.0).color(t.text) } else { icon(I_MUTE, 24.0).color(weak(ui)) };
            let tip = if v.audio_on { l(p, "この PC で音を出している（A キーで消す）", "Sound on for this PC (A to mute)") }
                else { l(p, "この PC では音を出さない（A キーで出す）", "Sound off for this PC (A to turn on)") };
            if ui.add(egui::Button::new(glyph).frame(false).min_size(egui::vec2(30.0, 30.0))).on_hover_text(tip).clicked() { out.push(Action::SetAudio(!v.audio_on)); }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(RichText::new("Audio").size(t.body + 4.0).strong()).selectable(false));
                    ui.add(egui::Label::new(RichText::new(l(p, "全体（この Seat の全 Screen の音）", "Whole (all of this seat's Screens)")).color(weak(ui))).selectable(false));
                });
                ui.add(egui::Label::new(RichText::new(if v.audio_on { l(p, "この PC で音を出す", "Sound on for this PC") } else { l(p, "この PC では音を出さない", "No sound on this PC") }).small()).selectable(false));
            });
        });
    });
    if v.sounds.is_empty() {
        ui.label(RichText::new(l(p, "音はレイヤーの映像から出ます。レイヤーを足すと、ここに並びます。", "Sound comes from the movies on the layers; add a layer and it is listed here.")).color(weak(ui)));
        return;
    }
    // one line for each movie: its switch, its whole name (wrapped when long), volume and output
    let name_w = (ui.available_width() - 20.0 - 140.0 - 190.0 - 3.0 * 12.0).max(110.0);
    ui.add_space(4.0);
    egui::Grid::new("sounds").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
        for s in &v.sounds {
            let glyph = if s.on { icon(I_SPEAKER, 15.0).color(t.text) } else { icon(I_MUTE, 15.0).color(weak(ui)) };
            let tip = if s.on { l(p, "この映像の音を出す（押すと消す。Layers のスピーカーと同じ）", "This movie's sound is on (click to mute; the same as its Layers speaker)") }
                else { l(p, "この映像の音は出さない（押すと出す）", "This movie's sound is off (click to turn on)") };
            if ui.add(egui::Button::new(glyph).frame(false).min_size(egui::vec2(20.0, 20.0))).on_hover_text(tip).clicked() {
                out.push(Action::Sound { clip: s.clip.clone(), on: Some(!s.on), volume: None, device: None });
            }
            // the whole name, wrapped when it is long (Akira 2026-12-07 "runway04_m…")
            ui.allocate_ui(egui::vec2(name_w, 20.0), |ui| {
                ui.set_max_width(name_w);
                ui.add(egui::Label::new(RichText::new(&s.name).color(if s.on { t.text } else { weak(ui) })).wrap());
                // the Screens using it, small: the tab is the whole seat's, Layers only the chosen Screen's (Mac AppModel.screensUsing)
                let using: Vec<&str> = v.outputs.iter().filter(|o| o.layers.iter().any(|l| l.clip_id == s.clip)).map(|o| o.name.as_str()).collect();
                if !using.is_empty() { ui.add(egui::Label::new(RichText::new(join_screen_names(&using)).small().color(weak(ui))).selectable(false)); }
            });
            // volume: one slider, or L and R apart, and the link between them (Mac #483)
            ui.add_enabled_ui(v.audio_on && s.on, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let slider = |ui: &mut Ui, now: f64, w: f32, tip: &str| -> Option<f64> {
                        let mut x = now as f32;
                        ui.spacing_mut().slider_width = w;
                        ui.add(egui::Slider::new(&mut x, 0.0..=1.0).show_value(false)).on_hover_text(tip).changed().then_some(x as f64)
                    };
                    match s.volume_r {
                        Some(right) => {
                            ui.label(RichText::new("L").small().strong().color(weak(ui)));
                            if let Some(x) = slider(ui, s.volume, 44.0, l(p, "左（L）の音量", "Left (L) volume")) {
                                out.push(Action::Sound { clip: s.clip.clone(), on: None, volume: Some(x), device: None });
                            }
                            ui.label(RichText::new("R").small().strong().color(weak(ui)));
                            if let Some(x) = slider(ui, right, 44.0, l(p, "右（R）の音量", "Right (R) volume")) {
                                out.push(Action::SoundSides { clip: s.clip.clone(), volume_r: Some(Some(x)), device_r: None });
                            }
                        }
                        None => if let Some(x) = slider(ui, s.volume, 110.0, l(p, "この映像の音量（左右同じ）", "This movie's volume (both channels)")) {
                            out.push(Action::Sound { clip: s.clip.clone(), on: None, volume: Some(x), device: None });
                        },
                    }
                    let split = s.volume_r.is_some();
                    let tip = if split { l(p, "左右の音量を 1 本にそろえる（L の値に）", "Join L and R into one volume (the L value)") }
                        else { l(p, "左右（L / R）の音量を別々にする", "Set the L and R volumes separately") };
                    if ui.add(egui::Button::selectable(split, icon(if split { I_LINK_BREAK } else { I_LINK }, 14.0))).on_hover_text(tip).clicked() {
                        out.push(Action::SoundSides { clip: s.clip.clone(), volume_r: Some((!split).then_some(s.volume)), device_r: None });
                    }
                });
            });
            // output: one menu, or L and R to two outputs (Mac #484)
            ui.add_enabled_ui(v.audio_on && s.on, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let system = l(p, "システムの出力", "System output");
                    // `current` None = the system's output; `pick(None)` chooses it
                    let menu = |ui: &mut Ui, salt: &str, current: Option<&str>, w: f32, tip: &str| -> Option<Option<String>> {
                        let mut picked = None;
                        egui::ComboBox::from_id_salt(("audio device", salt, &s.clip)).width(w).selected_text(current.unwrap_or(system)).show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            if ui.selectable_label(current.is_none(), system).clicked() && current.is_some() { picked = Some(None); }
                            // the outputs are asked for only when the list opens (asking Windows every frame is slow)
                            for n in &crate::audio::output_names() {
                                if ui.selectable_label(current == Some(n.as_str()), n.as_str()).clicked() && current != Some(n.as_str()) { picked = Some(Some(n.clone())); }
                            }
                        }).response.on_hover_text(tip);
                        picked
                    };
                    match &s.device_r {
                        Some(right) => {
                            ui.label(RichText::new("L").small().strong().color(weak(ui)));
                            if let Some(d) = menu(ui, "L", s.device.as_deref(), 74.0, l(p, "左（L）の出力先", "Where the left (L) channel plays")) {
                                out.push(Action::Sound { clip: s.clip.clone(), on: None, volume: None, device: Some(d) });
                            }
                            ui.label(RichText::new("R").small().strong().color(weak(ui)));
                            let now = Some(right.as_str()).filter(|r| *r != crate::audio::SYSTEM_OUTPUT);
                            if let Some(d) = menu(ui, "R", now, 74.0, l(p, "右（R）の出力先", "Where the right (R) channel plays")) {
                                out.push(Action::SoundSides { clip: s.clip.clone(), volume_r: None, device_r: Some(Some(d.unwrap_or(crate::audio::SYSTEM_OUTPUT.into()))) });
                            }
                        }
                        None => if let Some(d) = menu(ui, "", s.device.as_deref(), 150.0, l(p, "この映像の音の出力先（スピーカー・HDMI・Bluetooth など）", "Where this movie's sound goes (speakers, HDMI, Bluetooth...)")) {
                            out.push(Action::Sound { clip: s.clip.clone(), on: None, volume: None, device: Some(d) });
                        },
                    }
                    let split = s.device_r.is_some();
                    let tip = if split { l(p, "左右を 1 つの出力先にそろえる（L の出力先に）", "Join L and R on one output (the L device)") }
                        else { l(p, "左右（L / R）を別々の出力先にする", "Send L and R to different outputs") };
                    if ui.add(egui::Button::selectable(split, icon(I_SPEAKERS, 14.0))).on_hover_text(tip).clicked() {
                        let right = (!split).then(|| s.device.clone().unwrap_or(crate::audio::SYSTEM_OUTPUT.into()));
                        out.push(Action::SoundSides { clip: s.clip.clone(), volume_r: None, device_r: Some(right) });
                    }
                });
            });
            ui.end_row();
        }
    });
}

/// Screen names in one short line (Mac joinScreenNames): "Screen 1・2" when all are "Screen N", else "Wall・Floor".
pub(crate) fn join_screen_names(names: &[&str]) -> String {
    let nums: Option<Vec<&str>> = names.iter().map(|n| n.strip_prefix("Screen ").filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))).collect();
    match nums { Some(n) => format!("Screen {}", n.join("・")), None => names.join("・") }
}

/// An on/off switch like macOS's.
/// Master / Follower as a pull-down in the role's colour (green on the master, the seat's colour, orange by default,
/// on a follower) with black words, as the Mac's (Akira 2026-12-07: "master/follower 切り替えのプルダウンにして").
/// Shown only in Sync; M switches too.
fn role_menu(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, out: &mut Vec<Action>) {
    let (master, follower) = (l(p, "マスター", "Master"), l(p, "フォロワー", "Follower"));
    let now = if v.is_master { master } else { follower };
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        // a button that looks it (Mac #381): edged, lighter under the pointer, darker while pressed
        let edge = egui::Stroke::new(1.0, t.select.lerp_to_gamma(Color32::BLACK, 0.3));
        for (s, fill) in [(&mut w.inactive, t.select), (&mut w.hovered, t.select.lerp_to_gamma(Color32::WHITE, 0.18)),
                          (&mut w.active, t.select.lerp_to_gamma(Color32::BLACK, 0.18)), (&mut w.open, t.select)] {
            s.weak_bg_fill = fill; s.bg_fill = fill; s.bg_stroke = edge;
        }
        ui.add_enabled_ui(v.can_switch_role, |ui| {
            ui.menu_button(RichText::new(format!("{now}  {I_CARET_DOWN}")).strong().color(t.select_text), |ui| {
                ui.reset_style();
                for (on, word) in [(true, master), (false, follower)] {
                    if ui.add(egui::Button::selectable(v.is_master == on, word)).clicked() {
                        if v.is_master != on { out.push(Action::SetMaster(on)); }
                        ui.close();
                    }
                }
            }).response.on_hover_text(l(p, "この PC の役。マスターは全台で 1 台だけ（M キーでも切り替わる）", "This PC's role. Only one master (M also switches)."));
        });
    });
}

/// Paints an icon so the middle of its drawn shape is the middle of the button, both ways
/// (Akira 2026-12-07: "図の中心がボタンの中心にして"); the font's own box puts some glyphs off by a pixel or two.
fn centre_glyph(ui: &Ui, r: &egui::Response, glyph: &str, size: f32) {
    let color = ui.style().interact(r).text_color();
    let g = ui.painter().layout_no_wrap(glyph.to_string(), egui::FontId::new(size, egui::FontFamily::Name(ICONS.into())), color);
    let mut at = r.rect.center() - g.mesh_bounds.center().to_vec2();
    // a play triangle: halfway between its box's middle and its weight (a sixth of its width right of the box's
    // middle), as the Mac (#355, #359)
    if glyph == I_PLAY { at.x += g.mesh_bounds.width() / 12.0; }
    ui.painter().galley(at, g, color);
}

/// The four transport buttons, joined into one rounded group.
fn transport_buttons(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, out: &mut Vec<Action>) {
    ui.add_enabled_ui(v.is_master, |ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let buttons = [
            (I_SKIP_BACK, 16.0, l(p, "頭へ（R か ↑）", "Go to Start (R or ↑)"), Action::Home),
            (I_BACK, 16.0, l(p, "5 秒戻る（← で 1 コマ、shift+← で 1 秒）", "Back 5 s (← 1 frame, shift+← 1 s)"), Action::JumpBy(-5.0)),
            (if v.playing { I_PAUSE } else { I_PLAY }, 21.0, l(p, "再生・停止（space）。全部の機器がいっしょに", "Play / Stop (space), on all machines together"), Action::TogglePlay),
            (I_FORWARD, 16.0, l(p, "5 秒進む（→ で 1 コマ、shift+→ で 1 秒）", "Forward 5 s (→ 1 frame, shift+→ 1 s)"), Action::JumpBy(5.0)),
        ];
        let n = buttons.len();
        for (k, (glyph, size, tip, a)) in buttons.into_iter().enumerate() {
            let mut b = egui::Button::new("").min_size(egui::vec2(34.0, 30.0));
            let (first, last) = (if k == 0 { t.radius } else { 0 }, if k + 1 == n { t.radius } else { 0 });
            b = b.corner_radius(CornerRadius { nw: first, sw: first, ne: last, se: last });
            let r = ui.add(b);
            centre_glyph(ui, &r, glyph, size);
            if r.on_hover_text(tip).on_disabled_hover_text(l(p, "再生と位置はマスターで操作する", "Playback is controlled on the master")).clicked() { out.push(a); }
        }
    });
}

fn transport_row(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        transport_buttons(ui, v, p, t, out);
        ui.add_space(4.0);
        let plain = ui.visuals().text_color();
        let shown = e.slider.or(e.time_drag.map(|d| d.value)).unwrap_or(v.position);
        let loop_shown = e.loop_drag.map(|d| d.value).unwrap_or(v.duration);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // no caption over the two times (Mac, Akira 2026-12-07): they are larger instead; what the loop follows is
            // the menu's tip
            let follows = v.loop_clip.as_ref().and_then(|id| v.clips.iter().find(|c| &c.id == id)).map(|c| format!(" = {}", c.name)).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let color = if v.is_master { t.editable } else { plain };
                let end = (v.duration - 0.001).max(0.0);
                match time_field(ui, t, &mut e.time, &mut e.focus_field, &mut e.time_drag, v.position, v.is_master, color, (0.0, end)) {
                    TimeOut::Typed(text) => match parse_time(&text) {
                        Some(s) => out.push(Action::JumpTo(s)),
                        None => out.push(Action::Notice(l(p, "位置は 200（2 秒）や 1:23.5 の形で", "Type the time like 200 (2 s) or 1:23.5").into())),
                    },
                    TimeOut::Dragged(s) => out.push(Action::JumpTo(s)),
                    TimeOut::None => {}
                }
                ui.label(RichText::new("/").monospace());
                match time_field(ui, t, &mut e.looplen, &mut e.focus_field, &mut e.loop_drag, loop_shown, v.is_master, color, (1.0, 86_400.0)) {
                    TimeOut::Typed(text) => match parse_time(&text) {
                        Some(s) if s > 0.0 && s < 1.0 => out.push(Action::Notice(l(p, "ループが 1 秒より短くなるので入れませんでした。20 秒なら 2000、1 分 30 秒なら 1:30 と打つ",
                            "Not set: shorter than 1 s. Type 2000 for 20 s, or 1:30").into())),
                        Some(s) => out.push(Action::SetLoop(s)),
                        None => out.push(Action::Notice(l(p, "長さは 2000（20 秒）や 1:30 の形で", "Type the length like 2000 (20 s) or 1:30").into())),
                    },
                    TimeOut::Dragged(s) => out.push(Action::SetLoop(s)),
                    TimeOut::None => {}
                }
                // What the loop length follows, switched in one place.
                // a follower sees it greyed with why, instead of nothing (Mac #444)
                ui.add_enabled_ui(v.is_master, |ui| {
                    ui.menu_button(icon(I_CARET_DOWN, 12.0), |ui| {
                        if ui.selectable_label(v.loop_auto, l(p, "いちばん長い映像", "Longest Clip")).clicked() { out.push(Action::LoopToClip(None)); ui.close(); }
                        ui.separator();
                        // only the movies on this seat's Layers, not the whole Footage (Mac, Akira 2026-12-08)
                        for c in v.clips.iter().filter(|c| v.outputs.iter().any(|o| o.layers.iter().any(|l| l.clip_id == c.id))) {
                            let len = if c.length > 0.0 { time_string(c.length) } else { l(p, "（長さが読めない）", "(length unknown)").into() };
                            let on = v.loop_clip.as_ref() == Some(&c.id);
                            if ui.add_enabled(c.length > 0.0, egui::Button::selectable(on, format!("{}  {len}", c.name))).clicked() {
                                out.push(Action::LoopToClip(Some(c.id.clone()))); ui.close();
                            }
                        }
                    }).response
                        .on_hover_text(format!("{}{follows}", l(p, "ループの長さを合わせる映像を選ぶ", "Choose the clip the loop length follows")))
                        .on_disabled_hover_text(format!("{}{follows}", l(p, "マスターで選びます（フォロワーはマスターに従います）", "Chosen on the master (a follower follows it)")));
                });
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut together = v.loop_together;
            if ui.add_enabled(v.is_master, egui::Checkbox::new(&mut together, l(p, "全部いっしょにループ", "Loop Together"))).changed() {
                out.push(Action::SetLoopTogether(together));
            }
            // Drag and release to move every machine there.
            let top = v.duration.max(0.1);
            let mut val = shown.min(top);
            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(60.0);
            let r = ui.add_enabled(v.is_master, egui::Slider::new(&mut val, 0.0..=top).show_value(false));
            if r.dragged() || r.drag_started() { e.slider = Some(val); }
            if r.drag_stopped() { e.slider = None; out.push(Action::JumpTo(val)); }
            else if r.changed() && !r.dragged() { out.push(Action::JumpTo(val)); }
        });
    });
}

enum TimeOut { None, Typed(String), Dragged(f64) }

/// A time shown as text (master only): a click turns it into a field, a drag left / right changes it
/// and sets it on release.
#[allow(clippy::too_many_arguments)]
fn time_field(ui: &mut Ui, t: &Theme, edit: &mut Option<String>, focus: &mut bool, drag: &mut Option<Scrub>, value: f64, enabled: bool, color: Color32,
    limit: (f64, f64)) -> TimeOut {
    if !enabled { *edit = None; *drag = None; }
    let size = egui::vec2(t.time * 4.2, t.time + 6.0);
    let font = egui::FontId::monospace(t.time);
    if let Some(text) = edit {
        let r = ui.add(egui::TextEdit::singleline(text).desired_width(size.x).font(font));
        if *focus {
            // Opened with everything selected, as the Mac's field: typing replaces the time shown.
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
            state.store(ui.ctx(), r.id);
            r.request_focus();
            *focus = false;
            return TimeOut::None;
        }
        if r.lost_focus() {
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let done = edit.take();
            return match done { Some(s) if entered => TimeOut::Typed(s), _ => TimeOut::None };
        }
        return TimeOut::None;
    }
    let shown = time_string(drag.map(|d| d.value).unwrap_or(value));
    let sense = if enabled { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
    let (rect, mut r) = ui.allocate_exact_size(size, sense);
    ui.painter().rect_filled(rect, t.radius as f32, if r.hovered() && enabled { t.hover } else { t.button });
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &shown, font, if enabled { color } else { ui.visuals().text_color() });
    if !enabled { return TimeOut::None; }
    r = r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if r.drag_started() { *drag = Some(Scrub { from: value, points: 0.0, value }); }
    if r.dragged() {
        if let Some(d) = drag {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
            d.points += r.drag_delta().x as f64 * fine;
            // Past an end, coming back moves at once.
            d.points = d.points.clamp((limit.0 - d.from) / 0.1 - 1.0, (limit.1 - d.from) / 0.1 + 1.0);
            d.value = (((d.from + d.points * 0.1) / 0.1).round() * 0.1).clamp(limit.0, limit.1);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if r.drag_stopped() {
        if let Some(d) = drag.take() { if (d.value - d.from).abs() >= 0.05 { return TimeOut::Dragged(d.value); } }
    }
    if r.clicked() { *edit = Some(shown); *focus = true; }
    TimeOut::None
}

/// The order of a tab row (indices into its names), kept in `Prefs::tab_order` as "key:2,0,1;key2:…".
fn tab_order(saved: &str, key: &str, n: usize) -> Vec<usize> {
    let mut o: Vec<usize> = Vec::new();
    let head = format!("{key}:");
    if let Some(s) = saved.split(';').find_map(|s| s.strip_prefix(head.as_str())) {
        for k in s.split(',').filter_map(|x| x.parse::<usize>().ok()) { if k < n && !o.contains(&k) { o.push(k); } }
    }
    let had_audio = o.contains(&3);
    for k in 0..n { if !o.contains(&k) { o.push(k); } }
    // the bottom tabs' Audio (index 3, added 2026-12-07) goes in just before Debug (2) when the kept order lacks it
    if key == "bottom" && n == 4 && !had_audio {
        o.retain(|&k| k != 3);
        let at = o.iter().position(|&k| k == 2).unwrap_or(o.len());
        o.insert(at, 3);
    }
    o
}

fn set_tab_order(saved: &mut String, key: &str, order: &[usize]) {
    let head = format!("{key}:");
    let mut parts: Vec<String> = saved.split(';').filter(|s| !s.is_empty() && !s.starts_with(head.as_str())).map(String::from).collect();
    parts.push(format!("{key}:{}", order.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",")));
    *saved = parts.join(";");
}

/// Where a tab dropped at `x` goes: before the first other tab whose middle is to the right of it.
fn drop_slot(order: &[usize], rects: &[egui::Rect], from: usize, x: f32) -> usize {
    order.iter().enumerate().filter(|(_, k)| **k != from).filter(|(slot, _)| rects[*slot].center().x < x).count()
}

/// A row of tabs; drag a tab title sideways to change the order (kept per PC; Akira 2026-12-04).
/// `current` and the order use the names' own numbers, so the order can change under a chosen tab.
/// `tips`: a hover text for each tab (missing or empty: none).
fn tabs(ui: &mut Ui, order_saved: &mut String, key: &str, current: &mut u8, names: &[&str], tips: &[&str]) { tabs_as(ui, order_saved, key, current, names, tips, true) }

/// `spread`: over the whole width (the panels' tabs); false: each as wide as its words (Mac `spread: false`).
fn tabs_as(ui: &mut Ui, order_saved: &mut String, key: &str, current: &mut u8, names: &[&str], tips: &[&str], spread: bool) {
    let order = tab_order(order_saved, key, names.len());
    ui.add_space(2.0);
    let mut rects = vec![egui::Rect::NOTHING; order.len()];
    let mut moved: Option<(usize, f32)> = None;
    let mut dragging: Option<(usize, f32)> = None;
    // one widget for both: a separate drag area laid over the label took its clicks; a narrow place cuts the names with …
    let mut one = |ui: &mut Ui, slot: usize, k: usize, width: Option<f32>| {
        let d = tab_button_sized(ui, *current == k as u8, names[k], width, egui::Sense::click_and_drag());
        let d = match tips.get(k) { Some(tip) if !tip.is_empty() => d.on_hover_text(*tip), _ => d };
        if d.clicked() { *current = k as u8; }
        rects[slot] = d.rect;
        if d.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(at) = d.interact_pointer_pos() { dragging = Some((k, at.x)); }
        }
        if d.drag_stopped() { if let Some(at) = d.interact_pointer_pos() { moved = Some((k, at.x)); } }
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let each = ((ui.available_width() - 2.0 * (order.len() as f32 - 1.0)) / order.len() as f32).max(8.0);
        for (slot, &k) in order.iter().enumerate() { one(ui, slot, k, spread.then_some(each)); }
    });
    if let Some((k, x)) = dragging {
        let slot = drop_slot(&order, &rects, k, x);
        let others: Vec<&egui::Rect> = order.iter().enumerate().filter(|(_, o)| **o != k).map(|(s, _)| &rects[s]).collect();
        let line_x = if slot < others.len() { others[slot].left() - 1.0 } else { others.last().map(|r| r.right() + 1.0).unwrap_or(0.0) };
        let r = rects.iter().fold(egui::Rect::NOTHING, |a, b| a.union(*b));
        ui.painter().line_segment([egui::pos2(line_x, r.top()), egui::pos2(line_x, r.bottom())], egui::Stroke::new(3.0, DROP_LINE));
    }
    if let Some((k, x)) = moved {
        let slot = drop_slot(&order, &rects, k, x);
        let mut next: Vec<usize> = order.iter().copied().filter(|o| *o != k).collect();
        next.insert(slot.min(next.len()), k);
        if next != order { set_tab_order(order_saved, key, &next); }
    }
    ui.add_space(2.0);
}

/// A tab of a side strip (Mac #452, as Blender's sidebar): 24 wide, its words turned a quarter so they read from
/// bottom to top; chosen = the selection colour with dark words, as `tab_button_sized`.
pub(crate) fn side_tab(ui: &mut Ui, on: bool, text: &str) -> egui::Response {
    let t = theme::theme(ui.visuals().dark_mode);
    let ink = if on { t.select_text } else { ui.visuals().text_color() };
    let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(24.0, galley.size().x + 18.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if on { ui.painter().rect_filled(rect, 5.0, t.select); }
        else if r.hovered() { ui.painter().rect_filled(rect, 5.0, t.hover.gamma_multiply(0.35)); }
        // turned -90°: the text's top-left corner sits at the bottom-left of where it shows
        let size = galley.size();
        let at = egui::pos2(rect.center().x - size.y / 2.0, rect.center().y + size.x / 2.0);
        ui.painter().add(egui::epaint::TextShape::new(at, galley.clone(), ink).with_angle(-std::f32::consts::FRAC_PI_2));
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, galley.text()));
    r
}

/// A tab or a choice among a few words, drawn as the Mac's BlenderTabs (BlenderStyle.swift): the chosen one an
/// orange (theme) rounded box with dark words, the others plain words on the panel, 24 high (Akira 2026-12-06,
/// "このあたりのデザインが異なる"). `width`: the whole width given (spread tabs); None: as wide as the words.
pub(crate) fn tab_button_sized(ui: &mut Ui, on: bool, text: impl Into<egui::WidgetText>, width: Option<f32>, sense: egui::Sense) -> egui::Response {
    let t = theme::theme(ui.visuals().dark_mode);
    let text: egui::WidgetText = text.into();
    // dark words on the colour, as the Mac's (Akira 2026-12-07); `strong` would turn them to egui's strong (white) text colour
    let text = if on { text.color(t.select_text) } else { text };
    let room = width.map(|w| (w - 8.0).max(8.0)).unwrap_or(f32::INFINITY);
    let galley = text.into_galley(ui, Some(egui::TextWrapMode::Truncate), room, egui::TextStyle::Button);
    let w = width.unwrap_or(galley.size().x + 20.0);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, galley.size().y.max(24.0)), sense);
    if ui.is_rect_visible(rect) {
        if on { ui.painter().rect_filled(rect, 5.0, t.select); }
        else if r.hovered() { ui.painter().rect_filled(rect, 5.0, t.hover.gamma_multiply(0.35)); }
        let ink = if on { t.select_text } else { ui.visuals().text_color() };
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley.clone(), ink);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, galley.text()));
    r
}

/// A tab or a few-word choice as wide as its words (see tab_button_sized).
pub(crate) fn tab_button(ui: &mut Ui, on: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    tab_button_sized(ui, on, text, None, egui::Sense::click())
}

/// The Duration column's width when it has not been dragged.
const DURATION_W: f32 = 54.0;

/// How wide the Duration column is shown in a list `list` wide: the kept width, but the name keeps
/// some room. The header and the rows use the same one.
fn duration_width(set: f32, list: f32) -> f32 { if set > 0.0 { set.min((list - 110.0).max(DURATION_W)) } else { DURATION_W } }

/// The Duration of a row. `followed`: the loop length follows this clip (LengthText): the loop mark
/// and the time, bold, in the same light blue on every row, the chosen one too. The font has no bold,
/// so it is drawn twice, half a point apart.
fn length_text(ui: &mut Ui, seconds: f64, width: f32, followed: bool, japanese: bool) {
    let s = if seconds > 0.0 { time_string(seconds) } else { "—".into() };
    let color = if followed { LOOP_CYAN } else { weak(ui) };
    let text = RichText::new(s).monospace().small().color(color);
    let width = width.min(ui.available_width());
    // right-aligned, so the column ends at the row's own margin (Mac #363)
    ui.allocate_ui_with_layout(egui::vec2(width, ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.spacing_mut().item_spacing.x = 2.0;
        let r = ui.add(egui::Label::new(text.clone()).truncate());
        if followed { ui.add(egui::Label::new(icon(I_REPEAT, 10.0).color(color)).selectable(false)); }
        if !followed { return; }
        let galley = egui::WidgetText::from(text).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
        ui.painter().with_clip_rect(r.rect.expand(1.0)).galley(r.rect.min + egui::vec2(0.6, 0.0), galley, color);
        r.on_hover_text(if japanese { "長さ（ループの長さがこの映像に合わせてある。右クリックで外せる）" } else { "Duration (the loop length follows this clip; right-click to turn off)" });
    });
}

/// The Mac's Color(0.42, 0.85, 1.0).
pub(super) const LOOP_CYAN: Color32 = Color32::from_rgb(107, 217, 255);
pub(super) const I_REPEAT: &str = "\u{e3f6}";
/// The row menu's switch: the loop length follows this clip, with a check mark while it does.
fn loop_switch(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>, clip: &str) {
    let words = l(p, "ループの長さをこの映像に合わせる", "Loop to This Clip's Length");
    let on = v.loop_clip.as_deref() == Some(clip);
    let words = if on { format!("{I_CHECK} {words}") } else { words.to_string() };
    // turning it off always works; only the master turns it on
    if ui.add_enabled(v.is_master || on, egui::Button::new(words)).clicked() { out.push(Action::ToggleLoopToClip(clip.to_string())); ui.close(); }
}

/// A list row with the chosen one filled, text in the matching ink. Returns the whole row's presses.
fn row(ui: &mut Ui, t: &Theme, chosen: bool, body: impl FnOnce(&mut Ui)) -> egui::Response {
    let fill = if chosen { t.select } else { Color32::TRANSPARENT };
    let r = egui::Frame::new().fill(fill).corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if chosen { ui.visuals_mut().override_text_color = Some(t.select_text); ui.visuals_mut().weak_text_color = Some(t.select_text); }
        ui.horizontal(body);
    }).response;
    r.interact(egui::Sense::click())
}

/// The column names over a list. With a `sort` (Footage) a press sorts what the list shows
/// (ascending, descending, off). Without one (Layers, which shows a # too) they are plain words:
/// that list is the stack itself, front first (as the Mac's, Akira 2026-12-04).
fn column_header(ui: &mut Ui, p: &Prefs, t: &Theme, mut sort: Option<&mut Option<Sort>>, duration: &mut f32, width: f32) {
    let head = |ui: &mut Ui, sort: &mut Option<&mut Option<Sort>>, name: &str, key: SortKey| {
        let Some(sort) = sort else {
            ui.add(egui::Label::new(RichText::new(name).small().strong().color(t.weak)).selectable(false));
            return;
        };
        let now = (**sort).filter(|s| s.key == key);
        let text = match now { Some(s) => format!("{name} {}", if s.ascending { I_CARET_UP } else { I_CARET_DOWN }), None => name.into() };
        let ink = if now.is_some() { t.text } else { t.weak };
        let r = ui.add(egui::Label::new(RichText::new(text).small().strong().color(ink)).selectable(false).sense(egui::Sense::click()))
            .on_hover_text(l(p, "押すと一覧の表示を並べ替え（昇順 → 降順 → 元の順）", "Sorts what the list shows (up, down, off)"));
        if r.clicked() { **sort = lists::next(**sort, key); }
    };
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        // no # column (Mac #140): Layers' own order is kept, only not numbered
        // the eye, the speaker (Mac #402) and the lock (Mac #389)
        if sort.is_none() { let gap = 18.0 + 13.0 + 13.0 + 2.0 * ui.spacing().item_spacing.x; ui.add_space(gap); }
        head(ui, &mut sort, "Name", SortKey::Name);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            // as wide as the rows' own column, with the line between Name and Duration before it
            ui.allocate_ui_with_layout(egui::vec2(width, 16.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_width(width);
                head(ui, &mut sort, "Duration", SortKey::Length);
            });
            crate::cols::grip(ui, duration, width, true, p.japanese);
        });
    });
}

/// The chosen movie's picture with its own player (play / pause, seek, "now / length", sound,
/// folder; Mac #380), the line under it that sets its height, and what the file is (ControlView.swift `clipDetails`).
fn clip_details(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, id: &str) {
    let Some(c) = v.clips.iter().find(|c| c.id == id) else { return };
    ui.add_space(4.0);
    section(ui, t, e, "details", &c.name, |ui, e| {
        // The Mac's clipDetailTab: 0 Preview, 1 Info (the Cut is in the layer's Properties).
        let mut tab = u8::from(p.clip_tab == 1);
        tabs(ui, &mut p.tab_order, "clipdetail", &mut tab, &["Preview", "Info"], &[]);
        p.clip_tab = tab;
        match tab {
            1 => {
                if let Some((w, h, fps, vfr)) = c.info {
                    property(ui, t, l(p, "大きさ", "Size (px)"), format!("{w} × {h}"));
                    property(ui, t, l(p, "コマ数/秒", "Frame rate"), if vfr { format!("{fps:.3} fps (VFR)") } else { format!("{fps:.3} fps") });
                    property(ui, t, l(p, "長さ", "Duration"), time_string(c.length));
                } else {
                    ui.label(RichText::new(l(p, "読み込み中…", "Reading…")).small().color(weak(ui)));
                }
                ui.add(egui::Label::new(RichText::new(&c.path).small().color(weak(ui))).truncate().show_tooltip_when_elided(false)).on_hover_text(&c.path);
            }
            _ => {
                let before = e.clip_play.sound_of();
                let cp = &mut e.clip_play;
                // another movie: its player starts at the start, paused; the sound switch stays
                if cp.id != id { *cp = ClipPlay { id: id.to_string(), sound: cp.sound, ..Default::default() }; }
                cp.step(ui.input(|i| i.time), c.length);
                if cp.playing { ui.ctx().request_repaint_after(std::time::Duration::from_millis(50)); }
                // a fixed height: the picture fits inside (black bars), so the controls stay in view
                let height = p.clip_height.clamp(CLIP_H.0, CLIP_H.1);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
                ui.painter().rect_filled(rect, 4.0, Color32::BLACK);
                let size = c.info.map(|(w, h, ..)| [w as f32, h as f32]).or(v.still.as_ref().filter(|s| s.0 == id).map(|s| s.2));
                let live = v.clip_live.as_ref().filter(|(of, _)| cp.live() && of == id).map(|(_, tex)| *tex);
                let still = v.still.as_ref().filter(|(of, ..)| of == id).map(|(_, tex, _)| *tex);
                match (live.or(still), size) {
                    (Some(tex), Some([w, h])) if w > 0.0 && h > 0.0 => {
                        let k = (rect.width() / w).min(rect.height() / h);
                        let at = egui::Rect::from_center_size(rect.center(), egui::vec2(w * k, h * k));
                        ui.painter().image(tex, at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    _ => {
                        let words = if c.broken { l(p, "開けません", "can't open") } else { l(p, "読み込み中…", "Reading…") };
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, words, egui::FontId::proportional(t.small), Color32::from_gray(170));
                    }
                }
                // play / pause, the seek slider, "now / length", sound and folder in one row
                let seeked = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (glyph, tip) = if cp.playing { (I_PAUSE, l(p, "停止", "Pause")) } else { (I_PLAY, l(p, "再生（プレビューだけ。展示の時刻は動かない）", "Play (preview only; the show's time does not move)")) };
                    if ui.add(egui::Button::new(icon(glyph, 13.0)).frame(false)).on_hover_text(tip).clicked() { cp.toggle(c.length); }
                    let clock = format!("{} / {}", ClipPlay::clock(cp.at), ClipPlay::clock(c.length));
                    let clock_w = ui.painter().layout_no_wrap(clock.clone(), egui::FontId::monospace(10.0), weak(ui)).size().x;
                    ui.spacing_mut().slider_width = (ui.available_width() - clock_w - 2.0 * 20.0 - 3.0 * 6.0).max(30.0);
                    let mut at = cp.at;
                    let mut seeked = false;
                    let r = ui.add_enabled(c.length > 0.0, egui::Slider::new(&mut at, 0.0..=c.length.max(0.01)).show_value(false));
                    if r.changed() { cp.at = at.clamp(0.0, c.length.max(0.0)); cp.last = None; seeked = true; }
                    ui.label(RichText::new(clock).monospace().size(10.0).color(weak(ui)));
                    let (glyph, ink) = if cp.sound { (I_SPEAKER, t.text) } else { (I_MUTE, weak(ui)) };
                    if ui.add(egui::Button::new(icon(glyph, 13.0).color(ink)).frame(false))
                        .on_hover_text(l(p, "プレビューの音（既定は切。入れると展示のスピーカーからも出る）", "Preview sound (off by default; when on it plays through the show's speakers)")).clicked() { cp.sound = !cp.sound; }
                    if ui.add(egui::Button::new(icon(I_FOLDER, 13.0)).frame(false)).on_hover_text(l(p, "ソースの場所をエクスプローラーで開く", "Reveal Source in Explorer")).clicked() {
                        out.push(Action::Reveal(id.to_string()));
                    }
                    seeked
                }).inner;
                if let Some(h) = height_line(ui, p, &mut cp.drag_from, p.clip_height) { p.clip_height = h; }
                // the sound follows the player: told when it starts, stops, jumps or is switched
                let now = e.clip_play.sound_of();
                let key = |s: &Option<(String, f64, bool)>| s.as_ref().map(|(c, _, on)| (c.clone(), *on));
                if key(&before) != key(&now) || (seeked && now.is_some()) { out.push(Action::PreviewSound(now)); }
            }
        }
    });
}

/// The line under the Footage preview (the Mac's HeightHandle): dragged up or down it makes the picture
/// shorter or taller (60 to 600); a double-click goes back to 100. Some(height) when it changed.
fn height_line(ui: &mut Ui, p: &Prefs, from: &mut Option<f32>, height: f32) -> Option<f32> {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 11.0), egui::Sense::click_and_drag());
    let hot = r.hovered() || r.dragged();
    let ink = if hot { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
    let y = rect.center().y;
    ui.painter().line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], egui::Stroke::new(if hot { 3.0 } else { 1.0 }, ink));
    if hot { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical); }
    let r = r.on_hover_text(l(p, "ドラッグしてプレビューの高さを変える（ダブルクリックで元の高さ）", "Drag to change the height of the preview (double-click: default height)"));
    if r.double_clicked() { *from = None; return Some(CLIP_H_AUTO); }
    if r.drag_started() { *from = Some(height); }
    if r.drag_stopped() { *from = None; }
    let start = (*from)?;
    let total = ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()).map(|(a, b)| b.y - a.y))?;
    let h = (start + total).round().clamp(CLIP_H.0, CLIP_H.1);
    (h != height).then_some(h)
}

/// The name being typed in place of a row's name. Return or leaving the field keeps it, Esc does
/// not (ControlView.swift :672). Some(name) when it is to be kept.
/// A name box in a list row (Mac #213): the system's text and background colours in Light and Dark, not the
/// chosen row's white text.
fn readable<'a>(edit: egui::TextEdit<'a>, ui: &mut Ui) -> egui::TextEdit<'a> {
    ui.visuals_mut().override_text_color = None;
    let fg = if ui.visuals().dark_mode { Color32::from_gray(235) } else { Color32::from_gray(20) };
    edit.text_color(fg).background_color(ui.visuals().text_edit_bg_color())
}

pub(crate) fn name_field(ui: &mut Ui, e: &mut Edit, hint: &str) -> Option<String> {
    let (_, text, focus) = e.renaming.as_mut()?;
    let field = readable(egui::TextEdit::singleline(text).hint_text(hint).desired_width(ui.available_width()), ui);
    let r = ui.add(field);
    if *focus {
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), r.id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
        state.store(ui.ctx(), r.id);
        r.request_focus();
        *focus = false;
        return None;
    }
    if !r.lost_focus() { return None; }
    let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let done = e.renaming.take().map(|x| x.1);
    if cancelled { None } else { done }
}

/// "Back to Seat A": the one button for the way back, on the band and on the Screens row, same look (Mac #219).
fn seat_back(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let own = v.seats.get(v.seat_index).cloned().unwrap_or_default();
    let back = egui::Button::new(RichText::new(format!("{I_BACK_TO}  {}", if p.japanese { format!("Seat {own} に戻る") } else { format!("Back to Seat {own}") })).strong().color(t.seat_edit))
        .fill(Color32::WHITE).stroke(egui::Stroke::new(1.0, t.seat_edit)).corner_radius(5).min_size(egui::vec2(0.0, 24.0));
    if ui.add(back).on_hover_text(l(p, "この PC の Seat の編集に戻る", "Go back to editing this PC's seat")).clicked() { e.layer = None; out.push(Action::ViewSeat(None)); }
}

/// The seat's Screens (ControlView.swift :668): choose, rename (double click), add, delete, and
/// where the chosen one goes.
/// The Screens heading as a band, the same form as the Audio one (Mac #446, Akira 2026-12-08): a large eye on the
/// left (every Screen's window hidden / shown), a bold "Screens" with what it covers, and the all-screens full-screen
/// button at the right end. With one Screen only the words are there (the row's own eye and button do it).
fn screens_band(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, out: &mut Vec<Action>) {
    let multi = v.outputs.len() > 1;
    egui::Frame::new().fill(t.header).corner_radius(CornerRadius::same(t.radius)).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if multi {
                // an eye with a ring while only some are hidden (Mac #419)
                let hidden = v.outputs.iter().filter(|o| o.hidden).count();
                let all = hidden == v.outputs.len();
                let glyph = if all { icon(I_EYE_OFF, 24.0).color(weak(ui)) } else { icon(I_EYE, 24.0).color(if hidden > 0 { t.seat_edit } else { t.text }) };
                let tip = if all { l(p, "すべての Screen の窓が隠れている。押すと全部出す", "All screens' windows are hidden. Press to show them all") }
                    else if hidden > 0 { l(p, "一部の Screen の窓が隠れている。押すと全部出す", "Some screens' windows are hidden. Press to show them all") }
                    else { l(p, "押すと、すべての Screen の窓を隠す（再生と同期は続く）", "Press to hide every screen's window (they keep playing and following)") };
                let eye = ui.add(egui::Button::new(glyph).frame(false).min_size(egui::vec2(30.0, 30.0))).on_hover_text(tip);
                if hidden > 0 && !all {
                    ui.painter().circle_stroke(eye.rect.center(), 13.0, egui::Stroke::new(1.4, t.seat_edit));
                }
                if eye.clicked() {
                    let show = hidden > 0;
                    out.push(Action::HideScreens(v.outputs.iter().filter(|o| o.hidden == show).map(|o| o.id.clone()).collect(), !show));
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(RichText::new("Screens").size(t.body + 4.0).strong()).selectable(false));
                ui.add(egui::Label::new(RichText::new(l(p, "全体（この Seat の全 Screen）", "Whole (all of this seat's Screens)")).small().color(weak(ui))).selectable(false));
            });
            if multi {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // the rows' parent switch: all on / all off, half filled while only some are (Mac #381)
                    let n = v.outputs.iter().filter(|o| o.full).count();
                    let state = if n == v.outputs.len() { 2 } else if n > 0 { 1 } else { 0 };
                    let tip = if state == 2 { l(p, "すべての Screen が全画面。押すと全部やめる", "All screens are full screen. Press to leave full screen on all") }
                        else { l(p, "押すと、すべての Screen を全画面にする（一部だけ全画面のときも全部にする）。同じ Display の Screen は最後の 1 つだけが全画面になる", "Press to make all screens full screen (also when only some are). Of screens on one display only the last becomes full screen") };
                    if full_mark(ui, t, state).on_hover_text(tip).clicked() { out.push(Action::SetAllFull(state != 2)); }
                });
            }
        });
    });
}

fn screen_list(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let chosen = v.shown().map(|o| o.id.clone());
    let other = v.view_seat.is_some();
    // a display's name, also for the one set while it is not connected
    let name = |i: usize| v.displays.get(i).cloned().unwrap_or_else(|| format!("Display {}{}", i + 1, l(p, "（つながっていない）", " (not connected)")));
    let order: Vec<String> = v.outputs.iter().map(|o| o.id.clone()).collect();
    e.screen_picks.picks.retain(|id| order.contains(id));
    if other { e.screen_picks = Picked::default(); }
    // Ctrl+A belongs to this list once it is pressed, until a press elsewhere (Mac #434)
    if let Some(at) = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten()) {
        if !egui::Popup::is_any_open(ui.ctx()) { e.screens_keys = ui.clip_rect().contains(at) && !other; }
    }
    if !other { screens_band(ui, v, p, t, out); ui.add_space(4.0); }
    let mut rows: Vec<(egui::Rect, String)> = vec![];
    for (k, o) in v.outputs.iter().enumerate() {
        let renaming = e.renaming.as_ref().map(|r| r.0 == o.id).unwrap_or(false);
        let here = chosen.as_ref() == Some(&o.id);
        // lit: the chosen row, or each one picked with Ctrl / Shift (Mac #423)
        let lit = e.screen_picks.lit(&o.id, chosen.as_deref());
        let mut typed = None;
        let mut full_at = egui::Rect::NOTHING;
        let mut disp_at = egui::Rect::NOTHING;
        let mut eye_at = egui::Rect::NOTHING;
        let r = row(ui, t, lit, |ui| {
            // its window shown or hidden, at the row's left end (Mac #419)
            if !other {
                let glyph = if o.hidden { icon(I_EYE_OFF, 14.0).color(weak(ui)) } else { icon(I_EYE, 14.0) };
                eye_at = ui.add(egui::Label::new(glyph).selectable(false)).rect.expand(2.0);
            }
            ui.label(icon(I_MONITOR, 14.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // its own full-screen button at the row's end (Mac #381; F still switches the chosen one)
                if !other { full_at = full_mark(ui, t, if o.full { 2 } else { 0 }).rect.expand(3.0); }
                // and the display it is on, a pulldown left of it (Mac #412); another seat's rows only show it
                let words = if other { format!("Display {}", o.display + 1) } else { format!("{}  {I_CARET_DOWN}", name(o.display)) };
                // its place only: the pulldown itself is put over it after the row, so the row does not take its presses
                let ink = if other { None } else { Some(Color32::TRANSPARENT) };
                let mut text = RichText::new(words).small();
                if let Some(c) = ink { text = text.color(c); }
                disp_at = ui.add(egui::Label::new(text).truncate().selectable(false)).rect;
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if renaming { typed = name_field(ui, e, &o.name); }
                    else { ui.add(egui::Label::new(format!("{}  {}", k + 1, o.name)).truncate().selectable(false)); }
                });
            });
        });
        if let Some(name) = typed {
            if name.trim() != o.name && !name.trim().is_empty() { out.push(Action::Edit(Change::RenameScreen { screen: o.id.clone(), name })); }
        }
        rows.push((r.rect, o.id.clone()));
        let at = r.interact_pointer_pos().or_else(|| r.hover_pos());
        let on_full = at.is_some_and(|at| full_at.contains(at));
        if !other {
            // the eye over the row: registered after it, so the press is its own
            let eye = ui.interact(eye_at, ui.id().with(("screen eye", &o.id)), egui::Sense::click())
                .on_hover_text(if o.hidden { l(p, "この Screen の窓は隠れている。押すと出す（再生と同期は続いている）", "This screen's window is hidden. Press to show it (it keeps playing and following)") }
                    else { l(p, "押すと、この Screen の窓を隠す（Screen とレイヤーは消えない。再生と同期は続く）", "Press to hide this screen's window (the screen and its layers stay; it keeps playing and following)") });
            if eye.clicked() { out.push(Action::HideScreens(vec![o.id.clone()], !o.hidden)); }
            // the pulldown over the row's label: put after the row, so the press is its own (Mac #412)
            // a child that takes no room in the list: the row has kept the place
            let mut menu = ui.new_child(egui::UiBuilder::new().max_rect(disp_at.expand2(egui::vec2(6.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            // the row's own ink on a lit (green) row, so the words read there too (Mac #423)
            let ink = if lit { t.select_text } else { ui.visuals().text_color() };
            let plain = ui.visuals().clone();
            { let ui = &mut menu;
                ui.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
                ui.visuals_mut().button_frame = false;
                ui.visuals_mut().override_text_color = Some(ink);
                let wv = &mut ui.visuals_mut().widgets;
                for w in [&mut wv.inactive, &mut wv.hovered, &mut wv.active, &mut wv.open] { w.fg_stroke.color = ink; }
                ui.menu_button(RichText::new(format!("{}  {I_CARET_DOWN}", name(o.display))).small().color(ink), |ui| {
                    // the list itself in the window's own colours, not the row's
                    *ui.visuals_mut() = plain.clone();
                    // the connected ones, and the one set even when it is not there
                    for i in 0..v.displays.len().max(o.display + 1) {
                        if ui.selectable_label(i == o.display, name(i)).clicked() {
                            if i != o.display { out.push(Action::Edit(Change::ScreenDisplay { screen: o.id.clone(), display: i as u64 })); }
                            ui.close();
                        }
                    }
                }).response.on_hover_text(l(p, "この Screen を出すディスプレイ（D キーで次へ）", "The display this screen is on (D: next)"));
            }
        }
        if r.clicked() && on_full { out.push(Action::ScreenFull(o.id.clone(), !o.full)); continue; }
        let r = if on_full { r.on_hover_text(if o.full { l(p, "この Screen は全画面で表示中。押すと全画面をやめる（F）", "This screen is full screen. Press to leave full screen (F)") } else { l(p, "押すと、この Screen を選んだ Display いっぱいに全画面表示する（F）", "Press to show this screen full screen on its display (F)") }) } else { r };
        if r.clicked() || r.secondary_clicked() { e.last_list = None; }
        // Ctrl / Shift: pick several Screens for the right-click menu (Mac #423); the chosen one stays
        let m = ui.input(|i| i.modifiers);
        let picking = r.clicked() && !other && (m.command || m.shift);
        if picking { e.screen_picks = e.screen_picks.click(&o.id, chosen.as_deref(), &order, m.command, m.shift); }
        else if r.clicked() || (r.secondary_clicked() && !e.screen_picks.picks.contains(&o.id)) { e.screen_picks = Picked::default(); }
        if (r.clicked() || r.secondary_clicked()) && !here && !picking && e.screen_picks.picks.is_empty() {
            // another Screen: no Layer is chosen there, also on coming back (Mac #412)
            e.deselect();
            out.push(Action::SelectScreen(o.id.clone()));
        }
        if other { continue; }
        if r.double_clicked() && !renaming && !picking { e.renaming = Some((o.id.clone(), o.name.clone(), true)); }
        let targets = e.screen_picks.target(&o.id, &order);
        if targets.len() > 1 {
            r.context_menu(|ui| screens_menu(ui, v, p, e, out, &targets, &name));
            continue;
        }
        r.context_menu(|ui| {
            // its window and full screen, as for several (Mac #423)
            if ui.button(if o.hidden { l(p, "窓を出す", "Show Window") } else { l(p, "窓を隠す", "Hide Window") }).clicked() { out.push(Action::HideScreens(vec![o.id.clone()], !o.hidden)); ui.close(); }
            if ui.button(if o.full { l(p, "全画面をやめる", "Leave Full Screen") } else { l(p, "全画面にする", "Full Screen") }).clicked() { out.push(Action::ScreenFull(o.id.clone(), !o.full)); ui.close(); }
            ui.separator();
            if ui.button(l(p, "名前を変える", "Rename")).clicked() { e.renaming = Some((o.id.clone(), o.name.clone(), true)); ui.close(); }
            // A copy next to it, or in another seat (Mac #288): layers, folders and Slices with new ids.
            let ids = || (0..1 + o.layers.len() + o.folders.len()).map(|_| edit::new_id()).collect::<Vec<_>>();
            // a follower sees the master's items greyed with why, instead of nothing (Mac #444)
            if ui.add_enabled(v.is_master, egui::Button::new(l(p, "Screen を複製", "Duplicate Screen"))).on_disabled_hover_text(l(p, "マスターで操作します", "Done on the master")).clicked() {
                out.push(Action::Edit(Change::DuplicateScreen { screen: o.id.clone(), seat: None, ids: ids() }));
                ui.close();
            }
            if v.seat_rows.len() > 1 {
                ui.add_enabled_ui(v.is_master, |ui| ui.menu_button(l(p, "別の Seat へ複製（元にも残る）", "Duplicate to Seat (kept here too)"), |ui| {
                    for (_, seat) in v.seat_rows.iter().enumerate().filter(|(k, _)| *k != v.seat_index) {
                        if ui.button(crate::seats::menu_title(seat, None, p.japanese)).clicked() {
                            out.push(Action::Edit(Change::DuplicateScreen { screen: o.id.clone(), seat: Some(seat.id.clone()), ids: ids() }));
                            ui.close();
                        }
                    }
                })).response.on_disabled_hover_text(l(p, "マスターで操作します", "Done on the master"));
            }
            // The master shares a show out: a Screen goes to another seat (Mac #133).
            if v.seat_rows.len() > 1 && v.outputs.len() > 1 {
                ui.add_enabled_ui(v.is_master, |ui| ui.menu_button(l(p, "別の Seat へ移す（元からは無くなる）", "Move to Seat (leaves here)"), |ui| {
                    for (_, seat) in v.seat_rows.iter().enumerate().filter(|(k, _)| *k != v.seat_index) {
                        if ui.button(crate::seats::menu_title(seat, None, p.japanese)).clicked() {
                            e.layer = None;
                            out.push(Action::Edit(Change::MoveScreen { screen: o.id.clone(), seat: seat.id.clone() }));
                            ui.close();
                        }
                    }
                })).response.on_disabled_hover_text(l(p, "マスターで操作します", "Done on the master"));
            }
            if ui.add_enabled(v.outputs.len() > 1, egui::Button::new(l(p, "Screen を消す", "Delete Screen"))).clicked() { remove_screen(p, v, e, out, &o.id); ui.close(); }
        });
    }
    // Display, full screen, adding and removing Screens: this PC's own seat only (Mac #173).
    // The row buttons (add / delete) stay under the rows; the all-screens eye and full-screen button are in the
    // band over them (Mac #446). Another seat is reached by the Seat Map's pencils, and left by the way back.
    if other { ui.horizontal_wrapped(|ui| seat_back(ui, v, p, t, e, out)); return; }
    let seat = v.seats.get(v.seat_index).cloned().unwrap_or_default();
    ui.horizontal(|ui| {
        if tool(ui, I_PLUS, true, l(p, "Screen を足す（別のディスプレイに出すとき）", "Add a screen (for another display)")) {
            // the first display no Screen is on
            let display = (0..v.displays.len()).find(|d| !v.outputs.iter().any(|o| o.display == *d)).unwrap_or(0);
            let id = edit::new_id();
            e.layer = None;
            out.push(Action::Edit(Change::AddScreen { seat, id: id.clone(), name: format!("Screen {}", v.outputs.len() + 1), display: display as u64 }));
            out.push(Action::SelectScreen(id));
        }
        if tool(ui, I_MINUS, v.outputs.len() > 1, l(p, "選んだ Screen を消す…", "Delete the chosen screen")) {
            if let Some(id) = &chosen { remove_screen(p, v, e, out, id); }
        }
    });
    // the empty part under the rows: a click picks none, a drag is a box that picks the rows it touches; Shift / Ctrl
    // keep the ones picked before (Mac #434)
    let (_, below) = ui.allocate_exact_size(egui::vec2(ui.available_width(), (ui.clip_rect().bottom() - ui.cursor().top()).max(END_STRIP)), egui::Sense::click_and_drag());
    if below.clicked() { e.screen_picks = Picked::default(); }
    let now: HashSet<String> = if e.screen_picks.picks.is_empty() { chosen.iter().cloned().collect() } else { e.screen_picks.picks.clone() };
    if let Some(hit) = band(ui, t, &below, &rows, &mut e.screens_band, now) {
        let picks: HashSet<String> = order.iter().filter(|id| hit.contains(*id)).cloned().collect();
        e.screen_picks = Picked { focus: chosen.clone(), picks };
    }
}

/// The right-click menu of several picked Screens (Mac #423): each item acts on all of them.
fn screens_menu(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, ids: &[String], name: &dyn Fn(usize) -> String) {
    let picked: Vec<&OutputView> = v.outputs.iter().filter(|o| ids.contains(&o.id)).collect();
    let n = picked.len();
    ui.label(RichText::new(if p.japanese { format!("{n} 個の Screen") } else { format!("{n} Screens") }).small().color(weak(ui)));
    let all_hidden = picked.iter().all(|o| o.hidden);
    if ui.button(if all_hidden { l(p, "窓を出す", "Show Windows") } else { l(p, "窓を隠す", "Hide Windows") }).clicked() {
        out.push(Action::HideScreens(ids.to_vec(), !all_hidden)); ui.close();
    }
    let all_full = picked.iter().all(|o| o.full);
    if ui.button(if all_full { l(p, "全画面をやめる", "Leave Full Screen") } else { l(p, "全画面にする（同じ Display では最後の 1 つ）", "Full Screen (last one on a display)") }).clicked() {
        for o in &picked { if o.full == all_full { out.push(Action::ScreenFull(o.id.clone(), !all_full)); } }
        ui.close();
    }
    ui.menu_button(l(p, "Display を変える", "Move to Display"), |ui| {
        for i in 0..v.displays.len().max(1) {
            if ui.button(name(i)).clicked() {
                for o in &picked { if o.display != i { out.push(Action::Edit(Change::ScreenDisplay { screen: o.id.clone(), display: i as u64 })); } }
                ui.close();
            }
        }
    });
    ui.separator();
    let ids_for = |o: &OutputView| (0..1 + o.layers.len() + o.folders.len()).map(|_| edit::new_id()).collect::<Vec<_>>();
    if ui.add_enabled(v.is_master, egui::Button::new(l(p, "Screen を複製", "Duplicate Screens"))).on_disabled_hover_text(l(p, "マスターで操作します", "Done on the master")).clicked() {
        for o in &picked { out.push(Action::Edit(Change::DuplicateScreen { screen: o.id.clone(), seat: None, ids: ids_for(o) })); }
        ui.close();
    }
    if v.seat_rows.len() > 1 {
        ui.add_enabled_ui(v.is_master, |ui| ui.menu_button(l(p, "別の Seat へ複製（元にも残る）", "Duplicate to Seat (kept here too)"), |ui| {
            for (_, seat) in v.seat_rows.iter().enumerate().filter(|(k, _)| *k != v.seat_index) {
                if ui.button(crate::seats::menu_title(seat, None, p.japanese)).clicked() {
                    for o in &picked { out.push(Action::Edit(Change::DuplicateScreen { screen: o.id.clone(), seat: Some(seat.id.clone()), ids: ids_for(o) })); }
                    ui.close();
                }
            }
        })).response.on_disabled_hover_text(l(p, "マスターで操作します", "Done on the master"));
        // all of a seat's Screens cannot leave it: one stays
        ui.add_enabled_ui(v.is_master && n < v.outputs.len(), |ui| ui.menu_button(l(p, "別の Seat へ移す（元からは無くなる）", "Move to Seat (leaves here)"), |ui| {
            for (_, seat) in v.seat_rows.iter().enumerate().filter(|(k, _)| *k != v.seat_index) {
                if ui.button(crate::seats::menu_title(seat, None, p.japanese)).clicked() {
                    e.layer = None;
                    for o in &picked { out.push(Action::Edit(Change::MoveScreen { screen: o.id.clone(), seat: seat.id.clone() })); }
                    e.screen_picks = Picked::default();
                    ui.close();
                }
            }
        }));
    }
    let words = if p.japanese { format!("{n} 個の Screen を消す…") } else { format!("Delete {n} Screens…") };
    if ui.add_enabled(n < v.outputs.len(), egui::Button::new(words)).on_disabled_hover_text(l(p, "Screen は 1 つ以上残す", "At least one screen stays")).clicked() {
        e.layer = None;
        let names: Vec<String> = picked.iter().map(|o| o.name.clone()).collect();
        crate::settings::ask(p, e, out, crate::settings::delete_screens(p, &names, ids.to_vec()));
        e.screen_picks = Picked::default();
        ui.close();
    }
}

/// The full-screen switch (Mac #412 FullscreenButton): arrows pointing out in an outlined box = not full screen (press
/// to go), arrows pointing in on a filled box = full screen now (press to leave), a half-strong fill = only some of
/// the screens are (the title's all-screens one). On a chosen (filled) row the colours turn to the row's text
/// colour, or they would melt into the same green.
fn full_mark(ui: &mut Ui, t: &Theme, state: u8) -> egui::Response {
    // one colour whatever the state (Mac #423): the arrows tell it. Large arrows out to the corners = not full screen
    // (press to go); small arrows in to the middle = full screen now; the heading's switch with only some full shows
    // the large ones a little lighter. On a chosen (filled) row everything takes the row's text colour.
    let (rect, r) = ui.allocate_exact_size(egui::vec2(26.0, 20.0), egui::Sense::click());
    let on_row = ui.visuals().override_text_color;
    let line = on_row.unwrap_or_else(|| if r.hovered() { t.text } else { ui.visuals().text_color() });
    let line = if state == 1 { line.gamma_multiply(0.6) } else { line };
    let painter = ui.painter();
    if r.hovered() && on_row.is_none() { painter.rect_filled(rect, 5.0, t.hover.gamma_multiply(0.35)); }
    painter.rect_stroke(rect, 5.0, egui::Stroke::new(1.0, line), egui::StrokeKind::Inside);
    let ink = egui::Stroke::new(1.6, line);
    let c = rect.center();
    let inward = state == 2;
    let (far, near, head) = if inward { (3.4, 0.9, 2.2) } else { (5.5, 1.2, 3.2) };
    for s in [-1.0f32, 1.0] {
        let (out_end, in_end) = (c + egui::vec2(far, far) * s, c + egui::vec2(near, near) * s);
        let (from, tip) = if inward { (out_end, in_end) } else { (in_end, out_end) };
        painter.line_segment([from, tip], ink);
        // the head: two short strokes back from the tip along the axes
        let back = if inward { s } else { -s };
        painter.line_segment([tip, tip + egui::vec2(head * back, 0.0)], ink);
        painter.line_segment([tip, tip + egui::vec2(0.0, head * back)], ink);
    }
    r
}

/// Delete: the row last pressed in the left lists, asked first (AppModel.swift `key`, delete).
fn delete_pressed(v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    // The lists keep the keys: the row chosen by itself after the delete takes the next one (Mac #119).
    match e.last_list {
        Some(List::Layers) => if let Some(id) = e.chosen_layer(v).map(|l| l.id.clone()) {
            let ids = e.layer_picks.target(&id, &layer_order(v, e));
            remove_layers(p, v, e, out, ids)
        },
        Some(List::Footage) => if let Some(id) = e.clip.clone() {
            let ids = e.clip_picks.target(&id, &clip_order(v, e));
            remove_clips(p, v, e, out, ids)
        },
        // The folder alone goes, its layers stay: not asked (Ctrl+Z brings it back).
        Some(List::Folder) => if let (Some(o), Some(folder)) = (v.shown(), e.folder_chosen().map(String::from)) {
            if o.folders.iter().any(|f| f.id == folder) { out.push(Action::Edit(Change::FolderDelete { screen: Some(o.id.clone()), folder })); }
            (e.chosen_folder, e.last_list) = (None, None);
        },
        // The outline pressed last: its picked points go (not the footage row behind it).
        Some(List::PreviewCut) => out.push(Action::CutDelete),
        Some(List::CutPoints) => {
            // the Slice belongs to the chosen layer (Mac #196)
            let owner = e.one_layer(v).filter(|l| l.cut.is_some() && l.cut == e.cuts.selected).map(|l| l.id.clone());
            let shown = owner.and_then(|o| v.clips.iter().find_map(|c| c.cuts.iter().find(|k| Some(&k.id) == e.cuts.selected.as_ref())).map(|k| (o, k)));
            if let (Some((layer, k)), false) = (shown, e.cuts.picks.is_empty()) {
                // the path edited only (Mac #158): the others stay
                let ap = e.cuts.ap.min(k.path_count() - 1);
                let left = cuts::delete_points(&k.viewing(ap), &e.cuts.picks);
                if left.shape.is_empty() { e.cuts.ap = 0; }
                out.push(Action::Edit(Change::SetCut { layer, cut: Box::new(k.merged(ap, left)) }));
                e.cuts.picks.clear();
                e.cuts.picked = None;
            }
        }
        None => {}
    }
}

/// The rows of the Layers and Footage lists, as they are shown.
fn layer_order(v: &View, e: &Edit) -> Vec<String> {
    let Some(o) = v.shown() else { return vec![] };
    let _ = e;
    o.layers.iter().map(|l| l.id.clone()).collect()
}
fn clip_order(v: &View, e: &Edit) -> Vec<String> { lists::order(&v.clips, e.clip_sort, |c| &c.name, |c| c.length).into_iter().map(|k| v.clips[k].id.clone()).collect() }

/// The picked movies (else the chosen one), in the list's order.
fn picked_clips(v: &View, e: &Edit) -> Vec<String> {
    let Some(id) = e.clip.clone() else { return vec![] };
    e.clip_picks.target(&id, &clip_order(v, e)).into_iter().filter(|c| v.clips.iter().any(|k| &k.id == c)).collect()
}

/// A list key (ListCmd) on the list pressed last.
fn list_cmd(v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, cmd: ListCmd) {
    let layers = e.last_list == Some(List::Layers);
    let footage = e.last_list == Some(List::Footage);
    match cmd {
        // Esc: nothing chosen; the list keeps the keys, so Ctrl+A still picks all
        ListCmd::Clear if layers => e.deselect(),
        ListCmd::Clear if footage => (e.clip, e.clip_picks) = (None, Picked::default()),
        ListCmd::Extend(_) | ListCmd::Edge { .. } if layers => {
            let order = layer_order(v, e);
            let chosen = e.chosen_layer(v).map(|l| l.id.clone());
            let next = match cmd { ListCmd::Extend(by) => e.layer_picks.extend(chosen.as_deref(), &order, by), ListCmd::Edge { last, shift } => e.layer_picks.edge(chosen.as_deref(), &order, last, shift), _ => None };
            if let Some(next) = next {
                if next.focus != chosen { out.push(Action::Chosen); }
                (e.layer, e.layer_picks, e.chosen_folder) = (next.focus.clone(), next, None);
            }
        }
        ListCmd::Extend(_) | ListCmd::Edge { .. } if footage => {
            let order = clip_order(v, e);
            let next = match cmd { ListCmd::Extend(by) => e.clip_picks.extend(e.clip.as_deref(), &order, by), ListCmd::Edge { last, shift } => e.clip_picks.edge(e.clip.as_deref(), &order, last, shift), _ => None };
            if let Some(next) = next { (e.clip, e.clip_picks) = (next.focus.clone(), next); }
        }
        ListCmd::Duplicate if layers => { let ids = picked_layers(v, e); if !ids.is_empty() { duplicate_layers(e, out, ids); } }
        ListCmd::Order { front, edge } => {
            let ids = picked_layers(v, e);
            if !ids.is_empty() {
                out.push(Action::Edit(if edge { Change::SendLayers { layers: ids, front } } else { Change::StepLayers { layers: ids, by: if front { 1 } else { -1 } } }));
            }
        }
        ListCmd::Lock { all } => if let Some(o) = v.shown() {
            let (ids, locked) = if all {
                (o.layers.iter().filter(|l| l.locked).map(|l| l.id.clone()).collect::<Vec<_>>(), false)
            } else {
                let ids = picked_layers(v, e);
                let every = o.layers.iter().filter(|l| ids.contains(&l.id)).all(|l| l.locked);
                (ids, !every)
            };
            if !ids.is_empty() { out.push(Action::Edit(Change::Lock { layers: ids, locked })); }
        },
        ListCmd::Rename if layers => if let Some(l) = e.one_layer(v) {
            e.renaming = Some((l.id.clone(), if l.named { l.name.clone() } else { String::new() }, true));
        },
        _ => {}
    }
}

/// ↑ ↓: the row above or below becomes the chosen one (the picks are dropped).
fn step_row(v: &View, e: &mut Edit, by: i32, out: &mut Vec<Action>) {
    match e.last_list {
        Some(List::Layers) => {
            let from = e.chosen_layer(v).map(|l| l.id.clone());
            if let Some(next) = picks::step(&layer_order(v, e), from.as_deref(), by) { e.choose(next); out.push(Action::Chosen); }
        }
        Some(List::Footage) => {
            if let Some(next) = picks::step(&clip_order(v, e), e.clip.as_deref(), by) { (e.clip, e.clip_picks) = (Some(next), Picked::default()); }
        }
        _ => {}
    }
}

/// The row a dragged layer or folder would go to: (layer id, below it, where the line goes).
fn drop_row(rows: &[(egui::Rect, String)], at: egui::Pos2) -> Option<(String, bool, f32)> {
    let (r, id, below) = match rows.iter().find(|(r, _)| at.y < r.bottom()) {
        Some((r, id)) => (r, id, at.y > r.center().y),
        None => { let (r, id) = rows.last()?; (r, id, true) }
    };
    Some((id.clone(), below, if below { r.bottom() + 1.0 } else { r.top() - 1.0 }))
}

/// Deleting a Screen takes its layers and their adjustments: asked first.
fn remove_screen(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, id: &str) {
    if v.outputs.len() < 2 {
        out.push(Action::Notice(l(p, "Screen は 1 つ以上要ります", "At least one screen is needed").into()));
    } else if let Some(o) = v.outputs.iter().find(|o| o.id == id) {
        e.layer = None;
        crate::settings::ask(p, e, out, crate::settings::delete_screen(p, &o.name, id));
    }
}

/// A small button under a list.
fn tool(ui: &mut Ui, glyph: &str, enabled: bool, tip: &str) -> bool {
    ui.add_enabled(enabled, egui::Button::new(icon(glyph, 13.0)).min_size(egui::vec2(24.0, 20.0))).on_hover_text(tip).clicked()
}

/// The buttons under Layers (the Mac's ListBar: add, delete, forward, backward) and duplicate.
/// New Show and Clear This Show (Mac #209, the File menu's and the buttons under Layers): each asks first.
/// New Show: the leftmost button of the top row (Mac #222).
fn new_show_button(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    if ui.add_enabled(!v.busy, egui::Button::new(icon(I_NEW_SHOW, 16.0))).on_hover_text(l(p, "新規ショー…: Footage も Layer もない空のショーにする。いまのショーは控えを保存する（確かめてから）", "New Show…: an empty show, no Footage, no layers; the current show is kept as a copy (asks first)")).clicked() {
        crate::settings::ask(p, e, out, crate::settings::new_show(p));
    }
}

/// Clear Properties (eraser): after Open / Save / Collect in the top row; it clears every seat and screen (Mac #222).
fn clear_show_button(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    if ui.add_enabled(!v.busy, egui::Button::new(icon(I_CLEAR_SHOW, 16.0))).on_hover_text(l(p, "プロパティのクリア…: ショー全体をクリア。全 Seat・全 Screen の Layer・Slice・設定・音をすべて消す（Footage は残る。Ctrl+Z で戻せる）。この Screen だけではありません",
        "Clear Properties…: clear the whole show: every layer, Slice, setting and sound of ALL seats and screens (Footage stays; Ctrl+Z undoes). Not just this screen")).clicked() {
        crate::settings::ask(p, e, out, crate::settings::clear_show(p));
    }
}

fn layer_buttons(ui: &mut Ui, v: &View, p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    let Some(o) = v.shown() else { return };
    let picked: Vec<String> = if e.layer_picks.picks.is_empty() { e.chosen_layer(v).map(|l| l.id.clone()).into_iter().collect() } else { e.layer_picks.picks.iter().cloned().collect() };
    let chosen = e.chosen_layer(v).map(|l| (l.id.clone(), l.number, l.clip_id.clone()));
    // wrapped: a narrow column takes two rows of buttons instead of growing wider
    ui.horizontal_wrapped(|ui| {
        // A new layer shows the movie chosen in Footage, else the first (AppModel.swift addLayer).
        let clip = e.clip.clone().filter(|id| v.clips.iter().any(|c| &c.id == id)).or_else(|| v.clips.first().map(|c| c.id.clone()));
        if tool(ui, I_PLUS, clip.is_some(), l(p, "レイヤーを足す（いちばん手前に。映像は Footage で選んでいるもの、無ければ最初の映像）", "Add a layer (in front, with the clip chosen in Footage, else the first)")) {
            let id = edit::new_id();
            e.choose(id.clone());
            out.push(Action::Edit(Change::AddLayer { screen: o.id.clone(), clip: clip.unwrap_or_default(), id }));
        }
        if tool(ui, I_MINUS, chosen.is_some(), l(p, "選んだレイヤーを消す（Ctrl+Z で戻せる）", "Delete the chosen layer (Ctrl+Z brings it back)")) {
            if let Some(c) = &chosen { remove_layer(p, v, e, out, &c.0); }
        }
        if tool(ui, I_COPY, chosen.is_some(), l(p, "選んだレイヤーを複製（すぐ手前に）", "Duplicate the chosen layer (just in front)")) {
            if let Some(c) = &chosen {
                let id = edit::new_id();
                e.layer = Some(id.clone());
                out.push(Action::Edit(Change::DuplicateLayer { layer: c.0.clone(), id }));
            }
        }
        new_folder_button(ui, p, e, out, Some(&o.id), picked.clone());
        ui.add_space(6.0);
        // number 1 is the front
        let (front, back) = chosen.as_ref().map(|c| (c.1 == 1, c.1 == o.layers.len())).unwrap_or((true, true));
        if tool(ui, I_UP, !front, l(p, "選んだレイヤーを手前へ", "Bring the chosen layer forward")) {
            if let Some(c) = &chosen { out.push(Action::Edit(Change::MoveLayer { layer: c.0.clone(), by: 1 })); }
        }
        if tool(ui, I_DOWN, !back, l(p, "選んだレイヤーを奥へ", "Send the chosen layer backward")) {
            if let Some(c) = &chosen { out.push(Action::Edit(Change::MoveLayer { layer: c.0.clone(), by: -1 })); }
        }
        ui.add_space(6.0);
        // the rows' small pictures on / off (Mac #429)
        let tip = if p.layer_thumbs { l(p, "行の小さな絵（最初のコマ）を隠す", "Hide the rows' small pictures (first frames)") } else { l(p, "行に小さな絵（最初のコマ）を出す", "Show a small picture (first frame) in each row") };
        let on = p.layer_thumbs;
        let text = if on { icon(I_IMAGE, 14.0).color(ui.visuals().selection.bg_fill) } else { icon(I_IMAGE, 14.0) };
        if ui.add(egui::Button::new(text).frame(on).min_size(egui::vec2(21.0, 20.0))).on_hover_text(tip).clicked() { p.layer_thumbs = !on; }
        // and their size beside it (Mac #438): the rows grow with them
        if p.layer_thumbs {
            let mut size = p.layer_thumb_size;
            ui.spacing_mut().slider_width = 64.0;
            let r = ui.add(egui::Slider::new(&mut size, LAYER_THUMB_SIZE.0..=LAYER_THUMB_SIZE.1).show_value(false))
                .on_hover_text(l(p, "行の絵の大きさ（ダブルクリックで元に戻す）", "Row picture size (double-click to reset)"));
            if r.double_clicked() { size = LAYER_THUMB_AUTO; }
            p.layer_thumb_size = size.clamp(LAYER_THUMB_SIZE.0, LAYER_THUMB_SIZE.1);
        }
    });
}

/// The movies of the show as menu items; the one pressed, if any.
/// "Replace Clip" (Mac #168): the movies, and beside them the one under the pointer playing small
/// and silent. Only the source changes; a movie without a Cut leaves the layer with none, said in a line.
fn replace_menu(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, layer: &LayerView) {
    ui.horizontal_top(|ui| {
        let mut hovered = None;
        let chosen = ui.vertical(|ui| {
            ui.set_min_width(200.0);
            let mut chosen = None;
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for c in &v.clips {
                    let r = ui.selectable_label(c.id == layer.clip_id, &c.name);
                    if r.hovered() { hovered = Some(c.id.clone()); }
                    if r.clicked() { chosen = Some(c.id.clone()); }
                }
            });
            chosen
        }).inner;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(224.0, 126.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 2.0, egui::Color32::BLACK);
        match (&hovered, &v.replace_still) {
            (Some(id), Some((of, tex))) if of == id => {
                let size = v.clips.iter().find(|c| &c.id == id).and_then(|c| c.info).map(|(w, h, ..)| (w as f32, h as f32)).unwrap_or((16.0, 9.0));
                let s = (rect.width() / size.0.max(1.0)).min(rect.height() / size.1.max(1.0));
                let fit = egui::Rect::from_center_size(rect.center(), egui::vec2(size.0 * s, size.1 * s));
                ui.painter().image(*tex, fit, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            (Some(_), _) => {}
            _ => {
                let words = l(p, "映像に重ねると、ここに小さく再生", "Point at a clip to preview it here");
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, words, egui::FontId::proportional(11.0), weak(ui));
            }
        }
        e.replace_hover = hovered;
        if let Some(c) = chosen {
            if c != layer.clip_id {
                out.push(Action::Edit(Change::LayerClip { layer: layer.id.clone(), clip: c.clone() }));
            }
            e.replace_hover = None;
            ui.close();
        }
    });
}

fn remove_layers(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, ids: Vec<String>) {
    // Locked layers are not deleted (Mac #389): unlock them first.
    let locked = |id: &String| v.shown().is_some_and(|o| o.layers.iter().any(|l| &l.id == id && l.locked));
    let some = !ids.is_empty();
    let ids: Vec<String> = ids.into_iter().filter(|id| !locked(id)).collect();
    if ids.is_empty() {
        if some { out.push(Action::Notice(l(p, "ロック中のレイヤーは消せません（鍵を外してください）", "Locked layers cannot be deleted (unlock them first)").into())); }
        return;
    }
    let names = ids.iter().filter_map(|id| v.shown().and_then(|o| o.layers.iter().find(|l| &l.id == id)).map(|l| l.name.clone())).collect::<Vec<_>>();
    crate::settings::ask(p, e, out, crate::settings::delete_layers(p, &names, ids));
}

fn remove_layer(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, id: &str) {
    let ids = e.layer_picks.target(id, &layer_order(v, e));
    remove_layers(p, v, e, out, ids);
}

/// Removing movies takes the layers that show them with them, on every seat: asked first.
fn remove_clips(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, ids: Vec<String>) {
    let names = ids.iter().filter_map(|id| v.clips.iter().find(|c| &c.id == id).map(|c| c.name.clone())).collect::<Vec<_>>();
    crate::settings::ask(p, e, out, crate::settings::remove_clips(p, &names, ids));
}

fn remove_clip(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, id: &str) {
    let ids = e.clip_picks.target(id, &clip_order(v, e));
    remove_clips(p, v, e, out, ids);
}


fn clip_buttons(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        let picked: Vec<String> = if e.clip_picks.picks.is_empty() { e.clip.clone().into_iter().collect() } else { e.clip_picks.picks.iter().cloned().collect() };
        new_folder_button(ui, p, e, out, None, picked);
        if tool(ui, I_PLUS, !v.busy, l(p, "映像を足す…（ファイルを選ぶ。Footage に入る。Layers へは右クリックかドラッグで）", "Add clips… (into Footage; put them in Layers by right-click or drag)")) { out.push(Action::AddClips); }
        let chosen = e.clip.clone().filter(|id| v.clips.iter().any(|c| &c.id == id));
        if tool(ui, I_SWAP, !v.busy && chosen.is_some(), l(p, "選んだ映像を別のファイルに差し替える…", "Replace the chosen clip's file…")) {
            if let Some(id) = &chosen { out.push(Action::ReplaceClip(id.clone())); }
        }
        if tool(ui, I_MINUS, chosen.is_some(), l(p, "選んだ映像をショーから外す…（ファイルは消さない）", "Remove the chosen clip from the show (the file is kept)")) {
            if let Some(id) = &chosen { remove_clip(p, v, e, out, id); }
        }
    });
}

/// Layers (`footage` false) or Footage: the area's tab row is drawn by `area_tabs`.
fn left(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, footage: bool) {
    egui::ScrollArea::vertical().id_salt(if footage { "footage area" } else { "layers area" }).auto_shrink(false).show(ui, |ui| {
        if !footage {
            section_tagged(ui, t, e, "layers", "Layers", v.view_seat.as_ref().map(|s| s.1.as_str()), |ui, e| {
                let Some(o) = v.shown() else { return };
                if o.layers.is_empty() { ui.label(RichText::new(l(p, "レイヤーがありません", "No layers")).color(weak(ui))); layer_buttons(ui, v, p, e, out); return; }
                let (mut column, list) = (p.duration_col, ui.available_width());
                column_header(ui, p, t, None, &mut column, duration_width(p.duration_col, list));
                p.duration_col = column;
                let column = duration_width(column, list);
                let chosen = e.chosen_layer(v).map(|l| l.id.clone());
                // Front first; the rows carry no numbers (Mac #140), the order itself is unchanged.
                let mut rows: Vec<(egui::Rect, String)> = vec![];
                let mut folder_rects: Vec<(egui::Rect, String)> = vec![];
                let order = layer_order(v, e);
                let shown_order: Vec<usize> = (0..o.layers.len()).collect();
                let steps = crate::folders::plan(&shown_order, |i| o.layers[i].folder.clone(), &o.folders);
                for step in steps {
                    let (k, inside) = match step {
                        crate::folders::Step::Folder(fi, count) => {
                            let f = &o.folders[fi];
                            let members: Vec<&LayerView> = o.layers.iter().filter(|l| l.folder.as_deref() == Some(f.id.as_str())).collect();
                            let all_hidden = count > 0 && members.iter().all(|l| !l.visible);
                            if let Some(rect) = folder_row(ui, p, t, e, out, Some(&o.id), f, count, Some(all_hidden)) { folder_rects.push((rect, f.id.clone())); }
                            continue;
                        }
                        crate::folders::Step::Item(k, inside) => (k, inside),
                    };
                    let layer = &o.layers[k];
                    let renaming = e.renaming.as_ref().map(|r| r.0 == layer.id).unwrap_or(false);
                    let mut typed = None;
                    let mut eye = egui::Rect::NOTHING;
                    let mut speaker = egui::Rect::NOTHING;
                    let mut lock = egui::Rect::NOTHING;
                    let sound_on = v.sounds.iter().any(|s| s.clip == layer.clip_id && s.on);
                    let mut mark = egui::Rect::NOTHING;
                    let lit = e.layer_picks.lit(&layer.id, chosen.as_deref());
                    // It shows a Cut: the picture is only that part of the movie.
                    let cut = shows_cut(v, layer);
                    let r = row(ui, t, lit, |ui| {
                        // the eye first, in one column whatever the folder (Mac #146); only the name is indented
                        eye = ui.add(egui::Label::new(icon(if layer.visible { I_EYE } else { I_EYE_OFF }, 14.0)).selectable(false)).rect.expand(3.0);
                        // the layer's sound next to the eye (After Effects' audio column, Mac #402): the same as its row in Audio
                        let glyph = icon(if sound_on { I_SPEAKER } else { I_MUTE }, 13.0);
                        speaker = ui.add(egui::Label::new(if sound_on { glyph } else { glyph.color(weak(ui)) }).selectable(false)).rect.expand(2.0);
                        // the lock next to the sound (Illustrator's layer panel; Mac #389): not picked, moved or deleted in the preview
                        let glyph = icon(if layer.locked { I_LOCK } else { I_LOCK_OPEN }, 13.0);
                        lock = ui.add(egui::Label::new(if layer.locked { glyph } else { glyph.color(weak(ui).gamma_multiply(0.6)) }).selectable(false)).rect.expand(2.0);
                        if inside { ui.add_space(14.0); }
                        // the movie's first frame, 24 high, before the name (Mac #429); not read while playing
                        if p.layer_thumbs { layer_thumb(ui, v, &layer.clip_id, p.layer_thumb_size); }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            length_text(ui, layer.length, column, v.loop_clip.as_ref() == Some(&layer.clip_id), p.japanese);
                            if layer.opacity < 1.0 { ui.label(RichText::new(format!("{:.0}%", layer.opacity * 100.0)).small()); }
                            // on the chosen row in the row's own ink (the accent on the accent would vanish)
                            // only the mark: the row has one name, the layer's (Mac #103)
                            if cut {
                                let text = RichText::new(I_SCISSORS).small();
                                mark = ui.add(egui::Label::new(if lit { text } else { text.color(t.select) }).selectable(false)).rect.expand(3.0);
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                if renaming {
                                    typed = name_field(ui, e, &layer.clip);
                                } else {
                                    let tip = if layer.named { format!("{} — {}", layer.name, layer.clip) } else { layer.name.clone() };
                                    ui.add(egui::Label::new(&layer.name).truncate().selectable(false).show_tooltip_when_elided(false)).on_hover_text(tip);
                                }
                            });
                        });
                    });
                    if let Some(name) = typed {
                        let now = if layer.named { layer.name.as_str() } else { "" };
                        if name.trim() != now { out.push(Action::Edit(Change::RenameLayer { layer: layer.id.clone(), name })); }
                    }
                    rows.push((r.rect, layer.id.clone()));
                    // A drag from anywhere on the row moves the layer.
                    let r = r.interact(egui::Sense::click_and_drag());
                    // A hand over the row where it can be grabbed (open; closed while dragging; Akira 2026-12-03).
                    if !renaming {
                        if r.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing); }
                        else if r.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); }
                    }
                    // A drag begun on the eye runs down the eyes: each row it passes takes the first row's new state
                    // (Mac #166); begun anywhere else it moves the row.
                    let from_eye = ui.input(|i| i.pointer.press_origin()).is_some_and(|at| eye.contains(at));
                    let on_speaker = r.interact_pointer_pos().or_else(|| r.hover_pos()).is_some_and(|at| speaker.contains(at));
                    let on_lock = r.interact_pointer_pos().or_else(|| r.hover_pos()).is_some_and(|at| lock.contains(at));
                    if r.drag_started() && !renaming && from_eye {
                        e.eye_swipe = Some((!layer.visible, HashSet::from([layer.id.clone()])));
                        out.push(Action::Edit(Change::Visible { layer: layer.id.clone(), on: !layer.visible }));
                    } else if r.drag_started() && !renaming { e.dragging = Some(Dragged::Layer(layer.id.clone())); e.layer = Some(layer.id.clone()); }
                    if let Some((on, done)) = e.eye_swipe.as_mut() {
                        let at = ui.input(|i| i.pointer.latest_pos());
                        if at.is_some_and(|at| at.y >= r.rect.top() && at.y < r.rect.bottom()) && !done.contains(&layer.id) {
                            done.insert(layer.id.clone());
                            if layer.visible != *on { out.push(Action::Edit(Change::Visible { layer: layer.id.clone(), on: *on })); }
                        }
                    }
                    // The row takes the pointer, so it says what the mark under it is.
                    let r = if r.hover_pos().is_some_and(|at| mark.contains(at)) { r.on_hover_text(cut_words(p)) } else { r };
                    let r = if r.hover_pos().is_some_and(|at| lock.contains(at)) {
                        r.on_hover_text(if layer.locked { l(p, "ロック中（押すと外す）。プレビューでは選べず・動かせず・消えない。一覧からは選べる。Ctrl+Alt+L で全部外す", "Locked (click to unlock). Not picked, moved or deleted in the preview; still picked in this list. Ctrl+Alt+L unlocks all") }
                                        else { l(p, "押すとロック（プレビューで選べず・動かせず・消えなくなる。Ctrl+L）", "Click to lock (not picked, moved or deleted in the preview; Ctrl+L)") })
                    } else { r };
                    // The row takes the presses; one on the eye shows or hides, anywhere else chooses.
                    let on_eye = r.interact_pointer_pos().or_else(|| r.hover_pos()).map(|at| eye.contains(at)).unwrap_or(false);
                    if r.clicked() && on_eye && ui.input(|i| i.modifiers.alt) {
                        // Alt: only this layer is shown; Alt-click on it again brings back what was shown (Mac #394)
                        if let Some(change) = solo_change(o, e, &layer.id) {
                            if v.playing {
                                crate::settings::ask(p, e, out, crate::settings::Question { kind: None,
                                    title: l(p, "このレイヤーだけを見せますか？", "Show only this layer?").into(),
                                    detail: l(p, "再生中です。ほかのレイヤーは Screen から消えます（もう一度 Alt で目を押すと元に戻ります）。", "It is playing. The other layers disappear from the Screens (Alt-click the eye again to bring them back).").into(),
                                    ok: l(p, "見せる", "Show Only This").into(), then: Action::Edit(change), never_again: false, cancel_first: false });
                            } else { out.push(Action::Edit(change)); }
                        }
                    }
                    else if r.clicked() && on_eye { out.push(Action::Edit(Change::Visible { layer: layer.id.clone(), on: !layer.visible })); }
                    else if r.clicked() && on_speaker { out.push(Action::Sound { clip: layer.clip_id.clone(), on: Some(!sound_on), volume: None, device: None }); }
                    else if r.clicked() && on_lock { out.push(Action::Edit(Change::Lock { layers: vec![layer.id.clone()], locked: !layer.locked })); }
                    else if r.clicked() {
                        let m = ui.input(|i| i.modifiers);
                        let next = e.layer_picks.click(&layer.id, chosen.as_deref(), &order, m.command, m.shift);
                        if next.focus != chosen { out.push(Action::Chosen); }
                        e.layer = next.focus.clone();
                        e.layer_picks = next;
                        e.last_list = Some(List::Layers);
                    } else if r.secondary_clicked() {
                        // a row not among the picked ones: the menu is for it alone
                        if !e.layer_picks.picks.contains(&layer.id) {
                            if chosen.as_ref() != Some(&layer.id) { out.push(Action::Chosen); }
                            e.choose(layer.id.clone());
                        }
                        e.last_list = Some(List::Layers);
                    }
                    if r.double_clicked() && !on_eye && !on_speaker && !renaming {
                        e.renaming = Some((layer.id.clone(), if layer.named { layer.name.clone() } else { String::new() }, true));
                    }
                    let r = if on_eye { r.on_hover_text(if layer.visible { l(p, "見えている（押すと隠す）", "Visible (click to hide)") } else { l(p, "隠している（押すと見せる）", "Hidden (click to show)") }) } else { r };
                    let r = if on_speaker { r.on_hover_text(if sound_on { l(p, "音が出る（押すと消す。Audio タブと同じ。同じ映像のレイヤーは 1 つの音を共有）", "Sound on (click to mute; the same as the Audio tab. Layers of one movie share one sound)") }
                        else { l(p, "音は出ない（押すと出す。この PC の音も入る）", "Sound off (click to turn on; this PC's sound is switched on too)") }) } else { r };
                    r.context_menu(|ui| layer_menu(ui, v, p, e, out, layer, chosen.as_deref()));

                }
                // The end of the list: dropped here (or lower), to the very back, in no folder (Mac #132).
                let (end, below) = ui.allocate_exact_size(egui::vec2(ui.available_width(), END_STRIP), egui::Sense::click_and_drag());
                // a click on the empty part under the rows chooses nothing (Mac #176)
                if below.clicked() && e.dragging.is_none() { e.deselect(); e.last_list = None; }
                // a drag from there: a box that picks the rows it touches (Mac #192)
                let now = if e.layer_picks.picks.is_empty() { chosen.iter().filter(|c| !c.is_empty()).cloned().collect() } else { e.layer_picks.picks.clone() };
                if let Some(hit) = band(ui, t, &below, &rows, &mut e.band_base, now) {
                    let ordered: Vec<String> = order.iter().filter(|id| hit.contains(*id)).cloned().collect();
                    match ordered.first() {
                        Some(first) => {
                            if chosen.as_deref() != Some(first.as_str()) { out.push(Action::Chosen); }
                            e.chosen_folder = None;
                            e.layer = Some(first.clone());
                            e.layer_picks = Picked { focus: Some(first.clone()), picks: if ordered.len() > 1 { ordered.iter().cloned().collect() } else { HashSet::new() } };
                        }
                        None => e.deselect(),
                    }
                    e.last_list = Some(List::Layers);
                }
                if let Some(drag) = e.dragging.clone() {
                    let pointer = ui.input(|i| i.pointer.latest_pos());
                    // only inside the left column: let go elsewhere and nothing moves
                    let pointer = pointer.filter(|at| e.left_rect.map(|r| r.x_range().contains(at.x)).unwrap_or(true));
                    // over a folder's row: (its rectangle, its id)
                    let over = pointer.and_then(|at| folder_rects.iter().find(|(r, _)| r.contains(at)).cloned());
                    // on the upper part of a folder's row a layer goes just above the folder, outside it
                    let above = match (&drag, &over, pointer) {
                        (Dragged::Layer(_), Some((r, f)), Some(at)) if at.y < r.top() + r.height() * 0.3 => Some((f.clone(), r.top() - 1.0)),
                        _ => None,
                    };
                    let back = over.is_none() && pointer.is_some_and(|at| at.y >= end.top());
                    let to = match (&drag, &over) {
                        // a folder on a folder's row goes above that folder
                        (Dragged::Folder(_), Some((r, f))) => o.layers.iter().find(|l| l.folder.as_ref() == Some(f)).map(|l| (l.id.clone(), false, r.top() - 1.0)),
                        // a layer on a folder's row goes into it: no line
                        (Dragged::Layer(_), Some(_)) => None,
                        (_, None) if !back => pointer.and_then(|at| drop_row(&rows, at)),
                        _ => None,
                    };
                    let line = to.as_ref().map(|t| t.2).or(above.as_ref().map(|a| a.1)).or(back.then_some(end.top() + 1.0));
                    if let Some(y) = line { ui.painter().hline(end.x_range(), y, egui::Stroke::new(3.0, DROP_LINE)); }
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if !ui.input(|i| i.pointer.primary_down()) {
                        e.dragging = None;
                        let shown: Vec<(String, String)> = o.layers.iter().map(|l| (l.id.clone(), l.folder.clone().unwrap_or_default())).collect();
                        match drag {
                            // out of the folders (above one, or to the back), or into one, with the picked ones
                            Dragged::Layer(id) => if over.is_some() || back {
                                let items: Vec<String> = if e.layer_picks.picks.contains(&id) { e.layer_picks.picks.iter().cloned().collect() } else { vec![id] };
                                let screen = o.id.clone();
                                if let (Some((_, folder)), None) = (&over, &above) {
                                    out.push(Action::Edit(Change::FolderMove { screen: Some(screen), items, folder: Some(folder.clone()) }));
                                } else {
                                    let above = above.map(|a| a.0);
                                    if crate::folders::drop_out(&shown, &items, above.as_deref()).is_some() { out.push(Action::Edit(Change::DropOut { screen, layers: items, above })); }
                                }
                            } else if let Some((target, below, _)) = to {
                                if crate::folders::drop_layer(&shown, &id, &target, below).is_some() { out.push(Action::Edit(Change::DropLayer { layer: id, target, below })); }
                            },
                            Dragged::Folder(folder) => if back {
                                if crate::folders::folder_to_back(&shown, &folder).is_some() { out.push(Action::Edit(Change::FolderToBack { screen: o.id.clone(), folder })); }
                            } else if let Some((target, below, _)) = to {
                                if crate::folders::drop_folder(&shown, &folder, &target, below).is_some() { out.push(Action::Edit(Change::DropFolder { folder, target, below })); }
                            },
                        }
                    }
                }                layer_buttons(ui, v, p, e, out);
            });
            if let Some(id) = e.one_layer(v).map(|l| l.clip_id.clone()) { clip_details(ui, v, p, t, e, out, &id); }
        } else {
            section(ui, t, e, "footage", l(p, "Footage（全素材の置き場）", "Footage (every movie)"), |ui, e| {
                ui.add(egui::Label::new(RichText::new(l(p, "ショー全体の素材。取り込み・情報・配布。再生する配置と編集は Layers で。",
                    "Every movie of the show: import, info, distribution. What plays, and editing, is in Layers.")).small().color(weak(ui))).wrap());
                footage_view_bar(ui, p, t, e);
                // nothing yet: the sample movies in one press, said what they are (Mac #442)
                if v.clips.is_empty() {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(l(p, "まだ映像がありません。動きを試すための練習用の映像（番号と時間が入った 4 本）を Footage に入れられます。レイヤーは作りません。",
                        "No movies yet. Practice movies (four, showing their number and time) can go into Footage to try things out. No layer is made.")).small()).wrap());
                    if ui.add_enabled(!v.busy, egui::Button::new(l(p, "練習用の映像を読み込む", "Load Sample Movies"))).clicked() { out.push(Action::AddSamples); }
                    ui.add_space(6.0);
                }
                let order = clip_order(v, e);
                let mut clip_rects: Vec<(egui::Rect, String)> = vec![];
                let mut folder_rects: Vec<(egui::Rect, String)> = vec![];
                let mut ground: Option<egui::Response> = None;
                if p.footage_icons {
                    ground = Some(footage_icons(ui, v, p, t, e, out, &order, &mut clip_rects));
                } else {
                let (mut column, list) = (p.duration_col, ui.available_width());
                column_header(ui, p, t, Some(&mut e.clip_sort), &mut column, duration_width(p.duration_col, list));
                p.duration_col = column;
                let column = duration_width(column, list);
                let shown_order = lists::order(&v.clips, e.clip_sort, |c| &c.name, |c| c.length);
                let steps = crate::folders::plan(&shown_order, |i| v.clips[i].folder.clone(), &v.footage_folders);
                for step in steps {
                    let (k, inside) = match step {
                        crate::folders::Step::Folder(fi, count) => {
                            let f = &v.footage_folders[fi];
                            if let Some(rect) = folder_row(ui, p, t, e, out, None, f, count, None) { folder_rects.push((rect, f.id.clone())); }
                            continue;
                        }
                        crate::folders::Step::Item(k, inside) => (k, inside),
                    };
                    let c = &v.clips[k];
                    let r = row(ui, t, e.clip_picks.lit(&c.id, e.clip.as_deref()), |ui| {
                        if inside { ui.add_space(14.0); }
                        ui.add(egui::Label::new(icon(I_FILM, 14.0)).selectable(false));
                        if c.broken { crate::warnhelp::warning(ui, RichText::new(l(p, "⚠ 開けない", "⚠ can't open")).color(t.bad), "can't open", t.bad, p.japanese); }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            length_text(ui, c.length, column, false, p.japanese);   // the loop mark is the Layers rows' only (Mac #161)
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(&c.name).truncate().selectable(false).show_tooltip_when_elided(false)).on_hover_text(&c.path);
                            });
                        });
                    });
                    clip_rects.push((r.rect, c.id.clone()));
                    clip_pressed(ui, v, p, e, out, c, r, &order);
                }
                }
                // A movie dragged and let go: over a folder's row it goes in; over a movie, into that
                // movie's folder (or out of folders).
                if let Some(id) = e.clip_dragging.clone() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if !ui.input(|i| i.pointer.primary_down()) {
                        e.clip_dragging = None;
                        let pos = ui.input(|i| i.pointer.latest_pos());
                        if let (Some(at), Some(pic)) = (pos, e.preview_picture.filter(|r| pos.is_some_and(|q| r.contains(q)))) {
                            drop_on_preview(p, v, e, out, &id, pic, at);
                        } else if let Some(at) = pos {
                            let target = folder_rects.iter().find(|(r, _)| r.contains(at)).map(|(_, f)| Some(f.clone()))
                                .or_else(|| clip_rects.iter().find(|(r, _)| r.contains(at)).map(|(_, cid)| v.clips.iter().find(|c| &c.id == cid).and_then(|c| c.folder.clone())));
                            if let Some(folder) = target {
                                let items = if e.clip_picks.picks.contains(&id) { e.clip_picks.picks.iter().cloned().collect() } else { vec![id.clone()] };
                                out.push(Action::Edit(Change::FolderMove { screen: None, items, folder }));
                            }
                        }
                    }
                }
                // a click on the empty part under the rows chooses nothing (Mac #176)
                let (_, below) = ui.allocate_exact_size(egui::vec2(ui.available_width(), END_STRIP), egui::Sense::click_and_drag());
                // with icons, the grid's empty places too (Mac #440)
                let below = match ground { Some(g) if g.clicked() || g.dragged() => g, _ => below };
                if below.clicked() && e.clip_dragging.is_none() { (e.clip, e.clip_picks, e.last_list) = (None, Picked::default(), None); }
                // a drag from there: a box that picks the rows it touches (Mac #192)
                let now = if e.clip_picks.picks.is_empty() { e.clip.iter().cloned().collect() } else { e.clip_picks.picks.clone() };
                if let Some(hit) = band(ui, t, &below, &clip_rects, &mut e.band_base, now) {
                    let ordered: Vec<String> = order.iter().filter(|id| hit.contains(*id)).cloned().collect();
                    e.clip = ordered.first().cloned();
                    e.clip_picks = Picked { focus: e.clip.clone(), picks: if ordered.len() > 1 { ordered.iter().cloned().collect() } else { HashSet::new() } };
                    e.last_list = Some(List::Footage);
                }
                clip_buttons(ui, v, p, e, out);
            });
            // two or more movies picked: no details (Mac #223)
            if let Some(id) = e.clip.clone().filter(|_| e.clip_picks.picks.len() < 2) { clip_details(ui, v, p, t, e, out, &id); }
        }
    });
}

/// The picked layers (else the chosen one), front first.
/// A movie's row or icon pressed: picks as the list does (Ctrl / Shift), a drag carries it, right-click its menu.
fn clip_pressed(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, c: &ClipView, r: egui::Response, order: &[String]) {
    let r = r.interact(egui::Sense::click_and_drag());
    if r.drag_started() { e.clip_dragging = Some(c.id.clone()); e.clip = Some(c.id.clone()); }
    if r.clicked() {
        let m = ui.input(|i| i.modifiers);
        let next = e.clip_picks.click(&c.id, e.clip.as_deref(), order, m.command, m.shift);
        e.clip = next.focus.clone();
        e.clip_picks = next;
        e.last_list = Some(List::Footage);
    } else if r.secondary_clicked() {
        if !e.clip_picks.picks.contains(&c.id) { (e.clip, e.clip_picks) = (Some(c.id.clone()), Picked::default()); }
        e.last_list = Some(List::Footage);
    }
    r.context_menu(|ui| footage_menu(ui, v, p, e, out, c));
}

const I_LIST: &str = "\u{e2f2}";
const I_ICONS: &str = "\u{e464}";
/// Phosphor "image": the Layers rows' pictures switch (Mac #429)
const I_IMAGE: &str = "\u{e2ca}";

/// Over the Footage: list or icons (Mac #424); with icons also their size and the order.
fn footage_view_bar(ui: &mut Ui, p: &mut Prefs, t: &Theme, e: &mut Edit) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if bar_icon(ui, t, I_LIST, !p.footage_icons, true, l(p, "リストで表示", "Show as a list")) { p.footage_icons = false; }
        if bar_icon(ui, t, I_ICONS, p.footage_icons, true, l(p, "アイコンで表示（最初のコマ）", "Show as icons (first frames)")) { p.footage_icons = true; }
        if !p.footage_icons { return; }
        ui.add_space(6.0);
        let mut size = p.icon_size;
        ui.spacing_mut().slider_width = 80.0;
        let r = ui.add(egui::Slider::new(&mut size, ICON_SIZE.0..=ICON_SIZE.1).show_value(false))
            .on_hover_text(l(p, "アイコンの大きさ（ダブルクリックで元に戻す）", "Icon size (double-click to reset)"));
        if r.double_clicked() { size = ICON_SIZE_AUTO; }
        p.icon_size = size.clamp(ICON_SIZE.0, ICON_SIZE.1);
        ui.add_space(6.0);
        let words = match e.clip_sort { Some(s) if s.key == lists::Key::Length => l(p, "長さ順", "By Duration"), Some(_) => l(p, "名前順", "By Name"), None => l(p, "元の順", "Show Order") };
        ui.menu_button(format!("{words}  {I_CARET_DOWN}"), |ui| {
            for (key, name) in [(None, l(p, "元の順", "Show Order")), (Some(lists::Key::Name), l(p, "名前順", "By Name")), (Some(lists::Key::Length), l(p, "長さ順", "By Duration"))] {
                let on = e.clip_sort.map(|s| s.key) == key;
                if ui.selectable_label(on, name).clicked() { e.clip_sort = key.map(|key| lists::Sort { key, ascending: true }); ui.close(); }
            }
        }).response.on_hover_text(l(p, "アイコンの並べ方", "Icon order"));
    });
}

/// The Footage as a grid of first-frame icons (Mac #424): picking, dragging, the menu and Delete as in the list.
/// A Layers row's small picture: the first frame of its movie in a 16:9 box, 24 high at first (Mac #429, #438).
fn layer_thumb(ui: &mut Ui, v: &View, clip: &str, high: f32) {
    let (room, _) = ui.allocate_exact_size(layer_thumb_box(high), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(room, 2.0, Color32::BLACK);
    match v.thumbs.get(clip) {
        Some((tex, [w, h])) if *w > 0.0 && *h > 0.0 => {
            let k = (room.width() / w).min(room.height() / h);
            let at = egui::Rect::from_center_size(room.center(), egui::vec2(w * k, h * k));
            painter.image(*tex, at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        _ => { painter.text(room.center(), egui::Align2::CENTER_CENTER, I_FILM, egui::FontId::proportional(11.0), Color32::from_gray(140)); }
    }
}
/// A row picture's box: 16:9, `high` tall (Mac #438).
pub fn layer_thumb_box(high: f32) -> egui::Vec2 { let h = high.clamp(LAYER_THUMB_SIZE.0, LAYER_THUMB_SIZE.1); egui::vec2((h * 16.0 / 9.0).round(), h) }

fn footage_icons(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, order: &[String], rects: &mut Vec<(egui::Rect, String)>) -> egui::Response {
    let side = p.icon_size;
    let (pic_h, label_h, gap) = (side * 9.0 / 16.0, 16.0, 6.0);
    let cols = (((ui.available_width() + gap) / (side + gap)).floor() as usize).max(1);
    // the grid's empty places (right of the last icon of a row, between them) are the list's empty part too: put
    // under the icons first, so the icons keep their own presses (Mac #440)
    let rows = order.len().div_ceil(cols).max(1) as f32;
    let high = rows * (pic_h + label_h + 4.0 + gap + 2.0 * ui.spacing().item_spacing.y);
    let ground = ui.interact(egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), high)), ui.id().with("footage icons ground"), egui::Sense::click_and_drag());
    for chunk in order.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for id in chunk {
                let Some(c) = v.clips.iter().find(|c| &c.id == id) else { continue };
                let (rect, r) = ui.allocate_exact_size(egui::vec2(side, pic_h + label_h + 4.0), egui::Sense::click());
                let lit = e.clip_picks.lit(&c.id, e.clip.as_deref());
                let painter = ui.painter();
                if lit { painter.rect_filled(rect.expand(2.0), t.radius as f32, t.select); }
                let room = egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 2.0), egui::vec2(side, pic_h));
                painter.rect_filled(room, 3.0, Color32::BLACK);
                match v.thumbs.get(&c.id) {
                    Some((tex, [w, h])) if *w > 0.0 && *h > 0.0 => {
                        let k = (room.width() / w).min(room.height() / h);
                        let at = egui::Rect::from_center_size(room.center(), egui::vec2(w * k, h * k));
                        painter.image(*tex, at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    _ => { painter.text(room.center(), egui::Align2::CENTER_CENTER, if c.broken { "⚠" } else { I_FILM }, egui::FontId::proportional(18.0), Color32::from_gray(140)); }
                }
                let ink = if lit { t.select_text } else { ui.visuals().text_color() };
                let name = egui::WidgetText::from(RichText::new(&c.name).small().color(ink)).into_galley(ui, Some(egui::TextWrapMode::Truncate), side, egui::TextStyle::Small);
                ui.painter().galley(egui::pos2(rect.center().x - name.size().x / 2.0, room.bottom() + 2.0), name, ink);
                rects.push((rect, c.id.clone()));
                let r = r.on_hover_text(format!("{}\n{}", c.name, crate::timefmt::time_string(c.length)));
                clip_pressed(ui, v, p, e, out, c, r, order);
            }
        });
        ui.add_space(gap);
    }
    ground
}

/// Alt-click on `id`'s eye (Mac #394): only it is shown (what was shown is remembered), or, while it is shown alone
/// after such a click, what was shown before comes back (layers added since stay as they are).
fn solo_change(o: &OutputView, e: &mut Edit, id: &str) -> Option<Change> {
    let alone = o.layers.iter().all(|l| l.visible == (l.id == id));
    let back = match &e.solo { Some((s, l, before)) if *s == o.id && l == id && alone => Some(before.clone()), _ => None };
    let set: Vec<(String, bool)> = match back {
        Some(before) => {
            e.solo = None;
            before.into_iter().filter(|(l, on)| o.layers.iter().any(|x| &x.id == l && x.visible != *on)).collect()
        }
        None => {
            if !alone { e.solo = Some((o.id.clone(), id.to_string(), o.layers.iter().map(|l| (l.id.clone(), l.visible)).collect())); }
            o.layers.iter().filter(|l| l.visible != (l.id == id)).map(|l| (l.id.clone(), l.id == id)).collect()
        }
    };
    (!set.is_empty()).then_some(Change::Visibility { layers: set })
}

fn picked_layers(v: &View, e: &Edit) -> Vec<String> {
    let chosen = e.chosen_layer(v).map(|l| l.id.clone());
    v.shown().map(|o| o.layers.iter().filter(|l| if e.layer_picks.picks.is_empty() { chosen.as_ref() == Some(&l.id) } else { e.layer_picks.picks.contains(&l.id) })
        .map(|l| l.id.clone()).collect()).unwrap_or_default()
}

/// Duplicates `ids` (each copy just in front of its layer, its Slice copied) as one step; the copies are picked.
fn duplicate_layers(e: &mut Edit, out: &mut Vec<Action>, ids: Vec<String>) {
    let pairs: Vec<(String, String)> = ids.into_iter().map(|id| (id, edit::new_id())).collect();
    let copies: Vec<String> = pairs.iter().map(|p| p.1.clone()).collect();
    e.choose(copies[0].clone());
    if copies.len() > 1 { e.layer_picks = Picked { focus: Some(copies[0].clone()), picks: copies.iter().cloned().collect() }; }
    e.last_list = Some(List::Layers);
    out.push(Action::Edit(if pairs.len() == 1 { let (layer, id) = pairs.into_iter().next().unwrap(); Change::DuplicateLayer { layer, id } } else { Change::DuplicateLayers { pairs } }));
}

/// A box dragged from the empty part under a list (Mac #192): the rows it touches, with what was picked
/// before when Shift or Ctrl is held. None while no such drag goes on.
/// Mac #214: the box always ends, and its box goes, when the button is let go (or is not down), on Esc, a
/// right press, the window losing focus or files dragged over it; ended that way it stays off until the button
/// is let go. The picks are worked out again only when the rows under the box change.
fn band(ui: &Ui, t: &Theme, strip: &egui::Response, rows: &[(egui::Rect, String)], state: &mut Option<Band>, now: HashSet<String>) -> Option<HashSet<String>> {
    let (down, stop) = ui.input(|i| (i.pointer.primary_down(),
        i.key_pressed(egui::Key::Escape) || i.pointer.secondary_pressed() || !i.focused || !i.raw.hovered_files.is_empty()));
    if !strip.dragged_by(egui::PointerButton::Primary) || !down { *state = None; return None; }
    if state.as_ref().is_some_and(|b| b.over) { return None; }
    if stop { *state = Some(Band { over: true, ..Default::default() }); return None; }
    let (from, at) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos()));
    let (Some(from), Some(at)) = (from, at) else { return None };
    let b = state.get_or_insert_with(|| {
        let m = ui.input(|i| i.modifiers);
        Band { base: if m.shift || m.command { now } else { HashSet::new() }, ..Default::default() }
    });
    let rect = egui::Rect::from_two_pos(from, at);
    ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("list band")))
        .rect(rect, 0.0, t.select.gamma_multiply(0.15), egui::Stroke::new(1.0, t.select), egui::StrokeKind::Inside);
    let under: HashSet<String> = rows.iter().filter(|(r, _)| r.intersects(rect)).map(|(_, id)| id.clone()).collect();
    if b.under.as_ref() == Some(&under) { return None; }
    b.under = Some(under.clone());
    let mut hit = b.base.clone();
    hit.extend(under);
    Some(hit)
}

/// A box being dragged under a list: what was picked before it (Shift / Ctrl), the rows under it last time, and
/// whether it was ended before the button was let go.
#[derive(Debug, Clone, Default)]
pub struct Band { base: HashSet<String>, under: Option<HashSet<String>>, over: bool }

/// A folder's row in the Layers (`screen` Some, with an eye) or Footage list. In Layers the arrow opens
/// and closes it, a press elsewhere picks it (Delete takes the folder away) and a drag moves it with
/// its layers; in Footage a press opens or closes it. A double click renames, the right-click menu
/// deletes it (its items stay). Returns its rectangle, the place to let a dragged item go.
#[allow(clippy::too_many_arguments)]
fn folder_row(ui: &mut Ui, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, screen: Option<&str>, f: &crate::folders::FolderView, count: usize, all_hidden: Option<bool>) -> Option<egui::Rect> {
    let renaming = e.folder_renaming.as_ref().map(|r| r.0 == f.id).unwrap_or(false);
    let mut eye = egui::Rect::NOTHING;
    let mut caret = egui::Rect::NOTHING;
    let mut typed: Option<Option<String>> = None;
    let chosen = screen.is_some() && e.folder_chosen() == Some(f.id.as_str());
    let r = row(ui, t, chosen, |ui| {
        // Layers: the eye in the same column as the layers' eyes, then the caret and the folder (Mac #146)
        if let Some(hidden) = all_hidden {
            eye = ui.add(egui::Label::new(icon(if hidden { I_EYE_OFF } else { I_EYE }, 14.0)).selectable(false)).rect.expand(3.0);
            ui.add_space(13.0 + ui.spacing().item_spacing.x);   // under the layers' speakers
        }
        caret = ui.add(egui::Label::new(icon(if f.open { I_CARET_DOWN } else { I_CARET_RIGHT }, 12.0)).selectable(false)).rect.expand(4.0);
        ui.add(egui::Label::new(icon(I_OPEN, 14.0)).selectable(false));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(count.to_string()).small().color(weak(ui)));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if renaming {
                    if let Some((_, text)) = e.folder_renaming.as_mut() {
                        let field = readable(egui::TextEdit::singleline(text).desired_width(f32::INFINITY), ui);
                        let edit = ui.add(field);
                        edit.request_focus();
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) { typed = Some(Some(text.clone())); }
                        else if ui.input(|i| i.key_pressed(egui::Key::Escape)) { typed = Some(None); }
                    }
                } else {
                    ui.add(egui::Label::new(RichText::new(&f.name).strong()).truncate().selectable(false));
                }
            });
        });
    });
    let rect = r.rect;
    if let Some(done) = typed {
        if let Some(name) = done { out.push(Action::Edit(Change::FolderRename { screen: screen.map(String::from), folder: f.id.clone(), name })); }
        e.folder_renaming = None;
    }
    let layers = screen.is_some();
    let r = r.interact(if layers { egui::Sense::click_and_drag() } else { egui::Sense::click() });
    let at = r.interact_pointer_pos().or_else(|| r.hover_pos());
    let on_eye = at.map(|at| eye.contains(at)).unwrap_or(false);
    let on_caret = at.map(|at| caret.contains(at)).unwrap_or(false);
    if layers && !renaming {
        // where the press began tells a drag of the row from one on the eye or the arrow
        let grab = |at: Option<egui::Pos2>| at.map(|at| !eye.contains(at) && !caret.contains(at)).unwrap_or(false);
        if r.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing); }
        else if r.hovered() && grab(at) { ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); }
        if r.drag_started() && grab(ui.input(|i| i.pointer.press_origin())) { e.dragging = Some(Dragged::Folder(f.id.clone())); }
    }
    if r.clicked() && !renaming {
        match screen {
            Some(sid) if on_eye => out.push(Action::Edit(Change::FolderEye { screen: sid.to_string(), folder: f.id.clone() })),
            Some(_) if !on_caret => { e.pick_folder(f.id.clone()); out.push(Action::Chosen); }
            _ => out.push(Action::Edit(Change::FolderToggle { screen: screen.map(String::from), folder: f.id.clone() })),
        }
    }
    if r.double_clicked() && !on_eye && !(layers && on_caret) && !renaming { e.folder_renaming = Some((f.id.clone(), f.name.clone())); }
    let tip = if on_eye { l(p, "フォルダの中のレイヤーを、まとめて見せる・隠す（それぞれの目はそのまま残る）", "Show or hide all the layers in this folder at once") }
        else if !layers { l(p, "フォルダ: 押すと開閉、ダブルクリックで名前、行をドラッグして入れる。右クリックで消す（中身は残る）", "Folder: click to open or close, double-click to rename, drag rows onto it. Right-click to delete (its items stay)") }
        else if on_caret { if f.open { l(p, "閉じる", "Close") } else { l(p, "開く", "Open") } }
        else { l(p, "フォルダ: 矢印で開閉。押すと選ぶ（Delete でフォルダだけを消す）、ドラッグで中のレイヤーごと動かす、ダブルクリックで名前、レイヤーの行をドラッグして入れる。右クリックで消す（レイヤーは残る）",
                "Folder: the arrow opens and closes it. Click to pick (Delete removes only the folder), drag to move it with its layers, double-click to rename, drag layer rows onto it. Right-click to delete (layers stay)") };
    r.on_hover_text(tip).context_menu(|ui| {
        if ui.button(l(p, "名前を変える", "Rename")).clicked() {
            if layers { e.pick_folder(f.id.clone()); out.push(Action::Chosen); }
            e.folder_renaming = Some((f.id.clone(), f.name.clone()));
            ui.close();
        }
        if ui.button(if f.open { l(p, "閉じる", "Close") } else { l(p, "開く", "Open") }).clicked() {
            out.push(Action::Edit(Change::FolderToggle { screen: screen.map(String::from), folder: f.id.clone() })); ui.close();
        }
        ui.separator();
        if ui.button(l(p, "フォルダを消す（中身は外に出る）", "Delete Folder (items move out)")).clicked() {
            out.push(Action::Edit(Change::FolderDelete { screen: screen.map(String::from), folder: f.id.clone() })); ui.close();
        }
    });
    Some(rect)
}

/// The "new folder" button under a list: the chosen items (if any) go into it.
fn new_folder_button(ui: &mut Ui, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, screen: Option<&str>, picked: Vec<String>) {
    if ui.small_button(format!("+ {}", l(p, "フォルダ", "Folder")))
        .on_hover_text(l(p, "フォルダを作る（選んだ行はその中へ）。行をドラッグして入れる。Layers と Footage のフォルダは別", "New folder (picked rows go in). Drag rows onto it. Layers and Footage folders are separate")).clicked() {
        let id = edit::new_id();
        let name = l(p, "新しいフォルダ", "New Folder").to_string();
        out.push(Action::Edit(Change::FolderNew { screen: screen.map(String::from), id: id.clone(), name: name.clone(), members: picked }));
        e.folder_renaming = Some((id, name));
    }
}

/// A layer row's menu (ControlView.swift layerMenu :749).
fn layer_menu(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, layer: &LayerView, chosen: Option<&str>) {
    let many = e.layer_picks.picks.contains(&layer.id) && e.layer_picks.picks.len() > 1;
    if let Some(o) = v.shown().filter(|o| !o.folders.is_empty()) {
        let items: Vec<String> = if e.layer_picks.picks.contains(&layer.id) { e.layer_picks.picks.iter().cloned().collect() } else { vec![layer.id.clone()] };
        if layer.folder.is_some() && ui.button(l(p, "フォルダから出す", "Take Out of Folder")).clicked() {
            out.push(Action::Edit(Change::FolderMove { screen: Some(o.id.clone()), items: items.clone(), folder: None }));
            ui.close();
        }
        ui.menu_button(l(p, "フォルダへ入れる", "Move to Folder"), |ui| {
            for f in &o.folders {
                if ui.button(&f.name).clicked() { out.push(Action::Edit(Change::FolderMove { screen: Some(o.id.clone()), items: items.clone(), folder: Some(f.id.clone()) })); ui.close(); }
            }
            ui.separator();
            if ui.button(l(p, "フォルダから出す", "Take Out of Folder")).clicked() { out.push(Action::Edit(Change::FolderMove { screen: Some(o.id.clone()), items: items.clone(), folder: None })); ui.close(); }
        });
    }
    if !many {
        if ui.button(l(p, "名前を変える", "Rename")).clicked() { e.renaming = Some((layer.id.clone(), if layer.named { layer.name.clone() } else { String::new() }, true)); ui.close(); }
        ui.menu_button(l(p, "映像を替える", "Replace Clip"), |ui| {
            replace_menu(ui, v, p, e, out, layer);
            ui.separator();
            if ui.button(l(p, "ファイルから選ぶ…", "Choose a File…")).clicked() { out.push(Action::LayerFromFile(layer.id.clone())); ui.close(); }
        });
        if ui.button(l(p, "ソースの場所をエクスプローラーで開く", "Reveal Source in Explorer")).clicked() { out.push(Action::Reveal(layer.clip_id.clone())); ui.close(); }
        loop_switch(ui, v, p, out, &layer.clip_id);
        if ui.button(if layer.visible { l(p, "隠す", "Hide") } else { l(p, "見せる", "Show") }).clicked() { out.push(Action::Edit(Change::Visible { layer: layer.id.clone(), on: !layer.visible })); ui.close(); }
        if ui.button(l(p, "複製", "Duplicate")).clicked() {
            // with several picked, all of them (Mac #210)
            let ids = if many { picked_layers(v, e) } else { vec![layer.id.clone()] };
            duplicate_layers(e, out, ids);
            ui.close();
        }
        mesh_fit_items(ui, v, p, layer, out);
        ui.separator();
        let last = v.shown().map(|o| o.layers.len()).unwrap_or(0);
        if ui.add_enabled(layer.number > 1, egui::Button::new(l(p, "手前へ", "Bring Forward"))).clicked() { out.push(Action::Edit(Change::MoveLayer { layer: layer.id.clone(), by: 1 })); ui.close(); }
        if ui.add_enabled(layer.number < last, egui::Button::new(l(p, "奥へ", "Send Backward"))).clicked() { out.push(Action::Edit(Change::MoveLayer { layer: layer.id.clone(), by: -1 })); ui.close(); }
        ui.separator();
    }
    if many {
        // several picked (here or in the preview): spread them over the Screen, or copy them (Mac #379)
        let ids = picked_layers(v, e);
        spread_menu(ui, p, out, &ids);
        if ui.button(l(p, "複製", "Duplicate")).clicked() { duplicate_layers(e, out, ids); ui.close(); }
        ui.separator();
    }
    let _ = chosen;
    let words = if many { if p.japanese { format!("レイヤー {} つを消す…", e.layer_picks.picks.len()) } else { format!("Delete {} Layers…", e.layer_picks.picks.len()) } }
        else { l(p, "レイヤーを消す…", "Delete Layer…").to_string() };
    if ui.button(words).clicked() { remove_layer(p, v, e, out, &layer.id); ui.close(); }
}

/// 「Screen に対して均等配置（縦横比を保つ）」: in a row, in a column, or in a grid (columns × rows; Mac #379).
fn spread_menu(ui: &mut Ui, p: &Prefs, out: &mut Vec<Action>, ids: &[String]) {
    use crate::editing::Spread;
    let n = ids.len();
    if n < 2 { return; }
    ui.menu_button(l(p, "Screen に対して均等配置（縦横比を保つ）", "Distribute Evenly on Screen (keep aspect)"), |ui| {
        if ui.button(l(p, "水平に均等", "Horizontally")).clicked() { out.push(Action::Spread(ids.to_vec(), Spread::Horizontal)); ui.close(); }
        if ui.button(l(p, "垂直に均等", "Vertically")).clicked() { out.push(Action::Spread(ids.to_vec(), Spread::Vertical)); ui.close(); }
        ui.menu_button(l(p, "格子に均等（列 × 行）", "Grid (columns × rows)"), |ui| {
            let auto = (n as f64).sqrt().ceil() as usize;
            let mut cols: Vec<usize> = (2..=(n - 1).clamp(2, 5)).chain([auto]).filter(|c| *c <= n).collect();
            cols.sort();
            cols.dedup();
            for c in cols {
                let rows = n.div_ceil(c);
                let words = if c == auto { if p.japanese { format!("{c} × {rows}（自動）") } else { format!("{c} × {rows} (auto)") } } else { format!("{c} × {rows}") };
                if ui.button(words).clicked() { out.push(Action::Spread(ids.to_vec(), Spread::Grid(c))); ui.close(); }
            }
        });
    });
}

/// A new layer for each of `clips`, in that order in front of the shown Screen; the last one is
/// chosen (AppModel.swift addLayers).
fn add_layers(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, clips: Vec<String>) { add_layers_at(p, v, e, out, clips, None) }

fn add_layers_at(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, clips: Vec<String>, at: Option<(f64, f64)>) {
    let Some(o) = v.shown() else { return };
    let layers: Vec<(String, String)> = clips.into_iter().map(|c| (c, edit::new_id())).collect();
    let Some(last) = layers.last().map(|l| l.1.clone()) else { return };
    e.choose(last);
    out.push(Action::Chosen);
    let n = layers.len();
    out.push(Action::Edit(Change::AddLayers { screen: o.id.clone(), layers, at }));
    if n > 1 { out.push(Action::Notice(if p.japanese { format!("{n} 本を新しいレイヤーにしました") } else { format!("Added {n} layers") })); }
}

/// Movies let go over the preview's picture (Mac #361, AppModel.dropClipsOnPreview): new layers of the shown
/// Screen, in the Footage list's order, each starting where it was dropped (from the picture's middle, in Screen
/// widths and heights, y up, kept within ±0.5). A picked movie brings every picked one.
fn drop_on_preview(p: &Prefs, v: &View, e: &mut Edit, out: &mut Vec<Action>, dragged: &str, picture: egui::Rect, at: egui::Pos2) {
    let set: Vec<String> = if e.clip_picks.picks.contains(dragged) { e.clip_picks.picks.iter().cloned().collect() } else { vec![dragged.to_string()] };
    let order: Vec<String> = v.clips.iter().filter(|c| set.contains(&c.id)).map(|c| c.id.clone()).collect();
    if order.is_empty() { return; }
    let q = crate::zoom::fraction(picture, at);
    let one = (order.len() == 1).then(|| v.clips.iter().find(|c| c.id == order[0]).map(|c| c.name.clone())).flatten();
    add_layers_at(p, v, e, out, order, Some(((q.0 - 0.5).clamp(-0.5, 0.5), (q.1 - 0.5).clamp(-0.5, 0.5))));
    if let Some(name) = one { out.push(Action::Notice(if p.japanese { format!("レイヤーを足しました: {name}") } else { format!("Added a layer: {name}") })); }
}

/// A footage row's menu (ControlView.swift clipMenu :777).
fn footage_menu(ui: &mut Ui, v: &View, p: &Prefs, e: &mut Edit, out: &mut Vec<Action>, c: &ClipView) {
    let many = e.clip_picks.picks.contains(&c.id) && e.clip_picks.picks.len() > 1;
    if !v.footage_folders.is_empty() {
        let items: Vec<String> = if e.clip_picks.picks.contains(&c.id) { e.clip_picks.picks.iter().cloned().collect() } else { vec![c.id.clone()] };
        ui.menu_button(l(p, "フォルダへ入れる", "Move to Folder"), |ui| {
            for f in &v.footage_folders {
                if ui.button(&f.name).clicked() { out.push(Action::Edit(Change::FolderMove { screen: None, items: items.clone(), folder: Some(f.id.clone()) })); ui.close(); }
            }
            ui.separator();
            if ui.button(l(p, "フォルダから出す", "Take Out of Folder")).clicked() { out.push(Action::Edit(Change::FolderMove { screen: None, items: items.clone(), folder: None })); ui.close(); }
        });
    }
    if many && v.shown().is_some() {
        let n = e.clip_picks.picks.len();
        let words = if p.japanese { format!("選んだ {n} 本を新しいレイヤーに出す") } else { format!("Add {n} Clips as New Layers") };
        if ui.button(words).clicked() {
            // in the list's order, so the last one of the list is in front
            let ids: Vec<String> = clip_order(v, e).into_iter().filter(|id| e.clip_picks.picks.contains(id)).collect();
            add_layers(p, v, e, out, ids);
            ui.close();
        }
    }
    if !many {
        if ui.button(l(p, "差し替え…（レイヤーの設定はそのまま）", "Replace Footage… (layer settings kept)")).clicked() { out.push(Action::ReplaceClip(c.id.clone())); ui.close(); }
        if let Some(layer) = e.one_layer(v).map(|l| l.id.clone()) {
            if ui.button(l(p, "選んだレイヤーに出す", "Use in Selected Layer")).clicked() { out.push(Action::Edit(Change::LayerClip { layer, clip: c.id.clone() })); ui.close(); }
        }
        if v.shown().is_some() && ui.button(l(p, "新しいレイヤーに出す", "Add as New Layer")).clicked() { add_layers(p, v, e, out, vec![c.id.clone()]); ui.close(); }
        // the sound and the loop are a Layers row's, not Footage's (Mac #150)
        if ui.button(l(p, "ソースの場所をエクスプローラーで開く", "Reveal Source in Explorer")).clicked() { out.push(Action::Reveal(c.id.clone())); ui.close(); }
        ui.separator();
    }
    let words = if many { if p.japanese { format!("映像 {} 本をショーから外す…", e.clip_picks.picks.len()) } else { format!("Remove {} Clips from Show…", e.clip_picks.picks.len()) } }
        else { l(p, "ショーから外す…", "Remove from Show…").to_string() };
    if ui.button(words).clicked() { remove_clip(p, v, e, out, &c.id); ui.close(); }
}

/// Under the preview: Screens, the Seat Map and Debug (the status per clip) as tabs of one place,
/// as the Mac's ("ui.bottomTab"); their names can be dragged into another order.
/// Screens (0), Seat Map (1), Debug (2) or Audio (3); the tab row is the area's.
fn bottom(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, which: u8) {
    match which {
        3 => { egui::ScrollArea::vertical().id_salt("bottom audio").auto_shrink(false).show(ui, |ui| audio_tab(ui, v, p, t, out)); }
        0 => { egui::ScrollArea::vertical().id_salt("bottom screens").auto_shrink(false).show(ui, |ui| screen_list(ui, v, p, t, e, out)); }
        1 => if let Some(map) = &v.map {
            let mut list = p.seat_list;
            let mut cols = p.seat_cols;
            crate::seatmap::embedded(ui, map, p, e, out, &mut list, &mut cols);
            (p.seat_list, p.seat_cols) = (list, cols);
        },
        _ => status(ui, v, p, t, out),
    }
}

/// The kinds of the old fixed columns, in the numbers the prefs keep (left_tab, right_tab, bottom_tab).
const LEFT_KINDS: [PanelKind; 2] = [PanelKind::Layers, PanelKind::Footage];
const RIGHT_KINDS: [PanelKind; 3] = [PanelKind::Properties, PanelKind::Setup, PanelKind::Guide];
const BOTTOM_KINDS: [PanelKind; 4] = [PanelKind::Screens, PanelKind::SeatMap, PanelKind::Debug, PanelKind::Audio];

/// Today's window as a layout for this size: the kept widths, tab orders and shown tabs (before any change).
fn migrated(p: &Prefs, w: f64, h: f64) -> Layout {
    use crate::layout_draw::{fitted, Spec};
    let mut l = fitted(w, h, p.left_width as f64, RIGHT_START as f64, p.status_height as f64, Spec::default());
    for (path, key, kinds, current) in [("a", "left", &LEFT_KINDS[..], p.left_tab), ("bb", "right", &RIGHT_KINDS[..], p.right_tab), ("bab", "bottom", &BOTTOM_KINDS[..], p.bottom_tab)] {
        let order = tab_order(&p.tab_order, key, kinds.len());
        let tabs: Vec<PanelKind> = order.iter().map(|k| kinds[*k]).collect();
        let active = order.iter().position(|k| *k == current as usize).unwrap_or(0);
        let x = syncplayer_proto::layout::Area { tabs, active, collapsed: false };
        l = l.with_node(path, syncplayer_proto::layout::Node::Area(x)).unwrap_or(l);
    }
    l
}

/// The layout now: the one being dragged, the shown workspace's, this PC's kept one (from before the workspaces),
/// or today's window.
fn current_layout(p: &Prefs, e: &Edit, w: f64, h: f64) -> Layout {
    if let Some(l) = &e.layout_live { return l.clone(); }
    if let Some(s) = workspace_set(p) { return s.shown().layout.clone(); }
    kept_or_migrated(p, w, h)
}

/// The one layout kept before there were workspaces, or today's window.
fn kept_or_migrated(p: &Prefs, w: f64, h: f64) -> Layout {
    if !p.layout.is_empty() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&p.layout) { if let Some(l) = Layout::parse(&v) { return l; } }
    }
    migrated(p, w, h)
}

/// This PC's workspaces (None until the layout or a workspace is first changed: then the six first ones are drawn,
/// Edit being the window as it is).
pub(crate) fn workspace_set(p: &Prefs) -> Option<WorkspaceSet> {
    if p.workspaces.is_empty() { None } else { WorkspaceSet::parse(&p.workspaces) }
}

/// The set, made on first use with Edit as the window is (the Mac's `adopt`).
fn adopted(p: &Prefs, size: (f64, f64)) -> WorkspaceSet {
    workspace_set(p).unwrap_or_else(|| WorkspaceSet::new(kept_or_migrated(p, size.0, size.1)))
}

/// The set is kept; the shown layout also as the one layout (what an earlier version reads).
fn keep_set(p: &mut Prefs, s: &WorkspaceSet) {
    let json = s.to_json();
    if json != p.workspaces { p.workspaces = json; }
    let one = s.shown().layout.to_json();
    if one != p.layout { p.layout = one; }
}

/// A changed layout becomes the shown workspace's.
fn keep_layout(p: &mut Prefs, l: &Layout, size: (f64, f64)) {
    let mut s = adopted(p, size);
    s.set_layout(l.clone());
    keep_set(p, &s);
}

/// The size the layout was last drawn in (before the first frame: a usual window).
fn layout_size(e: &Edit) -> (f64, f64) { if e.layout_size.0 > 0.0 { e.layout_size } else { (1280.0, 760.0) } }

fn hiding(p: &Prefs) -> HiddenColumns { HiddenColumns { left: p.hide_left, right: p.hide_right, status: p.hide_status } }
fn hide(p: &mut Prefs, h: HiddenColumns) { (p.hide_left, p.hide_right, p.hide_status) = (h.left, h.right, h.status); }

/// The window's plain layout for this size (what Reset gives an added workspace, and Edit).
fn plain(size: (f64, f64)) -> Layout {
    crate::layout_draw::fitted(size.0, size.1, 250.0, RIGHT_START as f64, 170.0, crate::layout_draw::Spec::default())
}

/// The workspaces' symbol names (the Mac's SF Symbols, kept in the JSON) as this app's icons.
fn workspace_icon(name: &str) -> &'static str {
    match name {
        "square.and.arrow.down" => I_DOWNLOAD,
        "film" => I_FILM,
        "scissors" => I_SLICE_WS,
        "slider.horizontal.3" => I_SLIDERS,
        "map" => I_MAP,
        "play.fill" => I_SHOW_WS,
        _ => I_SQUARES,
    }
}

/// A workspace command from the menu, the top bar or a key (Mac LayoutStore + WorkspaceDialogs).
fn workspace_cmd(p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>, c: crate::menu::WsCmd) {
    use crate::menu::WsCmd;
    let size = layout_size(e);
    let mut s = adopted(p, size);
    let before = s.current().to_string();
    let now = hiding(p);
    let mut switches: Option<HiddenColumns> = None;
    match c {
        WsCmd::Select(id) => switches = s.select(&id, now),
        WsCmd::Index(i) => if let Some(id) = s.list().get(i).map(|w| w.id.clone()) { switches = s.select(&id, now) },
        WsCmd::Step(by) => { let id = s.neighbour(by); switches = s.select(&id, now); }
        WsCmd::Add => { e.ws_dialog = Some(WsDialog::Add(String::new())); return; }
        WsCmd::Rename => { e.ws_dialog = Some(WsDialog::Rename(ws::title(s.shown(), p.japanese))); return; }
        WsCmd::Delete => { if s.list().len() > 1 { e.ws_dialog = Some(WsDialog::Delete); } return; }
        WsCmd::ResetAll => { e.ws_dialog = Some(WsDialog::ResetAll); return; }
        WsCmd::Duplicate => s.duplicate(now, p.japanese),
        WsCmd::Lock => { let on = !s.shown().locked; s.set_locked(on); }
        WsCmd::Reset => { e.maximized = None; s.reset(&plain(size)); switches = Some(HiddenColumns::default()); }
        WsCmd::Export => { out.push(Action::ExportWorkspaces(s.to_json())); return; }
        WsCmd::Import => { out.push(Action::ImportWorkspaces); return; }
    }
    if s.current() != before { (e.maximized, e.corner_act, e.corner_drag, e.tab_drag) = (None, None, None, None); }
    keep_set(p, &s);
    if let Some(h) = switches { hide(p, h); }
}

/// An exported file's workspaces added to this PC's (control.rs, after the file dialog). How many came in.
pub fn take_workspaces(p: &mut Prefs, text: &str) -> usize {
    let mut s = adopted(p, (1280.0, 760.0));
    let n = s.take(text);
    keep_set(p, &s);
    n
}

/// The questions asked about workspaces (Mac WorkspaceDialogs), as a box over the window.
#[derive(Clone, Debug, PartialEq)]
pub enum WsDialog { Add(String), Rename(String), Delete, ResetAll }

fn workspace_dialog(ui: &mut Ui, p: &mut Prefs, e: &mut Edit) {
    let Some(mut d) = e.ws_dialog.clone() else { return };
    let size = layout_size(e);
    let shown = adopted(p, size);
    let title_now = ws::title(shown.shown(), p.japanese);
    let mut done: Option<bool> = None;
    egui::Modal::new(egui::Id::new("workspace question")).show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        match &mut d {
            WsDialog::Add(name) | WsDialog::Rename(name) => {
                let adding = matches!(e.ws_dialog, Some(WsDialog::Add(_)));
                ui.label(RichText::new(if adding { l(p, "いまの配置を新しいワークスペースとして保存", "Save the current layout as a new workspace") } else { l(p, "ワークスペースの名前", "Workspace name") }).strong());
                let r = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                if !r.has_focus() && !r.lost_focus() { r.request_focus(); }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { done = Some(true); }
            }
            WsDialog::Delete => { ui.label(RichText::new(if p.japanese { format!("ワークスペース「{title_now}」を削除しますか？") } else { format!("Delete the workspace \u{201c}{title_now}\u{201d}?") }).strong()); }
            WsDialog::ResetAll => { ui.label(RichText::new(l(p, "ワークスペースをすべて初期に戻しますか？追加したものは消えます。", "Reset all workspaces? The ones you added are removed.")).strong()); }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ok = match d { WsDialog::Delete => l(p, "削除", "Delete"), WsDialog::ResetAll => l(p, "初期に戻す", "Reset"), _ => "OK" };
            if ui.button(ok).clicked() { done = Some(true); }
            if ui.button(l(p, "キャンセル", "Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) { done = Some(false); }
        });
    });
    match done {
        None => e.ws_dialog = Some(d),
        Some(false) => e.ws_dialog = None,
        Some(true) => {
            e.ws_dialog = None;
            let mut s = shown;
            let now = hiding(p);
            match d {
                WsDialog::Add(name) => s.add(&name, now),
                WsDialog::Rename(name) => s.rename(&name),
                WsDialog::Delete => { if let Some(h) = s.remove() { hide(p, h); } e.maximized = None; }
                WsDialog::ResetAll => { e.maximized = None; s = WorkspaceSet::new(plain(size)); hide(p, HiddenColumns::default()); }
            }
            keep_set(p, &s);
        }
    }
}

/// The workspaces as icons in the top bar (Mac WorkspaceTabs): the shown one highlighted, the names in the
/// tooltips, the right-click menu acting on the one pressed.
/// About how wide the top bar's right end is without the headline: version, three column switches, the role or
/// No-Sync button, the seat button and the dot.
const RIGHT_ITEMS: f32 = 460.0;

/// `room`: the width wanted at the right of the icons (the right end and the headline).
fn workspace_tabs(ui: &mut Ui, p: &mut Prefs, e: &mut Edit, out: &mut Vec<Action>, room: f32) {
    use crate::menu::WsCmd;
    let (list, current) = match workspace_set(p) {
        Some(s) => (s.list().to_vec(), s.current().to_string()),
        None => (ws::presets(), "edit".to_string()),
    };
    let mut chosen: Vec<WsCmd> = vec![];
    ui.spacing_mut().item_spacing.x = 2.0;
    // a narrow window: one menu with the shown one's icon (the Mac's ViewThatFits)
    if ui.available_width() < 26.0 * list.len() as f32 + room.max(600.0) {
        let now = list.iter().find(|w| w.id == current).map(|w| workspace_icon(&w.icon)).unwrap_or(I_SQUARES);
        ui.menu_button(icon(now, 15.0), |ui| {
            for w in &list {
                if ui.add(egui::Button::selectable(w.id == current, ws::title(w, p.japanese))).clicked() {
                    if w.id != current { chosen.push(WsCmd::Select(w.id.clone())); }
                    ui.close();
                }
            }
        }).response.on_hover_text(l(p, "ワークスペースを選ぶ", "Choose a workspace"));
        for c in chosen { workspace_cmd(p, e, out, c); }
        return;
    }
    for (i, w) in list.iter().enumerate() {
        let name = ws::title(w, p.japanese);
        let tip = format!("{name}{}{}", if i < 6 { format!("（Ctrl+{}）", i + 1) } else { String::new() }, if w.locked { l(p, "・ロック中", " (locked)") } else { "" });
        let r = ui.add(egui::Button::selectable(w.id == current, icon(workspace_icon(&w.icon), 15.0))).on_hover_text(tip);
        if r.clicked() && w.id != current { chosen.push(WsCmd::Select(w.id.clone())); }
        r.context_menu(|ui| {
            for (words, c) in [(l(p, "名前を変える…", "Rename…"), WsCmd::Rename), (l(p, "複製", "Duplicate"), WsCmd::Duplicate), (l(p, "削除…", "Delete…"), WsCmd::Delete)] {
                if ui.add_enabled(c != WsCmd::Delete || list.len() > 1, egui::Button::new(words)).clicked() { chosen.extend([WsCmd::Select(w.id.clone()), c]); ui.close(); }
            }
            ui.separator();
            if ui.button(l(p, "この配置を既定に戻す", "Reset This Layout")).clicked() { chosen.extend([WsCmd::Select(w.id.clone()), WsCmd::Reset]); ui.close(); }
            if ui.button(l(p, "ロックの切り替え", "Lock / Unlock")).clicked() { chosen.extend([WsCmd::Select(w.id.clone()), WsCmd::Lock]); ui.close(); }
        });
    }
    for c in chosen { workspace_cmd(p, e, out, c); }
}

fn kind_title(kind: PanelKind, v: &View) -> String {
    match kind {
        PanelKind::Footage if v.clips.iter().any(|c| c.broken) => "Footage ⚠".into(),
        PanelKind::SeatMap => "Seat Map".into(),
        k => k.name().chars().next().map(|c| c.to_uppercase().collect::<String>() + &k.name()[c.len_utf8()..]).unwrap_or_default(),
    }
}

/// The areas of the layout under the top bar, the dividers between them and the strips of collapsed ones.
fn layout_area(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    use crate::layout_draw::{self as ld, Edge, Spec};
    let whole = ui.max_rect();
    let spec = Spec { handle_h: 4.0, handle_v: 4.0, strip: 24.0 };
    let size = (whole.width() as f64, whole.height() as f64);
    e.layout_size = size;
    let mut lay = current_layout(p, e, size.0, size.1);
    // a locked workspace (Show at the start) takes only another tab shown and a strip opened (Mac LayoutStore.change)
    let locked = workspace_set(p).is_some_and(|s| s.shown().locked);
    // a tab chosen elsewhere (a key, a menu, a button) shows its panel where it is, and opens its edge
    let now = (p.left_tab, p.right_tab, p.bottom_tab);
    if let Some(seen) = e.seen_tabs {
        for (changed, kind) in [(now.0 != seen.0, LEFT_KINDS.get(now.0 as usize)), (now.1 != seen.1, RIGHT_KINDS.get(now.1 as usize)), (now.2 != seen.2, BOTTOM_KINDS.get(now.2 as usize))] {
            let (true, Some(kind)) = (changed, kind) else { continue };
            if let Some(next) = ld::show_kind(&lay, *kind) {
                if next != lay && !(locked && !ws::moves_nothing(&lay, &next)) {
                    lay = next;
                    if e.layout_live.is_none() && (!p.layout.is_empty() || !p.workspaces.is_empty()) { keep_layout(p, &lay, size); }
                }
            }
            if let Some((path, _)) = lay.find(*kind) {
                if ld::areas_on(&lay, Edge::Left).contains(&path) { p.hide_left = false; }
                if ld::areas_on(&lay, Edge::Right).contains(&path) { p.hide_right = false; }
                if ld::areas_on(&lay, Edge::Bottom).contains(&path) { p.hide_status = false; }
            }
        }
    }
    let mut hidden: Vec<String> = vec![];
    for (on, edge) in [(p.hide_left, Edge::Left), (p.hide_right, Edge::Right), (p.hide_status, Edge::Bottom)] {
        if on { hidden.extend(ld::areas_on(&lay, edge)); }
    }
    // Ctrl+Enter: the area under the pointer fills the window, and back (Mac ⌘↩)
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
        let under = ui.input(|i| i.pointer.hover_pos()).and_then(|at| e.area_rects.iter().find(|(_, r)| r.contains(at)).map(|(p, _)| p.clone()));
        e.maximized = if e.maximized.is_some() { None } else { under };
    }
    if let Some(m) = &e.maximized {
        if lay.area(m).is_some() { hidden = lay.areas().into_iter().map(|(p, _)| p).filter(|p| p != m).collect(); } else { e.maximized = None; }
    }
    let d = ld::drawn(&lay, whole.width() as f64, whole.height() as f64, &hidden, spec);
    let at = |r: &ld::Rect| egui::Rect::from_min_size(whole.min + egui::vec2(r.x as f32, r.y as f32), egui::vec2(r.w as f32, r.h as f32));
    e.area_rects = d.areas.iter().filter(|a| !a.hidden).map(|a| (a.path.clone(), at(&a.rect))).collect();
    e.left_rect = None;
    let mut next: Option<Layout> = None;
    for a in d.areas.iter().filter(|a| !a.hidden) {
        let Some(x) = lay.area(&a.path).cloned() else { continue };
        let rect = at(&a.rect);
        if let Some(axis) = a.strip {
            // what is left of a collapsed area: one press opens it
            let r = ui.interact(rect, ui.id().with(("strip", &a.path)), egui::Sense::click());
            ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(t.radius), if r.hovered() { t.hover } else { t.panel });
            let glyph = if axis == syncplayer_proto::layout::Axis::H { I_CARET_RIGHT } else { I_CARET_DOWN };
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::new(12.0, egui::FontFamily::Name(ICONS.into())), weak(ui));
            let names: Vec<String> = x.tabs.iter().map(|k| kind_title(*k, v)).collect();
            if r.on_hover_text(format!("{}{}", l(p, "開く: ", "Open: "), names.join(", "))).clicked() {
                next = lay.set_collapsed(&a.path, false);
            }
            continue;
        }
        let kind = x.tabs.get(x.active.min(x.tabs.len().saturating_sub(1))).copied().unwrap_or(PanelKind::Preview);
        if matches!(kind, PanelKind::Layers | PanelKind::Footage) { e.left_rect = Some(rect); }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("area", &a.path)));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        let margin = if kind == PanelKind::Preview { 6 } else { 6 };
        egui::Frame::new().fill(t.panel).inner_margin(egui::Margin::same(margin)).outer_margin(egui::Margin::same(1)).corner_radius(CornerRadius::same(t.radius))
            .show(&mut child, |ui| {
                ui.set_min_size(ui.available_size());
                if !(x.tabs.len() == 1 && kind == PanelKind::Preview) {
                    if let Some(n) = area_tabs(ui, v, p, t, e, &lay, &a.path, &x) { next = Some(n); }
                }
                match kind {
                    PanelKind::Preview => preview(ui, v, p, t, e, out),
                    PanelKind::Layers => left(ui, v, p, t, e, out, false),
                    PanelKind::Footage => left(ui, v, p, t, e, out, true),
                    PanelKind::Properties => right(ui, v, p, t, e, out, 0),
                    PanelKind::Setup => right(ui, v, p, t, e, out, 1),
                    PanelKind::Guide => right(ui, v, p, t, e, out, 2),
                    PanelKind::Screens => bottom(ui, v, p, t, e, out, 0),
                    PanelKind::SeatMap => bottom(ui, v, p, t, e, out, 1),
                    PanelKind::Debug => bottom(ui, v, p, t, e, out, 2),
                    PanelKind::Audio => bottom(ui, v, p, t, e, out, 3),
                    PanelKind::Slice => slice_panel(ui, v, p, t, e, out),
                }
            });
    }
    // the corners of each area: drag inward = divide, into the other half of its split = join, Ctrl+drag = swap
    let to_ld = |p: egui::Pos2| ((p.x - whole.min.x) as f64, (p.y - whole.min.y) as f64);
    if e.maximized.is_none() && !locked {
        for a in d.areas.iter().filter(|a| !a.hidden && a.strip.is_none()) {
            let rect = at(&a.rect);
            for (k, c) in ld::Corner::ALL.iter().enumerate() {
                let side = 8.0;
                let x = if c.is_left() { rect.left() + 1.0 } else { rect.right() - 1.0 - side };
                let y = if c.is_top() { rect.top() + 1.0 } else { rect.bottom() - 1.0 - side };
                let grip = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(side, side));
                let r = ui.interact(grip, ui.id().with(("corner", &a.path, k)), egui::Sense::drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    let tip = egui::pos2(if c.is_left() { grip.left() } else { grip.right() }, if c.is_top() { grip.top() } else { grip.bottom() });
                    let p1 = egui::pos2(if c.is_left() { grip.right() } else { grip.left() }, tip.y);
                    let p2 = egui::pos2(tip.x, if c.is_top() { grip.bottom() } else { grip.top() });
                    ui.painter().add(egui::Shape::convex_polygon(vec![tip, p1, p2], DROP_LINE, egui::Stroke::NONE));
                }
                let r = r.on_hover_text(l(p, "角をドラッグ: 中へ = 分割、隣へ = 結合、Ctrl + ドラッグ = 入れ替え", "Drag the corner: inward = split, into the neighbour = join, Ctrl-drag = swap"));
                if r.drag_started() { if let Some(pos) = r.interact_pointer_pos() { e.corner_drag = Some((a.path.clone(), *c, pos)); } }
                if r.dragged() {
                    if let (Some((path, corner, start)), Some(pos)) = (&e.corner_drag, r.interact_pointer_pos()) {
                        let ctrl = ui.input(|i| i.modifiers.command);
                        e.corner_act = ld::corner_action(&lay, path, *corner, to_ld(*start), to_ld(pos), ctrl, &d.areas);
                    }
                }
                if r.drag_stopped() {
                    if let Some(act) = e.corner_act.take() { if let Some(n) = ld::applying(&lay, &act) { next = Some(n); } }
                    e.corner_drag = None;
                }
            }
        }
    }
    // while a corner is dragged: the line where the area would divide, a dark cover on the area that would go,
    // the two areas that would change places
    if let Some(act) = &e.corner_act {
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("corner preview")));
        let rect_of = |path: &str| d.areas.iter().find(|a| a.path == path).map(|a| at(&a.rect));
        match act {
            ld::CornerAction::Split { path, axis, share, new_first } => if let Some(r) = rect_of(path) {
                let f = if *new_first { *share as f32 } else { 1.0 - *share as f32 };
                if *axis == syncplayer_proto::layout::Axis::H { let x = r.left() + r.width() * f; painter.vline(x, r.y_range(), egui::Stroke::new(3.0, DROP_LINE)); }
                else { let y = r.top() + r.height() * f; painter.hline(r.x_range(), y, egui::Stroke::new(3.0, DROP_LINE)); }
            },
            ld::CornerAction::Join { remove, .. } => if let Some(r) = rect_of(remove) { painter.rect_filled(r, CornerRadius::same(6), Color32::from_black_alpha(150)); },
            ld::CornerAction::Swap(a, b) => for r in [rect_of(a), rect_of(b)].into_iter().flatten() {
                painter.rect_stroke(r.shrink(2.0), CornerRadius::same(6), egui::Stroke::new(3.0, DROP_LINE), egui::StrokeKind::Inside);
            },
        }
    }
    // the dividers: drag to change the two areas beside one (the others keep their size)
    let locked_words = l(p, "このワークスペースはロック中です（表示 > ワークスペース > 配置をロック で外せます）", "This workspace is locked (View > Workspace > Lock Layout unlocks it)");
    for h in d.handles.iter().filter(|h| h.draggable) {
        let rect = at(&h.rect).expand(3.0);
        let r = ui.interact(rect, ui.id().with(("divider", &h.path)), egui::Sense::drag());
        // locked: the divider stays, and says why (NAKA-MOUSE 2026-12-09: a drag in Show did nothing, with no word)
        if locked {
            if r.hovered() || r.dragged() { ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed); }
            if r.drag_started() { out.push(Action::Notice(locked_words.into())); }
            continue;
        }
        let along = |pos: egui::Pos2| if h.axis == syncplayer_proto::layout::Axis::H { pos.x } else { pos.y };
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(if h.axis == syncplayer_proto::layout::Axis::H { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
        }
        if r.drag_started() { if let Some(pos) = r.interact_pointer_pos() { e.layout_drag = Some((h.clone(), along(pos), lay.clone())); e.layout_live = Some(lay.clone()); } }
        if r.dragged() {
            if let (Some((start, from, base)), Some(pos)) = (&e.layout_drag, r.interact_pointer_pos()) {
                if start.path == h.path {
                    if let Some(n) = ld::moving(base, start, start.first + (along(pos) - from) as f64) { e.layout_live = Some(n); }
                }
            }
        }
        if r.hovered() || r.dragged() { ui.painter().rect_filled(at(&h.rect), 0.0, DROP_LINE.gamma_multiply(0.6)); }
    }
    if e.layout_drag.is_some() && !ui.input(|i| i.pointer.primary_down()) {
        if let Some(l) = e.layout_live.take() { keep_layout(p, &l, size); lay = l; }
        e.layout_drag = None;
    }
    if let Some(n) = next {
        if locked && !ws::moves_nothing(&lay, &n) {
            if ui.ctx().current_pass_index() == 0 {
                out.push(Action::Notice(locked_words.into()));
            }
        } else {
            keep_layout(p, &n, size);
            lay = n;
        }
    }
    // the old tab numbers follow what is shown (keys, menus and the map's data read them)
    let hidden_now = hidden;
    for (kinds, slot) in [(&LEFT_KINDS[..], 0usize), (&RIGHT_KINDS[..], 1), (&BOTTOM_KINDS[..], 2)] {
        if let Some(k) = kinds.iter().position(|k| ld::kind_shown(&lay, *k, &hidden_now)) {
            match slot { 0 => p.left_tab = k as u8, 1 => p.right_tab = k as u8, _ => p.bottom_tab = k as u8 }
        }
    }
    e.seen_tabs = Some((p.left_tab, p.right_tab, p.bottom_tab));
    // the Seat Map's data is made only while one is in sight, wherever it is (NAKA-MOUSE 2026-12-09: the big Seat
    // Map of the Seats workspace was empty, because Screens beside it set the old bottom tab number)
    p.seat_map_shown = ld::kind_shown(&lay, PanelKind::SeatMap, &hidden_now);
}

/// An area's row of tabs: a press shows one; a drag along the row changes the order, onto another area moves the
/// tab there; the right-click menu collapses the area. Returns the changed layout.
#[allow(clippy::too_many_arguments)]
fn area_tabs(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, lay: &Layout, path: &str, x: &syncplayer_proto::layout::Area) -> Option<Layout> {
    let _ = t;
    let mut next = None;
    let n = x.tabs.len();
    let mut rects = vec![egui::Rect::NOTHING; n];
    let mut stopped: Option<(usize, egui::Pos2)> = None;
    let mut dragging: Option<(usize, egui::Pos2)> = None;
    let spread = matches!(x.tabs.first(), Some(PanelKind::Layers | PanelKind::Footage | PanelKind::Properties | PanelKind::Setup | PanelKind::Guide)) || ui.available_width() < 330.0;
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // the area's menu: what it shows, one more tab, collapse, fill the window, close (Blender's editor type)
        ui.menu_button(icon(I_CARET_DOWN, 11.0), |ui| {
            for kind in PanelKind::ALL.iter().filter(|k| !matches!(k, PanelKind::Preview | PanelKind::Slice)) {
                if ui.add(egui::Button::selectable(x.tabs.get(x.active) == Some(kind), kind_title(*kind, v))).clicked() {
                    next = crate::layout_draw::showing(lay, *kind, path);
                    ui.close();
                }
            }
            ui.separator();
            ui.menu_button(l(p, "タブとして足す", "Add as a Tab"), |ui| {
                for kind in PanelKind::ALL.iter().filter(|k| !matches!(k, PanelKind::Preview | PanelKind::Slice) && !x.tabs.contains(k)) {
                    if ui.button(kind_title(*kind, v)).clicked() { next = crate::layout_draw::adding(lay, *kind, path); ui.close(); }
                }
            });
            let preview_here = x.tabs.contains(&PanelKind::Preview);
            if ui.add_enabled(!preview_here, egui::Button::new(l(p, "この欄をたたむ", "Collapse This Area"))).clicked() { next = lay.set_collapsed(path, true); ui.close(); }
            let filled = e.maximized.as_deref() == Some(path);
            if ui.button(if filled { l(p, "元の大きさに戻す（Ctrl+Enter）", "Back to Its Size (Ctrl+Enter)") } else { l(p, "窓いっぱいに出す（Ctrl+Enter）", "Fill the Window (Ctrl+Enter)") }).clicked() {
                e.maximized = if filled { None } else { Some(path.to_string()) };
                ui.close();
            }
            if ui.add_enabled(!preview_here && lay.areas().len() > 1, egui::Button::new(l(p, "この欄を閉じる", "Close This Area"))).clicked() { next = lay.close(path); ui.close(); }
        }).response.on_hover_text(l(p, "この欄の種類とメニュー", "This area's kind and menu"));
        let each = ((ui.available_width() - 2.0 * (n as f32 - 1.0)) / n as f32).max(8.0);
        for (k, kind) in x.tabs.iter().enumerate() {
            let r = tab_button_sized(ui, x.active == k, kind_title(*kind, v), spread.then_some(each), egui::Sense::click_and_drag());
            let r = if *kind == PanelKind::Footage {
                r.on_hover_text(if p.japanese { format!("Footage（全素材の置き場）: {} 本。再生の配置と編集は Layers", v.clips.len()) }
                    else { format!("Footage (every movie of the show): {}. What plays, and editing, is in Layers", v.clips.len()) })
            } else { r };
            rects[k] = r.rect;
            if r.clicked() && x.active != k { next = crate::layout_draw::activate(lay, path, k); }
            if r.drag_started() { e.tab_drag = Some((path.to_string(), k)); }
            if r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if let Some(at) = r.interact_pointer_pos() { dragging = Some((k, at)); }
            }
            if r.drag_stopped() { if let Some(at) = r.interact_pointer_pos() { stopped = Some((k, at)); } }
            let preview_only = x.tabs.contains(&PanelKind::Preview);
            r.context_menu(|ui| {
                if ui.add_enabled(!preview_only, egui::Button::new(l(p, "この欄をたたむ", "Collapse This Area"))).clicked() {
                    next = lay.set_collapsed(path, true);
                    ui.close();
                }
            });
        }
    });
    let row = rects.iter().fold(egui::Rect::NOTHING, |a, b| a.union(*b));
    let order: Vec<usize> = (0..n).collect();
    if let Some((k, at)) = dragging {
        if row.expand2(egui::vec2(0.0, 12.0)).contains(at) {
            let slot = drop_slot(&order, &rects, k, at.x);
            let others: Vec<&egui::Rect> = order.iter().filter(|o| **o != k).map(|o| &rects[*o]).collect();
            let line_x = if slot < others.len() { others[slot].left() - 1.0 } else { others.last().map(|r| r.right() + 1.0).unwrap_or(row.right()) };
            ui.painter().line_segment([egui::pos2(line_x, row.top()), egui::pos2(line_x, row.bottom())], egui::Stroke::new(3.0, DROP_LINE));
        } else if let Some((q, target)) = e.area_rects.iter().find(|(_, r)| r.contains(at)) {
            // over an area: its middle adds the tab, an outer quarter divides it (the part is shaded)
            let zone = crate::layout_draw::DropZone::at(at.x as f64, at.y as f64, &crate::layout_draw::Rect { x: target.left() as f64, y: target.top() as f64, w: target.width() as f64, h: target.height() as f64 });
            if !(q == path && zone == crate::layout_draw::DropZone::Tab) {
                let part = zone.part(&crate::layout_draw::Rect { x: target.left() as f64, y: target.top() as f64, w: target.width() as f64, h: target.height() as f64 });
                let part = egui::Rect::from_min_size(egui::pos2(part.x as f32, part.y as f32), egui::vec2(part.w as f32, part.h as f32));
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tab drop")));
                if zone != crate::layout_draw::DropZone::Tab { painter.rect_filled(part.shrink(2.0), CornerRadius::same(5), DROP_LINE.gamma_multiply(0.25)); }
                painter.rect_stroke(part.shrink(2.0), CornerRadius::same(5), egui::Stroke::new(3.0, DROP_LINE), egui::StrokeKind::Inside);
                painter.text(at + egui::vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, kind_title(x.tabs[k], v), egui::FontId::proportional(12.0), DROP_LINE);
            }
        }
    }
    if let Some((k, at)) = stopped {
        e.tab_drag = None;
        if row.expand2(egui::vec2(0.0, 12.0)).contains(at) {
            let slot = drop_slot(&order, &rects, k, at.x);
            if slot != k { next = lay.move_tab(path, k, path, slot); }
        } else if let Some((target, r)) = e.area_rects.iter().find(|(_, r)| r.contains(at)) {
            let zone = crate::layout_draw::DropZone::at(at.x as f64, at.y as f64, &crate::layout_draw::Rect { x: r.left() as f64, y: r.top() as f64, w: r.width() as f64, h: r.height() as f64 });
            next = crate::layout_draw::dropping(lay, path, k, target, zone);
        }
    }
    next
}

/// The Debug text as it is copied: the headline, then every line with its "→ fix".
pub fn status_text(headline: &str, lines: &[StatusLine]) -> String {
    let rows = lines.iter().map(|s| match &s.fix { Some(f) => format!("{}\n  → {f}", s.text), None => s.text.clone() });
    std::iter::once(headline.to_string()).filter(|h| !h.is_empty()).chain(rows).collect::<Vec<_>>().join("\n")
}

fn status(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(l(p, "数を 0 に", "Clear")).clicked() { out.push(Action::ClearCounts); }
            if ui.small_button(icon(I_COPY, 13.0)).on_hover_text(l(p, "Debug の全文をコピー（報告に貼れる）", "Copy the whole Debug text (to paste in a report)")).clicked() {
                ui.ctx().copy_text(status_text(&v.headline, &v.status));
                out.push(Action::Notice(l(p, "Debug の全文をコピーしました", "Copied the Debug text").into()));
            }
            let tip = if p.debug_wrap { l(p, "折り返し中: 長い行を全部見せる。押すと 1 行に省略（…）", "Wrapping: long lines show in full. Click for one line with …") }
                else { l(p, "1 行に省略中（…）: 全文は行にポインタを乗せる。押すと折り返す", "One line with …: hover a row for the full text. Click to wrap") };
            if ui.selectable_label(p.debug_wrap, icon(I_WRAP, 13.0)).on_hover_text(tip).clicked() { p.debug_wrap = !p.debug_wrap; }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                // The same marks and colors as the rows (see status_list).
                ui.spacing_mut().item_spacing.x = 3.0;
                for (color, words) in [(t.good, l(p, "よい", "OK")), (t.warn, l(p, "見ておく", "check")), (t.bad, l(p, "直す", "fix"))] {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, color);
                    ui.add(egui::Label::new(RichText::new(words).small().color(weak(ui))).truncate());
                    ui.add_space(5.0);
                }
                ui.add(egui::Label::new(RichText::new(l(p, "→ のあとが対処", "After → is what to do")).small().color(weak(ui))).truncate());
            });
        });
    });
    status_list(ui, &v.status, t, p.debug_wrap);
}

/// The lines of the status, scrolled both ways (also the Seat Map's Debug tab).
pub fn status_list(ui: &mut Ui, lines: &[StatusLine], t: &Theme, wrap: bool) {
    egui::ScrollArea::vertical().id_salt("status lines").auto_shrink(false).show(ui, |ui| {
        let fit = |text: RichText| { let l = egui::Label::new(text); if wrap { l.wrap() } else { l.truncate() } };
        for s in lines {
            let color = match s.level { 1 => t.good, 2 => t.warn, 3 => t.bad, _ => weak(ui) };
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
                if s.level == 0 { ui.painter().circle_stroke(rect.center(), 3.5, egui::Stroke::new(1.0, color)); }
                else { ui.painter().circle_filled(rect.center(), 4.0, color); }
                let text = RichText::new(&s.text).monospace().size(t.small + 0.5);
                let r = ui.add(fit(if s.level >= 2 { text.strong() } else { text }));
                if !wrap { r.on_hover_text(&s.text); }
            });
            if let Some(fix) = &s.fix { ui.indent("fix", |ui| { ui.add(fit(RichText::new(format!("→ {fix}")).size(t.small + 0.5).color(color))); }); }
        }
    });
}

/// "name ..... value" (read only in this version).
fn property(ui: &mut Ui, t: &Theme, name: &str, value: String) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, t.body + 6.0], egui::Label::new(RichText::new(name).color(weak(ui))));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width() - 4.0, t.body + 7.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, t.radius as f32, t.button);
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, value, egui::FontId::monospace(t.body - 0.5), t.editable);
    });
}

/// A slider with its number, which can be dragged or clicked and typed; ↺ (or a double click on
/// the name) puts the first value back (ControlView.swift `SliderRow` :1464). `shown`, the range and
/// `default` are as written on screen; the value given back is that divided by `per`. A value
/// outside the range (set by the keys or the Mac) is shown as it is until it is changed here.
#[allow(clippy::too_many_arguments)]
fn slider_row(ui: &mut Ui, t: &Theme, p: &Prefs, name: &str, shown: f64, range: std::ops::RangeInclusive<f64>, default: f64, speed: f64, digits: usize,
    suffix: &str, per: f64) -> Option<f64> {
    ui.horizontal(|ui| {
        let high = t.body + 7.0;
        ui.spacing_mut().interact_size.y = high;
        ui.spacing_mut().item_spacing.x = 4.0;
        let label = ui.add_sized([62.0, high], egui::Label::new(RichText::new(name).color(weak(ui))).truncate().selectable(false).sense(egui::Sense::click()));
        let different = (shown - default).abs() > 1e-9;
        let mut x = shown;
        let number_wide = 60.0;
        ui.spacing_mut().slider_width = (ui.available_width() - number_wide - 30.0).max(40.0);
        let slid = ui.add(egui::Slider::new(&mut x, range.clone()).show_value(false).clamping(egui::SliderClamping::Edits)).changed();
        let w = egui::DragValue::new(&mut x).range(range).clamp_existing_to_range(false).speed(speed).fixed_decimals(digits)
            .suffix(suffix.to_string()).update_while_editing(false);
        let typed = ui.add_sized([number_wide, high], w).changed();
        let tip = if p.japanese { format!("最初の値（{default:.digits$}{suffix}）に戻す。名前のダブルクリックでも戻る") }
            else { format!("Reset to the default ({default:.digits$}{suffix}). Double-clicking the name also resets") };
        let back = ui.add_enabled(different, egui::Button::new(icon(I_RESET, 12.0)).frame(false).min_size(egui::vec2(18.0, high))).on_hover_text(tip);
        if different && (back.clicked() || label.double_clicked()) { return Some(default / per); }
        ((slid || typed) && (x - shown).abs() > 1e-9).then(|| x / per)
    }).inner
}

/// A number of the chosen layer.
#[allow(clippy::too_many_arguments)]
fn number(ui: &mut Ui, t: &Theme, p: &Prefs, out: &mut Vec<Action>, layer: &str, field: Field, name: &str, shown: f64, range: std::ops::RangeInclusive<f64>,
    default: f64, speed: f64, digits: usize, suffix: &str, per: f64) {
    if let Some(v) = slider_row(ui, t, p, name, shown, range, default, speed, digits, suffix, per) {
        out.push(Action::Edit(Change::Number { layer: layer.to_string(), field, value: v }));
    }
}



fn shows_cut(v: &View, layer: &LayerView) -> bool {
    layer.cut.as_ref().is_some_and(|k| v.clips.iter().find(|c| c.id == layer.clip_id).is_some_and(|c| c.cuts.iter().any(|x| &x.id == k)))
}

/// (Japanese, English)
const MESH_FIT: (&str, &str) = ("メッシュを Slice の形に合わせる", "Mesh Follows the Slice's Shape");

/// The switch can be turned on for a layer whose Cut has an outline (not swapped inside out); one
/// that is on can always be turned off.
fn can_fit_mesh(v: &View, layer: &LayerView) -> bool {
    layer.mesh_fit_on || layer.cut.as_ref().is_some_and(|k| v.clips.iter().find(|c| c.id == layer.clip_id)
        .is_some_and(|c| c.cuts.iter().any(|x| &x.id == k && !x.closed_paths().is_empty() && !x.invert)))
}

/// "Fit Mesh to the Slice" and "Release the Fit", in the Layers menu and the preview's (Mac #126, #227).
fn mesh_fit_items(ui: &mut Ui, v: &View, p: &Prefs, layer: &LayerView, out: &mut Vec<Action>) {
    // Fit the mesh to the Slice, and the way back (Mac #126, #227); greyed with the reason in the tooltip.
    let blocker = mesh_fit_blocker(p, v, layer);
    let tip = if layer.mesh_fit_on { l(p, "すでに合わせています", "Already fitted") } else { blocker.unwrap_or(l(p, "メッシュの外周の点を Slice の輪郭に並べ、内側の点を等分に並べ直す", "Puts the mesh's edge points on the Slice's outline and respreads the inside points")) };
    if ui.add_enabled(!layer.mesh_fit_on && blocker.is_none(), egui::Button::new(l(p, "メッシュを Slice の形に合わせる", "Fit Mesh to the Slice"))).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
        out.push(Action::Edit(Change::MeshFit { layer: layer.id.clone(), on: true }));
        ui.close();
    }
    let tip = if layer.mesh_fit_on { l(p, "合わせる前の点とハンドルの位置に戻す", "Brings back the points and handles from before the fit") } else { l(p, "いまは合わせていません", "Not fitted now") };
    if ui.add_enabled(layer.mesh_fit_on, egui::Button::new(l(p, "合わせを解除（合わせる前の点の位置に戻す）", "Release the Fit (back to the points before it)"))).on_hover_text(tip).on_disabled_hover_text(tip).clicked() {
        out.push(Action::Edit(Change::MeshFit { layer: layer.id.clone(), on: false }));
        ui.close();
    }
}

/// Why the mesh can't be fitted to this layer's Slice (None: it can, or it is already fitted) (Mac #227).
fn mesh_fit_blocker(p: &Prefs, v: &View, layer: &LayerView) -> Option<&'static str> {
    if layer.mesh_fit_on { return None; }
    let cut = layer.cut.as_ref().and_then(|k| v.clips.iter().find(|c| c.id == layer.clip_id).and_then(|c| c.cuts.iter().find(|x| &x.id == k)));
    let Some(cut) = cut else { return Some(l(p, "このレイヤーに Slice がありません（Properties の Slice の＋で作る）", "This layer has no Slice (make one with + in Properties)")) };
    if cut.closed_paths().is_empty() { return Some(l(p, "この Slice は四角だけで、形（多角形・ベジェ）がありません。形を描くと合わせられます", "This Slice is only a rectangle. Draw a shape (polygon / Bezier) first")); }
    if cut.invert { return Some(l(p, "内側と外側を入れ替えた Slice には合わせられません（輪郭が画面全体を囲むため）", "A Slice with inside and outside swapped can't be followed (the outline would surround the whole picture)")); }
    None
}

fn cut_words(p: &Prefs) -> &'static str { l(p, "このレイヤーは Slice（映像の一部分）を出しています", "This layer shows a Slice (a part of the movie)") }

/// The Slice panel (Mac SlicePanel): the chosen layer's Slice editor alone, as in Properties.
fn slice_panel(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let p = &*p;
    egui::ScrollArea::vertical().id_salt("slice panel").auto_shrink(false).show(ui, |ui| {
        let layer = e.one_layer(v);
        match layer.and_then(|layer| v.clips.iter().find(|c| c.id == layer.clip_id).map(|c| (layer, c))) {
            Some((layer, c)) => {
                let still = v.cut_still.as_ref().filter(|(of, _)| *of == c.id).map(|(_, tex)| *tex);
                cuts::section(ui, v, p, t, e, out, c, layer, still);
            }
            None => { ui.add(egui::Label::new(RichText::new(l(p, "左の Layers で映像のあるレイヤーを 1 つ選ぶと、ここでその Slice を編集できます", "Select one layer with footage at the left to edit its Slice here")).color(weak(ui))).wrap()); }
        }
    });
}

/// Properties (ControlView.swift :2335, Mac #307): two tabs, what belongs to the selected Layer and what
/// belongs to the Screen it is on (its name and Display, Edge Blend). The chosen tab is kept.
fn properties(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    // Layer / Screen as tabs stacked at the left of what they show (Mac, Akira 2026-12-08: vertical tabs)
    // The tab strip is a band down the whole panel, not only as tall as its two tabs (Mac #444): its colour is
    // laid under the tabs first and sized once the body's height is known.
    let top = ui.cursor().top();
    let (band_slot, line_slot) = (ui.painter().add(egui::Shape::Noop), ui.painter().add(egui::Shape::Noop));
    let mut strip = egui::Rect::NOTHING;
    let body = ui.horizontal_top(|ui| {
        strip = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (k, name) in ["Layer", "Screen"].iter().enumerate() {
                if side_tab(ui, p.prop_tab == k as u8, name).clicked() { p.prop_tab = k as u8; }
            }
        }).response.rect;
        ui.add_space(1.0);
        ui.vertical(|ui| properties_body(ui, v, p, t, e, out));
    }).response.rect;
    let bottom = ui.clip_rect().bottom().max(body.bottom());
    let band = egui::Rect::from_min_max(egui::pos2(strip.left(), top), egui::pos2(strip.right(), bottom));
    ui.painter().set(band_slot, egui::Shape::rect_filled(band, 0.0, t.well));
    let x = band.right() + 0.5;
    ui.painter().set(line_slot, egui::Shape::vline(x, band.y_range(), egui::Stroke::new(1.0, t.line)));
    e.prop_band = Some(band);
}

fn properties_body(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let p = &*p;
    if p.prop_tab == 1 {
        match v.shown() {
            Some(o) => screen_properties(ui, o, p, t, e, out),
            None => { ui.add(egui::Label::new(RichText::new(l(p, "左の Screens で 1 つ選ぶと、ここで Edge Blend を調整できます", "Select a Screen at the left to adjust its Edge Blend here")).color(weak(ui))).wrap()); }
        }
    } else {
        layer_properties(ui, v, p, t, e, out);
    }
    ui.add_space(6.0);
    ui.label(RichText::new(l(p, "数字は左右ドラッグか、押して打つ", "Drag a number or click to type")).small().color(weak(ui)));
}

/// The Layer tab: the selected layer's clip, opacity, Slice, transform, crop, mask, corner pin and mesh.
fn layer_properties(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let Some(o) = v.shown() else { return };
    if e.many_layers() {
        let n = e.layer_picks.picks.len();
        let words = if p.japanese { format!("{n} 本のレイヤーを選んでいます。1 つだけ選ぶと調整できます") } else { format!("{n} layers are selected. Select just one to adjust it") };
        ui.add(egui::Label::new(RichText::new(words).color(weak(ui))).wrap());
    } else if e.chosen_layer(v).is_none() {
        ui.add(egui::Label::new(RichText::new(l(p, "左の Layers で 1 つ選ぶと、ここで位置・大きさ・切り取り・マスク・四隅を調整できます", "Select a layer at the left to adjust its transform, crop, mask and corner pin here")).color(weak(ui))).wrap());
    }
    if let Some(layer) = e.one_layer(v) {
        ui.horizontal(|ui| {
            seat_tag(ui, v, p, t);
            ui.label(RichText::new(format!("{}  {}  ·  {}", layer.number, layer.name, o.name)).strong());
            if shows_cut(v, layer) { ui.label(RichText::new(format!("·  {I_SCISSORS}")).strong()).on_hover_text(cut_words(p)); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([96.0, t.body + 6.0], egui::Label::new(RichText::new(l(p, "映像", "Clip")).color(weak(ui))));
            ui.menu_button(format!("{}  {I_CARET_DOWN}", layer.clip), |ui| {
                replace_menu(ui, v, p, e, out, layer);
            });
        });
        // As the Mac's Inspector: Source, Opacity, then the Cut of the footage (Akira 2026-12-04).
        number(ui, t, p, out, &layer.id, Field::Opacity, l(p, "不透明度", "Opacity"), layer.opacity * 100.0, 0.0..=100.0, 100.0, 0.5, 0, " %", 100.0);
        section(ui, t, e, "cut", "Slice", |ui, e| match v.clips.iter().find(|c| c.id == layer.clip_id) {
            Some(c) => {
                let still = v.cut_still.as_ref().filter(|(of, _)| *of == c.id).map(|(_, tex)| *tex);
                cuts::section(ui, v, p, t, e, out, c, layer, still);
            }
            None => { ui.label(RichText::new(l(p, "このレイヤーには映像がありません", "This layer has no footage")).small().color(weak(ui))); }
        });
        section(ui, t, e, "transform", l(p, "位置・大きさ・回転", "Transform"), |ui, _| {
            number(ui, t, p, out, &layer.id, Field::PosX, l(p, "横の位置", "Position X"), layer.pos[0] * 100.0, -100.0..=100.0, 0.0, 0.2, 1, " %", 100.0);
            number(ui, t, p, out, &layer.id, Field::PosY, l(p, "縦の位置", "Position Y"), layer.pos[1] * 100.0, -100.0..=100.0, 0.0, 0.2, 1, " %", 100.0);
            // not the Cut editor's view zoom (Mac #156): say so where it is pointed at
            ui.scope(|ui| number(ui, t, p, out, &layer.id, Field::Scale, l(p, "大きさ", "Scale"), layer.scale * 100.0, 10.0..=400.0, 100.0, 0.5, 0, " %", 100.0))
                .response.on_hover_text(l(p, "Screen に映る大きさが変わる。Slice 編集窓の「表示 ％」とは別", "Changes how large the layer shows on the Screen. Not the Slice editor's \"View %\""));
            number(ui, t, p, out, &layer.id, Field::Rotation, l(p, "回転", "Rotation"), layer.rotation, -180.0..=180.0, 0.0, 0.5, 1, "°", 1.0);
            if ui.button(l(p, "位置・大きさ・回転を戻す（0）", "Reset Transform (0)")).clicked() { out.push(Action::Edit(Change::ResetTransform { layer: layer.id.clone() })); }
            // Fit / Fill / Centre and the two flips (Mac #386 #387)
            ui.horizontal(|ui| {
                let buttons: [(&str, &str, Action); 5] = [
                    (I_FIT, l(p, "Fit: Screen に収まる最大の大きさにして中央へ", "Fit: the largest size that fits the Screen, centred"), Action::PlaceLayer(crate::warp::PlaceAction::Fit)),
                    (I_FILL, l(p, "Fill: Screen を埋める大きさにして中央へ（はみ出しは切らない）", "Fill: size that covers the Screen, centred (nothing is cut)"), Action::PlaceLayer(crate::warp::PlaceAction::Fill)),
                    (I_CENTRE, l(p, "Centre: 中心を Screen の中心へ（大きさはそのまま）", "Centre: the layer's middle on the Screen's middle (size unchanged)"), Action::PlaceLayer(crate::warp::PlaceAction::Centre)),
                    (I_FLIP_H, l(p, "左右を反転（もう一度押すと戻る）", "Flip left-right (again to undo)"), Action::FlipLayer(true)),
                    (I_FLIP_V, l(p, "上下を反転（もう一度押すと戻る）", "Flip top-bottom (again to undo)"), Action::FlipLayer(false)),
                ];
                for (k, (glyph, tip, act)) in buttons.into_iter().enumerate() {
                    if k == 3 { ui.separator(); }
                    if ui.button(icon(glyph, 15.0)).on_hover_text(tip).clicked() { out.push(act); }
                }
            });
        });
        section(ui, t, e, "crop", l(p, "切り取り・ぼかし", "Crop and Feather"), |ui, _| {
            // the crop frame on the preview (C; Mac #391)
            if ui.add(egui::Button::selectable(v.crop_on, format!("{}  {}", icon(I_CROP, 13.0).text(), l(p, "プレビューに切り抜き枠（C）", "Crop frame on the preview (C)")))).clicked() { out.push(Action::ToggleCrop); }
            let sides = [(Field::CropL, l(p, "左", "Left")), (Field::CropR, l(p, "右", "Right")), (Field::CropT, l(p, "上", "Top")), (Field::CropB, l(p, "下", "Bottom"))];
            for (k, (field, name)) in sides.into_iter().enumerate() {
                number(ui, t, p, out, &layer.id, field, name, layer.crop[k] * 100.0, 0.0..=50.0, 0.0, 0.2, 1, " %", 100.0);
            }
            number(ui, t, p, out, &layer.id, Field::Feather, l(p, "ぼかし", "Feather"), layer.feather * 100.0, 0.0..=25.0, 0.0, 0.2, 1, " %", 100.0);
        });
        let broken = layer.mask.is_some() && !layer.mask_ok;
        let title = format!("{}{}", l(p, "マスク", "Mask"), if broken { " ⚠" } else { "" });
        section(ui, t, e, "mask", &title, |ui, _| {
            let words = layer.mask.clone().unwrap_or_else(|| l(p, "なし", "none").into());
            if broken { ui.add(egui::Label::new(RichText::new(format!("{words}{}", l(p, "（見つからない・読めない）", " (missing or unreadable)"))).color(t.bad)).wrap()); }
            else { ui.add(egui::Label::new(words).truncate()); }
            ui.horizontal(|ui| {
                if ui.button(l(p, "画像を選ぶ…", "Choose Image…")).clicked() { out.push(Action::ChooseMask(layer.id.clone())); }
                if ui.add_enabled(layer.mask.is_some(), egui::Button::new(l(p, "外す", "Remove"))).clicked() { out.push(Action::Edit(Change::Mask { layer: layer.id.clone(), path: None })); }
            });
            let mut invert = layer.mask_invert;
            if ui.add_enabled(layer.mask.is_some(), egui::Checkbox::new(&mut invert, l(p, "白黒を入れ替える", "Invert"))).changed() {
                out.push(Action::Edit(Change::MaskInvert { layer: layer.id.clone(), on: invert }));
            }
        });
        section(ui, t, e, "warp", l(p, "四隅・曲面", "Corner Pin and Mesh"), |ui, _| {
            let editing = v.editing.as_ref().filter(|d| !d.always).map(|d| d.mode);
            let mut grid = v.grid;
            if ui.checkbox(&mut grid, l(p, "確認用の格子（G）", "Grid (G)")).changed() { out.push(Action::ToggleGrid); }
            ui.horizontal(|ui| {
                if ui.selectable_label(editing == Some(Mode::Corners), l(p, "四隅を編集 (E)", "Edit Corners (E)")).clicked() { out.push(Action::EditMode(Mode::Corners)); }
                if ui.add_enabled(layer.pinned, egui::Button::new(l(p, "戻す", "Reset"))).clicked() { out.push(Action::Edit(Change::Corners { layer: layer.id.clone(), corners: None })); }
            });
            ui.horizontal(|ui| {
                if ui.selectable_label(matches!(editing, Some(Mode::Mesh) | Some(Mode::Bezier)), l(p, "曲面を編集 (W)", "Edit Mesh (W)")).clicked() { out.push(Action::EditMode(Mode::Bezier)); }
                if ui.add_enabled(layer.curved, egui::Button::new(l(p, "戻す", "Reset"))).clicked() { out.push(Action::Edit(Change::Mesh { layer: layer.id.clone(), mesh: vec![] })); }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(l(p, "メッシュの分割", "Mesh Size")).color(weak(ui)));
                let n = layer.mesh_points;
                ui.menu_button(format!("{n} × {n}  {I_CARET_DOWN}"), |ui| {
                    for k in 2..=8u64 {
                        if ui.selectable_label(k == n, format!("{k} × {k}")).clicked() && k != n {
                            out.push(Action::Edit(Change::MeshSize { layer: layer.id.clone(), points: k }));
                            ui.close();
                        }
                    }
                }).response.on_hover_text(l(p, "分割を変えると、曲げた形は平らに戻る", "A new size starts flat"));
            });
            let mut fit = layer.mesh_fit_on;
            if ui.add_enabled(can_fit_mesh(v, layer), egui::Checkbox::new(&mut fit, l(p, MESH_FIT.0, MESH_FIT.1)))
                .on_hover_text(l(p, "形（多角形・ベジェ）を描いた Slice のレイヤーで使える。メッシュの外側の点が形の輪郭に並び、点を動かすと形ごと曲がる。切り替えるとメッシュの動かした分は戻る", "For a layer whose Slice has an outline. The mesh's edge points sit on the outline; moving a point bends the shape with it. Switching resets the mesh's moves")).changed() {
                out.push(Action::Edit(Change::MeshFit { layer: layer.id.clone(), on: fit }));
            }
            if layer.mesh_fit_on && layer.mesh_fit_trouble {
                ui.add(egui::Label::new(RichText::new(l(p, "⚠ この形は凹みが深く、点が輪郭の外に出たり、メッシュが折れたりします（4 辺の格子で 1 つの形を覆う方式の限界）。点の数を減らす・凹みを浅くする・Slice を 2 つのレイヤーに分けると直ります。",
                    "⚠ This shape's notch is too deep: points land outside the outline or the mesh folds (a limit of covering one shape with a four-sided lattice). Use fewer points, a shallower notch, or split it over two layers.")).small().color(t.warn)).wrap());
            }
        });
    }
}

/// The Screen tab: a card with the Screen's name and Display, then its Edge Blend.
fn screen_properties(ui: &mut Ui, o: &OutputView, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(icon(I_MONITOR, 16.0));
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(&o.name).strong()).truncate());
                ui.label(RichText::new(format!("Screen · Display {}", o.display + 1)).small().color(weak(ui)));
            });
        });
    });
    section(ui, t, e, "blend", "Edge Blend", |ui, _| {
        let sides = [(Edge::Left, l(p, "左", "Left")), (Edge::Right, l(p, "右", "Right")), (Edge::Top, l(p, "上", "Top")), (Edge::Bottom, l(p, "下", "Bottom"))];
        for (k, (edge, name)) in sides.into_iter().enumerate() {
            if let Some(x) = slider_row(ui, t, p, name, o.blend[k] * 100.0, 0.0..=50.0, 0.0, 0.2, 1, " %", 100.0) {
                out.push(Action::Edit(Change::Blend { screen: o.id.clone(), edge, value: x }));
            }
        }
        if let Some(x) = slider_row(ui, t, p, l(p, "ガンマ", "Gamma"), o.blend[4], 0.5..=4.0, 2.2, 0.01, 2, "", 1.0) {
            out.push(Action::Edit(Change::Blend { screen: o.id.clone(), edge: Edge::Gamma, value: x }));
        }
        ui.add(egui::Label::new(RichText::new(l(p, "Screen の縁を暗くする（2 台のプロジェクターが重なる所）。Screen の幅（高さ）に対する割合で、この Screen のすべてのレイヤーに効く。レイヤーの縁をぼかすのは Crop の「ぼかし」。",
            "Darkens the Screen's edges where two projectors overlap, as a fraction of the Screen's width (height). Applies to every layer on this Screen. To soften a layer's edge, use Feather under Crop.")).small().color(weak(ui))).wrap());
    });
}


/// The machines the master hears (ControlView.swift :1831).
fn peer_table(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme) {
    if v.peers.is_empty() {
        ui.add(egui::Label::new(RichText::new(l(p, "フォロワーはまだ見えない。ほかの機器で SyncPlayer を開くと、ここに並ぶ。", "No followers yet. Open SyncPlayer on other machines and they appear here.")).small().color(weak(ui))).wrap());
        return;
    }
    let seen_id = egui::Id::unique("peer table column widths seen");
    let seen_before: [f32; 4] = ui.ctx().data(|d| d.get_temp(seen_id)).unwrap_or([0.0; 4]);
    let mut seen = [0.0f32; 4];
    let mut cols = p.peer_cols;
    // dragged wider than the panel, the table scrolls sideways
    egui::ScrollArea::horizontal().id_salt("peers").show(ui, |ui| {
        egui::Grid::new("peers").num_columns(4).spacing([8.0, 3.0]).min_col_width(0.0).show(ui, |ui| {
            for (i, title) in [l(p, "名前", "Name"), "Seat", l(p, "ずれ", "Error"), l(p, "版・注意", "Version / Notes")].into_iter().enumerate() {
                crate::cols::title(ui, &mut cols[i], seen_before[i], RichText::new(title).small().color(weak(ui)), p.japanese);
            }
            ui.end_row();
            let cw = cols;
            for r in &v.peers {
                // automatic: no wider than `most`; dragged: the column's own width
                let mut short = |ui: &mut Ui, i: usize, text: RichText, most: f32, tip: &str| {
                    crate::cols::cell(ui, cw[i], &mut seen[i], |ui| {
                        if cw[i] <= 0.0 { ui.set_max_width(most); }
                        ui.add(egui::Label::new(text.small()).truncate().show_tooltip_when_elided(false)).on_hover_text(tip);
                    });
                };
                short(ui, 0, RichText::new(&r.name), 80.0, &r.name);
                let seat = r.seat.clone().unwrap_or("—".into());
                if r.clash { short(ui, 1, RichText::new(format!("⚠ {seat}")).color(t.warn), 60.0, l(p, "同じ Seat の機器がほかにもあります。どちらかの Seat を変えてください", "Another machine is in the same seat. Change the seat on one of them")); }
                else { short(ui, 1, RichText::new(&seat), 60.0, &seat); }
                let err = r.err.map(|e| format!("{e:.1} ms")).unwrap_or("—".into());
                short(ui, 2, RichText::new(&err).monospace(), 70.0, &err);
                short(ui, 3, RichText::new(&r.note).color(if r.bad { t.warn } else { t.weak }), 80.0, &r.note);
                ui.end_row();
            }
        });
    });
    p.peer_cols = cols;
    ui.ctx().data_mut(|d| d.insert_temp(seen_id, seen));
}

/// The rest of Setup (ControlView.swift "This Mac" :1869, "Exhibition Setup" :1896, "Checks and
/// Troubleshooting" :1909).
fn setup_this_pc(ui: &mut Ui, v: &View, p: &Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>) {
    let yes = |on: bool| if on { l(p, "はい", "Yes") } else { l(p, "いいえ", "No") };
    section(ui, t, e, "thispc", "This PC", |ui, _| {
        egui::Grid::new("this pc").num_columns(2).spacing([10.0, 3.0]).show(ui, |ui| {
            let rows = [(l(p, "名前", "Name"), v.pc_name.clone()), (l(p, "版", "Version"), v.version.clone()),
                (l(p, "役", "Role"), if v.is_master { l(p, "マスター", "Master") } else { l(p, "フォロワー", "Follower") }.to_string()),
                (l(p, "展示のマスター", "Exhibition master"), yes(p.exhibit_master).to_string()),
                (l(p, "操作の窓なしで開始", "Start without window"), yes(p.hide_control).to_string()),
                (l(p, "ログインで開く", "Open at login"), yes(v.opens_at_login).to_string()),
                (l(p, "ショー", "Show"), v.show_name.clone())];
            for (what, value) in rows {
                ui.label(RichText::new(what).color(weak(ui)));
                ui.add(egui::Label::new(value).truncate());
                ui.end_row();
            }
        });
        if ui.button(l(p, "設定…（Ctrl+,）", "Settings… (Ctrl+,)")).clicked() { out.push(Action::Settings); }
    });
    section(ui, t, e, "exhibit", l(p, "展示の準備（設置のとき 1 回）", "Exhibition Setup (once)"), |ui, _| {
        let note = |ui: &mut Ui, words: &str| { ui.add(egui::Label::new(RichText::new(words).small().color(weak(ui))).wrap()); ui.add_space(4.0); };
        let mut on = v.opens_at_login;
        if ui.checkbox(&mut on, l(p, "ログインしたら SyncPlayer を開く", "Open SyncPlayer at Login")).changed() { out.push(Action::SetOpenAtLogin(on)); }
        note(ui, l(p, "全台で入れる。サインインするだけで、前に開いたショーを、この PC の Seat・全画面・音で開きます。この版の exe の場所を覚えます（動かしたら入れ直す）。",
            "Turn on for all machines. Signing in opens the last show in this PC's seat. It remembers where this exe is (turn it on again after moving it)."));
        let mut on = p.hide_control;
        if ui.checkbox(&mut on, l(p, "起動したとき操作の窓を出さない", "Start Without the Control Window")).changed() { out.push(Action::SetHideControl(on)); }
        note(ui, l(p, "展示でフォロワーだけをする PC に入れる。操作の窓は S で出し入れできます。", "For machines that only follow. S shows and hides the control window."));
        // Sync / No-Sync is shown here, and changed only in its own window with a confirmation (Akira 2026-12-06:
        // not a power-button-like switch; docs/design/sync-onoff-passphrase.md). It takes effect at once.
        ui.horizontal(|ui| {
            ui.label(format!("{}: {}", l(p, "同期", "Sync"), sync_state(v, p, crate::passphrase::exists())));
            if ui.button(l(p, "Sync 設定…", "Sync Settings…")).clicked() { open_sync_window(ui, v); }
        });
        note(ui, l(p, "変えるのは、メニューバーの Sync ▸ Sync 設定…（ここのボタンも同じ窓を開く）。No-Sync のときは、ネットワークに何も出さず、何も聞かず、この PC だけで再生する（標準）。",
            "To change it: menu bar ▸ Sync ▸ Sync Settings… (this button opens the same window). In No-Sync this PC sends and hears nothing on the network and plays alone (default)."));
        let mut on = p.exhibit_master;
        if ui.checkbox(&mut on, l(p, "この PC を展示のマスターにする", "Make This PC the Exhibition Master")).changed() { out.push(Action::SetExhibitMaster(on)); }
        note(ui, l(p, "全台のうち 1 台だけに入れる。入れるとすぐマスターになり、次から開くとマスターで始まって 3 秒後に自動で再生します。",
            "One machine only. It becomes master now, and from then on starts as master and plays 3 s after opening."));
    });
    section(ui, t, e, "trouble", l(p, "点検と困ったとき", "Checks and Troubleshooting"), |ui, _| {
        let mut on = v.show_ident;
        if ui.checkbox(&mut on, l(p, "名前とディスプレイの番号を大きく出す（N）", "Show Names and Display Numbers (N)")).changed() { out.push(Action::ShowIdent(on)); }
        ui.add(egui::Label::new(RichText::new(l(p, "どの PC のどのディスプレイかを確かめる。マスターで入れると全台に出ます。", "Find which machine and display is which. On the master it shows on all machines.")).small().color(weak(ui))).wrap());
        let mut on = v.show_info;
        if ui.checkbox(&mut on, l(p, "動作確認の文字を出す（I）", "Show Info Text (I)")).changed() { out.push(Action::ShowInfo(on)); }
        if ui.add_enabled(v.is_master, egui::Button::new(l(p, "全台を頭からやり直す（R）", "Restart All from the Top (R)"))).on_disabled_hover_text(l(p, "マスターで操作します", "Done on the master")).clicked() { out.push(Action::Home); }
        ui.add(egui::Label::new(RichText::new(l(p, "1 台だけ映らない・ずれるときは、その機器の SyncPlayer を終了して開き直します（数秒でそろう）。全部止まったときは、展示のマスターを開き直します。",
            "If one machine is blank or off, quit SyncPlayer on it and open it again (syncs in seconds). If all stopped, reopen the exhibition master.")).small().color(weak(ui))).wrap());
    });
}

/// A choice among a few words.
fn choice(ui: &mut Ui, current: &mut u8, names: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (k, name) in names.iter().enumerate() {
            if tab_button(ui, *current == k as u8, *name).clicked() { *current = k as u8; }
        }
    });
}

/// Properties (0), Setup (1) or Guide (2); the tab row is the area's.
fn right(ui: &mut Ui, v: &View, p: &mut Prefs, t: &Theme, e: &mut Edit, out: &mut Vec<Action>, which: u8) {
    egui::ScrollArea::vertical().id_salt(("right area", which)).auto_shrink(false).show(ui, |ui| match which {
        1 => {
            section(ui, t, e, "check", "Pre-show Check", |ui, _| crate::guide::check_list(ui, v, p, out));
            section(ui, t, e, "appearance", l(p, "この PC の見た目", "This PC's appearance"), |ui, _| {
                ui.label(RichText::new(l(p, "色", "Colors")).small().color(weak(ui)));
                let colors = [l(p, "Windows に合わせる", "System"), l(p, "ライト", "Light"), l(p, "ダーク", "Dark")].map(String::from);
                choice(ui, &mut p.theme, &colors.each_ref().map(String::as_str));
                ui.label(RichText::new(l(p, "言語", "Language")).small().color(weak(ui)));
                ui.horizontal(|ui| {
                    if tab_button(ui, p.japanese, "日本語").clicked() { p.japanese = true; }
                    if tab_button(ui, !p.japanese, "English").clicked() { p.japanese = false; }
                });
            });
            section(ui, t, e, "machines", "Connected Machines", |ui, _| {
                if ui.button("Seat Map").on_hover_text(l(p, "全部の Seat と機器を図で見る（Ctrl+Shift+M）", "See every seat and machine as a map (Ctrl+Shift+M)")).clicked() { out.push(Action::SeatMap); }
                if v.is_master { peer_table(ui, v, p, t); }
            });
            setup_this_pc(ui, v, p, t, e, out);
        }

        2 => crate::guide::steps(ui, v, p, out),
        _ => properties(ui, v, p, t, e, out),
    });
}

#[cfg(test)]
#[path = "panels_tests.rs"]
pub(crate) mod tests;
