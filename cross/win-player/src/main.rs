//! SyncPlayer Windows player: opens a .syncshow, shows one seat's outputs (its Screens), a window
//! each, drawn like the Mac (layers with position / scale / rotation,
//! corner pin, mesh, crop, feather, mask, opacity, and the Screen's edge blend), and follows a
//! SyncPlayer master (protocol 1, docs/protocol.md), or is the master itself.
//!
//! Usage: win-player <show.syncshow> [--seat B] [--size 1920x1080] [--name NAME] [--master [--to IP,IP]] [--local]
//!   --follower   start as a follower even on the exhibition master (as --master gives the role)
//!   --no-ask     quit without asking (tests)
//!   --audio / --mute  sound on / off for this start (else as saved for the seat; else only a master)
//!   --broadcast ADDR  as master, send the beacon to this broadcast address (as the Mac's)
//!                     instead of each adapter's subnet
//!   --no-control  start without the control window (S shows it)
//!   --no-save     never write the show file (tests, pictures)
//!   --dark, --control-size WxH: the control window's colours and size for this start (for pictures)
//!   --seat   seat name (default: the first seat)
//!   --size   largest size movies are decoded at, aspect kept (default 1920x1080)
//!   --name   name reported to the master / announced as master (default: the computer name)
//!   --master start as the master (as M); --to: also send the beacon to these addresses (unicast)
//!   --fullscreen  start full screen
//!   --exhibit     for exhibitions: full screen, no status, no mouse pointer (I shows the status)
//!   (no show given: the one opened last time, with the seat chosen last time for it)
//!   --local  no master: play from 0 on this PC's own clock (to check the picture)
//!   --beacon-port N  listen for beacons on another port (tests with examples/fake_master only)
//!   --no-broadcast   as master, send the beacon only to this PC and --to (tests: leaves other masters alone)
//! Keys: double-click = full screen, Esc = back to a window, I = hide/show the status,
//!   S = show/hide the control window (panels.rs), Ctrl+O = open a show, Ctrl+Shift+M = Seat Map,
//!   Ctrl+Shift+E = Collect Files,
//!   F = the chosen Screen full screen, D = to the next display, O = next Screen, A = sound on / off, M = become the master / step down. As master: space = play/stop, ← → = one frame (shift: 1 s),
//!   ↑ or R = to the start, ↓ = 3 s before the loop point (as on the Mac).
//!   Every key: keys.rs (Ctrl+/ shows the list, H shows it on the Screens).
//! Log: follow-log.csv, one line per second, in the folder it was started from (started by Windows
//! at login, from inside the Windows folder: in %APPDATA%\SyncPlayer).
#![windows_subsystem = "windows"]
#![recursion_limit = "256"]

mod audio;
mod guides;
mod crop;
mod passphrase;
mod menu;
mod winmenu;
mod clip;
mod cues;
mod clipfiles;
mod collect;
mod cols;
mod control;
mod decoder;
mod devices;
mod edit;
mod editing;
mod font;
mod folders;
mod fonts;
mod getfootage;
mod gpu;
mod grab;
mod guide;
mod handles;
mod keys;
mod layout_draw;
mod lists;
mod marks;
mod master;
mod memory;
mod net;
mod panels;
mod picks;
mod recent;
mod screens;
mod seatmap;
mod seats;
mod settings;
mod sharing;
mod show;
#[cfg(windows)]
mod single;
mod storage;
mod store;
mod theme;
mod thumbs;
mod timefmt;
mod ui;
mod meshfit;
mod warnhelp;
mod warp;
mod zoom;

use clip::ClipPlayer;
use std::io::Write;
use std::net::{IpAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};
use syncplayer_proto::{follower::Follower, Message, Schedule, BEACON_PORT, CLOCK_PORT};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "-win");
/// The short commit this build is from (build.rs), shown with the version in the header and the title.
const COMMIT: &str = env!("SYNCPLAYER_COMMIT");
/// "0.4.1 (9beba6c)": what the header and the control window's title show (as the Mac, Akira 2026-12-07).
fn version_label() -> String { format!("{} ({COMMIT})", env!("CARGO_PKG_VERSION")) }

struct Args { show: String, seat: Option<String>, w: u32, h: u32, name: String, local: bool, beacon_port: u16,
    master: bool, to: Vec<String>, no_broadcast: bool, broadcast: Option<std::net::Ipv4Addr>, fullscreen: bool, exhibit: bool, no_control: bool, dark: bool, no_save: bool, control_size: Option<(u32, u32)>, audio: Option<bool>, follower: bool, no_ask: bool, multi: bool,
    /// --sync on|off: sync for this launch (else the setting, default off; --master / --follower alone do not turn Sync on).
    sync: Option<bool>,
    /// --passphrase XXXX-XXXX-XX: the room's passphrase for this launch only (tests, automation); not saved.
    passphrase: Option<String> }

fn parse_args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let mut out = Args { show: String::new(), seat: None, w: 1920, h: 1080,
        name: std::env::var("COMPUTERNAME").unwrap_or("Windows".into()), local: false, beacon_port: BEACON_PORT,
        master: false, to: vec![], no_broadcast: false, broadcast: None, fullscreen: false, exhibit: false, no_control: false, dark: false, no_save: false, control_size: None, audio: None, follower: false, no_ask: false, multi: false, sync: None, passphrase: None };
    while let Some(x) = a.next() {
        match x.as_str() {
            "--seat" => out.seat = a.next(),
            "--name" => out.name = a.next().unwrap_or(out.name),
            "--local" => out.local = true,
            "--master" => out.master = true,
            "--fullscreen" => out.fullscreen = true,
            "--exhibit" => { out.exhibit = true; out.fullscreen = true; }
            "--no-broadcast" => out.no_broadcast = true,
            "--broadcast" => out.broadcast = Some(a.next().and_then(|s| s.parse().ok()).ok_or("--broadcast wants an IPv4 address, e.g. 192.168.1.255")?),
            "--no-control" => out.no_control = true,
            "--no-save" => out.no_save = true,
            "--audio" => out.audio = Some(true),
            "--follower" => out.follower = true,
            "--passphrase" => out.passphrase = Some(a.next().filter(|p| passphrase::is_valid(p)).ok_or("--passphrase wants 10 letters or digits, like K7QM-4XNP-R2")?),
            "--sync" => out.sync = match a.next().unwrap_or_default().to_lowercase().as_str() { "on" => Some(true), "off" => Some(false), _ => return Err("--sync wants on or off".into()) },
            "--no-ask" => out.no_ask = true,
            // A test launch that may run beside the real one (its own --beacon-port / --no-save / --local).
            "--multi" => out.multi = true,
            "--mute" => out.audio = Some(false),

            "--dark" => out.dark = true,
            "--control-size" => {
                let s = a.next().unwrap_or_default();
                let (w, h) = s.split_once('x').ok_or("--control-size wants WxH")?;
                out.control_size = Some((w.parse().map_err(|_| "bad --control-size")?, h.parse().map_err(|_| "bad --control-size")?));
            }
            "--to" => out.to.extend(a.next().unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())),
            "--beacon-port" => out.beacon_port = a.next().and_then(|p| p.parse().ok()).ok_or("bad --beacon-port")?,
            "--size" => {
                let s = a.next().unwrap_or_default();
                let (w, h) = s.split_once('x').ok_or("--size wants WxH, e.g. 1920x1080")?;
                out.w = w.parse().map_err(|_| "bad --size")?;
                out.h = h.parse().map_err(|_| "bad --size")?;
                // even sizes keep ffmpeg's scaler simple
                out.w = out.w.clamp(16, 7680) & !1; out.h = out.h.clamp(16, 4320) & !1;
            }
            _ if out.show.is_empty() && !x.starts_with("--") => out.show = x,
            _ => return Err(format!("unknown argument {x}")),
        }
    }
    // No show given: the one opened last time (an exhibition PC just starts the player).
    if out.show.is_empty() { if let Some(p) = memory::last_show() { out.show = p.to_string_lossy().to_string(); } }
    // First start by double-click (nothing remembered, nothing given): ask for a show instead of failing.
    #[cfg(windows)]
    if out.show.is_empty() {
        if let Some(p) = rfd::FileDialog::new().set_title("Open a .syncshow").add_filter("SyncPlayer show", &["syncshow"]).pick_file() { out.show = p.to_string_lossy().to_string(); }
    }
    if out.show.is_empty() { return Err("usage: win-player <show.syncshow> [--seat B] [--size 1920x1080] [--name NAME] [--master [--to IP,IP]] [--fullscreen] [--exhibit] [--local]\n(no show to open yet: give one the first time)".into()); }
    Ok(out)
}

/// Master at start: as --master / --follower say, else the exhibition master (AppModel.swift :321).
/// Sync on for this run: --sync, else the setting (default off); --master / --follower alone do not turn it on. --local never syncs.
fn sync_wanted(a: &Args, p: &panels::Prefs) -> bool { !a.local && a.sync.unwrap_or(p.sync) }
/// The socket the master's beacons come to (Sync only).
fn open_beacon(port: u16) -> Result<UdpSocket, String> {
    let s = UdpSocket::bind(("0.0.0.0", port)).map_err(|e| format!(
        "cannot listen on UDP {port} ({e}). Is another follower (follow.exe, win-player) running?"))?;
    s.set_nonblocking(true).map_err(|e| format!("beacon socket: {e}"))?;
    Ok(s)
}

type Pongs = std::sync::mpsc::Receiver<(Vec<u8>, f64)>;
/// The follower's clock socket and the thread that reads its answers. Sync off: it stays on this PC
/// (127.0.0.1), so Windows asks no firewall question. The flag stops the thread (the socket opened again).
fn open_clock(sync_on: bool, start: Instant) -> Result<(UdpSocket, Pongs, std::sync::Arc<std::sync::atomic::AtomicBool>), String> {
    use std::sync::atomic::Ordering;
    let clock = UdpSocket::bind((if sync_on { "0.0.0.0" } else { "127.0.0.1" }, 0)).map_err(|e| format!("clock socket: {e}"))?;
    let (ptx, pongs) = std::sync::mpsc::channel();
    let reader = clock.try_clone().map_err(|e| format!("clock socket: {e}"))?;
    let _ = reader.set_read_timeout(Some(std::time::Duration::from_millis(200)));
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    std::thread::spawn(move || {
        let mut b = [0u8; 2048];
        while !stop2.load(Ordering::SeqCst) {
            match reader.recv_from(&mut b) {
                Ok((n, _)) => {
                    let t4 = start.elapsed().as_secs_f64();
                    let Some(body) = syncplayer_proto::sp2_net::open_udp(&b[..n]) else { continue };
                    if ptx.send((body, t4)).is_err() { break; }
                }
                // Windows reports a ping that met a closed port (a master that quit) as an error on
                // the next receive (WSAECONNRESET). Keep reading: the next master's answers come here.
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        }
    });
    Ok((clock, pongs, stop))
}

fn start_role(a: &Args, p: &panels::Prefs) -> bool { if a.master || a.follower { a.master } else { p.exhibit_master && !a.local } }

/// Whether a Screen (full screen or a window) shows the status text, as this PC was left.
fn info_visible(full: bool, p: &panels::Prefs) -> bool { if full { p.info_on_full } else { !p.info_hidden } }

/// What a PC that becomes master goes on with, in its own clock: its own schedule just after
/// stepping down, else the one it follows (its master seen or not).
fn taken_over(hold: Option<&Schedule>, followed: Option<&Schedule>, offset: Option<f64>) -> Option<Schedule> {
    if let Some(h) = hold { return Some(h.clone()); }
    let mut s = followed?.clone();
    s.anchor_host -= offset?;
    Some(s)
}

/// Text in composed form (NFC).
pub(crate) fn composed(s: &str) -> String { unicode_normalization::UnicodeNormalization::nfc(s).collect() }

/// The key of a movie's second voice, the right channel on its own output (Mac #484).
pub(crate) const RIGHT_VOICE: &str = "\u{1f}R";

/// This PC's own SyncPlayer folder, %APPDATA%\SyncPlayer (settings, passphrase, backups, received shows…).
/// The only place that reads APPDATA. Under `cargo test` it is a fresh folder in the temp folder instead, so tests
/// never read or change the real settings of the PC they run on (NAKA-MOUSE builds and tests next to the resident
/// app; Mac #481 did the same for XCTest). The test `only_app_folder_reads_appdata` keeps it so.
pub(crate) fn app_folder() -> Option<std::path::PathBuf> {
    if cfg!(test) { return Some(std::env::temp_dir().join(format!("syncplayer-test-{}", std::process::id()))); }
    std::env::var_os("APPDATA").map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .map(|b| b.join("SyncPlayer"))
}

/// Where the log files go: the folder the player was started from, unless that is inside Windows'
/// own folder (a start at login), then %APPDATA%\SyncPlayer.
pub(crate) fn log_folder() -> std::path::PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    let windows = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    let appdata = app_folder();
    let folder = pick_log_folder(&here, &windows, appdata);
    let _ = std::fs::create_dir_all(&folder);
    folder
}

fn pick_log_folder(here: &std::path::Path, windows: &str, appdata: Option<std::path::PathBuf>) -> std::path::PathBuf {
    let inside = here.as_os_str().is_empty() || here.to_string_lossy().to_lowercase().starts_with(&windows.to_lowercase());
    match appdata { Some(a) if inside => a, _ => here.to_path_buf() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests use a temp folder, never this PC's own %APPDATA%\SyncPlayer, and only app_folder reads APPDATA.
    #[test]
    fn only_app_folder_reads_appdata() {
        let f = app_folder().expect("a folder");
        assert!(f.starts_with(std::env::temp_dir()), "{f:?}");
        assert!(crate::storage::standard().starts_with(std::env::temp_dir()));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let needle = ["var_os(\"", "APPDATA\")"].concat();
        let mut found = vec![];
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            found.extend(std::iter::repeat_n(entry.file_name().to_string_lossy().to_string(), text.matches(&needle).count()));
        }
        assert_eq!(found, vec!["main.rs".to_string()], "read APPDATA through app_folder()");
    }

    /// Mac #206: sound only from a movie on the seat's layers.
    #[test]
    fn sound_comes_only_from_a_movie_on_the_layers() {
        // an older show's one sound: the chosen movie while a layer shows it, else the first on the layers; none without layers
        let heard = |chosen: Option<&str>, layers: &[&str]| -> Vec<String> {
            let mut seat = serde_json::json!({ "name": "A", "outputs": [{ "layers": layers.iter().map(|c| serde_json::json!({ "clipID": c })).collect::<Vec<_>>() }] });
            if let Some(c) = chosen { seat["audioClip"] = serde_json::json!(c); }
            edit::seat_sounds(&serde_json::json!({ "seats": [seat] }), "A").into_iter().filter(|r| !r.muted).map(|r| r.clip).collect()
        };
        assert_eq!(heard(Some("c3"), &["c2", "c3"]), ["c3"], "the chosen one, on a layer");
        assert_eq!(heard(Some("c1"), &["c2", "c3"]), ["c2"], "not on a layer: the first on the layers");
        assert_eq!(heard(None, &["c2", "c3"]), ["c2"]);
        assert!(heard(Some("c1"), &[]).is_empty(), "no layers: no sound");
        let sh = show::ShowFile::parse(r#"{"clips":[{"id":"c1","path":"a.mp4"},{"id":"c2","path":"b.mp4"}],
            "seats":[{"name":"A","outputs":[{"layers":[{"clipID":"c2"},{"clipID":"c1"},{"clipID":"c2"}]}]}]}"#, std::path::Path::new("x.syncshow")).unwrap();
        assert_eq!(layer_clip_ids(&sh.seats[0]), ["c2", "c1"]);
    }

    /// 回帰項目 19: a full screen opened by itself (login) has no words on it.
    #[test]
    fn a_full_screen_has_no_words_until_asked_for() {
        let mut p = panels::tests::Ui2::new().prefs;
        assert!((p.info_hidden, p.info_on_full) == (false, false), "as first started");
        assert!(!info_visible(true, &p) && info_visible(false, &p));
        (p.info_on_full, p.info_hidden) = (true, false);
        assert!(info_visible(true, &p) && info_visible(false, &p));
        (p.info_on_full, p.info_hidden) = (false, true);
        assert!(!info_visible(true, &p) && !info_visible(false, &p));
    }

    /// 回帰項目 20: with the master gone, what is followed goes on, and M takes it over playing.
    #[test]
    fn a_followed_schedule_goes_on_without_its_master() {
        let mut f = Follower::new();
        let s = Schedule { epoch: 5, playing: true, anchor_host: 1000.0, anchor_media: 3.0, cycle: Some(10.0) };
        let mut b = Message::new("b");
        (b.s, b.mid, b.since) = (Some(s.clone()), Some("m".into()), Some(1.0));
        f.on_beacon(&b, "10.0.0.1", 0.0);
        for id in 1..=8 {
            let _ = f.ping_due(id as f64 * 0.1, "pc", "v", None, 0.0);
            let mut q = Message::new("q");
            (q.id, q.t1, q.t2, q.t3) = (Some(id), Some(0.1), Some(900.101), Some(900.101));
            f.on_pong(&q, 0.102);
        }
        // an hour without a beacon: still the same schedule and offset
        assert!(!f.master_alive(3600.0));
        let off = f.offset().expect("the clock stays learned");
        assert!((off - 900.0).abs() < 0.01, "{off}");
        let mine = taken_over(None, f.schedule.as_ref(), f.offset()).expect("taken over");
        assert!(mine.playing && mine.epoch == 5);
        assert!((mine.timeline(3600.0, 0.0) - s.timeline(3600.0, off)).abs() < 1e-9, "no jump on taking over");
        assert_eq!(taken_over(None, None, Some(1.0)), None);
    }

    #[test]
    fn logs_leave_the_windows_folder_and_names_are_composed() {
        let data = Some(std::path::PathBuf::from(r"C:\Users\a\AppData\Roaming\SyncPlayer"));
        assert_eq!(pick_log_folder(std::path::Path::new(r"C:\WINDOWS\system32"), r"C:\Windows", data.clone()), data.clone().unwrap());
        assert_eq!(pick_log_folder(std::path::Path::new(r"D:\show"), r"C:\Windows", data), std::path::PathBuf::from(r"D:\show"));
        // か + combining voiced mark (as a Mac names files) reads as が
        assert_eq!(composed("\u{304b}\u{3099}.mp4"), "\u{304c}.mp4");
    }
}

/// Shown as a message box, since the app has no console.
fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    #[cfg(windows)]
    {
        let text: Vec<u16> = format!("{msg}\0").encode_utf16().collect();
        let title: Vec<u16> = "SyncPlayer win-player\0".encode_utf16().collect();
        #[link(name = "user32")]
        unsafe extern "system" { fn MessageBoxW(h: isize, t: *const u16, c: *const u16, f: u32) -> i32; }
        unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10); }
    }
    std::process::exit(1);
}

struct App {
    args: Args,
    /// The show that is open, its seats, and what the control window lists.
    path: std::path::PathBuf,
    seats: Vec<String>,
    outputs: Vec<panels::OutputView>,
    /// (clip id, row) for every movie of the show, also other seats'.
    clip_views: Vec<(String, panels::ClipView)>,
    control: Option<ui::Control>,
    /// The Seat Map's window, and a wish for it (opening a window needs the event loop).
    seat_map: Option<ui::Control>,
    /// What is being typed, chosen or asked in the Seat Map's own window.
    map_edit: panels::Edit,
    want_seat_map: bool,
    /// Collect Files: its window, a wish for it, and what it is set to.
    collect_window: Option<ui::Control>,
    want_collect: bool,
    collecting: collect::State,
    settings_window: Option<ui::Control>,
    want_settings: bool,
    /// Whether Windows opens this player at login (read at start and after a change).
    opens_at_login: bool,
    /// When the exhibition master starts playing by itself, and whether another master took over.
    autoplay_at: Option<f64>,
    exhibit_taken_over: bool,
    /// Asked to end.
    quit: bool,
    prefs: panels::Prefs,
    /// A file dialog open on another thread, and what comes of it.
    picking: Option<std::sync::mpsc::Receiver<control::Picked>>,
    /// The show's JSON as it is now (edit.rs), and its file (store.rs).
    doc: serde_json::Value,
    store: store::Store,
    notice: Option<(String, Instant)>,
    /// The schedule the picture follows now, and its clock offset.
    shown: Option<(Schedule, f64)>,
    ctrl: bool,
    alt: bool,
    /// N: names and display numbers; T: layer names; H: the keys. On the Screens, this launch only.
    show_ident: bool,
    show_labels: bool,
    show_help: bool,
    /// The master's N as last drawn.
    ident_seen: bool,
    /// The last pre-show check, and whether Windows is being kept awake.
    checks: Option<Vec<guide::Item>>,
    awake: bool,
    keys_window: Option<ui::Control>,
    want_keys: bool,
    /// File ▸ Quit: asked like the window's close button (needs the event loop).
    want_quit: bool,
    /// Files dragged from Explorer onto the control window, added to Footage together.
    dropped_files: Vec<std::path::PathBuf>,
    /// The seat's Screens, the chosen one, their windows, and the connected displays.
    screens: Vec<screens::Screen>,
    selected: String,
    wins: Vec<screens::Win>,
    displays: Vec<screens::Display>,
    windows_dirty: bool,
    next_display_check: Instant,
    /// --fullscreen / --exhibit until a Screen is made full or windowed by hand.
    force_full: bool,
    /// Layers waiting for their Screen's window.
    pending_layers: Vec<(String, Vec<gpu::LayerSpec>)>,
    /// How many of `clips` this seat plays; the rest are the looked-at seat's (preview only).
    own_clips: usize,
    /// Another seat whose Screens are shown and edited here (Mac #148/#173); None: this seat's.
    other: Option<Other>,
    /// Corner or mesh editing (E / W), the chosen point, and where a held point was last.
    edit_mode: handles::Mode,
    handle: usize,
    handle_drag: Option<(f64, f64)>,
    /// Bezier mode: the mesh point whose handles show (the last one picked).
    anchor: usize,
    /// The hand tool (P): a left drag in the preview pans it; without it, a drag edits the layer (E).
    hand: bool,
    /// The crop frame on the preview (C; Mac #391), and the handle held with the crop when it was taken.
    crop_key: bool,
    crop_hold: Option<(usize, crate::crop::Sides)>,
    /// What a left drag on the preview's picture is doing while editing (move, turn, scale).
    gesture: Option<editing::Gesture>,
    /// The frame around several picked layers held in the preview (Mac #435), and how many such drags there were.
    group: Option<editing::Group>,
    group_drags: u64,
    /// The preview's snapping (Mac #379): its reach (6 px of the preview, as fractions of the Screen), Ctrl
    /// held (the opposite of the switches), and the magenta guides of the drag going on (x lines, y lines).
    snap_tol: (f64, f64),
    snap_rev: bool,
    guides: (Vec<f32>, Vec<f32>),
    /// The Cut paths mode of the preview (Mac #167): on, the picked points (path, point), and the
    /// point or handle held with the Cut as it was and the held place (the Cut's own, y down).
    cut_path_on: bool,
    cut_picks: std::collections::BTreeSet<(usize, usize)>,
    cut_drag: Option<(editing::CutTarget, show::Cut, (f64, f64))>,
    /// The pointer on the Screen window (pixels).
    pointer: (f64, f64),
    seat_name: String,
    /// This PC's seat by id (it stays when the seat is renamed), and whether the question which
    /// seat this PC is waits for an answer.
    seat_id: String,
    choose_seat: bool,
    file_label: String,
    clips: Vec<ClipPlayer>,
    /// The movies whose sound this seat may play (those on its layers), and what the show says about playing sound.
    audio: Vec<Source>,
    audio_saved: Option<bool>,
    /// This PC plays sound (the seat's switch), and the sounds playing now, one for each movie switched on.
    sound_on: bool,
    voices: Vec<(String, audio::Sound)>,
    /// The Footage preview's sound (Mac #380): its file and where its player is, and the voice playing it.
    preview: Option<(std::path::PathBuf, Schedule)>,
    preview_voice: Option<audio::Sound>,
    missing: Vec<String>,
    // network
    /// Sync is on now (else nothing is opened or sent and this PC plays alone). Changed in place by
    /// Sync Settings, without reopening (apply_sync, Akira 2026-12-06).
    sync: bool,
    /// The room's passphrase in use (None in No-Sync).
    room: Option<String>,
    beacon: Option<UdpSocket>,
    clock: UdpSocket,
    /// Stops the clock socket's reader thread when the socket is opened again.
    clock_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Pongs with their receive time, read on their own thread: drawing waits for the display's
    /// refresh, and a pong read late would look like a longer round trip.
    pongs: std::sync::mpsc::Receiver<(Vec<u8>, f64)>,
    f: Follower,
    /// Cue commands and live values from the followed master, and the cue layers they play (cues.rs).
    cues: cues::Cues,
    /// This PC is the master (M or --master): it owns the schedule.
    master: Option<master::Master>,
    /// Handing the show to followers / taking the master's (sharing.rs).
    sharing: sharing::Sharing,
    footage: getfootage::Footage,
    /// The master's list of every machine (devices.rs).
    devlist: devices::DevList,
    /// After stepping down: the schedule (this PC's clock) that goes on until the new master's
    /// clock is known, so the picture does not stop.
    hold: Option<Schedule>,
    loop_together: bool,
    loop_fixed: f64,
    loop_clip: Option<String>,
    serial: u64,
    master_ip: Option<IpAddr>,
    start: Instant,
    next_ping: f64,
    /// The seat the master last gave this PC (so one chosen by hand afterwards stays).
    last_assign: Option<String>,
    /// The last beacon `se` taken (Mac #190).
    last_editing: Option<Vec<String>>,
    switch: seats::Switch,
    /// What the ping's `sc` says (seats.rs `chosen`).
    seat_chosen: Option<bool>,
    tick_err: f64,
    // follow stats
    max_abs_err: f64,
    loops: u32,
    last_cycle: Option<i64>,
    log: Option<std::fs::File>,
    next_log: f64,
    // picture
    gpu: Option<gpu::Gpu>,
    /// Last frame serial uploaded, per clip.
    uploaded: Vec<u64>,
    overlay_dirty: bool,
    dirty: bool,
    status: Vec<String>,
    next_status: f64,
    /// --exhibit: no status text on any Screen until it is asked for.
    info_off_for_start: bool,
    last_click: Option<Instant>,
    shift: bool,
}

/// A movie whose sound a seat may play (AppModel.swift applyAudio :1673).
#[derive(Clone, Default)]
struct Source { id: String, path: Option<std::path::PathBuf>, len: f64 }


/// A show read from disk for one seat (no GPU or network needed, so it can be read on any thread).
struct Loaded {
    path: std::path::PathBuf,
    seat_name: String,
    seat_id: String,
    seats: Vec<String>,
    file_label: String,
    clips: Vec<ClipPlayer>,
    screens: Vec<screens::Screen>,
    layers: Vec<(String, Vec<gpu::LayerSpec>)>,
    missing: Vec<String>,
    loop_together: bool,
    loop_fixed: f64,
    loop_clip: Option<String>,
    outputs: Vec<panels::OutputView>,
    clip_views: Vec<(String, panels::ClipView)>,
    /// How many of `clips` this seat plays (the rest are another seat's, for the preview only).
    own_clips: usize,
    /// Another seat whose Screens are looked at and edited (Mac #148/#173).
    other: Option<Other>,
    /// A new number for every show or seat read (the lists forget their sorting and choice).
    serial: u64,
    doc: serde_json::Value,
    audio: Vec<Source>,
    audio_saved: Option<bool>,
}

/// Another seat whose Screens the Screens list, the preview and the editing show while this PC
/// plays its own seat ("edit another seat's screens", Mac #148/#173). Its Screens have no window:
/// the preview draws them; Display, full screen, adding and removing Screens stay this seat's.
#[derive(Clone)]
pub struct Other { pub seat_id: String, pub seat_name: String, pub screens: Vec<screens::Screen>, pub outputs: Vec<panels::OutputView> }

impl Loaded {
    /// `want`: the seat asked for, by name or id (as the Mac's --seat); None = the one chosen last
    /// time for this show, else the first.
    fn read(path: &std::path::Path, want: Option<&str>, w: u32, h: u32) -> Result<Loaded, String> {
        // Full path (remembered for the next launch), without Windows' \\?\ prefix.
        let path = std::fs::canonicalize(path)
            .map(|p| std::path::PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_string())).unwrap_or(path.to_path_buf());
        let mut doc = edit::read(&path)?;
        edit::normalize(&mut doc)?;
        Self::build(path, doc, want, w, h)
    }

    /// The same from the show's JSON (also after a change to it). `want` None: as `read`.
    fn build(path: std::path::PathBuf, doc: serde_json::Value, want: Option<&str>, w: u32, h: u32) -> Result<Loaded, String> {
        Self::build_viewing(path, doc, want, None, w, h)
    }

    /// As `build`, also with another seat (`view`, by id) whose Screens are looked at and edited.
    fn build_viewing(path: std::path::PathBuf, mut doc: serde_json::Value, want: Option<&str>, view: Option<&str>, w: u32, h: u32) -> Result<Loaded, String> {
        // The same movie is in Footage once, whatever way it got there (added, replaced, a show received):
        // copies and other spellings of one file become one entry, layers follow (Mac #300).
        let folder = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        edit::merge_duplicate_clips_by(&mut doc, &|p| show::file_key(&folder, p));
        let sh = show::ShowFile::parse(&doc.to_string(), &path)?;
        let seat = match want {
            Some(n) => sh.seats.iter().find(|s| s.name == n || s.id == n).ok_or_else(|| format!(
                "no seat '{n}' in the show (seats: {})", sh.seats.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")))?,
            None => memory::seat_for(&path).and_then(|r| r.pick(sh.seats.iter().map(|s| (s.id.as_str(), s.name.as_str())))).map(|i| &sh.seats[i]).unwrap_or(&sh.seats[0]),
        };
        // Every movie of the show is read once, for the lengths in the lists.
        let media: Vec<(String, Option<Result<decoder::Media, String>>)> = sh.clips.iter()
            .map(|c| (c.id.clone(), sh.clip_path(&c.id).map(|p| decoder::Media::probe_cached(&p)))).collect();
        let found = |id: &str| media.iter().find(|(i, _)| i == id).and_then(|(_, m)| m.as_ref());
        let length = |id: &str| match found(id) { Some(Ok(m)) => m.len, _ => 0.0 };
        let base = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string();
        let mut outs = seat.outputs.clone();
        if outs.is_empty() { outs.push(show::Output { id: "win-no-screen".into(), name: "Screen".into(), layers: vec![], blend: show::Blend::default(), hidden: false }); }
        // where each Screen goes, as saved ("screen" and "fullscreen", Show.swift OutputConfig)
        let saved = doc["seats"].as_array().and_then(|a| a.iter().find(|s| s["name"] == seat.name.as_str()));
        let place = |id: &str| saved.and_then(|s| s["outputs"].as_array()).and_then(|a| a.iter().find(|o| o["id"] == id))
            .map(|o| (o["screen"].as_u64().unwrap_or(0) as usize, o["fullscreen"].as_bool().unwrap_or(false))).unwrap_or((0, false));
        let mut clips: Vec<ClipPlayer> = vec![];
        let mut missing: Vec<String> = vec![];
        let lay = |outs: &[show::Output], place: &dyn Fn(&str) -> (usize, bool), clips: &mut Vec<ClipPlayer>, missing: &mut Vec<String>| {
        let (mut screens, mut layers) = (vec![], vec![]);
        for out in outs {
            let mut specs = vec![];
            for l in &out.layers {
                let idx = match clips.iter().position(|c| c.id == l.clip_id) {
                    Some(i) => Some(i),
                    None => match found(&l.clip_id) {
                        Some(Ok(m)) => {
                            let (dw, dh) = decoder::decode_size(m, w, h);
                            clips.push(ClipPlayer::new(l.clip_id.clone(), m.clone(), dw, dh));
                            Some(clips.len() - 1)
                        }
                        Some(Err(e)) => { missing.push(e.clone()); None }
                        None => { missing.push(format!("missing movie {}", sh.clip_label(l))); None }
                    },
                };
                let Some(i) = idx else { continue };
                if !l.visible || l.opacity <= 0.0 { continue; }
                // A Cut: the part of the frame it takes, and its outline. A layer's own mask image works with it.
                let cut = sh.cut(l);
                let region = cut.map(|c| [c.x as f32, c.y as f32, c.w as f32, c.h as f32]).unwrap_or([0.0, 0.0, 1.0, 1.0]);
                let outline = cut.filter(|c| !c.closed_paths().is_empty()).map(|c| {
                    let video = match found(&l.clip_id) { Some(Ok(m)) => m.width as f64 / (m.height.max(1)) as f64, _ => 16.0 / 9.0 };
                    c.mask_picture(video, 1024)
                });
                let mask = match &l.mask {
                    None => None,
                    Some(m) => match sh.find(m).map(|p| gpu::load_mask_cached(&p)) {
                        Some(Ok(img)) => Some(img),
                        Some(Err(e)) => { missing.push(e); None }
                        None => { missing.push(format!("missing mask {}", base(m))); None }
                    },
                };
                specs.push(gpu::LayerSpec { clip: i, look: l.look.clone(), opacity: l.opacity.min(1.0), mask, mask_invert: l.mask_invert && l.mask.is_some(), region, cut: outline });
            }
            let looks = out.layers.iter().map(|l| (l.id.clone(), clips.iter().position(|c| c.id == l.clip_id), l.look.clone(), sh.cut(l).map(|c| c.aspect_factor()).unwrap_or(1.0))).collect();
            // front first, as on the Mac
            let layer_info = out.layers.iter().enumerate().rev().map(|(i, l)| format!("{} {} {}%{}", i + 1, sh.clip_label(l),
                (l.opacity * 100.0).round(), if l.visible { "" } else { " (hidden)" })).collect();
            let (display, full) = place(&out.id);
            screens.push(screens::Screen { id: out.id.clone(), name: out.name.clone(), display, full, hidden: out.hidden, blend: out.blend, layer_info, looks });
            layers.push((out.id.clone(), specs));
        }
        (screens, layers)
        };
        let (screens, mut layers) = lay(&outs, &place, &mut clips, &mut missing);
        let own_clips = clips.len();
        // another seat looked at: its Screens' layers too, with the movies they need
        let viewed = view.and_then(|v| sh.seats.iter().find(|s| s.id == v && s.id != seat.id));
        let other_screens = viewed.map(|v| {
            let (sc, ls) = lay(&v.outputs, &|_| (0, false), &mut clips, &mut missing);
            layers.extend(ls);
            sc
        });
        let mut seen = std::collections::HashSet::new();
        missing.retain(|m| seen.insert(m.clone()));

        let view_of = |outputs: &[show::Output], place: &dyn Fn(&str) -> (usize, bool)| -> Vec<panels::OutputView> { outputs.iter().map(|o| panels::OutputView { folders: vec![], id: o.id.clone(), name: o.name.clone(), blend: [o.blend.l, o.blend.r, o.blend.t, o.blend.b, o.blend.gamma],
            display: place(&o.id).0, full: place(&o.id).1, hidden: o.hidden,
            // numbered from the front (1 = frontmost), which is the end of the array
            layers: o.layers.iter().rev().enumerate().map(|(k, l)| {
                let movie = sh.clip(&l.clip_id).map(|c| base(&c.path)).unwrap_or(l.clip_id.clone());
                panels::LayerView { locked: l.locked, id: l.id.clone(), clip_id: l.clip_id.clone(), number: k + 1, name: l.name.clone().unwrap_or(movie.clone()), named: l.name.is_some(), clip: movie,
                    visible: l.visible, opacity: l.opacity, length: length(&l.clip_id),
                    pos: [l.look.pos_x, l.look.pos_y], scale: l.look.scale, rotation: l.look.rotation,
                    crop: [l.look.crop_l, l.look.crop_r, l.look.crop_t, l.look.crop_b], feather: l.look.feather,
                    mask: l.mask.as_ref().map(|m| base(m)), mask_invert: l.mask_invert, folder: None,
                    mask_ok: l.mask.as_ref().map(|m| sh.find(m).map(|f| gpu::load_mask_cached(&f).is_ok()).unwrap_or(false)).unwrap_or(true), mesh_points: l.look.mesh_cols as u64,
                    cut: sh.cut(l).map(|c| c.id.clone()),
                    mesh_fit_on: l.look.mesh_fit_on, mesh_fit_trouble: sh.cut(l).is_some_and(|c| l.look.fit_nodes().is_some_and(|n| crate::meshfit::trouble(c, n, l.look.mesh_cols, l.look.mesh_rows) > 0)),
                    pinned: l.look.corners.is_some(), curved: l.look.mesh_offsets().iter().any(|v| *v != 0.0) || l.look.tangents().is_some() }
            }).collect() }).collect() };
        let outputs = view_of(&seat.outputs, &place);
        let other = viewed.zip(other_screens).map(|(v, screens)| Other { seat_id: v.id.clone(), seat_name: v.name.clone(), screens, outputs: view_of(&v.outputs, &|_| (0, false)) });
        let slices_of = |clip: &str| -> Vec<show::Cut> { sh.seats.iter().flat_map(|s| s.outputs.iter()).flat_map(|o| o.layers.iter())
            .filter(|l| l.clip_id == clip).filter_map(|l| l.cut.clone()).collect() };
        let clip_views = sh.clips.iter().map(|c| (c.id.clone(), panels::ClipView { folder: None, id: c.id.clone(), name: base(&c.path),
            path: sh.clip_path(&c.id).map(|p| p.display().to_string()).unwrap_or(c.path.clone()),
            length: length(&c.id), broken: !matches!(found(&c.id), Some(Ok(_))),
            info: match found(&c.id) { Some(Ok(m)) => Some((m.width, m.height, m.fps, m.vfr)), _ => None },
            // each layer owns its Slice: the clip lists the Slices of the layers showing it (one use each)
            cut_uses: vec![1; slices_of(&c.id).len()],
            cuts: slices_of(&c.id) })).collect();
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Same label the Mac master announces (movie names in name order), so a mismatch can be seen.
        let mut names: Vec<String> = sh.clips.iter().map(|c| base(&c.path)).collect();
        // composed (NFC) before comparing: a Mac's file names come decomposed (Show.swift fileLabel)
        names = names.iter().map(|n| composed(n)).collect();
        names.sort();
        let full = names.join(" + ");
        let file_label = if full.len() <= 400 { full } else {
            let mut h: u32 = 2_166_136_261;
            for b in full.bytes() { h = (h ^ b as u32).wrapping_mul(16_777_619); }
            format!("{} 本（{}… #{:x}）", sh.clips.len(), full.chars().take(60).collect::<String>(), h)
        };
        // Sound comes only from the movies on this seat's layers (Mac #206 #402, Akira 2026-12-05/07): one possible
        // sound for each; which are heard, how loud and where is read from the show as it plays (follow_sound).
        let audio: Vec<Source> = layer_clip_ids(seat).into_iter().map(|id| Source { path: sh.clip_path(&id), len: length(&id), id }).collect();
        let audio_saved = saved.and_then(|s| s["audioOn"].as_bool());
        Ok(Loaded { audio, audio_saved, path, seat_name: seat.name.clone(), seat_id: seat.id.clone(), seats: sh.seats.iter().map(|s| s.name.clone()).collect(), file_label, clips, screens, layers, missing, loop_together: sh.loop_together, loop_fixed: sh.loop_length, loop_clip: sh.loop_clip.clone(),
            outputs, clip_views, own_clips, other, serial, doc })
    }
}

/// The movies on a seat's layers, in order, without repeats (Show.swift layerClipIDs).
fn layer_clip_ids(seat: &show::Seat) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in seat.outputs.iter().flat_map(|o| o.layers.iter()) { if !out.contains(&l.clip_id) { out.push(l.clip_id.clone()); } }
    out
}


impl App {
    fn host(&self) -> f64 { self.start.elapsed().as_secs_f64() }

    fn new(args: Args) -> App {
        let loaded = Loaded::read(std::path::Path::new(&args.show), args.seat.as_deref(), args.w, args.h).unwrap_or_else(|e| fail(&e));
        // Several seats and none chosen for this show yet: ask (AppModel.swift chooseSeat).
        let unsettled = !args.local && args.seat.is_none() && !args.master && !args.follower && loaded.seats.len() > 1 && memory::seat_for(&loaded.path).is_none();
        // The first seat taken as a default is not remembered: only a seat that was chosen is.
        if !args.local { memory::remember_show(&loaded.path); if args.seat.is_some() { memory::remember(&loaded.path, &loaded.seat_id, &loaded.seat_name) } }
        let Loaded { path, seat_name, seat_id, seats, file_label, clips, screens, layers, missing, loop_together, loop_fixed, loop_clip, outputs, clip_views, own_clips, other, serial, doc, audio, audio_saved } = loaded;
        let start = Instant::now();
        // As the Mac (AppModel.swift :322): --audio / --mute, else the seat's setting, else a master.
        let sound_on = args.audio.or(audio_saved).unwrap_or_else(|| start_role(&args, &control::load_prefs()));

        // Protocol 2: Sync needs the room's passphrase (kept on this PC, or --passphrase for this launch). Without it
        // this PC stays No-Sync (as the Mac, AppModel.swift); every datagram and connection is then in that room.
        let room = passphrase::for_launch(args.passphrase.as_deref());
        let sync_on = sync_wanted(&args, &control::load_prefs()) && room.is_some();
        syncplayer_proto::sp2_net::set_current(if sync_on { room.as_deref() } else { None });
        let beacon = if !sync_on { None } else { Some(open_beacon(args.beacon_port).unwrap_or_else(|e| fail(&e))) };
        let (clock, pongs, clock_stop) = open_clock(sync_on, start).unwrap_or_else(|e| fail(&e));
        let log = std::fs::File::create(log_folder().join("follow-log.csv")).ok().map(|mut f| {
            let _ = f.write_all(b"wall,host,offset_ms,rtt_ms,err_ms,max_abs_err_ms,resyncs,loops,epoch,playing,seat,clips,audio_err_ms,audio_delay_ms,audio_jumps\n");
            f
        });
        let mut app = App {
            audio, audio_saved, sound_on, voices: Vec::new(), preview: None, preview_voice: None,
            path, seats, outputs, clip_views, control: None, seat_map: None, map_edit: Default::default(), want_seat_map: false, collect_window: None, want_collect: false, collecting: Default::default(), settings_window: None, want_settings: false, opens_at_login: settings::opens_at_login(), autoplay_at: None, exhibit_taken_over: false, quit: false, prefs: { let mut p = control::load_prefs(); if args.dark { p.theme = 2; } p }, picking: None, store: store::Store::new(doc.clone()), doc, notice: None, shown: None, ctrl: false, alt: false, show_ident: false, show_labels: false, show_help: false, ident_seen: false, keys_window: None, want_keys: false, want_quit: false, dropped_files: Vec::new(), checks: None, awake: false,
            seat_id, choose_seat: unsettled, seat_name, file_label, uploaded: vec![0; clips.len()], clips, missing,
            selected: screens.first().map(|s| s.id.clone()).unwrap_or_default(), screens, wins: vec![], displays: vec![], windows_dirty: false,
            next_display_check: Instant::now(), force_full: args.fullscreen, pending_layers: layers, own_clips, other,
            sync: sync_on, room: if sync_on { room } else { None }, beacon, clock, clock_stop, pongs, f: Follower::new(), cues: Default::default(), master: None, sharing: Default::default(), footage: Default::default(), devlist: Default::default(), hold: None,
            loop_together, loop_fixed, master_ip: None, start, next_ping: 0.0, last_assign: None, last_editing: None, switch: Default::default(), seat_chosen: None, tick_err: 0.0,
            max_abs_err: 0.0, loops: 0, last_cycle: None, log, next_log: 1.0,
            gpu: None, overlay_dirty: true, dirty: true,
            status: vec![], next_status: 0.0, info_off_for_start: args.exhibit, last_click: None, shift: false, args, loop_clip, serial, edit_mode: Default::default(), handle: 0, handle_drag: None, anchor: 0, hand: false, crop_key: false, crop_hold: None, gesture: None, group: None, group_drags: 0, snap_tol: (0.0, 0.0), snap_rev: false, guides: (vec![], vec![]), cut_path_on: false, cut_picks: Default::default(), cut_drag: None, pointer: (0.0, 0.0),
        };
        app.note_seat_chosen();
        app.follow_loop_clip();
        app
    }

    /// Looks again at whether this PC's seat was chosen (the file is not read at every ping).
    fn note_seat_chosen(&mut self) {
        let seats = || self.doc["seats"].as_array().into_iter().flatten().map(|s| (s["id"].as_str().unwrap_or(""), s["name"].as_str().unwrap_or("")));
        let kept = memory::seat_for(&self.path);
        let remembered = kept.as_ref().and_then(|r| r.pick(seats())).and_then(|i| seats().nth(i)).map(|s| s.0);
        self.seat_chosen = seats::chosen(self.seats.len(), self.args.seat.is_some(), remembered, &self.seat_id);
        // a memory with only the name (an older version's) gets the id now, before a rename
        if !self.args.local && remembered == Some(self.seat_id.as_str()) && kept.is_some_and(|r| r.id.is_none()) {
            memory::remember(&self.path, &self.seat_id, &self.seat_name);
        }
    }

    /// A seat picked here or given by the master: switched to, and remembered once it is there.
    fn go_to_seat(&mut self, name: String) {
        self.switch.ask(name);
        self.switch_when_free();
    }

    /// The seat waiting to be switched to, once no dialog or read is under way (seats.rs Switch).
    fn switch_when_free(&mut self) {
        match self.switch.next(self.picking.is_some(), &self.seat_name, &self.seats) {
            seats::Next::Nothing => {}
            seats::Next::Stay(w) => {
                if !self.args.local { memory::remember(&self.path, &self.seat_id, &w); }
                self.note_seat_chosen();
            }
            seats::Next::Load(w) => self.read_seat(w),
            seats::Next::Gone(w) => {
                let t = if self.prefs.japanese { format!("Seat「{w}」は今のショーにありません") } else { format!("This show has no seat \"{w}\"") };
                self.notify(t);
            }
        }
    }

    /// Another show or seat takes over: the old movies stop, the role and the schedule go on.
    /// `opened`: a show was opened (by hand, or the master's arrived); false: only another seat of the
    /// open one, which must not keep the master's show from replacing it.
    fn take_show(&mut self, l: Loaded, opened: bool) {
        // The same show for another seat has been chosen; another show may need the question.
        self.choose_seat = !self.args.local && l.path != self.path && l.seats.len() > 1 && memory::seat_for(&l.path).is_none();
        if !self.args.local { memory::remember_show(&l.path) }
        self.store.restart(l.doc.clone());
        self.serial = l.serial;
        self.edit_mode = Default::default();
        self.handle_drag = None;
        self.gesture = None;
        self.last_cycle = None;
        self.tick_err = 0.0;
        self.max_abs_err = 0.0;
        self.update_show(l);
        if opened { self.note_own_show(); }
    }

    /// Puts a show on the Screen. A movie that was already playing here (same clip, same file) goes
    /// on without a break, so a change to the show does not stop the picture.
    fn update_show(&mut self, l: Loaded) {
        let Loaded { path, seat_name, seat_id, seats, file_label, mut clips, screens, layers, missing, loop_together, loop_fixed, loop_clip, outputs, clip_views, own_clips, other, serial: _, doc, audio, audio_saved } = l;
        // A show opened, another seat or an undo brings its sound setting with it (AppModel.swift :505).
        if audio_saved != self.audio_saved && self.args.audio.is_none() { if let Some(on) = audio_saved { self.sound_on = on; } }
        (self.audio, self.audio_saved) = (audio, audio_saved);
        let same = clips.len() == self.clips.len() && clips.iter().zip(&self.clips).all(|(a, b)| a.id == b.id && a.media.path == b.media.path && (a.w, a.h) == (b.w, b.h));
        let mut old: Vec<Option<ClipPlayer>> = std::mem::take(&mut self.clips).into_iter().map(Some).collect();
        for c in clips.iter_mut() {
            let kept = old.iter_mut().find(|o| o.as_ref().map(|b| b.id == c.id && b.media.path == c.media.path && (b.w, b.h) == (c.w, c.h)).unwrap_or(false));
            if let Some(b) = kept.and_then(Option::take) { *c = b; }
        }
        drop(old); // movies no longer shown stop their ffmpeg here
        // The GPU's picture places and layers are made anew: the cue layers are set again (and their pictures sent again).
        self.cues.gpu_sig = None;
        for p in &mut self.cues.playing { p.uploaded = 0; }
        if let Some(g) = &mut self.gpu {
            // no Screen keeps layers of the movies as they were
            if same { g.clear_layers(); } else { g.set_clips(clips.len()); self.uploaded = vec![0; clips.len()]; }
        } else {
            self.uploaded = vec![0; clips.len()];
        }
        (self.own_clips, self.other) = (own_clips, other);
        self.pending_layers = layers;
        self.flush_layers();
        // the same seat under a new name: the name kept beside its id follows
        let renamed = seat_id == self.seat_id && seat_name != self.seat_name && path == self.path;
        if renamed && !self.args.local && self.seat_chosen == Some(true) { memory::remember(&path, &seat_id, &seat_name); }
        self.seat_id = seat_id;
        self.windows_dirty = true;
        self.screens = screens;
        let shown = self.shown_screens();
        if !shown.iter().any(|s| s.id == self.selected) { self.selected = shown.first().map(|s| s.id.clone()).unwrap_or_default(); }
        if let Some(m) = &mut self.master { m.set_file(file_label.clone()); }
        self.clips = clips;
        (self.path, self.seat_name, self.seats, self.file_label) = (path, seat_name, seats, file_label);
        self.missing = missing;
        (self.loop_together, self.loop_fixed) = (loop_together, loop_fixed);
        (self.outputs, self.clip_views) = (outputs, clip_views);
        self.loop_clip = loop_clip;
        self.doc = doc;
        self.switch.shows += 1;
        self.note_seat_chosen();
        self.sharing.dirty = true;
        self.dirty = true;
        self.overlay_dirty = true;
        self.next_status = 0.0;
    }


    /// Whether a Screen shows the status text: a full-screen one only when asked for (I, H, the
    /// switch), so an exhibition shows only the picture (AppModel.swift infoHidden / infoOnFull).
    fn info_on(&self, full: bool) -> bool { !self.info_off_for_start && info_visible(full, &self.prefs) }

    /// As the one switch for every Screen reads: the full screens' when there are any.
    fn info_shown_now(&self) -> bool { self.info_on(self.any_full()) }

    fn info_somewhere(&self) -> bool { self.wins.iter().any(|w| self.info_on(w.window.fullscreen().is_some())) }

    /// One switch for every Screen, kept for this PC (AppModel.swift setInfoShown :1077).
    fn set_info(&mut self, on: bool) {
        self.info_off_for_start = false;
        (self.prefs.info_on_full, self.prefs.info_hidden) = (on, !on);
        if !self.args.no_save { control::save_prefs(&self.prefs); }
        self.redraw_all();
    }

    /// Hands the waiting layers to the Screens whose windows are there.
    fn flush_layers(&mut self) {
        let Some(g) = &mut self.gpu else { return };
        // another seat's Screens: drawn only into the preview, at the shape the preview takes without a window
        let offscreen: Vec<(String, u32, u32)> = self.other.iter().flat_map(|o| &o.screens).map(|s| (s.id.clone(), 1920, 1080)).collect();
        g.sync_offscreen(&offscreen);
        for (id, layers) in std::mem::take(&mut self.pending_layers) {
            if g.has_target(&id) { g.set_layers(&id, layers); } else { self.pending_layers.push((id, layers)); }
        }
    }

    /// The longest movie of this seat: the ones shown and the one heard; with no layer at all the
    /// heard one is the show's first (Show.swift seatClips).
    fn master_has_other_movies(&self) -> bool {
        self.f.master_file.as_ref().map(|m| composed(m) != self.file_label).unwrap_or(false)
    }

    fn longest(&self) -> f64 { self.clips.iter().take(self.own_clips).map(|c| c.media.len).fold(self.audio.iter().map(|a| a.len).fold(0.0, f64::max), f64::max) }

    /// Become the master (M or --master). Continues what is playing (the followed schedule, moved
    /// to this PC's clock), so taking over is seamless, as on the Mac. Newest wins: `since` is the
    /// wall clock, but above any master heard so far.
    fn become_master(&mut self) -> Result<(), String> {
        if self.master.is_some() || self.args.local { return Ok(()); }
        let now = self.host();
        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
        let since = wall.max(self.f.highest_since + 0.001);
        // What plays here goes on, also when its master is gone (AppModel.swift setRole :1571);
        // with no schedule, stopped at the position shown.
        let initial = taken_over(self.hold.as_ref(), self.f.schedule.as_ref(), self.f.offset());
        let broadcast = match (self.args.no_broadcast, self.args.broadcast) {
            (true, _) => net::Broadcast::Off,
            (_, Some(a)) => net::Broadcast::To(a),
            _ => net::Broadcast::Adapters,
        };
        let position = self.position(now);
        let m = master::Master::new(self.start, initial, since, position, &self.args.to, broadcast, [0, 0, 0, 0], self.args.beacon_port, self.args.name.clone(),
            VERSION.into(), self.file_label.clone(), self.sync)?;
        self.master = Some(m);
        self.hold = None;
        self.dirty = true;
        Ok(())
    }

    /// Stop being the master (M, or a newer master was heard). What plays goes on until the new
    /// master's clock is known.
    fn step_down(&mut self, _now: f64) {
        if let Some(m) = self.master.take() {
            self.hold = Some(m.schedule.clone());
            // Learn the clock of whichever master is heard next, from the start.
            self.f = Follower::new();
            self.master_ip = None;
        }
    }

    /// Sync / No-Sync and the room's passphrase take effect at once, without reopening SyncPlayer
    /// (Akira 2026-12-06: the Mac switches in place). Playback carries on from where it is.
    /// Returns what to tell, or None when nothing changed.
    fn apply_sync(&mut self) -> Option<String> {
        use std::sync::atomic::Ordering;
        if self.args.local { return None; }
        let room = passphrase::for_launch(self.args.passphrase.as_deref());
        let on = sync_wanted(&self.args, &self.prefs) && room.is_some();
        let room = if on { room } else { None };
        if on == self.sync && room == self.room { return None; }
        if on && self.sync {
            // Only the room changes: every datagram and connection reads the room as it goes; what was heard
            // from the old room is forgotten (a master in the new room is learnt from the start).
            syncplayer_proto::sp2_net::set_current(room.as_deref());
            self.room = room;
            if self.master.is_none() { self.f = Follower::new(); self.master_ip = None; }
            self.footage = Default::default();
            self.devlist = Default::default();
            self.sharing = Default::default();
            self.dirty = true;
            return Some(self.tr("合言葉を変えました（この部屋の機器とつながります）", "Passphrase changed (this PC joins that room now)"));
        }
        // Sync <-> No-Sync: the network side is opened or closed again in place.
        if let Some(m) = self.master.take() {
            self.hold = Some(m.schedule.clone());
            self.f = Follower::new();
            self.master_ip = None;
        }
        self.sharing = Default::default();
        self.footage = Default::default();
        self.devlist = Default::default();
        self.beacon = None;
        if on {
            match open_beacon(self.args.beacon_port) {
                Ok(b) => self.beacon = Some(b),
                Err(e) => {
                    // the port is taken (another player): stay No-Sync and say why
                    if let Err(e) = self.become_master() { println!("{e}"); }
                    return Some(format!("{}{e}", self.tr("Sync にできません: ", "Can't switch to Sync: ")));
                }
            }
        }
        syncplayer_proto::sp2_net::set_current(room.as_deref());
        match open_clock(on, self.start) {
            Ok((c, p, s)) => { self.clock_stop.store(true, Ordering::SeqCst); (self.clock, self.pongs, self.clock_stop) = (c, p, s); }
            Err(e) => println!("{e}"),
        }
        self.sync = on;
        self.room = room;
        // No-Sync: always a master with no network. Sync: the exhibition master (or --master) leads, else follow.
        if !on || start_role(&self.args, &self.prefs) {
            if let Err(e) = self.become_master() { self.notify(e); }
        }
        self.next_status = 0.0;
        self.dirty = true;
        println!("sync now {}", if on { "on" } else { "off" });
        Some(if on { self.tr("Sync にしました", "Switched to Sync") } else { self.tr("No-Sync にしました（この PC だけで再生します）", "Switched to No-Sync (this PC plays alone)") })
    }

    /// Frame length of the first clip, for the ← → keys.
    fn frame_step(&self) -> f64 { self.clips.first().map(|c| 1.0 / c.media.fps).unwrap_or(1.0 / 30.0) }

    /// Network, following and the log. Called about every 2 ms.
    fn step(&mut self) {
        self.poll_picking();
        self.switch_when_free();
        self.poll_collect();
        let now = self.host();
        self.autoplay_when_due(now);
        self.save_when_due();
        let mut buf = [0u8; 4096];
        let mut got = vec![];
        if let Some(b) = &self.beacon {
            while let Ok((n, from)) = b.recv_from(&mut buf) {
                let Some(body) = syncplayer_proto::sp2_net::open_udp(&buf[..n]) else { continue };
                if let Some(m) = Message::decode(&body) { got.push((m, from.ip(), self.host())); }
            }
        }
        for (m, ip, now) in got {
            // Presence (`h`, #262): who is on the network; never a master, never answered.
            if m.k == "h" { self.presence_heard(&m, now); continue; }
            // Cue commands and live values (docs/design/cue-runtime.md): only the followed master's, once its clock is known;
            // a master PC or --local takes none.
            if m.k == "cq" || m.k == "lv" {
                if self.master.is_none() && !self.args.local {
                    let off = if self.f.adopted { self.f.offset() } else { None };
                    let seat = self.seat_name.clone();
                    self.cues.hear(&m, self.f.master_id.as_deref(), off, &seat, now);
                }
                continue;
            }
            if let Some(ms) = &self.master {
                // Our own beacon (sent to 127.0.0.1 too) is not another master.
                if m.mid.as_deref() == Some(ms.id.as_str()) { continue; }
                // A newer master: step down (as the Mac's onDemote) and follow it.
                if ms.outranked_by(&m) {
                    self.step_down(now);
                    if self.prefs.exhibit_master { self.exhibit_taken_over = true; }
                    let words = if self.prefs.exhibit_master {
                        self.tr("ほかの機器がマスターになりました（この PC は「展示のマスター」のままで、次に開くとマスターで始まります）", "Another machine became master (this PC stays Exhibition Master and starts as master next time)")
                    } else { self.tr("ほかの機器がマスターになったので、フォロワーに戻りました", "Another machine became master, so this PC is a follower again") };
                    self.notify(words);
                }
            }
            let before = self.f.master_id.clone();
            self.f.on_beacon(&m, &ip.to_string(), now);
            // The followed master's address as its latest beacon came (it may change: Roles.swift :300).
            let mine = m.mid.clone().unwrap_or_else(|| ip.to_string());
            if self.f.master_id.as_deref() == Some(mine.as_str()) { self.master_ip = Some(ip); self.share_heard(m.sh.as_ref(), ip, now); self.devices_heard(m.dv, ip, &mine); }
            if before.is_some() && self.f.master_id != before {
                let name = m.name.clone().unwrap_or_else(|| ip.to_string());
                let words = if self.prefs.japanese { format!("ほかのマスター（{name}）に替わりました") } else { format!("Now following another master ({name})") };
                self.notify(words);
            }
        }
        while let Ok((d, t4)) = self.pongs.try_recv() {
            if let Some(m) = Message::decode(&d) { self.f.on_pong(&m, t4); }
        }
        let now = self.host();
        let longest = self.longest();
        self.share_tick();
        self.share_poll(now);
        self.devices_tick(now);
        if let Some(ms) = &mut self.master { ms.ident = self.show_ident; ms.tick(now, self.loop_together, self.loop_fixed, longest); }
        // The master moved this PC to a seat (its Seat Map): switch once per new value.
        // Not while a file dialog or another read is under way (it would be dropped): the next beacon says it again.
        if self.master.is_none() && self.picking.is_none() && self.f.master_alive(now) {
            if let Some(w) = seats::assigned(&self.f.master_assign, &self.args.name, self.last_assign.as_deref(), &self.seats) {
                self.last_assign = Some(w.clone());
                self.go_to_seat(w);
            }
        }
        // The master edits a Screen of this PC's seat (beacon `se`, Mac #190): choose the same one here, once per
        // new value; one chosen by hand afterwards stays until the master picks another.
        if self.master.is_none() && self.f.master_alive(now) {
            if let Some((id, layer)) = seats::edited_screen(self.f.master_editing.as_deref(), &self.seat_name, self.last_editing.as_deref(), &self.doc) {
                self.last_editing = self.f.master_editing.clone();
                if self.other.is_none() {
                    self.select_screen(id);
                    // and its layer (Mac #197)
                    if let (Some(layer), Some(c)) = (layer, self.control.as_mut()) { c.choose_layer(layer); self.handle = 0; self.dirty = true; }
                }
            }
        }
        let asked = self.master.is_none() && self.f.master_ident && self.f.master_alive(now);
        if asked != self.ident_seen { self.ident_seen = asked; self.dirty = true; }
        if self.master.is_none() && now >= self.next_ping {
            self.next_ping = now + 0.1;
            let (name, longest) = (self.args.name.clone(), self.longest());
            if let Some(mut p) = self.f.ping_due(now, &name, VERSION, Some(self.tick_err * 1000.0), longest) {
                p.seat = Some(self.seat_name.chars().take(40).collect());
                p.sc = self.seat_chosen;
                p.file = Some(self.file_label.clone());
                p.warn = self.own_problem().map(|w| w.chars().take(60).collect());
                if let Some(ip) = self.master_ip { let _ = self.clock.send_to(&syncplayer_proto::sp2_net::seal_udp(&crate::net::room::CLOCK, &p.encode()), (ip, CLOCK_PORT)); }
            }
        }

        self.cue_tick(now);

        // The schedule to follow: the master's, or (--local) playing from 0 on our own clock.
        if self.hold.is_some() && self.f.offset().is_some() { self.hold = None; }
        let (sched, offset) = if self.args.local {
            (Some(Schedule { epoch: 1, playing: true, anchor_host: 1.0, anchor_media: 0.0, cycle: None }), 0.0)
        } else if let Some(ms) = &self.master {
            (Some(ms.schedule.clone()), 0.0)
        } else if let Some(h) = &self.hold {
            // Just stepped down: our own last schedule goes on until the new master's clock is known.
            (Some(h.clone()), 0.0)
        } else if let Some(off) = self.f.offset() {
            // Also with the master gone, which goes on until another is heard, and while a new
            // one's clock is learned: the previous schedule and offset (no stop, no re-start).
            (self.f.schedule.clone(), off)
        } else { (None, 0.0) };

        let mut seam = false;
        self.shown = sched.as_ref().map(|s| (s.clone(), offset));
        self.follow_sound(sched.as_ref(), offset, now);
        match &sched {
            Some(s) => {
                let tl = s.timeline(now, offset);
                for c in self.clips.iter_mut() { if c.follow(tl, s.playing, s.cycle, now) { self.dirty = true; } }
                self.tick_err = self.clips.iter().take(self.own_clips).map(|c| c.last_err).fold(0.0, |a, e| if e.abs() > a.abs() { e } else { a });
                self.max_abs_err = self.max_abs_err.max(self.tick_err.abs());
                let span = s.cycle.filter(|c| *c > 0.0).unwrap_or(self.longest());
                if span > 0.0 {
                    let idx = (tl / span).floor() as i64;
                    if let Some(l) = self.last_cycle { if idx > l { self.loops += 1; seam = true; } }
                    self.last_cycle = Some(idx);
                }
                if now >= self.next_log { self.next_log = now + 1.0; self.write_log(now, s); }
            }
            None => { for c in self.clips.iter_mut() { if c.idle(now) { self.dirty = true; } } self.tick_err = 0.0; }
        }
        self.footage_tick(now, seam);

        if now >= self.next_status {
            self.next_status = now + 0.25;
            self.follow_loop_clip();
            self.watch_done(now);
            self.update_status(now, sched.as_ref());
        }
    }

    /// The cue layers (cues.rs): run the commands that came due, bring each cue movie to its own position, end the ones that
    /// are over, and give the GPU the layers (over every Screen's own), their opacity and new pictures. Called every step.
    fn cue_tick(&mut self, now: f64) {
        // a master PC (or --local) follows nobody: no cue commands
        let followed = if self.master.is_some() || self.args.local { None } else { self.f.master_id.clone() };
        self.cues.follow(followed.as_deref());
        let fx = self.cues.due(now);
        if !fx.is_empty() {
            let (w, h) = (self.args.w, self.args.h);
            let views = &self.clip_views;
            // the movie by id or file name, as the Mac looks it up (AppModel.runCueActions)
            let open = |clip: &str, id: &str| -> Option<clip::ClipPlayer> {
                let v = views.iter().map(|(_, v)| v).find(|v| v.id == clip || v.name == clip)?;
                if v.broken { return None; }
                let media = decoder::Media::probe_cached(std::path::Path::new(&v.path)).ok()?;
                Some(cues::player_for(id, media, w, h))
            };
            let notes = self.cues.carry_out(fx, &open, now);
            for n in notes { println!("{n}"); self.notify(n); }
        }
        self.cues.end_finished(now);
        let active = self.cues.active();
        if !active && self.cues.gpu_sig.is_none() { return; }
        self.cues.follow_players(now);
        let Some(g) = self.gpu.as_mut() else { return };
        let base = self.clips.len();
        // the layers change: set them again over every Screen of this seat, in the look of the Screen's first layer
        let sig = format!("{base}|{:?}|{}", self.cues.slots(), self.screens.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(","));
        if self.cues.gpu_sig.as_deref() != Some(sig.as_str()) {
            let slots = self.cues.slots();
            for s in &self.screens {
                let look = s.looks.first().map(|l| l.2.clone()).unwrap_or_default();
                let specs = slots.iter().map(|sl| gpu::LayerSpec { clip: base + sl, look: look.clone(), opacity: 0.0, mask: None, mask_invert: false, region: [0.0, 0.0, 1.0, 1.0], cut: None }).collect();
                g.set_cues(&s.id, specs);
            }
            self.cues.gpu_sig = if active { Some(sig) } else { None };
            self.dirty = true;
        }
        if active {
            let ops = self.cues.opacities(now);
            for s in &self.screens { g.set_cue_opacity(&s.id, &ops); }
            for p in &mut self.cues.playing {
                if p.player.serial != p.uploaded {
                    if let Some(f) = &p.player.cur { g.set_frame(base + p.slot, p.player.w, p.player.h, &f.rgba); }
                    p.uploaded = p.player.serial;
                }
            }
            self.dirty = true;
        }
    }

    fn resyncs(&self) -> u32 { self.clips.iter().map(|c| c.resyncs).sum() }

    /// The sound follows the same schedule as the pictures; without a common loop, the sound's
    /// clip loops by its own length, as its picture does.
    /// Each movie switched on plays its own sound, with its own volume and output (Mac #310 #402); a movie
    /// switched off, or the seat's sound off, holds no audio device.
    fn follow_sound(&mut self, sched: Option<&Schedule>, offset: f64, now: f64) {
        let rows = edit::seat_sounds(&self.doc, &self.seat_name);
        let wanted: Vec<(Source, edit::SeatSound)> = self.audio.iter().filter_map(|a| rows.iter().find(|r| r.clip == a.id && !r.muted).map(|r| (a.clone(), r.clone())))
            .filter(|_| self.sound_on).collect();
        // L and R on two outputs (Mac #484): the movie's first voice plays the left only, a second one the right only
        let parts: Vec<(String, &Source, f64, Option<f64>, Option<String>)> = wanted.iter().flat_map(|(a, r)| {
            match audio::split_outputs(r.device.as_deref(), r.device_r.as_deref()) {
                Some((left, right)) => vec![(a.id.clone(), a, r.volume, Some(0.0), left),
                    (format!("{}{RIGHT_VOICE}", a.id), a, 0.0, Some(r.volume_r.unwrap_or(r.volume)), right)],
                None => vec![(a.id.clone(), a, r.volume, r.volume_r, r.device.clone())],
            }
        }).collect();
        self.voices.retain(|(id, _)| parts.iter().any(|(key, ..)| key == id));
        let mut news = vec![];
        for (key, a, volume, volume_r, device) in parts {
            if !self.voices.iter().any(|(id, _)| id == &key) { self.voices.push((key.clone(), audio::Sound::new(true, self.start))); }
            let Some((_, v)) = self.voices.iter_mut().find(|(id, _)| id == &key) else { continue };
            let feed = sched.map(|s| audio::Feed { schedule: s.clone(), offset, span: s.cycle.filter(|c| *c > 0.0).unwrap_or(a.len) }).filter(|f| f.span > 0.0);
            v.set_output(volume, volume_r, device);
            if let Some(p) = v.tick(a.path.as_deref(), feed, now) { news.push(p); }
        }
        // the Footage preview's own sound, apart from the seat's switch (it is asked for in the preview)
        match &self.preview {
            Some((path, s)) => {
                let device = rows.first().and_then(|r| r.device.clone());
                let v = self.preview_voice.get_or_insert_with(|| audio::Sound::new(true, self.start));
                v.set_output(1.0, None, device);
                let feed = audio::Feed { schedule: s.clone(), offset: 0.0, span: 1.0e9 };
                if let Some(p) = v.tick(Some(path.as_path()), Some(feed), now) { news.push(p); }
            }
            None => self.preview_voice = None,
        }
        for p in news { let words = self.problem_words(&p); self.notify(words); }
    }

    /// Why a sound switched on is not heard (the first one that has a reason).
    fn sound_problem(&self) -> Option<&audio::Problem> { self.voices.iter().find_map(|(_, v)| v.problem.as_ref()) }
    /// How the first sound playing keeps time (the debug line and the log).
    fn sound_meter(&self) -> Option<audio::Meter> { self.voices.iter().find_map(|(_, v)| v.meter()) }

    fn problem_words(&self, p: &audio::Problem) -> String {
        match p {
            audio::Problem::NoDevice(e) => format!("{}: {e}", self.tr("音の出力を開けません", "Can't open the sound output")),
            audio::Problem::NoSound(_) => self.tr("この映像には音がありません（読めません）", "This clip has no sound that can be read"),
        }
    }

    /// A key and the speaker button (AppModel.swift setAudio :1675): kept in this seat's show.
    fn set_audio(&mut self, on: bool) {
        self.sound_on = on;
        self.change(edit::Change::AudioOn { seat: self.seat_name.clone(), on });
        let words = if on { self.tr("音を出します", "Sound on") } else { self.tr("消音", "Muted") };
        self.notify(words);
        self.next_status = 0.0;
    }

    fn write_log(&mut self, now: f64, s: &Schedule) {
        let sound = self.sound_meter().map(|m| format!("{:.3},{:.1},{}", m.error_ms, m.delay_ms, m.jumps)).unwrap_or(",,".into());
        let line = format!("{},{:.3},{:.3},{:.2},{:.3},{:.3},{},{},{},{},{},{},{sound}\n", wall_iso(), now,
            self.f.offset().unwrap_or(0.0) * 1000.0, self.f.clock.rtt * 1000.0, self.tick_err * 1000.0, self.max_abs_err * 1000.0,
            self.resyncs(), self.loops, s.epoch, s.playing as u8, self.seat_name, self.clips.len());
        if let Some(f) = &mut self.log { let _ = f.write_all(line.as_bytes()); }
        self.max_abs_err = 0.0;
    }

    fn update_status(&mut self, now: f64, s: Option<&Schedule>) {
        let mname = self.f.master_name.clone().or(self.master_ip.map(|i| i.to_string())).unwrap_or_default();
        let mut st = vec![];
        if self.args.local {
            st.push(format!("LOCAL test (no master)  seat {}", self.seat_name));
        } else if let Some(m) = &self.master {
            let s = &m.schedule;
            st.push(format!("{}  {}  seat {}", if self.sync { "MASTER (this PC)" } else { "NO SYNC (this PC only)" }, if s.playing { "playing" } else { "stopped" }, self.seat_name));
            st.push(format!("time {:.2} s  loop {}  epoch {}  resyncs {}  loops {}", m.position(now),
                s.cycle.map(|c| format!("{c:.2} s")).unwrap_or("-".into()), s.epoch, self.resyncs(), self.loops));
            let peers = m.peers(now);
            st.push(if peers.is_empty() { "followers: none heard".into() } else {
                format!("followers: {}", peers.iter().map(|p| format!("{}{} {}", p.name,
                    p.seat.as_ref().map(|s| format!(" [{s}]")).unwrap_or_default(),
                    p.err.map(|e| format!("{e:+.1}ms")).unwrap_or("-".into()))).collect::<Vec<_>>().join(", "))
            });
            st.push("space play/stop  <- -> frame (shift 1 s)  up/R start  M step down".into());
        } else if self.hold.is_some() {
            st.push(format!("Stepped down: waiting for the next master (the last schedule goes on)  seat {}", self.seat_name));
        } else if s.is_none() && !self.f.master_alive(now) {
            st.push(format!("Waiting for a master...  seat {}  (Mac: --to <this PC's IP>)", self.seat_name));
        } else if s.is_none() {
            st.push(format!("Learning the clock from {mname}... samples {}  seat {}", self.f.clock.count(), self.seat_name));
        } else {
            let s = s.unwrap();
            st.push(format!("{} {}  seat {}", if s.playing { "Following" } else { "Paused by" }, mname, self.seat_name));
            st.push(format!("err {:+.1} ms  rtt {:.1} ms  resyncs {}  loops {}  epoch {}",
                self.tick_err * 1000.0, self.f.clock.rtt * 1000.0, self.resyncs(), self.loops, s.epoch));
            if !self.f.adopted { st.push(format!("learning the new master's clock (samples {}); the last schedule goes on", self.f.clock.count())); }
            if !self.f.master_alive(now) { st.push("! master not seen (this PC goes on alone with the last schedule)".into()); }
            if self.master_has_other_movies() { st.push("! the master has other movies".into()); }
        }
        if self.sound_on {
            if let Some(p) = self.sound_problem() { st.push(format!("! {}", self.problem_words(p))); }
            else if let Some(m) = self.sound_meter() { st.push(format!("sound err {:+.1} ms  out {:.0} ms  jumps {}", m.error_ms, m.delay_ms, m.jumps)); }
        }
        st.extend(self.missing.iter().map(|m| format!("! {m}")));
        st.extend(self.footage.status());
        if self.status != st {
            for w in &self.wins {
                let name = if self.screens.len() > 1 { self.screens.iter().find(|s| s.id == w.id).map(|s| format!("{} — ", s.name)).unwrap_or_default() } else { String::new() };
                w.window.set_title(&format!("SyncPlayer — {name}{}", st[0]));
            }
            self.status = st;
            if self.info_somewhere() || self.show_help { self.dirty = true; self.overlay_dirty = true; }
        }
    }

    fn redraw(&mut self, id: &str) {
        let drawing = if self.edit_mode == handles::Mode::None || self.chosen_screen().map(|s| s.id != id).unwrap_or(true) { None } else { self.edit_drawing() };
        let Some(window) = self.wins.iter().find(|w| w.id == id).map(|w| w.window.clone()) else { return };
        let Some(blend) = self.screens.iter().find(|s| s.id == id).map(|s| s.blend) else { return };
        let words = self.words_for(id);
        let size = window.inner_size();
        let Some(g) = self.gpu.as_mut() else { return };
        g.set_marks(id, &drawing.map(|d| editing::triangles(&d, (size.width as f32, size.height as f32), window.scale_factor() as f32)).unwrap_or_default());
        upload_frames(g, &self.clips, &mut self.uploaded);
        if self.overlay_dirty {
            self.overlay_dirty = false;
            for w in &self.wins {
                let img = (!self.show_help && !self.info_off_for_start && info_visible(w.window.fullscreen().is_some(), &self.prefs)).then(|| {
                    let mut lines = self.status.clone();
                    if self.status.iter().filter(|l| !l.starts_with("sound ")).count() <= 2 {
                        lines.extend(self.screens.iter().find(|s| s.id == w.id).map(|s| s.layer_info.clone()).unwrap_or_default());
                        lines.push(format!("GPU {}", g.adapter_name));
                    }
                    font::render(&lines, if w.window.inner_size().width >= 1600 { 2 } else { 1 })
                });
                g.set_overlay(&w.id, img);
            }
        }
        g.render(id, &blend, &words);
        self.dirty = false;
    }
}


/// New movie frames go to the GPU once, for the Screen and the preview alike.
fn upload_frames(g: &mut gpu::Gpu, clips: &[ClipPlayer], uploaded: &mut [u64]) {
    for (k, c) in clips.iter().enumerate() {
        if c.serial != uploaded[k] {
            if let Some(f) = &c.cur { g.set_frame(k, c.w, c.h, &f.rgba); }
            uploaded[k] = c.serial;
        }
    }
}

fn wall_iso() -> String {
    // UTC, ISO 8601, without a date crate.
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = t.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3600, rem % 3600 / 60, rem % 60, t.subsec_millis())
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_some() { return; }
        let id = self.screens[0].id.clone();
        let attrs = Window::default_attributes().with_title("SyncPlayer").with_inner_size(winit::dpi::LogicalSize::new(960.0, 540.0));
        let w = Arc::new(el.create_window(attrs).unwrap_or_else(|e| fail(&format!("window: {e}"))));
        let g = gpu::Gpu::new(&id, w.clone(), self.clips.len()).unwrap_or_else(|e| fail(&format!("GPU: {e}")));
        self.gpu = Some(g);
        self.wins.push(screens::Win::new(id, w));
        self.sync_windows(el);
        // The control window opens with the player, except for an exhibition and when a full screen
        // would cover it (S shows it).
        let covered = self.force_full || self.screens.iter().any(|s| s.full && (s.display == 0 || s.display >= self.displays.len()));
        if !self.args.no_control && !self.prefs.hide_control && !covered { self.toggle_control(el); }
        // File ▸ Storage Location: a chosen folder that is missing (a disk not plugged in) is said once
        if let Some(c) = storage::missing() {
            println!("storage folder not found: {c}");
            let t = format!("{}{c}", self.tr("保存場所が見つからないので、標準の場所を使います: ", "Storage location not found, using the standard one: "));
            self.notify(t);
        }
        // Sync chosen but no passphrase on this PC: No-Sync until one is entered (docs/design/sync-onoff-passphrase.md)
        if !self.sync && sync_wanted(&self.args, &self.prefs) {
            println!("sync wanted but no passphrase: staying No-Sync");
            let t = self.tr("Sync を選んでいますが、合言葉がないので No-Sync で動いています。Sync ▸ Sync 設定… で合言葉を入れると、すぐ Sync になります",
                "Sync is chosen, but there is no passphrase, so this PC runs No-Sync. Enter one in Sync ▸ Sync Settings… and it switches to Sync at once");
            self.notify(t);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        if self.control.as_ref().map(|c| c.id()) == Some(id) { return self.control_event(el, ev); }
        if self.seat_map.as_ref().map(|c| c.id()) == Some(id) { return self.seat_map_event(el, ev); }
        if self.collect_window.as_ref().map(|c| c.id()) == Some(id) { return self.collect_event(el, ev); }
        if self.settings_window.as_ref().map(|c| c.id()) == Some(id) { return self.settings_event(el, ev); }
        if self.keys_window.as_ref().map(|c| c.id()) == Some(id) { return self.keys_event(el, ev); }
        let Some(screen) = self.screen_of(id) else { return };
        let chosen = self.chosen_screen().map(|s| s.id == screen).unwrap_or(false);
        match ev {
            WindowEvent::CloseRequested => self.request_quit(el),
            // A click on a Screen behind the control window brings the Screen in front (Mac #373).
            WindowEvent::Focused(true) => if let Some(c) = &mut self.control { c.let_screens_in_front(); },
            WindowEvent::RedrawRequested => self.redraw(&screen),
            WindowEvent::Resized(s) => {
                if let Some(g) = &mut self.gpu { g.resize(&screen, s.width, s.height); }
                self.dirty = true; self.overlay_dirty = true;
            }
            WindowEvent::Moved(_) => if let Some(w) = self.wins.iter_mut().find(|w| w.id == screen) {
                if w.window.fullscreen().is_none() { w.moved = Some(Instant::now()); }
            },
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x, position.y);
                if chosen { self.drag_point(self.pointer); }
                self.hide_pointer_here(&screen);
            }
            WindowEvent::CursorEntered { .. } => self.hide_pointer_here(&screen),
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => { (self.handle_drag, self.gesture) = (None, None); self.guides = (vec![], vec![]); }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.select_screen(screen);
                if self.grab_point(self.pointer) { return; }
                // a press on a layer chooses it (AppModel.swift pickLayer)
                if let Some(s) = self.screen_window().map(|w| w.inner_size()) {
                    self.pick_layer((self.pointer.0 / s.width.max(1) as f64, 1.0 - self.pointer.1 / s.height.max(1) as f64));
                }
                let now = Instant::now();
                if self.last_click.map(|t| now - t < Duration::from_millis(400)).unwrap_or(false) {
                    let full = self.screen_is_full();
                    self.set_full(!full);
                    self.last_click = None;
                } else { self.last_click = Some(now); }
            }
            WindowEvent::ModifiersChanged(m) => self.take_modifiers(m.state()),
            // The keys work on the Screen of the window they are typed in.
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => { self.select_screen(screen); self.key(el, &event.logical_key, event.repeat) }
            _ => {}
        }
    }


    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.step();
        if self.windows_dirty { self.sync_windows(el); }
        if self.gpu.is_some() { self.watch_displays(el); }
        let theme = self.prefs.theme;
        for w in &mut self.wins { w.follow_theme(theme); }
        if self.dirty { for w in &self.wins { w.window.request_redraw(); } }
        if self.want_seat_map { self.show_seat_map(el); }
        if self.want_collect { self.show_collect(el); }
        if self.want_settings { self.show_settings(el); }
        if self.want_keys { self.show_keys(el); }
        if self.want_quit { self.want_quit = false; self.request_quit(el); }
        if !self.dropped_files.is_empty() { let files = clipfiles::only_files(std::mem::take(&mut self.dropped_files)); if !files.is_empty() { self.take_movies(files, None); } }
        if let Some(c) = &mut self.keys_window { c.due(Instant::now()); }
        if let Some(c) = &mut self.settings_window { c.due(Instant::now()); }
        if self.quit { el.exit(); }
        if let Some(c) = &mut self.collect_window { c.due(Instant::now()); }
        self.hide_covered_seat_map();
        if let Some(c) = &mut self.control {
            // an item chosen in the menu bar is carried out by the next frame
            if crate::menu::pending() { c.paint_soon(); }
            c.due(Instant::now());
        }
        if let Some(c) = &mut self.seat_map { c.due(Instant::now()); }
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(2)));
    }
}

impl App {
    fn take_modifiers(&mut self, m: winit::keyboard::ModifiersState) {
        (self.shift, self.ctrl, self.alt) = (m.shift_key(), m.control_key(), m.alt_key());
    }

    /// Ctrl+V and Edit ▸ Paste: movie files copied in Explorer go into Footage (Footage pressed last, or no list;
    /// Mac #371); else the copied layers (or Footage's copied movies) go into Layers.
    pub(crate) fn paste(&mut self) {
        let files = if self.control.as_ref().is_some_and(|c| c.pastes_files()) { clipfiles::only_files(clipfiles::copied_files()) } else { vec![] };
        if !files.is_empty() { self.take_movies(files, None) } else if let Some(c) = &mut self.control { c.copy_layers(true); }
    }

    /// Something over the Screens or the preview was switched.
    fn redraw_all(&mut self) { self.dirty = true; self.overlay_dirty = true; self.next_status = 0.0; }

    /// The keys, the same in both windows (AppModel.swift `key`).
    fn key(&mut self, el: &ActiveEventLoop, key: &Key, repeat: bool) {
        if let Some(c) = &mut self.control { c.wake(); }
        let now = self.host();
        let (longest, frame, end) = (self.longest(), self.frame_step(), self.duration());
        let step = if self.shift { 1.0 } else { frame };
        match key {
            // Ctrl+O open, Ctrl+S save under another name, Ctrl+Z / Ctrl+Shift+Z undo / redo.
            Key::Character(c) if self.ctrl => match c.to_ascii_lowercase().as_str() {
                "o" if !repeat => self.open_in_background(None, None),
                "a" if !repeat => if let Some(c) = &mut self.control { c.select_all(); },
                // not while a name is typed: the key handler is not reached then (`typing`)
                "c" if !repeat => if let Some(c) = &mut self.control { c.copy_layers(false); },
                // Ctrl+V: movie files copied in Explorer go into Footage (Footage pressed last, or no list; Mac #371);
                // else the copied layers (or Footage's copied movies) go into Layers
                "v" if !repeat => self.paste(),
                "d" if !repeat => if let Some(c) = &mut self.control { c.list_key(panels::ListCmd::Duplicate); },
                // Ctrl+L locks the picked layers, Ctrl+Alt+L unlocks all (Mac ⌘L / ⌥⌘L, #389)
                "l" if !repeat => if let Some(c) = &mut self.control { c.list_key(panels::ListCmd::Lock { all: self.alt }); },
                // Ctrl+R: the preview's rulers and guide lines (Mac ⌘R, #382)
                "r" if !repeat => { self.prefs.rulers = !self.prefs.rulers; control::save_prefs(&self.prefs); if let Some(c) = &mut self.control { c.wake(); } }
                // Ctrl+] / Ctrl+[ one step to the front / back, Ctrl+Shift+] / [ to the very front / back (Mac ⌘] ⌘[, #385)
                k @ ("]" | "}" | "[" | "{") => {
                    let front = k == "]" || k == "}";
                    if let Some(c) = &mut self.control { c.list_key(panels::ListCmd::Order { front, edge: self.shift }); }
                }
                // Ctrl+Y redoes; Ctrl+Shift+Y (below) hides the status bar, as before
                "y" if !self.shift => self.undo(true),
                "m" if !repeat && self.shift => self.want_seat_map = true,
                "e" if !repeat && self.shift => self.want_collect = true,
                "," if !repeat => self.want_settings = true,
                "/" if !repeat => self.want_keys = true,
                "y" if !repeat && self.shift => { self.prefs.hide_status = !self.prefs.hide_status; control::save_prefs(&self.prefs); }
                "0" if !repeat => {
                    if self.alt { self.prefs.hide_right = !self.prefs.hide_right; } else { self.prefs.hide_left = !self.prefs.hide_left; }
                    control::save_prefs(&self.prefs);
                }
                // the workspaces, as the Mac's ⌘1–⌘6 (panels.rs workspace_cmd, on the control window's next frame)
                n @ ("1" | "2" | "3" | "4" | "5" | "6") if !repeat && !self.alt => {
                    crate::menu::choose(crate::menu::Cmd::Workspace(crate::menu::WsCmd::Index(n.parse::<usize>().unwrap_or(1) - 1)));
                }
                "q" if !repeat => self.request_quit(el),
                "s" if !repeat => self.save_as_dialog(),
                "z" => self.undo(self.shift),
                _ => {}
            },
            // the previous / next workspace (the Mac's ⌥⌘← / ⌥⌘→; Ctrl+Alt+arrows turn the screen on many Windows PCs)
            Key::Named(NamedKey::PageUp) if self.ctrl && !repeat => crate::menu::choose(crate::menu::Cmd::Workspace(crate::menu::WsCmd::Step(-1))),
            Key::Named(NamedKey::PageDown) if self.ctrl && !repeat => crate::menu::choose(crate::menu::Cmd::Workspace(crate::menu::WsCmd::Step(1))),
            Key::Named(NamedKey::Escape) => if self.edit_mode != handles::Mode::None { self.set_edit_mode(self.edit_mode) } else if self.screen_is_full() { self.set_full(false) },
            Key::Character(c) if c.eq_ignore_ascii_case("f") && !repeat => { let full = self.screen_is_full(); self.set_full(!full) }
            Key::Character(c) if c.eq_ignore_ascii_case("d") && !repeat => self.to_next_display(),
            Key::Character(c) if c.eq_ignore_ascii_case("o") && !repeat => self.next_screen(),
            // The chosen layer's points (AppModel.swift `key`): E corners, W mesh; while editing, Tab
            // and the arrows work on the points.
            Key::Character(c) if c.eq_ignore_ascii_case("e") && !repeat => self.set_edit_mode(handles::Mode::Corners),
            Key::Character(c) if c.eq_ignore_ascii_case("w") && !repeat => self.set_edit_mode(handles::Mode::Bezier),   // one mesh mode with handles
            Key::Character(c) if c.eq_ignore_ascii_case("b") && !repeat => self.set_edit_mode(handles::Mode::Bezier),
            Key::Character(c) if c.eq_ignore_ascii_case("p") && !repeat => self.toggle_hand(),
            // C: the crop frame on the preview (Mac #391)
            Key::Character(c) if c.eq_ignore_ascii_case("c") && !repeat => { self.crop_key = !self.crop_key; self.crop_hold = None; self.dirty = true; }
            Key::Character(c) if c.eq_ignore_ascii_case("v") && !repeat => self.select_tool(),
            Key::Named(NamedKey::Tab) if self.edit_mode != handles::Mode::None => self.next_point(if self.shift { -1 } else { 1 }),
            Key::Named(NamedKey::ArrowLeft) if self.edit_mode != handles::Mode::None => self.nudge(-1.0, 0.0),
            Key::Named(NamedKey::ArrowRight) if self.edit_mode != handles::Mode::None => self.nudge(1.0, 0.0),
            Key::Named(NamedKey::ArrowUp) if self.edit_mode != handles::Mode::None => self.nudge(0.0, 1.0),
            Key::Named(NamedKey::ArrowDown) if self.edit_mode != handles::Mode::None => self.nudge(0.0, -1.0),
            Key::Character(c) if c.as_str() == "0" => self.reset_chosen(),
            // ' the preview's grid, ; snapping (Illustrator's keys, Mac #379); + = still scale
            Key::Character(c) if c.as_str() == "'" && !repeat => { self.prefs.preview_grid = !self.prefs.preview_grid; control::save_prefs(&self.prefs); self.redraw_all(); }
            Key::Character(c) if c.as_str() == ";" && !repeat => { let on = !self.prefs.snap_grid; (self.prefs.snap_grid, self.prefs.snap_objects) = (on, on); control::save_prefs(&self.prefs); let t = if on { self.tr("吸着 入", "Snapping on") } else { self.tr("吸着 切", "Snapping off") }; self.notify(t); }
            Key::Character(c) if matches!(c.as_str(), "+" | "=") => self.bump(edit::Field::Scale, true),
            Key::Character(c) if matches!(c.as_str(), "-" | "_") => self.bump(edit::Field::Scale, false),
            Key::Character(c) if c.as_str() == "[" => self.bump(edit::Field::Rotation, true),
            Key::Character(c) if c.as_str() == "]" => self.bump(edit::Field::Rotation, false),
            Key::Character(c) if c.eq_ignore_ascii_case("s") && !repeat => self.toggle_control(el),
            Key::Character(c) if c.eq_ignore_ascii_case("i") && !repeat => { let on = !self.info_shown_now(); self.set_info(on) }
            Key::Character(c) if c.eq_ignore_ascii_case("a") && !repeat => self.set_audio(!self.sound_on),
            Key::Character(c) if c.eq_ignore_ascii_case("q") && !repeat => self.request_quit(el),
            Key::Character(c) if c.eq_ignore_ascii_case("n") && !repeat => { self.show_ident = !self.show_ident; self.redraw_all(); }
            Key::Character(c) if c.eq_ignore_ascii_case("t") && !repeat => { self.show_labels = !self.show_labels; self.redraw_all(); }
            Key::Character(c) if (c.eq_ignore_ascii_case("h") || c.as_str() == "?") && !repeat => { self.show_help = !self.show_help; self.redraw_all(); }
            Key::Character(c) if c.eq_ignore_ascii_case("g") && !repeat => self.toggle_grid(),
            Key::Character(c) if c.eq_ignore_ascii_case("z") && self.shift && !repeat => if let Some(c) = &mut self.control { c.fit_layer(); },
            Key::Character(c) if c.eq_ignore_ascii_case("l") && !repeat => self.next_layer(),
            Key::Character(c) if c.eq_ignore_ascii_case("m") && !repeat => {
                if !self.sync { let t = self.tr("No-Sync なので、マスター・フォロワーは切り替えられません（Sync ▸ Sync 設定… で Sync にする）", "No-Sync, so the role can't change (switch to Sync in Sync ▸ Sync Settings…)"); self.notify(t); }
                else if self.master.is_some() { self.step_down(now); }
                else if let Err(e) = self.become_master() { self.notify(e); }
                self.next_status = 0.0;
            }
            // Master keys, as on the Mac: space, ← → (shift: 1 s), ↑ or R to the start, ↓ near the end.
            Key::Named(NamedKey::Space) if !repeat => if let Some(m) = &mut self.master { m.toggle(now); },
            Key::Named(NamedKey::ArrowLeft) => if let Some(m) = &mut self.master { m.jump_by(-step, longest, now); },
            Key::Named(NamedKey::ArrowRight) => if let Some(m) = &mut self.master { m.jump_by(step, longest, now); },
            Key::Named(NamedKey::ArrowUp) => if let Some(m) = &mut self.master { m.jump_to(0.0, longest, now); },
            Key::Named(NamedKey::ArrowDown) => if let Some(m) = &mut self.master { if end > 3.0 { m.jump_to(end - 3.0, longest, now); } },
            Key::Character(c) if c.eq_ignore_ascii_case("r") => if let Some(m) = &mut self.master { m.jump_to(0.0, longest, now); },
            _ => {}
        }
    }

    /// S: show or hide the control window (over a full-screen output too).
    fn toggle_control(&mut self, el: &ActiveEventLoop) {
        let on_top = self.any_full();
        let screen = self.screen_window().cloned();
        if let Some(c) = &mut self.control {
            // Hidden only when it is really in front: under a full screen S brings it up (Mac toggleControl).
            let show = !c.visible() || (on_top && !c.focused());
            c.set_visible(show, on_top);
            if !show { if let Some(w) = screen { w.focus_window(); } }
        } else if let Some(g) = &self.gpu {
            match ui::Control::new(el, g, on_top, self.args.control_size) {
                Ok(c) => self.control = Some(c),
                Err(e) => self.notify(e),
            }
        }
    }

    fn control_event(&mut self, el: &ActiveEventLoop, ev: WindowEvent) {
        let (Some(c), Some(g)) = (&mut self.control, &self.gpu) else { return };
        // Asked before egui sees the event: Return or Esc that ends typing belongs to the field.
        let typing = c.typing();
        c.on_event(g, &ev);
        match ev {
            // Closing it only hides it (S brings it back); closing the screen window quits.
            WindowEvent::CloseRequested => c.set_visible(false, false),
            WindowEvent::RedrawRequested => {
                let mut view = self.view();
                let shown = self.chosen_screen().map(|s| (s.id.clone(), s.blend));
                let before = self.prefs.clone();
                let (Some(c), Some(g)) = (&mut self.control, &mut self.gpu) else { return };
                // While playing, a window nobody uses rests: no preview, words once a second, so the
                // Screen keeps its time (AppModel.swift updateResting, :2277).
                let after = self.prefs.rest_after as u64;
                view.resting = after > 0 && view.playing && view.editing.as_ref().map(|d| d.always).unwrap_or(true) && c.unused_for() > Duration::from_secs(after);
                if !view.resting && c.visible() {
                    upload_frames(g, &self.clips, &mut self.uploaded);
                    // a zoomed picture is drawn as wide as it is shown, up to 4096
                    let wide = match c.preview_px() { 0 => 960, px => px.clamp(960, 4096) };
                    if let Some((texture, (w, h), generation)) = shown.and_then(|(id, blend)| g.render_preview(&id, &blend, wide)) {
                        view.preview = Some((c.preview_id(g, &texture, generation), [w as f32, h as f32]));
                    }
                }
                c.set_pace(view.playing && !view.resting, view.resting);
                let actions = c.paint(g, &mut view, &mut self.prefs);
                if self.prefs != before { control::save_prefs(&self.prefs); }
                for a in actions { self.apply(a); }
            }
            WindowEvent::ModifiersChanged(m) => self.take_modifiers(m.state()),
            // Movie files dragged from Explorer onto the window go into Footage (all of one drag together).
            WindowEvent::DroppedFile(path) => self.dropped_files.push(path),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !typing => {
                // Delete and Backspace take the row pressed last, only typed in this window.
                if matches!(event.logical_key, Key::Named(NamedKey::Delete) | Key::Named(NamedKey::Backspace)) && !self.ctrl {
                    if !event.repeat { if let Some(c) = &mut self.control { c.delete_row(); } }
                    return;
                }
                // After a click in the preview, the arrows move the picked layers by 1 pixel of the Screen (Shift: 10; Mac #384).
                let arrow = match &event.logical_key {
                    Key::Named(NamedKey::ArrowLeft) => (-1.0, 0.0), Key::Named(NamedKey::ArrowRight) => (1.0, 0.0),
                    Key::Named(NamedKey::ArrowUp) => (0.0, 1.0), Key::Named(NamedKey::ArrowDown) => (0.0, -1.0), _ => (0.0, 0.0),
                };
                if arrow != (0.0, 0.0) && !self.ctrl && self.edit_mode == handles::Mode::None && self.control.as_ref().is_some_and(|c| c.preview_keys()) {
                    self.nudge_layers(arrow.0, arrow.1);
                    return;
                }
                // After a layer or footage row was pressed, ↑ ↓ move through that list (Shift: the picked range grows).
                let by = match &event.logical_key { Key::Named(NamedKey::ArrowUp) => -1, Key::Named(NamedKey::ArrowDown) => 1, _ => 0 };
                if by != 0 && !self.ctrl && self.shift && self.control.as_mut().map(|c| c.list_key(panels::ListCmd::Extend(by))).unwrap_or(false) { return; }
                if by != 0 && !self.ctrl && self.control.as_mut().map(|c| c.list_arrow(by)).unwrap_or(false) { return; }
                // The list's other keys (Akira 2026-12-07, Mac #371): Esc chooses nothing (corner or mesh editing ends
                // first, as before), Home / End, F2 / Enter names the chosen layer.
                let cmd = match &event.logical_key {
                    Key::Named(NamedKey::Escape) if self.edit_mode == handles::Mode::None => Some(panels::ListCmd::Clear),
                    Key::Named(NamedKey::Home) => Some(panels::ListCmd::Edge { last: false, shift: self.shift }),
                    Key::Named(NamedKey::End) => Some(panels::ListCmd::Edge { last: true, shift: self.shift }),
                    Key::Named(NamedKey::F2) | Key::Named(NamedKey::Enter) if !event.repeat => Some(panels::ListCmd::Rename),
                    _ => None,
                };
                if let Some(cmd) = cmd.filter(|_| !self.ctrl) { if self.control.as_mut().map(|c| c.list_key(cmd)).unwrap_or(false) { return; } }
                self.key(el, &event.logical_key, event.repeat)
            }
            _ => {}
        }
    }
}

/// A second SyncPlayer brings the first one's windows to the front and ends (single.rs).
#[cfg(windows)]
fn single_instance() -> Option<std::fs::File> {
    match single::claim(&std::env::temp_dir().join("SyncPlayer-win-player.lock")) {
        Ok(held) => held,
        Err(Some(pid)) if single::bring_to_front(pid) => {
            eprintln!("SyncPlayer is already running (pid {pid}); brought it to the front. Use --multi for a test copy.");
            std::process::exit(0)
        }
        Err(_) => fail("SyncPlayer is already running on this PC. Use that window (a test copy: start it with --multi)."),
    }
}
#[cfg(not(windows))]
fn single_instance() -> Option<std::fs::File> { None }
fn main() {
    let args = parse_args().unwrap_or_else(|e| fail(&e));
    // One SyncPlayer per PC: the second one tells and quits (--multi, --local and a test beacon port are exempt).
    let _single = if args.multi || args.local || args.beacon_port != BEACON_PORT { None } else { single_instance() };
    let mut app = App::new(args);
    // Sync off: always a master, with no network (plays, stops and seeks on its own clock).
    let role = start_role(&app.args, &app.prefs) && app.sync;
    if role || (!app.sync && !app.args.local) {
        app.become_master().unwrap_or_else(|e| fail(&e));
        // The exhibition master plays by itself 3 s after opening; with --master the keys do it.
        if role && !app.args.master { app.autoplay_at = Some(app.host() + 3.0); }
    }
    let el = EventLoop::new().unwrap_or_else(|e| fail(&format!("event loop: {e}")));
    let _ = el.run_app(&mut app);
    app.save_now(); // a change in the last half second
}
