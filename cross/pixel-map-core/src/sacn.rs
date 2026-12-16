use crate::patch::Error;

pub const SACN_MAX_UNIVERSE: u32 = 63999;

/// sACN (ANSI E1.31) data packet: 126 + n bytes. `name` is cut to 63 bytes.
pub fn build_sacn(universe: u32, sequence: u32, slots: &[u8], cid: &[u8; 16], name: &str, priority: u8) -> Result<Vec<u8>, Error> {
    if !(1..=SACN_MAX_UNIVERSE).contains(&universe) { return Err(Error::Universe(universe)); }
    let n = slots.len();
    if n < 1 || n > 512 { return Err(Error::SlotCount(n)); }
    let total = 126 + n;
    let mut b = vec![0u8; total];
    let put16 = |b: &mut Vec<u8>, at: usize, v: u16| { b[at] = (v >> 8) as u8; b[at + 1] = v as u8; };
    put16(&mut b, 0, 0x0010);
    put16(&mut b, 2, 0x0000);
    b[4..16].copy_from_slice(&[0x41, 0x53, 0x43, 0x2d, 0x45, 0x31, 0x2e, 0x31, 0x37, 0, 0, 0]);
    put16(&mut b, 16, 0x7000 | (total - 16) as u16);
    b[18..22].copy_from_slice(&4u32.to_be_bytes());
    b[22..38].copy_from_slice(cid);
    put16(&mut b, 38, 0x7000 | (total - 38) as u16);
    b[40..44].copy_from_slice(&2u32.to_be_bytes());
    let nb = name.as_bytes();
    let nb = &nb[..nb.len().min(63)];
    b[44..44 + nb.len()].copy_from_slice(nb);
    b[108] = priority;
    put16(&mut b, 109, 0);
    b[111] = (sequence & 0xff) as u8;
    b[112] = 0;
    put16(&mut b, 113, universe as u16);
    put16(&mut b, 115, 0x7000 | (total - 115) as u16);
    b[117] = 0x02;
    b[118] = 0xa1;
    put16(&mut b, 119, 0);
    put16(&mut b, 121, 1);
    put16(&mut b, 123, (n + 1) as u16);
    b[125] = 0;
    b[126..].copy_from_slice(slots);
    Ok(b)
}
