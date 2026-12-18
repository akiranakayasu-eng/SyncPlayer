use crate::model::{Playlist, PlaylistError, TransitionKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineState {
    Stopped,
    Playing,
    Paused,
    WaitingAtStart,
    WaitingAtEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanicAction {
    FadeOutPause,
    FadeOutRewind,
    FadeOutLoadNext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Current,
    Next,
    Previous,
    All,
    Selected,
    Index(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    Play,
    Pause,
    TogglePlay,
    /// Stop and go back to the first cue.
    Stop,
    Next,
    Previous,
    First,
    Last,
    GotoCue(String),
    GotoCueId(String),
    Panic,
    SetOpacity { target: Target, value: f64 },
    SetLoopCue(bool),
    SetLoopPlaylist(bool),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Event {
    StartCue { cue: String, at_ms: u64 },
    StopCue { cue: String },
    CrossfadeStart { from: String, to: String, duration_ms: u32, at_ms: u64 },
    Paused,
    Resumed,
    Panic { action: PanicAction },
    OpacityChanged { cue: String, value: f64 },
    StatusChanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub current_name: Option<String>,
    pub current_cue_id: Option<String>,
    pub time_left_ms: u64,
    pub position_ms: u64,
    pub state: EngineState,
    pub next_name: Option<String>,
}

#[derive(Debug, Clone)]
struct Fade {
    to: usize,
    to_pos: u64,
}

#[derive(Debug, Clone)]
pub struct Engine {
    pub playlist: Playlist,
    pub panic_action: PanicAction,
    state: EngineState,
    current: Option<usize>,
    pos: u64,
    plays_done: u32,
    last_tick: Option<u64>,
    fade: Option<Fade>,
    selected: Vec<String>,
}

const MAX_STEPS: usize = 10_000;

impl Engine {
    pub fn new(playlist: Playlist) -> Result<Engine, PlaylistError> {
        playlist.validate()?;
        let current = if playlist.cues.is_empty() { None } else { Some(0) };
        Ok(Engine {
            playlist,
            panic_action: PanicAction::FadeOutPause,
            state: EngineState::Stopped,
            current,
            pos: 0,
            plays_done: 0,
            last_tick: None,
            fade: None,
            selected: vec![],
        })
    }

    pub fn state(&self) -> EngineState {
        self.state
    }
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    pub fn select(&mut self, ids: &[&str]) {
        self.selected = ids.iter().map(|s| s.to_string()).collect();
    }

    pub fn status(&self) -> Status {
        let cue = self.current.map(|i| &self.playlist.cues[i]);
        let len = cue.map(|c| c.len_ms()).unwrap_or(0);
        Status {
            current_name: cue.map(|c| c.name.clone()),
            current_cue_id: cue.and_then(|c| c.cue_id.clone()),
            time_left_ms: len.saturating_sub(self.pos),
            position_ms: self.pos,
            state: self.state,
            next_name: self.current.and_then(|i| self.next_index(i)).map(|n| self.playlist.cues[n].name.clone()),
        }
    }

    fn next_index(&self, i: usize) -> Option<usize> {
        if i + 1 < self.playlist.cues.len() {
            Some(i + 1)
        } else if self.playlist.loop_playlist && !self.playlist.cues.is_empty() {
            Some(0)
        } else {
            None
        }
    }

    fn id(&self, i: usize) -> String {
        self.playlist.cues[i].id.clone()
    }

    fn repeats_remain(&self, i: usize) -> bool {
        let c = &self.playlist.cues[i];
        c.loop_cue && c.play_count.map_or(true, |n| self.plays_done + 1 < n)
    }

    /// Begin cue `i` at time `at`. A cue marked pause_at_start waits instead.
    fn start_cue(&mut self, i: usize, at: u64, ev: &mut Vec<Event>) {
        self.current = Some(i);
        self.pos = 0;
        self.plays_done = 0;
        self.fade = None;
        self.last_tick = Some(at);
        if self.playlist.cues[i].pause_at_start {
            self.state = EngineState::WaitingAtStart;
        } else {
            self.state = EngineState::Playing;
            ev.push(Event::StartCue { cue: self.id(i), at_ms: at });
        }
        ev.push(Event::StatusChanged);
    }

    fn stop_active(&mut self, ev: &mut Vec<Event>) {
        if matches!(self.state, EngineState::Playing | EngineState::Paused | EngineState::WaitingAtEnd) {
            if let Some(i) = self.current {
                ev.push(Event::StopCue { cue: self.id(i) });
            }
            if let Some(f) = self.fade.take() {
                ev.push(Event::StopCue { cue: self.id(f.to) });
            }
        }
        self.fade = None;
    }

    fn goto_index(&mut self, i: usize, now: u64, ev: &mut Vec<Event>) {
        self.stop_active(ev);
        self.start_cue(i, now, ev);
    }

    pub fn command(&mut self, cmd: Command, now_ms: u64) -> Vec<Event> {
        let mut ev = vec![];
        let n = self.playlist.cues.len();
        match cmd {
            Command::Play => match self.state {
                EngineState::Stopped => {
                    if let Some(i) = self.current {
                        self.start_cue(i, now_ms, &mut ev);
                    }
                }
                EngineState::Paused => {
                    self.state = EngineState::Playing;
                    self.last_tick = Some(now_ms);
                    ev.push(Event::Resumed);
                    ev.push(Event::StatusChanged);
                }
                EngineState::WaitingAtStart => {
                    self.state = EngineState::Playing;
                    self.last_tick = Some(now_ms);
                    if let Some(i) = self.current {
                        ev.push(Event::StartCue { cue: self.id(i), at_ms: now_ms });
                    }
                    ev.push(Event::StatusChanged);
                }
                EngineState::WaitingAtEnd => {
                    self.state = EngineState::Playing;
                    self.last_tick = Some(now_ms);
                    self.end_of_cue(now_ms, true, &mut ev);
                }
                EngineState::Playing => {}
            },
            Command::Pause => {
                if self.state == EngineState::Playing {
                    self.state = EngineState::Paused;
                    ev.push(Event::Paused);
                    ev.push(Event::StatusChanged);
                }
            }
            Command::TogglePlay => {
                let c = if self.state == EngineState::Playing { Command::Pause } else { Command::Play };
                return self.command(c, now_ms);
            }
            Command::Stop => {
                self.stop_active(&mut ev);
                self.state = EngineState::Stopped;
                self.current = if n > 0 { Some(0) } else { None };
                self.pos = 0;
                self.plays_done = 0;
                ev.push(Event::StatusChanged);
            }
            Command::Next => {
                if let Some(i) = self.current {
                    if let Some(j) = self.next_index(i) {
                        self.goto_index(j, now_ms, &mut ev);
                    }
                }
            }
            Command::Previous => {
                if let Some(i) = self.current {
                    if i > 0 {
                        self.goto_index(i - 1, now_ms, &mut ev);
                    }
                }
            }
            Command::First => {
                if n > 0 {
                    self.goto_index(0, now_ms, &mut ev);
                }
            }
            Command::Last => {
                if n > 0 {
                    self.goto_index(n - 1, now_ms, &mut ev);
                }
            }
            Command::GotoCue(id) => {
                if let Some(j) = self.playlist.cues.iter().position(|c| c.id == id) {
                    self.goto_index(j, now_ms, &mut ev);
                }
            }
            Command::GotoCueId(cid) => {
                if let Some(j) = self.playlist.cues.iter().position(|c| c.cue_id.as_deref() == Some(cid.as_str())) {
                    self.goto_index(j, now_ms, &mut ev);
                }
            }
            Command::Panic => {
                ev.push(Event::Panic { action: self.panic_action });
                self.stop_active(&mut ev);
                match self.panic_action {
                    PanicAction::FadeOutPause => {
                        self.state = EngineState::Paused;
                        ev.push(Event::Paused);
                    }
                    PanicAction::FadeOutRewind => {
                        self.state = EngineState::Stopped;
                        self.pos = 0;
                    }
                    PanicAction::FadeOutLoadNext => {
                        if let Some(j) = self.current.and_then(|i| self.next_index(i)) {
                            self.current = Some(j);
                        }
                        self.state = EngineState::WaitingAtStart;
                        self.pos = 0;
                    }
                }
                self.plays_done = 0;
                ev.push(Event::StatusChanged);
            }
            Command::SetOpacity { target, value } => {
                let v = value.clamp(0.0, 1.0);
                for i in self.resolve(&target) {
                    self.playlist.cues[i].opacity = v;
                    ev.push(Event::OpacityChanged { cue: self.id(i), value: v });
                }
            }
            Command::SetLoopCue(b) => {
                if let Some(i) = self.current {
                    self.playlist.cues[i].loop_cue = b;
                    ev.push(Event::StatusChanged);
                }
            }
            Command::SetLoopPlaylist(b) => {
                self.playlist.loop_playlist = b;
                ev.push(Event::StatusChanged);
            }
        }
        ev
    }

    fn resolve(&self, t: &Target) -> Vec<usize> {
        let n = self.playlist.cues.len();
        match t {
            Target::Current => self.current.into_iter().collect(),
            Target::Next => self.current.and_then(|i| self.next_index(i)).into_iter().collect(),
            Target::Previous => self.current.filter(|&i| i > 0).map(|i| i - 1).into_iter().collect(),
            Target::All => (0..n).collect(),
            Target::Selected => (0..n).filter(|&i| self.selected.contains(&self.playlist.cues[i].id)).collect(),
            Target::Index(i) => (*i < n).then_some(*i).into_iter().collect(),
        }
    }

    /// Can the current cue end in a dissolve into the next one?
    fn fade_plan(&self, i: usize) -> Option<(usize, u64)> {
        let c = &self.playlist.cues[i];
        let tr = c.transition?;
        if tr.kind != TransitionKind::Dissolve || tr.duration_ms == 0 {
            return None;
        }
        if c.pause_at_end || c.goto.is_some() || self.repeats_remain(i) {
            return None;
        }
        let j = self.next_index(i)?;
        if j == i || self.playlist.cues[j].pause_at_start {
            return None;
        }
        Some((j, (tr.duration_ms as u64).min(c.len_ms())))
    }

    fn maybe_start_fade(&mut self, t: u64, ev: &mut Vec<Event>) {
        if self.fade.is_some() {
            return;
        }
        let Some(i) = self.current else { return };
        let Some((j, dur)) = self.fade_plan(i) else { return };
        let len = self.playlist.cues[i].len_ms();
        if self.pos + dur >= len {
            let to_pos = self.pos + dur - len;
            let at = t.saturating_sub(to_pos);
            ev.push(Event::CrossfadeStart { from: self.id(i), to: self.id(j), duration_ms: dur as u32, at_ms: at });
            ev.push(Event::StartCue { cue: self.id(j), at_ms: at });
            self.fade = Some(Fade { to: j, to_pos });
        }
    }

    /// The current cue reached its end at time `t`.
    fn end_of_cue(&mut self, t: u64, released: bool, ev: &mut Vec<Event>) {
        let Some(i) = self.current else { return };
        if let Some(f) = self.fade.take() {
            ev.push(Event::StopCue { cue: self.id(i) });
            self.current = Some(f.to);
            self.pos = f.to_pos;
            self.plays_done = 0;
            ev.push(Event::StatusChanged);
            return;
        }
        if self.playlist.cues[i].pause_at_end && !released {
            self.state = EngineState::WaitingAtEnd;
            self.pos = self.playlist.cues[i].len_ms();
            ev.push(Event::StatusChanged);
            return;
        }
        if self.repeats_remain(i) {
            self.plays_done += 1;
            self.pos = 0;
            ev.push(Event::StartCue { cue: self.id(i), at_ms: t });
            return;
        }
        let target = if let Some(g) = &self.playlist.cues[i].goto {
            self.playlist.cues.iter().position(|c| &c.id == g)
        } else {
            self.next_index(i)
        };
        ev.push(Event::StopCue { cue: self.id(i) });
        match target {
            Some(j) => {
                self.start_cue(j, t, ev);
            }
            None => {
                self.state = EngineState::Stopped;
                self.pos = 0;
                self.current = Some(0);
                ev.push(Event::StatusChanged);
            }
        }
    }

    /// Advance to `now_ms`. Calling it twice with the same time changes nothing.
    pub fn tick(&mut self, now_ms: u64) -> Vec<Event> {
        let mut ev = vec![];
        if self.state != EngineState::Playing {
            return ev;
        }
        let last = self.last_tick.unwrap_or(now_ms);
        let mut left = now_ms.saturating_sub(last);
        let mut t = last;
        self.last_tick = Some(now_ms.max(last));
        for _ in 0..MAX_STEPS {
            let Some(i) = self.current else { break };
            if self.state != EngineState::Playing {
                break;
            }
            self.maybe_start_fade(t, &mut ev);
            let len = self.playlist.cues[i].len_ms();
            let remain = len.saturating_sub(self.pos);
            if left < remain {
                self.pos += left;
                if let Some(f) = &mut self.fade {
                    f.to_pos += left;
                }
                t += left;
                self.maybe_start_fade(t, &mut ev);
                break;
            }
            self.pos = len;
            if let Some(f) = &mut self.fade {
                f.to_pos += remain;
            }
            t += remain;
            left -= remain;
            self.end_of_cue(t, false, &mut ev);
        }
        self.last_tick = Some(now_ms.max(last));
        ev
    }
}
