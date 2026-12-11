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
    /// ⌥ held when a move drag starts: leave a copy where the layer was and move the copy (Illustrator; #390).
    var duplicateForDrag: (() -> Void)?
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
        /// Frame, no modifier: uniform scale with the opposite point (view px) held still.
        case fit(anchor: NSPoint, handle: NSPoint, look: Double, dist0: Double)
        /// Frame edge handle: stretch across that edge only (⇧: keep the proportions via `fit`).
        case edge(Int)
        /// ⌘ on an edge handle: both ends of the edge move together.
        case edgePin(Int)
        /// A press on empty space: a selection rectangle (⇧ / ⌘ adds to the picked layers).
        case marquee(additive: Bool)
        /// Several layers picked (Akira 2026-12-07): the group's frame moves, scales (the opposite corner held; its
        /// view point and the handle's distance from it) or turns (about the frame's middle) all of them.
        case groupMove
        case groupScale(anchor: NSPoint, dist0: Double)
        case groupTurn(last: Double, total: Double)
        case pan
        /// A guide being pulled out of a ruler (a vertical guide from the left ruler, a horizontal one from the top ruler) or moved.
        case guide(vertical: Bool, index: Int)
        /// The centre cross of the transform frame: the point scale and rotation turn about (#392). Double-click puts it back.
        case pivot
        /// A crop-frame handle (see CropEdit) dragged while cropping; the look the drag began with.
        case crop(handle: Int, start: DisplaySettings)
    }
    private var gesture: Gesture?

    // Preview grid and snapping (Akira 2026-12-07). The grid and the guides are drawn on the preview only.
    /// The grid is shown (preview only), its spacing as a fraction of the Screen's width, and whether a
    /// drag snaps to it / to the other layers and the Screen (their edges and middles).
    var gridOn: () -> Bool = { false }
    var gridStep: () -> Double = { 0.1 }
    var snapGrid: () -> Bool = { false }
    var snapObjects: () -> Bool = { false }
    /// The other visible layers' boxes (normalized), for snapping.
    var otherBoxes: () -> [CGRect] = { [] }
    /// Selecting several layers in the Preview (Akira 2026-12-07): the rectangle dragged from empty
    /// space (normalized, additive), its end, ⇧ / ⌘ click on a layer (toggle), the right-click menu
    /// of a picked group, and the boxes of the picked layers (drawn dashed).
    var marquee: ((CGRect, Bool) -> Void)?
    var marqueeEnd: (() -> Void)?
    var toggleAt: ((SIMD2<Double>) -> Void)?
    var multiMenu: ((SIMD2<Double>) -> NSMenu?)?
    var pickedBoxes: () -> [CGRect] = { [] }
    /// The group transform of the picked layers: begin (remember their settings), move by a fraction of the view,
    /// scale by a factor about a point, turn by degrees about a point, end.
    var groupBegin: (() -> Void)?
    var groupMoveBy: ((Double, Double) -> Void)?
    var groupScaleBy: ((Double, SIMD2<Double>) -> Void)?
    var groupTurnBy: ((Double, SIMD2<Double>) -> Void)?
    var groupEnd: (() -> Void)?
    /// The frame around the picked layers (normalized), nil unless several are picked.
    var groupBox: CGRect? {
        let b = pickedBoxes()
        guard b.count > 1 else { return nil }
        return b.dropFirst().reduce(b[0]) { $0.union($1) }
    }
    private var marqueeRect: NSRect?
    private var guideX: [Double] = [], guideY: [Double] = []
    private var moveOrigin: SIMD2<Double>?
    private var pointOrigin: SIMD2<Double>?
    private var reverseSnap = false   // ⌃ held: the opposite of the switches, for this drag

    /// Rulers (top and left, 0–100 % of the Screen) and the guide lines pulled out of them (#382). Preview only.
    var rulersOn: () -> Bool = { false }
    var guideLines: () -> Guides = { Guides() }
    var setGuideLines: ((Guides) -> Void)?
    /// Double-click on a guide: ask for its value (a fraction in, a fraction out; nil = cancelled).
    var askGuideValue: ((Double, Bool) -> Double?)?
    /// The crop frame is shown and dragged (Properties' Crop open, or the C key) instead of the transform frame (#391).
    var isCropping: () -> Bool = { false }
    /// The number shown at a ruler tick for a fraction of the Screen's width / height, in the chosen unit (nil: percent).
    var rulerLabel: ((Double, Bool) -> String)?
    private static let rulerWidth: CGFloat = 16
    private func inTopRuler(_ p: NSPoint) -> Bool { rulersOn() && p.y >= bounds.height - Self.rulerWidth && p.x >= Self.rulerWidth }
    private func inLeftRuler(_ p: NSPoint) -> Bool { rulersOn() && p.x <= Self.rulerWidth && p.y <= bounds.height - Self.rulerWidth }
    /// Which composition guides are shown: a centre cross, thirds, the safe-area frames (Preview only; #383).
    var overlayGuides: () -> (centre: Bool, thirds: Bool, safe: Bool) = { (false, false, false) }

    private static let snapPx = 6.0
    /// The shift (normalized) that puts one of `vals` on a target within a few pixels, and the guide
    /// to draw (an object target; grid lines are already on screen). Nil when nothing is near.
    func snapShift(_ vals: [Double], horizontal: Bool) -> (shift: Double, guide: Double?)? {
        let ext = Double(horizontal ? bounds.width : bounds.height)
        guard ext > 0, !vals.isEmpty else { return nil }
        let tol = Self.snapPx / ext
        var best: (d: Double, shift: Double, guide: Double?)?
        func offer(_ t: Double, guide: Bool) {
            for v in vals {
                let d = t - v
                if abs(d) <= tol, best == nil || abs(d) < abs(best!.d) { best = (d, d, guide ? t : nil) }
            }
        }
        if gridOn() && (snapGrid() != reverseSnap) {
            let st = max(0.002, gridStep()) * (horizontal ? 1 : Double(bounds.width / max(1, bounds.height)))
            for v in vals { offer((v / st).rounded() * st, guide: false) }
        }
        if snapObjects() != reverseSnap {
            for t in [0.0, 0.5, 1.0] { offer(t, guide: true) }
            if overlayGuides().thirds { for t in OverlayGuides.thirds { offer(t, guide: true) } }
            if rulersOn() { for t in (horizontal ? guideLines().v : guideLines().h) { offer(t, guide: false) } }   // the guide lines are already on screen
            for r in otherBoxes() {
                let lo = Double(horizontal ? r.minX : r.minY), hi = Double(horizontal ? r.maxX : r.maxY)
                for t in [lo, (lo + hi) / 2, hi] { offer(t, guide: true) }
            }
        }
        return best.map { ($0.shift, $0.guide) }
    }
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
        if gesture == nil { cursor(at: p, option: e.modifierFlags.contains(.option), pin: pinKey(e)).set() }
    }
    /// ⌘ pins a corner alone (Windows: Ctrl). ⌃ here is the "reverse snapping" key instead.
    private func pinKey(_ e: NSEvent) -> Bool { e.modifierFlags.contains(.command) }
    override func mouseExited(with e: NSEvent) { lastMouse = nil; NSCursor.arrow.set() }
    override func flagsChanged(with e: NSEvent) {
        if gesture == nil, let p = lastMouse { cursor(at: p, option: e.modifierFlags.contains(.option), pin: pinKey(e)).set() }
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

    private static var horiz: NSCursor { symbolCursor("arrow.left.and.right", fallback: .resizeLeftRight) }
    private static var vert: NSCursor { symbolCursor("arrow.up.and.down", fallback: .resizeUpDown) }

    private func cursor(at p: NSPoint, option: Bool, pin: Bool = false) -> NSCursor {
        if handTool() && panBy != nil { return .openHand }
        guard mode != .none, bounds.width > 0, bounds.height > 0 else { return .arrow }
        var best = -1, bestD = 18.0
        let hs = handles()
        for (k, h) in hs.enumerated() {
            let v = toView(h), d = hypot(v.x - p.x, v.y - p.y)
            if d < bestD { bestD = d; best = k }
        }
        if best >= 0 {
            if isFrame {
                // ⌘: a pin (crosshair); otherwise the resize arrow along the edge or the diagonal.
                if pin { return .crosshair }
                if best >= 4 {
                    let a = toView(hs[(best - 4)]), b = toView(hs[(best - 3) % 4])
                    // The edge runs mostly sideways: its handle stretches up/down, and the other way round.
                    return abs(b.x - a.x) >= abs(b.y - a.y) ? Self.vert : Self.horiz
                }
            }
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

    /// The Illustrator-style transform frame: no edit mode is on, so the selected layer shows a thin
    /// frame with white square handles at the corners and the middle of the edges. A plain drag on a
    /// corner scales with the opposite corner held still and the proportions kept (⌥: about the middle);
    /// ⌘ (Windows: Ctrl) on a corner pins that corner alone. An edge handle stretches across that edge
    /// (⇧: keeps the proportions; ⌘: moves the edge's two corners).
    var isFrame: Bool { modeOf() == .none && alwaysTransform && settings() != nil }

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
        case .corners:
            var c: [SIMD2<Double>] = []
            for k in 0..<4 { c.append(P.map(SIMD2<Double>(q[k * 2], q[k * 2 + 1]))) }
            guard isFrame else { return c }
            var out = c
            for k in 0..<4 {
                let a: SIMD2<Double> = c[k], b: SIMD2<Double> = c[(k + 1) % 4]
                out.append((a + b) / 2)
            }
            return out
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
            s = Warp.withPivot(s, nil, viewAspect: a.view, videoAspect: a.video)   // the corners are stored about the middle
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

    /// Uniform scale so the pointer keeps its ratio of distance to the anchor (view px), with the
    /// anchor's point on the picture held still (position follows).
    func fit(anchor o: NSPoint, look: Double, dist0: Double, to p: NSPoint) {
        guard var s = settings(), bounds.width > 0, bounds.height > 0 else { return }
        let a = aspects()
        let on = SIMD2(Double(o.x / bounds.width), Double(o.y / bounds.height))
        // Which point of the picture is under the anchor now (in the layer's own, unplaced terms).
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let back = Warp.Place(s, corners: q, viewAspect: a.view).unmap(on)
        s.scale = max(0.01, look * Double(hypot(p.x - o.x, p.y - o.y)) / dist0)
        let P2 = Warp.Place(s, corners: q, viewAspect: a.view)
        s.posX += on.x - P2.map(back).x
        s.posY += on.y - P2.map(back).y
        onChange?(s)
        needsDisplay = true
    }

    /// An edge handle: the edge (corners k and k+1) goes with the pointer across the edge, the
    /// opposite edge stays (a stretch of one side, as in Illustrator).
    func stretchEdge(_ k: Int, by dpx: SIMD2<Double>) {
        guard let s = settings(), bounds.width > 0, bounds.height > 0 else { return }
        let a = aspects()
        let Q = Warp.placedCorners(s, viewAspect: a.view, videoAspect: a.video)
        let i = k, j = (k + 1) % 4
        let W = Double(bounds.width), Hh = Double(bounds.height)
        let e = SIMD2((Q[j].x - Q[i].x) * W, (Q[j].y - Q[i].y) * Hh)
        let len = hypot(e.x, e.y)
        guard len > 1e-6 else { return }
        let n = SIMD2(-e.y / len, e.x / len)
        let t = dpx.x * n.x + dpx.y * n.y
        pinEdge(k, by: SIMD2(n.x * t / W, n.y * t / Hh))
    }

    /// Both ends of edge k move by d (normalized); the other two corners stay.
    func pinEdge(_ k: Int, by d: SIMD2<Double>) {
        guard var s = settings() else { return }
        let a = aspects()
        var Q = Warp.placedCorners(s, viewAspect: a.view, videoAspect: a.video)
        Q[k] += d; Q[(k + 1) % 4] += d
        s = Warp.withPivot(s, nil, viewAspect: a.view, videoAspect: a.video)
        s.corners = Warp.cornersLanding(at: Q, s, viewAspect: a.view)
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
            if !handTool(), let n = norm(p), let multi = multiMenu, let menu = multi(n) {
                NSMenu.popUpContextMenu(menu, with: e, for: self); return
            }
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
        moveOrigin = nil; pointOrigin = nil
        // Hand tool: the drag pans the preview, nothing else.
        if handTool(), panBy != nil { gesture = .pan; return }
        if beginGuideGesture(p, e) { return }
        if isFrame, isCropping(), let s = settings(), let k = cropHandle(at: p, s) { gesture = .crop(handle: k, start: s); return }
        // Several layers picked: their frame. A corner scales (the opposite one stays), just outside a corner turns,
        // inside moves the group; ⇧ / ⌘ keep adding to the picked ones.
        if !e.modifierFlags.contains(.shift), !e.modifierFlags.contains(.command), groupBegin != nil, let U = groupBox, let n = norm(p) {
            let cs = [SIMD2(Double(U.minX), Double(U.minY)), SIMD2(Double(U.maxX), Double(U.minY)),
                      SIMD2(Double(U.maxX), Double(U.maxY)), SIMD2(Double(U.minX), Double(U.maxY))]
            let dists = cs.map { c -> Double in let v = toView(c); return Double(hypot(v.x - p.x, v.y - p.y)) }
            if let k = dists.indices.min(by: { dists[$0] < dists[$1] }) {
                if dists[k] < 10 {
                    let o = toView(cs[(k + 2) % 4]), v = toView(cs[k])
                    gesture = .groupScale(anchor: o, dist0: max(1, Double(hypot(v.x - o.x, v.y - o.y))))
                } else if !U.contains(CGPoint(x: n.x, y: n.y)), dists[k] < 36 {
                    let mid = SIMD2(Double(U.midX), Double(U.midY))
                    gesture = .groupTurn(last: angle(from: mid, to: p), total: 0)
                } else if U.contains(CGPoint(x: n.x, y: n.y)) {
                    gesture = .groupMove
                }
            }
            if gesture != nil { groupBegin?(); return }
        }
        // The centre cross of the frame: drag moves the pivot, double-click puts it back in the middle.
        if isFrame, !isCropping(), !e.modifierFlags.contains(.shift), !e.modifierFlags.contains(.command), let c = layerCenter() {
            let v = toView(c)
            if hypot(v.x - p.x, v.y - p.y) < 7 {
                if e.clickCount >= 2, let s = settings() {
                    let a = aspects()
                    onChange?(Warp.withPivot(s, nil, viewAspect: a.view, videoAspect: a.video))
                    needsDisplay = true
                } else { gesture = .pivot }
                return
            }
        }
        if mode == .none {
            // A press picks the layer (the frame appears) and, over it, starts moving it at once.
            if let n = norm(p) {
                let add = e.modifierFlags.contains(.shift) || e.modifierFlags.contains(.command)
                if add, let t = toggleAt {
                    if topIsSelected?(n) != nil { t(n) } else { gesture = .marquee(additive: true) }
                    return
                }
                pick?(n)
                if settings() != nil, let top = topIsSelected, top(n) == true { gesture = .move }
                else if marquee != nil, topIsSelected?(n) == nil { gesture = .marquee(additive: false) }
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
            if isFrame, let s = settings() {
                let H = handles(), v = toView(H[best])
                let pin = pinKey(e), opt = e.modifierFlags.contains(.option), shift = e.modifierFlags.contains(.shift)
                if best < 4 {
                    if pin { gesture = .point(best) }
                    else if opt, let c = layerCenter() {
                        let cv = toView(c)
                        gesture = .scale(look: s.scale, dist0: max(1, Double(hypot(v.x - cv.x, v.y - cv.y))))
                    } else {
                        let o = toView(H[(best + 2) % 4])
                        gesture = .fit(anchor: o, handle: v, look: s.scale, dist0: max(1, Double(hypot(v.x - o.x, v.y - o.y))))
                    }
                } else if pin { gesture = .edgePin(best - 4) }
                else if opt, let c = layerCenter() {
                    let cv = toView(c)
                    gesture = .scale(look: s.scale, dist0: max(1, Double(hypot(v.x - cv.x, v.y - cv.y))))
                } else if shift {
                    let o = toView(H[(best - 4 + 2) % 4 + 4])
                    gesture = .fit(anchor: o, handle: v, look: s.scale, dist0: max(1, Double(hypot(v.x - o.x, v.y - o.y))))
                } else { gesture = .edge(best - 4) }
                return
            }
            // ⇧ or ⌥ on a point scales the whole layer (corners and mesh) with its aspect kept, about its
            // middle (a corner pin point otherwise).
            if e.modifierFlags.contains(.option) || e.modifierFlags.contains(.shift), let s = settings(), let c = layerCenter() {
                let v = toView(c)
                gesture = .scale(look: s.scale, dist0: max(1, Double(hypot(p.x - v.x, p.y - v.y))))
            } else { gesture = .point(best) }
            return
        }
        guard let n = norm(p) else { return }
        if e.modifierFlags.contains(.shift) || e.modifierFlags.contains(.command), let t = toggleAt, topIsSelected != nil {
            // ⇧ / ⌘ click: add the layer to / take it out of the picked layers; on empty space start an adding rectangle.
            if topIsSelected?(n) != nil { t(n) } else { gesture = .marquee(additive: true) }
            return
        }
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
                } else { pick?(n); if marquee != nil { gesture = .marquee(additive: false) } }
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
        case .groupMove:
            NSCursor.closedHand.set()
            groupMoveBy?(Double(p.x - downPoint.x) / Double(bounds.width), Double(p.y - downPoint.y) / Double(bounds.height))
            needsDisplay = true
        case .groupScale(let o, let dist0):
            let on = SIMD2(Double(o.x) / Double(bounds.width), Double(o.y) / Double(bounds.height))
            groupScaleBy?(max(0.02, Double(hypot(p.x - o.x, p.y - o.y)) / dist0), on)
            needsDisplay = true
        case .groupTurn(let last, let total):
            guard let U = groupBox else { return }
            let mid = SIMD2(Double(U.midX), Double(U.midY))
            let now = angle(from: mid, to: p)
            var d = now - last
            if d > 180 { d -= 360 } else if d < -180 { d += 360 }
            let sum = total + d
            gesture = .groupTurn(last: now, total: sum)
            groupTurnBy?(e.modifierFlags.contains(.shift) ? (sum / 15).rounded() * 15 : sum, mid)
            needsDisplay = true
        case .marquee(let add):
            let r = NSRect(x: min(p.x, downPoint.x), y: min(p.y, downPoint.y), width: abs(p.x - downPoint.x), height: abs(p.y - downPoint.y))
            marqueeRect = r
            marquee?(CGRect(x: r.minX / bounds.width, y: r.minY / bounds.height, width: r.width / bounds.width, height: r.height / bounds.height), add)
            needsDisplay = true
        case .fit(let o, let h, let look, let dist0):
            reverseSnap = e.modifierFlags.contains(.control)
            guideX = []; guideY = []
            var q = p
            let r = Double(hypot(p.x - o.x, p.y - o.y)) / dist0
            let W = Double(bounds.width), Hh = Double(bounds.height)
            if r > 0.001 {
                // The handle moves along the line from the anchor; snap its place on either axis.
                let on = SIMD2(Double(o.x) / W, Double(o.y) / Hh), hn = SIMD2(Double(h.x) / W, Double(h.y) / Hh)
                var cand: (dpx: Double, r: Double, gx: Double?, gy: Double?)?
                if abs(hn.x - on.x) > 1e-4, let sh = snapShift([on.x + (hn.x - on.x) * r], horizontal: true) {
                    cand = (abs(sh.shift) * W, r + sh.shift / (hn.x - on.x), sh.guide, nil)
                }
                if abs(hn.y - on.y) > 1e-4, let sh = snapShift([on.y + (hn.y - on.y) * r], horizontal: false),
                   cand == nil || abs(sh.shift) * Hh < cand!.dpx {
                    cand = (abs(sh.shift) * Hh, r + sh.shift / (hn.y - on.y), nil, sh.guide)
                }
                if let c = cand, c.r > 0.001 {
                    q = NSPoint(x: o.x + (p.x - o.x) * CGFloat(c.r / r), y: o.y + (p.y - o.y) * CGFloat(c.r / r))
                    if let g = c.gx { guideX = [g] }
                    if let g = c.gy { guideY = [g] }
                }
            }
            fit(anchor: o, look: look, dist0: dist0, to: q)
        case .edge(let k):
            stretchEdge(k, by: SIMD2(Double(e.deltaX), Double(-e.deltaY)))
        case .edgePin(let k):
            pinEdge(k, by: SIMD2(Double(e.deltaX) / Double(bounds.width), Double(-e.deltaY) / Double(bounds.height)))
        case .point(let k):
            let hs = handles()
            guard k >= 0, k < hs.count else { return }
            reverseSnap = e.modifierFlags.contains(.control)
            guideX = []; guideY = []
            if pointOrigin == nil { pointOrigin = hs[k] }
            var want = pointOrigin! + SIMD2(Double(p.x - downPoint.x) / Double(bounds.width), Double(p.y - downPoint.y) / Double(bounds.height))
            if let sh = snapShift([want.x], horizontal: true) { want.x += sh.shift; if let g = sh.guide { guideX = [g] } }
            if let sh = snapShift([want.y], horizontal: false) { want.y += sh.shift; if let g = sh.guide { guideY = [g] } }
            move(k, by: want - hs[k])
        case .pivot:
            guard let s = settings(), let n = norm(p) else { return }
            let a = aspects()
            if let uv = Warp.pictureUV(at: n, s, viewAspect: a.view, videoAspect: a.video) {
                onChange?(Warp.withPivot(s, uv, viewAspect: a.view, videoAspect: a.video))
                needsDisplay = true
            }
        case .move:
            // ⌥ at the start of the drag: the copy (in front, selected) is the one that moves; the original stays.
            if moveOrigin == nil, e.modifierFlags.contains(.option), let dup = duplicateForDrag { dup(); NSCursor.dragCopy.set() }
            guard var s = settings() else { return }
            if moveOrigin == nil { moveOrigin = SIMD2(s.posX, s.posY) }
            var dx = Double(p.x - downPoint.x) / Double(bounds.width), dy = Double(p.y - downPoint.y) / Double(bounds.height)
            // ⇧ keeps to the horizontal or vertical line from where the drag began.
            if e.modifierFlags.contains(.shift) {
                if abs(p.x - downPoint.x) >= abs(p.y - downPoint.y) { dy = 0 } else { dx = 0 }
            }
            // Snap the layer's box (edges and middle) to the grid, the other layers and the Screen.
            reverseSnap = e.modifierFlags.contains(.control)
            guideX = []; guideY = []
            let a = aspects()
            let Q = Warp.placedCorners(s, viewAspect: a.view, videoAspect: a.video)
            let xs = Q.map(\.x), ys = Q.map(\.y)
            let off = SIMD2(moveOrigin!.x + dx - s.posX, moveOrigin!.y + dy - s.posY)
            let bx = [xs.min()! + off.x, (xs.min()! + xs.max()!) / 2 + off.x, xs.max()! + off.x]
            let by = [ys.min()! + off.y, (ys.min()! + ys.max()!) / 2 + off.y, ys.max()! + off.y]
            if e.modifierFlags.contains(.shift) == false || dx != 0, let sh = snapShift(bx, horizontal: true) { dx += sh.shift; if let g = sh.guide { guideX = [g] } }
            if e.modifierFlags.contains(.shift) == false || dy != 0, let sh = snapShift(by, horizontal: false) { dy += sh.shift; if let g = sh.guide { guideY = [g] } }
            s.posX = moveOrigin!.x + dx; s.posY = moveOrigin!.y + dy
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
        case .crop(let k, let start):
            guard let uv = cropPoint(p, start) else { return }
            onChange?(CropEdit.apply(handle: k, uv: uv, start: start, keepRatio: e.modifierFlags.contains(.shift),
                                     fromCentre: e.modifierFlags.contains(.option), videoAspect: aspects().video))
            needsDisplay = true
        case .guide(let vertical, let index):
            var g = guideLines()
            let x = vertical ? Double(p.x / bounds.width) : Double(p.y / bounds.height)
            g.move(vertical: vertical, index: index, to: x)
            setGuideLines?(g)
            (vertical ? NSCursor.resizeLeftRight : NSCursor.resizeUpDown).set()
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
        if case .marquee? = gesture { marqueeRect = nil; marqueeEnd?(); needsDisplay = true }
        if case .guide(let vertical, let index)? = gesture {
            // Dropped back on its ruler: the guide is removed.
            let p = convert(e.locationInWindow, from: nil)
            let outside = p.x < 0 || p.x > bounds.width || p.y < 0 || p.y > bounds.height
            let onRuler = vertical ? inLeftRuler(p) : inTopRuler(p)
            if onRuler || outside {
                var g = guideLines(); g.remove(vertical: vertical, index: index); setGuideLines?(g)
            }
            needsDisplay = true
        }
        switch gesture {
        case .groupMove?, .groupScale?, .groupTurn?:
            groupEnd?()
            // A click (no drag) inside the group picks the layer under it alone, like clicking one of a group.
            if case .groupMove? = gesture, !dragged, let n = norm(downPoint) { pick?(n) }
        default: break
        }
        gesture = nil
        moveOrigin = nil; pointOrigin = nil
        if !guideX.isEmpty || !guideY.isEmpty { guideX = []; guideY = []; needsDisplay = true }
        let p = convert(e.locationInWindow, from: nil)
        lastMouse = p
        cursor(at: p, option: e.modifierFlags.contains(.option), pin: pinKey(e)).set()
    }

    override func draw(_ dirtyRect: NSRect) {
        if gridOn() { drawGrid() }
        drawOverlayGuides()
        drawGuideLines()
        drawRulers()
        if showLabels() { drawLabels() }
        defer { drawGuides(); drawPickedAndMarquee() }
        guard mode != .none, let s = settings() else { return }
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let H = Warp.Homography(q), m = s.meshOffsets, P = Warp.Place(s, corners: q, viewAspect: a.view)

        if isFrame {
            if isCropping() {
                // While cropping the transform frame is faint and the crop frame is the one to grab.
                if let ctx = NSGraphicsContext.current?.cgContext { ctx.saveGState(); ctx.setAlpha(0.3); drawFrame(P: P, q: q, s: s); ctx.restoreGState() }
                drawCropFrame(s)
            } else { drawFrame(P: P, q: q, s: s) }
            return
        }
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

    // MARK: crop frame (#391)

    /// Where the 8 crop handles are in the view (bottom-left, bottom-right, top-right, top-left, then the four edge middles).
    private func cropHandlePoints(_ s: DisplaySettings) -> [NSPoint] {
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let H = Warp.Homography(q), P = Warp.Place(s, corners: q, viewAspect: a.view)
        return CropEdit.handleUV(s).map { toView(P.map(H.map($0.x, $0.y))) }
    }
    private func cropHandle(at p: NSPoint, _ s: DisplaySettings) -> Int? {
        var best: Int?, bestD = 10.0
        for (k, v) in cropHandlePoints(s).enumerated() {
            let d = Double(hypot(v.x - p.x, v.y - p.y))
            if d < bestD { bestD = d; best = k }
        }
        return best
    }
    /// The picture point (u, v) under a view point, for the look the drag began with.
    private func cropPoint(_ p: NSPoint, _ s: DisplaySettings) -> SIMD2<Double>? {
        guard let n = norm(p) else { return nil }
        let a = aspects()
        let q = Warp.corners(s, viewAspect: a.view, videoAspect: a.video)
        let back = Warp.Place(s, corners: q, viewAspect: a.view).unmap(n)
        return Warp.Homography(q).unmap(back.x, back.y)
    }
    private func drawCropFrame(_ s: DisplaySettings) {
        let pts = cropHandlePoints(s)
        guard pts.count == 8 else { return }
        let line = NSBezierPath()
        line.move(to: pts[0]); for k in 1..<4 { line.line(to: pts[k]) }; line.close()
        NSColor.black.withAlphaComponent(0.35).setStroke(); line.lineWidth = 3; line.stroke()
        UIColors.select.setStroke(); line.lineWidth = 1; line.stroke()
        for pt in pts {
            let sq = NSBezierPath(rect: NSRect(x: pt.x - 3.5, y: pt.y - 3.5, width: 7, height: 7))
            NSColor.white.setFill(); sq.fill()
            NSColor.black.withAlphaComponent(0.6).setStroke(); sq.lineWidth = 1; sq.stroke()
        }
    }

    /// A press on a ruler pulls a new guide out of it; a press on a guide moves it (double-click types its value).
    /// True when the press was taken by a guide.
    private func beginGuideGesture(_ p: NSPoint, _ e: NSEvent) -> Bool {
        guard rulersOn(), bounds.width > 0, bounds.height > 0, !handTool() else { return false }
        var g = guideLines()
        if inLeftRuler(p) {            // from the left ruler: a vertical guide
            g.add(vertical: true, at: Double(p.x / bounds.width)); setGuideLines?(g)
            gesture = .guide(vertical: true, index: g.v.count - 1); needsDisplay = true; return true
        }
        if inTopRuler(p) {             // from the top ruler: a horizontal guide
            g.add(vertical: false, at: Double(p.y / bounds.height)); setGuideLines?(g)
            gesture = .guide(vertical: false, index: g.h.count - 1); needsDisplay = true; return true
        }
        if p.x <= Self.rulerWidth || p.y >= bounds.height - Self.rulerWidth { return false }
        let tx = 4 / Double(bounds.width), ty = 4 / Double(bounds.height)
        let vi = Guides.nearest(g.v, to: Double(p.x / bounds.width), tol: tx)
        let hi = Guides.nearest(g.h, to: Double(p.y / bounds.height), tol: ty)
        // The nearer one on screen when both lines pass under the pointer.
        var hit: (vertical: Bool, index: Int)?
        if let i = vi, let j = hi {
            let dv = abs(g.v[i] - Double(p.x / bounds.width)) * Double(bounds.width), dh = abs(g.h[j] - Double(p.y / bounds.height)) * Double(bounds.height)
            hit = dv <= dh ? (true, i) : (false, j)
        } else if let i = vi { hit = (true, i) } else if let j = hi { hit = (false, j) }
        guard let h = hit else { return false }
        if e.clickCount >= 2 {
            let cur = h.vertical ? g.v[h.index] : g.h[h.index]
            if let x = askGuideValue?(cur, h.vertical) { g.move(vertical: h.vertical, index: h.index, to: x); setGuideLines?(g) }
            needsDisplay = true
            return true
        }
        gesture = .guide(vertical: h.vertical, index: h.index)
        return true
    }

    /// The guide lines: thin, in the selection colour with a dark edge, over the picture.
    private func drawGuideLines() {
        guard rulersOn() else { return }
        let g = guideLines()
        guard !g.isEmpty else { return }
        let path = NSBezierPath()
        for x in g.v { path.move(to: NSPoint(x: bounds.width * CGFloat(x), y: 0)); path.line(to: NSPoint(x: bounds.width * CGFloat(x), y: bounds.height)) }
        for y in g.h { path.move(to: NSPoint(x: 0, y: bounds.height * CGFloat(y))); path.line(to: NSPoint(x: bounds.width, y: bounds.height * CGFloat(y))) }
        NSColor.black.withAlphaComponent(0.35).setStroke(); path.lineWidth = 3; path.stroke()
        UIColors.select.setStroke(); path.lineWidth = 1; path.stroke()
    }

    /// The rulers along the top and left edge: a tick every 5 % (long every 10 %, with the number), 0–100 % of the Screen.
    private func drawRulers() {
        guard rulersOn(), bounds.width > 0, bounds.height > 0 else { return }
        let r = Self.rulerWidth, w = bounds.width, h = bounds.height
        NSColor.black.withAlphaComponent(0.7).setFill()
        NSRect(x: 0, y: h - r, width: w, height: r).fill()
        NSRect(x: 0, y: 0, width: r, height: h - r).fill()
        let font = NSFont.systemFont(ofSize: 7)
        let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.white.withAlphaComponent(0.85)]
        let ticks = NSBezierPath()
        for k in 0...20 {
            let t = CGFloat(k) / 20, long = k % 2 == 0
            let x = w * t, y = h * t
            let len: CGFloat = long ? r * 0.55 : r * 0.3
            ticks.move(to: NSPoint(x: x, y: h)); ticks.line(to: NSPoint(x: x, y: h - len))
            ticks.move(to: NSPoint(x: 0, y: y)); ticks.line(to: NSPoint(x: len, y: y))
            if long, k < 20, k > 0 {
                let lx = (rulerLabel?(Double(t), false) ?? "\(k * 5)") as NSString
                let ly = (rulerLabel?(Double(t), true) ?? "\(k * 5)") as NSString
                lx.draw(at: NSPoint(x: x + 2, y: h - r + 1), withAttributes: attrs)
                ly.draw(at: NSPoint(x: 1, y: y + 1), withAttributes: attrs)
            }
        }
        NSColor.white.withAlphaComponent(0.6).setStroke(); ticks.lineWidth = 1; ticks.stroke()
    }

    /// The composition guides (#383), in the selection colour with a dark line under them so they read on any picture.
    private func drawOverlayGuides() {
        let g = overlayGuides()
        guard g.centre || g.thirds || g.safe, bounds.width > 0, bounds.height > 0 else { return }
        let w = bounds.width, h = bounds.height
        func stroke(_ path: NSBezierPath, dash: Bool = false) {
            NSColor.black.withAlphaComponent(0.35).setStroke(); path.lineWidth = 3; path.stroke()
            UIColors.select.withAlphaComponent(0.9).setStroke(); path.lineWidth = 1
            if dash { path.setLineDash([4, 3], count: 2, phase: 0) }
            path.stroke()
        }
        if g.thirds {
            let path = NSBezierPath()
            for t in OverlayGuides.thirds {
                path.move(to: NSPoint(x: w * CGFloat(t), y: 0)); path.line(to: NSPoint(x: w * CGFloat(t), y: h))
                path.move(to: NSPoint(x: 0, y: h * CGFloat(t))); path.line(to: NSPoint(x: w, y: h * CGFloat(t)))
            }
            stroke(path)
        }
        if g.safe {
            for p in [OverlayGuides.actionSafe, OverlayGuides.titleSafe] {
                let f = OverlayGuides.safeFrame(percent: p)
                stroke(NSBezierPath(rect: NSRect(x: f.minX * w, y: f.minY * h, width: f.width * w, height: f.height * h)), dash: true)
            }
        }
        if g.centre {
            let c = NSPoint(x: w / 2, y: h / 2), r: CGFloat = 12
            let path = NSBezierPath()
            path.move(to: NSPoint(x: c.x - r, y: c.y)); path.line(to: NSPoint(x: c.x + r, y: c.y))
            path.move(to: NSPoint(x: c.x, y: c.y - r)); path.line(to: NSPoint(x: c.x, y: c.y + r))
            stroke(path)
        }
    }

    /// The preview's grid: thin lines every `gridStep` of the Screen's width (the same distance down),
    /// the middle lines a little stronger. Preview only; never on a Screen.
    private func drawGrid() {
        guard bounds.width > 0, bounds.height > 0 else { return }
        let sx = max(0.002, gridStep()) * Double(bounds.width), sy = sx
        guard sx >= 4 else { return }
        let path = NSBezierPath()
        var x = 0.0
        while x <= Double(bounds.width) + 0.5 { path.move(to: NSPoint(x: x, y: 0)); path.line(to: NSPoint(x: x, y: bounds.height)); x += sx }
        var y = 0.0
        while y <= Double(bounds.height) + 0.5 { path.move(to: NSPoint(x: 0, y: y)); path.line(to: NSPoint(x: bounds.width, y: y)); y += sy }
        path.lineWidth = 1
        NSColor.white.withAlphaComponent(0.28).setStroke()
        path.stroke()
        let mid = NSBezierPath()
        mid.move(to: NSPoint(x: bounds.midX, y: 0)); mid.line(to: NSPoint(x: bounds.midX, y: bounds.height))
        mid.move(to: NSPoint(x: 0, y: bounds.midY)); mid.line(to: NSPoint(x: bounds.width, y: bounds.midY))
        NSColor.white.withAlphaComponent(0.5).setStroke()
        mid.stroke()
    }

    /// The picked layers' boxes (dashed, selection colour) while several are picked, and the selection rectangle.
    private func drawPickedAndMarquee() {
        let dash: [CGFloat] = [4, 3]
        for b in pickedBoxes() {
            let r = NSRect(x: b.minX * bounds.width, y: b.minY * bounds.height, width: b.width * bounds.width, height: b.height * bounds.height)
            let path = NSBezierPath(rect: r)
            NSColor.black.withAlphaComponent(0.35).setStroke(); path.lineWidth = 3; path.stroke()
            UIColors.select.setStroke(); path.lineWidth = 1; path.setLineDash(dash, count: 2, phase: 0); path.stroke()
        }
        if let U = groupBox {
            let r = NSRect(x: U.minX * bounds.width, y: U.minY * bounds.height, width: U.width * bounds.width, height: U.height * bounds.height)
            let line = NSBezierPath(rect: r)
            NSColor.black.withAlphaComponent(0.35).setStroke(); line.lineWidth = 3; line.stroke()
            UIColors.select.setStroke(); line.lineWidth = 1; line.stroke()
            for pt in [NSPoint(x: r.minX, y: r.minY), NSPoint(x: r.maxX, y: r.minY), NSPoint(x: r.maxX, y: r.maxY), NSPoint(x: r.minX, y: r.maxY)] {
                let sq = NSBezierPath(rect: NSRect(x: pt.x - 3.5, y: pt.y - 3.5, width: 7, height: 7))
                NSColor.white.setFill(); sq.fill()
                NSColor.black.setStroke(); sq.lineWidth = 1; sq.stroke()
            }
        }
        if let r = marqueeRect {
            let path = NSBezierPath(rect: r)
            UIColors.select.withAlphaComponent(0.12).setFill(); path.fill()
            NSColor.black.withAlphaComponent(0.35).setStroke(); path.lineWidth = 3; path.stroke()
            UIColors.select.setStroke(); path.lineWidth = 1; path.setLineDash(dash, count: 2, phase: 0); path.stroke()
        }
    }

    /// Smart guides: a thin magenta line where a drag has snapped to another layer or the Screen.
    private func drawGuides() {
        guard !guideX.isEmpty || !guideY.isEmpty else { return }
        let path = NSBezierPath()
        for g in guideX { path.move(to: NSPoint(x: g * Double(bounds.width), y: 0)); path.line(to: NSPoint(x: g * Double(bounds.width), y: bounds.height)) }
        for g in guideY { path.move(to: NSPoint(x: 0, y: g * Double(bounds.height))); path.line(to: NSPoint(x: bounds.width, y: g * Double(bounds.height))) }
        path.lineWidth = 1
        NSColor(calibratedRed: 1, green: 0.1, blue: 0.75, alpha: 1).setStroke()
        path.stroke()
    }

    /// Illustrator's selection look: a thin bounding line in the selection colour (with a faint dark edge so it reads on any
    /// picture), small white squares with a dark edge at the corners and edge middles, and a small
    /// cross at the centre.
    private func drawFrame(P: Warp.Place, q: [Double], s: DisplaySettings) {
        let c = (0..<4).map { toView(P.map(SIMD2(q[$0 * 2], q[$0 * 2 + 1]))) }
        let line = NSBezierPath()
        line.move(to: c[0]); for k in 1..<4 { line.line(to: c[k]) }; line.close()
        NSColor.black.withAlphaComponent(0.35).setStroke()
        line.lineWidth = 3; line.stroke()
        UIColors.select.setStroke()   // the selection colour (green on the master, the seat's colour on a follower), not blue
        line.lineWidth = 1; line.stroke()
        let pts = c + (0..<4).map { NSPoint(x: (c[$0].x + c[($0 + 1) % 4].x) / 2, y: (c[$0].y + c[($0 + 1) % 4].y) / 2) }
        let r: CGFloat = 3.5
        for pt in pts {
            let sq = NSBezierPath(rect: NSRect(x: pt.x - r, y: pt.y - r, width: r * 2, height: r * 2))
            NSColor.white.setFill(); sq.fill()
            NSColor.black.setStroke(); sq.lineWidth = 1; sq.stroke()
        }
        let m = toView(P.c + P.pos)
        let cross = NSBezierPath()
        cross.move(to: NSPoint(x: m.x - 5, y: m.y)); cross.line(to: NSPoint(x: m.x + 5, y: m.y))
        cross.move(to: NSPoint(x: m.x, y: m.y - 5)); cross.line(to: NSPoint(x: m.x, y: m.y + 5))
        NSColor.black.withAlphaComponent(0.35).setStroke(); cross.lineWidth = 3; cross.stroke()
        NSColor.white.setStroke(); cross.lineWidth = 1; cross.stroke()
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
