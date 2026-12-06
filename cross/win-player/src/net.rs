//! Where the master's beacons are broadcast: each real adapter's subnet (the Mac sends to one
//! address, `--broadcast`; 255.255.255.255 alone leaves a Windows PC by one adapter only, which may
//! not be the exhibition's network). VPN and virtual adapters are left out.
use std::net::Ipv4Addr;

/// --no-broadcast / --broadcast ADDR / neither.
#[derive(Debug, Clone, PartialEq)]
pub enum Broadcast { Off, To(Ipv4Addr), Adapters }

/// An IPv4 address of this PC, as Windows tells it.
#[derive(Debug, Clone)]
pub struct Adapter { pub ip: Ipv4Addr, pub mask: Ipv4Addr, pub kind: u32, pub name: String }

const ETHERNET: u32 = 6;
const WIFI: u32 = 71;
/// Words in the names of adapters that lead nowhere near the exhibition.
const VIRTUAL: &[&str] = &["virtual", "vmware", "virtualbox", "hyper-v", "tailscale", "wireguard", "wintun", "tap-", "vpn", "loopback", "bluetooth"];

/// The subnet broadcast address of each wired or wireless adapter. A /31 or /32 (a tunnel) has none.
pub fn subnet_broadcasts(adapters: &[Adapter]) -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = adapters.iter().filter(|a| {
        let name = a.name.to_lowercase();
        (a.kind == ETHERNET || a.kind == WIFI) && !a.ip.is_unspecified() && !a.ip.is_loopback()
            && u32::from(a.mask).count_ones() < 31 && !a.mask.is_unspecified() && !VIRTUAL.iter().any(|w| name.contains(w))
    }).map(|a| Ipv4Addr::from(u32::from(a.ip) | !u32::from(a.mask))).collect();
    out.sort();
    out.dedup();
    out
}

impl Broadcast {
    /// The addresses to send to now. With no adapter found, the all-ones address.
    pub fn targets(&self) -> Vec<Ipv4Addr> {
        match self {
            Broadcast::Off => vec![],
            Broadcast::To(a) => vec![*a],
            Broadcast::Adapters => {
                let found = subnet_broadcasts(&adapters());
                if found.is_empty() { vec![Ipv4Addr::BROADCAST] } else { found }
            }
        }
    }
}

#[repr(C)]
struct AddrRow { addr: u32, index: u32, mask: u32, broadcast_flag: u32, reassembly: u32, unused: u16, kind: u16 }

#[repr(C)]
struct IfRow {
    name: [u16; 256],
    index: u32, kind: u32, mtu: u32, speed: u32, physical_len: u32,
    physical: [u8; 8],
    counters: [u32; 15],
    description_len: u32,
    description: [u8; 256],
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetIpAddrTable(table: *mut u8, size: *mut u32, order: i32) -> u32;
    fn GetIfEntry(row: *mut IfRow) -> u32;
}

/// This PC's IPv4 addresses with their adapters' kind and description.
pub fn adapters() -> Vec<Adapter> {
    let mut size = 0u32;
    unsafe { GetIpAddrTable(std::ptr::null_mut(), &mut size, 0) };
    if size == 0 { return vec![]; }
    // u32 units, so the rows are aligned
    let mut buf = vec![0u32; (size as usize).div_ceil(4) + 64];
    size = (buf.len() * 4) as u32;
    if unsafe { GetIpAddrTable(buf.as_mut_ptr().cast(), &mut size, 0) } != 0 { return vec![]; }
    let count = (buf[0] as usize).min((buf.len() * 4 - 4) / std::mem::size_of::<AddrRow>());
    (0..count).filter_map(|k| {
        // the table is a count followed by the rows
        let row: AddrRow = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<u8>().add(4 + k * std::mem::size_of::<AddrRow>()).cast()) };
        let mut info: Box<IfRow> = Box::new(unsafe { std::mem::zeroed() });
        info.index = row.index;
        if unsafe { GetIfEntry(&mut *info) } != 0 { return None; }
        let len = (info.description_len as usize).min(256);
        let name = String::from_utf8_lossy(&info.description[..len]).trim_end_matches('\0').to_string();
        // the addresses are in network order, as they lie in memory
        Some(Adapter { ip: Ipv4Addr::from(row.addr.to_ne_bytes()), mask: Ipv4Addr::from(row.mask.to_ne_bytes()), kind: info.kind, name })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(ip: [u8; 4], mask: [u8; 4], kind: u32, name: &str) -> Adapter { Adapter { ip: ip.into(), mask: mask.into(), kind, name: name.into() } }

    #[test]
    fn each_real_adapters_subnet_is_taken_and_tunnels_and_virtual_ones_are_not() {
        let all = [a([192, 168, 1, 23], [255, 255, 255, 0], ETHERNET, "Realtek PCIe GbE"), a([10, 1, 130, 5], [255, 255, 252, 0], WIFI, "Intel(R) Wi-Fi 6 AX201"),
            a([100, 101, 2, 3], [255, 255, 255, 255], 53, "Tailscale Tunnel"), a([172, 20, 0, 1], [255, 255, 240, 0], ETHERNET, "Hyper-V Virtual Ethernet Adapter"),
            a([192, 168, 56, 1], [255, 255, 255, 0], ETHERNET, "VirtualBox Host-Only Ethernet Adapter"), a([127, 0, 0, 1], [255, 0, 0, 0], 24, "Software Loopback Interface 1"),
            a([0, 0, 0, 0], [0, 0, 0, 0], ETHERNET, "unplugged")];
        assert_eq!(subnet_broadcasts(&all), [Ipv4Addr::new(10, 1, 131, 255), Ipv4Addr::new(192, 168, 1, 255)]);
        assert_eq!(Broadcast::To(Ipv4Addr::new(192, 168, 9, 255)).targets(), [Ipv4Addr::new(192, 168, 9, 255)]);
        assert!(Broadcast::Off.targets().is_empty());
    }

    /// Asks this PC (reads only): every address comes back with a name, the loopback among them.
    #[test]
    fn this_pcs_adapters_are_read() {
        let all = adapters();
        assert!(all.iter().any(|a| a.ip.is_loopback()), "{all:?}");
        assert!(all.iter().all(|a| !a.name.is_empty()), "{all:?}");
        assert!(!Broadcast::Adapters.targets().is_empty());
        println!("{all:?}\n{:?}", subnet_broadcasts(&all));
    }
}

/// Protocol 2 (docs/design/sync-onoff-passphrase.md §4): one signing Sender per socket, so each socket's counter only goes up.
pub mod room {
    use std::sync::LazyLock;
    use syncplayer_proto::sp2_net::Sender;
    /// The follower's clock socket (pings to the master).
    pub static CLOCK: LazyLock<Sender> = LazyLock::new(Sender::new);
    /// The master's socket (beacons and clock answers).
    pub static MASTER: LazyLock<Sender> = LazyLock::new(Sender::new);
    /// The presence socket (`h`).
    pub static PRESENCE: LazyLock<Sender> = LazyLock::new(Sender::new);
    /// The one-shot network probe.
    pub static PROBE: LazyLock<Sender> = LazyLock::new(Sender::new);
}
