import Foundation

// The layout tree of the movable UI areas (stage 1: data and pure operations only, nothing is drawn).
// Twins: cross/proto/src/layout.rs (Rust) and tools/layout_oracle.py (reference model). All three replay
// docs/design/layout-vectors.json and must give the same answers. Rules: docs/design/layout-schema.md.

/// The panels that can sit in an area. (PanelKind in PanelKind.swift is what the window draws today; the
/// two are joined when the tree is drawn, stage 2.)
enum LayoutKind: String, Codable, CaseIterable {
    case preview, layers, screens, footage, properties, slice, seatMap, audio, debug, setup, guide
}

enum LayoutAxis: String, Codable { case h, v }

/// A place in the tree: 0 = first child (a), 1 = second child (b), from the root. [] is the root.
typealias LayoutPath = [Int]

let layoutMinRatio = 0.05
let layoutMaxRatio = 0.95

indirect enum LayoutNode: Equatable, Codable {
    case split(axis: LayoutAxis, ratio: Double, a: LayoutNode, b: LayoutNode)
    case area(tabs: [LayoutKind], active: Int, collapsed: Bool)

    private enum Keys: String, CodingKey { case type, axis, ratio, a, b, tabs, active, collapsed }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let type = try c.decode(String.self, forKey: .type)
        if type == "split" {
            self = .split(axis: try c.decode(LayoutAxis.self, forKey: .axis), ratio: try c.decode(Double.self, forKey: .ratio),
                          a: try c.decode(LayoutNode.self, forKey: .a), b: try c.decode(LayoutNode.self, forKey: .b))
        } else if type == "area" {
            self = .area(tabs: try c.decode([LayoutKind].self, forKey: .tabs), active: try c.decode(Int.self, forKey: .active),
                         collapsed: try c.decode(Bool.self, forKey: .collapsed))
        } else {
            throw DecodingError.dataCorruptedError(forKey: .type, in: c, debugDescription: "unknown node type")
        }
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Keys.self)
        switch self {
        case let .split(axis, ratio, a, b):
            try c.encode("split", forKey: .type); try c.encode(axis, forKey: .axis); try c.encode(ratio, forKey: .ratio)
            try c.encode(a, forKey: .a); try c.encode(b, forKey: .b)
        case let .area(tabs, active, collapsed):
            try c.encode("area", forKey: .type); try c.encode(tabs, forKey: .tabs)
            try c.encode(active, forKey: .active); try c.encode(collapsed, forKey: .collapsed)
        }
    }

    static func leaf(_ kinds: [LayoutKind]) -> LayoutNode { .area(tabs: kinds, active: 0, collapsed: false) }

    func node(at path: ArraySlice<Int>) -> LayoutNode? {
        guard let i = path.first else { return self }
        guard case let .split(_, _, a, b) = self else { return nil }
        if i == 0 { return a.node(at: path.dropFirst()) }
        if i == 1 { return b.node(at: path.dropFirst()) }
        return nil
    }

    /// Rebuilds the tree with the node at `path` replaced by `f(node)`; nil when the path is wrong or `f` refuses.
    func replacing(at path: ArraySlice<Int>, _ f: (LayoutNode) -> LayoutNode?) -> LayoutNode? {
        guard let i = path.first else { return f(self) }
        guard case let .split(axis, ratio, a, b) = self else { return nil }
        if i == 0 {
            guard let na = a.replacing(at: path.dropFirst(), f) else { return nil }
            return .split(axis: axis, ratio: ratio, a: na, b: b)
        }
        if i == 1 {
            guard let nb = b.replacing(at: path.dropFirst(), f) else { return nil }
            return .split(axis: axis, ratio: ratio, a: a, b: nb)
        }
        return nil
    }

    /// Takes the area at `path` out; its sibling takes the parent's place. The root cannot be removed.
    func removing(at path: [Int]) -> LayoutNode? {
        guard let last = path.last else { return nil }
        return replacing(at: ArraySlice(path.dropLast())) { parent in
            guard case let .split(_, _, a, b) = parent else { return nil }
            return last == 0 ? b : a
        }
    }

    var kinds: [LayoutKind] {
        switch self {
        case let .area(tabs, _, _): return tabs
        case let .split(_, _, a, b): return a.kinds + b.kinds
        }
    }

    /// Paths of all areas (`wantArea` true) or all splits (false), in order.
    func paths(areas wantArea: Bool, prefix: [Int] = []) -> [[Int]] {
        switch self {
        case .area: return wantArea ? [prefix] : []
        case let .split(_, _, a, b):
            return (wantArea ? [] : [prefix]) + a.paths(areas: wantArea, prefix: prefix + [0]) + b.paths(areas: wantArea, prefix: prefix + [1])
        }
    }
}

struct LayoutRect: Equatable { var x: Double; var y: Double; var w: Double; var h: Double }

struct Layout: Equatable, Codable {
    var version: Int
    var root: LayoutNode

    static let currentVersion = 1

    /// Today's screen: left (Layers, Footage), middle (Preview over Screens / Seat Map / Audio / Debug),
    /// right (Properties, Setup, Guide). The ratios stand for widths 250 and 380 on a 1280-wide window.
    static var standard: Layout {
        let middle = LayoutNode.split(axis: .v, ratio: 0.7, a: .leaf([.preview]), b: .leaf([.screens, .seatMap, .audio, .debug]))
        let rest = LayoutNode.split(axis: .h, ratio: 0.75, a: middle, b: .leaf([.properties, .setup, .guide]))
        return Layout(version: currentVersion, root: .split(axis: .h, ratio: 0.2, a: .leaf([.layers, .footage]), b: rest))
    }

    /// The rules every tree must keep. Empty = fine.
    func problems() -> [String] {
        var e: [String] = []
        if version != Layout.currentVersion { e.append("version \(version)") }
        func go(_ n: LayoutNode) {
            switch n {
            case let .split(_, ratio, a, b):
                if !(ratio.isFinite && ratio >= layoutMinRatio && ratio <= layoutMaxRatio) { e.append("ratio \(ratio)") }
                go(a); go(b)
            case let .area(tabs, active, _):
                if tabs.isEmpty { e.append("empty area") } else if active < 0 || active >= tabs.count { e.append("active \(active)") }
            }
        }
        go(root)
        let k = root.kinds
        if Set(k).count != k.count { e.append("a panel kind appears twice") }
        if k.filter({ $0 == .preview }).count != 1 { e.append("preview must appear exactly once") }
        return e
    }

    /// Reads JSON. Anything broken (bad JSON, unknown kind, ratio out of range, empty area, a kind twice,
    /// no or two Previews, wrong version) gives the standard layout. `active` too large is clamped.
    static func load(_ json: String) -> Layout {
        guard var l = try? JSONDecoder().decode(Layout.self, from: Data(json.utf8)) else { return standard }
        func clamp(_ n: LayoutNode) -> LayoutNode {
            switch n {
            case let .split(axis, ratio, a, b): return .split(axis: axis, ratio: ratio, a: clamp(a), b: clamp(b))
            case let .area(tabs, active, collapsed):
                return .area(tabs: tabs, active: (!tabs.isEmpty && active >= tabs.count) ? tabs.count - 1 : active, collapsed: collapsed)
            }
        }
        l.root = clamp(l.root)
        return l.problems().isEmpty ? l : standard
    }

    func save() -> String {
        let e = JSONEncoder(); e.outputFormatting = [.sortedKeys]
        return String(data: (try? e.encode(self)) ?? Data(), encoding: .utf8) ?? ""
    }

    // MARK: operations (tree in, new tree out, nil when refused)

    private func area(at path: [Int]) -> (tabs: [LayoutKind], active: Int, collapsed: Bool)? {
        if case let .area(t, a, c)? = root.node(at: ArraySlice(path)) { return (t, a, c) }
        return nil
    }
    private func with(_ r: LayoutNode?) -> Layout? { r.map { Layout(version: version, root: $0) } }
    private static func clampRatio(_ r: Double) -> Double? { r.isFinite ? min(max(r, layoutMinRatio), layoutMaxRatio) : nil }

    func split(_ path: [Int], axis: LayoutAxis, ratio: Double, kind: LayoutKind) -> Layout? {
        guard area(at: path) != nil, !root.kinds.contains(kind), let r = Layout.clampRatio(ratio) else { return nil }
        return with(root.replacing(at: ArraySlice(path)) { old in LayoutNode.split(axis: axis, ratio: r, a: old, b: LayoutNode.leaf([kind])) })
    }

    /// Two areas side by side under one split become one area; `remove`'s tabs are added to `keep`.
    func join(keep: [Int], remove: [Int]) -> Layout? {
        guard !keep.isEmpty, keep.count == remove.count, Array(keep.dropLast()) == Array(remove.dropLast()), keep != remove,
              let k = area(at: keep), let r = area(at: remove) else { return nil }
        let merged = LayoutNode.area(tabs: k.tabs + r.tabs, active: k.active, collapsed: k.collapsed)
        return with(root.replacing(at: ArraySlice(keep.dropLast())) { _ in merged })
    }

    func swap(_ a: [Int], _ b: [Int]) -> Layout? {
        guard a != b, let na = root.node(at: ArraySlice(a)), let nb = root.node(at: ArraySlice(b)),
              area(at: a) != nil, area(at: b) != nil else { return nil }
        let t = root.replacing(at: ArraySlice(a)) { _ in nb }
        return with(t?.replacing(at: ArraySlice(b)) { _ in na })
    }

    func moveTab(from: [Int], tab: Int, to: [Int], index: Int) -> Layout? {
        guard let src = area(at: from), let dst = area(at: to), tab >= 0, tab < src.tabs.count else { return nil }
        let kind = src.tabs[tab]
        if from == to {
            var tabs = src.tabs; tabs.remove(at: tab)
            let i = min(index, tabs.count); tabs.insert(kind, at: i)
            return with(root.replacing(at: ArraySlice(to)) { _ in LayoutNode.area(tabs: tabs, active: i, collapsed: src.collapsed) })
        }
        var dtabs = dst.tabs
        let i = min(index, dtabs.count); dtabs.insert(kind, at: i)
        var stabs = src.tabs; stabs.remove(at: tab)
        guard let t1 = root.replacing(at: ArraySlice(to), { _ in LayoutNode.area(tabs: dtabs, active: i, collapsed: dst.collapsed) }) else { return nil }
        if stabs.isEmpty { return with(t1.removing(at: from)) }
        let sa = min(src.active, stabs.count - 1)
        return with(t1.replacing(at: ArraySlice(from)) { _ in LayoutNode.area(tabs: stabs, active: sa, collapsed: src.collapsed) })
    }

    func resize(_ path: [Int], ratio: Double) -> Layout? {
        guard let r = Layout.clampRatio(ratio), case let .split(axis, _, a, b)? = root.node(at: ArraySlice(path)) else { return nil }
        return with(root.replacing(at: ArraySlice(path)) { _ in LayoutNode.split(axis: axis, ratio: r, a: a, b: b) })
    }

    func setCollapsed(_ path: [Int], _ collapsed: Bool) -> Layout? {
        guard let k = area(at: path) else { return nil }
        return with(root.replacing(at: ArraySlice(path)) { _ in LayoutNode.area(tabs: k.tabs, active: k.active, collapsed: collapsed) })
    }

    /// Removes an area (its sibling takes the place). The area holding the Preview and the root cannot go.
    func close(_ path: [Int]) -> Layout? {
        guard let k = area(at: path), !k.tabs.contains(.preview), !path.isEmpty else { return nil }
        return with(root.removing(at: path))
    }

    /// Where each area is drawn in a `width` x `height` window (h split = side by side, v split = stacked).
    func rects(width: Double, height: Double) -> [(path: [Int], rect: LayoutRect)] {
        var out: [(path: [Int], rect: LayoutRect)] = []
        func go(_ n: LayoutNode, _ r: LayoutRect, _ p: [Int]) {
            switch n {
            case .area: out.append((p, r))
            case let .split(axis, ratio, a, b):
                if axis == .h {
                    go(a, LayoutRect(x: r.x, y: r.y, w: r.w * ratio, h: r.h), p + [0])
                    go(b, LayoutRect(x: r.x + r.w * ratio, y: r.y, w: r.w * (1 - ratio), h: r.h), p + [1])
                } else {
                    go(a, LayoutRect(x: r.x, y: r.y, w: r.w, h: r.h * ratio), p + [0])
                    go(b, LayoutRect(x: r.x, y: r.y + r.h * ratio, w: r.w, h: r.h * (1 - ratio)), p + [1])
                }
            }
        }
        go(root, LayoutRect(x: 0, y: 0, w: width, h: height), [])
        return out
    }
}

/// One operation as written in layout-vectors.json (`op` names it; the other keys depend on it).
struct LayoutOp: Codable, Equatable {
    var op: String
    var path: [Int]? = nil
    var axis: LayoutAxis? = nil
    var ratio: Double? = nil
    var kind: LayoutKind? = nil
    var keep: [Int]? = nil
    var remove: [Int]? = nil
    var a: [Int]? = nil
    var b: [Int]? = nil
    var from: [Int]? = nil
    var tab: Int? = nil
    var to: [Int]? = nil
    var index: Int? = nil
    var collapsed: Bool? = nil
}

extension Layout {
    /// Runs one operation; nil when it is refused or its keys are missing.
    func apply(_ o: LayoutOp) -> Layout? {
        switch o.op {
        case "split":
            guard let p = o.path, let ax = o.axis, let r = o.ratio, let k = o.kind else { return nil }
            return split(p, axis: ax, ratio: r, kind: k)
        case "join":
            guard let k = o.keep, let r = o.remove else { return nil }
            return join(keep: k, remove: r)
        case "swap":
            guard let a = o.a, let b = o.b else { return nil }
            return swap(a, b)
        case "moveTab":
            guard let f = o.from, let t = o.tab, let to = o.to, let i = o.index else { return nil }
            return moveTab(from: f, tab: t, to: to, index: i)
        case "resize":
            guard let p = o.path, let r = o.ratio else { return nil }
            return resize(p, ratio: r)
        case "setCollapsed":
            guard let p = o.path, let c = o.collapsed else { return nil }
            return setCollapsed(p, c)
        case "close":
            guard let p = o.path else { return nil }
            return close(p)
        default: return nil
        }
    }
}
