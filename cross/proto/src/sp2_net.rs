//! Protocol 2 on the wire: signed UDP datagrams and an encrypted TCP tunnel (docs/design/sync-onoff-passphrase.md §4–5).
//! プロトコル 2 の通信: 署名つき UDP と、暗号化した TCP のトンネル。
//!
//! UDP: `Session::wrap` / `Session::unwrap` around every datagram. TCP: `wrap_server` / `wrap_client` return a plain
//! loopback `TcpStream` that the existing show / footage / devices code uses unchanged; two relay threads encrypt.
use crate::sp2::{self, Keys};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_PLAIN: usize = 60 * 1024;
const MAX_RECORD: usize = 64 * 1024 + 16;

pub struct Session {
    pub keys: Keys,
    last: Mutex<HashMap<[u8; 8], u64>>,
}

static CURRENT: RwLock<Option<Arc<Session>>> = RwLock::new(None);

/// The room this process speaks in (None = protocol 1). Set once at launch, before any socket opens.
pub fn set_current(passphrase: Option<&str>) {
    *CURRENT.write().unwrap() = passphrase.map(|p| Arc::new(Session::new(p)));
}
pub fn current() -> Option<Arc<Session>> {
    CURRENT.read().unwrap().clone()
}

/// A new room's passphrase: 10 of 2-9 and A-Z without I and O, shown as XXXX-XXXX-XX (about 50 bits; Mac SyncPassphrase).
pub fn generate_passphrase() -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut out = String::new();
    for (i, b) in random::<10>().iter().enumerate() {
        if i == 4 || i == 8 { out.push('-'); }
        // 256 is a multiple of 32, so every symbol is equally likely
        out.push(ALPHABET[(*b as usize) % ALPHABET.len()] as char);
    }
    out
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("random");
    b
}

/// One per socket: its counter counts wall-clock microseconds, so it never goes back across restarts.
pub struct Sender {
    id: [u8; 8],
    n: Mutex<u64>,
}
impl Sender {
    pub fn new() -> Self {
        Sender { id: random::<8>(), n: Mutex::new(0) }
    }
    fn next(&self) -> u64 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0);
        let mut n = self.n.lock().unwrap();
        *n = (*n + 1).max(now);
        *n
    }
}
impl Default for Sender {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new(passphrase: &str) -> Self {
        Session { keys: sp2::derive(passphrase, 600_000), last: Mutex::new(HashMap::new()) }
    }
    pub fn from_keys(keys: Keys) -> Self {
        Session { keys, last: Mutex::new(HashMap::new()) }
    }
    pub fn wrap(&self, sender: &Sender, body: &[u8]) -> Vec<u8> {
        sp2::seal(&self.keys, &sender.id, sender.next(), body)
    }
    /// The JSON body, or None (wrong room, bad tag, old counter, or a protocol-1 datagram).
    pub fn unwrap(&self, datagram: &[u8]) -> Option<Vec<u8>> {
        let o = sp2::open(&self.keys, datagram)?;
        let mut last = self.last.lock().unwrap();
        if let Some(l) = last.get(&o.sender) {
            if o.n <= *l {
                return None;
            }
        }
        if last.len() > 512 {
            last.clear();
        }
        last.insert(o.sender, o.n);
        Some(o.body)
    }
}

/// Server side for this process's room: the tunnel when a passphrase is set, else the connection as it is (protocol 1).
pub fn server(outer: TcpStream) -> io::Result<TcpStream> {
    outer.set_nonblocking(false)?;
    match current() { Some(s) => wrap_server(outer, &s), None => Ok(outer) }
}

/// Client side for this process's room (see `server`).
pub fn client(outer: TcpStream) -> io::Result<TcpStream> {
    match current() { Some(s) => wrap_client(outer, &s), None => Ok(outer) }
}

/// A UDP datagram to send: signed for this room, or the body as it is (protocol 1).
pub fn seal_udp(sender: &Sender, body: &[u8]) -> Vec<u8> {
    match current() { Some(s) => s.wrap(sender, body), None => body.to_vec() }
}

/// A received UDP datagram's body, or None when it is not from this room (protocol 1 passes everything).
pub fn open_udp(datagram: &[u8]) -> Option<Vec<u8>> {
    match current() { Some(s) => s.unwrap(datagram), None => Some(datagram.to_vec()) }
}

fn read_exact_timeout(s: &mut TcpStream, n: usize) -> io::Result<Vec<u8>> {
    let mut v = vec![0u8; n];
    s.read_exact(&mut v)?;
    Ok(v)
}

/// Server side of the handshake. Err = the peer is not in this room (close it).
pub fn wrap_server(mut outer: TcpStream, session: &Session) -> io::Result<TcpStream> {
    outer.set_read_timeout(Some(Duration::from_secs(3)))?;
    let hello = read_exact_timeout(&mut outer, 28)?;
    if &hello[..4] != b"SP2T" || hello[4..12] != session.keys.room {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "not this room"));
    }
    let c = &hello[12..28];
    let s: [u8; 16] = random();
    let mut out = s.to_vec();
    out.extend_from_slice(&sp2::server_proof(&session.keys, c, &s));
    outer.write_all(&out)?;
    let proof = read_exact_timeout(&mut outer, 16)?;
    if proof != sp2::client_proof(&session.keys, c, &s) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "bad proof"));
    }
    let key = sp2::session_key(&session.keys, c, &s);
    start(outer, key, 1, 0)
}

pub fn wrap_client(mut outer: TcpStream, session: &Session) -> io::Result<TcpStream> {
    outer.set_read_timeout(Some(Duration::from_secs(3)))?;
    let c: [u8; 16] = random();
    let mut hello = b"SP2T".to_vec();
    hello.extend_from_slice(&session.keys.room);
    hello.extend_from_slice(&c);
    outer.write_all(&hello)?;
    let sv = read_exact_timeout(&mut outer, 32)?;
    let s = &sv[..16];
    if sv[16..] != sp2::server_proof(&session.keys, &c, s) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "bad server proof"));
    }
    outer.write_all(&sp2::client_proof(&session.keys, &c, s))?;
    let key = sp2::session_key(&session.keys, &c, s);
    start(outer, key, 0, 1)
}

/// The plain end is a loopback TCP connection; two threads move the bytes to and from the encrypted connection.
fn start(outer: TcpStream, key: [u8; 32], send_dir: u32, recv_dir: u32) -> io::Result<TcpStream> {
    let l = TcpListener::bind(("127.0.0.1", 0))?;
    let app = TcpStream::connect(l.local_addr()?)?;
    let want = app.local_addr()?;
    let relay = loop {
        let (s, peer) = l.accept()?;
        if peer == want {
            break s;
        }
    };
    drop(l);
    outer.set_read_timeout(Some(Duration::from_secs(120)))?;
    outer.set_write_timeout(Some(Duration::from_secs(60)))?;
    let (mut o_r, mut o_w) = (outer.try_clone()?, outer);
    let (mut r_r, mut r_w) = (relay.try_clone()?, relay);
    // outer -> app
    std::thread::spawn(move || {
        let mut counter = 0u64;
        loop {
            let mut len = [0u8; 4];
            if o_r.read_exact(&mut len).is_err() {
                break;
            }
            let len = u32::from_be_bytes(len) as usize;
            if !(16..=MAX_RECORD).contains(&len) {
                break;
            }
            let mut body = vec![0u8; len];
            if o_r.read_exact(&mut body).is_err() {
                break;
            }
            let Some(plain) = sp2::open_record(&key, recv_dir, counter, &body) else { break };
            counter += 1;
            if r_w.write_all(&plain).is_err() {
                break;
            }
        }
        let _ = r_w.shutdown(Shutdown::Write);
    });
    // app -> outer
    std::thread::spawn(move || {
        let mut counter = 0u64;
        let mut buf = vec![0u8; MAX_PLAIN];
        loop {
            match r_r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let rec = sp2::seal_record(&key, send_dir, counter, &buf[..n]);
                    counter += 1;
                    if o_w.write_all(&rec).is_err() {
                        break;
                    }
                }
            }
        }
        let _ = o_w.shutdown(Shutdown::Write);
    });
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (TcpStream, TcpStream) {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (b, _) = l.accept().unwrap();
        (a, b)
    }

    #[test]
    fn a_new_passphrase_has_the_room_form() {
        let p = generate_passphrase();
        assert_eq!(p.len(), 12);
        assert_eq!(p.as_bytes()[4], b'-');
        assert_eq!(p.as_bytes()[9], b'-');
        let n = sp2::normalize(&p);
        assert_eq!(n.len(), 10);
        assert!(n.chars().all(|c| "23456789ABCDEFGHJKLMNPQRSTUVWXYZ".contains(c)));
        assert_ne!(generate_passphrase(), generate_passphrase());
    }

    #[test]
    fn udp_rejects_replay_and_other_room() {
        let a = Session::from_keys(sp2::derive("K7QM-4XNP-R2", 1000));
        let b = Session::from_keys(sp2::derive("AAAA-BBBB-CC", 1000));
        let s = Sender::new();
        let d1 = a.wrap(&s, b"{\"k\":\"b\"}");
        let d2 = a.wrap(&s, b"{\"k\":\"b\"}");
        assert_eq!(a.unwrap(&d1).unwrap(), b"{\"k\":\"b\"}");
        assert!(a.unwrap(&d1).is_none());
        assert!(a.unwrap(&d2).is_some());
        assert!(a.unwrap(&d1).is_none());
        assert!(b.unwrap(&a.wrap(&s, b"x")).is_none());
        assert!(a.unwrap(b"{\"k\":\"b\"}").is_none());
    }

    #[test]
    fn tunnel_carries_bytes_both_ways() {
        let good = Arc::new(Session::from_keys(sp2::derive("K7QM-4XNP-R2", 1000)));
        let (a, b) = pair();
        let big: Vec<u8> = (0..200_000u32).map(|i| (i & 0xff) as u8).collect();
        let (g2, big2) = (good.clone(), big.clone());
        let h = std::thread::spawn(move || {
            let mut c = wrap_server(b, &g2).unwrap();
            let mut hello = [0u8; 5];
            c.read_exact(&mut hello).unwrap();
            assert_eq!(&hello, b"hello");
            c.write_all(&big2).unwrap();
        });
        let mut io = wrap_client(a, &good).unwrap();
        io.write_all(b"hello").unwrap();
        let mut got = vec![0u8; big.len()];
        io.read_exact(&mut got).unwrap();
        assert_eq!(got, big);
        h.join().unwrap();
    }

    #[test]
    fn tunnel_rejects_other_room() {
        let good = Session::from_keys(sp2::derive("K7QM-4XNP-R2", 1000));
        let other = Arc::new(Session::from_keys(sp2::derive("AAAA-BBBB-CC", 1000)));
        let (a, b) = pair();
        let o2 = other.clone();
        let h = std::thread::spawn(move || assert!(wrap_client(a, &o2).is_err()));
        assert!(wrap_server(b, &good).is_err());
        h.join().unwrap();
    }
}
