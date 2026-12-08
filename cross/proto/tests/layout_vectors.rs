//! docs/design/layout-vectors.json, also run by Tests/SyncPlayerTests/LayoutTreeTests.swift.

use serde_json::Value;
use syncplayer_proto::layout::{Area, Axis, Layout, Node, PanelKind, Workspace, MAX_DEPTH};

const VEC: &str = include_str!("../../../docs/design/layout-vectors.json");

fn apply(op: &Value, x: &Layout) -> Option<Layout> {
    let s = |key: &str| op[key].as_str().unwrap();
    let n = |key: &str| op[key].as_f64().unwrap();
    match s("type") {
        "split" => x.split(s("area"), Axis::from_name(s("axis")).unwrap(), n("ratio"), PanelKind::from_name(s("kind")).unwrap()),
        "join" => x.join(s("keep"), s("remove")),
        "swap" => x.swap(s("a"), s("b")),
        "moveTab" => x.move_tab(s("from"), n("tab") as usize, s("to"), n("index") as usize),
        "resize" => x.resize(s("split"), n("ratio")),
        "setCollapsed" => x.set_collapsed(s("area"), op["collapsed"].as_bool().unwrap()),
        "close" => x.close(s("area")),
        other => panic!("unknown operation {other}"),
    }
}

#[test]
fn matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    assert_eq!(Layout::parse(&v["default"]), Some(Layout::default()));
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        if let Some(text) = c["text"].as_str() {
            let got = Layout::load(text);
            if c["expect"].as_str() == Some("default") {
                assert_eq!(got, Layout::default(), "{name}");
            } else {
                assert_eq!(Some(got), Layout::parse(&c["expect"]), "{name}");
            }
        } else {
            let input = Layout::parse(&c["input"]).unwrap_or_else(|| panic!("bad input: {name}"));
            let got = apply(&c["op"], &input);
            if c["expect"].is_null() {
                assert_eq!(got, None, "{name}");
            } else {
                let want = Layout::parse(&c["expect"]).unwrap_or_else(|| panic!("bad expect: {name}"));
                assert_eq!(got, Some(want), "{name}");
            }
        }
    }
}

#[test]
fn round_trip() {
    let d = Layout::default();
    assert_eq!(Layout::load(&d.to_json()), d);
    let x = d.set_collapsed("bab", true).unwrap().move_tab("bb", 2, "a", 1).unwrap();
    assert_ne!(x, d);
    assert_eq!(Layout::load(&x.to_json()), x);
}

#[test]
fn ratios_that_are_not_numbers_are_refused() {
    assert_eq!(Layout::default().resize("", f64::NAN), None);
    assert_eq!(Layout::default().split("a", Axis::V, f64::INFINITY, PanelKind::Slice), None);
}

#[test]
fn split_stops_at_the_deepest_tree_that_can_be_read() {
    let mut x = Layout { root: Node::Area(Area::new(&[PanelKind::Preview])) };
    let mut path = String::new();
    for _ in 0..MAX_DEPTH {
        x = x.split(&path, Axis::H, 0.5, PanelKind::Debug).unwrap();
        path.push('a');
    }
    assert_eq!(x.split(&path, Axis::H, 0.5, PanelKind::Debug), None);
    assert_eq!(Layout::load(&x.to_json()), x);
}

#[test]
fn workspace() {
    let w = Workspace {
        id: "w1".into(),
        name: "Edit".into(),
        icon: "slider.horizontal.3".into(),
        layout: Layout::default(),
        locked: true,
    };
    assert_eq!(Workspace::parse(&w.to_value()), Some(w.clone()));
    let mut broken = w.to_value();
    broken["layout"] = serde_json::json!({ "version": 9 });
    assert_eq!(Workspace::parse(&broken).map(|x| x.layout), Some(Layout::default()));
    broken.as_object_mut().unwrap().remove("locked");
    assert_eq!(Workspace::parse(&broken), None);
}
