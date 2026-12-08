import Foundation

// Where each area of a layout is drawn (pure arithmetic; the Rust twin is cross/proto/src/layout_geometry.rs,
// and docs/design/layout-geometry-vectors.json keeps the two giving the same numbers).

struct LayoutRect: Equatable {
    var x: Double
    var y: Double
    var width: Double
    var height: Double
}

struct LayoutPlace: Equatable {
    /// The node's path from the root ("" is the root, then "a" / "b").
    var path: String
    var rect: LayoutRect
}

struct LayoutFrames: Equatable {
    var areas: [LayoutPlace] = []
    /// The divider of each split.
    var handles: [LayoutPlace] = []
    /// Areas narrower or lower than `minSide`.
    var tooSmall: [String] = []
}

extension PanelLayout {
    static let defaultMinSide = 120.0

    /// The areas and the dividers fill a width × height window with no gap and no overlap. Each divider is
    /// `handle` thick, centred on the split's ratio; the two sides give up half of it each. Collapsed areas
    /// are laid out like the others (the drawing decides what to do with them).
    func rects(width: Double, height: Double, handle: Double, minSide: Double = defaultMinSide) -> LayoutFrames {
        var out = LayoutFrames()
        func walk(_ node: LayoutNode, _ path: String, _ r: LayoutRect) {
            switch node {
            case .area:
                out.areas.append(LayoutPlace(path: path, rect: r))
                if r.width < minSide || r.height < minSide { out.tooSmall.append(path) }
            case .split(let axis, let ratio, let a, let b):
                let length = axis == .h ? r.width : r.height
                let thick = min(max(handle, 0), length)
                let middle = min(max(length * ratio, thick / 2), length - thick / 2)
                let first = middle - thick / 2
                let second = length - middle - thick / 2
                func part(_ start: Double, _ size: Double) -> LayoutRect {
                    axis == .h ? LayoutRect(x: r.x + start, y: r.y, width: size, height: r.height)
                               : LayoutRect(x: r.x, y: r.y + start, width: r.width, height: size)
                }
                out.handles.append(LayoutPlace(path: path, rect: part(first, thick)))
                walk(a, path + "a", part(0, first))
                walk(b, path + "b", part(first + thick, second))
            }
        }
        walk(root, "", LayoutRect(x: 0, y: 0, width: max(width, 0), height: max(height, 0)))
        return out
    }
}
