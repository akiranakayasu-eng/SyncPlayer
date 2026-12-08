//! Replays docs/design/layout-vectors.json (made by tools/layout_oracle.py; Swift replays it too).
use serde::Deserialize;
use syncplayer_proto::layout::*;

#[derive(Deserialize)]
struct Case { name: String, input: Option<Layout>, op: Option<Op>, load: Option<String>, expected: Option<Layout> }
#[derive(Deserialize)]
struct File { #[serde(rename = "default")] default_layout: Layout, cases: Vec<Case> }

fn file() -> File {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/design/layout-vectors.json")).expect("vectors file");
    serde_json::from_str(&text).expect("vectors parse")
}

#[test]
fn shared_vectors_give_the_same_answers() {
    let f = file();
    assert!(f.cases.len() >= 20);
    assert_eq!(f.default_layout, default_layout());
    for c in &f.cases {
        if let Some(text) = &c.load {
            assert_eq!(Some(load(text)), c.expected, "{}", c.name);
        } else {
            let (input, op) = (c.input.as_ref().expect("input"), c.op.as_ref().expect("op"));
            assert_eq!(apply(input, op), c.expected, "{}", c.name);
        }
    }
}

#[test]
fn default_layout_is_valid_and_round_trips() {
    assert!(validate(&default_layout()).is_empty());
    assert_eq!(load(&save(&default_layout())), default_layout());
}

#[test]
fn every_vector_result_keeps_the_rules() {
    for c in &file().cases {
        if let Some(l) = &c.expected { assert!(validate(l).is_empty(), "{}: {:?}", c.name, validate(l)); }
    }
}

#[test]
fn areas_tile_the_window() {
    let total: f64 = rects(&default_layout(), 1000.0, 700.0).iter().map(|(_, r)| r.w * r.h).sum();
    assert!((total - 700_000.0).abs() < 1e-6);
}
