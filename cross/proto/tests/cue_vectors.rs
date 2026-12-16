//! docs/design/cue-vectors.json: timed cue commands (`k:"cq"`, docs/protocol.md "Cue commands").

use serde_json::Value;
use syncplayer_proto::cue_msg::{CueQueue, Refused, MAX_LATE_S, MAX_LEAD_S, MAX_PENDING, SEEN_KEEP};
use syncplayer_proto::{CueCmd, Message};

const VEC: &str = include_str!("../../../docs/design/cue-vectors.json");

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
        _ => a == b,
    }
}

#[test]
fn limits_match_the_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let l = &v["limits"];
    assert_eq!(l["max_lead_s"].as_f64().unwrap(), MAX_LEAD_S);
    assert_eq!(l["max_late_s"].as_f64().unwrap(), MAX_LATE_S);
    assert_eq!(l["max_pending"].as_u64().unwrap() as usize, MAX_PENDING);
    assert_eq!(l["seen_keep"].as_u64().unwrap() as usize, SEEN_KEEP);
}

#[test]
fn codec_matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let cases = v["codec"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let got = Message::decode(c["text"].as_str().unwrap().as_bytes());
        if c["expect"]["ok"].as_bool().unwrap() {
            let m = got.unwrap_or_else(|| panic!("{name}: should be readable"));
            let back: Value = serde_json::from_slice(&m.encode()).unwrap();
            assert!(same(&back, &c["expect"]["json"]), "{name}: got {back}, want {}", c["expect"]["json"]);
        } else {
            assert!(got.is_none(), "{name}: should be unreadable");
        }
    }
}

fn refused(r: Result<(), Refused>) -> &'static str {
    match r {
        Ok(()) => "ok",
        Err(Refused::Duplicate) => "duplicate",
        Err(Refused::NotForMe) => "not_for_me",
        Err(Refused::TooFar) => "too_far",
        Err(Refused::TooLate) => "too_late",
        Err(Refused::Full) => "full",
    }
}

#[test]
fn schedule_matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let cases = v["sched"].as_array().unwrap();
    assert!(cases.len() >= 16);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let seat = c["seat"].as_str();
        let offset = c["offset"].as_f64().unwrap();
        let mut q = CueQueue::new();
        for (i, st) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {i}");
            match st["op"].as_str().unwrap() {
                "offer" => {
                    let cmd: CueCmd = serde_json::from_value(st["cmd"].clone()).unwrap();
                    let got = refused(q.offer(st["seq"].as_u64().unwrap(), cmd, st["now"].as_f64().unwrap(), offset, seat));
                    assert_eq!(got, st["expect"].as_str().unwrap(), "{at}");
                }
                "take" => {
                    let got = q.take_due(st["now"].as_f64().unwrap());
                    let want = st["expect"].as_array().unwrap();
                    assert_eq!(got.len(), want.len(), "{at}: count");
                    for (g, w) in got.iter().zip(want) {
                        assert_eq!(g.seq, w["seq"].as_u64().unwrap(), "{at}: seq");
                        assert!((g.late_s - w["late_s"].as_f64().unwrap()).abs() < 1e-9, "{at}: late_s {}", g.late_s);
                    }
                }
                "clear" => q.clear(),
                other => panic!("{at}: op {other}"),
            }
        }
    }
}
