//! The layout of the movable areas as data (stage 1; no screen uses it yet). The Swift twin is
//! Sources/SyncPlayer/LayoutTree.swift, and docs/design/layout-vectors.json keeps the two giving the
//! same results. The rules are written in docs/design/layout-schema.md. This is a per-PC setting,
//! never part of a show.
//!
//! A node is addressed by its path from the root: "" is the root, then one "a" or "b" per split.
//! Every operation gives a new tree, or `None` when it is not allowed.

use serde_json::{json, Value};

pub const VERSION: u64 = 1;
pub const MIN_RATIO: f64 = 0.05;
pub const MAX_RATIO: f64 = 0.95;
/// The most splits above any area.
pub const MAX_DEPTH: usize = 32;

/// What can be placed in an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Preview,
    Layers,
    Screens,
    Footage,
    Properties,
    Slice,
    SeatMap,
    Audio,
    Debug,
    Setup,
    Guide,
}

impl PanelKind {
    pub const ALL: [PanelKind; 11] = [
        PanelKind::Preview,
        PanelKind::Layers,
        PanelKind::Screens,
        PanelKind::Footage,
        PanelKind::Properties,
        PanelKind::Slice,
        PanelKind::SeatMap,
        PanelKind::Audio,
        PanelKind::Debug,
        PanelKind::Setup,
        PanelKind::Guide,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PanelKind::Preview => "preview",
            PanelKind::Layers => "layers",
            PanelKind::Screens => "screens",
            PanelKind::Footage => "footage",
            PanelKind::Properties => "properties",
            PanelKind::Slice => "slice",
            PanelKind::SeatMap => "seatMap",
            PanelKind::Audio => "audio",
            PanelKind::Debug => "debug",
            PanelKind::Setup => "setup",
            PanelKind::Guide => "guide",
        }
    }

    pub fn from_name(name: &str) -> Option<PanelKind> {
        PanelKind::ALL.into_iter().find(|k| k.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    H,
    V,
}

impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Axis::H => "h",
            Axis::V => "v",
        }
    }

    pub fn from_name(name: &str) -> Option<Axis> {
        match name {
            "h" => Some(Axis::H),
            "v" => Some(Axis::V),
            _ => None,
        }
    }
}

/// A leaf: panels as tabs, one of them shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub tabs: Vec<PanelKind>,
    pub active: usize,
    pub collapsed: bool,
}

impl Area {
    pub fn new(tabs: &[PanelKind]) -> Area {
        Area { tabs: tabs.to_vec(), active: 0, collapsed: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Split { axis: Axis, ratio: f64, a: Box<Node>, b: Box<Node> },
    Area(Area),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub root: Node,
}

fn split_node(axis: Axis, ratio: f64, a: Node, b: Node) -> Node {
    Node::Split { axis, ratio, a: Box::new(a), b: Box::new(b) }
}

fn clamp(ratio: f64) -> f64 {
    ratio.clamp(MIN_RATIO, MAX_RATIO)
}

impl Default for Layout {
    /// Today's window: Layers / Footage at the left, the preview over its bottom tabs in the middle,
    /// Properties / Setup / Guide at the right.
    fn default() -> Layout {
        use PanelKind::*;
        let area = |tabs: &[PanelKind]| Node::Area(Area::new(tabs));
        Layout {
            root: split_node(
                Axis::H,
                0.21,
                area(&[Layers, Footage]),
                split_node(
                    Axis::H,
                    0.59,
                    split_node(Axis::V, 0.73, area(&[Preview]), area(&[Screens, SeatMap, Audio, Debug])),
                    area(&[Properties, Setup, Guide]),
                ),
            ),
        }
    }
}

impl Layout {
    /// The area becomes a split: the area first, a new area with `kind` second.
    pub fn split(&self, path: &str, axis: Axis, ratio: f64, kind: PanelKind) -> Option<Layout> {
        if kind == PanelKind::Preview || !ratio.is_finite() || path.len() >= MAX_DEPTH {
            return None;
        }
        let old = self.area(path)?.clone();
        let new = split_node(axis, clamp(ratio), Node::Area(old), Node::Area(Area::new(&[kind])));
        self.replacing(path, new)
    }

    /// Two areas of the same split become one: `keep` takes over `remove`'s tabs.
    pub fn join(&self, keep: &str, remove: &str) -> Option<Layout> {
        if keep == remove || keep.is_empty() || remove.is_empty() {
            return None;
        }
        let mut kept = self.area(keep)?.clone();
        let gone = self.area(remove)?;
        let parent = &keep[..keep.len() - 1];
        if parent != &remove[..remove.len() - 1] {
            return None;
        }
        kept.tabs.extend_from_slice(&gone.tabs);
        self.replacing(parent, Node::Area(kept))
    }

    /// Two areas change places.
    pub fn swap(&self, first: &str, second: &str) -> Option<Layout> {
        if first == second {
            return None;
        }
        let x = self.area(first)?.clone();
        let y = self.area(second)?.clone();
        self.replacing(first, Node::Area(y))?.replacing(second, Node::Area(x))
    }

    /// One tab goes to place `index` of area `to` and is shown there. Within one area, `index` counts
    /// after the tab has been taken out. An area left with no tab goes away.
    pub fn move_tab(&self, from: &str, tab: usize, to: &str, index: usize) -> Option<Layout> {
        let mut source = self.area(from)?.clone();
        let mut target = self.area(to)?.clone();
        if tab >= source.tabs.len() {
            return None;
        }
        let kind = source.tabs.remove(tab);
        if tab < source.active {
            source.active -= 1;
        }
        source.active = source.active.min(source.tabs.len().saturating_sub(1));
        if from == to {
            target = source.clone();
        }
        if index > target.tabs.len() {
            return None;
        }
        target.tabs.insert(index, kind);
        target.active = index;
        let moved = self.replacing(to, Node::Area(target))?;
        if from == to {
            Some(moved)
        } else if source.tabs.is_empty() {
            moved.removing(from)
        } else {
            moved.replacing(from, Node::Area(source))
        }
    }

    /// A new size for a split, kept inside the allowed range.
    pub fn resize(&self, path: &str, ratio: f64) -> Option<Layout> {
        if !ratio.is_finite() {
            return None;
        }
        match self.node(path)? {
            Node::Split { axis, a, b, .. } => {
                let new = Node::Split { axis: *axis, ratio: clamp(ratio), a: a.clone(), b: b.clone() };
                self.replacing(path, new)
            }
            Node::Area(_) => None,
        }
    }

    pub fn set_collapsed(&self, path: &str, collapsed: bool) -> Option<Layout> {
        let mut x = self.area(path)?.clone();
        x.collapsed = collapsed;
        self.replacing(path, Node::Area(x))
    }

    /// The area goes away and its neighbour takes its room. Not the last area, not the preview's.
    pub fn close(&self, path: &str) -> Option<Layout> {
        if self.area(path)?.tabs.contains(&PanelKind::Preview) {
            return None;
        }
        self.removing(path)
    }

    pub fn node(&self, path: &str) -> Option<&Node> {
        let mut node = &self.root;
        for step in path.chars() {
            node = match (node, step) {
                (Node::Split { a, .. }, 'a') => a,
                (Node::Split { b, .. }, 'b') => b,
                _ => return None,
            };
        }
        Some(node)
    }

    pub fn area(&self, path: &str) -> Option<&Area> {
        match self.node(path)? {
            Node::Area(x) => Some(x),
            Node::Split { .. } => None,
        }
    }

    /// The node at `path` replaced by `new` (the drawing's helpers: another tab shown, a divider moved).
    pub fn with_node(&self, path: &str, new: Node) -> Option<Layout> {
        self.replacing(path, new)
    }

    /// Every area with its path, in drawing order ("a" before "b").
    pub fn areas(&self) -> Vec<(String, &Area)> {
        fn walk<'a>(node: &'a Node, path: String, out: &mut Vec<(String, &'a Area)>) {
            match node {
                Node::Area(x) => out.push((path, x)),
                Node::Split { a, b, .. } => {
                    walk(a, format!("{path}a"), out);
                    walk(b, format!("{path}b"), out);
                }
            }
        }
        let mut out = vec![];
        walk(&self.root, String::new(), &mut out);
        out
    }

    /// The first area that has `kind`, and the tab's place in it.
    pub fn find(&self, kind: PanelKind) -> Option<(String, usize)> {
        self.areas().into_iter().find_map(|(p, x)| x.tabs.iter().position(|k| *k == kind).map(|i| (p, i)))
    }

    fn replacing(&self, path: &str, new: Node) -> Option<Layout> {
        let mut out = self.clone();
        let mut node = &mut out.root;
        for step in path.chars() {
            node = match (node, step) {
                (Node::Split { a, .. }, 'a') => a,
                (Node::Split { b, .. }, 'b') => b,
                _ => return None,
            };
        }
        *node = new;
        Some(out)
    }

    /// Takes the node out: its parent split is replaced by the other side.
    fn removing(&self, path: &str) -> Option<Layout> {
        let last = path.chars().last()?;
        let parent = &path[..path.len() - last.len_utf8()];
        match self.node(parent)? {
            Node::Split { a, b, .. } => {
                let other = if last == 'a' { b } else { a };
                self.replacing(parent, (**other).clone())
            }
            Node::Area(_) => None,
        }
    }

    pub fn to_value(&self) -> Value {
        json!({ "version": VERSION, "root": node_value(&self.root) })
    }

    pub fn to_json(&self) -> String {
        self.to_value().to_string()
    }

    /// Anything that cannot be read as a good tree gives the default.
    pub fn load(text: &str) -> Layout {
        serde_json::from_str::<Value>(text).ok().and_then(|v| Layout::parse(&v)).unwrap_or_default()
    }

    /// `None`: not a good tree.
    pub fn parse(value: &Value) -> Option<Layout> {
        if value.get("version")?.as_f64()? != VERSION as f64 {
            return None;
        }
        let root = parse_node(value.get("root")?, 0)?;
        (count(&root, PanelKind::Preview) == 1).then_some(Layout { root })
    }
}

fn parse_node(value: &Value, depth: usize) -> Option<Node> {
    let o = value.as_object()?;
    let is_area = o.contains_key("tabs");
    if is_area == o.contains_key("axis") {
        return None;
    }
    if is_area {
        let names = o.get("tabs")?.as_array()?;
        let tabs = names.iter().map(|n| n.as_str().and_then(PanelKind::from_name)).collect::<Option<Vec<_>>>()?;
        let active = o.get("active")?.as_f64()?;
        let collapsed = o.get("collapsed")?.as_bool()?;
        if tabs.is_empty() || active != active.round() {
            return None;
        }
        let active = active.clamp(0.0, (tabs.len() - 1) as f64) as usize;
        return Some(Node::Area(Area { tabs, active, collapsed }));
    }
    if depth >= MAX_DEPTH {
        return None;
    }
    let axis = Axis::from_name(o.get("axis")?.as_str()?)?;
    let ratio = o.get("ratio")?.as_f64()?;
    if !(MIN_RATIO..=MAX_RATIO).contains(&ratio) {
        return None;
    }
    let a = parse_node(o.get("a")?, depth + 1)?;
    let b = parse_node(o.get("b")?, depth + 1)?;
    Some(split_node(axis, ratio, a, b))
}

fn node_value(node: &Node) -> Value {
    match node {
        Node::Area(x) => json!({
            "tabs": x.tabs.iter().map(|k| k.name()).collect::<Vec<_>>(),
            "active": x.active,
            "collapsed": x.collapsed,
        }),
        Node::Split { axis, ratio, a, b } => json!({
            "axis": axis.name(),
            "ratio": ratio,
            "a": node_value(a),
            "b": node_value(b),
        }),
    }
}

fn count(node: &Node, kind: PanelKind) -> usize {
    match node {
        Node::Area(x) => x.tabs.iter().filter(|k| **k == kind).count(),
        Node::Split { a, b, .. } => count(a, kind) + count(b, kind),
    }
}

/// A named layout (the tabs of workspaces, later).
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub layout: Layout,
    pub locked: bool,
}

impl Workspace {
    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "icon": self.icon,
            "layout": self.layout.to_value(),
            "locked": self.locked,
        })
    }

    /// `None` when a field is missing; a broken layout inside becomes the default one.
    pub fn parse(value: &Value) -> Option<Workspace> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Workspace {
            id: text("id")?,
            name: text("name")?,
            icon: text("icon")?,
            layout: Layout::parse(value.get("layout")?).unwrap_or_default(),
            locked: value.get("locked")?.as_bool()?,
        })
    }
}
