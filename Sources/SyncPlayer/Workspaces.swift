import Foundation

// Named layouts to switch between (docs/design/ui-layout-design-v0.md, 2.4 and 2.5). Pure data; the menu and
// the icons are in WorkspaceViews.swift, the tests in WorkspaceTests. Kept per Mac, never in a show.

/// Which of the three hide switches (⌘0, ⌥⌘0, ⇧⌘Y) are on in a workspace.
struct HiddenColumns: Equatable {
    var left = false
    var right = false
    var status = false

    var names: [String] { [left ? "left" : nil, right ? "right" : nil, status ? "status" : nil].compactMap { $0 } }
    init(left: Bool = false, right: Bool = false, status: Bool = false) {
        self.left = left; self.right = right; self.status = status
    }
    init(names: [String]) {
        self.init(left: names.contains("left"), right: names.contains("right"), status: names.contains("status"))
    }
}

/// The workspaces of this Mac and which one is shown. Never empty.
struct WorkspaceSet: Equatable {
    static let version = 1
    static let most = 20

    private(set) var list: [Workspace]
    private(set) var current: String
    private(set) var hidden: [String: HiddenColumns] = [:]

    // MARK: the first ones

    private static func area(_ tabs: PanelKind..., collapsed: Bool = false) -> LayoutNode {
        .area(LayoutArea(tabs: tabs, collapsed: collapsed))
    }
    private static func split(_ axis: LayoutAxis, _ ratio: Double, _ a: LayoutNode, _ b: LayoutNode) -> LayoutNode {
        .split(axis: axis, ratio: ratio, a: a, b: b)
    }

    /// The six workspaces a Mac starts with. Their name is empty: it is shown in the app's language.
    static let presets: [Workspace] = [
        Workspace(id: "import", name: "", icon: "square.and.arrow.down", layout: PanelLayout(root:
            split(.h, 0.45, area(.footage),
                  split(.h, 0.64, split(.v, 0.8, area(.preview), area(.debug, collapsed: true)), area(.layers)))), locked: false),
        Workspace(id: "edit", name: "", icon: "film", layout: .standard, locked: false),
        Workspace(id: "slice", name: "", icon: "scissors", layout: PanelLayout(root:
            split(.h, 0.17, area(.layers), split(.h, 0.64, area(.preview), area(.slice, .properties)))), locked: false),
        Workspace(id: "adjust", name: "", icon: "slider.horizontal.3", layout: PanelLayout(root:
            split(.h, 0.2, area(.layers, .screens), split(.h, 0.62, area(.preview), area(.properties, .setup)))), locked: false),
        Workspace(id: "seats", name: "", icon: "map", layout: PanelLayout(root:
            split(.h, 0.95, split(.v, 0.6, area(.seatMap), split(.h, 0.55, area(.screens), area(.setup))),
                  area(.preview, .properties, collapsed: true))), locked: false),
        Workspace(id: "show", name: "", icon: "play.fill", layout: PanelLayout(root:
            split(.h, 0.66, area(.preview), split(.v, 0.55, area(.debug), area(.seatMap)))), locked: true),
    ]

    /// The starting set. `edit` is the window this Mac had (so nothing moves when the workspaces arrive).
    init(edit: PanelLayout) {
        list = Self.presets.map { w in
            var w = w
            if w.id == "edit" { w.layout = edit }
            return w
        }
        current = "edit"
    }

    // MARK: reading

    var shown: Workspace { list.first { $0.id == current } ?? list[0] }

    static func title(_ w: Workspace) -> String {
        if !w.name.isEmpty { return w.name }
        switch w.id {
        case "import": return L("取り込み", "Import")
        case "edit": return L("編集", "Edit")
        case "slice": return "Slice"
        case "adjust": return L("調整", "Adjust")
        case "seats": return L("配置", "Seats")
        case "show": return L("本番", "Show")
        default: return L("名前なし", "Untitled")
        }
    }

    /// The first workspace that has this panel, the shown one first.
    func holding(_ kind: PanelKind) -> String? {
        if shown.layout.find(kind) != nil { return current }
        return list.first { $0.layout.find(kind) != nil }?.id
    }

    // MARK: changes

    mutating func setLayout(_ layout: PanelLayout) {
        if let i = list.firstIndex(where: { $0.id == current }) { list[i].layout = layout }
    }

    /// Shows another workspace. `now` are the hide switches as they are; the ones to set come back.
    mutating func select(_ id: String, hiding now: HiddenColumns) -> HiddenColumns? {
        guard id != current, list.contains(where: { $0.id == id }) else { return nil }
        hidden[current] = now
        current = id
        return hidden[id] ?? HiddenColumns()
    }

    /// The id `step` places further round the list.
    func neighbour(_ step: Int) -> String {
        let i = list.firstIndex { $0.id == current } ?? 0
        return list[((i + step) % list.count + list.count) % list.count].id
    }

    private func freshID() -> String {
        var n = 1
        while list.contains(where: { $0.id == "w\(n)" }) { n += 1 }
        return "w\(n)"
    }

    /// The shown layout as a new, unlocked workspace, which is then the shown one.
    mutating func add(name: String, hiding now: HiddenColumns) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, list.count < Self.most else { return }
        let w = Workspace(id: freshID(), name: name, icon: "square.grid.2x2", layout: shown.layout, locked: false)
        hidden[current] = now
        list.append(w)
        hidden[w.id] = now
        current = w.id
    }

    mutating func duplicate(hiding now: HiddenColumns) {
        add(name: Self.title(shown) + L(" のコピー", " copy"), hiding: now)
    }

    mutating func rename(_ name: String) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if !name.isEmpty, let i = list.firstIndex(where: { $0.id == current }) { list[i].name = name }
    }

    /// Takes the shown workspace away and shows the one before it. Not the last one.
    mutating func remove() -> HiddenColumns? {
        guard list.count > 1, let i = list.firstIndex(where: { $0.id == current }) else { return nil }
        hidden[current] = nil
        list.remove(at: i)
        current = list[max(0, i - 1)].id
        return hidden[current] ?? HiddenColumns()
    }

    mutating func setLocked(_ locked: Bool) {
        if let i = list.firstIndex(where: { $0.id == current }) { list[i].locked = locked }
    }

    /// The shown workspace as it was at the start (one of the six), or as the plain window (one added later).
    mutating func reset(edit: PanelLayout) {
        guard let i = list.firstIndex(where: { $0.id == current }) else { return }
        let start = Self.presets.first { $0.id == current }
        list[i].layout = current == "edit" ? edit : start?.layout ?? edit
        if let start { list[i] = Workspace(id: start.id, name: "", icon: start.icon, layout: list[i].layout, locked: start.locked) }
        hidden[current] = nil
    }

    /// The layout `reset` would give.
    func start(edit: PanelLayout) -> PanelLayout {
        var copy = self
        copy.reset(edit: edit)
        return copy.shown.layout
    }

    // MARK: JSON

    var jsonObject: [String: Any] {
        ["version": Self.version, "current": current, "workspaces": list.map { w in
            var o = w.jsonObject
            if let h = hidden[w.id], !h.names.isEmpty { o["hidden"] = h.names }
            return o
        }]
    }

    func json() -> Data {
        (try? JSONSerialization.data(withJSONObject: jsonObject, options: [.sortedKeys, .prettyPrinted])) ?? Data()
    }

    private static func entries(_ data: Data) -> (top: [String: Any], list: [(Workspace, HiddenColumns?)])? {
        guard let top = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              (top["version"] as? NSNumber)?.intValue == version, let raw = top["workspaces"] as? [Any] else { return nil }
        var seen = Set<String>()
        let list: [(Workspace, HiddenColumns?)] = raw.compactMap { v in
            guard let w = Workspace.parse(v), !w.id.isEmpty, seen.insert(w.id).inserted else { return nil }
            let names = (v as? [String: Any])?["hidden"] as? [String]
            return (w, names.map(HiddenColumns.init(names:)))
        }
        return list.isEmpty ? nil : (top, Array(list.prefix(most)))
    }

    /// nil: not a saved set.
    init?(data: Data) {
        guard let (top, entries) = Self.entries(data) else { return nil }
        list = entries.map(\.0)
        hidden = entries.reduce(into: [:]) { if let h = $1.1 { $0[$1.0.id] = h } }
        let wanted = top["current"] as? String ?? ""
        current = list.contains { $0.id == wanted } ? wanted : list[0].id
    }

    /// Adds the workspaces of an exported file (under new ids where one is taken). Returns how many came in.
    mutating func take(_ data: Data) -> Int {
        guard let (_, entries) = Self.entries(data) else { return 0 }
        var added = 0
        for (var w, _) in entries where list.count < Self.most {
            // A copy of one of the six that is here already, unchanged, is not added again.
            if list.contains(where: { $0.layout == w.layout && Self.title($0) == Self.title(w) && $0.locked == w.locked }) { continue }
            if list.contains(where: { $0.id == w.id }) {
                w.name = Self.title(w)
                w.id = freshID()
            }
            list.append(w)
            added += 1
        }
        return added
    }
}
