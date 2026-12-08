import SwiftUI

/// This Mac's layout of the control window (kept in UserDefaults, never in a show).
final class LayoutStore: ObservableObject {
    static let key = "ui.layout"

    /// nil until the window has told its size the first time on this Mac.
    @Published private(set) var layout: PanelLayout?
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
        layout = defaults.data(forKey: Self.key).map(PanelLayout.load)
    }

    /// The layout to draw in a space of this size: the saved one, or today's window with the widths,
    /// tab orders and shown tabs this Mac had before the layout could be changed.
    func current(width: Double, height: Double) -> PanelLayout {
        size = (width, height)
        return layout ?? Self.migrated(defaults, width: width, height: height)
    }

    /// Keeps what is on screen as this Mac's layout (once).
    func adopt() {
        if layout == nil { set(Self.migrated(defaults, width: size.width, height: size.height)) }
    }

    func set(_ new: PanelLayout?) {
        guard let new, new != layout else { return }
        // A maximized area is found by its path: any change of the tree's shape ends the maximizing.
        if let layout, layout.root.areas().map(\.path) != new.root.areas().map(\.path) { maximized = nil }
        layout = new
        defaults.set(new.json(), forKey: Self.key)
    }

    /// One change to the layout on screen (nil: not allowed, nothing happens).
    func change(_ operation: (PanelLayout) -> PanelLayout?) {
        adopt()
        if let layout { set(operation(layout)) }
    }

    /// Shows the tab of this kind, wherever it is.
    func activate(_ kind: PanelKind) {
        change { l in l.find(kind).flatMap { l.activate($0.path, tab: $0.tab) } }
    }

    /// ⌘↩: the area under the pointer fills the window, or everything comes back.
    func toggleMaximized(_ path: String? = nil) {
        if maximized != nil { maximized = nil; return }
        guard let p = path ?? hovered ?? layout?.find(.preview)?.path, layout?.area(at: p) != nil else { return }
        maximized = p
    }

    /// Back to the first-day window.
    func reset() {
        maximized = nil
        set(.fitted(width: size.width, height: size.height, left: 250, right: 380, bottom: 170))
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
