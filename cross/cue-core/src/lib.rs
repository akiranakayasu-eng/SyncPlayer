//! cue-core: pure cue-playout logic shared by apps. Time is always passed in; nothing here reads a clock.
//!
//! # Units
//! - Every time inside cue-core is **whole milliseconds** (`u64`): `now_ms`, `at_ms`, `in_ms`, `out_ms`,
//!   `clip_duration_ms`, `duration_ms`, `Status::position_ms`, `Status::time_left_ms`.
//! - The cue message `cq` of the SyncPlayer protocol carries `at` as **seconds** (`f64`). Convert with
//!   [`ms_from_secs`] / [`secs_from_ms`]. A JavaScript caller may pass milliseconds as a `Number`; it is exact
//!   up to 2^53 ms (about 285,000 years), so rounding is the only care: use `ms_from_secs`.
//! - Opacity and volume are `0.0..=1.0`; speed is a factor (`1.0` = normal).
//!
//! # JSON
//! `Playlist`, `Cue`, `Command`, `Event`, `Status` and `Target` all derive serde. Enums use serde's default
//! (externally tagged) form: a unit variant is a string (`"Play"`), a variant with fields is an object
//! (`{"GotoCue":"c2"}`, `{"SetOpacity":{"target":"Current","value":0.5}}`,
//! `{"StartCue":{"cue":"c1","at_ms":1000}}`). The form is pinned by tests.
pub mod engine;
pub mod model;
pub mod osc;
pub mod router;

pub use engine::{Command, Engine, EngineState, Event, PanicAction, Status, Target};
pub use model::{Cue, Playlist, PlaylistError, Transition, TransitionKind};
pub use osc::{Arg, Message, OscError};
pub use router::{address_list, AddressInfo, RouteError};

/// Seconds (as in `cq.at`) to whole milliseconds, rounded to the nearest; negative or NaN gives 0.
pub fn ms_from_secs(secs: f64) -> u64 {
    if secs.is_finite() && secs > 0.0 {
        (secs * 1000.0).round() as u64
    } else {
        0
    }
}

/// Milliseconds to seconds (for `cq.at`).
pub fn secs_from_ms(ms: u64) -> f64 {
    ms as f64 / 1000.0
}
