import AppKit
import simd

/// What the overlay edits. One mesh mode (W and B both start `.bezier`): the older separate `.mesh` mode was never started.
enum EditMode { case none, corners, bezier }

/// Transparent layer over a picture: shows and drags the corner-pin and mesh handles of the
/// selected layer. Several overlays (the output window and the preview) share one state.
final class EditOverlay: NSView {
    /// Supplied by the controller.
    var modeOf: () -> EditMode = { .none }
    var selectedOf: () -> Int = { 0 }
    /// Bezier mode: the mesh point whose handles are shown (the last point picked).
    var anchorOf: () -> Int = { 0 }
    var select: (Int) -> Void = { _ in }
    /// Mesh / Bezier mode, right click: the menu for the point under the pointer (nil = open ground).
    var meshMenu: ((Int?) -> NSMenu?)?
    /// The right-click menu of the layer under the pointer (outside Mesh editing): clear properties, hide, delete…
    var layerMenu: (() -> NSMenu?)?
    /// The selected layer's look, nil when this overlay's output has no selected layer.
    var settings: () -> DisplaySettings? = { nil }
    var aspects: () -> (view: Double, video: Double) = { (16.0 / 9.0, 16.0 / 9.0) }
    var onChange: ((DisplaySettings) -> Void)?
    /// When not editing: a click picks the layer under it (normalized window point). Preview only.
    var pick: ((SIMD2<Double>) -> Void)?
    /// Told after every press on the preview (and what it picked).
    var pressed: (() -> Void)?
    /// Moves the picture in the preview (preview only). A left drag does it only with the hand tool
    /// (Akira 2026-12-02); otherwise a left drag moves, turns or scales the selected layer.
    var panBy: ((CGFloat, CGFloat) -> Void)?
    /// The hand tool is on: a left drag pans the preview and nothing is picked or edited.
    var handTool: () -> Bool = { false }
    /// Preview only: which layer is on top at a point (normalized): nil = none, true = the selected
    /// one, false = another. Without it (a Screen window) the inside of the selected layer moves it.
    var topIsSelected: ((SIMD2<Double>) -> Bool?)?
    /// Layer and file names drawn on each visible layer (T): name, file, box (normalized).
    var showLabels: () -> Bool = { false }
    var labels: () -> [(name: String, file: String, box: CGRect)] = { [] }
    /// What the left drag is doing, like Illustrator's selection tool: a point (corner pin / mesh),
    /// the inside of the layer (move), just outside a corner (rotate), or ⌥ on a point (scale).
    private enum Gesture {
        case point(Int)
        case move
        case rotate(look: Double, last: Double, total: Double)
        case scale(look: Double, dist0: Double)
        case pan
    }
    private var gesture: Gesture?
    private var downPoint = NSPoint.zero
    private var dragged = false

    override func resetCursorRects() {
        if handTool() && panBy != nil { addCursorRect(bounds, cursor: .openHand) }
    }

    // MARK: Cursors (like Illustrator's selection tool; Akira 2026-12-03)
    // Over a corner point: a diagonal resize arrow (⌥: the same, it scales); inside the layer: the
    // move cross; just outside a corner: the turn arrow; elsewhere the arrow.
    private var tracking: NSTrackingArea?
    private var lastMouse: NSPoint?
    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let t = tracking { removeTrackingArea(t) }
        let t = NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self, userInfo: nil)
        addTrackingArea(t)
        tracking = t
    }
    override func mouseMoved(with e: NSEvent) {
        let p = convert(e.locationInWindow, from: nil)
        lastMouse = p
        if gesture == nil { cursor(at: p, option: e.modifierFlags.contains(.option)).set() }
    }
    override func mouseExited(with e: NSEvent) { lastMouse = nil; NSCursor.arrow.set() }
    override func flagsChanged(with e: NSEvent) {
        if gesture == nil, let p = lastMouse { cursor(at: p, option: e.modifierFlags.contains(.option)).set() }
        super.flagsChanged(with: e)
    }

    private static var cache: [String: NSCursor] = [:]
    /// A cursor from an SF Symbol (black with a white edge, so it reads on any picture).
    private static func symbolCursor(_ name: String, fallback: NSCursor) -> NSCursor {
        if let c = cache[name] { return c }
        guard let base = NSImage(systemSymbolName: name, accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 17, weight: .bold)) else { return fallback }
        let size = NSSize(width: 24, height: 24)
        let img = NSImage(size: size, flipped: false) { r in
            let box = NSRect(x: (r.width - base.size.width) / 2, y: (r.height - base.size.height) / 2, width: base.size.width, height: base.size.height)
            func tinted(_ c: NSColor) -> NSImage {
                let t = NSImage(size: base.size, flipped: false) { b in
                    base.draw(in: b); c.set(); b.fill(using: .sourceAtop); return true
                }
                return t
            }
            let white = tinted(.white), black = tinted(.black)
            for d in [(-1.2, 0.0), (1.2, 0), (0, -1.2), (0, 1.2), (-0.9, -0.9), (0.9, 0.9), (-0.9, 0.9), (0.9, -0.9)] {
                white.draw(in: box.offsetBy(dx: d.0, dy: d.1))
            }
            black.draw(in: box)
            return true
        }
        let c = NSCursor(image: img, hotSpot: NSPoint(x: size.width / 2, y: size.height / 2))
        cache[name] = c
        return c
    }
    private static var move: NSCursor { symbolCursor("arrow.up.and.down.and.arrow.left.and.right", fallback: .arrow) }
    private static var turn: NSCursor { symbolCursor("rotate.right", fallback: .crosshair) }
    private static var diagNWSE: NSCursor { symbolCursor("arrow.up.left.and.arrow.down.right", fallback: .crosshair) }
    private static var diagNESW: NSCursor { symbolCursor("arrow.up.right.and.arrow.down.left", fallback: .crosshair) }

    private func cursor(at p: NSPoint, option: Bool) -> NSCursor {
        if handTool() && panBy != nil { return .openHand }
        guard mode != .none, bounds.width > 0, bounds.height > 0 else { return .arrow }
        var best = -1, bestD = 18.0
        let hs = handles()
        for (k, h) in hs.enumerated() {
            let v = toView(h), d = hypot(v.x - p.x, v.y - p.y)
            if d < bestD { bestD = d; best = k }
        }
        if best >= 0 {
            if mode == .corners || option, let c = layerCenter() {
                let m = toView(c), v = toView(hs[best])
                return (v.x - m.x) * (v.y - m.y) >= 0 ? Self.diagNESW : Self.diagNWSE
            }
            return .crosshair
        }
        guard let n = norm(p) else { return .arrow }
        if let top = topIsSelected {
            switch top(n) {
            case true?: return Self.move
            case false?: return !inside(n) && nearCorner(p) ? Self.turn : Self.move
            case nil: return nearCorner(p) ? Self.turn : .arrow
            }
        }
        if inside(n) { return Self.move }
        return nearCorner(p) ? Self.turn : .arrow
    }

    /// The preview shows the Transform frame (E) of the selected layer even when no mode is on, so a
    /// layer can be dragged right after it is selected (Akira 2026-12-03). The projectors' windows
    /// only show it while a mode is on.
    var alwaysTransform = false
    var mode: EditMode {
        guard settings() != nil else { return .none }
        let m = modeOf()
        return m == .none && alwaysTransform ? .corners : m
    }
    var selected: Int { selectedOf() }

    override var isFlipped: Bool { false }
    override func hitTest(_ point: NSPoint) -> NSView? {
        mode == .none && pick == nil && !handTool() ? nil : super.hitTest(point)
    }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    private func toView(_ p: SIMD2<Double>) -> NSPoint {
        NSPoint(x: p.x * bounds.width, y: p.y * bounds.height)
    }

    /// Handle positions in normalized window coordinates.
    func handles() -> [SIMD2<Double>] {
        guard let s = settings() else { return [] }
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let P = Warp.Place(s, corners: q, viewAspect: a.view)
        switch mode {
        case .none: return []
        case .corners: return (0..<4).map { P.map(SIMD2(q[$0 * 2], q[$0 * 2 + 1])) }
        case .bezier:
            let H = Warp.Homography(q), m = s.meshOffsets
            var out: [SIMD2<Double>] = []
            for j in 0...s.meshRows { for i in 0...s.meshCols { out.append(P.map(Warp.meshNode(s, H, m, i, j))) } }
            if mode == .bezier, let k = bezierKnobs(s, H, m, P) { out += k }
            return out
        }
    }

    /// Bezier mode: the picked point's handles, after the points: column + and row +, then their
    /// mirrored ends (column −, row −). Each end is a third of the way along the curve's slope.
    private func bezierKnobs(_ s: DisplaySettings, _ H: Warp.Homography, _ m: [Double], _ P: Warp.Place) -> [SIMD2<Double>]? {
        let n = s.meshPointCount
        let a = min(max(0, anchorOf()), n - 1)
        let i = a % (s.meshCols + 1), j = a / (s.meshCols + 1)
        guard let t = bezierSlope(s, H, m, i, j) else { return nil }
        let node = P.map(Warp.meshNode(s, H, m, i, j))
        let du = P.turn(t.u) / 3, dv = P.turn(t.v) / 3
        return [node + du, node + dv, node - du, node - dv]
    }

    /// The curve's slope at point (i,j) per cell: the corner pin's own plus the handle (or the automatic one).
    private func bezierSlope(_ s: DisplaySettings, _ H: Warp.Homography, _ m: [Double], _ i: Int, _ j: Int) -> (u: SIMD2<Double>, v: SIMD2<Double>)? {
        let b = Warp.baseTangents(s, H, i, j)
        if let T = s.meshTangents {
            let k = (j * (s.meshCols + 1) + i) * 4
            return (b.u + SIMD2(T[k], T[k + 1]), b.v + SIMD2(T[k + 2], T[k + 3]))
        }
        let a = Warp.autoTangents(s, m, i, j)
        return (b.u + a.u, b.v + a.v)
    }

    var handleCount: Int { handles().count }

    /// Move handle k by d (normalized).
    func move(_ k: Int, by d: SIMD2<Double>) {
        guard var s = settings() else { return }
        let a = aspects()
        switch mode {
        case .none: return
        case .corners:
            // Points are dragged on the Screen; store the corners that land there (the others stay put).
            var Q = Warp.placedCorners(s, viewAspect: a.view, videoAspect: a.video)
            guard k >= 0, k < Q.count else { return }
            Q[k] += d
            s.corners = Warp.cornersLanding(at: Q, s, viewAspect: a.view)
        case .bezier:
            var m = s.meshOffsets
            let n = s.meshPointCount
            if mode == .bezier, k >= n {
                // A handle end: put its end where it was dragged to (the other end mirrors it).
                let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
                let H = Warp.Homography(q), P = Warp.Place(s, corners: q, viewAspect: a.view)
                let anchor = min(max(0, anchorOf()), n - 1)
                let i = anchor % (s.meshCols + 1), j = anchor / (s.meshCols + 1)
                guard let t = bezierSlope(s, H, m, i, j) else { return }
                let which = k - n, sign: Double = which < 2 ? 1 : -1, alongRows = which % 2 == 1
                let cur = P.turn(alongRows ? t.v : t.u) / 3 * sign
                let total = P.unturn(cur + d) * 3 * sign
                let b = Warp.baseTangents(s, H, i, j)
                var T = s.meshTangents ?? Warp.autoTangentArray(s, m)
                let at = (j * (s.meshCols + 1) + i) * 4 + (alongRows ? 2 : 0)
                let off = total - (alongRows ? b.v : b.u)
                T[at] = off.x; T[at + 1] = off.y
                s.meshTan = T
                onChange?(s)
                needsDisplay = true
                return
            }
            guard k >= 0, k < n else { return }
            let e = Warp.place(s, viewAspect: a.view, videoAspect: a.video).unturn(d)
            m[k * 2] += e.x; m[k * 2 + 1] += e.y
            s.mesh = m
        }
        onChange?(s)
        needsDisplay = true
    }

    /// Nudge the selected handle by pixels.
    func nudge(dx: Double, dy: Double) {
        guard mode != .none, bounds.width > 0, bounds.height > 0 else { return }
        move(selected, by: SIMD2(dx / bounds.width, dy / bounds.height))
    }

    func selectNext(_ step: Int = 1) {
        let n = handleCount
        guard n > 0 else { return }
        select((selected + step + n) % n)
    }

    private func norm(_ p: NSPoint) -> SIMD2<Double>? {
        bounds.width > 0 && bounds.height > 0 ? SIMD2(Double(p.x / bounds.width), Double(p.y / bounds.height)) : nil
    }

    /// Where the selected layer sits: its place on the Screen, and whether a point (normalized) is on its picture.
    private func layerCenter() -> SIMD2<Double>? {
        guard let s = settings() else { return nil }
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let P = Warp.Place(s, corners: q, viewAspect: a.view)
        return P.c + P.pos
    }
    private func inside(_ p: SIMD2<Double>) -> Bool {
        guard let s = settings() else { return false }
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let back = Warp.Place(s, corners: q, viewAspect: a.view).unmap(p)
        guard let uv = Warp.Homography(q).unmap(back.x, back.y) else { return false }
        return (0...1).contains(uv.x) && (0...1).contains(uv.y)
    }
    /// Just outside a corner of the layer (within 40 px): a drag there turns the layer.
    private func nearCorner(_ p: NSPoint) -> Bool {
        guard let s = settings() else { return false }
        let a = aspects()
        let Q = Warp.placedCorners(s, viewAspect: a.view, videoAspect: a.video)
        return Q.contains { c in let v = toView(c); return hypot(v.x - p.x, v.y - p.y) < 40 }
    }
    private func angle(from c: SIMD2<Double>, to p: NSPoint) -> Double {
        let v = toView(c)
        return atan2(Double(p.y - v.y), Double(p.x - v.x)) * 180 / .pi
    }

    override func rightMouseDown(with e: NSEvent) {
        let p = convert(e.locationInWindow, from: nil)
        guard mode == .bezier, !handTool(), let make = meshMenu else {
            // Not editing the mesh: a right-click on a layer selects it and offers what can be done with it.
            if !handTool(), let n = norm(p), let make = layerMenu {
                pick?(n)
                if settings() != nil, let menu = make() { NSMenu.popUpContextMenu(menu, with: e, for: self); return }
            }
            super.rightMouseDown(with: e); return
        }
        var best = -1, bestD = 18.0
        let n = settings()?.meshPointCount ?? 0
        for (k, h) in handles().enumerated() where k < n {
            let v = toView(h)
            let d = hypot(v.x - p.x, v.y - p.y)
            if d < bestD { bestD = d; best = k }
        }
        if best >= 0 { select(best); needsDisplay = true }
        if let menu = make(best >= 0 ? best : nil) { NSMenu.popUpContextMenu(menu, with: e, for: self) }
    }

    override func mouseDown(with e: NSEvent) {
        defer { pressed?() }   // after the pick: the preview now has the keyboard (Delete removes the selected layer)
        let p = convert(e.locationInWindow, from: nil)
        downPoint = p
        dragged = false
        gesture = nil
        // Hand tool: the drag pans the preview, nothing else.
        if handTool(), panBy != nil { gesture = .pan; return }
        if mode == .none {
            // A press picks the layer (the frame appears) and, over it, starts moving it at once.
            if let n = norm(p) {
                pick?(n)
                if settings() != nil, let top = topIsSelected, top(n) == true { gesture = .move }
            }
            return
        }
        var best = -1, bestD = 18.0
        for (k, h) in handles().enumerated() {
            let v = toView(h)
            let d = hypot(v.x - p.x, v.y - p.y)
            if d < bestD { bestD = d; best = k }
        }
        if best >= 0 {
            select(best)
            // ⇧ or ⌥ on a point scales the whole layer (corners and mesh) with its aspect kept, about its
            // middle (a corner pin point otherwise).
            if e.modifierFlags.contains(.option) || e.modifierFlags.contains(.shift), let s = settings(), let c = layerCenter() {
                let v = toView(c)
                gesture = .scale(look: s.scale, dist0: max(1, Double(hypot(p.x - v.x, p.y - v.y))))
            } else { gesture = .point(best) }
            return
        }
        guard let n = norm(p) else { return }
        // The layer on top where the pointer is decides (like Illustrator's selection tool): the
        // selected one moves; another is selected and moved. Over no layer, just outside a corner of
        // the selected one turns it; elsewhere clears the selection.
        if let top = topIsSelected {
            switch top(n) {
            case true?: gesture = .move
            case false?:
                // Another layer lies on top here. Just outside a corner of the selected one, though,
                // the selected layer's own turn zone wins (as Illustrator's handles do).
                if !inside(n), nearCorner(p), let s = settings() {
                    gesture = .rotate(look: s.rotation, last: layerCenter().map { angle(from: $0, to: p) } ?? 0, total: 0)
                } else { pick?(n); gesture = .move }
            case nil:
                if nearCorner(p), let s = settings() {
                    gesture = .rotate(look: s.rotation, last: layerCenter().map { angle(from: $0, to: p) } ?? 0, total: 0)
                } else { pick?(n) }
            }
            return
        }
        // Inside the selected layer: move it. On another layer: select it and move that (like
        // Illustrator's selection tool). Just outside a corner of the selected layer: turn it.
        if inside(n) { gesture = .move; return }
        if nearCorner(p), let s = settings() {
            gesture = .rotate(look: s.rotation, last: layerCenter().map { angle(from: $0, to: p) } ?? 0, total: 0)
            return
        }
        pick?(n)
        if inside(n) { gesture = .move }
    }

    override func mouseDragged(with e: NSEvent) {
        guard bounds.width > 0, bounds.height > 0, let g = gesture else { return }
        let p = convert(e.locationInWindow, from: nil)
        if hypot(p.x - downPoint.x, p.y - downPoint.y) > 2 { dragged = true }
        switch g {   // the cursor keeps the look of the gesture in progress
        case .rotate: Self.turn.set()
        case .move: Self.move.set()
        default: break
        }
        switch g {
        case .pan:
            NSCursor.closedHand.set()
            panBy?(e.deltaX, -e.deltaY)
        case .point(let k):
            move(k, by: SIMD2(Double(e.deltaX) / bounds.width, Double(-e.deltaY) / bounds.height))
        case .move:
            guard var s = settings() else { return }
            var dx = Double(e.deltaX) / bounds.width, dy = Double(-e.deltaY) / bounds.height
            // ⇧ keeps to the horizontal or vertical line from where the drag began.
            if e.modifierFlags.contains(.shift) {
                if abs(p.x - downPoint.x) >= abs(p.y - downPoint.y) { dy = 0 } else { dx = 0 }
            }
            s.posX += dx; s.posY += dy
            onChange?(s)
            needsDisplay = true
        case .rotate(let look, let last, let total):
            guard var s = settings(), let c = layerCenter() else { return }
            let now = angle(from: c, to: p)
            var d = now - last
            if d > 180 { d -= 360 } else if d < -180 { d += 360 }
            let sum = total + d
            gesture = .rotate(look: look, last: now, total: sum)
            var r = look + sum
            if e.modifierFlags.contains(.shift) { r = (r / 15).rounded() * 15 }   // ⇧: 15° steps
            s.rotation = r
            onChange?(s)
            needsDisplay = true
        case .scale(let look, let dist0):
            guard var s = settings(), let c = layerCenter() else { return }
            let v = toView(c)
            s.scale = max(0.01, look * Double(hypot(p.x - v.x, p.y - v.y)) / dist0)
            onChange?(s)
            needsDisplay = true
        }
    }

    /// The wheel button held down is the hand tool for as long as it is held (Akira 2026-12-03).
    override func otherMouseDown(with e: NSEvent) {
        guard e.buttonNumber == 2, panBy != nil else { super.otherMouseDown(with: e); return }
        gesture = .pan
        NSCursor.closedHand.set()
    }
    override func otherMouseDragged(with e: NSEvent) {
        guard e.buttonNumber == 2, panBy != nil else { super.otherMouseDragged(with: e); return }
        NSCursor.closedHand.set()
        panBy?(e.deltaX, -e.deltaY)
    }
    override func otherMouseUp(with e: NSEvent) {
        guard e.buttonNumber == 2, panBy != nil else { super.otherMouseUp(with: e); return }
        gesture = nil
        let p = convert(e.locationInWindow, from: nil)
        cursor(at: p, option: e.modifierFlags.contains(.option)).set()
    }

    override func mouseUp(with e: NSEvent) {
        // A click (no drag) on empty space within reach of a corner only began a turn: it deselects
        // like a click anywhere else on empty space (it was a dead zone before; Akira 2026-12-03).
        if case .rotate? = gesture, !dragged, let n = norm(downPoint) { pick?(n) }
        gesture = nil
        let p = convert(e.locationInWindow, from: nil)
        lastMouse = p
        cursor(at: p, option: e.modifierFlags.contains(.option)).set()
    }

    override func draw(_ dirtyRect: NSRect) {
        if showLabels() { drawLabels() }
        guard mode != .none, let s = settings() else { return }
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let H = Warp.Homography(q), m = s.meshOffsets, P = Warp.Place(s, corners: q, viewAspect: a.view)

        // Outline of the warped canvas and the mesh lines.
        NSColor.systemYellow.withAlphaComponent(0.8).setStroke()
        let path = NSBezierPath()
        path.lineWidth = 1
        let steps = 32
        let cols = mode != .corners ? s.meshCols : 1, rows = mode != .corners ? s.meshRows : 1
        for i in 0...cols {
            let u = Double(i) / Double(cols)
            for t in 0...steps {
                let pt = toView(P.map(Warp.output(s, H, m, u, Double(t) / Double(steps))))
                t == 0 ? path.move(to: pt) : path.line(to: pt)
            }
        }
        for j in 0...rows {
            let v = Double(j) / Double(rows)
            for t in 0...steps {
                let pt = toView(P.map(Warp.output(s, H, m, Double(t) / Double(steps), v)))
                t == 0 ? path.move(to: pt) : path.line(to: pt)
            }
        }
        path.stroke()

        let hs = handles()
        let nodes = mode == .bezier ? s.meshPointCount : hs.count
        if mode == .bezier, hs.count == nodes + 4 {
            // Handle lines through the picked point, like Illustrator's smooth point.
            NSColor.systemCyan.setStroke()
            let lines = NSBezierPath()
            lines.lineWidth = 1
            for e in [(nodes, nodes + 2), (nodes + 1, nodes + 3)] {
                lines.move(to: toView(hs[e.0])); lines.line(to: toView(hs[e.1]))
            }
            lines.stroke()
        }
        // Every point is yellow (handle ends cyan); the one the arrow keys move has a white ring
        // (Akira 2026-12-03). The always-on frame marks none.
        let marked = modeOf() != .none
        for (k, h) in hs.enumerated() {
            let c = toView(h)
            let isSel = marked && k == selected
            if k >= nodes {
                let r: CGFloat = 4.5
                let sq = NSBezierPath(rect: NSRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2))
                NSColor.systemCyan.setFill()
                sq.fill()
                NSColor.black.setStroke()
                sq.lineWidth = 1
                sq.stroke()
                if isSel { NSColor.white.setStroke(); let ring = NSBezierPath(rect: sq.bounds.insetBy(dx: -3, dy: -3)); ring.lineWidth = 2; ring.stroke() }
                continue
            }
            let r: CGFloat = mode == .bezier && k == min(max(0, anchorOf()), nodes - 1) ? 8 : 6
            let o = NSBezierPath(ovalIn: NSRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2))
            NSColor.systemYellow.setFill()
            o.fill()
            NSColor.black.setStroke()
            o.lineWidth = 1
            o.stroke()
            if isSel {
                NSColor.white.setStroke()
                let ring = NSBezierPath(ovalIn: o.bounds.insetBy(dx: -3.5, dy: -3.5))
                ring.lineWidth = 2
                ring.stroke()
            }
        }
    }

    /// Name (large, bold) and file (smaller) in a dark box at the middle of each layer, sized to the
    /// layer so small layers stay readable and large ones read from a distance.
    private func drawLabels() {
        for l in labels() {
            let r = NSRect(x: l.box.minX * bounds.width, y: l.box.minY * bounds.height,
                           width: l.box.width * bounds.width, height: l.box.height * bounds.height)
            guard r.width > 8, r.height > 8 else { continue }
            let big = max(10, min(r.height * 0.16, r.width * 0.09, 72))
            let name = NSAttributedString(string: l.name, attributes: [.font: NSFont.boldSystemFont(ofSize: big), .foregroundColor: NSColor.white])
            let file = NSAttributedString(string: l.file, attributes: [.font: NSFont.systemFont(ofSize: max(9, big * 0.5)), .foregroundColor: NSColor.white.withAlphaComponent(0.85)])
            let showFile = l.file != l.name
            let ns = name.size(), fs = showFile ? file.size() : .zero
            let pad = big * 0.25
            let w = min(max(ns.width, fs.width) + pad * 2, r.width - 4)
            let h = ns.height + fs.height + pad * 2
            let box = NSRect(x: r.midX - w / 2, y: r.midY - h / 2, width: w, height: h)
            NSColor.black.withAlphaComponent(0.6).setFill()
            NSBezierPath(roundedRect: box, xRadius: big * 0.2, yRadius: big * 0.2).fill()
            NSGraphicsContext.saveGraphicsState()
            NSBezierPath(rect: box).addClip()
            name.draw(at: NSPoint(x: box.midX - min(ns.width, w - pad * 2) / 2 , y: box.maxY - pad - ns.height))
            if showFile { file.draw(at: NSPoint(x: box.midX - min(fs.width, w - pad * 2) / 2, y: box.minY + pad)) }
            NSGraphicsContext.restoreGraphicsState()
        }
    }
}
