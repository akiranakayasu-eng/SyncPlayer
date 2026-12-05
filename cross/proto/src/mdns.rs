//! Just enough mDNS to list the machines that say they are here over Bonjour (docs/protocol.md
//! "Presence over Bonjour"): an iPhone or iPad cannot broadcast `h`, so it advertises
//! `_syncplayer-here._udp.local` with the `h` fields in its TXT record.
//!
//! A "legacy unicast" query (sent from a port that is not 5353 to 224.0.0.251:5353) is answered by
//! unicast to the asking port, so no multicast group has to be joined and no other program's 5353 is
//! touched. Only reading: this never advertises anything.
use std::collections::BTreeMap;

pub const MDNS_ADDR: [u8; 4] = [224, 0, 0, 251];
pub const MDNS_PORT: u16 = 5353;
/// The presence service type (no trailing dot).
pub const PRESENCE_SERVICE: &str = "_syncplayer-here._udp.local";

const PTR: u16 = 12;
const TXT: u16 = 16;

/// One advertised machine: its instance name, its TXT keys and the record's time to live (0 = it is leaving).
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub instance: String,
    pub txt: BTreeMap<String, String>,
    pub ttl: u32,
}

fn put_name(out: &mut Vec<u8>, name: &str) {
    for label in name.trim_end_matches('.').split('.') {
        let b = label.as_bytes();
        out.push(b.len().min(63) as u8);
        out.extend_from_slice(&b[..b.len().min(63)]);
    }
    out.push(0);
}

/// A query for the PTR records of `service` (e.g. PRESENCE_SERVICE).
pub fn query(service: &str) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];   // id 0, flags 0, one question
    put_name(&mut q, service);
    q.extend_from_slice(&PTR.to_be_bytes());
    q.extend_from_slice(&1u16.to_be_bytes());               // class IN
    q
}

/// Reads a (possibly compressed) name at `pos`; returns it and the position after it.
fn read_name(p: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = vec![];
    let mut end = None;
    let mut jumps = 0;
    loop {
        let len = *p.get(pos)? as usize;
        if len == 0 { pos += 1; break; }
        if len & 0xC0 == 0xC0 {
            let to = ((len & 0x3F) << 8) | *p.get(pos + 1)? as usize;
            if end.is_none() { end = Some(pos + 2); }
            jumps += 1;
            if jumps > 20 || to >= p.len() { return None; }
            pos = to;
            continue;
        }
        if len > 63 { return None; }
        let b = p.get(pos + 1..pos + 1 + len)?;
        labels.push(String::from_utf8_lossy(b).into_owned());
        pos += 1 + len;
        if labels.len() > 64 { return None; }
    }
    Some((labels.join("."), end.unwrap_or(pos)))
}

fn u16_at(p: &[u8], i: usize) -> Option<u16> { Some(u16::from_be_bytes([*p.get(i)?, *p.get(i + 1)?])) }
fn u32_at(p: &[u8], i: usize) -> Option<u32> { Some(u32::from_be_bytes([*p.get(i)?, *p.get(i + 1)?, *p.get(i + 2)?, *p.get(i + 3)?])) }

/// The machines of `service` in an mDNS answer: every PTR to an instance, with that instance's TXT keys
/// (from the answers or the additional records). Anything malformed gives what was read before it.
pub fn parse(p: &[u8], service: &str) -> Vec<Found> {
    let service = service.trim_end_matches('.').to_ascii_lowercase();
    let mut ptrs: Vec<(String, u32)> = vec![];
    let mut txts: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let (Some(qd), Some(an), Some(ns), Some(ar)) = (u16_at(p, 4), u16_at(p, 6), u16_at(p, 8), u16_at(p, 10)) else { return vec![] };
    if u16_at(p, 2).unwrap_or(0) & 0x8000 == 0 { return vec![]; }   // not a response
    let mut pos = 12;
    for _ in 0..qd {
        let Some((_, after)) = read_name(p, pos) else { return vec![] };
        pos = after + 4;
    }
    for _ in 0..(an as usize + ns as usize + ar as usize) {
        let Some((name, after)) = read_name(p, pos) else { break };
        let (Some(kind), Some(ttl), Some(len)) = (u16_at(p, after), u32_at(p, after + 4), u16_at(p, after + 8)) else { break };
        let data = after + 10;
        let next = data + len as usize;
        if next > p.len() { break; }
        match kind {
            PTR if name.to_ascii_lowercase() == service => {
                if let Some((target, _)) = read_name(p, data) { ptrs.push((target, ttl)); }
            }
            TXT => {
                let mut keys = BTreeMap::new();
                let mut i = data;
                while i < next {
                    let l = p[i] as usize;
                    if i + 1 + l > next { break; }
                    let s = String::from_utf8_lossy(&p[i + 1..i + 1 + l]).into_owned();
                    if let Some((k, v)) = s.split_once('=') { keys.insert(k.to_ascii_lowercase(), v.to_string()); }
                    else if !s.is_empty() { keys.insert(s.to_ascii_lowercase(), String::new()); }
                    i += 1 + l;
                }
                txts.insert(name.to_ascii_lowercase(), keys);
            }
            _ => {}
        }
        pos = next;
    }
    ptrs.into_iter().map(|(instance, ttl)| {
        let txt = txts.get(&instance.to_ascii_lowercase()).cloned().unwrap_or_default();
        Found { instance, txt, ttl }
    }).collect()
}

/// The machine name of a found instance: TXT `n`, else the instance label before the service type.
pub fn machine_name(f: &Found) -> String {
    f.txt.get("n").filter(|n| !n.is_empty()).cloned()
        .unwrap_or_else(|| f.instance.split("._").next().unwrap_or(&f.instance).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rr(out: &mut Vec<u8>, name: &[u8], kind: u16, ttl: u32, data: &[u8]) {
        out.extend_from_slice(name);
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&0x8001u16.to_be_bytes());   // IN, cache flush
        out.extend_from_slice(&ttl.to_be_bytes());
        out.extend_from_slice(&(data.len() as u16).to_be_bytes());
        out.extend_from_slice(data);
    }

    fn txt(items: &[&str]) -> Vec<u8> {
        let mut v = vec![];
        for s in items { v.push(s.len() as u8); v.extend_from_slice(s.as_bytes()); }
        v
    }

    /// An answer like mDNSResponder's: PTR in the answers, TXT in the additionals, names compressed.
    fn answer(ttl: u32) -> Vec<u8> {
        let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 1];
        let service_at = p.len() as u16;
        let mut svc = vec![];
        put_name(&mut svc, PRESENCE_SERVICE);
        // PTR: _syncplayer-here._udp.local -> "iPad mini" + pointer to the service name
        let mut target = vec![9];
        target.extend_from_slice(b"iPad mini");
        target.extend_from_slice(&(0xC000 | service_at).to_be_bytes());
        rr(&mut p, &svc, PTR, ttl, &target);
        // the instance name is at the start of the PTR's data: 12 + svc + 10
        let instance_at = (12 + svc.len() + 10) as u16;
        rr(&mut p, &(0xC000 | instance_at).to_be_bytes(), TXT, 4500, &txt(&["n=iPad mini", "os=ios", "ver=0.3.0-ios", "seat=B", "sc=1", "screens=1"]));
        p
    }

    #[test]
    fn a_query_asks_for_the_presence_ptr() {
        let q = query(PRESENCE_SERVICE);
        assert_eq!(&q[..12], &[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(read_name(&q, 12).unwrap().0, PRESENCE_SERVICE);
        assert_eq!(&q[q.len() - 4..], &[0, 12, 0, 1]);
    }

    #[test]
    fn an_answer_gives_the_machine_with_its_txt() {
        let f = parse(&answer(120), PRESENCE_SERVICE);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].instance, "iPad mini._syncplayer-here._udp.local");
        assert_eq!(f[0].ttl, 120);
        assert_eq!(f[0].txt.get("os").map(String::as_str), Some("ios"));
        assert_eq!(f[0].txt.get("seat").map(String::as_str), Some("B"));
        assert_eq!(f[0].txt.get("sc").map(String::as_str), Some("1"));
        assert_eq!(machine_name(&f[0]), "iPad mini");
        // a goodbye has ttl 0
        assert_eq!(parse(&answer(0), PRESENCE_SERVICE)[0].ttl, 0);
    }

    #[test]
    fn other_services_queries_and_broken_packets_give_nothing() {
        assert!(parse(&answer(120), "_other._udp.local").is_empty());
        assert!(parse(&query(PRESENCE_SERVICE), PRESENCE_SERVICE).is_empty(), "a query is not an answer");
        let a = answer(120);
        for cut in 0..a.len() { let _ = parse(&a[..cut], PRESENCE_SERVICE); }   // never panics
        // a pointer loop
        let mut bad = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xC0, 12];
        bad.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 1, 0, 0]);
        assert!(parse(&bad, PRESENCE_SERVICE).is_empty());
    }
}
