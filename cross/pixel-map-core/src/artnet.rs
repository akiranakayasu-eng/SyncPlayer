use crate::patch::Error;

pub const ARTNET_MAX_UNIVERSE: u32 = 32767;

/// ArtDmx packet (OpDmx 0x5000, ProtVer 14). Data length is rounded up to an even number.
pub fn build_artnet(universe: u32, sequence: u32, slots: &[u8]) -> Result<Vec<u8>, Error> {
    if universe > ARTNET_MAX_UNIVERSE { return Err(Error::Universe(universe)); }
    if slots.is_empty() || slots.len() > 512 { return Err(Error::SlotCount(slots.len())); }
    let n = slots.len() + slots.len() % 2;
    let mut b = vec![0u8; 18 + n];
    b[..8].copy_from_slice(b"Art-Net\0");
    b[9] = 0x50;
    b[11] = 14;
    b[12] = (sequence & 0xff) as u8;
    b[14] = (universe & 0xff) as u8;
    b[15] = ((universe >> 8) & 0x7f) as u8;
    b[16] = ((n >> 8) & 0xff) as u8;
    b[17] = (n & 0xff) as u8;
    b[18..18 + slots.len()].copy_from_slice(slots);
    Ok(b)
}
