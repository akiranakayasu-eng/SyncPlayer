import SwiftUI
import AppKit

/// The part of the control window under the top bar: the layout tree drawn as areas and dividers.
struct LayoutRoot: View {
    @ObservedObject var model: AppModel
    @ObservedObject var store: LayoutStore
    let status: StatusModel
    /// What the panels keep while another tab is shown.
    @State private var state = PanelState()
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
                ForEach(drawn.areas, id: \.path) { a in
                    if let area = layout.area(at: a.path), !a.hidden || keepsWhileHidden(area) {
                        place(a.rect) {
                            AreaHolder(model: model, store: store, status: status, path: a.path, area: area,
                                       strip: a.strip, state: $state)
                        }
                        .opacity(a.hidden ? 0 : 1)
                        .allowsHitTesting(!a.hidden)
                        .id(area.tabs.contains(.preview) ? "preview" : a.path)
                    }
                }
                ForEach(drawn.handles, id: \.path) { h in
                    place(h.rect) { SplitHandle(store: store, handle: h) }
                }
                if let d = store.drag {
                    if let t = d.target, let r = drawn.areas.first(where: { $0.path == t })?.rect {
                        place(r) {
                            RoundedRectangle(cornerRadius: 6).stroke(Color(nsColor: UIColors.select), lineWidth: 3)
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
            case "warp": show(.properties); propTab = 0; state.folds.warp = true
            case "thisMac": show(.setup); UserDefaults.standard.set(true, forKey: "ui.fold.thisMac")
            default: return
            }
        }
        // Editing corners or the mesh: show where it is controlled.
        .onChange(of: model.editMode) { m in
            guard m != .none else { return }
            show(.properties); propTab = 0; state.folds.warp = true
        }
    }

    private func place<Content: View>(_ r: LayoutRect, @ViewBuilder _ content: () -> Content) -> some View {
        content()
            .frame(width: CGFloat(r.width), height: CGFloat(r.height), alignment: .topLeading)
            .offset(x: CGFloat(r.x), y: CGFloat(r.y))
    }

    private func hidden(_ layout: PanelLayout) -> Set<String> {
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

    /// Brings the panel to the front: its tab shown, its area opened and not hidden.
    private func show(_ kind: PanelKind) {
        store.activate(kind)
        guard let layout = store.layout, let at = layout.find(kind) else { return }
        store.change { $0.setCollapsed(at.path, false) }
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
        if let strip {
            Button { store.change { $0.setCollapsed(path, false) } } label: {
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
                if area.tabs.count > 1 { tabs(spread: false) }
                HStack(spacing: 6) {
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
                    tabs(spread: true)
                        .padding(.bottom, 2)
                        .help(L("Footage（全素材の置き場）: \(model.show.clips.count) 本。再生の配置と編集は Layers", "Footage (all movies): \(model.show.clips.count) clips. What plays, and editing, is in Layers"))
                    panelView(kind, context)
                }
                .padding(8)
            }
            .scrollIndicators(.hidden)   // a scroller that appeared once a Layer was picked narrowed the whole column and cut the names (Akira 2026-12-07); the wheel still scrolls
        case .properties, .setup, .guide, .slice:
            VStack(alignment: .leading, spacing: 0) {
                tabs(spread: true)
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
                HStack(spacing: 6) {
                    tabs(spread: false)
                    if kind == .debug { DebugLegend() }
                    Spacer(minLength: 4)
                    if kind == .debug { DebugTools(model: model, status: status) }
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

    private func tabs(spread: Bool) -> some View {
        let missing = model.show.clips.contains(where: { model.clipBroken($0.id) })
        let titles = area.tabs.map { Self.title($0) + ($0 == .footage && missing ? " ⚠︎" : "") }
        return BlenderTabs(
            items: titles.enumerated().map { ($0.offset, $0.element) },
            selection: Binding(get: { area.active }, set: { i in store.change { $0.activate(path, tab: i) } }),
            spread: spread,
            onMove: { from, to in store.change { $0.moveTab(from: path, tab: from, to: path, index: to) } },
            onAway: { tab, point, ended in away(tab, titles[tab], point, ended) })
        .contextMenu {
            if !area.tabs.contains(.preview) {
                Button(L("この欄をたたむ", "Collapse This Area")) { store.change { $0.setCollapsed(path, true) } }
            }
            Button(L("配置を初期に戻す", "Reset Layout")) { store.reset() }
        }
    }

    /// A tab dragged out of its bar: shown at the pointer, dropped as a tab of the area under it.
    private func away(_ tab: Int, _ title: String, _ point: CGPoint?, _ ended: Bool) {
        guard let point else { store.drag = nil; return }
        let under = store.area(x: Double(point.x), y: Double(point.y))
        let target = under == path ? nil : under
        guard ended else {
            store.drag = (title, Double(point.x), Double(point.y), target)
            return
        }
        store.drag = nil
        guard let target, let into = store.layout?.area(at: target) else { return }
        store.change { $0.moveTab(from: path, tab: tab, to: target, index: into.tabs.count) }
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
        let day = PanelLayout.fitted(width: store.size.width, height: store.size.height, left: 250, right: 380, bottom: 170)
        guard case .split(let axis, let ratio, _, _)? = day.node(at: handle.path), axis == handle.axis else { return }
        store.change { $0.resize(handle.path, ratio: ratio) }
    }
}
