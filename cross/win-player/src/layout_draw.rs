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
}
