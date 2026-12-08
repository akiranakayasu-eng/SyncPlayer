import SwiftUI

/// This Mac's layouts of the control window (kept in UserDefaults, never in a show).
final class LayoutStore: ObservableObject {
    static let key = "ui.workspaces"
    /// Where the one layout was kept before there were workspaces.
    static let oldKey = "ui.layout"

    /// nil until the window has told its size the first time on this Mac.
    @Published private(set) var workspaces: WorkspaceSet?
    /// A tab being dragged to another area: its name, where the pointer is, and where it would drop.
    @Published var drag: (title: String, x: Double, y: Double, target: String?, zone: DropZone)?
    /// What letting go of the corner being dragged would do.
    @Published var corner: CornerAction?
    /// One area filling the window for a while (⌘↩); not kept.
    @Published var maximized: String?
    /// The area under the pointer (what ⌘↩ makes bigger).
    var hovered: String?
    /// Where the areas are on screen now (for the drop target).
    var areaRects: [DrawnArea] = []
    /// The size of the space the layout is drawn in.
    private(set) var size: (width: Double, height: Double) = (1174, 700)

    private let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        workspaces = defaults.data(forKey: Self.key).flatMap(WorkspaceSet.init(data:))
            ?? defaults.data(forKey: Self.oldKey).map { WorkspaceSet(edit: PanelLayout.load($0)) }
    }

    /// The shown workspace's layout.
    var layout: PanelLayout? { workspaces?.shown.layout }
    var locked: Bool { workspaces?.shown.locked ?? false }

    /// The layout to draw in a space of this size: the saved one, or today's window with the widths,
    /// tab orders and shown tabs this Mac had before the layout could be changed.
    func current(width: Double, height: Double) -> PanelLayout {
        size = (width, height)
        return layout ?? Self.migrated(defaults, width: width, height: height)
    }

    /// Keeps what is on screen as this Mac's layout (once).
    func adopt() {
        if workspaces == nil { keep(WorkspaceSet(edit: Self.migrated(defaults, width: size.width, height: size.height))) }
    }

    private func keep(_ new: WorkspaceSet) {
        guard new != workspaces else { return }
        // A maximized area is found by its path: another tree ends the maximizing.
        if let old = layout, old.root.areas().map(\.path) != new.shown.layout.root.areas().map(\.path) { maximized = nil }
        workspaces = new
        defaults.set(new.json(), forKey: Self.key)
    }

    /// A new layout for the shown workspace.
    func set(_ new: PanelLayout?) {
        adopt()
        guard let new, var w = workspaces else { return }
        w.setLayout(new)
        keep(w)
    }

    /// One change to the layout on screen (nil: not allowed, nothing happens). A locked workspace only takes the
    /// changes that move nothing (`evenLocked`: which tab is shown, opening a strip).
    func change(evenLocked: Bool = false, _ operation: (PanelLayout) -> PanelLayout?) {
        adopt()
        if evenLocked || !locked, let layout { set(operation(layout)) }
    }

    func show(_ path: String, tab: Int) {
        change(evenLocked: true) { $0.activate(path, tab: tab) }
    }

    /// Shows the tab of this kind, wherever it is in the shown workspace.
    func activate(_ kind: PanelKind) {
        change(evenLocked: true) { l in l.find(kind).flatMap { l.activate($0.path, tab: $0.tab) } }
    }

    /// ⌘↩: the area under the pointer fills the window, or everything comes back.
    func toggleMaximized(_ path: String? = nil) {
        if maximized != nil { maximized = nil; return }
        guard let p = path ?? hovered ?? layout?.find(.preview)?.path, layout?.area(at: p) != nil else { return }
        maximized = p
    }

    // MARK: workspaces

    private var hiding: HiddenColumns {
        HiddenColumns(left: defaults.bool(forKey: "ui.hideLeft"), right: defaults.bool(forKey: "ui.hideRight"),
                      status: defaults.bool(forKey: "ui.hideStatus"))
    }
    private func hide(_ h: HiddenColumns) {
        defaults.set(h.left, forKey: "ui.hideLeft")
        defaults.set(h.right, forKey: "ui.hideRight")
        defaults.set(h.status, forKey: "ui.hideStatus")
    }

    private var plain: PanelLayout { .fitted(width: size.width, height: size.height, left: 250, right: 380, bottom: 170) }

    private func update(_ operation: (inout WorkspaceSet, HiddenColumns) -> HiddenColumns?) {
        adopt()
        guard var w = workspaces else { return }
        let switches = operation(&w, hiding)
        if w.current != workspaces?.current { maximized = nil; corner = nil; drag = nil }
        keep(w)
        if let switches { hide(switches) }
    }

    func select(_ id: String) { update { $0.select(id, hiding: $1) } }
    func select(index: Int) {
        adopt()
        if let list = workspaces?.list, list.indices.contains(index) { select(list[index].id) }
    }
    func step(_ by: Int) {
        adopt()
        if let id = workspaces?.neighbour(by) { select(id) }
    }
    func add(name: String) { update { $0.add(name: name, hiding: $1); return nil } }
    func duplicate() { update { $0.duplicate(hiding: $1); return nil } }
    func rename(_ name: String) { update { w, _ in w.rename(name); return nil } }
    func remove() { update { w, _ in w.remove() } }
    func setLocked(_ on: Bool) { update { w, _ in w.setLocked(on); return nil } }
    func take(_ data: Data) -> Int {
        var n = 0
        update { w, _ in n = w.take(data); return nil }
        return n
    }

    /// The shown workspace back to how it started.
    func reset() {
        maximized = nil
        update { w, _ in w.reset(edit: plain); return HiddenColumns() }
    }

    /// The six first workspaces again; the ones added are gone.
    func resetAll() {
        maximized = nil
        keep(WorkspaceSet(edit: plain))
        hide(HiddenColumns())
    }

    /// What the divider at `path` is in the shown workspace as it started.
    func startLayout() -> PanelLayout {
        adopt()
        return workspaces?.start(edit: plain) ?? plain
    }

    /// The area under a point of the layout's space.
    func area(x: Double, y: Double) -> String? {
        areaRects.first { !$0.hidden && x >= $0.rect.x && x < $0.rect.x + $0.rect.width
                                     && y >= $0.rect.y && y < $0.rect.y + $0.rect.height }?.path
    }

    static func migrated(_ d: UserDefaults, width: Double, height: Double) -> PanelLayout {
        func points(_ key: String, _ fallback: Double) -> Double {
            let v = d.double(forKey: key)
            return v > 0 ? v : fallback
        }
        var out = PanelLayout.fitted(width: width, height: height,
                                     left: points("ui.sidebarWidth", 250),
                                     right: max(points("ui.inspectorWidth", 380), 260),
                                     bottom: max(70, min(points("ui.statusHeight", 170), height - 209)))
        // Tab orders were kept as indices into each bar's list; the shown tab as each bar's own number.
        func bar(_ path: String, _ order: String, _ kinds: [PanelKind], shown: PanelKind) {
            var o = (d.string(forKey: "ui.tabOrder." + order) ?? "").split(separator: ",").compactMap { Int($0) }
                .filter { kinds.indices.contains($0) }
            o = o.reduce(into: [Int]()) { if !$0.contains($1) { $0.append($1) } }
            for i in kinds.indices where !o.contains(i) { o.append(i) }
            let tabs = o.map { kinds[$0] }
            let area = LayoutArea(tabs: tabs, active: tabs.firstIndex(of: shown) ?? 0)
            out = out.replacingArea(path, with: area) ?? out
        }
        bar("a", "left", [.layers, .footage], shown: d.integer(forKey: "ui.leftTab") == 1 ? .footage : .layers)
        bar("bb", "inspector", [.properties, .setup, .guide], shown: .properties)
        let bottom: PanelKind
        switch d.object(forKey: "ui.bottomTab") as? Int ?? 2 {
        case 0: bottom = .debug
        case 1: bottom = .seatMap
        case 3: bottom = .audio
        default: bottom = .screens
        }
        bar("bab", "bottom", [.screens, .seatMap, .audio, .debug], shown: bottom)
        return out
    }
}
