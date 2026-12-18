//! Cue commands (`cq`) and live values (`lv`) from the master (SyncCue), played as `cue:<Cue ID>` layers on top of each
//! Screen (docs/design/cue-runtime.md, docs/design/live-values.md). The cue layers run on their own clock (host seconds
//! from the moment each one starts), apart from the show's timeline. Same rules as the Mac's CueLayers.swift.
//! マスター（SyncCue）からのキュー命令 `cq` と連続値 `lv` を受け、各 Screen の最前面に `cue:<Cue ID>` の層として再生する。
//! 層は番組の時計とは別の時計（各キューが始まった時刻からの経過）で進む。Mac の CueLayers.swift と同じ規則。
use crate::clip::ClipPlayer;
use crate::decoder::Media;
use crate::gpu::CUE_SLOTS;
use syncplayer_proto::cue_msg::{CueQueue, Refused};
use syncplayer_proto::cue_runtime::{opacity_target, CueLayers, CueRuntime, Effect};
use syncplayer_proto::live_values::LiveValues;
use syncplayer_proto::Message;

/// How long a refused command's note stays in the ping's `warn`.
const WARN_S: f64 = 5.0;

/// A cue layer playing: its movie on one of the picture places after the show's own.
pub struct Playing {
    pub id: String,
    pub slot: usize,
    pub player: ClipPlayer,
    /// The serial of the picture last given to the GPU.
    pub uploaded: u64,
}

#[derive(Default)]
pub struct Cues {
    /// The master whose commands are kept (a new one starts everything over).
    master: Option<String>,
    queue: CueQueue,
    runtime: CueRuntime,
    live: LiveValues,
    pub layers: CueLayers,
    pub playing: Vec<Playing>,
    warn: Option<(String, f64)>,
    /// What was last set on the GPU (the cue layers over each Screen), to set it again only when it changes.
    pub gpu_sig: Option<String>,
}

impl Cues {

    /// The note for the ping's `warn`, while it is fresh.
    pub fn warn(&self, now: f64) -> Option<String> {
        self.warn.as_ref().filter(|(_, at)| now - at < WARN_S).map(|(w, _)| w.clone())
    }

    pub fn active(&self) -> bool { !self.layers.is_empty() }

    /// Forget everything: the followed master changed (its commands are not ours any more), or this PC became the master.
    pub fn reset(&mut self) {
        self.queue.clear();
        self.runtime = CueRuntime::new();
        self.live.clear();
        self.layers = CueLayers::new();
        self.playing.clear(); // stops their ffmpeg
        self.warn = None;
        self.gpu_sig = None;
    }

    /// Follow `master` (the followed master's id): a different one than before starts everything over.
    pub fn follow(&mut self, master: Option<&str>) {
        if self.master.as_deref() != master {
            self.reset();
            self.master = master.map(String::from);
        }
    }

    /// A `cq` or `lv` arrived at local time `now`. Only the followed master's, and only once its clock is known (`offset`).
    pub fn hear(&mut self, m: &Message, master: Option<&str>, offset: Option<f64>, seat: &str, now: f64) {
        let (Some(mid), Some(master), Some(offset), Some(seq)) = (m.mid.as_deref(), master, offset, m.seq) else { return };
        if mid != master { return; }
        if m.k == "cq" {
            let Some(cmd) = m.cmd.clone() else { return };
            if let Err(r) = self.queue.offer(seq, cmd, now, offset, Some(seat)) {
                // a repeat of one already taken is the normal case (each command is sent several times)
                if r != Refused::Duplicate { self.warn = Some((format!("cq {r:?}"), now)); }
            }
        } else if let (Some(t), Some(v)) = (m.t, &m.v) {
            let values: Vec<(String, f64)> = v.iter().map(|(k, x)| (k.clone(), *x)).collect();
            if let Err(r) = self.live.offer(seq, t, &values, now, offset) { self.warn = Some((format!("lv {r:?}"), now)); }
        }
    }

    /// Runs the commands whose time has come (call often). Returns what to do to the players.
    pub fn due(&mut self, now: f64) -> Vec<(Effect, bool)> {
        let mut out = vec![];
        for due in self.queue.take_due(now) {
            let before: Vec<String> = self.runtime.running().to_vec();
            let actions = self.runtime.actions(&due);
            for a in &actions {
                use syncplayer_proto::cue_runtime::CueAction as A;
                match a {
                    A::Stop { cue } => self.live.forget(&opacity_target(cue)),
                    A::Panic(p) if p == "stop" => for c in &before { self.live.forget(&opacity_target(c)); },
                    _ => {}
                }
                let audio = matches!(a, A::Start { audio: true, .. });
                for e in self.layers.apply(a, now) { out.push((e, audio)); }
            }
        }
        out
    }

    /// Carries out what `due` said. `open(clip, cue id)` makes the movie's player for a clip name (None: there is no such movie here);
    /// the cue that cannot start is dropped, with a note. Returns notes to show.
    pub fn carry_out(&mut self, effects: Vec<(Effect, bool)>, open: &dyn Fn(&str, &str) -> Option<ClipPlayer>, now: f64) -> Vec<String> {
        let mut notes = vec![];
        for (e, _audio) in effects {
            match e {
                Effect::Open { id, clip, .. } => {
                    // a restart closed the old one just before
                    self.playing.retain(|p| p.id != id);
                    let slot = (0..CUE_SLOTS).find(|s| !self.playing.iter().any(|p| p.slot == *s));
                    let (Some(slot), Some(player)) = (slot, open(&clip, &id)) else {
                        let why = if slot.is_none() { format!("cue {id}: too many cues at once") } else { format!("cue {id}: no footage named {clip}") };
                        self.warn = Some((why.clone(), now));
                        notes.push(why);
                        self.drop_cue(&id);
                        continue;
                    };
                    self.playing.push(Playing { id, slot, player, uploaded: 0 });
                }
                Effect::Close { id } => self.playing.retain(|p| p.id != id),
                // the layer list keeps the held position; the player follows it each frame
                Effect::Hold { .. } | Effect::Play { .. } => {}
            }
        }
        notes
    }

    /// A cue that could not start, or is over: its layer, its live value, and its place in the running list go.
    fn drop_cue(&mut self, id: &str) {
        self.layers.remove(id);
        self.runtime.ended(id);
        self.live.forget(&opacity_target(id));
        self.playing.retain(|p| p.id != id);
    }

    /// Ends the cue layers whose movie is over (call each tick). `length` = a movie's length by cue id.
    pub fn end_finished(&mut self, now: f64) {
        let lens: Vec<(String, f64)> = self.playing.iter().map(|p| (p.id.clone(), p.player.media.len)).collect();
        let done = self.layers.finished(now, |id| lens.iter().find(|(i, _)| i == id).map(|(_, l)| *l));
        for id in done { self.drop_cue(&id); }
    }

    /// The opacity of each cue layer now, back first (the live value, else its own, times the fade).
    pub fn opacities(&self, now: f64) -> Vec<f64> {
        self.layers.order().iter().map(|id| {
            let base = self.layers.item(id).map(|i| i.base).unwrap_or(1.0);
            self.layers.opacity(id, now, self.live.value_at(&opacity_target(id), now, base))
        }).collect()
    }

    /// The picture place of each cue layer, back first.
    pub fn slots(&self) -> Vec<usize> {
        self.layers.order().iter().filter_map(|id| self.playing.iter().find(|p| &p.id == id).map(|p| p.slot)).collect()
    }

    /// Brings each movie to its own position (its own clock). Returns the places whose picture changed.
    pub fn follow_players(&mut self, now: f64) -> Vec<usize> {
        let mut changed = vec![];
        for p in &mut self.playing {
            let Some(pos) = self.layers.position(&p.id, now) else { continue };
            let playing = !self.layers.paused(&p.id);
            if p.player.follow(pos, playing, None, now) { changed.push(p.slot); }
        }
        changed
    }
}

/// The player of a cue layer's movie: decoded as large as the show's movies are.
pub fn player_for(id: &str, media: Media, w: u32, h: u32) -> ClipPlayer {
    let (dw, dh) = crate::decoder::decode_size(&media, w, h);
    ClipPlayer::new(format!("cue:{id}"), media, dw, dh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use syncplayer_proto::CueCmd;

    fn cq(mid: &str, seq: u64, cmd: CueCmd) -> Message {
        let mut m = Message::new("cq");
        m.mid = Some(mid.into());
        m.seq = Some(seq);
        m.cmd = Some(cmd);
        m
    }
    fn start(cue: &str, at: Option<f64>) -> CueCmd {
        CueCmd { c: "start".into(), cue: Some(cue.into()), clip: Some("a.mov".into()), at, ..Default::default() }
    }

    #[test]
    fn only_the_followed_masters_commands_are_taken() {
        let mut c = Cues::default();
        c.follow(Some("m1"));
        c.hear(&cq("m2", 1, start("c1", None)), Some("m1"), Some(0.0), "A", 10.0);
        assert!(c.due(10.0).is_empty());
        c.hear(&cq("m1", 1, start("c1", None)), Some("m1"), Some(0.0), "A", 10.0);
        let fx = c.due(10.0);
        assert!(matches!(fx.as_slice(), [(Effect::Open { id, .. }, false)] if id == "c1"));
    }

    #[test]
    fn nothing_is_taken_before_the_clock_is_known() {
        let mut c = Cues::default();
        c.hear(&cq("m1", 1, start("c1", None)), Some("m1"), None, "A", 10.0);
        assert!(c.due(10.0).is_empty());
    }

    #[test]
    fn a_command_waits_for_its_time_in_the_masters_clock() {
        let mut c = Cues::default();
        // master clock = local + 100: at 120 on the master is 20 here
        c.hear(&cq("m1", 1, start("c1", Some(120.0))), Some("m1"), Some(100.0), "A", 15.0);
        assert!(c.due(19.9).is_empty());
        assert_eq!(c.due(20.0).len(), 1);
    }

    #[test]
    fn a_repeat_runs_once_and_a_refusal_leaves_a_note() {
        let mut c = Cues::default();
        for _ in 0..3 { c.hear(&cq("m1", 1, start("c1", None)), Some("m1"), Some(0.0), "A", 10.0); }
        assert_eq!(c.due(10.0).len(), 1);
        assert!(c.warn(10.0).is_none());
        c.hear(&cq("m1", 2, start("c2", Some(5.0))), Some("m1"), Some(0.0), "A", 10.0); // 5 s late: refused
        assert_eq!(c.warn(10.0).as_deref(), Some("cq TooLate"));
        assert!(c.warn(16.0).is_none());
    }

    #[test]
    fn a_command_for_another_seat_is_not_run() {
        let mut c = Cues::default();
        let mut cmd = start("c1", None);
        cmd.tg = Some(vec!["B".into()]);
        c.hear(&cq("m1", 1, cmd), Some("m1"), Some(0.0), "A", 10.0);
        assert!(c.due(10.0).is_empty());
    }

    #[test]
    fn a_new_master_starts_everything_over() {
        let mut c = Cues::default();
        c.follow(Some("m1"));
        c.hear(&cq("m1", 1, start("c1", Some(12.0))), Some("m1"), Some(0.0), "A", 10.0);
        c.follow(Some("m2"));
        assert!(c.due(12.0).is_empty());
        // the same seq from the new master is not a duplicate
        c.hear(&cq("m2", 1, start("c1", None)), Some("m2"), Some(0.0), "A", 13.0);
        assert_eq!(c.due(13.0).len(), 1);
    }

    #[test]
    fn a_cue_whose_movie_is_missing_is_dropped_with_a_note() {
        let mut c = Cues::default();
        c.hear(&cq("m1", 1, start("c1", None)), Some("m1"), Some(0.0), "A", 10.0);
        let fx = c.due(10.0);
        let notes = c.carry_out(fx, &|_, _| None, 10.0);
        assert_eq!(notes, ["cue c1: no footage named a.mov"]);
        assert!(c.layers.is_empty() && c.playing.is_empty());
        // and it can be started again (the running list let go of it)
        c.hear(&cq("m1", 2, start("c1", None)), Some("m1"), Some(0.0), "A", 11.0);
        assert_eq!(c.due(11.0).len(), 1);
    }

    #[test]
    fn live_values_move_the_opacity_of_a_running_cue_layer() {
        let mut c = Cues::default();
        c.hear(&cq("m1", 1, start("c1", None)), Some("m1"), Some(0.0), "A", 10.0);
        c.due(10.0);
        assert_eq!(c.opacities(10.0), [1.0]);
        let mut lv = Message::new("lv");
        lv.mid = Some("m1".into());
        lv.seq = Some(2);
        lv.t = Some(10.1);
        lv.v = Some([("cue:c1.opacity".to_string(), 0.25)].into_iter().collect());
        c.hear(&lv, Some("m1"), Some(0.0), "A", 10.1);
        assert_eq!(c.opacities(10.2), [0.25]);
        // after it expires it eases back to the cue's own opacity
        assert_eq!(c.opacities(12.0), [1.0]);
    }
}
