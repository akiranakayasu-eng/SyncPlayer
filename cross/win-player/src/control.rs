//! Between the player and the control window: what to show (a snapshot) and what its buttons do.
//! The words follow the Mac: the headline is AppModel.swift `roleHeadline` (:2438) / `headlineNow`
//! (:2416), the rows are `statusLines` (:2646), the loop settings are TopBar `setLoop`
//! (ControlView.swift:322), opening a show runs off this thread so the picture and the master's
//! beacons go on while the file dialog is up.
use crate::panels::{Action, Prefs, StatusLine, View};
use crate::timefmt::time_string;
use crate::{memory, App, Loaded};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long a message stays in the headline and the status.
const NOTICE: Duration = Duration::from_secs(6);

pub fn load_prefs() -> Prefs {
    let v = memory::ui_prefs();
    let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0).min(2) as u8;
    Prefs { japanese: b("japanese", windows_is_japanese()), theme: n("theme"), hide_left: b("hideLeft", false),
        hide_status: b("hideStatus", false), hide_right: b("hideRight", false), left_tab: n("leftTab").min(1), right_tab: n("rightTab"),
        preview_size: v.get("previewSize").and_then(|x| x.as_f64()).map(|x| (x as f32).clamp(0.3, 1.0)).unwrap_or(0.5) }
}

pub fn save_prefs(p: &Prefs) {
    memory::save_ui_prefs(serde_json::json!({ "japanese": p.japanese, "theme": p.theme, "hideLeft": p.hide_left,
        "hideStatus": p.hide_status, "hideRight": p.hide_right, "leftTab": p.left_tab, "rightTab": p.right_tab, "previewSize": p.preview_size }));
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
    fn tr(&self, ja: &str, en: &str) -> String { if self.prefs.japanese { ja.into() } else { en.into() } }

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
    fn position(&self, now: f64) -> f64 {
        let Some((s, off)) = &self.shown else { return 0.0 };
        let tl = s.timeline(now, *off).max(0.0);
        let d = self.duration();
        if d > 0.0 { tl % d } else { tl }
    }

    fn peers(&self, now: f64) -> Vec<crate::master::Peer> {
        self.master.as_ref().map(|m| m.peers(now)).unwrap_or_default()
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
        if self.master.is_none() && self.f.master_file.as_ref().map(|m| m != &self.file_label).unwrap_or(false) {
            line += &self.tr(" ・ 映像の名前がマスターとちがう（機器ごとに別の映像なら問題ない）", " ・ clip names differ from the master (fine if each machine plays its own clips)");
        }
        (line, tone)
    }

    fn status_lines(&self, now: f64, peers: &[crate::master::Peer]) -> Vec<StatusLine> {
        let mut out = vec![];
        let mut add = |text: String, level: u8, fix: Option<String>| out.push(StatusLine { text, level, fix });
        let is_master = self.master.is_some();
        if let Some(n) = self.notice_now() { add(n.to_string(), 2, None); }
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
        View {
            seats: self.seats.clone(), seat_index: self.seats.iter().position(|s| s == &self.seat_name).unwrap_or(0),
            headline, tone, is_master: self.master.is_some(), can_switch_role: !self.args.local,
            playing: self.shown.as_ref().map(|(s, _)| s.playing).unwrap_or(false),
            position: self.position(now), duration: self.duration(), loop_together: self.loop_together,
            loop_clip: self.loop_clip.clone(), loop_auto: self.loop_clip.is_none() && self.loop_fixed == 0.0, preview: None, resting: false,
            outputs: self.outputs.clone(),
            clips: self.clip_views.iter().map(|(_, v)| v.clone()).collect(),
            status: self.status_lines(now, &peers), busy: self.opening.is_some(), serial: self.serial, still: None,
        }
    }

    /// Keeps the loop as long as the followed clip (AppModel.swift followLoopClip, :1312).
    pub fn follow_loop_clip(&mut self) {
        let Some(id) = &self.loop_clip else { return };
        match self.clip_views.iter().find(|(i, _)| i == id) {
            Some((_, c)) if c.length > 0.0 => self.loop_fixed = c.length.max(0.5),
            Some(_) => {}
            None => self.loop_clip = None,
        }
    }

    pub fn apply(&mut self, a: Action) {
        let now = self.host();
        let longest = self.longest();
        // A jump to the very end would wrap to the start.
        let last = (self.duration() - 0.001).max(0.0);
        match a {
            Action::SetMaster(true) => if let Err(e) = self.become_master() { self.notify(e); },
            Action::SetMaster(false) => self.step_down(now),
            Action::TogglePlay => if let Some(m) = &mut self.master { m.toggle(now); },
            Action::Home => if let Some(m) = &mut self.master { m.jump_to(0.0, longest, now); },
            Action::JumpBy(d) => if let Some(m) = &mut self.master { m.jump_by(d, longest, now); },
            Action::JumpTo(t) => if let Some(m) = &mut self.master {
                let end = m.schedule.cycle.filter(|c| *c > 0.0).unwrap_or(longest);
                m.jump_to(if t >= end - 0.001 && t <= end + 0.001 { last } else { t }, longest, now);
            },
            Action::SetLoop(x) => {
                self.loop_together = true;
                self.loop_clip = None; // a typed or dragged length no longer follows a clip
                self.loop_fixed = if x <= 0.0 { 0.0 } else { x.max(0.5) };
                let what = if x <= 0.0 { self.tr("ループの長さ: いちばん長い映像に合わせる", "Loop length: the longest clip") }
                    else { format!("{}: {}", self.tr("ループの長さ", "Loop length"), time_string(self.loop_fixed)) };
                self.notify(what + &self.tr("（ショーのファイルは書き換えない）", " (the show file is not changed)"));
            }
            Action::SetLoopTogether(v) => {
                self.loop_together = v;
                if !v { self.loop_clip = None; } // each clip's own length: nothing to follow
            }
            Action::LoopToClip(id) => {
                // AppModel.swift loopToClip (:1296)
                self.loop_together = true;
                self.loop_clip = id;
                let name = self.loop_clip.as_ref().and_then(|id| self.clip_views.iter().find(|(i, _)| i == id)).map(|(_, c)| c.name.clone());
                if self.loop_clip.is_none() { self.loop_fixed = 0.0; }
                self.follow_loop_clip();
                let t = match name {
                    Some(n) => format!("{}「{n}」", self.tr("ループの長さを合わせる映像: ", "Loop length follows ")),
                    None => self.tr("ループの長さ: いちばん長い映像に合わせる", "Loop length: the longest clip"),
                };
                self.notify(t);
            }
            Action::SwitchSeat(name) => self.open_in_background(Some(self.path.clone()), Some(name)),
            Action::OpenShow => self.open_in_background(None, None),
            Action::ClearCounts => { for c in &mut self.clips { c.resyncs = 0; } self.loops = 0; }
            Action::Notice(t) => self.notify(t),
        }
        self.next_status = 0.0;
    }

    /// `path` None: ask with the file dialog. The movies are read on the same thread.
    pub fn open_in_background(&mut self, path: Option<PathBuf>, seat: Option<String>) {
        if self.opening.is_some() { return; }
        let (tx, rx) = std::sync::mpsc::channel();
        self.opening = Some(rx);
        let (w, h) = (self.args.w, self.args.h);
        let folder = self.path.parent().map(PathBuf::from);
        let title = self.tr("ショーを開く", "Open Show");
        std::thread::spawn(move || {
            let path = path.or_else(|| {
                let mut d = rfd::FileDialog::new().set_title(title).add_filter("SyncPlayer show", &["syncshow"]);
                if let Some(f) = folder { d = d.set_directory(f); }
                d.pick_file()
            });
            let _ = tx.send(path.map(|p| Loaded::read(&p, seat.as_deref(), w, h)));
        });
    }

    /// Takes a show that finished opening.
    pub fn poll_opening(&mut self) {
        let Some(rx) = &self.opening else { return };
        use std::sync::mpsc::TryRecvError;
        let got = match rx.try_recv() { Ok(g) => g, Err(TryRecvError::Empty) => return, Err(TryRecvError::Disconnected) => None };
        self.opening = None;
        match got {
            Some(Ok(l)) => {
                let name = l.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let text = format!("{}: {name}  seat {}", self.tr("開いた", "Opened"), l.seat_name);
                self.take_show(l);
                self.notify(text);
            }
            // A show that can't be read leaves the one that is open as it is.
            Some(Err(e)) => { let t = format!("{}: {e}", self.tr("開けませんでした", "Could not open")); self.notify(t); }
            None => {} // the dialog was cancelled
        }
    }
}
