use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionKind {
    Dissolve,
    Cut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration_ms: u32,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// Unique id of this cue inside the playlist (not the clip id).
    pub id: String,
    /// Short operator id (at most 6 characters, unique). Optional.
    #[serde(default)]
    pub cue_id: Option<String>,
    #[serde(default)]
    pub name: String,
    /// The clip this cue plays.
    pub clip: String,
    /// Length of the whole clip in ms, filled in by the host from the media.
    #[serde(default)]
    pub clip_duration_ms: u64,
    #[serde(default)]
    pub color: Option<u8>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub in_ms: u64,
    #[serde(default)]
    pub out_ms: Option<u64>,
    #[serde(default = "one")]
    pub speed: f64,
    #[serde(default)]
    pub pause_at_start: bool,
    #[serde(default)]
    pub pause_at_end: bool,
    #[serde(default)]
    pub fade_in_ms: u32,
    #[serde(default)]
    pub fade_out_ms: u32,
    #[serde(default)]
    pub loop_cue: bool,
    /// None means loop forever (when `loop_cue` is on).
    #[serde(default)]
    pub play_count: Option<u32>,
    #[serde(default)]
    pub transition: Option<Transition>,
    /// `Cue.id` to jump to at the end.
    #[serde(default)]
    pub goto: Option<String>,
    #[serde(default = "one")]
    pub opacity: f64,
    #[serde(default = "one")]
    pub volume: f64,
}

impl Cue {
    pub fn new(id: &str, clip: &str, clip_duration_ms: u64) -> Cue {
        Cue {
            id: id.into(),
            cue_id: None,
            name: id.into(),
            clip: clip.into(),
            clip_duration_ms,
            color: None,
            notes: String::new(),
            in_ms: 0,
            out_ms: None,
            speed: 1.0,
            pause_at_start: false,
            pause_at_end: false,
            fade_in_ms: 0,
            fade_out_ms: 0,
            loop_cue: false,
            play_count: None,
            transition: None,
            goto: None,
            opacity: 1.0,
            volume: 1.0,
        }
    }

    /// Play time of one pass in ms (range divided by speed).
    pub fn len_ms(&self) -> u64 {
        let out = self.out_ms.unwrap_or(self.clip_duration_ms);
        let span = out.saturating_sub(self.in_ms) as f64;
        let sp = if self.speed > 0.0 { self.speed } else { 1.0 };
        (span / sp).round() as u64
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub version: u32,
    #[serde(default)]
    pub cues: Vec<Cue>,
    pub fps: f64,
    #[serde(default)]
    pub loop_playlist: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistError {
    DuplicateId(String),
    DuplicateCueId(String),
    CueIdTooLong(String),
    UnknownGoto { cue: String, goto: String },
}

impl Playlist {
    pub fn new(cues: Vec<Cue>) -> Playlist {
        Playlist { version: 1, cues, fps: 30.0, loop_playlist: false }
    }

    pub fn validate(&self) -> Result<(), PlaylistError> {
        let mut ids = HashSet::new();
        let mut cids = HashSet::new();
        for c in &self.cues {
            if !ids.insert(c.id.clone()) {
                return Err(PlaylistError::DuplicateId(c.id.clone()));
            }
            if let Some(ci) = &c.cue_id {
                if ci.chars().count() > 6 {
                    return Err(PlaylistError::CueIdTooLong(ci.clone()));
                }
                if !cids.insert(ci.clone()) {
                    return Err(PlaylistError::DuplicateCueId(ci.clone()));
                }
            }
        }
        for c in &self.cues {
            if let Some(g) = &c.goto {
                if !ids.contains(g) {
                    return Err(PlaylistError::UnknownGoto { cue: c.id.clone(), goto: g.clone() });
                }
            }
        }
        Ok(())
    }

    /// Cues are gapless: the whole playlist is the sum of one pass of each cue.
    pub fn total_duration(&self) -> u64 {
        self.cues.iter().map(|c| c.len_ms()).sum()
    }

    /// Start time of the cue at `index` in the gapless timeline.
    pub fn time_at(&self, index: usize) -> u64 {
        self.cues.iter().take(index).map(|c| c.len_ms()).sum()
    }
}
