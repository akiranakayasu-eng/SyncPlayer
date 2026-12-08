//! How the layout tree is put on screen (the Mac's LayoutDraw.swift): hidden and collapsed areas, smallest sizes,
//! and where a dragged divider sets the ratio. Pure arithmetic over syncplayer_proto::layout.

use syncplayer_proto::layout::{Axis, Layout, Node, PanelKind, MAX_RATIO, MIN_RATIO};

/// The dividers are as thick as the gaps they replace; a collapsed area keeps a strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub handle_h: f64,
    pub handle_v: f64,
    pub strip: f64,
}

impl Default for Spec {
    fn default() -> Spec { Spec { handle_h: 6.0, handle_v: 6.0, strip: 24.0 } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

#[derive(Clone, Debug, PartialEq)]
pub struct DrawnArea {
    pub path: String,
    pub rect: Rect,
    pub hidden: bool,
    /// Set for a collapsed area: the axis of the split that made it a strip.
    pub strip: Option<Axis>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawnHandle {
    pub path: String,
    pub axis: Axis,
    pub rect: Rect,
    /// The first side's size now, the room given to it that is not its own, and the length the ratio refers to.
    pub first: f64,
    pub given: f64,
    pub base: f64,
    pub thick: f64,
    /// The smallest and largest first side.
    pub low: f64,
    pub high: f64,
    pub draggable: bool,
}

impl DrawnHandle {
    /// The ratio that makes the first side `new_first` long.
    pub fn ratio_for(&self, new_first: f64) -> f64 {
        let f = new_first.clamp(self.low, self.high.max(self.low));
        if self.base > 0.0 { (f - self.given + self.thick / 2.0) / self.base } else { 0.5 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub areas: Vec<DrawnArea>,
    pub handles: Vec<DrawnHandle>,
}

/// The smallest width and height an area showing this panel is drawn with, while there is room.
pub fn smallest(kind: PanelKind) -> (f64, f64) {
    use PanelKind::*;
    match kind {
        Preview => (260.0, 210.0),
        Layers | Footage => (200.0, 70.0),
        Properties | Setup | Guide | Slice => (260.0, 70.0),
        Screens | SeatMap | Audio | Debug => (200.0, 70.0),
    }
}

fn areas_of(node: &Node, path: &str) -> Vec<(String, bool, Vec<PanelKind>)> {
    match node {
        Node::Area(x) => vec![(path.to_string(), x.collapsed, x.tabs.clone())],
        Node::Split { a, b, .. } => {
            let mut v = areas_of(a, &format!("{path}a"));
            v.extend(areas_of(b, &format!("{path}b")));
            v
        }
    }
}

fn holds_preview(node: &Node) -> bool { areas_of(node, "").iter().any(|(_, _, t)| t.contains(&PanelKind::Preview)) }

/// Which edge of the window: what Ctrl+0, Ctrl+Alt+0 and Ctrl+Shift+Y hide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge { Left, Right, Bottom }

/// The areas at one edge of the window, never the preview's.
pub fn areas_on(layout: &Layout, edge: Edge) -> Vec<String> {
    let side = 1000.0;
    let f = syncplayer_proto::layout_geometry::rects(layout, side, side, 0.0, 0.0);
    f.areas.iter().filter(|p| {
        let r = p.rect;
        let Some(x) = layout.area(&p.path) else { return false };
        if x.tabs.contains(&PanelKind::Preview) { return false; }
        match edge {
            Edge::Left => r.x < 0.5 && r.x + r.width < side - 0.5,
            Edge::Right => r.x + r.width > side - 0.5 && r.x > 0.5,
            Edge::Bottom => r.y + r.height > side - 0.5 && r.y > 0.5,
        }
    }).map(|p| p.path.clone()).collect()
}

/// Shows tab `tab` of the area at `path`.
pub fn activate(layout: &Layout, path: &str, tab: usize) -> Option<Layout> {
    let x = layout.area(path)?;
    if tab >= x.tabs.len() { return None; }
    if x.active == tab { return Some(layout.clone()); }
    let mut y = x.clone();
    y.active = tab;
    layout.with_node(path, Node::Area(y))
}

/// Shows `kind` wherever it is (and opens its area when collapsed).
pub fn show_kind(layout: &Layout, kind: PanelKind) -> Option<Layout> {
    let (path, tab) = layout.find(kind)?;
    let l = activate(layout, &path, tab)?;
    l.set_collapsed(&path, false)
}

/// Whether `kind` is the shown tab of an area that is open and not hidden.
pub fn kind_shown(layout: &Layout, kind: PanelKind, hidden: &[String]) -> bool {
    layout.areas().iter().any(|(p, x)| !x.collapsed && !hidden.contains(p) && x.tabs.get(x.active) == Some(&kind))
}

/// Where everything goes in a width × height space. `hidden` areas take no room. Room freed by a hidden or
/// collapsed area goes to the side with the preview, so the other columns keep their size.
pub fn drawn(layout: &Layout, width: f64, height: f64, hidden: &[String], spec: Spec) -> Drawn {
    let mut out = Drawn::default();
    let gone = |node: &Node, path: &str| areas_of(node, path).iter().all(|(p, _, _)| hidden.contains(p));
    let folded = |node: &Node, path: &str| {
        let shown: Vec<_> = areas_of(node, path).into_iter().filter(|(p, _, _)| !hidden.contains(p)).collect();
        !shown.is_empty() && shown.iter().all(|(_, c, _)| *c)
    };
    fn least(node: &Node, path: &str, axis: Axis, hidden: &[String], spec: Spec) -> f64 {
        if areas_of(node, path).iter().all(|(p, _, _)| hidden.contains(p)) { return 0.0; }
        match node {
            Node::Area(x) => {
                if x.collapsed { return spec.strip; }
                x.tabs.iter().map(|k| if axis == Axis::H { smallest(*k).0 } else { smallest(*k).1 }).fold(0.0, f64::max)
            }
            Node::Split { axis: way, a, b, .. } => {
                let (pa, pb) = (format!("{path}a"), format!("{path}b"));
                let (la, lb) = (least(a, &pa, axis, hidden, spec), least(b, &pb, axis, hidden, spec));
                if *way != axis { return la.max(lb); }
                let ga = areas_of(a, &pa).iter().all(|(p, _, _)| hidden.contains(p));
                let gb = areas_of(b, &pb).iter().all(|(p, _, _)| hidden.contains(p));
                let thick = if ga || gb { 0.0 } else if *way == Axis::H { spec.handle_h } else { spec.handle_v };
                la + lb + thick
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn walk(node: &Node, path: &str, rect: Rect, base: (f64, f64), strip: Option<Axis>, hidden: &[String], spec: Spec, out: &mut Drawn,
            gone: &dyn Fn(&Node, &str) -> bool, folded: &dyn Fn(&Node, &str) -> bool) {
        match node {
            Node::Area(x) => out.areas.push(DrawnArea { path: path.to_string(), rect, hidden: false, strip: if x.collapsed { strip } else { None } }),
            Node::Split { axis, ratio, a, b } => {
                let (pa, pb) = (format!("{path}a"), format!("{path}b"));
                let h = *axis == Axis::H;
                let length = if h { rect.w } else { rect.h };
                let own = if h { base.0 } else { base.1 };
                let part = |start: f64, size: f64| if h { Rect { x: rect.x + start, y: rect.y, w: size, h: rect.h } } else { Rect { x: rect.x, y: rect.y + start, w: rect.w, h: size } };
                let child = |size: f64| if h { (size, base.1) } else { (base.0, size) };
                let thick = (if h { spec.handle_h } else { spec.handle_v }).min(length);
                let own_a = (own * ratio - thick / 2.0).max(0.0);
                let own_b = (own - own * ratio - thick / 2.0).max(0.0);
                let (gone_a, gone_b) = (gone(a, &pa), gone(b, &pb));
                if gone_a || gone_b {
                    let hide = |n: &Node, p: &str, out: &mut Drawn| for (q, _, _) in areas_of(n, p) {
                        out.areas.push(DrawnArea { path: q, rect: Rect { x: rect.x, y: rect.y, w: 0.0, h: 0.0 }, hidden: true, strip: None });
                    };
                    if gone_a { hide(a, &pa, out) } else { walk(a, &pa, rect, child(if gone_b { own_a } else { own }), strip, hidden, spec, out, gone, folded) }
                    if gone_b { hide(b, &pb, out) } else { walk(b, &pb, rect, child(if gone_a { own_b } else { own }), strip, hidden, spec, out, gone, folded) }
                    return;
                }
                let room = length - thick;
                let (fold_a, fold_b) = (folded(a, &pa), folded(b, &pb));
                let (min_a, min_b) = (least(a, &pa, *axis, hidden, spec), least(b, &pb, *axis, hidden, spec));
                let extra = length - own;
                let mut given = 0.0;
                let mut first;
                if fold_a && !fold_b {
                    first = min_a.min(room);
                } else if fold_b && !fold_a {
                    first = (room - min_b).max(0.0);
                } else {
                    if holds_preview(a) { first = own_a + extra; given = extra; }
                    else if holds_preview(b) { first = own_a; }
                    else { first = own_a + extra * ratio; given = extra * ratio; }
                    if min_a + min_b <= room { first = first.max(min_a).min(room - min_b); }
                    else { first = room * min_a / (min_a + min_b).max(1.0); }
                }
                first = first.min(room).max(0.0);
                let (low, high) = (min_a.min(first), (room - min_b).max(first));
                out.handles.push(DrawnHandle { path: path.to_string(), axis: *axis, rect: part(first, thick), first, given, base: own, thick, low, high, draggable: !fold_a && !fold_b });
                let base_a = (first - given).max(0.0);
                let base_b = (room - first - (extra - given)).max(0.0);
                let either = fold_a || fold_b;
                walk(a, &pa, part(0.0, first), child(if either { first } else { base_a }), Some(*axis), hidden, spec, out, gone, folded);
                walk(b, &pb, part(first + thick, room - first), child(if either { room - first } else { base_b }), Some(*axis), hidden, spec, out, gone, folded);
            }
        }
    }
    let (w, h) = (width.max(0.0), height.max(0.0));
    walk(&layout.root, "", Rect { x: 0.0, y: 0.0, w, h }, (w, h), None, hidden, spec, &mut out, &gone, &folded);
    out
}

/// The layout after the divider `handle` is dragged so that its first side is `new_first` long. Only the two
/// areas touching the divider change size: dividers further away stay where they are.
pub fn moving(layout: &Layout, handle: &DrawnHandle, new_first: f64) -> Option<Layout> {
    let Some(Node::Split { axis, ratio, a, b }) = layout.node(&handle.path) else { return None };
    if handle.base <= 0.0 { return None; }
    let thick = handle.thick;
    let axis = *axis;
    let wanted = handle.ratio_for(new_first).clamp(MIN_RATIO, MAX_RATIO);
    fn follow(node: &Node, axis: Axis, thick: f64, old: f64, new: f64, start_moved: bool) -> Node {
        let Node::Split { axis: way, ratio: r, a, b } = node else { return node.clone() };
        if *way != axis {
            return Node::Split { axis: *way, ratio: *r, a: Box::new(follow(a, axis, thick, old, new, start_moved)), b: Box::new(follow(b, axis, thick, old, new, start_moved)) };
        }
        if new <= 0.0 { return node.clone(); }
        let (a_old, b_old) = (old * r - thick / 2.0, old - old * r - thick / 2.0);
        let (mut na, mut nb) = ((**a).clone(), (**b).clone());
        let next;
        if start_moved {
            next = ((new - b_old - thick / 2.0) / new).clamp(MIN_RATIO, MAX_RATIO);
            na = follow(a, axis, thick, a_old, new * next - thick / 2.0, true);
        } else {
            next = (old * r / new).clamp(MIN_RATIO, MAX_RATIO);
            nb = follow(b, axis, thick, b_old, new - new * next - thick / 2.0, false);
        }
        Node::Split { axis: *way, ratio: next, a: Box::new(na), b: Box::new(nb) }
    }
    let (half, length) = (thick / 2.0, handle.base);
    let new_a = follow(a, axis, thick, length * ratio - half, length * wanted - half, false);
    let new_b = follow(b, axis, thick, length - length * ratio - half, length - length * wanted - half, true);
    layout.with_node(&handle.path, Node::Split { axis, ratio: wanted, a: Box::new(new_a), b: Box::new(new_b) })
}

/// Today's window as ratios for a width × height space: the left column, the right column and the panel under
/// the preview in points (what this PC kept before the layout could be changed).
pub fn fitted(width: f64, height: f64, left: f64, right: f64, bottom: f64, spec: Spec) -> Layout {
    let ratio = |length: f64, first: f64, thick: f64, fallback: f64| if length > 0.0 { ((first + thick / 2.0) / length).clamp(MIN_RATIO, MAX_RATIO) } else { fallback };
    let rest = width - left - spec.handle_h;
    let mut out = Layout::default();
    out = out.resize("", ratio(width, left, spec.handle_h, 0.21)).unwrap_or(out);
    out = out.resize("b", ratio(rest, rest - spec.handle_h - right, spec.handle_h, 0.59)).unwrap_or(out);
    out = out.resize("ba", ratio(height, height - spec.handle_v - bottom, spec.handle_v, 0.73)).unwrap_or(out);
    out
}

// Changing the areas with the pointer (the Mac's LayoutEdit.swift): what a drag from an area's corner does, and a
// tab dropped on an edge.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner { TopLeft, TopRight, BottomLeft, BottomRight }

impl Corner {
    pub const ALL: [Corner; 4] = [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight];
    pub fn is_left(self) -> bool { matches!(self, Corner::TopLeft | Corner::BottomLeft) }
    pub fn is_top(self) -> bool { matches!(self, Corner::TopLeft | Corner::TopRight) }
}

/// What letting go of a corner would do.
#[derive(Clone, Debug, PartialEq)]
pub enum CornerAction {
    /// The area is divided; the new area takes `share` of it, on the left / top when `new_first`.
    Split { path: String, axis: Axis, share: f64, new_first: bool },
    /// `keep` grows over `remove`, which goes away (its tabs come along).
    Join { keep: String, remove: String },
    /// The two areas change places.
    Swap(String, String),
}

/// Where on an area a dragged tab is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropZone { Tab, Left, Right, Top, Bottom }

impl DropZone {
    /// The outer quarter on each side divides the area; the rest adds a tab.
    pub fn at(x: f64, y: f64, r: &Rect) -> DropZone {
        if r.w <= 0.0 || r.h <= 0.0 { return DropZone::Tab; }
        let edges = [(DropZone::Left, (x - r.x) / r.w), (DropZone::Right, (r.x + r.w - x) / r.w), (DropZone::Top, (y - r.y) / r.h), (DropZone::Bottom, (r.y + r.h - y) / r.h)];
        let near = edges.iter().fold(edges[0], |m, e| if e.1 < m.1 { *e } else { m });
        if near.1 < 0.25 { near.0 } else { DropZone::Tab }
    }

    /// The part of the area the new one would take (for the highlight).
    pub fn part(self, r: &Rect) -> Rect {
        match self {
            DropZone::Tab => *r,
            DropZone::Left => Rect { w: r.w / 2.0, ..*r },
            DropZone::Right => Rect { x: r.x + r.w / 2.0, w: r.w / 2.0, ..*r },
            DropZone::Top => Rect { h: r.h / 2.0, ..*r },
            DropZone::Bottom => Rect { y: r.y + r.h / 2.0, h: r.h / 2.0, ..*r },
        }
    }
}

/// What a new area made from one showing this panel shows (the preview is never twice).
pub fn copied(kind: PanelKind) -> PanelKind { if kind == PanelKind::Preview { PanelKind::Screens } else { kind } }

/// The most areas a window can usefully hold.
pub const MOST_AREAS: usize = 16;

fn parent(path: &str) -> &str { &path[..path.len().saturating_sub(1)] }

/// What a corner drag from `start` to `point` would do, or None. `swapping`: Ctrl is held.
pub fn corner_action(layout: &Layout, path: &str, corner: Corner, start: (f64, f64), point: (f64, f64), swapping: bool, areas: &[DrawnArea]) -> Option<CornerAction> {
    let me = areas.iter().find(|a| a.path == path && !a.hidden)?;
    let mine = layout.area(path)?;
    if mine.collapsed { return None; }
    let r = me.rect;
    let under = areas.iter().find(|a| !a.hidden && point.0 >= a.rect.x && point.0 < a.rect.x + a.rect.w && point.1 >= a.rect.y && point.1 < a.rect.y + a.rect.h)?.path.clone();
    if swapping { return if under == path { None } else { Some(CornerAction::Swap(path.to_string(), under)) }; }
    if under != path {
        // only the other half of the same split, and never the preview's area
        if path.is_empty() || parent(path) != parent(&under) || under.len() != path.len() { return None; }
        if layout.area(&under)?.tabs.contains(&PanelKind::Preview) { return None; }
        return Some(CornerAction::Join { keep: path.to_string(), remove: under });
    }
    let (dx, dy) = (point.0 - start.0, point.1 - start.1);
    if dx.abs().max(dy.abs()) < 24.0 || layout.areas().len() >= MOST_AREAS || path.len() >= syncplayer_proto::layout::MAX_DEPTH { return None; }
    let axis = if dx.abs() >= dy.abs() { Axis::H } else { Axis::V };
    let new_first = if axis == Axis::H { corner.is_left() } else { corner.is_top() };
    let length = if axis == Axis::H { r.w } else { r.h };
    let offset = if axis == Axis::H { point.0 - r.x } else { point.1 - r.y };
    let new_size = if new_first { offset } else { length - offset };
    let kind = mine.tabs[mine.active.min(mine.tabs.len() - 1)];
    let least = |k: PanelKind| if axis == Axis::H { smallest(k).0 } else { smallest(k).1 };
    let old_least = mine.tabs.iter().map(|k| least(*k)).fold(0.0, f64::max);
    if new_size < least(copied(kind)) || length - new_size < old_least { return None; }
    Some(CornerAction::Split { path: path.to_string(), axis, share: new_size / length, new_first })
}

pub fn applying(layout: &Layout, action: &CornerAction) -> Option<Layout> {
    match action {
        CornerAction::Split { path, axis, share, new_first } => {
            let old = layout.area(path)?;
            let kind = copied(old.tabs[old.active.min(old.tabs.len() - 1)]);
            dividing(layout, path, *axis, *share, *new_first, kind)
        }
        CornerAction::Join { keep, remove } => {
            let gone = layout.area(remove)?.clone();
            let kept = layout.area(keep)?.clone();
            let joined = layout.join(keep, remove)?;
            let at = parent(keep);
            // the panels of the area that goes come along as tabs, except those still seen elsewhere (so a split
            // followed by a join leaves things as they were)
            let elsewhere: Vec<PanelKind> = layout.areas().into_iter().filter(|(p, _)| p != remove && p != keep).flat_map(|(_, x)| x.tabs.clone()).collect();
            let mut x = kept.clone();
            x.tabs.extend(gone.tabs.iter().filter(|k| !kept.tabs.contains(k) && !elsewhere.contains(k)));
            x.collapsed = false;
            joined.with_node(at, Node::Area(x))
        }
        CornerAction::Swap(a, b) => layout.swap(a, b),
    }
}

/// The area becomes two: itself and a new one with `kind` taking `share` of it.
pub fn dividing(layout: &Layout, path: &str, axis: Axis, share: f64, new_first: bool, kind: PanelKind) -> Option<Layout> {
    let two = layout.split(path, axis, 1.0 - share, kind)?;
    if !new_first { return Some(two); }
    two.swap(&format!("{path}a"), &format!("{path}b"))?.resize(path, share)
}

/// Tab `tab` of area `from` dropped on area `to`: added to its tabs, or into a new half of it.
pub fn dropping(layout: &Layout, from: &str, tab: usize, to: &str, zone: DropZone) -> Option<Layout> {
    let mut source = layout.area(from)?.clone();
    let target = layout.area(to)?;
    if tab >= source.tabs.len() { return None; }
    let kind = source.tabs[tab];
    if zone == DropZone::Tab {
        return if from == to { None } else { layout.move_tab(from, tab, to, target.tabs.len()) };
    }
    if kind == PanelKind::Preview || layout.areas().len() >= MOST_AREAS || (from == to && source.tabs.len() <= 1) { return None; }
    source.tabs.remove(tab);
    if tab < source.active { source.active -= 1; }
    source.active = source.active.min(source.tabs.len().saturating_sub(1));
    let axis = if matches!(zone, DropZone::Left | DropZone::Right) { Axis::H } else { Axis::V };
    let first = matches!(zone, DropZone::Left | DropZone::Top);
    if source.tabs.is_empty() {
        return dividing(layout, to, axis, 0.5, first, kind)?.close(from);
    }
    dividing(&layout.with_node(from, Node::Area(source))?, to, axis, 0.5, first, kind)
}

/// The shown tab of the area becomes another panel (the preview's tab stays: the panel is added instead).
pub fn showing(layout: &Layout, kind: PanelKind, path: &str) -> Option<Layout> {
    if kind == PanelKind::Preview { return None; }
    let mut x = layout.area(path)?.clone();
    if let Some(i) = x.tabs.iter().position(|k| *k == kind) { return activate(layout, path, i); }
    if x.tabs.get(x.active) == Some(&PanelKind::Preview) { return adding(layout, kind, path); }
    let i = x.active.min(x.tabs.len() - 1);
    x.tabs[i] = kind;
    layout.with_node(path, Node::Area(x))
}

/// One more tab, shown.
pub fn adding(layout: &Layout, kind: PanelKind, path: &str) -> Option<Layout> {
    if kind == PanelKind::Preview { return None; }
    let mut x = layout.area(path)?.clone();
    if let Some(i) = x.tabs.iter().position(|k| *k == kind) { return activate(layout, path, i); }
    x.tabs.push(kind);
    x.active = x.tabs.len() - 1;
    layout.with_node(path, Node::Area(x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area_rect(d: &Drawn, path: &str) -> Rect { d.areas.iter().find(|a| a.path == path).unwrap().rect }

    #[test]
    fn the_default_layout_fills_the_window_like_today() {
        let l = fitted(1360.0, 700.0, 250.0, 380.0, 170.0, Spec::default());
        let d = drawn(&l, 1360.0, 700.0, &[], Spec::default());
        let left = area_rect(&d, "a");
        assert!((left.w - 250.0).abs() < 1.0, "{left:?}");
        let right = area_rect(&d, "bb");
        assert!((right.w - 380.0).abs() < 1.0 && (right.x + right.w - 1360.0).abs() < 0.01, "{right:?}");
        let bottom = area_rect(&d, "bab");
        assert!((bottom.h - 170.0).abs() < 1.0, "{bottom:?}");
        // no gap and no overlap along the top row: left, divider, preview, divider, right
        let preview = area_rect(&d, "baa");
        assert!((preview.x - (left.x + left.w + 6.0)).abs() < 0.01 && (right.x - (preview.x + preview.w + 6.0)).abs() < 0.01);
    }

    #[test]
    fn a_hidden_edge_gives_its_room_to_the_preview() {
        let l = fitted(1360.0, 700.0, 250.0, 380.0, 170.0, Spec::default());
        let hidden = areas_on(&l, Edge::Left);
        assert_eq!(hidden, vec!["a".to_string()]);
        assert_eq!(areas_on(&l, Edge::Right), vec!["bb".to_string()]);
        assert_eq!(areas_on(&l, Edge::Bottom), vec!["bab".to_string()]);
        let d = drawn(&l, 1360.0, 700.0, &hidden, Spec::default());
        assert!(d.areas.iter().any(|a| a.path == "a" && a.hidden));
        let right = area_rect(&d, "bb");
        assert!((right.w - 380.0).abs() < 1.0, "the right column keeps its size: {right:?}");
        assert!(area_rect(&d, "baa").x < 1.0, "the preview takes the left's room");
    }

    #[test]
    fn a_collapsed_area_keeps_a_strip_and_a_dragged_divider_moves_only_its_neighbours() {
        let l = fitted(1360.0, 700.0, 250.0, 380.0, 170.0, Spec::default());
        let c = l.set_collapsed("a", true).unwrap();
        let d = drawn(&c, 1360.0, 700.0, &[], Spec::default());
        let strip = d.areas.iter().find(|a| a.path == "a").unwrap();
        assert_eq!((strip.rect.w, strip.strip), (24.0, Some(Axis::H)));
        // the left divider dragged 50 to the right: the left column grows, the right column stays
        let d = drawn(&l, 1360.0, 700.0, &[], Spec::default());
        let h = d.handles.iter().find(|h| h.path.is_empty()).unwrap().clone();
        let moved = moving(&l, &h, h.first + 50.0).unwrap();
        let d2 = drawn(&moved, 1360.0, 700.0, &[], Spec::default());
        assert!((area_rect(&d2, "a").w - 300.0).abs() < 1.0);
        assert!((area_rect(&d2, "bb").w - 380.0).abs() < 1.0, "{:?}", area_rect(&d2, "bb"));
    }

    #[test]
    fn a_kind_is_shown_where_it_is() {
        let l = Layout::default();
        let s = show_kind(&l, PanelKind::Footage).unwrap();
        assert!(kind_shown(&s, PanelKind::Footage, &[]) && !kind_shown(&s, PanelKind::Layers, &[]));
        assert!(kind_shown(&s, PanelKind::Preview, &[]));
    }

    #[test]
    fn a_corner_splits_joins_and_swaps() {
        let l = fitted(1360.0, 700.0, 250.0, 380.0, 170.0, Spec::default());
        let d = drawn(&l, 1360.0, 700.0, &[], Spec::default());
        let right = area_rect(&d, "bb");
        // from the right column's top-left corner, 300 down: it divides, the new part on top
        let start = (right.x + 1.0, right.y + 1.0);
        let act = corner_action(&l, "bb", Corner::TopLeft, start, (right.x + 20.0, right.y + 300.0), false, &d.areas).unwrap();
        let CornerAction::Split { axis, new_first, share, .. } = act.clone() else { panic!("{act:?}") };
        assert_eq!((axis, new_first), (Axis::V, true));
        assert!((share - 300.0 / right.h).abs() < 0.01);
        // sideways, too narrow for two Properties: nothing
        assert!(corner_action(&l, "bb", Corner::TopLeft, start, (right.x + 150.0, right.y + 20.0), false, &d.areas).is_none());
        let two = applying(&l, &CornerAction::Split { path: "bb".into(), axis: Axis::V, share: 0.5, new_first: false }).unwrap();
        assert_eq!(two.area("bbb").unwrap().tabs, vec![PanelKind::Properties]);
        // and the two halves join back to what it was
        let back = applying(&two, &CornerAction::Join { keep: "bba".into(), remove: "bbb".into() }).unwrap();
        assert_eq!(back.area("bb").unwrap().tabs, l.area("bb").unwrap().tabs);
        // joining over the preview's area is refused, swapping is not
        let left = area_rect(&d, "a");
        let preview = area_rect(&d, "baa");
        assert!(corner_action(&l, "a", Corner::TopRight, (left.x + left.w - 1.0, left.y + 1.0), (preview.x + 50.0, preview.y + 50.0), false, &d.areas).is_none());
        let sw = corner_action(&l, "a", Corner::TopRight, (left.x + left.w - 1.0, left.y + 1.0), (preview.x + 50.0, preview.y + 50.0), true, &d.areas).unwrap();
        let swapped = applying(&l, &sw).unwrap();
        assert_eq!(swapped.area("a").unwrap().tabs, vec![PanelKind::Preview]);
    }

    #[test]
    fn a_tab_dropped_on_an_edge_makes_a_new_half() {
        let l = Layout::default();
        let r = Rect { x: 0.0, y: 0.0, w: 400.0, h: 300.0 };
        assert_eq!(DropZone::at(20.0, 150.0, &r), DropZone::Left);
        assert_eq!(DropZone::at(200.0, 290.0, &r), DropZone::Bottom);
        assert_eq!(DropZone::at(200.0, 150.0, &r), DropZone::Tab);
        // Footage (tab 1 of the left area) onto the right edge of the bottom area
        let n = dropping(&l, "a", 1, "bab", DropZone::Right).unwrap();
        assert_eq!(n.area("a").unwrap().tabs, vec![PanelKind::Layers]);
        assert_eq!(n.area("babb").unwrap().tabs, vec![PanelKind::Footage]);
        // the preview never moves to an edge
        assert!(dropping(&l, "baa", 0, "bab", DropZone::Top).is_none());
        // the area's kind changes from its menu; the preview's area gets a tab instead
        let s = showing(&l, PanelKind::Audio, "bb").unwrap();
        assert_eq!(s.area("bb").unwrap().tabs[0], PanelKind::Audio);
        let p = showing(&l, PanelKind::Debug, "baa").unwrap();
        assert_eq!(p.area("baa").unwrap().tabs, vec![PanelKind::Preview, PanelKind::Debug]);
    }
}
