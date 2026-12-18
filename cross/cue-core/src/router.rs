//! OSC address -> engine command, and status -> OSC replies.
//! Names that Mitti documents publicly are kept as they are; the `/cue/...` names are our own.
use crate::engine::{Command, EngineState, Status, Target};
use crate::osc::{Arg, Message};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteError {
    Unknown,
    BadArgs,
    /// Understood, but nothing to do (for example togglePlay with value 0).
    Ignored,
}

fn target_of(seg: &str) -> Option<Target> {
    Some(match seg {
        "current" => Target::Current,
        "next" => Target::Next,
        "previous" => Target::Previous,
        "all" => Target::All,
        "selected" => Target::Selected,
        s => {
            let n: usize = s.parse().ok()?;
            if n == 0 {
                return None;
            }
            Target::Index(n - 1)
        }
    })
}

fn no_args(m: &Message, c: Command) -> Result<Command, RouteError> {
    if m.args.is_empty() {
        Ok(c)
    } else {
        // a trigger button may send a value (1 on press); 0 means release
        match m.args[0].as_f64() {
            Some(v) if v <= 0.0 => Err(RouteError::Ignored),
            Some(_) => Ok(c),
            None => Err(RouteError::BadArgs),
        }
    }
}

pub fn route(m: &Message) -> Result<Command, RouteError> {
    let segs: Vec<&str> = m.addr.split('/').skip(1).collect();
    match segs.as_slice() {
        ["mitti", "play"] => no_args(m, Command::Play),
        ["mitti", "togglePlay"] => no_args(m, Command::TogglePlay),
        ["mitti", t, "opacity"] => {
            let target = target_of(t).ok_or(RouteError::Unknown)?;
            let v = m.args.first().and_then(Arg::as_f64).ok_or(RouteError::BadArgs)?;
            Ok(Command::SetOpacity { target, value: v.clamp(0.0, 1.0) })
        }
        ["cue", "pause"] => no_args(m, Command::Pause),
        ["cue", "stop"] => no_args(m, Command::Stop),
        ["cue", "next"] => no_args(m, Command::Next),
        ["cue", "previous"] => no_args(m, Command::Previous),
        ["cue", "first"] => no_args(m, Command::First),
        ["cue", "last"] => no_args(m, Command::Last),
        ["cue", "panic"] => no_args(m, Command::Panic),
        ["cue", "goto"] => match m.args.first() {
            Some(Arg::Str(s)) if !s.is_empty() => Ok(Command::GotoCueId(s.clone())),
            _ => Err(RouteError::BadArgs),
        },
        _ => Err(RouteError::Unknown),
    }
}

/// `HH:MM:SS`, whole seconds rounded down.
pub fn hms(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub fn status_messages(s: &Status) -> Vec<Message> {
    let state = match s.state {
        EngineState::Stopped => "stopped",
        EngineState::Playing => "playing",
        EngineState::Paused => "paused",
        EngineState::WaitingAtStart => "waitingAtStart",
        EngineState::WaitingAtEnd => "waitingAtEnd",
    };
    vec![
        Message::new("/mitti/currentCueName", vec![Arg::Str(s.current_name.clone().unwrap_or_default())]),
        Message::new("/mitti/cueTimeLeft", vec![Arg::Str(hms(s.time_left_ms))]),
        Message::new("/cue/state", vec![Arg::Str(state.into())]),
    ]
}

/// One entry of the address list (what an OSC Query answer would show).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddressInfo {
    pub address: &'static str,
    /// `in` = the engine receives it, `out` = the engine sends it back.
    pub direction: &'static str,
    /// OSC type tags of the arguments ("" = none; "f|i" = float or int).
    pub args: &'static str,
    pub doc: &'static str,
    /// `mitti` = a name Mitti documents publicly; `own` = a name of ours.
    pub origin: &'static str,
}

/// Every address `route` understands and every reply `status_messages` sends.
/// `{n}` is a cue number counted from 1; `{target}` is current, next, previous, all or selected.
pub fn address_list() -> Vec<AddressInfo> {
    let a = |address, direction, args, doc, origin| AddressInfo { address, direction, args, doc, origin };
    vec![
        a("/mitti/play", "in", "", "Play (an argument of 0 is ignored)", "mitti"),
        a("/mitti/togglePlay", "in", "i|f", "Play / pause toggle (an argument of 0 is ignored)", "mitti"),
        a("/mitti/{n}/opacity", "in", "f|i", "Opacity 0..1 of cue number n (from 1)", "mitti"),
        a("/mitti/{target}/opacity", "in", "f|i", "Opacity 0..1 of the current / next / previous / all / selected cues", "mitti"),
        a("/cue/pause", "in", "", "Pause", "own"),
        a("/cue/stop", "in", "", "Stop and go back to the first cue", "own"),
        a("/cue/next", "in", "", "Go to the next cue", "own"),
        a("/cue/previous", "in", "", "Go to the previous cue", "own"),
        a("/cue/first", "in", "", "Go to the first cue", "own"),
        a("/cue/last", "in", "", "Go to the last cue", "own"),
        a("/cue/goto", "in", "s", "Go to the cue with this Cue ID", "own"),
        a("/cue/panic", "in", "", "Panic (fade out, as set in the playlist)", "own"),
        a("/mitti/currentCueName", "out", "s", "Name of the current cue", "mitti"),
        a("/mitti/cueTimeLeft", "out", "s", "Time left in the current cue, HH:MM:SS", "mitti"),
        a("/cue/state", "out", "s", "stopped / playing / paused / waitingAtStart / waitingAtEnd", "own"),
    ]
}
