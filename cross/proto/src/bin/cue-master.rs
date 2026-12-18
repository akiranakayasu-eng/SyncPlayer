//! A test master that sends cue commands (`cq`) to a player on this PC (127.0.0.1), for checking the cue layers
//! without SyncCue. It sends beacons, answers the player's clock pings and sends each command at its time.
//! テスト用のマスター: この PC のプレーヤーへキュー命令を送る（SyncCue の代わり）。
//! Usage: cue-master --passphrase XXXX-XXXX-XX [--beacon-port 47800] [--seconds 20] --cmd "T={json}" ...
//!   T = seconds after start at which the command RUNS; it is sent 1 s ahead (the first cue at T < 1 runs at once).
//!   Example: --cmd '2={"c":"start","cue":"c1","clip":"a.mp4"}' --cmd '6={"c":"stop","cue":"c1"}'
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};
use syncplayer_proto::master_out::MasterOut;
use syncplayer_proto::sp2_net::{open_udp, seal_udp, set_current, Sender};
use syncplayer_proto::{CueCmd, Message, BEACON_PORT, CLOCK_PORT};

fn main() {
    let (mut pass, mut port, mut seconds, mut cmds) = (None::<String>, BEACON_PORT, 20.0f64, Vec::<(f64, CueCmd)>::new());
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        match k.as_str() {
            "--passphrase" => pass = a.next(),
            "--beacon-port" => port = a.next().and_then(|p| p.parse().ok()).expect("bad --beacon-port"),
            "--seconds" => seconds = a.next().and_then(|p| p.parse().ok()).expect("bad --seconds"),
            "--cmd" => {
                let v = a.next().expect("--cmd wants T=json");
                let (t, j) = v.split_once('=').expect("--cmd wants T=json");
                cmds.push((t.parse().expect("bad T"), serde_json::from_str(j).expect("bad command json")));
            }
            _ => panic!("unknown argument {k}"),
        }
    }
    set_current(pass.as_deref());
    let start = Instant::now();
    let host = move || start.elapsed().as_secs_f64();
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let mut out = MasterOut::new("CUE-MASTER-TEST", wall, Some("cue-master"), Some("test"));
    // the clock: answer pings with the master's host seconds
    let clock = UdpSocket::bind(("127.0.0.1", CLOCK_PORT)).expect("bind the clock port (is a master already running?)");
    let csock = clock.try_clone().unwrap();
    let csender = Arc::new(Sender::new());
    std::thread::spawn(move || {
        let mut buf = [0u8; 2048];
        while let Ok((n, from)) = csock.recv_from(&mut buf) {
            let t2 = host();
            let Some(body) = open_udp(&buf[..n]) else { continue };
            let Some(ping) = Message::decode(&body) else { continue };
            if let Some(q) = MasterOut::pong(&ping, t2, host()) { let _ = csock.send_to(&seal_udp(&csender, &q.encode()), from); }
        }
    });
    let sock = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    let sender = Sender::new();
    cmds.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut next = 0;
    println!("cue-master: beacons to 127.0.0.1:{port} for {seconds} s, {} command(s)", cmds.len());
    while host() < seconds {
        let now = host();
        // queue each command 1 s before it runs
        while next < cmds.len() && now + 1.0 >= cmds[next].0 {
            let (t, mut c) = (cmds[next].0, cmds[next].1.clone());
            c.at = Some(t);
            let s = out.send_cmd(c, now);
            println!("{now:.2}: cq seq {} runs at {t:.2}{}", s.seq, if s.short_lead { " (short lead)" } else { "" });
            next += 1;
        }
        for m in out.poll(now) { let _ = sock.send_to(&seal_udp(&sender, &m.encode()), ("127.0.0.1", port)); }
        std::thread::sleep(Duration::from_millis(20));
    }
}
