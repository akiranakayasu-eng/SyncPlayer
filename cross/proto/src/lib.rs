//! SyncPlayer sync protocol "1" (the one Mac v0.3.7 speaks). See docs/protocol.md.
pub mod clock;
pub mod message;
pub mod cue_msg;
pub mod cue_runtime;
pub mod master_out;
pub mod live_values;
pub mod follower;
pub mod layout;
pub mod workspaces;
pub mod layout_geometry;
pub mod share;
pub mod footage;
pub mod mdns;
pub mod sp2;
pub mod sp2_net;
mod serve_footage;

pub use clock::ClockSync;
pub use cue_msg::{CueCmd, CueQueue};
pub use cue_runtime::{CueAction, CueLayers, CueRuntime};
pub use master_out::MasterOut;
pub use message::{Message, Schedule, BEACON_PORT, CLOCK_PORT};
pub use share::{DeviceInfo, DeviceList, ShowRef, ShowServer, SHOW_PORT};
