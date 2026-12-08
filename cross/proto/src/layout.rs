//! Layout tree of the movable UI areas (stage 1: data and pure operations only, nothing is drawn).
//! The Mac twin is Sources/SyncPlayer/LayoutTree.swift; both read docs/design/layout-vectors.json and must
//! give the same answers. Schema and rules: docs/design/layout-schema.md.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MIN_RATIO: f64 = 0.05;
pub const MAX_RATIO: f64 = 0.95;
pub const VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind { Preview, Layers, Screens, Footage, Properties, Slice, SeatMap, Audio, Debug, Setup, Guide }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Axis { #[serde(rename = "h")] H, #[serde(rename = "v")] V }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Node {
    Split { axis: Axis, ratio: f64, a: Box<Node>, b: Box<Node> },
    Area { tabs: Vec<Kind>, active: usize, collapsed: bool },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layout { pub version: u32, pub root: Node }

/// A place in the tree: 0 = first child (a), 1 = second child (b), from the root.
pub type Path = Vec<u8>;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    Split { path: Path, axis: Axis, ratio: f64, kind: Kind },
    Join { keep: Path, remove: Path },
    Swap { a: Path, b: Path },
    MoveTab { from: Path, tab: usize, to: Path, index: usize },
    Resize { path: Path, ratio: f64 },
    SetCollapsed { path: Path, collapsed: bool },
    Close { path: Path },
}

fn area(kinds: &[Kind]) -> Node { Node::Area { tabs: kinds.to_vec(), active: 0, collapsed: false } }

/// Today's screen: left (Layers, Footage), middle (Preview over Screens/Seat Map/Audio/Debug), right
/// (Properties, Setup, Guide). Ratios stand for widths 250 / 380 on a 1280-wide window.
pub fn default_layout() -> Layout {
    use Kind::*;
    let middle = Node::Split { axis: Axis::V, ratio: 0.7, a: Box::new(area(&[Preview])), b: Box::new(area(&[Screens, SeatMap, Audio, Debug])) };
    let rest = Node::Split { axis: Axis::H, ratio: 0.75, a: Box::new(middle), b: Box::new(area(&[Properties, Setup, Guide])) };
    Layout { version: VERSION, root: Node::Split { axis: Axis::H, ratio: 0.2, a: Box::new(area(&[Layers, Footage])), b: Box::new(rest) } }
}

pub fn node_at<'a>(n: &'a Node, path: &[u8]) -> Option<&'a Node> {
    match path.split_first() {
        None => Some(n),
        Some((i, rest)) => match n {
            Node::Split { a, b, .. } => match i { 0 => node_at(a, rest), 1 => node_at(b, rest), _ => None },
            _ => None,
        },
    }
}
fn node_at_mut<'a>(n: &'a mut Node, path: &[u8]) -> Option<&'a mut Node> {
    match path.split_first() {
        None => Some(n),
        Some((i, rest)) => match n {
            Node::Split { a, b, .. } => match i { 0 => node_at_mut(a, rest), 1 => node_at_mut(b, rest), _ => None },
            _ => None,
        },
    }
}

fn kinds_of(n: &Node, out: &mut Vec<Kind>) {
    match n {
        Node::Split { a, b, .. } => { kinds_of(a, out); kinds_of(b, out); }
        Node::Area { tabs, .. } => out.extend(tabs.iter().copied()),
    }
}
/// Every tab of the tree, in order.
pub fn all_kinds(l: &Layout) -> Vec<Kind> { let mut v = vec![]; kinds_of(&l.root, &mut v); v }

/// Paths of all areas, in order.
pub fn area_paths(l: &Layout) -> Vec<Path> {
    fn go(n: &Node, p: &mut Path, out: &mut Vec<Path>) {
        match n {
            Node::Area { .. } => out.push(p.clone()),
            Node::Split { a, b, .. } => { p.push(0); go(a, p, out); p.pop(); p.push(1); go(b, p, out); p.pop(); }
        }
    }
    let mut out = vec![]; go(&l.root, &mut vec![], &mut out); out
}
/// Paths of all splits, in order.
pub fn split_paths(l: &Layout) -> Vec<Path> {
    fn go(n: &Node, p: &mut Path, out: &mut Vec<Path>) {
        if let Node::Split { a, b, .. } = n {
            out.push(p.clone());
            p.push(0); go(a, p, out); p.pop(); p.push(1); go(b, p, out); p.pop();
        }
    }
    let mut out = vec![]; go(&l.root, &mut vec![], &mut out); out
}

/// The rules every tree must keep. Empty = fine.
pub fn validate(l: &Layout) -> Vec<String> {
    let mut e = vec![];
    if l.version != VERSION { e.push(format!("version {}", l.version)); }
    fn go(n: &Node, e: &mut Vec<String>) {
        match n {
            Node::Split { ratio, a, b, .. } => {
                if !(ratio.is_finite() && *ratio >= MIN_RATIO && *ratio <= MAX_RATIO) { e.push(format!("ratio {ratio}")); }
                go(a, e); go(b, e);
            }
            Node::Area { tabs, active, .. } => {
                if tabs.is_empty() { e.push("empty area".into()); }
                else if *active >= tabs.len() { e.push(format!("active {active} of {}", tabs.len())); }
            }
        }
    }
    go(&l.root, &mut e);
    let kinds = all_kinds(l);
    let set: HashSet<Kind> = kinds.iter().copied().collect();
    if set.len() != kinds.len() { e.push("a panel kind appears twice".into()); }
    if kinds.iter().filter(|k| **k == Kind::Preview).count() != 1 { e.push("preview must appear exactly once".into()); }
    e
}

/// Reads JSON. Anything broken (bad JSON, unknown kind, ratio out of range, empty area, a kind twice, no
/// or two Previews, wrong version) gives the default layout. `active` out of range is clamped.
pub fn load(json: &str) -> Layout {
    let mut l: Layout = match serde_json::from_str(json) { Ok(l) => l, Err(_) => return default_layout() };
    fn clamp(n: &mut Node) {
        match n {
            Node::Split { a, b, .. } => { clamp(a); clamp(b); }
            Node::Area { tabs, active, .. } => { if !tabs.is_empty() && *active >= tabs.len() { *active = tabs.len() - 1; } }
        }
    }
    clamp(&mut l.root);
    if validate(&l).is_empty() { l } else { default_layout() }
}
pub fn save(l: &Layout) -> String { serde_json::to_string(l).expect("layout serialises") }

fn ratio_ok(r: f64) -> Option<f64> { if r.is_finite() { Some(r.clamp(MIN_RATIO, MAX_RATIO)) } else { None } }

/// Takes the area at `path` out; its sibling takes the parent's place. The root cannot be removed.
fn remove_area(root: &mut Node, path: &[u8]) -> Option<()> {
    let (last, parent_path) = path.split_last()?;
    let parent = node_at_mut(root, parent_path)?;
    let sibling = match &*parent {
        Node::Split { a, b, .. } => if *last == 0 { (**b).clone() } else { (**a).clone() },
        _ => return None,
    };
    *parent = sibling;
    Some(())
}

fn area_ref<'a>(l: &'a Layout, p: &[u8]) -> Option<&'a Node> { node_at(&l.root, p).filter(|n| matches!(n, Node::Area { .. })) }

pub fn apply(l: &Layout, op: &Op) -> Option<Layout> {
    let mut t = l.clone();
    match op {
        Op::Split { path, axis, ratio, kind } => {
            let ratio = ratio_ok(*ratio)?;
            if all_kinds(l).contains(kind) { return None; }
            area_ref(l, path)?;
            let n = node_at_mut(&mut t.root, path)?;
            let old = n.clone();
            *n = Node::Split { axis: *axis, ratio, a: Box::new(old), b: Box::new(area(&[*kind])) };
        }
        Op::Join { keep, remove } => {
            if keep.is_empty() || keep.len() != remove.len() || keep[..keep.len() - 1] != remove[..remove.len() - 1] || keep == remove { return None; }
            let (Some(Node::Area { tabs: kt, active, collapsed }), Some(Node::Area { tabs: rt, .. })) = (area_ref(l, keep), area_ref(l, remove)) else { return None };
            let mut tabs = kt.clone(); tabs.extend(rt.iter().copied());
            let merged = Node::Area { tabs, active: *active, collapsed: *collapsed };
            *node_at_mut(&mut t.root, &keep[..keep.len() - 1])? = merged;
        }
        Op::Swap { a, b } => {
            if a == b { return None; }
            let (na, nb) = (area_ref(l, a)?.clone(), area_ref(l, b)?.clone());
            *node_at_mut(&mut t.root, a)? = nb;
            *node_at_mut(&mut t.root, b)? = na;
        }
        Op::MoveTab { from, tab, to, index } => {
            let Some(Node::Area { tabs: ft, .. }) = area_ref(l, from) else { return None };
            if *tab >= ft.len() { return None; }
            let kind = ft[*tab];
            area_ref(l, to)?;
            if from == to {
                let Node::Area { tabs, active, .. } = node_at_mut(&mut t.root, to)? else { return None };
                tabs.remove(*tab);
                let i = (*index).min(tabs.len());
                tabs.insert(i, kind); *active = i;
            } else {
                {
                    let Node::Area { tabs, active, .. } = node_at_mut(&mut t.root, to)? else { return None };
                    let i = (*index).min(tabs.len());
                    tabs.insert(i, kind); *active = i;
                }
                let emptied = {
                    let Node::Area { tabs, active, .. } = node_at_mut(&mut t.root, from)? else { return None };
                    tabs.remove(*tab);
                    if tabs.is_empty() { true } else { if *active >= tabs.len() { *active = tabs.len() - 1; } false }
                };
                if emptied { remove_area(&mut t.root, from)?; }
            }
        }
        Op::Resize { path, ratio } => {
            let ratio = ratio_ok(*ratio)?;
            match node_at_mut(&mut t.root, path)? { Node::Split { ratio: r, .. } => *r = ratio, _ => return None }
        }
        Op::SetCollapsed { path, collapsed } => {
            match node_at_mut(&mut t.root, path)? { Node::Area { collapsed: c, .. } => *c = *collapsed, _ => return None }
        }
        Op::Close { path } => {
            let Some(Node::Area { tabs, .. }) = area_ref(l, path) else { return None };
            if tabs.contains(&Kind::Preview) || path.is_empty() { return None; }
            remove_area(&mut t.root, path)?;
        }
    }
    Some(t)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

/// Where each area is drawn in a `w` x `h` window (h split = side by side, v split = stacked).
pub fn rects(l: &Layout, w: f64, h: f64) -> Vec<(Path, Rect)> {
    fn go(n: &Node, r: Rect, p: &mut Path, out: &mut Vec<(Path, Rect)>) {
        match n {
            Node::Area { .. } => out.push((p.clone(), r)),
            Node::Split { axis, ratio, a, b } => {
                let (ra, rb) = match axis {
                    Axis::H => (Rect { w: r.w * ratio, ..r }, Rect { x: r.x + r.w * ratio, w: r.w * (1.0 - ratio), ..r }),
                    Axis::V => (Rect { h: r.h * ratio, ..r }, Rect { y: r.y + r.h * ratio, h: r.h * (1.0 - ratio), ..r }),
                };
                p.push(0); go(a, ra, p, out); p.pop(); p.push(1); go(b, rb, p, out); p.pop();
            }
        }
    }
    let mut out = vec![]; go(&l.root, Rect { x: 0.0, y: 0.0, w, h }, &mut vec![], &mut out); out
}
