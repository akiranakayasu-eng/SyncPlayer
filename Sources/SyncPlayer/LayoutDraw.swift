import Foundation

// How the layout tree is put on screen: hidden and collapsed areas, smallest sizes, and where a dragged
// divider sets the ratio. Pure arithmetic on top of LayoutGeometry.swift (tested in LayoutDrawTests).

/// The dividers are as thick as the lines they replace: 9 pt between columns, 11 pt between rows.
struct LayoutDrawSpec: Equatable {
    var handleH = 9.0
    var handleV = 11.0
    /// What is left of a collapsed area.
    var strip = 24.0
}

struct DrawnArea: Equatable {
    var path: String
    var rect: LayoutRect
    var hidden = false
    /// Set for a collapsed area: the axis of the split that made it a strip.
    var strip: LayoutAxis?
}

struct DrawnHandle: Equatable {
    var path: String
    var axis: LayoutAxis
    var rect: LayoutRect
    /// For dragging: the first side's size now, the room given to it that is not its own, and the length the
    /// ratio refers to.
    var first: Double
    var given: Double
    var base: Double
    var thick: Double
    /// The smallest and largest first side.
    var range: ClosedRange<Double>
    var draggable: Bool

    /// The same divider, not to be dragged.
    var fixed: DrawnHandle {
        var h = self
        h.draggable = false
        return h
    }

    /// The ratio that makes the first side `newFirst` long.
    func ratio(forFirst newFirst: Double) -> Double {
        let f = min(max(newFirst, range.lowerBound), range.upperBound)
        return base > 0 ? (f - given + thick / 2) / base : 0.5
    }
}

struct DrawnLayout: Equatable {
    var areas: [DrawnArea] = []
    var handles: [DrawnHandle] = []
}

extension PanelKind {
    /// The smallest width and height an area showing this panel is drawn with, while there is room.
    var smallest: (width: Double, height: Double) {
        switch self {
        case .preview: return (260, 210)
        case .layers, .footage: return (250, 70)   // narrower, the rows and the buttons under the list are cut
        case .properties, .setup, .guide, .slice: return (260, 70)
        case .screens, .seatMap, .audio, .debug: return (200, 70)
        }
    }
}

extension LayoutNode {
    /// Every area below, with its path.
    func areas(at path: String = "") -> [(path: String, area: LayoutArea)] {
        switch self {
        case .area(let x): return [(path, x)]
        case .split(_, _, let a, let b): return a.areas(at: path + "a") + b.areas(at: path + "b")
        }
    }

    var holdsPreview: Bool { areas().contains { $0.area.tabs.contains(.preview) } }
}

extension PanelLayout {
    /// The path of the first area that has `kind`, and the tab's place in it.
    func find(_ kind: PanelKind) -> (path: String, tab: Int)? {
        for (path, area) in root.areas() {
            if let i = area.tabs.firstIndex(of: kind) { return (path, i) }
        }
        return nil
    }

    /// Shows tab `tab` of the area at `path`.
    func activate(_ path: String, tab: Int) -> PanelLayout? {
        guard let x = area(at: path), x.tabs.indices.contains(tab) else { return nil }
        if x.active == tab { return self }
        return moveTab(from: path, tab: tab, to: path, index: tab)
    }

    /// A name for each drawn area that stays the same in another layout holding the same panels: the preview's,
    /// or that of the area's panel that comes first in PanelKind's own order, so reordering tabs keeps it
    /// (with a number when two areas get the same name).
    func slots(_ areas: [DrawnArea]) -> [(key: String, drawn: DrawnArea)] {
        var seen: [String: Int] = [:]
        return areas.map { a in
            let tabs = area(at: a.path)?.tabs ?? []
            let name = tabs.contains(.preview) ? "preview" : PanelKind.allCases.first(where: tabs.contains)?.rawValue ?? a.path
            let n = seen[name, default: 0]
            seen[name] = n + 1
            return ("\(name)#\(n)", a)
        }
    }

    /// The area at `path` is replaced (the same panels in another order, or another one shown).
    func replacingArea(_ path: String, with area: LayoutArea) -> PanelLayout? {
        guard self.area(at: path) != nil else { return nil }
        return replacingNode(path, with: .area(area))
    }

    private func replacingNode(_ path: String, with new: LayoutNode) -> PanelLayout? {
        func walk(_ node: LayoutNode, _ rest: Substring) -> LayoutNode? {
            if rest.isEmpty { return new }
            switch node {
            case .area: return nil
            case .split(let axis, let ratio, var a, var b):
                if rest.first == "a", let n = walk(a, rest.dropFirst()) { a = n }
                else if rest.first == "b", let n = walk(b, rest.dropFirst()) { b = n }
                else { return nil }
                return .split(axis: axis, ratio: ratio, a: a, b: b)
            }
        }
        return walk(root, path[...]).map { PanelLayout(root: $0) }
    }

    enum Edge { case left, right, bottom }

    /// The areas at one edge of the window, never the preview's: what ⌘0, ⌥⌘0 and ⇧⌘Y hide.
    func areas(on edge: Edge) -> Set<String> {
        let side = 1000.0
        let f = rects(width: side, height: side, handle: 0, minSide: 0)
        return Set(f.areas.filter { p in
            let r = p.rect
            guard let x = area(at: p.path), !x.tabs.contains(.preview) else { return false }
            switch edge {
            case .left: return r.x < 0.5 && r.x + r.width < side - 0.5
            case .right: return r.x + r.width > side - 0.5 && r.x > 0.5
            case .bottom: return r.y + r.height > side - 0.5 && r.y > 0.5
            }
        }.map(\.path))
    }

    /// Where everything goes in a width × height space. `hidden` areas take no room. Room freed by a hidden or
    /// collapsed area goes to the side with the preview, so the other columns keep their size.
    func drawn(width: Double, height: Double, hidden: Set<String> = [], spec: LayoutDrawSpec = LayoutDrawSpec()) -> DrawnLayout {
        var out = DrawnLayout()

        func gone(_ node: LayoutNode, _ path: String) -> Bool { node.areas(at: path).allSatisfy { hidden.contains($0.path) } }
        func folded(_ node: LayoutNode, _ path: String) -> Bool {
            let shown = node.areas(at: path).filter { !hidden.contains($0.path) }
            return !shown.isEmpty && shown.allSatisfy { $0.area.collapsed }
        }
        func least(_ node: LayoutNode, _ path: String, _ axis: LayoutAxis) -> Double {
            if gone(node, path) { return 0 }
            switch node {
            case .area(let x):
                if x.collapsed { return spec.strip }
                return x.tabs.map { axis == .h ? $0.smallest.width : $0.smallest.height }.max() ?? 0
            case .split(let way, _, let a, let b):
                let la = least(a, path + "a", axis), lb = least(b, path + "b", axis)
                if way != axis { return max(la, lb) }
                let thick = gone(a, path + "a") || gone(b, path + "b") ? 0 : (way == .h ? spec.handleH : spec.handleV)
                return la + lb + thick
            }
        }
        func hide(_ node: LayoutNode, _ path: String, _ at: LayoutRect) {
            for (p, _) in node.areas(at: path) {
                out.areas.append(DrawnArea(path: p, rect: LayoutRect(x: at.x, y: at.y, width: 0, height: 0), hidden: true))
            }
        }
        // `rect` is where the node is drawn; `base` is the size its ratios refer to (smaller than `rect` when a
        // neighbour gave up its room).
        func walk(_ node: LayoutNode, _ path: String, _ rect: LayoutRect, _ base: (w: Double, h: Double), _ strip: LayoutAxis?) {
            switch node {
            case .area(let x):
                out.areas.append(DrawnArea(path: path, rect: rect, strip: x.collapsed ? strip : nil))
            case .split(let axis, let ratio, let a, let b):
                let pa = path + "a", pb = path + "b"
                let length = axis == .h ? rect.width : rect.height
                let own = axis == .h ? base.w : base.h
                func part(_ start: Double, _ size: Double) -> LayoutRect {
                    axis == .h ? LayoutRect(x: rect.x + start, y: rect.y, width: size, height: rect.height)
                               : LayoutRect(x: rect.x, y: rect.y + start, width: rect.width, height: size)
                }
                func child(_ size: Double) -> (w: Double, h: Double) {
                    axis == .h ? (size, base.h) : (base.w, size)
                }
                let thick = min(axis == .h ? spec.handleH : spec.handleV, length)
                let ownA = max(0, own * ratio - thick / 2), ownB = max(0, own - own * ratio - thick / 2)
                let goneA = gone(a, pa), goneB = gone(b, pb)
                if goneA || goneB {
                    if goneA { hide(a, pa, rect) } else { walk(a, pa, rect, child(goneB ? ownA : own), strip) }
                    if goneB { hide(b, pb, rect) } else { walk(b, pb, rect, child(goneA ? ownB : own), strip) }
                    return
                }
                let room = length - thick
                let foldA = folded(a, pa), foldB = folded(b, pb)
                let minA = least(a, pa, axis), minB = least(b, pb, axis)
                let extra = length - own
                var first: Double
                var given = 0.0
                if foldA && !foldB {
                    first = min(minA, room)
                } else if foldB && !foldA {
                    first = max(0, room - minB)
                } else {
                    if a.holdsPreview { first = ownA + extra; given = extra }
                    else if b.holdsPreview { first = ownA }
                    else { first = ownA + extra * ratio; given = extra * ratio }
                    if minA + minB <= room { first = min(max(first, minA), room - minB) }
                    else { first = room * minA / max(minA + minB, 1) }
                }
                first = max(0, min(first, room))
                let low = min(minA, first), high = max(room - minB, first)
                out.handles.append(DrawnHandle(path: path, axis: axis, rect: part(first, thick), first: first, given: given,
                                               base: own, thick: thick, range: low...high, draggable: !foldA && !foldB))
                // A side's own size: what its ratios refer to, without the room it was given.
                let baseA = max(0, first - given), baseB = max(0, room - first - (extra - given))
                walk(a, pa, part(0, first), child(foldA || foldB ? first : baseA), axis)
                walk(b, pb, part(first + thick, room - first), child(foldA || foldB ? room - first : baseB), axis)
            }
        }
        walk(root, "", LayoutRect(x: 0, y: 0, width: max(width, 0), height: max(height, 0)),
             (max(width, 0), max(height, 0)), nil)
        return out
    }

    /// The layout after the divider `handle` is dragged so that its first side is `newFirst` long. Only the two
    /// areas touching the divider change size: dividers further away stay where they are.
    func moving(_ handle: DrawnHandle, toFirst newFirst: Double) -> PanelLayout? {
        guard case .split(let axis, let ratio, let a, let b)? = node(at: handle.path), handle.base > 0 else { return nil }
        let thick = handle.thick
        let wanted = min(max(handle.ratio(forFirst: newFirst), Self.ratioRange.lowerBound), Self.ratioRange.upperBound)
        /// `node` was `old` long along the axis and is now `new` long; its start (or end) is the side that moved.
        func follow(_ node: LayoutNode, _ old: Double, _ new: Double, startMoved: Bool) -> LayoutNode {
            guard case .split(let way, let r, var a, var b) = node else { return node }
            if way != axis {
                return .split(axis: way, ratio: r, a: follow(a, old, new, startMoved: startMoved),
                              b: follow(b, old, new, startMoved: startMoved))
            }
            guard new > 0 else { return node }
            let aOld = old * r - thick / 2, bOld = old - old * r - thick / 2
            var next: Double
            if startMoved {
                next = (new - bOld - thick / 2) / new
                next = min(max(next, Self.ratioRange.lowerBound), Self.ratioRange.upperBound)
                a = follow(a, aOld, new * next - thick / 2, startMoved: true)
            } else {
                next = min(max(old * r / new, Self.ratioRange.lowerBound), Self.ratioRange.upperBound)
                b = follow(b, bOld, new - new * next - thick / 2, startMoved: false)
            }
            return .split(axis: way, ratio: next, a: a, b: b)
        }
        let half = thick / 2, length = handle.base
        let newA = follow(a, length * ratio - half, length * wanted - half, startMoved: false)
        let newB = follow(b, length - length * ratio - half, length - length * wanted - half, startMoved: true)
        return replacingNode(handle.path, with: .split(axis: axis, ratio: wanted, a: newA, b: newB))
    }

    /// Today's window as ratios for a width × height space: the left column, the right column and the panel
    /// under the preview in points.
    static func fitted(width: Double, height: Double, left: Double, right: Double, bottom: Double,
                       spec: LayoutDrawSpec = LayoutDrawSpec()) -> PanelLayout {
        func ratio(_ length: Double, _ first: Double, _ thick: Double, _ fallback: Double) -> Double {
            guard length > 0 else { return fallback }
            return min(max((first + thick / 2) / length, ratioRange.lowerBound), ratioRange.upperBound)
        }
        let rest = width - left - spec.handleH
        var out = standard
        out = out.resize("", ratio: ratio(width, left, spec.handleH, 0.21)) ?? out
        out = out.resize("b", ratio: ratio(rest, rest - spec.handleH - right, spec.handleH, 0.59)) ?? out
        out = out.resize("ba", ratio: ratio(height, height - spec.handleV - bottom, spec.handleV, 0.73)) ?? out
        return out
    }
}
