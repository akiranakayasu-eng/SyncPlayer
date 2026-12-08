import Foundation

// The layout of the movable areas as data (stage 1; nothing on screen uses it yet). The Rust twin is
// cross/proto/src/layout.rs, and docs/design/layout-vectors.json keeps the two giving the same results.
// The rules are written in docs/design/layout-schema.md. This is a per-Mac setting, never part of a show.

/// What can be placed in an area.
enum PanelKind: String, CaseIterable, Identifiable {
    case preview, layers, screens, footage, properties, slice, seatMap, audio, debug, setup, guide
    var id: String { rawValue }
}

enum LayoutAxis: String {
    case h, v
}

/// A leaf: panels as tabs, one of them shown.
struct LayoutArea: Equatable {
    var tabs: [PanelKind]
    var active = 0
    var collapsed = false
}

indirect enum LayoutNode: Equatable {
    case split(axis: LayoutAxis, ratio: Double, a: LayoutNode, b: LayoutNode)
    case area(LayoutArea)
}

/// The tree. Named PanelLayout because SwiftUI already has a `Layout`.
///
/// A node is addressed by its path from the root: "" is the root, then one "a" or "b" per split.
/// Every operation gives a new tree, or nil when it is not allowed.
struct PanelLayout: Equatable {
    static let version = 1
    static let ratioRange = 0.05...0.95
    /// The most splits above any area.
    static let maxDepth = 32

    var root: LayoutNode

    /// Today's window: Layers / Footage at the left, the preview over its bottom tabs in the middle,
    /// Properties / Setup / Guide at the right (a 1180 × 760 window with 250, 380 and 170 pt).
    static let standard = PanelLayout(root: .split(
        axis: .h, ratio: 0.21,
        a: .area(LayoutArea(tabs: [.layers, .footage])),
        b: .split(
            axis: .h, ratio: 0.59,
            a: .split(axis: .v, ratio: 0.73,
                      a: .area(LayoutArea(tabs: [.preview])),
                      b: .area(LayoutArea(tabs: [.screens, .seatMap, .audio, .debug]))),
            b: .area(LayoutArea(tabs: [.properties, .setup, .guide])))))

    // MARK: operations

    /// The area becomes a split: the area first, a new area with `kind` second.
    func split(_ path: String, axis: LayoutAxis, ratio: Double, kind: PanelKind) -> PanelLayout? {
        guard kind != .preview, ratio.isFinite, path.count < Self.maxDepth, let old = area(at: path) else { return nil }
        let new = LayoutNode.split(axis: axis, ratio: Self.clamp(ratio), a: .area(old), b: .area(LayoutArea(tabs: [kind])))
        return replacing(path, with: new)
    }

    /// Two areas of the same split become one: `keep` takes over `remove`'s tabs.
    func join(keep: String, remove: String) -> PanelLayout? {
        guard keep != remove, !keep.isEmpty, !remove.isEmpty, keep.dropLast() == remove.dropLast(),
              var kept = area(at: keep), let gone = area(at: remove) else { return nil }
        kept.tabs += gone.tabs
        return replacing(String(keep.dropLast()), with: .area(kept))
    }

    /// Two areas change places.
    func swap(_ first: String, _ second: String) -> PanelLayout? {
        guard first != second, let x = area(at: first), let y = area(at: second) else { return nil }
        return replacing(first, with: .area(y))?.replacing(second, with: .area(x))
    }

    /// One tab goes to place `index` of area `to` and is shown there. Within one area, `index` counts
    /// after the tab has been taken out. An area left with no tab goes away.
    func moveTab(from: String, tab: Int, to: String, index: Int) -> PanelLayout? {
        guard var source = area(at: from), var target = area(at: to), source.tabs.indices.contains(tab) else { return nil }
        let kind = source.tabs[tab]
        source.tabs.remove(at: tab)
        if tab < source.active { source.active -= 1 }
        source.active = max(0, min(source.active, source.tabs.count - 1))
        if from == to { target = source }
        guard index >= 0, index <= target.tabs.count else { return nil }
        target.tabs.insert(kind, at: index)
        target.active = index
        guard let moved = replacing(to, with: .area(target)) else { return nil }
        if from == to { return moved }
        return source.tabs.isEmpty ? moved.removing(from) : moved.replacing(from, with: .area(source))
    }

    /// A new size for a split, kept inside `ratioRange`.
    func resize(_ path: String, ratio: Double) -> PanelLayout? {
        guard ratio.isFinite, case .split(let axis, _, let a, let b)? = node(at: path) else { return nil }
        return replacing(path, with: .split(axis: axis, ratio: Self.clamp(ratio), a: a, b: b))
    }

    func setCollapsed(_ path: String, _ collapsed: Bool) -> PanelLayout? {
        guard var x = area(at: path) else { return nil }
        x.collapsed = collapsed
        return replacing(path, with: .area(x))
    }

    /// The area goes away and its neighbour takes its room. Not the last area, not the preview's.
    func close(_ path: String) -> PanelLayout? {
        guard let x = area(at: path), !x.tabs.contains(.preview) else { return nil }
        return removing(path)
    }

    // MARK: walking the tree

    func node(at path: String) -> LayoutNode? {
        var node = root
        for step in path {
            guard case .split(_, _, let a, let b) = node else { return nil }
            switch step {
            case "a": node = a
            case "b": node = b
            default: return nil
            }
        }
        return node
    }

    func area(at path: String) -> LayoutArea? {
        guard case .area(let x)? = node(at: path) else { return nil }
        return x
    }

    private func replacing(_ path: String, with new: LayoutNode) -> PanelLayout? {
        func walk(_ node: LayoutNode, _ rest: Substring) -> LayoutNode? {
            guard let step = rest.first else { return new }
            guard case .split(let axis, let ratio, var a, var b) = node else { return nil }
            switch step {
            case "a": guard let n = walk(a, rest.dropFirst()) else { return nil }; a = n
            case "b": guard let n = walk(b, rest.dropFirst()) else { return nil }; b = n
            default: return nil
            }
            return .split(axis: axis, ratio: ratio, a: a, b: b)
        }
        return walk(root, path[...]).map { PanelLayout(root: $0) }
    }

    /// Takes the node out: its parent split is replaced by the other side.
    private func removing(_ path: String) -> PanelLayout? {
        guard let last = path.last else { return nil }
        let parent = String(path.dropLast())
        guard case .split(_, _, let a, let b)? = node(at: parent) else { return nil }
        return replacing(parent, with: last == "a" ? b : a)
    }

    private static func clamp(_ ratio: Double) -> Double {
        min(max(ratio, ratioRange.lowerBound), ratioRange.upperBound)
    }

    // MARK: JSON

    var jsonObject: [String: Any] {
        ["version": Self.version, "root": Self.object(root)]
    }

    func json() -> Data {
        (try? JSONSerialization.data(withJSONObject: jsonObject, options: [.sortedKeys])) ?? Data()
    }

    /// Anything that cannot be read as a good tree gives `standard`.
    static func load(_ data: Data) -> PanelLayout {
        (try? JSONSerialization.jsonObject(with: data)).flatMap(parse) ?? standard
    }

    /// nil: not a good tree.
    static func parse(_ value: Any) -> PanelLayout? {
        guard let top = value as? [String: Any], number(top["version"]) == Double(version),
              let rootValue = top["root"], let root = parseNode(rootValue, depth: 0) else { return nil }
        guard count(.preview, in: root) == 1 else { return nil }
        return PanelLayout(root: root)
    }

    private static func parseNode(_ value: Any, depth: Int) -> LayoutNode? {
        guard let o = value as? [String: Any] else { return nil }
        let isArea = o["tabs"] != nil, isSplit = o["axis"] != nil
        guard isArea != isSplit else { return nil }
        if isArea {
            guard let names = o["tabs"] as? [Any], !names.isEmpty,
                  let active = number(o["active"]), active == active.rounded(),
                  let collapsed = bool(o["collapsed"]) else { return nil }
            let tabs = names.compactMap { ($0 as? String).flatMap(PanelKind.init(rawValue:)) }
            guard tabs.count == names.count else { return nil }
            let shown = Int(min(max(active, 0), Double(tabs.count - 1)))
            return .area(LayoutArea(tabs: tabs, active: shown, collapsed: collapsed))
        }
        guard depth < maxDepth, let axis = (o["axis"] as? String).flatMap(LayoutAxis.init(rawValue:)),
              let ratio = number(o["ratio"]), ratioRange.contains(ratio),
              let av = o["a"], let a = parseNode(av, depth: depth + 1),
              let bv = o["b"], let b = parseNode(bv, depth: depth + 1) else { return nil }
        return .split(axis: axis, ratio: ratio, a: a, b: b)
    }

    private static func object(_ node: LayoutNode) -> [String: Any] {
        switch node {
        case .area(let x):
            return ["tabs": x.tabs.map(\.rawValue), "active": x.active, "collapsed": x.collapsed]
        case .split(let axis, let ratio, let a, let b):
            return ["axis": axis.rawValue, "ratio": ratio, "a": object(a), "b": object(b)]
        }
    }

    private static func count(_ kind: PanelKind, in node: LayoutNode) -> Int {
        switch node {
        case .area(let x): return x.tabs.filter { $0 == kind }.count
        case .split(_, _, let a, let b): return count(kind, in: a) + count(kind, in: b)
        }
    }

    // JSONSerialization gives NSNumber for both numbers and booleans: tell them apart.
    private static func isBoolean(_ n: NSNumber) -> Bool { CFGetTypeID(n) == CFBooleanGetTypeID() }
    private static func number(_ value: Any?) -> Double? {
        guard let n = value as? NSNumber, !isBoolean(n) else { return nil }
        return n.doubleValue
    }
    private static func bool(_ value: Any?) -> Bool? {
        guard let n = value as? NSNumber, isBoolean(n) else { return nil }
        return n.boolValue
    }
}

/// A named layout (the tabs of workspaces, later).
struct Workspace: Equatable {
    var id: String
    var name: String
    var icon: String
    var layout: PanelLayout
    var locked: Bool

    var jsonObject: [String: Any] {
        ["id": id, "name": name, "icon": icon, "layout": layout.jsonObject, "locked": locked]
    }

    /// nil when a field is missing; a broken layout inside becomes the standard one.
    static func parse(_ value: Any) -> Workspace? {
        guard let o = value as? [String: Any], let id = o["id"] as? String, let name = o["name"] as? String,
              let icon = o["icon"] as? String, let lv = o["layout"],
              let n = o["locked"] as? NSNumber, CFGetTypeID(n) == CFBooleanGetTypeID() else { return nil }
        return Workspace(id: id, name: name, icon: icon, layout: PanelLayout.parse(lv) ?? .standard, locked: n.boolValue)
    }
}
