//! Property / fuzz test of the layout tree. Tests/SyncPlayerTests/LayoutFuzzTests.swift makes the very same
//! random operations (same generator, same order of draws); both must end with the digest in
//! docs/design/layout-fuzz-digest.txt, so Swift and Rust cannot drift apart on cases nobody wrote by hand.

use syncplayer_proto::layout::{Axis, Layout, Node, PanelKind};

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

#[derive(Debug)]
enum Step {
    Split(String, Axis, f64, PanelKind), Join(String, String), Swap(String, String),
    MoveTab(String, usize, String, usize), Resize(String, f64), Collapse(String, bool), Close(String),
}

fn random_step(g: &mut SplitMix, l: &Layout) -> Step {
    let areas = list(l, true);
    let splits = list(l, false);
    let kind = g.below(7);
    let u = g.unit();
    let ratios = [0.5, 0.25, 0.75, 0.01, 0.99, 1.0 / 3.0, u];
    let ratio = ratios[g.below(7)];
    match kind {
        0 => {
            let p = pick(g, &areas);
            let ax = if g.below(2) == 0 { Axis::H } else { Axis::V };
            let k = PanelKind::ALL[g.below(PanelKind::ALL.len())];
            Step::Split(p, ax, ratio, k)
        }
        1 => {
            let a = pick(g, &areas);
            let u2 = g.unit();
            let b = if !a.is_empty() && u2 < 0.8 {
                let mut s = a[..a.len() - 1].to_string();
                s.push(if a.ends_with('a') { 'b' } else { 'a' });
                s
            } else { pick(g, &areas) };
            Step::Join(a, b)
        }
        2 => { let a = pick(g, &areas); let b = pick(g, &areas); Step::Swap(a, b) }
        3 => {
            let f = pick(g, &areas);
            let nt = l.area(&f).map(|x| x.tabs.len()).unwrap_or(0);
            let tab = g.below(nt + 1);
            let to = pick(g, &areas);
            let index = g.below(6);
            Step::MoveTab(f, tab, to, index)
        }
        4 => Step::Resize(pick(g, &splits), ratio),
        5 => { let p = pick(g, &areas); let c = g.below(2) == 0; Step::Collapse(p, c) }
        _ => Step::Close(pick(g, &areas)),
    }
}

fn run(s: &Step, l: &Layout) -> Option<Layout> {
    match s {
        Step::Split(p, ax, r, k) => l.split(p, *ax, *r, *k),
        Step::Join(a, b) => l.join(a, b),
        Step::Swap(a, b) => l.swap(a, b),
        Step::MoveTab(f, t, to, i) => l.move_tab(f, *t, to, *i),
        Step::Resize(p, r) => l.resize(p, *r),
        Step::Collapse(p, c) => l.set_collapsed(p, *c),
        Step::Close(p) => l.close(p),
    }
}

fn canon(n: &Node) -> String {
    match n {
        Node::Area(x) => format!("A[{}]{}{}", x.tabs.iter().map(|k| k.name()).collect::<Vec<_>>().join(","), x.active, if x.collapsed { "c" } else { "" }),
        Node::Split { axis, ratio, a, b } => format!("S{}{}({},{})", axis.name(), (ratio * 1e9).round() as i64, canon(a), canon(b)),
    }
}

fn kinds(n: &Node, out: &mut Vec<String>) {
    match n {
        Node::Area(x) => out.extend(x.tabs.iter().map(|k| k.name().to_string())),
        Node::Split { a, b, .. } => { kinds(a, out); kinds(b, out); }
    }
}
fn sorted_kinds(l: &Layout) -> Vec<String> { let mut v = vec![]; kinds(&l.root, &mut v); v.sort(); v }

fn problems(n: &Node, depth: usize, e: &mut Vec<String>) {
    match n {
        Node::Split { ratio, a, b, .. } => {
            if !(*ratio >= 0.05 && *ratio <= 0.95) { e.push(format!("ratio {ratio}")); }
            if depth >= 32 { e.push("too deep".into()); }
            problems(a, depth + 1, e); problems(b, depth + 1, e);
        }
        Node::Area(x) => {
            if x.tabs.is_empty() { e.push("empty area".into()); }
            else if x.active >= x.tabs.len() { e.push(format!("active {}", x.active)); }
        }
    }
}

#[test]
fn random_operations_keep_every_rule() {
    let custom = std::env::var("LAYOUT_FUZZ").ok().and_then(|s| s.parse::<usize>().ok());
    let sequences = custom.unwrap_or(600);
    let mut g = SplitMix(20_261_208);
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut add = |s: &str| { for b in s.bytes() { h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3); } };
    let (mut valid, mut refused) = (0usize, 0usize);
    for s in 0..sequences {
        let mut l = Layout::default();
        for i in 0..60 {
            let step = random_step(&mut g, &l);
            let Some(r) = run(&step, &l) else { refused += 1; add("x"); continue };
            valid += 1;
            let mut e = vec![]; problems(&r.root, 0, &mut e);
            let mut pv = vec![]; kinds(&r.root, &mut pv);
            if pv.iter().filter(|k| *k == "preview").count() != 1 { e.push("preview count".into()); }
            assert!(e.is_empty(), "sequence {s} step {i}: {step:?}: {e:?}");
            // Ratios come back within 1e-9 (JSON text does not keep the last binary digit), everything else exactly.
            assert_eq!(canon(&Layout::load(&r.to_json()).root), canon(&r.root), "round trip, sequence {s} step {i}: {step:?}");
            let (before, after) = (sorted_kinds(&l), sorted_kinds(&r));
            match step {
                Step::Split(..) => assert_eq!(after.len(), before.len() + 1, "{step:?}"),
                Step::Close(..) => assert!(after.len() < before.len(), "{step:?}"),
                _ => assert_eq!(after, before, "{step:?} must not add or lose tabs"),
            }
            add(&canon(&r.root));
            l = r;
        }
    }
    let digest = format!("{h:016x} valid={valid} refused={refused}");
    println!("LAYOUT_FUZZ_DIGEST sequences={sequences} {digest}");
    assert!(valid > (valid + refused) / 4, "the generator should make many valid steps");
    if custom.is_none() {
        let want = include_str!("../../../docs/design/layout-fuzz-digest.txt").trim();
        assert_eq!(digest, want, "Swift and Rust must reach the same end state (docs/design/layout-fuzz-digest.txt)");
    }
}
