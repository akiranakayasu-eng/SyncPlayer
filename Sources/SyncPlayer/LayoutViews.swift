import SwiftUI
import AppKit

/// The part of the control window under the top bar: the layout tree drawn as areas and dividers.
struct LayoutRoot: View {
    @ObservedObject var model: AppModel
    @ObservedObject var store: LayoutStore
    let status: StatusModel
    /// What the panels keep while another tab is shown. A second copy of a panel has its own.
    @State private var states: [Int: PanelState] = [:]
    // The side columns and the panel under the preview can be hidden (⌘0, ⌥⌘0, ⇧⌘Y or the top bar; kept per Mac).
    @AppStorage("ui.hideLeft") private var hideLeft = false
    @AppStorage("ui.hideRight") private var hideRight = false
    @AppStorage("ui.hideStatus") private var hideStatus = false
    /// The tab inside Properties: 0 = Layer, 1 = Screen (kept per Mac).
    @AppStorage("ui.propTab") private var propTab = 0

    var body: some View {
        GeometryReader { geo in
            let layout = store.current(width: Double(geo.size.width), height: Double(geo.size.height))
            let drawn = layout.drawn(width: Double(geo.size.width), height: Double(geo.size.height), hidden: hidden(layout))
            ZStack(alignment: .topLeading) {
                // Views are known by what they show, not by where they are, so a panel that both workspaces have
                // is moved, not built again (building holds the main thread, and the screens wait).
                ForEach(layout.slots(drawn.areas), id: \.key) { slot in
                    let a = slot.drawn
                    if let area = layout.area(at: a.path), !a.hidden || keepsWhileHidden(area) {
                        place(a.rect) {
                            AreaHolder(model: model, store: store, status: status, path: a.path, area: area,
                                       strip: a.strip, state: state(copy(of: a.path, in: layout)))
                        }
                        .opacity(a.hidden ? 0 : 1)
                        .allowsHitTesting(!a.hidden)
                    }
                }
                ForEach(drawn.handles, id: \.path) { h in
                    place(h.rect) { SplitHandle(store: store, handle: store.locked ? h.fixed : h) }
                }
                ForEach(drawn.areas.filter { !$0.hidden && $0.strip == nil && !store.locked }, id: \.path) { a in
                    ForEach(LayoutCorner.allCases, id: \.self) { c in
                        CornerGrip(store: store, path: a.path, corner: c)
                            .offset(x: CGFloat(c.isLeft ? a.rect.x : a.rect.x + a.rect.width) - (c.isLeft ? 0 : CornerGrip.side),
                                    y: CGFloat(c.isTop ? a.rect.y : a.rect.y + a.rect.height) - (c.isTop ? 0 : CornerGrip.side))
                    }
                }
                if let c = store.corner { cornerPreview(c, drawn) }
                if let d = store.drag {
                    if let t = d.target, let r = drawn.areas.first(where: { $0.path == t })?.rect {
                        place(d.zone.part(of: r)) {
                            RoundedRectangle(cornerRadius: 6).stroke(Color(nsColor: UIColors.select), lineWidth: 3)
                                .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.select).opacity(d.zone == .tab ? 0 : 0.25)))
                        }
                        .allowsHitTesting(false)
                    }
                    Text(d.title).font(.system(size: 12, weight: .semibold))
                        .foregroundColor(Color(nsColor: UIColors.selectText))
                        .padding(.horizontal, 10).frame(height: 24)
                        .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: UIColors.select)))
                        .fixedSize()
                        .offset(x: CGFloat(d.x) + 8, y: CGFloat(d.y) + 8)
                        .allowsHitTesting(false)
                }
            }
            .frame(width: geo.size.width, height: geo.size.height, alignment: .topLeading)
            .coordinateSpace(name: "layout")
            .onAppear {
                store.areaRects = drawn.areas
                store.adopt()
                // Each start opens the settings column on Properties, or on Guide until the show is saved.
                if model.showFile == nil { store.activate(.guide) }
                else if let g = store.layout?.find(.properties), let a = store.layout?.area(at: g.path),
                        [.setup, .guide].contains(a.tabs[a.active]) { store.activate(.properties) }
            }
            .onChange(of: drawn.areas) { store.areaRects = $0 }
        }
        // A button under the preview: show where the same thing is set (Akira 2026-11-26).
        .onChange(of: model.inspectorReveal) { r in
            switch r.place {
            case "warp": go(to: .properties); show(.properties); propTab = 0; state(0).wrappedValue.folds.warp = true
            case "thisMac": go(to: .setup); show(.setup); UserDefaults.standard.set(true, forKey: "ui.fold.thisMac")
            default: return
            }
        }
        // Editing corners or the mesh: show where it is controlled.
        .onChange(of: model.editMode) { m in
            guard m != .none else { return }
            show(.properties); propTab = 0; state(0).wrappedValue.folds.warp = true
        }
    }

    private func state(_ copy: Int) -> Binding<PanelState> {
        Binding(get: { states[copy] ?? PanelState() }, set: { states[copy] = $0 })
    }

    /// 0 for the first area showing its panel, 1 for the next one, and so on.
    private func copy(of path: String, in layout: PanelLayout) -> Int {
        guard let mine = layout.area(at: path) else { return 0 }
        var n = 0
        for (p, a) in layout.root.areas() {
            if p == path { break }
            if a.tabs[a.active] == mine.tabs[mine.active] { n += 1 }
        }
        return n
    }

    /// While a corner is dragged: the line where the area would divide, a dark cover on the area that would
    /// go, or frames on the two that would change places.
    @ViewBuilder private func cornerPreview(_ action: CornerAction, _ drawn: DrawnLayout) -> some View {
        let rects = Dictionary(drawn.areas.map { ($0.path, $0.rect) }, uniquingKeysWith: { a, _ in a })
        let blue = Color(nsColor: UIColors.select)
        switch action {
        case .split(let path, let axis, let share, let newFirst):
            if let r = rects[path] {
                let at = newFirst ? share : 1 - share
                place(axis == .h ? LayoutRect(x: r.x + r.width * at - 1.5, y: r.y, width: 3, height: r.height)
                                 : LayoutRect(x: r.x, y: r.y + r.height * at - 1.5, width: r.width, height: 3)) { blue }
                    .allowsHitTesting(false)
            }
        case .join(_, let remove):
            if let r = rects[remove] {
                place(r) { RoundedRectangle(cornerRadius: 6).fill(Color.black.opacity(0.6)) }.allowsHitTesting(false)
            }
        case .swap(let a, let b):
            ForEach([a, b], id: \.self) { p in
                if let r = rects[p] {
                    place(r) { RoundedRectangle(cornerRadius: 6).stroke(blue, lineWidth: 3) }.allowsHitTesting(false)
                }
            }
        }
    }

    private func place<Content: View>(_ r: LayoutRect, @ViewBuilder _ content: () -> Content) -> some View {
        content()
            .frame(width: CGFloat(r.width), height: CGFloat(r.height), alignment: .topLeading)
            .offset(x: CGFloat(r.x), y: CGFloat(r.y))
    }

    private func hidden(_ layout: PanelLayout) -> Set<String> {
        if let max = store.maximized, layout.area(at: max) != nil {
            return Set(layout.root.areas().map(\.path).filter { $0 != max })
        }
        var out = Set<String>()
        if hideLeft { out.formUnion(layout.areas(on: .left)) }
        if hideRight { out.formUnion(layout.areas(on: .right)) }
        if hideStatus { out.formUnion(layout.areas(on: .bottom)) }
        return out
    }

    /// The settings column stays alive while hidden, so its scroll place and what is typed stay (check 46 L1).
    private func keepsWhileHidden(_ area: LayoutArea) -> Bool {
        [.properties, .setup, .guide].contains(area.tabs[area.active])
    }

    /// A button that asks for a panel the shown workspace does not have goes to one that does.
    private func go(to kind: PanelKind) {
        if let id = store.workspaces?.holding(kind) { store.select(id) }
    }

    /// Brings the panel to the front: its tab shown, its area opened and not hidden.
    private func show(_ kind: PanelKind) {
        store.maximized = nil
        store.activate(kind)
        guard let layout = store.layout, let at = layout.find(kind) else { return }
        store.change(evenLocked: true) { $0.setCollapsed(at.path, false) }
        if layout.areas(on: .left).contains(at.path) { hideLeft = false }
        if layout.areas(on: .right).contains(at.path) { hideRight = false }
        if layout.areas(on: .bottom).contains(at.path) { hideStatus = false }
    }
}

/// One area on its surface, or the strip left of a collapsed one.
struct AreaHolder: View {
    @ObservedObject var model: AppModel
    @ObservedObject var store: LayoutStore
    let status: StatusModel
    let path: String
    let area: LayoutArea
    let strip: LayoutAxis?
    @Binding var state: PanelState

    var body: some View {
        content.onHover { inside in
            if inside { store.hovered = path } else if store.hovered == path { store.hovered = nil }
        }
    }

    @ViewBuilder private var content: some View {
        if let strip {
            Button { store.change(evenLocked: true) { $0.setCollapsed(path, false) } } label: {
                Image(systemName: strip == .h ? "chevron.left.chevron.right" : "chevron.up.chevron.down")
                    .font(.system(size: 11, weight: .semibold))
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(L("開く: ", "Open: ") + area.tabs.map { AreaView.title($0) }.joined(separator: ", "))
            .panelSurface()
        } else {
            AreaView(model: model, store: store, status: status, path: path, area: area, state: $state)
                // Exactly the area's size, even when the panel would like more: what does not fit is cut, never
                // drawn over the neighbour.
                .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
                .panelSurface()
                .clipped()
        }
    }
}

/// The tabs of an area and the panel of the shown one.
struct AreaView: View {
    @ObservedObject var model: AppModel
    @ObservedObject var store: LayoutStore
    let status: StatusModel
    let path: String
    let area: LayoutArea
    @Binding var state: PanelState

    private var kind: PanelKind { area.tabs[min(max(area.active, 0), area.tabs.count - 1)] }
    private var context: PanelContext { PanelContext(model: model, state: $state) }

    static func title(_ kind: PanelKind) -> String {
        switch kind {
        case .preview: return "Preview"
        case .layers: return "Layers"
        case .screens: return "Screens"
        case .footage: return "Footage"
        case .properties: return "Properties"
        case .slice: return "Slice"
        case .seatMap: return "Seat Map"
        case .audio: return "Audio"
        case .debug: return "Debug"
        case .setup: return "Setup"
        case .guide: return "Guide"
        }
    }

    var body: some View {
        switch kind {
        case .preview:
            VStack(alignment: .leading, spacing: 4) {
                if area.tabs.count > 1 { tabRow(spread: false) }
                HStack(spacing: 6) {
                    if area.tabs.count == 1 { AreaMenu(store: store, path: path, area: area).frame(height: 13) }
                    Text(model.previewTitle).font(.caption).foregroundColor(.secondary)
                    SeatTag(model: model)
                }
                PreviewView(model: model)
                    .frame(minHeight: 160)
                    .overlay(Rectangle().stroke(Color(nsColor: UIColors.seatEdit), lineWidth: model.isViewingOtherSeat ? 3 : 0).allowsHitTesting(false))
                PreviewBar(model: model)
            }
            .padding(8)
        case .layers, .footage:
            // Scrolls when the window is low. The lists are as tall as their rows (they do not scroll
            // themselves), so the wheel moves the whole area.
            ScrollView {
                VStack(alignment: .leading, spacing: 6) {
                    tabRow(spread: true)
                        .padding(.bottom, 2)
                        .help(L("Footage（全素材の置き場）: \(model.show.clips.count) 本。再生の配置と編集は Layers", "Footage (all movies): \(model.show.clips.count) clips. What plays, and editing, is in Layers"))
                    panelView(kind, context)
                }
                .padding(8)
            }
            .scrollIndicators(.hidden)   // a scroller that appeared once a Layer was picked narrowed the whole column and cut the names (Akira 2026-12-07); the wheel still scrolls
        case .properties, .setup, .guide, .slice:
            VStack(alignment: .leading, spacing: 0) {
                tabRow(spread: true)
                    .padding(10)
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: FoldLayout.spacing) {
                            panelView(kind, context)
                        }
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .onChange(of: model.inspectorReveal) { r in scroll(proxy, to: r.place, .top) }
                    .onChange(of: model.editMode) { m in if m != .none { scroll(proxy, to: "warp", .bottom) } }
                }
            }
        case .screens, .seatMap, .audio, .debug:
            VStack(alignment: .leading, spacing: 2) {
                if kind == .debug {
                    // In a narrow area the legend goes first, then the buttons move to a second line.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 6) {
                            tabRow(spread: false)
                            DebugLegend()
                            Spacer(minLength: 4)
                            DebugTools(model: model, status: status)
                        }
                        HStack(spacing: 6) {
                            tabRow(spread: false)
                            Spacer(minLength: 4)
                            DebugTools(model: model, status: status)
                        }
                        VStack(alignment: .trailing, spacing: 2) {
                            tabRow(spread: false).frame(maxWidth: .infinity, alignment: .leading)
                            DebugTools(model: model, status: status)
                        }
                    }
                } else {
                    tabRow(spread: false)
                }
                panelView(kind, context)
            }
            .padding(.horizontal, 8).padding(.vertical, 4)
        }
    }

    private func scroll(_ proxy: ScrollViewProxy, to place: String, _ anchor: UnitPoint) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
            withAnimation { proxy.scrollTo(place, anchor: anchor) }
        }
    }

    /// The panel menu at the left, then the tabs.
    private func tabRow(spread: Bool) -> some View {
        HStack(spacing: 4) {
            AreaMenu(store: store, path: path, area: area)
            tabs(spread: spread)
        }
    }

    private func tabs(spread: Bool) -> some View {
        let missing = model.show.clips.contains(where: { model.clipBroken($0.id) })
        let titles = area.tabs.map { Self.title($0) + ($0 == .footage && missing ? " ⚠︎" : "") }
        return BlenderTabs(
            items: titles.enumerated().map { ($0.offset, $0.element) },
            selection: Binding(get: { area.active }, set: { i in store.show(path, tab: i) }),
            spread: spread,
            onMove: { from, to in store.change { $0.moveTab(from: path, tab: from, to: path, index: to) } },
            onAway: { tab, point, ended in away(tab, titles[tab], point, ended) })
        .contextMenu { AreaCommands(store: store, path: path, area: area) }
    }

    /// A tab dragged out of its bar: shown at the pointer, dropped as a tab of the area under it, or into a new
    /// half of it when dropped near an edge.
    private func away(_ tab: Int, _ title: String, _ point: CGPoint?, _ ended: Bool) {
        guard let point, !store.locked else { store.drag = nil; return }
        let x = Double(point.x), y = Double(point.y)
        var target = store.area(x: x, y: y)
        var zone = DropZone.tab
        if let t = target, let r = store.areaRects.first(where: { $0.path == t })?.rect { zone = DropZone.at(x: x, y: y, in: r) }
        if let t = target, store.layout?.dropping(from: path, tab: tab, to: t, zone: zone) == nil { target = nil }
        guard ended else {
            store.drag = (title, x, y, target, zone)
            return
        }
        store.drag = nil
        guard let target else { return }
        store.change { $0.dropping(from: path, tab: tab, to: target, zone: zone) }
    }
}

extension PanelKind {
    var symbol: String {
        switch self {
        case .preview: return "play.rectangle"
        case .layers: return "square.3.layers.3d"
        case .screens: return "display.2"
        case .footage: return "film"
        case .properties: return "slider.horizontal.3"
        case .slice: return "scissors"
        case .seatMap: return "square.grid.3x3"
        case .audio: return "speaker.wave.2"
        case .debug: return "ladybug"
        case .setup: return "gearshape"
        case .guide: return "questionmark.circle"
        }
    }
}

/// The small icon at the top left of an area: which panel it shows, and what can be done with the area.
struct AreaMenu: View {
    let store: LayoutStore
    let path: String
    let area: LayoutArea

    var body: some View {
        let kind = area.tabs[min(max(area.active, 0), area.tabs.count - 1)]
        Menu {
            ForEach(PanelKind.allCases.filter { $0 != .preview && !store.locked }) { k in
                Button { store.change { $0.showing(k, at: path) } } label: {
                    Label(AreaView.title(k), systemImage: k.symbol)
                }
            }
            Divider()
            AreaCommands(store: store, path: path, area: area)
        } label: {
            Image(systemName: kind.symbol)
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .tint(Color.primary)   // the accent colour on the light surface is too faint
        .frame(width: 20)
        .help(L("この欄に出すパネルを選ぶ（いま: \(AreaView.title(kind))）", "Choose the panel of this area (now: \(AreaView.title(kind)))"))
    }
}

/// What can be done with an area, as menu items.
struct AreaCommands: View {
    let store: LayoutStore
    let path: String
    let area: LayoutArea

    var body: some View {
        if store.locked {
            Button(L("配置のロックを外す", "Unlock Layout")) { store.setLocked(false) }
            maximize
        } else {
            unlocked
        }
    }

    private var maximize: some View {
        Button(store.maximized == nil ? L("この欄を最大化（⌘↩）", "Maximize This Area (⌘↩)") : L("元に戻す（⌘↩）", "Restore (⌘↩)")) {
            store.toggleMaximized(path)
        }
    }

    @ViewBuilder private var unlocked: some View {
        Menu(L("タブを足す", "Add Tab")) {
            ForEach(PanelKind.allCases.filter { $0 != .preview && !area.tabs.contains($0) }) { k in
                Button { store.change { $0.adding(k, to: path) } } label: { Label(AreaView.title(k), systemImage: k.symbol) }
            }
        }
        Button(L("左右に分ける", "Split Left / Right")) { divide(.h) }
        Button(L("上下に分ける", "Split Top / Bottom")) { divide(.v) }
        maximize
        if !area.tabs.contains(.preview) {
            Button(L("この欄をたたむ", "Collapse This Area")) { store.change { $0.setCollapsed(path, true) } }
            Button(L("この欄を閉じる", "Close This Area")) { store.change { $0.close(path) } }
        }
        Divider()
        Button(L("この配置を既定に戻す", "Reset This Layout")) { store.reset() }
    }

    private func divide(_ axis: LayoutAxis) {
        let kind = area.tabs[min(max(area.active, 0), area.tabs.count - 1)].copied
        store.change { $0.root.areas().count < PanelLayout.mostAreas ? $0.dividing(path, axis: axis, share: 0.5, newFirst: false, kind: kind) : nil }
    }
}

/// The corner of an area. Drag into the area: it divides. Drag into the other half of its split: that one
/// goes. With ⌘: the two change places.
struct CornerGrip: View {
    static let side: CGFloat = 10
    let store: LayoutStore
    let path: String
    let corner: LayoutCorner
    @State private var hover = false

    var body: some View {
        Path { p in
            // A small triangle in the corner, shown under the pointer.
            let s = Self.side
            let tip = CGPoint(x: corner.isLeft ? 0 : s, y: corner.isTop ? 0 : s)
            p.move(to: tip)
            p.addLine(to: CGPoint(x: corner.isLeft ? s : 0, y: tip.y))
            p.addLine(to: CGPoint(x: tip.x, y: corner.isTop ? s : 0))
            p.closeSubpath()
        }
        .fill(Color(nsColor: UIColors.select).opacity(hover ? 1 : 0))
        .frame(width: Self.side, height: Self.side)
        .contentShape(Rectangle())
        .onHover { hover = $0 }
        .onContinuousHover { phase in if case .active = phase { NSCursor.crosshair.set() } }
        .background(CursorArea(cursor: .crosshair).allowsHitTesting(false))
        .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .named("layout"))
            .onChanged { g in store.corner = action(g) }
            .onEnded { g in
                let a = action(g)
                store.corner = nil
                if let a { store.change { $0.applying(a) } }
                cursorAfterDrag()
            })
        .help(L("角をドラッグ: 中へ = 分割、隣へ = 結合、⌘ + ドラッグ = 入れ替え", "Drag the corner: inward = split, into the neighbour = join, ⌘-drag = swap"))
    }

    private func action(_ g: DragGesture.Value) -> CornerAction? {
        guard store.maximized == nil else { return nil }
        store.adopt()
        return store.layout?.cornerAction(from: path, corner: corner,
                                          start: (Double(g.startLocation.x), Double(g.startLocation.y)),
                                          point: (Double(g.location.x), Double(g.location.y)),
                                          swapping: NSEvent.modifierFlags.contains(.command), areas: store.areaRects)
    }
}

/// The line between two areas: drag it to change their sizes. It turns blue under the pointer.
struct SplitHandle: View {
    let store: LayoutStore
    let handle: DrawnHandle
    /// The divider and the layout as the drag began.
    @State private var start: (handle: DrawnHandle, layout: PanelLayout)?
    @State private var hover = false

    var body: some View {
        let side = handle.axis == .h
        let on = handle.draggable && (hover || start != nil)
        let cursor: NSCursor = side ? .resizeLeftRight : .resizeUpDown
        Rectangle()
            .fill(on ? Color.accentColor : Color(nsColor: .separatorColor))
            .frame(width: side ? 1 : nil, height: side ? nil : 1)
            .overlay(Rectangle().fill(on ? Color.accentColor : .clear).frame(width: side ? 3 : nil, height: side ? nil : 3))
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
            .onHover { hover = $0 }
            // The cursor rect alone was reset by the neighbouring list / preview, so the arrow showed until
            // a drag started. Set it on every pointer move over the line as well (Akira 2026-12-03).
            .onContinuousHover { phase in
                if handle.draggable, case .active = phase { cursor.set() }
            }
            .background(CursorArea(cursor: handle.draggable ? cursor : .arrow).allowsHitTesting(false))
            // Measured on the screen, not on the line itself: the line moves while dragged, which made it jitter (Akira 2026-11-26).
            // The double-click beside the drag (not after it): see HeightHandle.
            .highPriorityGesture(DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { g in
                    guard handle.draggable else { return }
                    cursor.set()
                    if start == nil { store.adopt(); start = store.layout.map { (handle, $0) } }
                    guard let from = start else { return }
                    let moved = Double(side ? g.translation.width : g.translation.height)
                    store.set(from.layout.moving(from.handle, toFirst: (from.handle.first + moved).rounded()))
                }
                .onEnded { _ in start = nil; cursorAfterDrag() })
            .simultaneousGesture(TapGesture(count: 2).onEnded { reset() })
            .help(L("ドラッグして大きさを変える（ダブルクリックで元の大きさ）", "Drag to change the size (double-click: default size)"))
    }

    /// The size this divider has in the first-day window, if the tree still has it there.
    private func reset() {
        let day = store.startLayout()
        guard case .split(let axis, let ratio, _, _)? = day.node(at: handle.path), axis == handle.axis else { return }
        store.change { $0.resize(handle.path, ratio: ratio) }
    }
}
