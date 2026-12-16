//! stage-core: pure coordinate math for mapping surfaces on a Stage.
//!
//! Stage = unit square, x right, y down. A surface's (u, v) is also the unit square, (0,0) = top-left.
//! Formulas follow SyncMapper stage 1 (`Model.swift`), rewritten here.
mod homography;
mod model;

pub use homography::Homography;
pub use model::{Error, Screen, Surface, P2};
