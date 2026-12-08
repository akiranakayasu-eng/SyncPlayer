//! docs/design/sync-vectors.json: the shared test data of the sync computation
//! (docs/core/core-spec.md section 3). The same file is run by box/test_sync_vectors.py;
//! a Swift test for it is Issue "sync-vectors for Swift".

use serde_json::Value;
use syncplayer_proto::clock::ClockSync;
use syncplayer_proto::message::Schedule;

const VEC: &str = include_str!("../../../docs/design/sync-vectors.json");

fn num(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or_else(|| panic!("missing {k}")) }

fn schedule(v: &Value) -> Schedule {
    Schedule {
        epoch: v["epoch"].as_i64().unwrap_or(0) as _,
        playing: v["playing"].as_bool().unwrap(),
        anchor_host: num(v, "anchorHost"),
        anchor_media: num(v, "anchorMedia"),
        cycle: v.get("cycle").and_then(Value::as_f64),
    }
}

#[test]
fn matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let tol = num(&v, "tolerance");
    let near = |a: f64, b: f64, name: &str| assert!((a - b).abs() <= tol, "{name}: got {a}, want {b}");
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let (i, e) = (&c["input"], &c["expect"]);
        match c["op"].as_str().unwrap() {
            "clock" => {
                let mut k = ClockSync::new();
                for s in i["samples"].as_array().unwrap() {
                    let t: Vec<f64> = s.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
                    k.add(t[0], t[1], t[2], t[3]);
                }
                assert_eq!(k.count() as u64, e["count"].as_u64().unwrap(), "{name}: count");
                assert_eq!(k.ready(), e["ready"].as_bool().unwrap(), "{name}: ready");
                near(k.offset, num(e, "offset"), name);
                near(k.rtt, num(e, "rtt"), name);
            }
            "timeline" => near(schedule(&i["schedule"]).timeline(num(i, "local"), num(i, "offset")), num(e, "timeline"), name),
            "clipPosition" => near(schedule(&i["schedule"]).clip_position(num(i, "timeline"), num(i, "length")), num(e, "position"), name),
            other => panic!("unknown op {other}"),
        }
    }
}
