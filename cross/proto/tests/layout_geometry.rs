//! The shared numbers of docs/design/layout-geometry-vectors.json (also checked by
//! Tests/SyncPlayerTests/LayoutGeometryTests.swift) and the same properties.

use serde_json::Value;
use syncplayer_proto::layout::{Area, Axis, Layout, Node, PanelKind};
use syncplayer_proto::layout_geometry::{rects, Frames, Place, Rect, DEFAULT_MIN_SIDE};

const VEC: &str = include_str!("../../../docs/design/layout-geometry-vectors.json");

fn overlap(a: &Rect, b: &Rect) -> f64 {
    let w = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    let h = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    w.max(0.0) * h.max(0.0)
}

fn check(layout: &Layout, width: f64, height: f64, handle: f64) {
    let f = rects(layout, width, height, handle, DEFAULT_MIN_SIDE);
    let all: Vec<Rect> = f.areas.iter().chain(&f.handles).map(|p| p.rect).collect();
    let mut sum = 0.0;
    for (i, r) in all.iter().enumerate() {
        sum += r.width * r.height;
        assert!(r.width >= -1e-9 && r.height >= -1e-9 && r.x >= -1e-9 && r.y >= -1e-9, "{r:?}");
        assert!(r.x + r.width <= width + 1e-6 && r.y + r.height <= height + 1e-6, "outside: {r:?}");
        for s in &all[i + 1..] {
            assert!(overlap(r, s) <= 1e-6, "overlap at {width} x {height}: {r:?} {s:?}");
        }
    }
    assert!((sum - width * height).abs() <= (width * height * 1e-12).max(1e-6), "{width} x {height}: {sum}");
}

#[test]
fn standard_layout_fills_every_window() {
    let d = Layout::default();
    for width in (320..=3840).step_by(40) {
        for height in (240..=2160).step_by(30) {
            check(&d, width as f64, height as f64, 8.0);
        }
    }
}

fn random(seed: &mut u64, n: u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 33) % n
}

fn tree(seed: &mut u64, depth: u32) -> Node {
    if depth >= 6 || random(seed, 3) == 0 {
        return Node::Area(Area::new(&[PanelKind::Debug]));
    }
    let axis = if random(seed, 2) == 0 { Axis::H } else { Axis::V };
    let ratio = 0.05 + random(seed, 91) as f64 / 100.0;
    let a = Box::new(tree(seed, depth + 1));
    let b = Box::new(tree(seed, depth + 1));
    Node::Split { axis, ratio, a, b }
}

#[test]
fn random_trees_fill_the_window() {
    let mut seed = 20261208u64;
    for _ in 0..2000 {
        let layout = Layout { root: tree(&mut seed, 0) };
        let width = random(&mut seed, 3000) as f64;
        let height = random(&mut seed, 2000) as f64;
        let handle = random(&mut seed, 12) as f64;
        check(&layout, width, height, handle);
    }
}

#[test]
fn too_small_is_listed_only_for_small_windows() {
    let d = Layout::default();
    assert!(!rects(&d, 320.0, 240.0, 8.0, DEFAULT_MIN_SIDE).too_small.is_empty());
    assert!(rects(&d, 1600.0, 1000.0, 8.0, DEFAULT_MIN_SIDE).too_small.is_empty());
}

fn same(got: &[Place], want: &Value, name: &str) {
    let want = want.as_object().unwrap();
    assert_eq!(got.len(), want.len(), "{name}");
    for p in got {
        let w = want.get(&p.path).unwrap_or_else(|| panic!("{name}: no {:?}", p.path)).as_array().unwrap();
        for (x, y) in [p.rect.x, p.rect.y, p.rect.width, p.rect.height].iter().zip(w) {
            assert!((x - y.as_f64().unwrap()).abs() <= 1e-6, "{name} {:?}: {:?}", p.path, p.rect);
        }
    }
}

#[test]
fn matches_vectors() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let n = |key: &str| c[key].as_f64().unwrap();
        let layout = Layout::parse(&c["layout"]).unwrap_or_else(|| panic!("bad layout: {name}"));
        let f: Frames = rects(&layout, n("width"), n("height"), n("handle"), n("minSide"));
        same(&f.areas, &c["areas"], name);
        same(&f.handles, &c["handles"], name);
        let mut got = f.too_small.clone();
        got.sort();
        let mut want: Vec<String> = c["tooSmall"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_owned()).collect();
        want.sort();
        assert_eq!(got, want, "{name}");
    }
}
