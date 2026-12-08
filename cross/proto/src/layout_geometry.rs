//! Where each area of a layout is drawn. The Swift twin is Sources/SyncPlayer/LayoutGeometry.swift, and
//! docs/design/layout-geometry-vectors.json keeps the two giving the same numbers.

use crate::layout::{Axis, Layout, Node};

pub const DEFAULT_MIN_SIDE: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The node's path from the root ("" is the root, then "a" / "b").
    pub path: String,
    pub rect: Rect,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frames {
    pub areas: Vec<Place>,
    /// The divider of each split.
    pub handles: Vec<Place>,
    /// Areas narrower or lower than the minimum side.
    pub too_small: Vec<String>,
}

/// The areas and the dividers fill a width x height window with no gap and no overlap. Each divider is
/// `handle` thick, centred on the split's ratio; the two sides give up half of it each. Collapsed areas
/// are laid out like the others (the drawing decides what to do with them).
pub fn rects(layout: &Layout, width: f64, height: f64, handle: f64, min_side: f64) -> Frames {
    let mut out = Frames::default();
    let whole = Rect { x: 0.0, y: 0.0, width: width.max(0.0), height: height.max(0.0) };
    walk(&layout.root, "", whole, handle, min_side, &mut out);
    out
}

fn walk(node: &Node, path: &str, r: Rect, handle: f64, min_side: f64, out: &mut Frames) {
    match node {
        Node::Area(_) => {
            out.areas.push(Place { path: path.to_owned(), rect: r });
            if r.width < min_side || r.height < min_side {
                out.too_small.push(path.to_owned());
            }
        }
        Node::Split { axis, ratio, a, b } => {
            let length = if *axis == Axis::H { r.width } else { r.height };
            let thick = handle.max(0.0).min(length);
            let middle = (length * ratio).max(thick / 2.0).min(length - thick / 2.0);
            let first = middle - thick / 2.0;
            let second = length - middle - thick / 2.0;
            let part = |start: f64, size: f64| match axis {
                Axis::H => Rect { x: r.x + start, y: r.y, width: size, height: r.height },
                Axis::V => Rect { x: r.x, y: r.y + start, width: r.width, height: size },
            };
            out.handles.push(Place { path: path.to_owned(), rect: part(first, thick) });
            walk(a, &format!("{path}a"), part(0.0, first), handle, min_side, out);
            walk(b, &format!("{path}b"), part(first + thick, second), handle, min_side, out);
        }
    }
}
