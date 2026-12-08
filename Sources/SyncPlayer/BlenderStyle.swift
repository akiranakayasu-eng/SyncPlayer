import SwiftUI
import AppKit

// The control window's look after Blender (Akira 2026-12-01; the colours are in UIColors, Lang.swift).
// Only the looks are here; where things are and how they work is unchanged.

/// A rounded button with a fill that lightens under the pointer. `selected`: orange (a switch that is on).
struct BlenderButtonStyle: ButtonStyle {
    var selected = false
    func makeBody(configuration: Configuration) -> some View {
        BlenderButtonBody(configuration: configuration, selected: selected)
    }
}

private struct BlenderButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let selected: Bool
    @State private var hover = false
    @Environment(\.isEnabled) private var enabled
    var body: some View {
        let fill = selected ? Color(nsColor: UIColors.select) : Color(nsColor: UIColors.button)
        configuration.label
            .padding(.horizontal, 3).padding(.vertical, 2)
            .foregroundColor(selected ? Color(nsColor: UIColors.selectText) : Color.primary)
            .background(RoundedRectangle(cornerRadius: 5).fill(fill))
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(Color(nsColor: UIColors.line), lineWidth: 1))
            .overlay(RoundedRectangle(cornerRadius: 5)
                .fill(Color.white.opacity(configuration.isPressed ? 0.18 : hover && enabled ? 0.09 : 0)))
            .contentShape(RoundedRectangle(cornerRadius: 5))
            .onHover { hover = $0 }
            .opacity(enabled ? 1 : 0.4)
    }
}

private struct TabFrames: PreferenceKey {
    static var defaultValue: [Int: CGRect] = [:]
    static func reduce(value: inout [Int: CGRect], nextValue: () -> [Int: CGRect]) { value.merge(nextValue()) { $1 } }
}

/// Tabs as one row of words: the chosen one in an orange rounded box, the others plain.
/// With `reorderKey`, drag a tab title sideways to change the order (kept per Mac; Akira 2026-12-04).
struct BlenderTabs<T: Hashable>: View {
    let items: [(T, String)]
    @Binding var selection: T
    /// The items' texts are SF Symbol names.
    var icons = false
    /// Spread over the whole width (the tabs); false: as wide as the words (a small choice).
    var spread = true
    /// Set for tab bars whose order the person can change; nil for a small choice (Light / Dark etc.).
    var reorderKey: String? = nil
    /// Set when the owner keeps the order (the layout's areas): a tab was dragged to place `to` of the others.
    var onMove: ((_ from: Int, _ to: Int) -> Void)? = nil
    /// Set when a tab can be taken out of the bar: where the pointer is in the "layout" space while it is
    /// away (nil when it is back), and whether the drag ended there.
    var onAway: ((_ tab: Int, _ point: CGPoint?, _ ended: Bool) -> Void)? = nil
    /// The bar's place in the "layout" space.
    @State private var bar = CGRect.zero
    @State private var away = false
    @State private var frames: [Int: CGRect] = [:]
    @State private var dragging: Int?
    @State private var dragDX: CGFloat = 0
    /// The closed-hand pointer is on while a tab is dragged.
    @State private var grabbing = false
    /// The saved order (indices into items), e.g. "2,0,1".
    @State private var orderTick = 0

    private var order: [Int] {
        _ = orderTick
        let all = Array(items.indices)
        guard let k = reorderKey, let s = UserDefaults.standard.string(forKey: "ui.tabOrder." + k) else { return all }
        var o = s.split(separator: ",").compactMap { Int($0) }.filter { all.contains($0) }
        o = o.reduce(into: [Int]()) { if !$0.contains($1) { $0.append($1) } }
        for i in all where !o.contains(i) { o.append(i) }
        return o
    }

    /// The tabs without the dragged one, and where it would go: before the first tab whose middle is to
    /// the right of the dragged tab's middle.
    private func drop(_ from: Int, dx: CGFloat) -> (others: [Int], pos: Int)? {
        guard let f = frames[from] else { return nil }
        let cx = f.midX + dx
        var o = order
        o.removeAll { $0 == from }
        return (o, o.firstIndex { (frames[$0]?.midX ?? 0) > cx } ?? o.count)
    }

    /// The x of the line that shows where the dragged tab would land (the left edge of the tab it goes before,
    /// or the right edge of the last one).
    private var dropLineX: CGFloat? {
        guard let from = dragging, let d = drop(from, dx: dragDX) else { return nil }
        if d.pos < d.others.count { return frames[d.others[d.pos]].map { $0.minX - 1 } }
        return d.others.last.flatMap { frames[$0] }.map { $0.maxX + 1 }
    }

    /// Outside the bar, with a little slack so a sideways drag that wobbles still reorders.
    private func isAway(_ p: CGPoint) -> Bool {
        p.y < -14 || p.y > bar.height + 14 || p.x < -40 || p.x > bar.width + 40
    }
    private func inLayout(_ p: CGPoint) -> CGPoint { CGPoint(x: bar.minX + p.x, y: bar.minY + p.y) }

    private func endGrab() { if grabbing { NSCursor.pop(); grabbing = false } }

    private func finishDrag(_ from: Int, dx: CGFloat) {
        defer { dragging = nil; dragDX = 0; endGrab() }
        guard let d = drop(from, dx: dx) else { return }
        if let onMove {
            if d.pos != order.firstIndex(of: from) { onMove(from, d.pos) }
            return
        }
        guard let k = reorderKey else { return }
        var o = d.others
        o.insert(from, at: d.pos)
        UserDefaults.standard.set(o.map(String.init).joined(separator: ","), forKey: "ui.tabOrder." + k)
        orderTick += 1
    }

    var body: some View {
        HStack(spacing: 2) {
            ForEach(order, id: \.self) { idx in
                let it = items[idx]
                let on = selection == it.0
                Button { selection = it.0 } label: {
                    Group {
                        if icons { Image(systemName: it.1) } else { Text(it.1) }
                    }
                        .font(.system(size: 12, weight: on ? .semibold : .regular))
                        .lineLimit(1)
                        .foregroundColor(on ? Color(nsColor: UIColors.selectText) : Color.primary)
                        .padding(.horizontal, spread ? 0 : 10)
                        .frame(maxWidth: spread ? .infinity : nil, minHeight: 24)
                        .background(RoundedRectangle(cornerRadius: 5).fill(on ? Color(nsColor: UIColors.select) : Color.clear))
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .background(GeometryReader { g in
                    Color.clear.preference(key: TabFrames.self, value: [idx: g.frame(in: .named("tabbar"))])
                })
                .offset(x: dragging == idx ? dragDX : 0)
                .zIndex(dragging == idx ? 1 : 0)
                .opacity(dragging == idx ? 0.8 : 1)
                .tabDrag(reorderKey != nil || onMove != nil, DragGesture(minimumDistance: 8, coordinateSpace: .named("tabbar"))
                    .onChanged { v in
                        if !grabbing { NSCursor.closedHand.push(); grabbing = true }
                        if let onAway, isAway(v.location) {
                            away = true; dragging = nil; dragDX = 0
                            onAway(idx, inLayout(v.location), false)
                        } else {
                            if away { away = false; onAway?(idx, nil, false) }
                            dragging = idx; dragDX = v.translation.width
                        }
                    }
                    .onEnded { v in
                        if away {
                            away = false; endGrab()
                            onAway?(idx, inLayout(v.location), true)
                        } else {
                            finishDrag(idx, dx: v.translation.width)
                        }
                    })
            }
        }
        .coordinateSpace(name: "tabbar")
        .background(GeometryReader { g in
            Color.clear
                .onAppear { bar = g.frame(in: .named("layout")) }
                .onChange(of: g.frame(in: .named("layout"))) { bar = $0 }
        })
        .overlay(alignment: .topLeading) {
            if let x = dropLineX {
                Rectangle().fill(Color(nsColor: UIColors.select)).frame(width: 2, height: 24)
                    .offset(x: x - 1).allowsHitTesting(false)
            }
        }
        .onPreferenceChange(TabFrames.self) { frames = $0 }
        .fixedSize(horizontal: !spread, vertical: false)
    }
}

extension View {
    /// Adds the tab-reorder drag only to tab bars that can be reordered. (Passing a gesture with mask `.none`
    /// switched off the tab's own button too, so Layer / Screen could not be pressed; Akira 2026-12-06.)
    @ViewBuilder func tabDrag<G: Gesture>(_ on: Bool, _ g: G) -> some View {
        if on { self.simultaneousGesture(g) } else { self }
    }

    /// A number you can click and type: in a rounded box.
    func numberBox() -> some View {
        self.padding(.horizontal, 4).padding(.vertical, 1)
            .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: UIColors.button)))
    }

    /// A section's title bar: a rounded band across the column.
    func headerBar() -> some View {
        self.padding(.horizontal, 6).padding(.vertical, 3)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: UIColors.header)))
    }

    /// A panel: a rounded surface (the gap between panels shows the window's darker background).
    func panelSurface() -> some View {
        self.background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.base)))
    }
}

/// Scroll bars in the dark style in both looks (Akira 2026-12-01: the light bars were too bright).
/// Every scroll view in the window gets its scrollers drawn with the dark appearance, also the ones
/// SwiftUI makes later (tab changes), so the window is looked over once a second.
struct DarkScrollers: NSViewRepresentable {
    final class Coordinator {
        var timer: Timer?
        deinit { timer?.invalidate() }
    }
    func makeCoordinator() -> Coordinator { Coordinator() }
    func makeNSView(context: Context) -> NSView {
        let v = NSView()
        context.coordinator.timer = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak v] _ in
            guard let root = v?.window?.contentView else { return }
            DarkScrollers.apply(root)
        }
        DispatchQueue.main.async { if let root = v.window?.contentView { DarkScrollers.apply(root) } }
        return v
    }
    func updateNSView(_ v: NSView, context: Context) {
        DispatchQueue.main.async { if let root = v.window?.contentView { DarkScrollers.apply(root) } }
    }
    static func apply(_ view: NSView) {
        if let sv = view as? NSScrollView {
            let dark = NSAppearance(named: .darkAqua)
            if sv.verticalScroller?.appearance?.name != .darkAqua { sv.verticalScroller?.appearance = dark }
            if sv.horizontalScroller?.appearance?.name != .darkAqua { sv.horizontalScroller?.appearance = dark }
        }
        for s in view.subviews { apply(s) }
    }
}


// MARK: resizable table columns (Akira 2026-12-04)

/// Column widths of one table, kept per Mac as "w0,w1,…" (0 or missing = as wide as its words).
enum ColumnSpec {
    static func width(_ raw: String, _ i: Int) -> CGFloat? {
        let p = raw.split(separator: ",", omittingEmptySubsequences: false)
        guard i < p.count, let w = Double(p[i]), w > 0 else { return nil }
        return CGFloat(w)
    }
    static func set(_ raw: inout String, _ i: Int, count: Int, _ w: CGFloat?) {
        var p = raw.split(separator: ",", omittingEmptySubsequences: false).map(String.init)
        while p.count < count { p.append("0") }
        p[i] = w.map { String(Int($0.rounded())) } ?? "0"
        raw = p.joined(separator: ",")
    }
}

extension View {
    /// The cell of a table column: as wide as the column was dragged to (nil = automatic).
    func columnWidth(_ raw: String, _ i: Int) -> some View {
        frame(width: ColumnSpec.width(raw, i), alignment: .leading)
    }
}

/// The line at the right of a column name: the pointer turns to ↔ over it, drag to change the width,
/// double-click for the automatic width. `inverted`: the column is to the right of the line, so
/// dragging left widens it. Used by every table with column names.
struct ColumnGrip: View {
    /// The width now (the measured one when automatic), the setter (nil = automatic).
    let current: () -> CGFloat
    let set: (CGFloat?) -> Void
    var inverted = false
    @State private var start: CGFloat?
    @State private var last: CGFloat?
    var body: some View {
        Rectangle().fill(Color.secondary.opacity(0.45)).frame(width: 1, height: 12)
            .frame(width: 9, height: 18).contentShape(Rectangle())
            // set, not push / pop: a pop that does not match a push (the grip moves under the pointer while
            // it is dragged) left the cursor flipping, and the column flickered.
            .onContinuousHover { if case .active = $0 { NSCursor.resizeLeftRight.set() } }
            // Measured on the screen, not on the grip itself: the grip moves with the column edge while it
            // is dragged, and a drag measured on it feeds back (the flicker; Akira 2026-12-04).
            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { v in
                    NSCursor.resizeLeftRight.set()
                    let base = start ?? current()
                    start = base
                    let w = max(36, (base + (inverted ? -v.translation.width : v.translation.width)).rounded())
                    if w != last { last = w; set(w) }   // no rewrite when nothing changed
                }
                .onEnded { _ in start = nil; last = nil })
            .onTapGesture(count: 2) { set(nil) }
            .help(L("ドラッグで列の幅を変える。ダブルクリックで自動の幅に戻す", "Drag to change the column width. Double-click for the automatic width"))
    }
}

/// A column name in a table whose widths are kept in `spec` (see `ColumnSpec`).
struct ColumnTitle: View {
    let title: String
    let index: Int
    let count: Int
    @Binding var spec: String
    var padding: CGFloat = 7
    /// In a Grid: stretch to the whole column, so the grip sits on the column's right edge (as the rows' cells do).
    var fill = false
    @State private var measured: CGFloat = 80
    var body: some View {
        Text(title).foregroundColor(.secondary).lineLimit(1)
            .padding(.horizontal, padding).padding(.vertical, 3)
            .frame(width: ColumnSpec.width(spec, index), alignment: .leading)
            .frame(maxWidth: fill ? .infinity : nil, alignment: .leading)
            .background(GeometryReader { g in Color.clear.onAppear { measured = g.size.width }.onChange(of: g.size.width) { measured = $0 } })
            .overlay(alignment: .trailing) {
                ColumnGrip(current: { ColumnSpec.width(spec, index) ?? measured },
                           set: { ColumnSpec.set(&spec, index, count: count, $0) })
            }
    }
}


/// A checkbox whose whole row (the box and its words) turns it on and off, not only the square
/// (Akira 2026-12-05). Used for every checkbox in the app; switches and button-style toggles keep their own style.
struct CheckLabelToggleStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Image(systemName: configuration.isOn ? "checkmark.square.fill" : "square")
                    .foregroundColor(configuration.isOn ? Color.accentColor : Color.secondary)
                configuration.label
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}


/// Tabs stacked in a column at the left of what they switch (Akira 2026-12-07: "make Layer / Screen vertical
/// tabs"). The same look as BlenderTabs: the chosen one in the select colour, the others plain.
struct VerticalTabs<T: Hashable>: View {
    let items: [(T, String)]
    @Binding var selection: T
    /// A narrow strip: the words are turned 90° (read from the bottom up, like Blender's sidebar tabs; Akira 2026-12-08).
    static var width: CGFloat { 24 }
    static var tabLength: CGFloat { 64 }
    var body: some View {
        VStack(spacing: 2) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, it in
                let on = selection == it.0
                Button { selection = it.0 } label: {
                    Text(it.1)
                        .font(.system(size: 12, weight: on ? .semibold : .regular))
                        .lineLimit(1)
                        .fixedSize()
                        .rotationEffect(.degrees(-90))
                        .foregroundColor(on ? Color(nsColor: UIColors.selectText) : Color.primary)
                        .frame(width: VerticalTabs<T>.width, height: VerticalTabs<T>.tabLength)
                        .background(RoundedRectangle(cornerRadius: 5).fill(on ? Color(nsColor: UIColors.select) : Color.clear))
                        .contentShape(RoundedRectangle(cornerRadius: 5))
                }
                .buttonStyle(.plain)
            }
            Spacer(minLength: 0)
        }
        .padding(2)
        // A tall strip as high as the panel beside it, like the tab strip of Blender's sidebar (Akira 2026-12-08).
        .frame(maxHeight: .infinity, alignment: .top)
        .background(RoundedRectangle(cornerRadius: 7).fill(Color(nsColor: UIColors.button)))
        .overlay(RoundedRectangle(cornerRadius: 7).stroke(Color(nsColor: UIColors.line), lineWidth: 1))
    }
}
