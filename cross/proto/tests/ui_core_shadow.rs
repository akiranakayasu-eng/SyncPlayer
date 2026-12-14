//! Shadow run of the layout tree through ui-core (docs/design: SyncPlayerにui-coreを入れる設計書, stage 1).
//! Only this test uses ui-core; the app does not. ui-core is pinned in Cargo.toml (dev-dependencies).
//! The four checks: (a) every op case of layout-vectors.json, (b) the random fingerprint of layout_fuzz.rs,
//! (c) the kind-name mapping round trip, (d) the v1 -> v2 migration. Plus a table of how ui-core loads
//! the `text` cases (it differs from SyncPlayer in five of them, on purpose: see LOAD_DIFFERENCES).

use serde_json::Value;
use syncplayer_proto::layout::{Axis, Layout, Node, PanelKind};
use ui_core::json::{parse as uc_parse, Value as Uc};
use ui_core::panel::{migrate, validate, Layout as UcLayout, PanelDef};

const VEC: &str = include_str!("../../../docs/design/layout-vectors.json");

// ---- the bridge (test only) -------------------------------------------------------------------------------

/// SyncPlayer's kind name -> ui-core's kind id (ui-core ids are lowercase, digits, - . _ only).
fn to_uc(name: &str) -> String { if name == "seatMap" { "seat-map".into() } else { name.into() } }
fn from_uc(id: &str) -> String { if id == "seat-map" { "seatMap".into() } else { id.into() } }

fn rename(v: &mut Value, f: &dyn Fn(&str) -> String) {
    if let Some(tabs) = v.get_mut("tabs").and_then(|t| t.as_array_mut()) {
        for t in tabs.iter_mut() {
            if let Some(s) = t.as_str() { *t = Value::String(f(s)); }
        }
    }
    for k in ["a", "b", "root"] {
        if let Some(c) = v.get_mut(k) { rename(c, f); }
    }
}

fn registry() -> Vec<PanelDef> {
    PanelKind::ALL.iter().map(|k| {
        let single = *k == PanelKind::Preview;
        PanelDef::plain(&to_uc(k.name()), usize::from(single), if single { Some(1) } else { None })
    }).collect()
}

/// A SyncPlayer layout as ui-core's layout (the JSON goes through ui-core's own parser).
fn into_uc(l: &Layout) -> UcLayout {
    let mut v: Value = serde_json::from_str(&l.to_json()).unwrap();
    rename(&mut v, &to_uc);
    let u = uc_parse(&v.to_string()).unwrap();
    UcLayout::from_json(&u).unwrap()
}

/// ui-core's layout as version-1 JSON with SyncPlayer's kind names.
fn uc_v1(l: &UcLayout) -> Value {
    let mut v: Value = serde_json::from_str(&l.to_json_v1().to_json_string()).unwrap();
    rename(&mut v, &from_uc);
    v
}

/// Compares the ratios to 1e-9 (JSON text drops the last binary digit); everything else exactly.
fn canon(v: &Value) -> String {
    if let Some(tabs) = v.get("tabs") {
        let names: Vec<&str> = tabs.as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
        return format!("A[{}]{}{}", names.join(","), v["active"], if v["collapsed"] == true { "c" } else { "" });
    }
    format!("S{}{}({},{})", v["axis"].as_str().unwrap(), (v["ratio"].as_f64().unwrap() * 1e9).round() as i64, canon(&v["a"]), canon(&v["b"]))
}
fn canon_layout(v: &Value) -> String { canon(&v["root"]) }
fn proto_v1(l: &Layout) -> Value { serde_json::from_str(&l.to_json()).unwrap() }

fn proto_op(op: &Value, x: &Layout) -> Option<Layout> {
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

fn uc_op(op: &Value, x: &UcLayout) -> Option<UcLayout> {
    let reg = registry();
    let s = |key: &str| op[key].as_str().unwrap();
    let n = |key: &str| op[key].as_f64().unwrap();
    match s("type") {
        "split" => x.split(&reg, s("area"), s("axis"), n("ratio"), &to_uc(s("kind")), None),
        "join" => x.join(s("keep"), s("remove")),
        "swap" => x.swap(s("a"), s("b")),
        "moveTab" => x.move_tab(s("from"), n("tab") as usize, s("to"), n("index") as usize),
        "resize" => x.resize(s("split"), n("ratio")),
        "setCollapsed" => x.set_collapsed(s("area"), op["collapsed"].as_bool().unwrap()),
        "close" => x.close(&reg, s("area")),
        other => panic!("unknown operation {other}"),
    }
}

// ---- (c) the mapping ------------------------------------------------------------------------------------------

#[test]
fn kind_names_map_both_ways_and_are_valid_ui_core_ids() {
    for k in PanelKind::ALL {
        let id = to_uc(k.name());
        assert_eq!(from_uc(&id), k.name());
        let def = Uc::Obj(vec![("kind".into(), Uc::Str(id.clone()))]);
        assert!(PanelDef::from_json(&def).is_ok(), "ui-core refuses the kind id {id}");
    }
    // the reason for the mapping: ui-core refuses a capital
    let bad = Uc::Obj(vec![("kind".into(), Uc::Str("seatMap".into()))]);
    assert!(PanelDef::from_json(&bad).is_err());
}

// ---- (a) layout-vectors.json op cases ----------------------------------------------------------------------

#[test]
fn op_cases_agree_with_ui_core() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let mut n = 0;
    for c in v["cases"].as_array().unwrap() {
        if c.get("text").is_some() { continue; }
        let name = c["name"].as_str().unwrap();
        let input = Layout::parse(&c["input"]).unwrap();
        let ours = proto_op(&c["op"], &input);
        let theirs = uc_op(&c["op"], &into_uc(&input));
        match (&ours, &theirs) {
            (None, None) => {}
            (Some(a), Some(b)) => assert_eq!(canon_layout(&proto_v1(a)), canon_layout(&uc_v1(b)), "{name}"),
            _ => panic!("{name}: SyncPlayer {:?} vs ui-core {:?}", ours.is_some(), theirs.is_some()),
        }
        n += 1;
    }
    assert!(n >= 36, "only {n} op cases");
}

// ---- (d) v1 -> v2 -----------------------------------------------------------------------------------------------

#[test]
fn v1_migrates_to_v2_with_ids_in_drawing_order() {
    let v1 = uc_parse(&Layout::default().to_json().replace("seatMap", "seat-map")).unwrap();
    let v2 = migrate(&v1).unwrap();
    assert_eq!(v2.get("version").and_then(Uc::as_f64), Some(2.0));
    let l = UcLayout::from_json(&v2).unwrap();
    let ids = l.tab_ids();
    let want: Vec<String> = (1..=ids.len()).map(|i| format!("t{i}")).collect();
    assert_eq!(ids, want);
    // and back: the v1 form is what an old build reads
    assert_eq!(canon_layout(&uc_v1(&l)), canon_layout(&proto_v1(&Layout::default())));
    // a layout from a newer version is refused, never rewritten
    let newer = uc_parse(r#"{"version":3,"root":{}}"#).unwrap();
    assert_eq!(migrate(&newer).unwrap_err(), "too-new");
}

// ---- loading: how ui-core reads the `text` cases ---------------------------------------------------------------

/// The five `text` cases where ui-core's answer differs from SyncPlayer's strict loader (decided 2026-12-13:
/// SyncPlayer follows ui-core). Everything else must agree.
const LOAD_DIFFERENCES: [&str; 5] =
    ["ratio too small", "ratio too large", "unknown panel", "another version", "active is not a whole number"];

#[test]
fn text_cases_differ_from_ui_core_only_where_listed() {
    let v: Value = serde_json::from_str(VEC).unwrap();
    let standard = into_uc(&Layout::default());
    let reg = registry();
    let mut differ = vec![];
    let mut table = vec![];
    for c in v["cases"].as_array().unwrap() {
        let Some(text) = c["text"].as_str() else { continue };
        let name = c["name"].as_str().unwrap();
        let ours = canon_layout(&proto_v1(&Layout::load(text)));
        let theirs = match uc_parse(text) {
            Ok(u) => {
                let (l, _issues) = validate(&u, &reg, &standard);
                canon_layout(&uc_v1(&l))
            }
            Err(_) => canon_layout(&uc_v1(&standard)),
        };
        table.push(format!("{name}: {}", if ours == theirs { "same" } else { "DIFFERENT" }));
        if ours != theirs { differ.push(name.to_string()); }
    }
    println!("LOAD_TABLE\n{}", table.join("\n"));
    let mut want: Vec<String> = LOAD_DIFFERENCES.iter().map(|s| s.to_string()).collect();
    want.sort();
    differ.sort();
    assert_eq!(differ, want, "loading differences changed; update LOAD_DIFFERENCES after reading the table above");
}

// ---- (b) the random fingerprint ------------------------------------------------------------------------------------

struct SplitMix(u64);
impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize { if n == 0 { 0 } else { (self.next() % n as u64) as usize } }
    fn unit(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}
const JUNK: [&str; 7] = ["", "a", "b", "ab", "bbbb", "x", "aaaaaa"];
fn paths(n: &Node, areas: bool, prefix: &str, out: &mut Vec<String>) {
    match n {
        Node::Area(_) => { if areas { out.push(prefix.to_string()); } }
        Node::Split { a, b, .. } => {
            if !areas { out.push(prefix.to_string()); }
            paths(a, areas, &format!("{prefix}a"), out);
            paths(b, areas, &format!("{prefix}b"), out);
        }
    }
}
fn list(l: &Layout, areas: bool) -> Vec<String> { let mut v = vec![]; paths(&l.root, areas, "", &mut v); v }
fn pick(g: &mut SplitMix, items: &[String]) -> String {
    let u = g.unit();
    if !items.is_empty() && u < 0.93 { return items[g.below(items.len())].clone(); }
    JUNK[g.below(JUNK.len())].to_string()
}

/// The same draws, in the same order, as layout_fuzz.rs `random_step`, but as an operation object for both sides.
fn random_op(g: &mut SplitMix, l: &Layout) -> Value {
    let areas = list(l, true);
    let splits = list(l, false);
    let kind = g.below(7);
    let u = g.unit();
    let ratios = [0.5, 0.25, 0.75, 0.01, 0.99, 1.0 / 3.0, u];
    let ratio = ratios[g.below(7)];
    match kind {
        0 => {
            let p = pick(g, &areas);
            let ax = if g.below(2) == 0 { "h" } else { "v" };
            let k = PanelKind::ALL[g.below(PanelKind::ALL.len())];
            serde_json::json!({"type":"split","area":p,"axis":ax,"ratio":ratio,"kind":k.name()})
        }
        1 => {
            let a = pick(g, &areas);
            let u2 = g.unit();
            let b = if !a.is_empty() && u2 < 0.8 {
                let mut s = a[..a.len() - 1].to_string();
                s.push(if a.ends_with('a') { 'b' } else { 'a' });
                s
            } else { pick(g, &areas) };
            serde_json::json!({"type":"join","keep":a,"remove":b})
        }
        2 => { let a = pick(g, &areas); let b = pick(g, &areas); serde_json::json!({"type":"swap","a":a,"b":b}) }
        3 => {
            let f = pick(g, &areas);
            let nt = l.area(&f).map(|x| x.tabs.len()).unwrap_or(0);
            let tab = g.below(nt + 1);
            let to = pick(g, &areas);
            let index = g.below(6);
            serde_json::json!({"type":"moveTab","from":f,"tab":tab,"to":to,"index":index})
        }
        4 => serde_json::json!({"type":"resize","split":pick(g, &splits),"ratio":ratio}),
        5 => { let p = pick(g, &areas); let c = g.below(2) == 0; serde_json::json!({"type":"setCollapsed","area":p,"collapsed":c}) }
        _ => serde_json::json!({"type":"close","area":pick(g, &areas)}),
    }
}

#[test]
fn random_operations_reach_the_same_fingerprint_through_ui_core() {
    let custom = std::env::var("LAYOUT_FUZZ").ok().and_then(|s| s.parse::<usize>().ok());
    let sequences = custom.unwrap_or(600);
    let mut g = SplitMix(20_261_208);
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut add = |s: &str| { for b in s.bytes() { h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3); } };
    let (mut valid, mut refused) = (0usize, 0usize);
    for s in 0..sequences {
        let mut l = Layout::default();
        let mut u = into_uc(&l);
        for i in 0..60 {
            let op = random_op(&mut g, &l);
            let ours = proto_op(&op, &l);
            let theirs = uc_op(&op, &u);
            match (ours, theirs) {
                (None, None) => { refused += 1; add("x"); }
                (Some(a), Some(b)) => {
                    assert_eq!(canon_layout(&proto_v1(&a)), canon_layout(&uc_v1(&b)), "sequence {s} step {i}: {op}");
                    valid += 1;
                    // the digest is the one layout_fuzz.rs makes: canon of SyncPlayer's own tree
                    add(&canon_fuzz(&a.root));
                    l = a;
                    u = b;
                }
                (a, b) => panic!("sequence {s} step {i}: {op}: SyncPlayer {} vs ui-core {}", a.is_some(), b.is_some()),
            }
        }
    }
    let digest = format!("{h:016x} valid={valid} refused={refused}");
    println!("UI_CORE_SHADOW_DIGEST sequences={sequences} {digest}");
    if custom.is_none() {
        let want = include_str!("../../../docs/design/layout-fuzz-digest.txt").trim();
        assert_eq!(digest, want, "ui-core and SyncPlayer must reach the same end state");
    }
}

/// Exactly layout_fuzz.rs `canon`.
fn canon_fuzz(n: &Node) -> String {
    match n {
        Node::Area(x) => format!("A[{}]{}{}", x.tabs.iter().map(|k| k.name()).collect::<Vec<_>>().join(","), x.active, if x.collapsed { "c" } else { "" }),
        Node::Split { axis, ratio, a, b } => format!("S{}{}({},{})", axis.name(), (ratio * 1e9).round() as i64, canon_fuzz(a), canon_fuzz(b)),
    }
}
