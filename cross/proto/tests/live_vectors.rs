//! docs/design/live-vectors.json: live values (`k:"lv"`, docs/design/live-values.md).

use serde_json::Value;
use syncplayer_proto::live_values::{LiveValues, Refused, MAX_TARGETS, RETURN_S, STALE_S, TTL_S};
use syncplayer_proto::Message;

const VEC: &str = include_str!("../../../docs/design/live-vectors.json");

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
    assert_eq!(l["stale_s"].as_f64().unwrap(), STALE_S);
    assert_eq!(l["ttl_s"].as_f64().unwrap(), TTL_S);
    assert_eq!(l["return_s"].as_f64().unwrap(), RETURN_S);
    assert_eq!(l["max_targets"].as_u64().unwrap() as usize, MAX_TARGETS);
}

#[test]
fn codec_matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    for c in v["codec"].as_array().unwrap() {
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

#[test]
fn cases_match_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 13);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let offset = c["offset"].as_f64().unwrap();
        let mut l = LiveValues::new();
        for (i, st) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {i}");
            match st["op"].as_str().unwrap() {
                "offer" => {
                    let vals: Vec<(String, f64)> = st["v"].as_object().unwrap().iter().map(|(k, x)| (k.clone(), x.as_f64().unwrap())).collect();
                    let got = match l.offer(st["seq"].as_u64().unwrap(), st["t"].as_f64().unwrap(), &vals, st["now"].as_f64().unwrap(), offset) {
                        Ok(()) => "ok",
                        Err(Refused::Old) => "old",
                        Err(Refused::Stale) => "stale",
                        Err(Refused::TooMany) => "too_many",
                    };
                    assert_eq!(got, st["expect"].as_str().unwrap(), "{at}");
                }
                "value" => {
                    let got = l.value_at(st["target"].as_str().unwrap(), st["now"].as_f64().unwrap(), st["base"].as_f64().unwrap());
                    match (got, st["expect"].as_f64()) {
                        (None, None) => {}
                        (Some(g), Some(w)) => assert!((g - w).abs() < 1e-9, "{at}: got {g}, want {w}"),
                        (g, w) => panic!("{at}: got {g:?}, want {w:?}"),
                    }
                }
                "forget" => l.forget(st["target"].as_str().unwrap()),
                "clear" => l.clear(),
                other => panic!("{at}: op {other}"),
            }
        }
    }
}
