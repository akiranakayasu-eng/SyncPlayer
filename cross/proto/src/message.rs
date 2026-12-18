use serde::{Deserialize, Serialize};

pub const BEACON_PORT: u16 = 47800;
pub const CLOCK_PORT: u16 = 47801;
/// Protocol version this crate implements (v0.3.7 of the Mac app = protocol 1).
pub const PROTOCOL: u32 = 1;

/// The show state the master announces. Seconds are f64; times are on the master's host clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub epoch: i64,
    pub playing: bool,
    pub anchor_host: f64,
    pub anchor_media: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<f64>,
}

/// One datagram (JSON). Every field except `k` is optional; unknown fields are ignored on read,
/// and absent ones are left out on write (as Swift's JSONEncoder does).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub k: String, // "b" beacon, "p" ping, "q" pong
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<Schedule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t3: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ident: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ver: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub err: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    /// Ping: the seat was chosen (remembered, or given at launch); false = only the first seat taken
    /// as a default, so the master may move this machine. Absent for a show with one seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sc: Option<bool>,
    /// Device kind on pings: "mac" / "win" / "ios" / "linux" (Mac master's Seat Map shows it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    /// Beacon: the master's show, to fetch on `sh.port` (docs/protocol.md "Show sharing").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sh: Option<crate::share::ShowRef>,
    /// Beacon: the TCP port that answers `GET /devices` (docs/protocol.md "Device list").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dv: Option<u16>,
    /// Beacon: seats the master gave to machines (machine name → seat name); a machine named here
    /// switches to that seat (Seat Map, 2026-12-04).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sa: Option<std::collections::BTreeMap<String, String>>,
    /// Beacon: `[seat name, screen id]` the master is editing while it looks at another seat; the
    /// machine of that seat selects that screen too (Mac #190, 2026-12-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub se: Option<Vec<String>>,
    /// Ping / presence: how many screens the machine plays; 1 = a one-screen device (Pi box, iOS) (2026-12-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screens: Option<i64>,
    /// Beacon: the screen a one-screen machine plays (machine name -> screen id) (2026-12-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ss: Option<std::collections::BTreeMap<String, String>>,
    /// Ping: `[nonce, op, seat name, argument]`, a follower asks the master to change the show's seats/screens (2026-12-06).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rq: Option<Vec<String>>,
    /// Ping: `[machine name, seat name]`, a follower asks the master to move a machine to a seat (2026-12-06).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mv: Option<Vec<String>>,
    /// Ping: the screen id a one-screen machine plays now (2026-12-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scr: Option<String>,
    /// Ping: `[layer id, clip id]` the user picked on a one-screen device (2026-12-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lk: Option<Vec<String>>,
    /// `cq` (cue command): per-master increasing number, repeats carry the same one (docs/protocol.md "Cue commands").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    /// `cq`: the command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cmd: Option<crate::cue_msg::CueCmd>,
    /// Beacon: the highest `cq` seq the master has sent (a node that lacks one in between knows it missed it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cs: Option<u64>,
    /// `lv` (live values, docs/design/live-values.md): target name -> value; `seq` orders them, `t` is the sender's time of making it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<std::collections::BTreeMap<String, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<f64>,
}

impl Message {
    pub fn new(k: &str) -> Self {
        Message { k: k.to_string(), ..Default::default() }
    }
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
    pub fn decode(d: &[u8]) -> Option<Message> {
        serde_json::from_slice(d).ok()
    }
}

impl Schedule {
    /// Timeline position (not wrapped) at local time `h`, given offset = master clock - local clock.
    /// Same formula as Mac v0.3.7 Transport.timeline.
    pub fn timeline(&self, local: f64, offset: f64) -> f64 {
        if !self.playing {
            return self.anchor_media;
        }
        self.anchor_media + (local + offset - self.anchor_host).max(0.0)
    }

    /// Position inside one clip of length `len` (> 0): wrapped by the common loop `cycle` when
    /// the master sets one (a clip shorter than the cycle holds its last frame), else by `len`.
    pub fn clip_position(&self, timeline: f64, len: f64) -> f64 {
        match self.cycle {
            Some(c) if c > 0.0 => {
                let t = timeline.rem_euclid(c);
                t.min(len)
            }
            _ => timeline.rem_euclid(len),
        }
    }
}
