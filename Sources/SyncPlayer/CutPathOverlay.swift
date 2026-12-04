import AppKit
import simd

/// Editing a Cut's paths on the preview itself (Akira 2026-12-05): the selected layer's Cut paths are drawn over
/// the picture, carried through the layer's position, rotation, corner pin and mesh, and their points and handles
/// are dragged there. New paths are still drawn in the Cut editor with the pen. Only while the mode is on, and
/// it takes a click only on a point, a handle or a line, so the preview's own editing keeps everything else.
final class CutPathOverlay: NSView {
    /// What the overlay needs about the selected layer: its Cut, its look, the Screen's and the picture's aspects.
    struct Context {
        var clipID: String
        var cut: Cut
        var look: DisplaySettings
        var viewAspect: Double
        var videoAspect: Double
    }

    var context: () -> Context? = { nil }
    var isOn: () -> Bool = { false }
    /// Changes the stored Cut (the model's updateCut).
    var edit: (String, String, (inout Cut) -> Void) -> Void = { _, _, _ in }
    /// The Cut editor's Delete key hook and its "last click" stamp, shared with the Cut editor window.
    var setDelete: ((() -> Void)?) -> Void = { _ in }
    var stamp: () -> Void = {}

    struct PointID: Hashable { var path: Int; var index: Int }
    private enum Drag { case points, out(PointID), inn(PointID) }

    private var picks: Set<PointID> = []
    private var drag: Drag?
    private var startCut: Cut?
    private var startMouse = SIMD2<Double>(0, 0)       // the mouse at the press, as a cut-space point
    private var lastCutID: String?

    override var isFlipped: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    // MARK: the picture's map (a cut-space point (x right, y down) to this view)

    private struct Map {
        let s: DisplaySettings, H: Warp.Homography, m: [Double], P: Warp.Place
        init(_ c: Context) {
            s = c.look
            let q = Warp.corners(c.look, viewAspect: c.viewAspect, videoAspect: c.videoAspect)
            H = Warp.Homography(q)
            m = c.look.meshOffsets
            P = Warp.Place(c.look, corners: q, viewAspect: c.viewAspect)
        }
        /// The normalized window position (0,0 bottom-left) of a point of the cut's picture.
        func forward(_ x: Double, _ y: Double) -> SIMD2<Double> { P.map(Warp.output(s, H, m, x, 1 - y)) }
        /// The cut-space point that lands on window position `p`: the corner pin's inverse as a guess, then Newton's
        /// steps with a numeric slope (the mesh bends the map).
        func inverse(_ p: SIMD2<Double>) -> SIMD2<Double> {
            var u = 0.5, v = 0.5
            if let g = H.unmap(P.unmap(p).x, P.unmap(p).y) { u = g.x; v = g.y }
            let h = 1e-4
            for _ in 0..<8 {
                let f = P.map(Warp.output(s, H, m, u, v)) - p
                if abs(f.x) + abs(f.y) < 1e-7 { break }
                let fu = (P.map(Warp.output(s, H, m, u + h, v)) - P.map(Warp.output(s, H, m, u - h, v))) / (2 * h)
                let fv = (P.map(Warp.output(s, H, m, u, v + h)) - P.map(Warp.output(s, H, m, u, v - h))) / (2 * h)
                let det = fu.x * fv.y - fv.x * fu.y
                guard abs(det) > 1e-12 else { break }
                u -= (f.x * fv.y - fv.x * f.y) / det
                v -= (fu.x * f.y - f.x * fu.y) / det
                u = min(1.5, max(-0.5, u)); v = min(1.5, max(-0.5, v))
            }
            return SIMD2(min(1, max(0, u)), min(1, max(0, 1 - v)))
        }
    }

    private func viewPoint(_ n: SIMD2<Double>) -> NSPoint { NSPoint(x: n.x * bounds.width, y: n.y * bounds.height) }
    private func norm(_ p: NSPoint) -> SIMD2<Double> { SIMD2(Double(p.x / max(1, bounds.width)), Double(p.y / max(1, bounds.height))) }

    // MARK: points, handles and lines in view coordinates

    private func anchor(_ c: Cut, _ map: Map, _ id: PointID) -> NSPoint? {
        let pts = c.path(id.path).points
        guard id.index < pts.count else { return nil }
        return viewPoint(map.forward(pts[id.index].x, pts[id.index].y))
    }

    /// The handle ends of the picked points: (point, out?, position).
    private func handleEnds(_ c: Cut, _ map: Map) -> [(PointID, Bool, NSPoint)] {
        var out: [(PointID, Bool, NSPoint)] = []
        for id in picks.sorted(by: { ($0.path, $0.index) < ($1.path, $1.index) }) {
            let pts = c.path(id.path).points
            guard id.index < pts.count else { continue }
            let p = pts[id.index]
            if let x = p.ox, let y = p.oy { out.append((id, true, viewPoint(map.forward(x, y)))) }
            if let x = p.ix, let y = p.iy { out.append((id, false, viewPoint(map.forward(x, y)))) }
        }
        return out
    }

    private func sampled(_ pts: [CutPoint], open: Bool, _ map: Map) -> [NSPoint] {
        guard pts.count >= 2 else { return [] }
        var out: [NSPoint] = []
        let segs = pts.count - (open ? 1 : 0)
        for i in 0..<segs {
            let a = pts[i], b = pts[(i + 1) % pts.count]
            let c1x = a.hasOut ? a.ox! : a.x, c1y = a.hasOut ? a.oy! : a.y
            let c2x = b.hasIn ? b.ix! : b.x, c2y = b.hasIn ? b.iy! : b.y
            for k in 0...16 {
                let t = Double(k) / 16, u = 1 - t
                let x = u * u * u * a.x + 3 * u * u * t * c1x + 3 * u * t * t * c2x + t * t * t * b.x
                let y = u * u * u * a.y + 3 * u * u * t * c1y + 3 * u * t * t * c2y + t * t * t * b.y
                out.append(viewPoint(map.forward(x, y)))
            }
        }
        return out
    }

    private func near(_ a: NSPoint, _ b: NSPoint, _ d: CGFloat) -> Bool { hypot(a.x - b.x, a.y - b.y) <= d }

    private func hitPoint(_ c: Cut, _ map: Map, _ at: NSPoint) -> PointID? {
        for j in (0..<c.pathCount).reversed() {
            for i in c.path(j).points.indices.reversed() {
                let id = PointID(path: j, index: i)
                if let p = anchor(c, map, id), near(p, at, 9) { return id }
            }
        }
        return nil
    }

    private func hitHandle(_ c: Cut, _ map: Map, _ at: NSPoint) -> Drag? {
        for (id, isOut, p) in handleEnds(c, map) where near(p, at, 9) { return isOut ? .out(id) : .inn(id) }
        return nil
    }

    private func onLine(_ c: Cut, _ map: Map, _ at: NSPoint) -> Bool {
        for j in 0..<c.pathCount {
            let q = c.path(j)
            let s = sampled(q.points, open: q.open, map)
            for k in 1..<max(1, s.count) where distance(at, s[k - 1], s[k]) <= 6 { return true }
        }
        return false
    }

    private func distance(_ p: NSPoint, _ a: NSPoint, _ b: NSPoint) -> CGFloat {
        let dx = b.x - a.x, dy = b.y - a.y
        let l2 = dx * dx + dy * dy
        guard l2 > 0 else { return hypot(p.x - a.x, p.y - a.y) }
        let t = max(0, min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / l2))
        return hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
    }

    // MARK: drawing

    override func draw(_ dirtyRect: NSRect) {
        guard isOn(), let ctx = context() else { return }
        let map = Map(ctx)
        let c = ctx.cut
        for j in 0..<c.pathCount {
            let q = c.path(j)
            let s = sampled(q.points, open: q.open, map)
            guard s.count >= 2 else { continue }
            let path = NSBezierPath()
            path.move(to: s[0])
            for p in s.dropFirst() { path.line(to: p) }
            if !q.open { path.close() }
            NSColor.black.withAlphaComponent(0.55).setStroke()
            path.lineWidth = 3
            path.stroke()
            (q.open ? NSColor.yellow : NSColor.white).setStroke()
            path.lineWidth = 1.5
            path.stroke()
        }
        for (_, _, p) in handleEnds(c, map) {
            NSColor.cyan.setFill()
            NSBezierPath(ovalIn: NSRect(x: p.x - 3.5, y: p.y - 3.5, width: 7, height: 7)).fill()
        }
        for id in picks {
            guard let a = anchor(c, map, id) else { continue }
            let pts = c.path(id.path).points
            let pp = pts[id.index]
            for h in [(pp.ox, pp.oy), (pp.ix, pp.iy)] {
                guard let hx = h.0, let hy = h.1 else { continue }
                let e = viewPoint(map.forward(hx, hy))
                let line = NSBezierPath(); line.move(to: a); line.line(to: e)
                NSColor.cyan.setStroke(); line.lineWidth = 1; line.stroke()
            }
        }
        for j in 0..<c.pathCount {
            for i in c.path(j).points.indices {
                let id = PointID(path: j, index: i)
                guard let p = anchor(c, map, id) else { continue }
                let r = NSRect(x: p.x - 4, y: p.y - 4, width: 8, height: 8)
                (picks.contains(id) ? NSColor.cyan : NSColor.white).setFill()
                r.fill()
                NSColor.black.setStroke()
                NSBezierPath(rect: r).stroke()
            }
        }
    }

    // MARK: events

    /// Takes a click only on a point, a handle or a line (otherwise the preview's own overlay below gets it).
    override func hitTest(_ point: NSPoint) -> NSView? {
        guard isOn(), let ctx = context() else { return nil }
        let p = convert(point, from: superview)
        let map = Map(ctx)
        if hitHandle(ctx.cut, map, p) != nil || hitPoint(ctx.cut, map, p) != nil || onLine(ctx.cut, map, p) { return self }
        return nil
    }

    private func refreshState(_ ctx: Context) {
        if lastCutID != ctx.cut.id { picks = []; lastCutID = ctx.cut.id }
        picks = picks.filter { $0.path < ctx.cut.pathCount && $0.index < ctx.cut.path($0.path).points.count }
        setDelete(picks.isEmpty ? nil : { [weak self] in self?.deletePicked() })
    }

    override func mouseDown(with e: NSEvent) {
        guard isOn(), let ctx = context() else { return }
        stamp()
        let p = convert(e.locationInWindow, from: nil)
        let map = Map(ctx)
        let shift = e.modifierFlags.contains(.shift)
        startCut = ctx.cut
        startMouse = map.inverse(norm(p))
        if let h = hitHandle(ctx.cut, map, p) {
            drag = h
        } else if let id = hitPoint(ctx.cut, map, p) {
            if shift { if picks.contains(id) { picks.remove(id) } else { picks.insert(id) } }
            else if !picks.contains(id) { picks = [id] }
            drag = picks.contains(id) ? .points : nil
        } else {
            if !shift { picks = [] }
            drag = nil
        }
        refreshState(ctx)
        needsDisplay = true
    }

    override func mouseDragged(with e: NSEvent) {
        guard isOn(), let ctx = context(), let d = drag, let s = startCut else { return }
        let map = Map(ctx)
        let here = map.inverse(norm(convert(e.locationInWindow, from: nil)))
        let dx = here.x - startMouse.x, dy = here.y - startMouse.y
        let ids = picks
        let smooth = !e.modifierFlags.contains(.option)
        edit(ctx.clipID, ctx.cut.id) { cut in
            switch d {
            case .points:
                for j in 0..<s.pathCount {
                    var q = s.path(j)
                    for i in q.points.indices where ids.contains(PointID(path: j, index: i)) {
                        var p = q.points[i]
                        let mx = max(-p.x, min(1 - p.x, dx)), my = max(-p.y, min(1 - p.y, dy))
                        p.x += mx; p.y += my
                        if let a = p.ox, let b = p.oy { p.ox = min(1, max(0, a + mx)); p.oy = min(1, max(0, b + my)) }
                        if let a = p.ix, let b = p.iy { p.ix = min(1, max(0, a + mx)); p.iy = min(1, max(0, b + my)) }
                        q.points[i] = p
                    }
                    cut.setPath(j, q)
                }
            case .out(let id):
                var q = s.path(id.path)
                guard id.index < q.points.count else { return }
                q.points[id.index].ox = here.x; q.points[id.index].oy = here.y
                if smooth {   // the other handle mirrors it (hold option for a sharp corner)
                    let p = q.points[id.index]
                    q.points[id.index].ix = min(1, max(0, 2 * p.x - here.x)); q.points[id.index].iy = min(1, max(0, 2 * p.y - here.y))
                }
                cut.setPath(id.path, q)
            case .inn(let id):
                var q = s.path(id.path)
                guard id.index < q.points.count else { return }
                q.points[id.index].ix = here.x; q.points[id.index].iy = here.y
                if smooth {
                    let p = q.points[id.index]
                    q.points[id.index].ox = min(1, max(0, 2 * p.x - here.x)); q.points[id.index].oy = min(1, max(0, 2 * p.y - here.y))
                }
                cut.setPath(id.path, q)
            }
        }
        needsDisplay = true
    }

    override func mouseUp(with e: NSEvent) {
        drag = nil; startCut = nil
        needsDisplay = true
    }

    /// Delete: removes the picked points (a closed path with fewer than 3 points goes away).
    func deletePicked() {
        guard let ctx = context(), !picks.isEmpty else { return }
        let ids = picks
        picks = []
        edit(ctx.clipID, ctx.cut.id) { cut in
            for j in (0..<cut.pathCount).reversed() {
                var q = cut.path(j)
                for i in q.points.indices.reversed() where ids.contains(PointID(path: j, index: i)) { q.points.remove(at: i) }
                cut.setPath(j, q)
            }
            if !cut.closedPaths.isEmpty || cut.pathCount > 0 { cut.normalizePaths() }
        }
        setDelete(nil)
        needsDisplay = true
    }
}
