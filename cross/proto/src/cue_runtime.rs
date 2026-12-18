//! What a node does with the cue commands that came due (docs/design/cue-runtime.md), and the list of cue layers
//! it keeps. Pure: no clock reads, no movie opened; the app carries out the `Effect`s. Port of the Mac's
//! `CueRuntime.swift` and `CueLayers.swift`, same rules (the Windows player uses it).
//! 期限が来たキュー命令を、ノードがどう動作に直すか（CueRuntime）と、キュー層の一覧（CueLayers）。Mac の Swift と同じ規則。

use crate::cue_msg::Due;
use std::collections::HashMap;

/// A cue layer is named `cue:<Cue ID>`; it is never written to the show and goes when its cue stops.
/// キューの層の名前は `cue:<Cue ID>`。ショーには書かず、止まると消える。
pub fn layer_name(cue: &str) -> String {
    format!("cue:{cue}")
}

/// The live-value target that sets a cue layer's opacity (docs/design/live-values.md).
pub fn opacity_target(cue: &str) -> String {
    format!("cue:{cue}.opacity")
}

#[derive(Debug, Clone, PartialEq)]
pub enum CueAction {
    /// Add (or replace) the layer `cue:<cue>` showing `clip` from `from_s` (media seconds at the moment it runs,
    /// already moved on by the lateness).
    Start { cue: String, clip: String, from_s: f64, out_s: Option<f64>, speed: f64, opacity: f64, audio: bool },
    Stop { cue: String },
    /// Fade `from` out and `to` in over `dur_s`; `to` was started by its own start command.
    Fade { from: String, to: String, dur_s: f64 },
    SetOpacity { cue: String, value: f64 },
    PauseAll,
    ResumeAll,
    /// "stop" removes every cue layer, "pause" pauses them, "black" hides them (opacity 0) and keeps them.
    Panic(String),
}

#[derive(Debug, Clone, Default)]
pub struct CueRuntime {
    /// Cue ids with a layer, in the order they started.
    running: Vec<String>,
}

impl CueRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn running(&self) -> &[String] {
        &self.running
    }

    /// Turns one due command into actions. A command with a `c` or a missing field this version cannot use gives none.
    pub fn actions(&mut self, due: &Due) -> Vec<CueAction> {
        let c = &due.cmd;
        match c.c.as_str() {
            "start" => {
                let (Some(cue), Some(clip)) = (&c.cue, &c.clip) else { return vec![] };
                let sp = c.sp.unwrap_or(1.0);
                let from = c.in_s.unwrap_or(0.0) + due.late_s * sp;
                if c.out.is_some_and(|out| from >= out) {
                    return vec![]; // it would already be over
                }
                if !self.running.contains(cue) {
                    self.running.push(cue.clone());
                }
                vec![CueAction::Start { cue: cue.clone(), clip: clip.clone(), from_s: from, out_s: c.out, speed: sp, opacity: 1.0, audio: c.au.unwrap_or(false) }]
            }
            "stop" => {
                let Some(cue) = &c.cue else { return vec![] };
                if !self.running.contains(cue) {
                    return vec![];
                }
                self.running.retain(|r| r != cue);
                vec![CueAction::Stop { cue: cue.clone() }]
            }
            "fade" => {
                let (Some(from), Some(to), Some(dur)) = (&c.cue, &c.to, c.dur) else { return vec![] };
                vec![CueAction::Fade { from: from.clone(), to: to.clone(), dur_s: (dur - due.late_s).max(0.0) }]
            }
            "opacity" => {
                let (Some(cue), Some(v)) = (&c.cue, c.v) else { return vec![] };
                vec![CueAction::SetOpacity { cue: cue.clone(), value: v.clamp(0.0, 1.0) }]
            }
            "pause" => vec![CueAction::PauseAll],
            "resume" => vec![CueAction::ResumeAll],
            "panic" => {
                let pa = c.pa.clone().unwrap_or_else(|| "stop".into());
                if pa == "stop" {
                    self.running.clear();
                }
                vec![CueAction::Panic(pa)]
            }
            _ => vec![],
        }
    }

    /// The renderer says a layer has ended on its own (its clip reached `out`).
    pub fn ended(&mut self, cue: &str) {
        self.running.retain(|r| r != cue);
    }
}

/// What the app must do to its players after an action.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Open { id: String, clip: String, from_s: f64 },
    Close { id: String },
    /// Hold the picture of this cue still at this media position.
    Hold { id: String, at_s: f64 },
    /// Play this cue again from this media position, now.
    Play { id: String, from_s: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fade {
    pub out: bool,
    pub start: f64,
    pub dur: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub clip: String,
    pub from_s: f64,
    pub out_s: Option<f64>,
    pub start_host: f64,
    pub base: f64,
    pub paused_at: Option<f64>,
    pub fade: Option<Fade>,
}

/// The cue layers of this node: what is playing, where, how bright, fading. Runs on its own clock (the host
/// seconds the caller passes), apart from the show's.
#[derive(Debug, Clone, Default)]
pub struct CueLayers {
    items: HashMap<String, Item>,
    /// Cue ids, oldest first (the newest is drawn in front).
    order: Vec<String>,
    /// A "black" panic: every cue layer is drawn with opacity 0 until the next start or resume.
    blackout: bool,
}

impl CueLayers {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn order(&self) -> &[String] {
        &self.order
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.get(id)
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn paused(&self, id: &str) -> bool {
        self.items.get(id).is_some_and(|i| i.paused_at.is_some())
    }

    /// Media position of a cue at host time `now` (one-speed playback; a different `sp` is not supported yet).
    pub fn position(&self, id: &str, now: f64) -> Option<f64> {
        let i = self.items.get(id)?;
        Some(i.from_s + (i.paused_at.unwrap_or(now) - i.start_host))
    }

    pub fn remove(&mut self, id: &str) {
        self.items.remove(id);
        self.order.retain(|o| o != id);
    }

    pub fn apply(&mut self, a: &CueAction, now: f64) -> Vec<Effect> {
        match a {
            CueAction::Start { cue, clip, from_s, out_s, opacity, .. } => {
                let mut fx = vec![];
                if self.items.contains_key(cue) {
                    fx.push(Effect::Close { id: cue.clone() });
                    self.order.retain(|o| o != cue);
                }
                self.items.insert(cue.clone(), Item { clip: clip.clone(), from_s: *from_s, out_s: *out_s, start_host: now, base: *opacity, paused_at: None, fade: None });
                self.order.push(cue.clone());
                self.blackout = false;
                fx.push(Effect::Open { id: cue.clone(), clip: clip.clone(), from_s: *from_s });
                fx
            }
            CueAction::Stop { cue } => {
                if !self.items.contains_key(cue) {
                    return vec![];
                }
                self.remove(cue);
                vec![Effect::Close { id: cue.clone() }]
            }
            CueAction::Fade { from, to, dur_s } => {
                if let Some(i) = self.items.get_mut(from) {
                    i.fade = Some(Fade { out: true, start: now, dur: *dur_s });
                }
                if let Some(i) = self.items.get_mut(to) {
                    i.fade = Some(Fade { out: false, start: now, dur: *dur_s });
                }
                vec![]
            }
            CueAction::SetOpacity { cue, value } => {
                if let Some(i) = self.items.get_mut(cue) {
                    i.base = *value;
                }
                vec![]
            }
            CueAction::PauseAll => self.pause_all(now),
            CueAction::ResumeAll => {
                self.blackout = false;
                self.resume_all(now)
            }
            CueAction::Panic(how) => match how.as_str() {
                "pause" => self.pause_all(now),
                "black" => {
                    self.blackout = true;
                    vec![]
                }
                _ => {
                    let ids = std::mem::take(&mut self.order);
                    self.items.clear();
                    ids.into_iter().map(|id| Effect::Close { id }).collect()
                }
            },
        }
    }

    fn pause_all(&mut self, now: f64) -> Vec<Effect> {
        let mut fx = vec![];
        for id in self.order.clone() {
            if self.items.get(&id).is_some_and(|i| i.paused_at.is_none()) {
                if let Some(i) = self.items.get_mut(&id) {
                    i.paused_at = Some(now);
                }
                if let Some(p) = self.position(&id, now) {
                    fx.push(Effect::Hold { id, at_s: p });
                }
            }
        }
        fx
    }

    fn resume_all(&mut self, now: f64) -> Vec<Effect> {
        let mut fx = vec![];
        for id in self.order.clone() {
            let Some(at) = self.items.get(&id).and_then(|i| i.paused_at) else { continue };
            if let Some(i) = self.items.get_mut(&id) {
                i.start_host += now - at;
                i.paused_at = None;
            }
            if let Some(p) = self.position(&id, now) {
                fx.push(Effect::Play { id, from_s: p });
            }
        }
        fx
    }

    /// The opacity to draw a cue layer with: the live value if there is one, else its own, times the fade, times the blackout.
    pub fn opacity(&self, id: &str, now: f64, live: Option<f64>) -> f64 {
        let Some(i) = self.items.get(id) else { return 0.0 };
        if self.blackout {
            return 0.0;
        }
        let mut o = live.unwrap_or(i.base);
        if let Some(f) = i.fade {
            let p = if f.dur > 0.0 { ((now - f.start) / f.dur).clamp(0.0, 1.0) } else { 1.0 };
            o *= if f.out { 1.0 - p } else { p };
        }
        o
    }

    /// Cues that are over: their clip reached `out` (or its own end, `duration_of`), or a fade-out has finished.
    pub fn finished(&self, now: f64, duration_of: impl Fn(&str) -> Option<f64>) -> Vec<String> {
        self.order
            .iter()
            .filter(|id| {
                let Some(i) = self.items.get(*id) else { return false };
                if i.fade.is_some_and(|f| f.out && now - f.start >= f.dur) {
                    return true;
                }
                if i.paused_at.is_some() {
                    return false;
                }
                let Some(pos) = self.position(id, now) else { return false };
                i.out_s.or_else(|| duration_of(id)).is_some_and(|end| end > 0.0 && pos >= end)
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cue_msg::CueCmd;

    fn due(cmd: CueCmd, late: f64) -> Due {
        Due { seq: 1, cmd, late_s: late }
    }
    fn cmd(c: &str) -> CueCmd {
        CueCmd { c: c.into(), ..Default::default() }
    }
    fn start_cmd(cue: &str) -> CueCmd {
        CueCmd { cue: Some(cue.into()), clip: Some("a.mov".into()), ..cmd("start") }
    }
    fn start(cue: &str, from: f64, out: Option<f64>, opacity: f64) -> CueAction {
        CueAction::Start { cue: cue.into(), clip: "a.mov".into(), from_s: from, out_s: out, speed: 1.0, opacity, audio: false }
    }

    #[test]
    fn start_carries_sound_flag() {
        let mut r = CueRuntime::new();
        let a = r.actions(&due(CueCmd { au: Some(true), ..start_cmd("c1") }, 0.0));
        assert_eq!(a, [CueAction::Start { cue: "c1".into(), clip: "a.mov".into(), from_s: 0.0, out_s: None, speed: 1.0, opacity: 1.0, audio: true }]);
    }

    #[test]
    fn start_seeks_ahead_by_lateness_times_speed() {
        let mut r = CueRuntime::new();
        let a = r.actions(&due(CueCmd { in_s: Some(2.0), sp: Some(2.0), ..start_cmd("c1") }, 0.5));
        assert_eq!(a, [CueAction::Start { cue: "c1".into(), clip: "a.mov".into(), from_s: 3.0, out_s: None, speed: 2.0, opacity: 1.0, audio: false }]);
        assert_eq!(r.running(), ["c1"]);
    }

    #[test]
    fn start_that_would_already_be_over_gives_nothing() {
        let mut r = CueRuntime::new();
        assert!(r.actions(&due(CueCmd { out: Some(1.0), ..start_cmd("c1") }, 1.5)).is_empty());
        assert!(r.running().is_empty());
    }

    #[test]
    fn stop_only_for_a_running_cue() {
        let mut r = CueRuntime::new();
        let stop = || due(CueCmd { cue: Some("c1".into()), ..cmd("stop") }, 0.0);
        assert!(r.actions(&stop()).is_empty());
        r.actions(&due(start_cmd("c1"), 0.0));
        assert_eq!(r.actions(&stop()), [CueAction::Stop { cue: "c1".into() }]);
        assert!(r.running().is_empty());
    }

    #[test]
    fn fade_shortens_by_lateness_and_opacity_is_clamped() {
        let mut r = CueRuntime::new();
        let f = CueCmd { cue: Some("c1".into()), to: Some("c2".into()), dur: Some(2.0), ..cmd("fade") };
        assert_eq!(r.actions(&due(f, 0.5)), [CueAction::Fade { from: "c1".into(), to: "c2".into(), dur_s: 1.5 }]);
        let o = CueCmd { cue: Some("c1".into()), v: Some(1.7), ..cmd("opacity") };
        assert_eq!(r.actions(&due(o, 0.0)), [CueAction::SetOpacity { cue: "c1".into(), value: 1.0 }]);
    }

    #[test]
    fn panic_stop_clears_running() {
        let mut r = CueRuntime::new();
        r.actions(&due(start_cmd("c1"), 0.0));
        let panic = |pa: &str| due(CueCmd { pa: Some(pa.into()), ..cmd("panic") }, 0.0);
        assert_eq!(r.actions(&panic("stop")), [CueAction::Panic("stop".into())]);
        assert!(r.running().is_empty());
        r.actions(&due(CueCmd { clip: Some("b.mov".into()), ..start_cmd("c2") }, 0.0));
        r.actions(&panic("black"));
        assert_eq!(r.running(), ["c2"]);
    }

    #[test]
    fn unknown_or_incomplete_commands_give_nothing() {
        let mut r = CueRuntime::new();
        assert!(r.actions(&due(cmd("zoom"), 0.0)).is_empty());
        assert!(r.actions(&due(CueCmd { cue: Some("c1".into()), ..cmd("start") }, 0.0)).is_empty());
        assert_eq!(r.actions(&due(cmd("pause"), 0.0)), [CueAction::PauseAll]);
    }

    #[test]
    fn layers_start_opens_and_position_advances() {
        let mut l = CueLayers::new();
        assert_eq!(l.apply(&start("c1", 2.0, None, 1.0), 100.0), [Effect::Open { id: "c1".into(), clip: "a.mov".into(), from_s: 2.0 }]);
        assert_eq!(l.position("c1", 101.5), Some(3.5));
        assert_eq!(l.order(), ["c1"]);
    }

    #[test]
    fn layers_restart_closes_the_old_one() {
        let mut l = CueLayers::new();
        l.apply(&start("c1", 0.0, None, 1.0), 0.0);
        assert_eq!(l.apply(&start("c1", 5.0, None, 1.0), 10.0),
            [Effect::Close { id: "c1".into() }, Effect::Open { id: "c1".into(), clip: "a.mov".into(), from_s: 5.0 }]);
        assert_eq!(l.order(), ["c1"]);
    }

    #[test]
    fn layers_stop_closes_and_unknown_stop_does_nothing() {
        let mut l = CueLayers::new();
        assert!(l.apply(&CueAction::Stop { cue: "c1".into() }, 0.0).is_empty());
        l.apply(&start("c1", 0.0, None, 1.0), 0.0);
        assert_eq!(l.apply(&CueAction::Stop { cue: "c1".into() }, 1.0), [Effect::Close { id: "c1".into() }]);
        assert!(l.order().is_empty());
    }

    #[test]
    fn layers_pause_holds_and_resume_plays_from_the_same_place() {
        let mut l = CueLayers::new();
        l.apply(&start("c1", 1.0, None, 1.0), 10.0);
        assert_eq!(l.apply(&CueAction::PauseAll, 12.0), [Effect::Hold { id: "c1".into(), at_s: 3.0 }]);
        assert_eq!(l.position("c1", 20.0), Some(3.0)); // still held
        assert_eq!(l.apply(&CueAction::ResumeAll, 20.0), [Effect::Play { id: "c1".into(), from_s: 3.0 }]);
        assert_eq!(l.position("c1", 21.0), Some(4.0));
    }

    #[test]
    fn layers_fade_out_and_in() {
        let mut l = CueLayers::new();
        l.apply(&start("c1", 0.0, None, 1.0), 0.0);
        l.apply(&start("c2", 0.0, None, 1.0), 0.0);
        l.apply(&CueAction::Fade { from: "c1".into(), to: "c2".into(), dur_s: 2.0 }, 10.0);
        assert!((l.opacity("c1", 11.0, None) - 0.5).abs() < 1e-9);
        assert!((l.opacity("c2", 11.0, None) - 0.5).abs() < 1e-9);
        assert!(l.finished(11.9, |_| None).is_empty());
        assert_eq!(l.finished(12.0, |_| None), ["c1"]);
    }

    #[test]
    fn layers_live_value_replaces_base_and_blackout_hides() {
        let mut l = CueLayers::new();
        l.apply(&start("c1", 0.0, None, 0.8), 0.0);
        assert!((l.opacity("c1", 1.0, None) - 0.8).abs() < 1e-9);
        assert!((l.opacity("c1", 1.0, Some(0.3)) - 0.3).abs() < 1e-9);
        l.apply(&CueAction::SetOpacity { cue: "c1".into(), value: 0.6 }, 1.0);
        assert!((l.opacity("c1", 1.0, None) - 0.6).abs() < 1e-9);
        l.apply(&CueAction::Panic("black".into()), 2.0);
        assert_eq!(l.opacity("c1", 2.0, Some(1.0)), 0.0);
        l.apply(&start("c2", 0.0, None, 1.0), 3.0); // the next start lifts the blackout
        assert_eq!(l.opacity("c2", 3.0, None), 1.0);
    }

    #[test]
    fn layers_finished_by_out_or_by_the_clips_own_end() {
        let mut l = CueLayers::new();
        l.apply(&start("c1", 0.0, Some(4.0), 1.0), 0.0);
        l.apply(&start("c2", 0.0, None, 1.0), 0.0);
        assert!(l.finished(3.9, |_| Some(10.0)).is_empty());
        assert_eq!(l.finished(4.0, |_| Some(10.0)), ["c1"]);
        let mut all = l.finished(10.0, |_| Some(10.0));
        all.sort();
        assert_eq!(all, ["c1", "c2"]);
        l.apply(&CueAction::PauseAll, 5.0);
        assert!(l.finished(50.0, |_| Some(10.0)).is_empty()); // a paused cue does not end
    }

    #[test]
    fn layers_panic_stop_closes_everything() {
        let mut l = CueLayers::new();
        l.apply(&start("c1", 0.0, None, 1.0), 0.0);
        l.apply(&start("c2", 0.0, None, 1.0), 0.0);
        assert_eq!(l.apply(&CueAction::Panic("stop".into()), 1.0), [Effect::Close { id: "c1".into() }, Effect::Close { id: "c2".into() }]);
        assert!(l.order().is_empty());
    }

    #[test]
    fn names_match_the_documented_forms() {
        assert_eq!(layer_name("c1"), "cue:c1");
        assert_eq!(opacity_target("c1"), "cue:c1.opacity");
    }
}
