//! docs/design/master-out-vectors.json: what a protocol-1 master sends (docs/protocol.md "Master side").

use serde_json::Value;
use syncplayer_proto::master_out::{MasterOut, BEACON_EVERY_S, CQ_GAP_S, CQ_REPEATS, MIN_LEAD_S};
use syncplayer_proto::{CueCmd, Message};

const VEC: &str = include_str!("../../../docs/design/master-out-vectors.json");

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
        _ => a == b,
    }
}

fn as_json(m: &Message) -> Value {
    serde_json::from_slice(&m.encode()).unwrap()
}

#[test]
fn limits_match_the_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let l = &v["limits"];
    assert_eq!(l["beacon_every_s"].as_f64().unwrap(), BEACON_EVERY_S);
    assert_eq!(l["cq_repeats"].as_u64().unwrap() as u32, CQ_REPEATS);
    assert_eq!(l["cq_gap_s"].as_f64().unwrap(), CQ_GAP_S);
    assert_eq!(l["min_lead_s"].as_f64().unwrap(), MIN_LEAD_S);
}

#[test]
fn beacon_matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    for c in v["beacon"].as_array().unwrap() {
        let m = MasterOut::new(c["mid"].as_str().unwrap(), c["since"].as_f64().unwrap(), c["name"].as_str(), c["ver"].as_str());
        let got = as_json(&m.beacon());
        assert!(same(&got, &c["expect"]), "{}: got {got}", c["title"]);
        // a follower reads it back as a beacon with a schedule
        let back = Message::decode(&m.beacon().encode()).unwrap();
        assert!(back.s.is_some());
    }
}

#[test]
fn pong_matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    for c in v["pong"].as_array().unwrap() {
        let ping = Message::decode(c["ping"].to_string().as_bytes()).unwrap();
        let got = MasterOut::pong(&ping, c["t2"].as_f64().unwrap(), c["t3"].as_f64().unwrap());
        match (&c["expect"], got) {
            (Value::Null, None) => {}
            (want, Some(m)) => {
                let j = as_json(&m);
                assert!(same(&j, want), "{}: got {j}", c["name"]);
            }
            (_, got) => panic!("{}: unexpected {got:?}", c["name"]),
        }
    }
}

#[test]
fn runs_match_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let runs = v["run"].as_array().unwrap();
    assert!(runs.len() >= 6);
    for r in runs {
        let name = r["name"].as_str().unwrap();
        let mid = r["mid"].as_str().unwrap();
        let mut m = MasterOut::new(mid, r["since"].as_f64().unwrap(), None, None);
        let mut sent: Vec<(u64, CueCmd)> = Vec::new();
        for (i, st) in r["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {i}");
            let now = st["now"].as_f64().unwrap();
            match st["op"].as_str().unwrap() {
                "send" => {
                    let cmd: CueCmd = serde_json::from_value(st["cmd"].clone()).unwrap();
                    let s = m.send_cmd(cmd.clone(), now);
                    assert_eq!(s.seq, st["expect"]["seq"].as_u64().unwrap(), "{at}: seq");
                    assert_eq!(s.short_lead, st["expect"]["short_lead"].as_bool().unwrap(), "{at}: short_lead");
                    sent.push((s.seq, cmd));
                }
                "poll" => {
                    let got = m.poll(now);
                    let want = st["expect"].as_array().unwrap();
                    assert_eq!(got.len(), want.len(), "{at}: count");
                    for (g, w) in got.iter().zip(want) {
                        assert_eq!(g.k, w["k"].as_str().unwrap(), "{at}: k");
                        if g.k == "b" {
                            assert_eq!(g.cs, w["cs"].as_u64(), "{at}: cs");
                            assert_eq!(g.mid.as_deref(), Some(mid), "{at}: mid");
                        } else {
                            let seq = w["seq"].as_u64().unwrap();
                            assert_eq!(g.seq, Some(seq), "{at}: seq");
                            assert_eq!(g.mid.as_deref(), Some(mid), "{at}: mid");
                            let cmd = &sent.iter().find(|(s, _)| *s == seq).unwrap().1;
                            assert_eq!(g.cmd.as_ref(), Some(cmd), "{at}: cmd as sent");
                        }
                    }
                }
                other => panic!("{at}: op {other}"),
            }
        }
    }
}
