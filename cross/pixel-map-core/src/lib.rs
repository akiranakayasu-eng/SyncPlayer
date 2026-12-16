//! pixel-map-core: from a pixel layout (patch) to DMX slots and sACN / Art-Net packets.
//! Pure functions only: no sockets, no video, no clock.
mod artnet;
mod patch;
mod sacn;

pub use artnet::{build_artnet, ARTNET_MAX_UNIVERSE};
pub use patch::{apply_gamma, pack, ColorOrder, Error, Fixture, Order, Origin, White, WhiteMode};
pub use sacn::{build_sacn, SACN_MAX_UNIVERSE};
