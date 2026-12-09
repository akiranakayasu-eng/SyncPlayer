//! docs/design/message-vectors.json: the UDP message codec (docs/protocol.md "Messages").

use serde_json::Value;
use syncplayer_proto::Message;

const VEC: &str = include_str!("../../../docs/design/message-vectors.json");

/// JSON equality where 1 and 1.0 are the same number (the codec writes f64 fields as floats).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
        _ => a == b,
    }
}

#[test]
fn matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 16);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let text = c["input"]["text"].as_str().unwrap();
        let got = Message::decode(text.as_bytes());
        if c["expect"]["ok"].as_bool().unwrap() {
            let m = got.unwrap_or_else(|| panic!("{name}: should be readable"));
            let back: Value = serde_json::from_slice(&m.encode()).unwrap();
            assert!(same(&back, &c["expect"]["json"]), "{name}: got {back}, want {}", c["expect"]["json"]);
        } else {
            assert!(got.is_none(), "{name}: should be unreadable");
        }
    }
}
