//! Device list (docs/protocol.md "Device list", decided 2026-12-01: "フォロワーでも全台が見える"):
//! as the master this PC answers `GET /devices` on the show-sharing port (47802) and names the port
//! in the beacon (`dv`); as a follower it asks for the list while the Seat Map or the control window
//! is open, so they show every machine, not only this PC.
use crate::master::Peer;
use crate::seatmap::Machine;
use crate::App;
use std::net::{IpAddr, SocketAddr};
use std::sync::mpsc;
use syncplayer_proto::share::{self, DeviceInfo, DeviceList};

#[derive(Default)]
pub struct DevList {
    /// The followed master's address, port and id, from its latest beacon with `dv`.
    from: Option<(IpAddr, u16, String)>,
    asking: Option<mpsc::Receiver<Result<DeviceList, String>>>,
    next_ask: f64,
    /// The list, the master it came from, and when it came.
    got: Option<(Vec<DeviceInfo>, String, f64)>,
    next_serve: f64,
}

impl App {
    /// The followed master's beacon (its `dv`, or none: no list).
    pub fn devices_heard(&mut self, dv: Option<u16>, ip: IpAddr, mid: &str) {
        self.devlist.from = dv.map(|p| (ip, p, mid.to_string()));
        if self.devlist.got.as_ref().map(|(_, m, _)| m != mid).unwrap_or(false) || dv.is_none() { self.devlist.got = None; }
    }

    /// Every 2 ms: serve (as the master) or ask (as a follower, while a list is on screen).
    pub fn devices_tick(&mut self, now: f64) {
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

    /// The master's list, when this PC follows one that gives it.
    fn list(&self) -> Option<&Vec<DeviceInfo>> {
        if self.master.is_some() { return None; }
        self.devlist.got.as_ref().map(|(l, _, _)| l)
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
