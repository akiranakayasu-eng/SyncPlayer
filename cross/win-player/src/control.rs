//! Between the player and the control window: what to show (a snapshot) and what its buttons do.
//! The words follow the Mac: the headline is AppModel.swift `roleHeadline` (:2438) / `headlineNow`
//! (:2416), the rows are `statusLines` (:2646), the loop settings are TopBar `setLoop`
//! (ControlView.swift:322), opening a show runs off this thread so the picture and the master's
//! beacons go on while the file dialog is up.
use crate::edit::Change;
use crate::panels::{Action, Prefs, StatusLine, View, CLIP_H, CLIP_H_AUTO, ICON_SIZE, ICON_SIZE_AUTO, LAYER_THUMB_SIZE, LAYER_THUMB_AUTO};
use crate::timefmt::time_string;
use crate::{memory, App, Loaded};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What came of a file dialog (None / empty: it was cancelled).
pub enum Picked {
    Show(Option<Result<Loaded, String>>),
    /// The open show read again for another seat.
    Seat(Result<Loaded, String>),
    SaveAs(Option<PathBuf>),
    /// Movies to add, or to put in place of a clip.
    Movies(Vec<PathBuf>, Option<String>),
    /// A mask image for a layer.
    Mask(Option<PathBuf>, String),
    /// Where Collect Files writes.
    CollectTo(Option<PathBuf>),
    /// File ▸ Storage Location: the folder chosen for the app's own files.
    DataFolder(Option<PathBuf>),
    /// A movie from a file for one layer.
    ForLayer(Option<PathBuf>, String),
    /// The file of a movie or mask that was not found.
    Located(Option<PathBuf>, crate::collect::Item),
    /// Work done away from the window that went wrong: said in the headline.
    Failed(String),
    /// Words to show (a file written away from the window).
    Told(String),
    /// View ▸ Workspace ▸ Import: the file's text (None: cancelled; empty: too large or unreadable).
    Workspaces(Option<String>),
}

/// How long a message stays in the headline and the status.
const NOTICE: Duration = Duration::from_secs(6);

pub fn load_prefs() -> Prefs {
    let v = memory::ui_prefs();
    let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0).min(2) as u8;
    Prefs { japanese: b("japanese", windows_is_japanese()), preview_bg: n("previewBg"), theme: n("theme"), hide_left: b("hideLeft", false),
        hide_status: b("hideStatus", false), hide_right: b("hideRight", false), left_tab: n("leftTab").min(1), right_tab: n("rightTab"), prop_tab: n("propTab").min(1), bottom_tab: n("bottomTab").min(2), seat_map_shown: false, clip_tab: n("clipDetailTab"), tab_order: v.get("tabOrder").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        footage_icons: b("footageIcons", false), layer_thumbs: b("layerThumbs", true), layer_thumb_size: v.get("layerThumbSize").and_then(|x| x.as_f64()).map(|x| (x as f32).clamp(LAYER_THUMB_SIZE.0, LAYER_THUMB_SIZE.1)).unwrap_or(LAYER_THUMB_AUTO), icon_size: v.get("footageIconSize").and_then(|x| x.as_f64()).map(|x| (x as f32).clamp(ICON_SIZE.0, ICON_SIZE.1)).unwrap_or(ICON_SIZE_AUTO),
        clip_height: v.get("clipPreviewH").and_then(|x| x.as_f64()).map(|x| (x as f32).clamp(CLIP_H.0, CLIP_H.1)).unwrap_or(CLIP_H_AUTO),
        preview_grid: b("previewGrid", false), grid_percent: v.get("previewGridPercent").and_then(|x| x.as_f64()).map(|x| (x as f32).clamp(1.0, 50.0)).unwrap_or(10.0),
        snap_grid: b("snapToGrid", true), snap_objects: b("snapToObjects", true),
        guide_centre: b("guideCentre", false), guide_thirds: b("guideThirds", false), guide_safe: b("guideSafe", false),
        rulers: b("rulers", false), unit: v.get("previewUnit").and_then(|x| x.as_u64()).unwrap_or(0).min(1) as u8,
        guides: v.get("guides").and_then(|g| g.as_object()).map(|m| m.iter().map(|(k, g)| (k.clone(), crate::guides::Guides::from_json(g))).filter(|(_, g)| !g.is_empty()).collect()).unwrap_or_default(),
        seat_list: b("seatList", false), seat_tab: n("seatTab").min(1), debug_wrap: b("debugWrap", true),
        seat_cols: crate::cols::read(&v["seatCols"]),
        duration_col: ["durationW", "layerDurationW", "clipDurationW"].iter().find_map(|k| v[*k].as_f64()).unwrap_or(0.0).clamp(0.0, 600.0) as f32,
        peer_cols: crate::cols::read(&v["macsCols"]),
        rest_after: v.get("restAfter").and_then(|x| x.as_u64()).filter(|s| *s == 0 || *s == 60).unwrap_or(10) as u16,
        skips: v.get("skips").and_then(|x| x.as_u64()).unwrap_or(0) as u8,
        sync: b("sync", false), exhibit_master: b("exhibitMaster", false), hide_control: b("hideControl", false),
        show_selection: b("showSelection", true),
        folded: v.get("folded").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default(),
        left_width: v.get("leftWidth").and_then(|x| x.as_u64()).unwrap_or(250).clamp(200, 520) as u16,
        layout: v.get("layout").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        workspaces: v.get("workspaces").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        status_height: v.get("statusHeight").and_then(|x| x.as_u64()).unwrap_or(170).clamp(70, 2000) as u16,
        info_hidden: b("infoHidden", false), info_on_full: b("infoOnFull", false),
        learned: v.get("learned").and_then(|x| x.as_u64()).unwrap_or(0) as u16 }
}

pub fn save_prefs(p: &Prefs) {
    memory::save_ui_prefs(serde_json::json!({ "japanese": p.japanese, "previewBg": p.preview_bg, "theme": p.theme, "hideLeft": p.hide_left,
        "hideStatus": p.hide_status, "hideRight": p.hide_right, "leftTab": p.left_tab, "rightTab": p.right_tab, "propTab": p.prop_tab, "bottomTab": p.bottom_tab, "clipDetailTab": p.clip_tab, "tabOrder": p.tab_order, "clipPreviewH": p.clip_height, "footageIcons": p.footage_icons, "layerThumbs": p.layer_thumbs, "layerThumbSize": p.layer_thumb_size, "footageIconSize": p.icon_size, "previewGrid": p.preview_grid, "previewGridPercent": p.grid_percent, "snapToGrid": p.snap_grid, "snapToObjects": p.snap_objects, "guideCentre": p.guide_centre, "guideThirds": p.guide_thirds, "guideSafe": p.guide_safe, "rulers": p.rulers, "previewUnit": p.unit,
        "guides": p.guides.iter().map(|(k, g)| (k.clone(), g.to_json())).collect::<serde_json::Map<String, serde_json::Value>>(), "seatList": p.seat_list, "seatTab": p.seat_tab, "seatCols": p.seat_cols.to_vec(), "durationW": p.duration_col, "macsCols": p.peer_cols.to_vec(), "debugWrap": p.debug_wrap, "restAfter": p.rest_after, "skips": p.skips, "exhibitMaster": p.exhibit_master, "sync": p.sync, "hideControl": p.hide_control, "showSelection": p.show_selection, "learned": p.learned,
        "infoHidden": p.info_hidden, "infoOnFull": p.info_on_full, "folded": p.folded, "leftWidth": p.left_width, "statusHeight": p.status_height, "layout": p.layout, "workspaces": p.workspaces }));
}

/// As Lang.swift: with nothing saved, follow the system's language.
fn windows_is_japanese() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn GetUserDefaultUILanguage() -> u16; }
        // primary language id 0x11 = Japanese
        unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x11 }
    }
    #[cfg(not(windows))]
    { false }
}

impl App {
    pub fn tr(&self, ja: &str, en: &str) -> String { if self.prefs.japanese { ja.into() } else { en.into() } }

    /// The shown seat's sounds for the Audio tab and the Layers' speakers.
    fn sound_views(&self) -> Vec<crate::panels::SoundView> {
        let seat = self.other.as_ref().map(|o| o.seat_name.as_str()).unwrap_or(self.seat_name.as_str());
        crate::edit::seat_sounds(&self.doc, seat).into_iter().map(|r| crate::panels::SoundView {
            name: self.clip_views.iter().find(|(c, _)| c == &r.clip).map(|(_, v)| v.name.clone()).unwrap_or(r.clip.clone()),
            on: !r.muted, volume: r.volume, device: r.device, volume_r: r.volume_r, device_r: r.device_r, clip: r.clip }).collect()
    }

    pub fn notify(&mut self, text: String) {
        self.notice = Some((text, Instant::now() + NOTICE));
    }

    fn notice_now(&self) -> Option<&str> {
        self.notice.as_ref().filter(|(_, until)| Instant::now() < *until).map(|(t, _)| t.as_str())
    }

    /// The loop length in use: the master's common loop, else this seat's longest movie.
    pub fn duration(&self) -> f64 {
        self.shown.as_ref().and_then(|(s, _)| s.cycle).filter(|c| *c > 0.0).unwrap_or_else(|| self.longest())
    }

    /// Where in the loop the picture is now.
    pub fn position(&self, now: f64) -> f64 {
        let Some((s, off)) = &self.shown else { return 0.0 };
        let tl = s.timeline(now, *off).max(0.0);
        let d = self.duration();
        if d > 0.0 { tl % d } else { tl }
    }

    fn peers(&self, now: f64) -> Vec<crate::master::Peer> {
        // As a follower: the master's list of every machine, when it gives one (devices.rs).
        self.master.as_ref().map(|m| m.peers(now)).unwrap_or_else(|| self.listed_peers(now))
    }

    fn master_label(&self) -> String {
        self.f.master_name.clone().or(self.master_ip.map(|i| i.to_string())).unwrap_or_default().chars().take(16).collect()
    }

    fn role_headline(&self, now: f64, peers: usize) -> (String, u8) {
        let playing = self.shown.as_ref().map(|(s, _)| s.playing).unwrap_or(false);
        if self.args.local { return (self.tr("確認用の再生（マスターなし）", "Local test (no master)"), 0); }
        if self.master.is_some() {
            let n = if peers == 0 { self.tr("フォロワーはまだ見えない", "no followers yet") }
                else if self.prefs.japanese { format!("フォロワー {peers} 台") } else { format!("{peers} follower(s)") };
            return if playing { (format!("{} ・ {n}", self.tr("再生中 ・ この PC がマスター", "Playing ・ this PC is master")), 1) }
                else { (format!("{} ・ {n}", self.tr("停止中 ・ この PC がマスター（space で再生）", "Stopped ・ this PC is master (space to play)")), 0) };
        }
        let who = self.master_label();
        let syncing = || if self.prefs.japanese { format!("マスター（{who}）と時計を合わせている…") } else { format!("Syncing clock with the master ({who})…") };
        let alive = self.f.master_alive(now);
        if self.shown.is_none() {
            return if alive { (syncing(), 2) }
                else { (self.tr("マスター待ち ・ マスターの機器を開くと、そろって始まる", "Waiting for the master ・ open SyncPlayer on the master"), 2) };
        }
        if !alive {
            return (if playing { self.tr("再生中 ・ マスターが見えない（この PC だけで続けている）", "Playing ・ master not seen (continuing alone)") }
                else { self.tr("停止中 ・ マスターが見えない", "Stopped ・ master not seen") }, 2);
        }
        if !self.f.adopted { return (syncing(), 2); }
        let err = self.tick_err.abs() * 1000.0;
        if !playing {
            return (if self.prefs.japanese { format!("停止中 ・ マスター（{who}）が止めている") } else { format!("Stopped ・ stopped by the master ({who})") }, 0);
        }
        (if self.prefs.japanese { format!("再生中 ・ マスター（{who}）に合わせている ・ ずれ {err:.1} ms") }
            else { format!("Playing ・ following the master ({who}) ・ error {err:.1} ms") }, 1)
    }

    fn headline(&self, now: f64, peers: usize) -> (String, u8) {
        let (mut line, mut tone) = self.role_headline(now, peers);
        let playing = self.shown.as_ref().map(|(s, _)| s.playing).unwrap_or(false);
        // The first thing to look at follows the state word (a narrow window cuts the end).
        let problem = if !self.missing.is_empty() { Some(self.tr("開けないものがある（下の Status）", "Something can't be opened (see Status)")) }
            else if playing && self.tick_err.abs() > 0.02 { Some(format!("{} {:.0} ms", self.tr("ずれが大きい", "Large error"), self.tick_err.abs() * 1000.0)) }
            else { None };
        for extra in [problem.map(|p| format!("⚠ {p}")), self.notice_now().map(String::from)].into_iter().flatten().rev() {
            let at = line.find(" ・ ").unwrap_or(line.len());
            line.insert_str(at, &format!(" ・ {extra}"));
            tone = 2;
        }
        if self.master.is_none() && self.master_has_other_movies() {
            line += &self.tr(" ・ 映像の名前がマスターとちがう（機器ごとに別の映像なら問題ない）", " ・ clip names differ from the master (fine if each machine plays its own clips)");
        }
        (line, tone)
    }

    pub(crate) fn status_lines(&self, now: f64, peers: &[crate::master::Peer]) -> Vec<StatusLine> {
        let mut out = vec![];
        let mut add = |text: String, level: u8, fix: Option<String>| out.push(StatusLine { text, level, fix });
        let is_master = self.master.is_some();
        if let Some(n) = self.notice_now() { add(n.to_string(), 2, None); }
        if self.exhibit_taken_over && self.prefs.exhibit_master && !is_master {
            add(self.tr("ほかの機器がマスター（展示のマスターは 1 台だけ）", "Another machine is master (only one exhibition master)"), 3,
                Some(self.tr("ほかの機器の「展示のマスター」を切る", "Turn off Exhibition Master on the other machine")));
        }
        add(format!("{} {}  {}", if is_master { "MASTER" } else { "follower" }, self.args.name, self.file_label), 0, None);
        let err = self.tick_err * 1000.0;
        add(format!("pos {:.3} s  error {err:+.1} ms  jumps {}  loops {}", self.position(now), self.resyncs(), self.loops),
            if err.abs() > 40.0 { 3 } else if err.abs() > 8.0 { 2 } else { 0 }, None);
        for m in &self.missing {
            add(m.clone(), 3, Some(self.tr("ファイルの場所を確かめる。映像はショーと同じフォルダか movies フォルダに置く", "Check where the file is: next to the show or in its movies folder")));
        }
        match self.shown.as_ref().map(|(s, _)| s.cycle.filter(|c| *c > 0.0)) {
            Some(Some(c)) => add(if self.prefs.japanese { format!("ループ {c:.3} s（全員いっしょ、短い映像は最後のコマで待つ）") }
                else { format!("Loop {c:.3} s (all together; shorter clips hold their last frame)") }, 0, None),
            Some(None) => add(self.tr("ループ: 映像ごとの尺", "Loop: each clip's own length"), 0, None),
            None => {}
        }
        if let Some(m) = &self.master {
            add(if m.schedule.playing { self.tr("再生中 — space で停止", "Playing — space to stop") } else { self.tr("停止中 — space で再生", "Stopped — space to play") },
                if m.schedule.playing { 1 } else { 0 }, None);
            for p in peers {
                add(format!("follower {}{}  {}  {}", p.name, p.seat.as_ref().map(|s| format!(" [{s}]")).unwrap_or_default(),
                    p.err.map(|e| format!("error {e:+.1} ms")).unwrap_or("error -".into()), p.ver), 0, None);
            }
        } else if !self.args.local {
            if let Some(ip) = self.master_ip {
                let ready = self.f.adopted && self.f.clock.ready();
                let rtt = self.f.clock.rtt * 1000.0;
                add(format!("master {} ({ip})  clock {}  offset {:+.3} ms  rtt {rtt:.3} ms", self.master_label(), if ready { "ok" } else { "learning" },
                    self.f.offset().unwrap_or(0.0) * 1000.0), if !ready || rtt > 20.0 { 2 } else { 1 },
                    (ready && rtt > 20.0).then(|| self.tr("ネットワークが遅い（rtt 20 ms 超）。有線 LAN か、同じルーターにつなぐ", "Slow network (rtt over 20 ms). Use wired LAN or the same router")));
            }
            if self.shown.is_none() {
                add(self.tr("マスター待ち", "Waiting for the master"), 2, Some(self.tr("マスターで SyncPlayer が開いているか、同じネットワークか確かめる。届かないときはマスターを --to この PC のアドレス で起動する",
                    "Check that SyncPlayer is open on the master and on the same network, or start the master with --to this PC's address")));
            }
        }
        for (id, sound) in self.voices.iter().filter(|_| self.sound_on) {
            // a movie's right channel on its own output says so (Mac #484)
            let (clip, side) = match id.strip_suffix(crate::RIGHT_VOICE) { Some(c) => (c, " (R)"), None => (id.as_str(), "") };
            let name = self.clip_views.iter().find(|(c, _)| c == clip).map(|(_, v)| v.name.clone()).unwrap_or(clip.to_string()) + side;
            if let Some(p) = &sound.problem {
                add(format!("{name}: {}", self.problem_words(p)), 3, None);
            } else if let Some(m) = sound.meter() {
                let words = if self.prefs.japanese { format!("音 {name}  ずれ {:+.1} ms  出力の遅れ {:.0} ms（合わせ済み）  飛び {}", m.error_ms, m.delay_ms, m.jumps) }
                    else { format!("sound {name}  error {:+.1} ms  output delay {:.0} ms (allowed for)  jumps {}", m.error_ms, m.delay_ms, m.jumps) };
                add(words, if m.error_ms.abs() > 40.0 { 3 } else if m.error_ms.abs() > 10.0 { 2 } else { 1 }, None);
            } else if sound.reading() {
                add(format!("{name}: {}", self.tr("音を読んでいます", "reading the sound")), 0, None);
            }
        }
        for c in &self.clips {
            let name = self.clip_views.iter().find(|(id, _)| id == &c.id).map(|(_, v)| v.name.clone()).unwrap_or(c.id.clone());
            add(format!("{name}: {:.1} s  error {:+.2} ms  jumps {}  {}x{}", c.media.len, c.last_err * 1000.0, c.resyncs, c.w, c.h),
                if c.last_err.abs() > 0.040 { 3 } else if c.last_err.abs() > 0.004 { 2 } else { 1 }, None);
        }
        out
    }

    pub fn view(&self) -> View {
        let now = self.host();
        let peers = self.peers(now);
        let (headline, tone) = self.headline(now, peers.len());
        let mut outputs = self.shown_outputs().to_vec();
        crate::folders::decorate_outputs(&self.doc, &mut outputs);
        let mut clips: Vec<crate::panels::ClipView> = self.clip_views.iter().map(|(_, v)| v.clone()).collect();
        let footage_folders = crate::folders::decorate_clips(&self.doc, &mut clips);
        View {
            seats: self.seats.clone(), seat_index: self.seats.iter().position(|s| s == &self.seat_name).unwrap_or(0),
            headline, tone, is_master: self.master.is_some(), can_switch_role: !self.args.local && self.sync, sync_live: self.sync,
            others_seen: if peers.is_empty() && self.master.is_none() && self.f.master_alive(now) { 1 } else { peers.len() },
            seat_color: self.doc["seats"].as_array().and_then(|a| a.iter().find(|s| s["name"] == self.seat_name.as_str())).and_then(crate::theme::seat_label),
            playing: self.shown.as_ref().map(|(s, _)| s.playing).unwrap_or(false),
            position: self.position(now), duration: self.duration(), loop_together: self.loop_together,
            loop_clip: self.loop_clip.clone(), loop_auto: self.loop_clip.is_none() && self.loop_fixed == 0.0, preview: None, resting: false,
            outputs, clips, footage_folders,
            status: self.status_lines(now, &peers), busy: self.picking.is_some(), serial: self.serial, still: None, thumbs: Default::default(), cut_still: None, clip_live: None, replace_still: None, editing: self.preview_drawing(), boxes: self.layer_boxes(), guides: self.guides.clone(), cut_overlay: self.cut_overlay(), cut_path_on: self.cut_path_on,
            audio_on: self.sound_on, sounds: self.sound_views(),
            pc_name: self.args.name.clone(), version: crate::VERSION.into(), opens_at_login: self.opens_at_login, recent: crate::recent::menu(&self.path, crate::store::backups_folder().as_deref()), show_info: self.info_shown_now(),
            map: (self.prefs.seat_map_shown || (self.prefs.bottom_tab == 1 && !self.prefs.hide_status)).then(|| self.map_view()),
            peers: crate::seatmap::peer_rows(&peers, &self.seat_name, self.seats.len() > 1, crate::VERSION, self.prefs.japanese),
            seat_rows: crate::seats::rows(&self.doc, &peers.iter().filter_map(|p| Some((p.name.clone(), p.seat.clone()?))).collect::<Vec<_>>(), self.prefs.japanese),
            choose_seat: self.choose_seat,
            view_seat: self.other.as_ref().map(|o| (o.seat_id.clone(), o.seat_name.clone())),
            show_ident: self.show_ident, show_labels: self.show_labels, chosen_box: self.chosen_box().0, grid: self.chosen_box().1,
            crop_on: self.crop_key, crop_frame: self.crop_frame(), pivot: self.pivot_point(),
            screen_px: self.chosen_screen().and_then(|s| self.displays.get(s.display).or_else(|| self.displays.first())).map(|d| d.w as f32).unwrap_or(1920.0), hand: self.hand,
            labels: if self.show_labels { self.chosen_screen().map(|s| self.layer_labels(&s.id, self.view_aspect())).unwrap_or_default() } else { vec![] },
            checks: self.checks.clone(),
            show_name: self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            screen: self.screen_index(),
            displays: self.displays.iter().enumerate().map(|(i, d)| crate::screens::label(i, Some(d), self.prefs.japanese)).collect(),
        }
    }

    /// Keeps the loop as long as the followed clip (AppModel.swift followLoopClip, :1312): the
    /// master's loop is the one used, and the file keeps that length too.
    pub fn follow_loop_clip(&mut self) {
        if self.master.is_none() { return; }
        let Some(id) = &self.loop_clip else { return };
        let len = self.clip_length(id);
        if len <= 0.0 { return; }
        let want = len.max(0.5);
        if (self.loop_fixed - want).abs() > 0.0005 {
            self.loop_fixed = want;
            let mut d = self.doc.clone();
            d["loopLength"] = serde_json::json!(want);
            self.set_quietly(d);
        }
    }


    pub fn apply(&mut self, a: Action) {
        let now = self.host();
        let longest = self.longest();
        // A jump to the very end would wrap to the start.
        let last = (self.duration() - 0.001).max(0.0);
        match a {
            // No-Sync has no roles: this PC plays alone (Mac #344); the role changes only in Sync.
            Action::SetMaster(_) if !self.sync => { let t = self.tr("No-Sync なので、マスター・フォロワーは切り替えられません（Sync ▸ Sync 設定… で Sync にする）", "No-Sync, so the role can't change (switch to Sync in Sync ▸ Sync Settings…)"); self.notify(t); }
            Action::SetMaster(true) => if let Err(e) = self.become_master() { self.notify(e); },
            Action::SetMaster(false) => self.step_down(now),
            Action::TogglePlay => if let Some(m) = &mut self.master { m.toggle(now); },
            Action::Home => if let Some(m) = &mut self.master { m.jump_to(0.0, longest, now); },
            Action::JumpBy(d) => if let Some(m) = &mut self.master { m.jump_by(d, longest, now); },
            Action::JumpTo(t) => if let Some(m) = &mut self.master {
                let end = m.schedule.cycle.filter(|c| *c > 0.0).unwrap_or(longest);
                m.jump_to(if t >= end - 0.001 && t <= end + 0.001 { last } else { t }, longest, now);
                if end > 0.0 && t > end + 0.001 {
                    let words = if self.prefs.japanese { format!("尺（{}）を超えたので、ループの中の位置へ折り返しました", time_string(end)) }
                        else { format!("Past the length ({}), so wrapped into the loop", time_string(end)) };
                    self.notify(words);
                }
            },
            Action::SetLoop(x) => {
                // A typed or dragged length no longer follows a clip.
                self.change(Change::Loop { together: true, length: x, clip: None });
                let what = if x <= 0.0 { self.tr("ループの長さ: いちばん長い映像に合わせる", "Loop length: the longest clip") }
                    else { format!("{}: {}", self.tr("ループの長さ", "Loop length"), time_string(x.max(0.5))) };
                self.notify(what);
            }
            Action::SetLoopTogether(v) => {
                // Off: each clip loops by its own length, so there is nothing to follow.
                let clip = if v { self.loop_clip.clone() } else { None };
                self.change(Change::Loop { together: v, length: self.loop_fixed, clip });
            }
            Action::ToggleLoopToClip(id) => {
                // off keeps the length as a typed one (AppModel.swift toggleLoopToClip)
                if self.loop_clip.as_ref() == Some(&id) {
                    self.change(Change::Loop { together: self.loop_together, length: self.loop_fixed, clip: None });
                    let t = self.tr("ループの長さ: この映像に合わせるのをやめた（今の長さのまま）", "Loop length: no longer follows this clip (length kept)");
                    self.notify(t);
                } else { self.apply(Action::LoopToClip(Some(id))); }
            }
            Action::LoopToClip(id) => {
                // AppModel.swift loopToClip (:1296)
                let length = id.as_ref().map(|i| self.clip_length(i)).unwrap_or(0.0);
                let name = id.as_ref().and_then(|id| self.clip_views.iter().find(|(i, _)| i == id)).map(|(_, c)| c.name.clone());
                self.change(Change::Loop { together: true, length, clip: id });
                let t = match name {
                    Some(n) => format!("{}「{n}」", self.tr("ループの長さを合わせる映像: ", "Loop length follows ")),
                    None => self.tr("ループの長さ: いちばん長い映像に合わせる", "Loop length: the longest clip"),
                };
                self.notify(t);
            }

            Action::SwitchSeat(name) => self.go_to_seat(name),
            Action::ViewSeat(id) => self.view_seat(id),
            Action::OpenShow => self.open_in_background(None, None),
            Action::OpenRecent(p) => self.open_in_background(Some(p), None),
            Action::OpenBackup(p) => {
                // a copy, so saving never changes the backup (Mac #309)
                let copies = crate::storage::base().join("backup copies");
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
                match crate::recent::copy_backup(&p, &copies, now) {
                    Ok(copy) => {
                        let t = self.tr("バックアップをコピーとして開きます（残すときは「ショーとして保存」で）", "Opening a backup as a copy (use Save Show As to keep it)");
                        self.notify(t);
                        self.open_in_background(Some(copy), None);
                    }
                    Err(e) => { let t = format!("{}: {e}", self.tr("開けませんでした", "Could not open")); self.notify(t); }
                }
            }
            Action::SetAudio(on) => self.set_audio(on),
            Action::SelectScreen(id) => self.select_screen(id),
            Action::SetFull(on) => self.set_full(on),
            Action::SetAllFull(on) => self.set_all_full(on),
            Action::ScreenFull(id, on) => self.set_full_of(id, on),
            Action::HideScreens(ids, hidden) => self.hide_screens(ids, hidden),
            Action::SeatMap => self.want_seat_map = true,
            Action::Collect => self.want_collect = true,
            Action::ClearShow => self.clear_show(),
            Action::NewShow => self.new_show(),
            Action::Settings => self.want_settings = true,
            Action::DontAsk(kind) => { kind.set_asked(&mut self.prefs, false); save_prefs(&self.prefs); }
            Action::QuitNow => self.quit = true,
            Action::SetExhibitMaster(on) => { self.set_exhibit_master(on); self.exhibit_taken_over = false; }
            Action::SetOpenAtLogin(on) => self.set_login(on),
            // Both take effect at once (apply_sync), as on the Mac: no reopening (Akira 2026-12-06).
            Action::SetSync(on) => {
                self.prefs.sync = on; save_prefs(&self.prefs);
                // the choice made here replaces --sync / --master / --follower given at launch
                (self.args.sync, self.args.master, self.args.follower) = (Some(on), false, false);
                let t = if on && !crate::passphrase::exists() && self.args.passphrase.is_none() {
                    Some(self.tr("Sync を選びました。合言葉を入れると、すぐ Sync になります", "Sync chosen. Enter a passphrase and it switches to Sync at once"))
                } else { self.apply_sync() };
                if let Some(t) = t { self.notify(t); }
            }
            Action::SavePassphrase(pass) => {
                if crate::passphrase::save(&pass) {
                    // the saved one now replaces --passphrase given at launch
                    self.args.passphrase = None;
                    let t = self.apply_sync().unwrap_or_else(|| self.tr("合言葉を保存しました", "Passphrase saved"));
                    self.notify(t);
                } else { let t = self.tr("合言葉を保存できませんでした", "Could not save the passphrase"); self.notify(t); }
            }
            Action::SetHideControl(on) => { self.prefs.hide_control = on; save_prefs(&self.prefs); }
            // View ▸ Workspace ▸ Export / Import (Mac WorkspaceDialogs): a JSON file another PC or a Mac can read
            Action::ExportWorkspaces(json) => {
                let (title, done) = (self.tr("ワークスペースを書き出す", "Export Workspaces").to_string(), self.tr("ワークスペースを書き出しました", "Exported the workspaces").to_string());
                self.pick(move || match rfd::FileDialog::new().set_title(title).add_filter("JSON", &["json"]).set_file_name("SyncPlayer-workspaces.json").save_file() {
                    Some(to) => match std::fs::write(&to, json) { Ok(()) => Picked::Told(done), Err(e) => Picked::Failed(e.to_string()) },
                    None => Picked::Told(String::new()),
                });
            }
            Action::ImportWorkspaces => {
                let title = self.tr("ワークスペースを読み込む", "Import Workspaces").to_string();
                self.pick(move || Picked::Workspaces(rfd::FileDialog::new().set_title(title).add_filter("JSON", &["json"]).pick_file().map(|f| {
                    let small = std::fs::metadata(&f).map(|m| m.len() < 1_000_000).unwrap_or(false);
                    if small { std::fs::read_to_string(&f).unwrap_or_default() } else { String::new() }
                })));
            }
            Action::Check => self.run_check(),
            Action::ClearCheck => self.checks = None,
            Action::OpenPractice => self.open_practice(),
            Action::OpenUrl(url) => crate::guide::open_url(url),
            Action::Notify(text) => self.notify(text),
            Action::SawReboot(on) => {
                let bit = crate::guide::Done::Rebooted.bit();
                if on { self.prefs.learned |= bit } else { self.prefs.learned &= !bit }
                save_prefs(&self.prefs);
            }
            Action::ForgetDone => { self.prefs.learned = 0; save_prefs(&self.prefs); }
            Action::ChoseSeat(name) => {
                self.choose_seat = false;
                if let Some(name) = name { self.go_to_seat(name); }
            }
            Action::Reveal(clip) => self.reveal(&clip),
            Action::PreviewSound(s) => self.preview_sound(s, now),
            Action::LayerFromFile(layer) => self.layer_file_dialog(layer),
            Action::ShowLabels(on) => { self.show_labels = on; self.redraw_all(); }
            Action::ToggleGrid => self.toggle_grid(),
            Action::PickLayer(x, y) => self.pick_layer((x, y)),
            Action::ShowIdent(on) => { self.show_ident = on; self.redraw_all(); }
            Action::ShowInfo(on) => self.set_info(on),
            Action::Sound { clip, on, volume, device } => {
                // the shown seat's (this PC's own, or another seat looked at)
                let seat = self.other.as_ref().map(|o| o.seat_name.clone()).unwrap_or(self.seat_name.clone());
                let mine = self.other.is_none();
                self.change(Change::Sound { seat, clip, on, volume, device });
                // a movie switched on is heard only with this PC's sound on: that is switched on too (Mac #402)
                if mine && on == Some(true) && !self.sound_on { self.sound_on = true; self.next_status = 0.0; }
            }
            Action::SoundSides { clip, volume_r, device_r } => {
                let seat = self.other.as_ref().map(|o| o.seat_name.clone()).unwrap_or(self.seat_name.clone());
                self.change(Change::SoundSides { seat, clip, volume_r, device_r });
            }
            Action::ClearCounts => { for c in &mut self.clips { c.resyncs = 0; } self.loops = 0; }
            Action::Notice(t) => self.notify(t),
            Action::SaveAs => self.save_as_dialog(),
            Action::Undo(redo) => self.undo(redo),
            Action::KeyList => self.want_keys = true,
            Action::Quit => self.want_quit = true,
            Action::CopyLayers(true) => self.paste(),
            Action::CopyLayers(false) => if let Some(c) = &mut self.control { c.copy_layers(false) },
            Action::SelectAll => if let Some(c) = &mut self.control { c.select_all() },
            Action::ListKey(k) => if let Some(c) = &mut self.control { c.list_key(k); },
            Action::ChooseDataFolder => {
                let title = self.tr("自動のバックアップ・受け取ったショーと映像・練習用の素材・新規ショーを置くフォルダ（いまの中身は写し、元は消しません）",
                    "Folder for backups, received shows and movies, practice files and new shows (the current ones are copied; nothing is deleted)");
                let now = crate::storage::base();
                self.pick(move || Picked::DataFolder(rfd::FileDialog::new().set_title(title).set_directory(now).pick_folder()));
            }
            Action::RevealDataFolder => {
                let base = crate::storage::base();
                let _ = std::fs::create_dir_all(&base);
                let _ = std::process::Command::new("explorer").arg(&base).spawn();
            }
            Action::StandardDataFolder => self.set_data_folder(None),
            Action::EditMode(m) => self.set_edit_mode(m),
            Action::ChoosePoint(k) => self.choose_point(k),
            Action::MeshOp(op) => self.mesh_op(op),
            Action::PressLayer(x, y, reach, scale) => self.press_layer((x, y), reach, scale),
            Action::CopyForDrag => self.copy_for_drag(),
            Action::CropPress(k) => self.crop_press(k),
            Action::CropDrag(x, y, shift, alt) => self.crop_drag((x, y), shift, alt),
            Action::PivotDrag(x, y) => self.pivot_drag((x, y)),
            Action::PivotReset => self.pivot_reset(),
            Action::ToggleCrop => { self.crop_key = !self.crop_key; self.crop_hold = None; self.dirty = true; }
            Action::PlaceLayer(a) => self.place_layer(a),
            Action::FlipLayer(h) => self.flip_layer(h),
            Action::DragLayer(x, y, shift, ctrl) => self.drag_layer((x, y), shift, ctrl),
            Action::PressFrame(k, grab, x, y, tol) => self.press_frame(k, grab, (x, y), tol),
            Action::Spread(ids, kind) => self.spread(ids, kind),
            Action::ReleaseLayer => { self.gesture = None; self.group = None; self.guides = (vec![], vec![]); }
            Action::PressGroup(ids, grab, x, y) => self.press_group(ids, grab, (x, y)),
            Action::CutPathMode => self.toggle_cut_paths(),
            Action::CutGrab(target, shift) => self.cut_grab(target, shift),
            Action::CutDragTo(x, y) => self.cut_drag_to((x, y)),
            Action::CutRelease => self.cut_drag = None,
            Action::CutDelete => self.cut_delete(),
            Action::ToggleHand => self.toggle_hand(),
            Action::SelectTool => self.select_tool(),
            Action::MovePoint(k, d) => { self.handle = k; self.move_point(k, d); }
            Action::ChooseMask(layer) => self.mask_dialog(layer),
            // The Screen window draws the chosen layer's points: another choice moves them.
            Action::Chosen => { self.handle = 0; self.dirty = true; }
            Action::Edit(c) => {
                let told = match &c {
                    Change::RemoveSeat { .. } => Some(self.tr("Seat を消しました（Ctrl+Z で戻せる）", "Seat deleted (Ctrl+Z brings it back)")),
                    Change::RemoveScreen { .. } | Change::RemoveScreens { .. } => Some(self.tr("Screen を消しました（Ctrl+Z で戻せる）", "Screen deleted (Ctrl+Z brings it back)")),
                    Change::RemoveLayer { .. } => Some(self.tr("レイヤーを消しました（Ctrl+Z で戻せる）", "Layer deleted (Ctrl+Z brings it back)")),
                    Change::RemoveLayers { .. } => Some(self.tr("レイヤーを消しました（Ctrl+Z で戻せる）", "Layers deleted (Ctrl+Z brings them back)")),
                    Change::RemoveClips { .. } |
                    Change::RemoveClip { .. } => Some(self.tr("映像を外しました（Ctrl+Z で戻せる）。ファイルは消していません", "Clip removed (Ctrl+Z brings it back). The movie file is kept")),
                    _ => None,
                };
                let before = self.doc.clone();
                let moved = match &c {
                    Change::MoveScreen { screen, seat } => {
                        let seats = || before["seats"].as_array().into_iter().flatten();
                        let name = seats().flat_map(|s| s["outputs"].as_array().into_iter().flatten()).find(|o| o["id"] == screen.as_str()).and_then(|o| o["name"].as_str()).unwrap_or("Screen");
                        let to = seats().find(|s| s["id"] == seat.as_str()).and_then(|s| s["name"].as_str()).unwrap_or("?");
                        Some(if self.prefs.japanese { format!("Screen「{name}」を Seat「{to}」へ移しました（Ctrl+Z で戻せます）") }
                            else { format!("Moved screen “{name}” to seat “{to}” (Ctrl+Z brings it back)") })
                    }
                    _ => None,
                };
                // Hiding a layer keeps the choice: the eye column never changes it (Mac #176, Akira 2026-12-05).
                self.change(c);
                if let Some(t) = told { if self.doc != before { self.notify(t); } }
                if let Some(t) = moved { if self.doc != before { self.notify(t); } }
            }
            Action::AddClips => self.movies_dialog(None),
            Action::AddSamples => self.add_samples(),
            Action::ReplaceClip(id) => self.movies_dialog(Some(id)),
        }
        self.next_status = 0.0;
    }

    /// A file dialog on its own thread, so the picture and the master's beacons go on while it is up.
    pub fn pick(&mut self, job: impl FnOnce() -> Picked + Send + 'static) {
        if self.picking.is_some() { return; }
        let (tx, rx) = std::sync::mpsc::channel();
        self.picking = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(job()); });
    }

    fn dialog(&self, title: String) -> impl FnOnce() -> rfd::FileDialog + Send + 'static {
        let folder = self.path.parent().map(PathBuf::from);
        move || {
            let mut d = rfd::FileDialog::new().set_title(title);
            if let Some(f) = folder { d = d.set_directory(f); }
            d
        }
    }

    /// The open show read again for another seat, on its own thread.
    pub fn read_seat(&mut self, seat: String) {
        self.save_now();
        let (path, w, h) = (self.path.clone(), self.args.w, self.args.h);
        self.pick(move || Picked::Seat(Loaded::read(&path, Some(&seat), w, h)));
    }

    /// `path` None: ask with the file dialog. The movies are read on the same thread.
    pub fn open_in_background(&mut self, path: Option<PathBuf>, seat: Option<String>) {
        self.save_now(); // what was done to the open show is on disk before it is read again
        let (w, h) = (self.args.w, self.args.h);
        let dialog = self.dialog(self.tr("ショーを開く", "Open Show"));
        self.pick(move || {
            let path = path.or_else(|| dialog().add_filter("SyncPlayer show", &["syncshow"]).pick_file());
            Picked::Show(path.map(|p| Loaded::read(&p, seat.as_deref(), w, h)))
        });
    }

    pub fn save_as_dialog(&mut self) {
        let name = self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("show.syncshow".into());
        let dialog = self.dialog(self.tr("ショーとして保存", "Save Show"));
        self.pick(move || Picked::SaveAs(dialog().add_filter("SyncPlayer show", &["syncshow"]).set_file_name(name).save_file()));
    }

    /// `replace`: the clip whose movie is changed; None: add movies (several may be chosen).
    pub fn movies_dialog(&mut self, replace: Option<String>) {
        let title = if replace.is_some() { self.tr("入れ替える映像", "Replace with") } else { self.tr("足す映像を選んでください（複数選べます）", "Choose clips to add (several allowed)") };
        let dialog = self.dialog(title);
        self.pick(move || {
            let d = dialog().add_filter("Movies", &["mov", "mp4", "m4v", "avi", "mkv", "webm"]).add_filter("All files", &["*"]);
            let files = if replace.is_some() { d.pick_file().into_iter().collect() } else { d.pick_files().unwrap_or_default() };
            // read each here, so the player does not wait for it
            for f in &files { let _ = crate::decoder::Media::probe_cached(f); }
            Picked::Movies(files, replace)
        });
    }

    pub fn layer_file_dialog(&mut self, layer: String) {
        let dialog = self.dialog(self.tr("このレイヤーに出す映像を選んでください", "Choose the clip for this layer"));
        self.pick(move || {
            let file = dialog().add_filter("Movies", &["mov", "mp4", "m4v", "avi", "mkv", "webm"]).add_filter("All files", &["*"]).pick_file();
            if let Some(f) = &file { let _ = crate::decoder::Media::probe_cached(f); }
            Picked::ForLayer(file, layer)
        });
    }

    /// File ▸ Storage Location (Mac setDataFolder): the app's own files are copied to the new folder (nothing
    /// deleted, nothing overwritten) and it is used from now on; None = the standard one.
    pub fn set_data_folder(&mut self, to: Option<PathBuf>) {
        self.save_now();
        let (old, new) = (crate::storage::base(), to.clone().unwrap_or_else(crate::storage::standard));
        if !crate::storage::same(&old, &new) {
            if crate::storage::nested(&old, &new) {
                let t = self.tr("いまの保存場所の中や外側のフォルダは選べません", "Can't use a folder inside or around the current storage location");
                return self.notify(t);
            }
            if let Err(e) = crate::storage::copy_data(&old, &new) {
                let t = format!("{}: {e}", self.tr("保存場所を変えられませんでした", "Couldn't change the storage location"));
                return self.notify(t);
            }
        }
        let custom = to.filter(|t| !crate::storage::same(t, &crate::storage::standard()));
        crate::memory::set_data_folder(custom.as_deref());
        let t = format!("{}{}", self.tr("保存場所: ", "Storage location: "), crate::storage::base().display());
        self.notify(t);
    }

    /// The movie's file, selected in Explorer.
    /// The Footage preview's sound (Mac #380): where its player is now, playing or not; None = silent.
    fn preview_sound(&mut self, s: Option<(String, f64, bool)>, now: f64) {
        self.preview = s.and_then(|(clip, at, playing)| {
            let path = crate::show::ShowFile::parse(&self.doc.to_string(), &self.path).ok()?.clip_path(&clip)?;
            Some((path, syncplayer_proto::Schedule { epoch: 1, playing, anchor_host: now, anchor_media: at.max(0.0), cycle: None }))
        });
    }

    fn reveal(&mut self, clip: &str) {
        let found = crate::show::ShowFile::parse(&self.doc.to_string(), &self.path).ok().and_then(|s| s.clip_path(clip));
        match found {
            Some(p) => crate::collect::show_in_explorer(&p),
            None => { let t = self.tr("映像のファイルが見つかりません", "The movie file is not found"); self.notify(t); }
        }
    }

    pub fn mask_dialog(&mut self, layer: String) {
        let dialog = self.dialog(self.tr("マスクの画像（白は見える、黒は隠れる）", "Mask image (white shows, black hides)"));
        self.pick(move || Picked::Mask(dialog().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file(), layer));
    }

    /// Where to put the collected folder or zip.
    pub fn collect_dialog(&mut self) {
        let zip = self.collecting.zip;
        let base = self.path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or("show".into());
        let name = if self.collecting.seat_only { format!("{base}-{}", self.seat_name) } else { base };
        // beside the show itself a folder of the show's name would be taken for its own
        let name = format!("{name}-{}{}", self.tr("まとめ", "collected"), if zip { ".zip" } else { "" });
        let title = if zip { self.tr("zip の名前と置き場所", "Name and place of the zip") }
            else { self.tr("新しいフォルダの名前と置き場所（中に .syncshow・movies・masks を作ります）", "Name and place of a new folder (the .syncshow, movies and masks go inside)") };
        let dialog = self.dialog(title);
        self.pick(move || {
            let d = dialog().set_file_name(name);
            Picked::CollectTo(if zip { d.add_filter("zip", &["zip"]) } else { d }.save_file())
        });
    }

    pub fn locate_dialog(&mut self, item: crate::collect::Item) {
        let title = if self.prefs.japanese { format!("「{}」を探す", item.name()) } else { format!("Locate \"{}\"", item.name()) };
        let dialog = self.dialog(title);
        self.pick(move || {
            let d = dialog();
            let d = if item.mask { d.add_filter("Images", &["png", "jpg", "jpeg"]) } else { d.add_filter("Movies", &["mov", "mp4", "m4v", "avi", "mkv", "webm"]).add_filter("All files", &["*"]) };
            Picked::Located(d.pick_file(), item)
        });
    }

    /// Takes what a finished file dialog gave.
    pub fn poll_picking(&mut self) {
        let Some(rx) = &self.picking else { return };
        use std::sync::mpsc::TryRecvError;
        let got = match rx.try_recv() { Ok(g) => Some(g), Err(TryRecvError::Empty) => return, Err(TryRecvError::Disconnected) => None };
        self.picking = None;
        match got {
            Some(Picked::Show(Some(Ok(l)))) => {
                let name = l.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let text = format!("{}: {name}  seat {}", self.tr("開いた", "Opened"), l.seat_name);
                self.save_now();
                self.take_show(l, true);
                self.notify(text);
            }
            // Another seat of the open show: remembered now that it can be shown.
            Some(Picked::Seat(Ok(l))) => if self.switch.finished() {
                if !self.args.local { crate::memory::remember(&l.path, &l.seat_id, &l.seat_name); }
                let text = format!("seat {}", l.seat_name);
                self.save_now();
                self.take_show(l, false);
                self.notify(text);
            },
            Some(Picked::Seat(Err(e))) => { self.switch.finished(); let t = format!("{}: {e}", self.tr("開けませんでした", "Could not open")); self.notify(t); }
            // A show that can't be read leaves the one that is open as it is.
            Some(Picked::Show(Some(Err(e)))) => { let t = format!("{}: {e}", self.tr("開けませんでした", "Could not open")); self.notify(t); }
            Some(Picked::SaveAs(Some(to))) => self.save_as(to),
            Some(Picked::CollectTo(Some(to))) => self.start_collect(to),
            Some(Picked::DataFolder(Some(to))) => self.set_data_folder(Some(to)),
            Some(Picked::ForLayer(Some(file), layer)) => {
                if crate::decoder::Media::probe_cached(&file).is_ok() {
                    let folder = self.path.parent().map(PathBuf::from).unwrap_or_default();
                    self.change(Change::LayerNewClip { layer, path: crate::edit::path_for_show(&file, &folder) });
                } else { let t = self.tr("映像として開けません", "Not a movie that opens"); self.notify(t); }
            }
            Some(Picked::Located(Some(file), item)) => {
                let folder = self.path.parent().map(PathBuf::from).unwrap_or_default();
                self.change(Change::Relink { mask: item.mask, from: item.path, to: crate::edit::path_for_show(&file, &folder) });
            }
            Some(Picked::Mask(Some(file), layer)) => match crate::gpu::load_mask_cached(&file) {
                Ok(_) => {
                    let folder = self.path.parent().map(PathBuf::from).unwrap_or_default();
                    self.change(Change::Mask { layer, path: Some(crate::edit::path_for_show(&file, &folder)) });
                }
                Err(e) => { let t = format!("{}: {e}", self.tr("読めない画像です", "Not an image that reads")); self.notify(t); }
            },
            Some(Picked::Movies(files, replace)) if !files.is_empty() => self.take_movies(files, replace),
            Some(Picked::Failed(e)) => { let t = format!("{}: {e}", self.tr("できませんでした", "Not done")); self.notify(t); }
            Some(Picked::Told(t)) => if !t.is_empty() { self.notify(t) },
            Some(Picked::Workspaces(Some(text))) => {
                let n = crate::panels::take_workspaces(&mut self.prefs, &text);
                save_prefs(&self.prefs);
                let t = if n == 0 { self.tr("読み込むワークスペースがありませんでした", "There was no workspace to import").to_string() }
                    else if self.prefs.japanese { format!("ワークスペースを {n} 個読み込みました") } else { format!("Imported {n} workspace(s)") };
                self.notify(t);
            }
            _ => {} // the dialog was cancelled
        }
    }
}
