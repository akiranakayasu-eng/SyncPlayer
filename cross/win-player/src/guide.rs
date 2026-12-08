//! The Guide tab's steps (ControlView.swift `stepsSection` :1762, AppModel.swift `learned` :856),
//! the check before an exhibition (AppModel.swift `runExhibitCheck` :2441), the practice show
//! (Practice.swift) and keeping the PC awake while it shows (AppModel.swift :2291).
use crate::panels::{Action, Prefs, View};
use crate::App;
use egui::{RichText, Ui};
use std::path::{Path, PathBuf};

/// Something this PC has been seen to do (a ✓ in the Guide). Bits of `Prefs::learned`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Done { Played, Fullscreen, Added, Adjusted, Mask, Ident, Synced, Rebooted }

impl Done {
    pub fn bit(self) -> u16 { 1 << self as u16 }
    pub fn in_(self, p: &Prefs) -> bool { p.learned & self.bit() != 0 }
}

pub const MANUAL: &str = "https://lecture.nakayasu.com/syncplayer/";
macro_rules! concat_manual { ($part:literal) => { concat!("https://lecture.nakayasu.com/syncplayer/#", $part) }; }
pub const SAMPLES: &str = "https://github.com/akiranakayasu-eng/SyncPlayer/releases/latest";

/// The manual's page for a part of the window (the "?" beside a heading, AppModel.swift
/// `openManual` :885): the parts the Mac has one for.
pub fn manual_part(key: &str) -> Option<&'static str> {
    Some(match key {
        "screens" => concat_manual!("outputs"),
        "layers" => concat_manual!("layers"),
        "footage" => concat_manual!("clips"),
        "seats" => concat_manual!("seats"),
        "check" => concat_manual!("check"),
        "machines" => concat_manual!("macs"),
        "thispc" => concat_manual!("exhibit"),
        "trouble" => concat_manual!("trouble"),
        "step1" => concat_manual!("step1"),
        "step2" => concat_manual!("step2"),
        "step3" => concat_manual!("step3"),
        "step4" => concat_manual!("step4"),
        _ => return None,
    })
}

pub fn steps(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>) {
    let t = crate::theme::theme(ui.visuals().dark_mode);
    let l = |ja: &'static str, en: &'static str| if p.japanese { ja } else { en };
    let note = |ui: &mut Ui, words: &str| { ui.add(egui::Label::new(RichText::new(words).small().color(t.weak)).wrap()); };
    note(ui, l("上から順に進めると、1 台で試すところから展示の形まで覚えられます。できたら ✓ が付きます（この PC で見えたことだけ）。",
        "Work from the top to learn everything from one machine to an exhibition. A ✓ appears when done (only what this PC can see)."));
    ui.add_space(4.0);
    if ui.add_enabled(!v.busy, egui::Button::new(l("練習用のショーを開く", "Open the Practice Show")))
        .on_hover_text(l("番号入りの映像 4 本と丸いマスクの見本", "4 numbered clips and a round mask")).clicked() { out.push(Action::OpenPractice); }
    ui.horizontal_wrapped(|ui| {
        if ui.button(l("サンプルのページ…", "Samples Page…")).on_hover_text(SAMPLES).clicked() { out.push(Action::OpenUrl(SAMPLES)); }
        if ui.button(l("使い方のページ…", "Manual…")).on_hover_text(MANUAL).clicked() { out.push(Action::OpenUrl(MANUAL)); }
    });
    let head = |ui: &mut Ui, words: &str, key: &str, out: &mut Vec<Action>| {
        ui.add_space(8.0);
        let r = ui.horizontal(|ui| {
            ui.label(RichText::new(words).strong().size(13.0));
            // it keeps its place, and shows while the pointer is over the heading
            let (mark, _) = ui.allocate_exact_size(egui::vec2(16.0, 14.0), egui::Sense::hover());
            mark
        });
        if let Some(url) = manual_part(key) { crate::panels::help_mark(ui, &t, r.response.rect, r.inner, url, out); }
    };
    let line = |ui: &mut Ui, done: bool, words: &str| {
        ui.horizontal_top(|ui| {
            let (mark, color) = if done { ("\u{e184}", t.good) } else { ("\u{e18a}", t.weak) };
            ui.label(RichText::new(mark).family(egui::FontFamily::Name(crate::fonts::ICONS.into())).size(13.0).color(color));
            ui.add(egui::Label::new(words).wrap());
        });
    };
    head(ui, "1. Play on one PC", "step1", out);
    line(ui, !v.clips.is_empty(), l("映像を開く（練習用でも自分の映像でも）", "Open clips (practice or your own)"));
    line(ui, Done::Played.in_(p), l("再生・停止する（space か上の再生ボタン）", "Play and stop (space or ▶ at the top)"));
    line(ui, Done::Fullscreen.in_(p), l("左の「全画面にする（F）」を入れ、S で操作の窓を出し入れする", "Turn on Full Screen (F) at the left; S shows and hides the control window"));
    head(ui, "2. Build the picture", "step2", out);
    line(ui, Done::Added.in_(p), l("左の Footage の ＋ か、右クリックの「差し替え」で自分の映像を入れる", "Add your clips with + or right-click › Replace in Footage"));
    line(ui, Done::Adjusted.in_(p), l("Properties のタブで位置・大きさ・四隅などを変える（Ctrl+Z で戻せる）", "Change position, scale, corners in Properties (Ctrl+Z undoes)"));
    line(ui, Done::Mask.in_(p), l("自分のマスク画像を使う（なくてもよい）", "Use your own mask image (optional)"));
    line(ui, !v.show_name.is_empty(), l("ショーを保存する（変えた所は自動で書き込まれる。別名は Ctrl+S）", "Save the show (changes are written by themselves; Ctrl+S: another name)"));
    head(ui, "3. Sync several machines", "step3", out);
    line(ui, Done::Ident.in_(p), l("N で PC の名前とディスプレイの番号を出す", "Press N to show PC names and display numbers"));
    line(ui, Done::Synced.in_(p), l("同じネットワークの別の機器とつなぎ、この PC がフォロワーで合う（フォロワーの PC で ✓）", "Follow a master on the same network (✓ on the follower)"));
    head(ui, "4. Set up the exhibition", "step4", out);
    line(ui, v.opens_at_login, l("Setup のタブで「ログインしたら開く」を入れる（全台）", "In Setup, turn on Open at Login (all machines)"));
    line(ui, p.exhibit_master, l("「展示のマスター」を 1 台だけに入れる（マスターの PC で ✓）", "Turn on Exhibition Master on one machine only (✓ on the master)"));
    let mut seen = Done::Rebooted.in_(p);
    if ui.checkbox(&mut seen, l("電源を切って入れ直し、同じ状態に戻るのを見た", "Restarted and saw it come back the same")).changed() { out.push(Action::SawReboot(seen)); }
    ui.add_space(8.0);
    if ui.button(l("✓ の記録を消す", "Clear ✓ Marks")).on_hover_text(l("次の人が最初から練習するとき", "For the next person to start from the beginning")).clicked() { out.push(Action::ForgetDone); }
}

// ---- the check before an exhibition

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Some(true) fine, Some(false) needs doing, None: can't be told from the app.
    pub ok: Option<bool>,
    pub text: String,
    pub fix: String,
}

/// What the check looks at.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub saved: bool,
    pub all_open: bool,
    pub masks_ok: bool,
    pub any_full: bool,
    pub opens_at_login: bool,
    pub master: bool,
    pub exhibit_master: bool,
    pub taken_over: bool,
    /// On a master: Windows followers heard, and how many are on another version; all followers.
    pub followers: usize,
    pub windows_followers: usize,
    pub other_version: usize,
    pub master_seen: bool,
    /// The followed master's version, when it is a Windows player.
    pub same_version: Option<bool>,
    pub network: Option<bool>,
    pub words_off: bool,
    pub auto_login: Option<bool>,
}

pub fn check(f: &Facts, japanese: bool) -> Vec<Item> {
    let mut out = vec![];
    let mut add = |ok: Option<bool>, text: (&str, &str), fix: (&str, &str)| {
        out.push(Item { ok, text: if japanese { text.0 } else { text.1 }.into(), fix: if japanese { fix.0 } else { fix.1 }.into() });
    };
    add(Some(f.saved), ("ショーを保存してある", "The show is saved"), ("上の保存ボタンで保存する（開き直すと、このショーが開く）", "Save with the button at the top (it opens next time)"));
    add(Some(f.all_open), ("映像が全部開ける", "All clips open"), ("左の Footage で「開けない」の行を右クリックして「差し替え」", "In Footage, right-click the rows that can't open › Replace"));
    add(Some(f.masks_ok), ("マスクが全部読める", "All masks are readable"), ("Properties のタブのマスクで画像を選び直す", "Choose the image again under Mask in Properties"));
    add(Some(f.any_full), ("全画面の Screen がある", "A screen is full screen"), ("左の Screen で「全画面にする（F）」を入れる", "Turn on Full Screen (F) under Screens"));
    add(Some(f.opens_at_login), ("ログインしたら SyncPlayer を開く", "SyncPlayer opens at login"), ("下の「ログインしたら SyncPlayer を開く」を入れる（全台）", "Turn on Open SyncPlayer at Login below (all machines)"));
    if f.master {
        add(Some(f.exhibit_master), ("この PC は展示のマスター", "This PC is the exhibition master"), ("マスターの PC なら「この PC を展示のマスターにする」を入れる（1 台だけ）", "On the master, turn on Make This PC the Exhibition Master (one only)"));
        if f.followers == 0 {
            add(None, ("フォロワーが見えない（ほかの機器を開いてから点検する）", "No followers seen (open the other machines first)"), ("", ""));
        } else {
            // Mac and iPad number their versions on their own: only Windows players are compared.
            let ja = if f.other_version == 0 { format!("フォロワー {} 台（Windows {} 台は同じ版。Mac・iPad の版はそれぞれで確かめる）", f.followers, f.windows_followers) }
                else { format!("Windows のフォロワー {} 台のうち {} 台が別の版", f.windows_followers, f.other_version) };
            let en = if f.other_version == 0 { format!("{} follower(s) ({} Windows on this version; check Mac and iPad versions on them)", f.followers, f.windows_followers) }
                else { format!("{} of {} Windows follower(s) on another version", f.other_version, f.windows_followers) };
            add(Some(f.other_version == 0), (&ja, &en), ("版のちがう PC に、同じ版を入れる", "Install the same version on those PCs"));
        }
    } else {
        add(Some(f.master_seen), ("マスターが見えている", "The master is seen"), ("マスターを開く。開いているなら同じネットワークか確かめる", "Open the master. If it is open, check the network"));
        if let Some(same) = f.same_version { add(Some(same), ("マスターと同じ版", "Same version as the master"), ("同じ版を入れる", "Install the same version")); }
    }
    add(Some(!(f.taken_over && f.exhibit_master && !f.master)), ("展示のマスターは 1 台だけ", "Only one exhibition master"), ("ほかの機器の「展示のマスター」を切る", "Turn off Exhibition Master on the other machine"));
    add(f.network, ("ネットワークに届く", "The network is reachable"), ("LAN につながっているか、Windows のファイアウォールで SyncPlayer を許可しているか確かめる", "Check the LAN, and that Windows Firewall allows SyncPlayer"));
    add(Some(f.words_off), ("動作確認の文字と名前の表示（I・N・T・H）を消してある", "Info text and names (I, N, T, H) are off"), ("I・N・T・H を切る", "Turn off I, N, T and H"));
    add(None, ("停電のあと電源が戻ると PC が起動する", "The PC starts when power returns"), ("PC の BIOS / UEFI の設定（AC 電源が戻ったら起動）を確かめる", "Check the BIOS / UEFI setting (power on after AC returns)"));
    add(f.auto_login, ("電源を入れると自動でサインインする", "It signs in automatically"), ("Windows の自動サインインを設定する", "Set up automatic sign-in in Windows"));
    add(None, ("Windows Update が展示の時間に再起動しない", "Windows Update won't restart during the show"), ("設定 → Windows Update で、アクティブ時間を展示の時間にするか、更新を一時停止する", "Settings → Windows Update: set active hours to the show, or pause updates"));
    out
}

pub fn check_list(ui: &mut Ui, v: &View, p: &Prefs, out: &mut Vec<Action>) {
    let t = crate::theme::theme(ui.visuals().dark_mode);
    let l = |ja: &'static str, en: &'static str| if p.japanese { ja } else { en };
    ui.horizontal(|ui| {
        if ui.button(l("点検する", "Check")).on_hover_text(l("展示に入る前に、この PC の設定とつながりを一度に確かめる", "Check this PC's settings and connections at once")).clicked() { out.push(Action::Check); }
        if v.checks.is_some() && ui.button(l("クリア", "Clear")).clicked() { out.push(Action::ClearCheck); }
    });
    for c in v.checks.iter().flatten() {
        ui.horizontal_top(|ui| {
            let (mark, color) = match c.ok { Some(true) => ("\u{e184}", t.good), Some(false) => ("\u{e4e0}", t.warn), None => ("\u{e3e8}", t.weak) };
            ui.label(RichText::new(mark).family(egui::FontFamily::Name(crate::fonts::ICONS.into())).size(13.0).color(color));
            ui.vertical(|ui| {
                ui.add(egui::Label::new(&c.text).wrap());
                if c.ok != Some(true) && !c.fix.is_empty() {
                    let fix = if c.ok.is_none() { format!("{}{}", l("アプリからは確かめられない。", "Can't be checked from the app. "), c.fix) } else { c.fix.clone() };
                    ui.add(egui::Label::new(RichText::new(fix).small().color(t.weak)).wrap());
                }
            });
        });
    }
}

// ---- the practice show

const COLORS: [&str; 4] = ["0xCC4040", "0x338C4D", "0x3859BF", "0xBF9926"];
const SIZE: (u32, u32) = (640, 360);

pub fn practice_folder() -> Option<PathBuf> { Some(crate::storage::base().join("practice")) }

/// Black with a white ellipse: the movie shows only inside it.
fn write_mask(to: &Path) -> Result<(), String> {
    let (w, h) = SIZE;
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        let (a, b) = (w as f64 / 2.0 - 40.0, h as f64 / 2.0 - 20.0);
        let (dx, dy) = (x as f64 + 0.5 - w as f64 / 2.0, y as f64 + 0.5 - h as f64 / 2.0);
        let v = if (dx / a).powi(2) + (dy / b).powi(2) <= 1.0 { 255 } else { 0 };
        image::Rgba([v, v, v, 255])
    });
    img.save(to).map_err(|e| e.to_string())
}

/// A movie: its colour, its big number, a bar that runs across once a second and the time and
/// frame number (to compare machines frame by frame).
fn write_movie(n: usize, to: &Path) -> Result<(), String> {
    let (w, h) = SIZE;
    let font = r"C\:/Windows/Fonts/arialbd.ttf";
    let filter = format!("[0]drawtext=fontfile='{font}':text='{n}':fontsize=200:fontcolor=white:x=(w-text_w)/2:y=40,\
        drawtext=fontfile='{font}':text='%{{pts\\:hms}}   frame %{{n}}':fontsize=28:fontcolor=white:x=(w-text_w)/2:y=272[a];\
        [a][1]overlay=x='mod(n,30)/30*main_w':y=main_h-44:shortest=1");
    // written under another name and renamed when whole, so a half-made movie is not taken for one
    let part = to.with_extension("part.mp4");
    let mut cmd = std::process::Command::new(crate::decoder::tool("ffmpeg"));
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y",
        "-f", "lavfi", "-i", &format!("color={}:size={w}x{h}:rate=30:duration=10", COLORS[(n - 1) % 4]),
        "-f", "lavfi", "-i", "color=white:size=24x24:rate=30:duration=10",
        "-filter_complex", &filter, "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-g", "30", "-pix_fmt", "yuv420p", "-movflags", "+faststart"]).arg(&part);
    let out = crate::decoder::quiet(&mut cmd).output().map_err(|e| format!("ffmpeg: {e}"))?;
    if !out.status.success() { let _ = std::fs::remove_file(&part); return Err(String::from_utf8_lossy(&out.stderr).trim().to_string()); }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// One Screen, the four movies in a 2×2 grid (the front layer first), the round mask on the front.
fn practice_show() -> serde_json::Value {
    let clips: Vec<_> = (1..=4).map(|n| serde_json::json!({ "id": format!("c{n}"), "path": format!("練習{n}.mp4") })).collect();
    // back first: the last layer is the front one and takes the first cell (top left)
    let layers: Vec<_> = (0..4usize).map(|i| {
        let k = 3 - i;
        let (x0, y0) = ((k % 2) as f64 / 2.0, 1.0 - (k / 2 + 1) as f64 / 2.0);
        let (x1, y1) = (x0 + 0.5, y0 + 0.5);
        let mut l = serde_json::json!({ "id": format!("practice-layer-{}", i + 1), "clipID": format!("c{}", i + 1), "visible": true, "opacity": 1.0, "maskInvert": false,
            "look": { "corners": [x0, y0, x1, y0, x1, y1, x0, y1] } });
        if i == 3 { l["mask"] = serde_json::json!("練習マスク（丸）.png"); }
        l
    }).collect();
    serde_json::json!({ "version": 3, "id": "SyncPlayer-practice", "loopTogether": true, "loopLength": 0.0, "clips": clips,
        "seats": [ { "id": "practice-seat", "name": "A", "outputs": [ { "id": "practice-screen", "name": "練習の Screen", "screen": 0, "fullscreen": false, "layers": layers } ] } ] })
}

/// Makes what is missing (a few seconds the first time) and writes the show anew.
/// The practice movies, made once (ffmpeg) in `folder`: their paths.
pub fn practice_movies(folder: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    (1..=4).map(|n| {
        let movie = folder.join(format!("練習{n}.mp4"));
        if !movie.is_file() { write_movie(n, &movie)?; }
        Ok(movie)
    }).collect()
}

pub fn make_practice(folder: &Path) -> Result<PathBuf, String> {
    practice_movies(folder)?;
    let mask = folder.join("練習マスク（丸）.png");
    if !mask.is_file() { write_mask(&mask)?; }
    let show = folder.join("練習.syncshow");
    crate::edit::write(&show, &practice_show())?;
    Ok(show)
}

// ---- keeping awake

/// While playing or showing full screen, Windows neither sleeps nor turns the display off.
fn keep_awake(on: bool) {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn SetThreadExecutionState(flags: u32) -> u32; }
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM: u32 = 1;
    const DISPLAY: u32 = 2;
    unsafe { SetThreadExecutionState(if on { CONTINUOUS | SYSTEM | DISPLAY } else { CONTINUOUS }); }
}

/// Windows' automatic sign-in, as far as the registry tells (read only); None: not told.
fn auto_login() -> Option<bool> {
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["query", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", "/v", "AutoAdminLogon"]);
    let out = crate::decoder::quiet(&mut cmd).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let value = text.lines().find(|l| l.contains("AutoAdminLogon"))?.split_whitespace().last()?.to_string();
    Some(value == "1")
}

impl App {
    /// Called a few times a second: the Guide's ✓ and the sleep setting.
    pub fn watch_done(&mut self, now: f64) {
        let playing = self.shown.as_ref().map(|(s, _)| s.playing).unwrap_or(false);
        let full = self.any_full();
        let awake = playing || full;
        if awake != self.awake { self.awake = awake; keep_awake(awake); }
        let mut seen = 0;
        if playing && self.master.is_some() { seen |= Done::Played.bit(); }
        if full { seen |= Done::Fullscreen.bit(); }
        if self.show_ident { seen |= Done::Ident.bit(); }
        if self.master.is_none() && self.f.master_alive(now) && self.f.adopted && self.shown.is_some() { seen |= Done::Synced.bit(); }
        self.did(seen);
    }

    pub fn did(&mut self, bits: u16) {
        if self.args.no_save || self.prefs.learned | bits == self.prefs.learned { return; }
        self.prefs.learned |= bits;
        crate::control::save_prefs(&self.prefs);
    }

    /// What a change to the show shows has been learned.
    pub fn did_change(&mut self, c: &crate::edit::Change) {
        use crate::edit::Change as C;
        let practice = practice_folder().map(|f| self.path.starts_with(f)).unwrap_or(false);
        let bit = match c {
            C::AddClips { .. } | C::ReplaceClip { .. } => Done::Added,
            C::Number { .. } | C::Corners { .. } | C::Mesh { .. } => Done::Adjusted,
            C::Mask { path: Some(_), .. } if !practice => Done::Mask,
            _ => return,
        };
        self.did(bit.bit());
    }

    pub fn run_check(&mut self) {
        let now = self.host();
        let peers = self.master.as_ref().map(|m| m.peers(now)).unwrap_or_default();
        let windows: Vec<_> = peers.iter().filter(|p| p.os.as_deref() == Some("win")).collect();
        let facts = Facts {
            saved: self.path.is_file(),
            all_open: !self.missing.iter().any(|m| !m.contains("mask")),
            masks_ok: !self.missing.iter().any(|m| m.contains("mask")),
            any_full: self.screens.iter().any(|s| s.full) || self.any_full(),
            opens_at_login: self.opens_at_login,
            master: self.master.is_some(),
            exhibit_master: self.prefs.exhibit_master,
            taken_over: self.exhibit_taken_over,
            followers: peers.len(), windows_followers: windows.len(),
            other_version: windows.iter().filter(|p| p.ver != crate::VERSION).count(),
            master_seen: self.f.master_alive(now),
            same_version: self.f.master_ver.as_ref().filter(|v| v.ends_with("-win") && self.f.master_alive(now)).map(|v| v == crate::VERSION),
            // tests and --local send nothing to the network
            network: (!self.args.local && !self.args.no_broadcast).then(|| network_reaches(self.args.broadcast)),
            words_off: !self.info_shown_now() && !self.show_ident && !self.show_labels && !self.show_help,
            auto_login: auto_login(),
        };
        self.checks = Some(check(&facts, self.prefs.japanese));
    }

    /// The practice show, made on another thread and opened like any show.
    pub fn open_practice(&mut self) {
        let Some(folder) = practice_folder() else { return };
        let (w, h) = (self.args.w, self.args.h);
        let t = self.tr("練習用の映像を用意しています…", "Preparing practice clips…");
        self.notify(t);
        self.save_now();
        self.pick(move || crate::control::Picked::Show(Some(make_practice(&folder).and_then(|p| crate::Loaded::read(&p, Some("A"), w, h)))));
    }

    /// Footage is empty: the practice movies go into it (Footage only, no layer; Mac #442 loads its bundled
    /// samples the same way). Made once with ffmpeg, then reused.
    pub fn add_samples(&mut self) {
        let Some(folder) = practice_folder() else { return };
        let t = self.tr("練習用の映像を用意しています…", "Preparing practice clips…");
        self.notify(t);
        self.pick(move || match practice_movies(&folder) {
            Ok(files) => crate::control::Picked::Movies(files, None),
            Err(e) => crate::control::Picked::Failed(e),
        });
    }
}

/// A small packet to the LAN's broadcast address goes out without an error (as the Mac probes).
fn network_reaches(to: Option<std::net::Ipv4Addr>) -> bool {
    let targets = to.map(crate::net::Broadcast::To).unwrap_or(crate::net::Broadcast::Adapters).targets();
    std::net::UdpSocket::bind(("0.0.0.0", 0)).and_then(|s| {
        s.set_broadcast(true)?;
        let probe = syncplayer_proto::sp2_net::seal_udp(&crate::net::room::PROBE, br#"{"k":"x"}"#);
        for a in &targets { s.send_to(&probe, (*a, syncplayer_proto::BEACON_PORT))?; }
        Ok(())
    }).is_ok()
}

pub fn open_url(url: &str) { let _ = std::process::Command::new("explorer").arg(url).spawn(); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_headings_open_the_macs_manual_pages() {
        assert_eq!(manual_part("footage"), Some("https://lecture.nakayasu.com/syncplayer/#clips"));
        assert!(manual_part("layers").unwrap().starts_with(MANUAL));
        assert_eq!(manual_part("transform"), None);
    }

    #[test]
    fn the_check_marks_what_needs_doing() {
        let mut f = Facts { saved: true, all_open: true, masks_ok: true, master: true, words_off: false, followers: 2, windows_followers: 1, other_version: 1, ..Default::default() };
        let items = check(&f, false);
        let bad: Vec<&str> = items.iter().filter(|i| i.ok == Some(false)).map(|i| i.text.as_str()).collect();
        assert_eq!(bad, ["A screen is full screen", "SyncPlayer opens at login", "This PC is the exhibition master", "1 of 1 Windows follower(s) on another version", "Info text and names (I, N, T, H) are off"]);
        f.master = false;
        assert!(check(&f, true).iter().any(|i| i.text == "マスターが見えている" && i.ok == Some(false)));
    }

    /// The practice show's files are made and the show reads with its four movies (needs ffmpeg).
    #[test]
    fn the_practice_show_opens() {
        let folder = std::env::temp_dir().join(format!("win-player-practice-{}", crate::edit::new_id()));
        if std::process::Command::new(crate::decoder::tool("ffmpeg")).arg("-version").output().is_err() { return; }
        let show = make_practice(&folder).unwrap();
        let doc = crate::edit::read(&show).unwrap();
        let sh = crate::show::ShowFile::parse(&doc.to_string(), &show).unwrap();
        for n in 1..=4 {
            let media = crate::decoder::Media::probe(&sh.clip_path(&format!("c{n}")).unwrap()).unwrap();
            assert_eq!((media.width, media.height), SIZE);
            assert!((media.len - 10.0).abs() < 0.05, "{}", media.len);
        }
        // the front layer is top left, with the round mask
        let front = &sh.seats[0].outputs[0].layers[3];
        assert_eq!(front.look.corners, Some([0.0, 0.5, 0.5, 0.5, 0.5, 1.0, 0.0, 1.0]));
        let mask = crate::gpu::load_mask(&sh.find(front.mask.as_ref().unwrap()).unwrap()).unwrap();
        let at = |x: u32, y: u32| mask.2[((y * mask.0 + x) * 4) as usize];
        assert_eq!((at(320, 180), at(5, 5)), (255, 0));

        // A Slice with an outline on that layer (the layer owns it): the outline and the layer's mask image both go to the Screen.
        let mut doc = doc.clone();
        doc["seats"][0]["outputs"][0]["layers"][3]["cut"] = serde_json::json!({ "id": "k1", "name": "Slice", "x": 0.5, "y": 0.0, "w": 0.5, "h": 1.0,
            "shape": [{ "x": 0.0, "y": 0.0 }, { "x": 1.0, "y": 0.0 }, { "x": 0.0, "y": 1.0 }] });
        std::fs::write(&show, doc.to_string()).unwrap();
        let l = crate::Loaded::read(&show, Some("A"), 640, 360).unwrap();
        let spec = &l.layers[0].1[3];
        assert_eq!(spec.region, [0.5, 0.0, 0.5, 1.0]);
        assert_eq!(spec.mask.as_ref().map(|m| (m.0, m.1)), Some((mask.0, mask.1)), "the mask image stays");
        let k = spec.cut.as_ref().expect("the outline is not dropped for the mask image");
        let at = |x: u32, y: u32| k.2[((y * k.0 + x) * 4) as usize];
        assert_eq!((at(2, 2), at(k.0 - 3, k.1 - 3)), (255, 0));
        let _ = std::fs::remove_dir_all(folder);
    }
}
