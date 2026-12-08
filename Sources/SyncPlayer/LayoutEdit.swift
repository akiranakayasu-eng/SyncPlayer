import Foundation

// Changing the areas with the pointer: what a drag from an area's corner does, and a tab dropped on an edge.
// Pure; the views are in LayoutViews.swift and the tests in LayoutEditTests.

enum LayoutCorner: CaseIterable {
    case topLeft, topRight, bottomLeft, bottomRight
    var isLeft: Bool { self == .topLeft || self == .bottomLeft }
    var isTop: Bool { self == .topLeft || self == .topRight }
}

/// What letting go of a corner would do.
enum CornerAction: Equatable {
    /// The area is divided; the new area takes `share` of it, on the left / top when `newFirst`.
    case split(path: String, axis: LayoutAxis, share: Double, newFirst: Bool)
    /// `keep` grows over `remove`, which goes away (its tabs come along).
    case join(keep: String, remove: String)
    /// The two areas change places.
    case swap(String, String)
}

/// Where on an area a dragged tab is dropped.
enum DropZone: Equatable {
    case tab, left, right, top, bottom

    /// The outer quarter on each side divides the area; the rest adds a tab.
    static func at(x: Double, y: Double, in r: LayoutRect) -> DropZone {
        guard r.width > 0, r.height > 0 else { return .tab }
        let edges: [(DropZone, Double)] = [(.left, (x - r.x) / r.width), (.right, (r.x + r.width - x) / r.width),
                                           (.top, (y - r.y) / r.height), (.bottom, (r.y + r.height - y) / r.height)]
        let near = edges.min { $0.1 < $1.1 }!
        return near.1 < 0.25 ? near.0 : .tab
    }

    /// The part of the area the new one would take (for the highlight).
    func part(of r: LayoutRect) -> LayoutRect {
        switch self {
        case .tab: return r
        case .left: return LayoutRect(x: r.x, y: r.y, width: r.width / 2, height: r.height)
        case .right: return LayoutRect(x: r.x + r.width / 2, y: r.y, width: r.width / 2, height: r.height)
        case .top: return LayoutRect(x: r.x, y: r.y, width: r.width, height: r.height / 2)
        case .bottom: return LayoutRect(x: r.x, y: r.y + r.height / 2, width: r.width, height: r.height / 2)
        }
    }
}

extension PanelKind {
    /// What a new area made from one showing this panel shows (the preview is never twice).
    var copied: PanelKind { self == .preview ? .screens : self }
}

extension PanelLayout {
    /// The most areas a window can usefully hold.
    static let mostAreas = 16

    /// What a corner drag from `start` to `point` would do, or nil. `swapping`: ⌘ is held.
    func cornerAction(from path: String, corner: LayoutCorner, start: (x: Double, y: Double), point: (x: Double, y: Double),
                      swapping: Bool, areas: [DrawnArea]) -> CornerAction? {
        guard let me = areas.first(where: { $0.path == path && !$0.hidden }), let mine = area(at: path), !mine.collapsed else { return nil }
        let r = me.rect
        guard let under = areas.first(where: { a in
            !a.hidden && point.x >= a.rect.x && point.x < a.rect.x + a.rect.width && point.y >= a.rect.y && point.y < a.rect.y + a.rect.height
        })?.path else { return nil }
        if swapping { return under == path ? nil : .swap(path, under) }
        if under != path {
            // Only the other half of the same split, and never the preview's area.
            guard !path.isEmpty, path.dropLast() == under.dropLast(), let gone = area(at: under), !gone.tabs.contains(.preview) else { return nil }
            return .join(keep: path, remove: under)
        }
        let dx = point.x - start.x, dy = point.y - start.y
        guard max(abs(dx), abs(dy)) >= 24, root.areas().count < Self.mostAreas, path.count < Self.maxDepth else { return nil }
        let axis: LayoutAxis = abs(dx) >= abs(dy) ? .h : .v
        let newFirst = axis == .h ? corner.isLeft : corner.isTop
        let length = axis == .h ? r.width : r.height
        let offset = axis == .h ? point.x - r.x : point.y - r.y
        let newSize = newFirst ? offset : length - offset
        let kind = mine.tabs[mine.active]
        func least(_ k: PanelKind) -> Double { axis == .h ? k.smallest.width : k.smallest.height }
        let oldLeast = mine.tabs.map(least).max() ?? 0
        guard newSize >= least(kind.copied), length - newSize >= oldLeast else { return nil }
        return .split(path: path, axis: axis, share: newSize / length, newFirst: newFirst)
    }

    func applying(_ action: CornerAction) -> PanelLayout? {
        switch action {
        case .split(let path, let axis, let share, let newFirst):
            guard let old = area(at: path) else { return nil }
            return dividing(path, axis: axis, share: share, newFirst: newFirst, kind: old.tabs[old.active].copied)
        case .join(let keep, let remove):
            guard let gone = area(at: remove), let kept = area(at: keep), let joined = join(keep: keep, remove: remove) else { return nil }
            let at = String(keep.dropLast())
            // The panels of the area that goes come along as tabs, except those that can still be seen elsewhere
            // (so a split followed by a join leaves things as they were).
            let elsewhere = Set(root.areas().filter { $0.path != remove && $0.path != keep }.flatMap { $0.area.tabs })
            var x = kept
            x.tabs += gone.tabs.filter { !kept.tabs.contains($0) && !elsewhere.contains($0) }
            x.collapsed = false
            return joined.replacingArea(at, with: x)
        case .swap(let a, let b):
            return swap(a, b)
        }
    }

    /// The area becomes two: itself and a new one with `kind` taking `share` of it.
    func dividing(_ path: String, axis: LayoutAxis, share: Double, newFirst: Bool, kind: PanelKind) -> PanelLayout? {
        guard let two = split(path, axis: axis, ratio: 1 - share, kind: kind) else { return nil }
        if !newFirst { return two }
        return two.swap(path + "a", path + "b")?.resize(path, ratio: share)
    }

    /// Tab `tab` of area `from` dropped on area `to`: added to its tabs, or into a new half of it.
    func dropping(from: String, tab: Int, to: String, zone: DropZone) -> PanelLayout? {
        guard var source = area(at: from), let target = area(at: to), source.tabs.indices.contains(tab) else { return nil }
        let kind = source.tabs[tab]
        if zone == .tab {
            return from == to ? nil : moveTab(from: from, tab: tab, to: to, index: target.tabs.count)
        }
        guard kind != .preview, root.areas().count < Self.mostAreas, from != to || source.tabs.count > 1 else { return nil }
        source.tabs.remove(at: tab)
        if tab < source.active { source.active -= 1 }
        source.active = max(0, min(source.active, source.tabs.count - 1))
        let axis: LayoutAxis = zone == .left || zone == .right ? .h : .v
        let first = zone == .left || zone == .top
        if source.tabs.isEmpty {
            return dividing(to, axis: axis, share: 0.5, newFirst: first, kind: kind)?.close(from)
        }
        return replacingArea(from, with: source)?.dividing(to, axis: axis, share: 0.5, newFirst: first, kind: kind)
    }

    /// The shown tab of the area becomes another panel (the preview's tab stays: the panel is added instead).
    func showing(_ kind: PanelKind, at path: String) -> PanelLayout? {
        guard kind != .preview, var x = area(at: path) else { return nil }
        if let i = x.tabs.firstIndex(of: kind) { return activate(path, tab: i) }
        if x.tabs[x.active] == .preview { return adding(kind, to: path) }
        x.tabs[x.active] = kind
        return replacingArea(path, with: x)
    }

    /// One more tab, shown.
    func adding(_ kind: PanelKind, to path: String) -> PanelLayout? {
        guard kind != .preview, var x = area(at: path) else { return nil }
        if let i = x.tabs.firstIndex(of: kind) { return activate(path, tab: i) }
        x.tabs.append(kind)
        x.active = x.tabs.count - 1
        return replacingArea(path, with: x)
    }
}
