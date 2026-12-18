//! Live values (`k:"lv"`, docs/design/live-values.md): the latest value of a few targets, sent often and never
//! repeated. Pure: the caller passes the time. Vectors: docs/design/live-vectors.json.

use std::collections::HashMap;

/// A value older than this (seconds, by the sender's clock converted to ours) is dropped.
pub const STALE_S: f64 = 0.25;
/// After this long without an update a value is treated as expired and eases back to its base.
pub const TTL_S: f64 = 0.5;
/// How long the return to the base takes.
pub const RETURN_S: f64 = 0.5;
/// A message with more targets than this is dropped whole.
pub const MAX_TARGETS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// `seq` is not above the latest accepted one.
    Old,
    /// `t` is more than `STALE_S` in the past.
    Stale,
    TooMany,
}

#[derive(Debug, Clone, Default)]
pub struct LiveValues {
    last_seq: Option<u64>,
    targets: HashMap<String, (f64, f64)>, // name -> (value, local time of the last update)
}

/// Targets this version knows: `cue:<Cue ID>.opacity` with a non-empty id.
pub fn known_target(name: &str) -> bool {
    name.strip_prefix("cue:")
        .and_then(|r| r.strip_suffix(".opacity"))
        .is_some_and(|id| !id.is_empty())
}

impl LiveValues {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call when the followed master changes.
    pub fn clear(&mut self) {
        self.last_seq = None;
        self.targets.clear();
    }

    /// Call when a layer goes: its target goes with it.
    pub fn forget(&mut self, target: &str) {
        self.targets.remove(target);
    }

    pub fn len(&self) -> usize {
        self.targets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// A message arrived at local time `now`; `t` = the sender's time of making it; `offset` = master clock − local clock.
    /// The caller has already checked `mid`. Unknown targets and non-finite values are skipped; the rest are clamped to 0–1.
    pub fn offer(&mut self, seq: u64, t: f64, values: &[(String, f64)], now: f64, offset: f64) -> Result<(), Refused> {
        if self.last_seq.is_some_and(|l| seq <= l) {
            return Err(Refused::Old);
        }
        if now - (t - offset) > STALE_S {
            return Err(Refused::Stale);
        }
        if values.len() > MAX_TARGETS {
            return Err(Refused::TooMany);
        }
        self.last_seq = Some(seq);
        for (name, v) in values {
            if known_target(name) && v.is_finite() {
                self.targets.insert(name.clone(), (v.clamp(0.0, 1.0), now));
            }
        }
        Ok(())
    }

    /// The value to draw `target` with at local time `now`, given its `base` (what the cue itself set).
    /// None = no live value (draw the base). Fresh = the value; after `TTL_S` it eases linearly to `base` over `RETURN_S`.
    pub fn value_at(&self, target: &str, now: f64, base: f64) -> Option<f64> {
        let (v, at) = *self.targets.get(target)?;
        let idle = now - at - TTL_S;
        if idle <= 0.0 {
            return Some(v);
        }
        if idle >= RETURN_S {
            return None;
        }
        Some(v + (base - v) * (idle / RETURN_S))
    }
}
