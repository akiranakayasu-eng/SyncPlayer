//! Timed cue commands (`k:"cq"`), docs/protocol.md "Cue commands". Pure: no sockets, no clock reads.
//! A master (SyncCue) sends a command with a start time `at` in its own host seconds; a node turns it
//! into local time with the clock offset and runs it then. Vectors: docs/design/cue-vectors.json.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Seconds of the future a command may be queued for; further ahead is refused.
pub const MAX_LEAD_S: f64 = 30.0;
/// How late (s) a command may arrive and still run; later is refused (and the node should warn).
pub const MAX_LATE_S: f64 = 2.0;
/// Commands waiting for their time.
pub const MAX_PENDING: usize = 256;
/// Sequence numbers remembered for dropping repeats.
pub const SEEN_KEEP: usize = 128;

/// The command inside a `cq` message. `c` is one of: `start`, `stop`, `fade`, `pause`, `resume`,
/// `panic`, `opacity`. Unknown `c` is read but never run (a newer master, an older node).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CueCmd {
    pub c: String,
    /// Master host seconds to run it at; absent = now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub in_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sp: Option<f64>,
    /// `fade`: the cue it fades to (`cue` is the one it fades from).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<f64>,
    /// `opacity`: the new value 0–1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<f64>,
    /// `panic`: what to do ("stop" / "pause" / "black").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pa: Option<String>,
    /// `start`: play the clip's sound too (absent = silent; the sound follows the layer's opacity).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub au: Option<bool>,
    /// Seats it is for; absent = every node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tg: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Duplicate,
    NotForMe,
    TooFar,
    TooLate,
    Full,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Due {
    pub seq: u64,
    pub cmd: CueCmd,
    /// How many seconds past its time it is run (0 when on time). A `start` seeks ahead by this much.
    pub late_s: f64,
}

#[derive(Debug, Clone)]
struct Pending {
    seq: u64,
    due: f64,
    cmd: CueCmd,
}

/// The node's queue of timed commands. Make a new one (or `clear`) when the followed master changes.
#[derive(Debug, Clone, Default)]
pub struct CueQueue {
    seen: VecDeque<u64>,
    pending: Vec<Pending>,
}

impl CueQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.seen.clear();
        self.pending.clear();
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// A `cq` message arrived at local time `now`; `offset` = master clock − local clock.
    pub fn offer(&mut self, seq: u64, cmd: CueCmd, now: f64, offset: f64, my_seat: Option<&str>) -> Result<(), Refused> {
        if self.seen.contains(&seq) {
            return Err(Refused::Duplicate);
        }
        if let Some(tg) = &cmd.tg {
            if !my_seat.is_some_and(|s| tg.iter().any(|t| t == s)) {
                return Err(Refused::NotForMe);
            }
        }
        let due = cmd.at.map_or(now, |at| at - offset);
        let lead = due - now;
        if lead > MAX_LEAD_S {
            return Err(Refused::TooFar);
        }
        if lead < -MAX_LATE_S {
            return Err(Refused::TooLate);
        }
        if self.pending.len() >= MAX_PENDING {
            return Err(Refused::Full);
        }
        self.seen.push_back(seq);
        while self.seen.len() > SEEN_KEEP {
            self.seen.pop_front();
        }
        self.pending.push(Pending { seq, due, cmd });
        Ok(())
    }

    /// Commands whose time has come at local time `now`, in order of time then `seq`.
    pub fn take_due(&mut self, now: f64) -> Vec<Due> {
        let mut out: Vec<Pending> = Vec::new();
        let mut keep = Vec::new();
        for p in self.pending.drain(..) {
            if p.due <= now { out.push(p) } else { keep.push(p) }
        }
        self.pending = keep;
        out.sort_by(|a, b| a.due.partial_cmp(&b.due).unwrap_or(std::cmp::Ordering::Equal).then(a.seq.cmp(&b.seq)));
        out.into_iter().map(|p| Due { seq: p.seq, late_s: (now - p.due).max(0.0), cmd: p.cmd }).collect()
    }
}
