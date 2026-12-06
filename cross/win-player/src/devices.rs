//! Device list (docs/protocol.md "Device list", decided 2026-12-01: "フォロワーでも全台が見える"):
//! as the master this PC answers `GET /devices` on the show-sharing port (47802) and names the port
//! in the beacon (`dv`); as a follower it asks for the list while the Seat Map or the control window
//! is open, so they show every machine, not only this PC.
use crate::master::Peer;
use crate::seatmap::Machine;
use crate::App;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::mpsc;
use syncplayer_proto::share::{self, DeviceInfo, DeviceList};
use syncplayer_proto::mdns::{self, Found};
use syncplayer_proto::Message;

/// Presence (docs/protocol.md "Presence", #262): every 2 s a follower broadcasts `h` about itself on the
/// beacon port; the machines heard that way are the list when the master gives none.
pub const PRESENCE_EVERY: f64 = 2.0;
/// A machine not heard for this long is dropped (as the Mac's PresenceTable.keep).
pub const PRESENCE_KEEP: f64 = 6.0;

/// The machines heard through `h`, by name (as the Mac's PresenceTable).
#[derive(Default)]
pub struct Presence { seen: BTreeMap<String, (DeviceInfo, f64)> }

impl Presence {
    /// `own`: this PC's name (its own broadcast comes back to it).
    pub fn hear(&mut self, m: &Message, own: &str, now: f64) {
        let Some(name) = m.name.as_deref() else { return };
        if m.k != "h" || name.is_empty() || name == own { return; }
        let n: String = name.chars().take(40).collect();
        let info = DeviceInfo { name: n.clone(), os: m.os.as_ref().map(|o| o.chars().take(8).collect()), seat: m.seat.as_ref().map(|s| s.chars().take(40).collect()),
            ver: m.ver.as_deref().unwrap_or("?").chars().take(30).collect(), err: m.err.filter(|e| e.is_finite()),
            warn: m.warn.as_ref().map(|w| w.chars().take(60).collect()), master: None };
        self.seen.insert(n, (info, now));
    }

    /// A machine that says it is here over Bonjour (docs/protocol.md "Presence over Bonjour": an iPhone or
    /// iPad, which cannot broadcast `h`). A goodbye (ttl 0) drops it.
    pub fn hear_found(&mut self, f: &Found, own: &str, now: f64) {
        let name: String = mdns::machine_name(f).chars().take(40).collect();
        if name.is_empty() || name == own { return; }
        if f.ttl == 0 { self.seen.remove(&name); return; }
        let t = |k: &str| f.txt.get(k).filter(|v| !v.is_empty()).cloned();
        let info = DeviceInfo { name: name.clone(), os: t("os").map(|o| o.chars().take(8).collect()), seat: t("seat").map(|s| s.chars().take(40).collect()),
            ver: t("ver").unwrap_or_else(|| "?".into()).chars().take(30).collect(), err: None, warn: None, master: None };
        self.seen.insert(name, (info, now));
    }

    /// The machines heard in the last PRESENCE_KEEP seconds, by name.
    pub fn devices(&mut self, now: f64) -> Vec<DeviceInfo> {
        self.seen.retain(|_, (_, at)| now - *at < PRESENCE_KEEP);
        self.seen.values().map(|(d, _)| d.clone()).collect()
    }
}

/// The `h` this PC sends: `seat` only when the show has several (as the Mac).
pub fn presence_message(name: &str, ver: &str, seat: &str, seats: usize, chosen: Option<bool>, err_ms: Option<f64>, warn: Option<String>) -> Message {
    let mut m = Message::new("h");
    m.name = Some(name.chars().take(40).collect());
    m.ver = Some(ver.into());
    m.os = Some("win".into());
    if seats > 1 { m.seat = Some(seat.chars().take(40).collect()); m.sc = chosen; }
    m.err = err_ms.filter(|e| e.is_finite()).map(|e| (e * 10.0).round() / 10.0);
    m.warn = warn.map(|w| w.chars().take(60).collect());
    m
}

#[derive(Default)]
pub struct DevList {
    /// The followed master's address, port and id, from its latest beacon with `dv`.
    from: Option<(IpAddr, u16, String)>,
    asking: Option<mpsc::Receiver<Result<DeviceList, String>>>,
    next_ask: f64,
    /// The list, the master it came from, and when it came.
    got: Option<(Vec<DeviceInfo>, String, f64)>,
    next_serve: f64,
    /// Presence: the machines heard, and this PC's own `h` (socket, broadcast addresses and when they were read).
    pub presence: Presence,
    heard: Vec<DeviceInfo>,
    next_presence: f64,
    presence_sock: Option<UdpSocket>,
    presence_to: Vec<Ipv4Addr>,
    presence_to_at: f64,
}

impl App {
    /// The followed master's beacon (its `dv`, or none: no list).
    pub fn devices_heard(&mut self, dv: Option<u16>, ip: IpAddr, mid: &str) {
        self.devlist.from = dv.map(|p| (ip, p, mid.to_string()));
        if self.devlist.got.as_ref().map(|(_, m, _)| m != mid).unwrap_or(false) || dv.is_none() { self.devlist.got = None; }
    }

    /// A presence message heard on the beacon port.
    pub fn presence_heard(&mut self, m: &Message, now: f64) {
        let own = self.args.name.clone();
        self.devlist.presence.hear(m, &own, now);
    }

    /// As a follower, every 2 s: say this PC is here (`h`), to the same addresses the master's beacon goes to.
    fn presence_tick(&mut self, now: f64) {
        // Answers to the Bonjour question (below) come back to the same socket.
        if let Some(sock) = &self.devlist.presence_sock {
            let mut buf = [0u8; 9000];
            let mut found = vec![];
            while let Ok((n, _)) = sock.recv_from(&mut buf) { found.extend(mdns::parse(&buf[..n], mdns::PRESENCE_SERVICE)); }
            let own = self.args.name.clone();
            for f in &found { self.devlist.presence.hear_found(f, &own, now); }
        }
        self.devlist.heard = self.devlist.presence.devices(now);
        if self.master.is_some() || self.args.local || now < self.devlist.next_presence { return; }
        self.devlist.next_presence = now + PRESENCE_EVERY;
        if now - self.devlist.presence_to_at > 5.0 || self.devlist.presence_to.is_empty() {
            self.devlist.presence_to_at = now;
            let b = match (self.args.no_broadcast, self.args.broadcast) {
                (true, _) => crate::net::Broadcast::Off,
                (_, Some(a)) => crate::net::Broadcast::To(a),
                _ => crate::net::Broadcast::Adapters,
            };
            self.devlist.presence_to = b.targets();
        }
        if self.devlist.presence_sock.is_none() {
            self.devlist.presence_sock = UdpSocket::bind(("0.0.0.0", 0)).ok().filter(|s| s.set_broadcast(true).is_ok() && s.set_nonblocking(true).is_ok());
        }
        let err = self.shown.is_some().then_some(self.tick_err * 1000.0);
        let m = presence_message(&self.args.name, crate::VERSION, &self.seat_name, self.seats.len(), self.seat_chosen, err, self.own_problem());
        let data = syncplayer_proto::sp2_net::seal_udp(&crate::net::room::PRESENCE, &m.encode());
        if let Some(sock) = &self.devlist.presence_sock {
            for a in &self.devlist.presence_to { let _ = sock.send_to(&data, (*a, self.args.beacon_port)); }
            // iPhones and iPads say they are here over Bonjour: ask (a one-shot mDNS question, answered to this socket).
            let _ = sock.send_to(&mdns::query(mdns::PRESENCE_SERVICE), (Ipv4Addr::from(mdns::MDNS_ADDR), mdns::MDNS_PORT));
        }
    }

    /// Every 2 ms: serve (as the master) or ask (as a follower, while a list is on screen).
    pub fn devices_tick(&mut self, now: f64) {
        if !self.sync { return; }   // sync off: no presence, no mDNS, no list
        self.presence_tick(now);
        if self.master.is_some() {
            self.devlist.got = None;
            self.devlist.from = None;
            if now < self.devlist.next_serve { return; }
            self.devlist.next_serve = now + 1.0;
            let rows = self.master_rows(now);
            if let (Some(m), Some(port)) = (&mut self.master, self.sharing.port()) {
                m.dv = Some(port);
                self.sharing.set_devices(&DeviceList { v: 1, devices: rows });
            }
            return;
        }
        if let Some(rx) = &self.devlist.asking {
            match rx.try_recv() {
                Ok(r) => {
                    self.devlist.asking = None;
                    match (r, &self.devlist.from) {
                        (Ok(l), Some((_, _, mid))) => { self.devlist.got = Some((l.devices, mid.clone(), now)); self.devlist.next_ask = now + 2.0; }
                        _ => self.devlist.next_ask = now + 1.0,
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => { self.devlist.asking = None; self.devlist.next_ask = now + 1.0; }
            }
        }
        if self.devlist.got.as_ref().map(|(_, _, at)| now - at > 6.0).unwrap_or(false) { self.devlist.got = None; }
        let shown = self.seat_map.is_some() || self.control.is_some();
        if !shown || self.devlist.asking.is_some() || now < self.devlist.next_ask || self.args.local { return; }
        let Some((ip, port, _)) = self.devlist.from.clone() else { return };
        self.devlist.next_ask = now + 2.0;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || { let _ = tx.send(share::fetch_devices(SocketAddr::new(ip, port), port)); });
        self.devlist.asking = Some(rx);
    }

    /// As the master: this PC first, then the followers heard in the last 3 s.
    fn master_rows(&self, now: f64) -> Vec<DeviceInfo> {
        let mut v = vec![DeviceInfo { name: self.args.name.clone(), os: Some("win".into()), seat: Some(self.seat_name.clone()),
            ver: crate::VERSION.into(), err: None, warn: self.own_problem(), master: Some(true) }];
        if let Some(m) = &self.master {
            v.extend(m.peers(now).into_iter().map(|p| DeviceInfo { name: p.name, os: p.os, seat: p.seat, ver: p.ver,
                err: p.err.map(|e| (e * 10.0).round() / 10.0), warn: p.warn, master: None }));
        }
        v
    }

    /// The master's list, when this PC follows one that gives it; else the machines heard by presence.
    fn list(&self) -> Option<&Vec<DeviceInfo>> {
        if self.master.is_some() { return None; }
        self.devlist.got.as_ref().map(|(l, _, _)| l).or((!self.devlist.heard.is_empty()).then_some(&self.devlist.heard))
    }

    pub fn has_list(&self) -> bool { self.list().is_some() }

    /// The other machines of the master's list, as the Seat Map draws them (this PC's own row is
    /// left out: the map draws it from its own measurement).
    pub fn listed_machines(&self) -> Vec<Machine> {
        let Some(l) = self.list() else { return vec![] };
        others(l, &self.args.name, &self.seat_name).into_iter().map(|d| Machine { name: d.name.clone(), os: d.os.clone(),
            master: d.master == Some(true), this_pc: false, err: d.err, ver: d.ver.clone(), warn: d.warn.clone(), seat: d.seat.clone(), issue: None, clash: false }).collect()
    }

    /// The same for the table of connected machines (the master is a row too).
    pub fn listed_peers(&self, now: f64) -> Vec<Peer> {
        let Some(l) = self.list() else { return vec![] };
        others(l, &self.args.name, &self.seat_name).into_iter().map(|d| Peer { name: d.name.clone(), ver: d.ver.clone(), err: d.err,
            seat: d.seat.clone(), at: now, os: d.os.clone(), warn: d.warn.clone() }).collect()
    }
}

/// Every row but this PC's own (found by name and seat; by name alone when the seat differs).
fn others<'a>(l: &'a [DeviceInfo], name: &str, seat: &str) -> Vec<&'a DeviceInfo> {
    let mine = l.iter().position(|d| d.master != Some(true) && d.name == name && d.seat.as_deref() == Some(seat))
        .or_else(|| l.iter().position(|d| d.master != Some(true) && d.name == name));
    l.iter().enumerate().filter(|(i, _)| Some(*i) != mine).map(|(_, d)| d).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(name: &str, seat: &str, master: bool) -> DeviceInfo {
        DeviceInfo { name: name.into(), os: None, seat: Some(seat.into()), ver: "v".into(), err: None, warn: None, master: master.then_some(true) }
    }

    #[test]
    fn presence_lists_others_and_forgets_the_silent() {
        let mut p = Presence::default();
        let mut h = presence_message("Studio", "0.3.0", "B", 2, Some(true), Some(1.234), None);
        h.os = Some("mac".into());
        p.hear(&h, "NAKA-MOUSE", 10.0);
        p.hear(&presence_message("NAKA-MOUSE", "0.3.0", "A", 2, None, None, None), "NAKA-MOUSE", 10.0);   // its own comes back
        p.hear(&Message::new("b"), "NAKA-MOUSE", 10.0);                                                   // not presence
        let l = p.devices(12.0);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].name.as_str(), l[0].seat.as_deref(), l[0].os.as_deref(), l[0].err), ("Studio", Some("B"), Some("mac"), Some(1.2)));
        assert!(p.devices(16.5).is_empty(), "silent for 6 s: dropped");
    }

    #[test]
    fn bonjour_presence_lists_the_ipad_and_its_goodbye_drops_it() {
        let mut p = Presence::default();
        let txt = |s: &[(&str, &str)]| s.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let ipad = Found { instance: "iPad mini._syncplayer-here._udp.local".into(), ttl: 120,
            txt: txt(&[("n", "iPad mini"), ("os", "ios"), ("ver", "0.3.0-ios"), ("seat", "B"), ("sc", "1")]) };
        p.hear_found(&ipad, "NAKA-MOUSE", 10.0);
        let l = p.devices(11.0);
        assert_eq!((l[0].name.as_str(), l[0].os.as_deref(), l[0].seat.as_deref(), l[0].ver.as_str()), ("iPad mini", Some("ios"), Some("B"), "0.3.0-ios"));
        p.hear_found(&Found { ttl: 0, ..ipad.clone() }, "NAKA-MOUSE", 12.0);
        assert!(p.devices(12.0).is_empty(), "goodbye");
        // its own name, and no TXT: the instance label is the name
        p.hear_found(&Found { instance: "NAKA-MOUSE._syncplayer-here._udp.local".into(), ttl: 120, txt: Default::default() }, "NAKA-MOUSE", 13.0);
        p.hear_found(&Found { instance: "iPhone._syncplayer-here._udp.local".into(), ttl: 120, txt: Default::default() }, "NAKA-MOUSE", 13.0);
        assert_eq!(p.devices(13.0).iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["iPhone"]);
    }

    #[test]
    fn presence_message_says_the_seat_only_when_there_are_several() {
        let one = presence_message("PC", "v", "A", 1, Some(true), None, None);
        assert_eq!((one.k.as_str(), one.os.as_deref(), one.seat.as_deref(), one.sc), ("h", Some("win"), None, None));
        let two = presence_message("PC", "v", "B", 2, Some(false), Some(f64::NAN), Some("missing".into()));
        assert_eq!((two.seat.as_deref(), two.sc, two.err, two.warn.as_deref()), (Some("B"), Some(false), None, Some("missing")));
        // older receivers: a follower ignores what is not a beacon
        let back = Message::decode(&two.encode()).unwrap();
        assert_eq!(back.k, "h");
    }

    #[test]
    fn own_row_is_left_out_once() {
        let l = vec![d("Pro", "A", true), d("PC", "B", false), d("PC", "C", false), d("iPad", "B", false)];
        let o: Vec<_> = others(&l, "PC", "C").iter().map(|x| (x.name.clone(), x.seat.clone().unwrap())).collect();
        assert_eq!(o, vec![("Pro".into(), "A".into()), ("PC".into(), "B".into()), ("iPad".into(), "B".into())]);
        // seat changed since the list was made: still found by name
        assert_eq!(others(&l[..2], "PC", "Z").len(), 1);
        // a master with this PC's name is not taken for this PC
        assert_eq!(others(&[d("PC", "A", true)], "PC", "A").len(), 1);
    }
}
