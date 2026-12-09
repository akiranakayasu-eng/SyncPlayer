//! docs/design/follower-vectors.json: which master a follower follows (docs/core/core-spec.md 3.5).
//! The same file is meant for the Swift `Follower` (Issue) and, once the box's follower is a state machine, Python.

use serde_json::Value;
use syncplayer_proto::{follower::Follower, Message};

const VEC: &str = include_str!("../../../docs/design/follower-vectors.json");

fn msg(v: &Value) -> Message { Message::decode(&serde_json::to_vec(v).unwrap()).unwrap() }

#[test]
fn matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let tol = v["tolerance"].as_f64().unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 11);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let mut f = Follower::new();
        for (i, e) in c["input"]["events"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} #{i}");
            match e["ev"].as_str().unwrap() {
                "beacon" => f.on_beacon(&msg(&e["msg"]), e["from"].as_str().unwrap(), e["now"].as_f64().unwrap()),
                "pong" => f.on_pong(&msg(&e["msg"]), e["t4"].as_f64().unwrap()),
                "ping" => {
                    let got = f.ping_due(e["now"].as_f64().unwrap(), "n", "v", None, 0.0).and_then(|m| m.id);
                    assert_eq!(got, e["expect"]["id"].as_i64(), "{at}: ping id");
                }
                "check" => {
                    let x = &e["expect"];
                    assert_eq!(f.master_id.as_deref(), x["master"].as_str(), "{at}: master");
                    assert_eq!(f.adopted, x["adopted"].as_bool().unwrap(), "{at}: adopted");
                    assert_eq!(f.schedule.as_ref().map(|s| s.epoch), x["epoch"].as_i64(), "{at}: epoch");
                    match (f.offset(), x["offset"].as_f64()) {
                        (Some(a), Some(b)) => assert!((a - b).abs() <= tol, "{at}: offset {a} vs {b}"),
                        (a, b) => assert_eq!(a, b, "{at}: offset"),
                    }
                    if let Some(t) = x.get("timeline") {
                        let got = f.timeline(t["local"].as_f64().unwrap());
                        match (got, t["value"].as_f64()) {
                            (Some(a), Some(b)) => assert!((a - b).abs() <= tol, "{at}: timeline {a} vs {b}"),
                            (a, b) => assert_eq!(a, b, "{at}: timeline"),
                        }
                    }
                }
                other => panic!("unknown event {other}"),
            }
        }
    }
}
