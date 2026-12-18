//! What a protocol-1 master sends (docs/protocol.md "Master side"): the beacon, the pong for a clock ping,
//! and the repeats of timed cue commands (`cq`). Pure: the caller passes the time and does the UDP.
//! Vectors: docs/design/master-out-vectors.json (tools/gen-master-out-vectors.py).

use crate::cue_msg::CueCmd;
use crate::message::{Message, Schedule};

/// A beacon at least this many seconds after the previous one.
pub const BEACON_EVERY_S: f64 = 0.2;
/// Every cue command is sent this many times, this far apart, with the same `seq`.
pub const CQ_REPEATS: u32 = 5;
pub const CQ_GAP_S: f64 = 0.1;
/// A command should be sent at least this far ahead of its `at` so every copy arrives in time.
pub const MIN_LEAD_S: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub seq: u64,
    /// True when `at` is absent or less than `MIN_LEAD_S` ahead: the last copies may arrive late.
    pub short_lead: bool,
}

#[derive(Debug, Clone)]
struct Repeat {
    seq: u64,
    cmd: CueCmd,
    next: f64,
    left: u32,
}

/// The state of one master. All messages go the beacon route (broadcast and the `--to` addresses).
#[derive(Debug, Clone)]
pub struct MasterOut {
    mid: String,
    since: f64,
    name: Option<String>,
    ver: Option<String>,
    seq: u64,
    next_beacon: Option<f64>,
    repeats: Vec<Repeat>,
}

impl MasterOut {
    /// `since` = the wall-clock time this master took over (the newest master wins).
    pub fn new(mid: &str, since: f64, name: Option<&str>, ver: Option<&str>) -> Self {
        MasterOut {
            mid: mid.into(),
            since,
            name: name.map(String::from),
            ver: ver.map(String::from),
            seq: 0,
            next_beacon: None,
            repeats: Vec::new(),
        }
    }

    /// The highest `seq` sent so far (0 = none).
    pub fn last_seq(&self) -> u64 {
        self.seq
    }

    /// The beacon: a stopped schedule (followers drop a beacon without `s`), `mid`, `since`, `name`, `ver`, and
    /// `cs` once a command has been sent. Never carries the show's timeline.
    pub fn beacon(&self) -> Message {
        let mut m = Message::new("b");
        m.s = Some(Schedule { epoch: 0, playing: false, anchor_host: 0.0, anchor_media: 0.0, cycle: None });
        m.mid = Some(self.mid.clone());
        m.since = Some(self.since);
        m.name = self.name.clone();
        m.ver = self.ver.clone();
        if self.seq > 0 {
            m.cs = Some(self.seq);
        }
        m
    }

    /// The reply to a follower's clock ping: `t2` = master receive time, `t3` = master send time (master clock).
    /// None when the message is not a ping with an `id` and `t1`.
    pub fn pong(ping: &Message, t2: f64, t3: f64) -> Option<Message> {
        if ping.k != "p" {
            return None;
        }
        let (id, t1) = (ping.id?, ping.t1?);
        let mut m = Message::new("q");
        m.id = Some(id);
        m.t1 = Some(t1);
        m.t2 = Some(t2);
        m.t3 = Some(t3);
        Some(m)
    }

    /// Queue a command at master time `now`; its first copy goes out at the next `poll(now)`.
    pub fn send_cmd(&mut self, cmd: CueCmd, now: f64) -> Sent {
        self.seq += 1;
        let short_lead = cmd.at.is_none_or(|at| at - now < MIN_LEAD_S);
        self.repeats.push(Repeat { seq: self.seq, cmd, next: now, left: CQ_REPEATS });
        Sent { seq: self.seq, short_lead }
    }

    /// What to send at master time `now`, in order: the beacon when it is due, then one copy of each command whose
    /// next copy is due (oldest first). Call it often (every 0.05 s is enough).
    pub fn poll(&mut self, now: f64) -> Vec<Message> {
        let mut out = Vec::new();
        if self.next_beacon.is_none_or(|t| now >= t) {
            out.push(self.beacon());
            self.next_beacon = Some(now + BEACON_EVERY_S);
        }
        for r in &mut self.repeats {
            if r.left > 0 && now >= r.next {
                let mut m = Message::new("cq");
                m.mid = Some(self.mid.clone());
                m.seq = Some(r.seq);
                m.cmd = Some(r.cmd.clone());
                out.push(m);
                r.left -= 1;
                r.next += CQ_GAP_S;
            }
        }
        self.repeats.retain(|r| r.left > 0);
        out
    }

    /// Commands still being repeated.
    pub fn repeating(&self) -> usize {
        self.repeats.len()
    }
}
