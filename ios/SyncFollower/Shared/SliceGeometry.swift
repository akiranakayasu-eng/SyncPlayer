import Foundation
import CoreGraphics

enum SliceGeometry {
    /// The source rectangle in video coordinates, with the origin at the top left.
    static func sourceRect(_ cut: Cut) -> CGRect {
        CGRect(x: cut.x, y: cut.y, width: cut.w, height: cut.h)
    }

    struct Mask {
        let bounds: CGRect
        // Fill each path separately with nonzero winding. Even-odd filling a combined
        // path, or combining paths with opposite winding, can cut holes in overlaps.
        let paths: [CGPath]
        let isInverted: Bool

        func contains(_ point: CGPoint) -> Bool {
            guard bounds.contains(point) else { return false }
            let inside = paths.contains { $0.contains(point, using: .winding) }
            return paths.isEmpty || inside != isInverted
        }
    }

    /// Mask geometry in a Quartz rectangle (positive y points up).
    /// An empty mask has no effect, even if the stored Slice has invert set.
    static func mask(_ cut: Cut, in bounds: CGRect) -> Mask {
        let paths = cut.closedPaths.map { outline($0, in: bounds) }
        return Mask(bounds: bounds, paths: paths, isInverted: !paths.isEmpty && cut.invert)
    }

    private static func outline(_ points: [CutPoint], in bounds: CGRect) -> CGPath {
        func position(_ x: Double, _ y: Double) -> CGPoint {
            CGPoint(x: bounds.minX + x * bounds.width, y: bounds.minY + (1 - y) * bounds.height)
        }

        let path = CGMutablePath()
        path.move(to: position(points[0].x, points[0].y))
        for index in points.indices {
            let start = points[index]
            let end = points[(index + 1) % points.count]
            let outgoing = start.hasOut ? position(start.ox!, start.oy!) : position(start.x, start.y)
            let incoming = end.hasIn ? position(end.ix!, end.iy!) : position(end.x, end.y)
            path.addCurve(to: position(end.x, end.y), control1: outgoing, control2: incoming)
        }
        path.closeSubpath()
        return path
    }
}

/// One point of a Cut's outline. x, y are fractions of the cut's own picture (0,0 top-left).
/// ox, oy / ix, iy are the Bezier handles going out of / coming into the point (absolute, same
/// space); nil = a corner (a straight side on that end).
struct CutPoint: Codable, Equatable {
    var x: Double
    var y: Double
    var ox: Double?
    var oy: Double?
    var ix: Double?
    var iy: Double?

    init(_ x: Double, _ y: Double) { self.x = x; self.y = y }
    var hasOut: Bool { ox != nil && oy != nil }
    var hasIn: Bool { ix != nil && iy != nil }
}

/// One path of a Cut: its points and whether it is still open. Only a closed path (at least 3 points) cuts.
struct CutPath: Codable, Equatable {
    var points: [CutPoint] = []
    var open = false

    init(points: [CutPoint] = [], open: Bool = false) { self.points = points; self.open = open }

    enum CodingKeys: String, CodingKey { case points, open }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        points = try c.decodeIfPresent([CutPoint].self, forKey: .points) ?? []
        open = try c.decodeIfPresent(Bool.self, forKey: .open) ?? false
    }
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(points, forKey: .points)
        if open { try c.encode(true, forKey: .open) }
    }
}

extension Cut {
    /// A point on the outline's segment `seg` (from point seg to the next) at t in 0...1, as unit x/y.
    func segmentPoint(_ seg: Int, _ t: Double) -> (x: Double, y: Double)? {
        guard shape.count >= 2, seg >= 0, seg < shape.count - (shapeOpen ? 1 : 0) else { return nil }
        let a = shape[seg], b = shape[(seg + 1) % shape.count]
        let c1 = a.hasOut ? (a.ox!, a.oy!) : (a.x, a.y), c2 = b.hasIn ? (b.ix!, b.iy!) : (b.x, b.y)
        let u = 1 - t
        func f(_ p0: Double, _ p1: Double, _ p2: Double, _ p3: Double) -> Double {
            u * u * u * p0 + 3 * u * u * t * p1 + 3 * u * t * t * p2 + t * t * t * p3
        }
        return (f(a.x, c1.0, c2.0, b.x), f(a.y, c1.1, c2.1, b.y))
    }

    /// Adds a point on segment `seg` at t (0..1) without changing the outline's look (the curve is split
    /// there, Adobe's Add Anchor Point). Returns the new point's index.
    @discardableResult
    mutating func insertPoint(onSegment seg: Int, at t: Double) -> Int? {
        guard shape.count >= 2, seg >= 0, seg < shape.count - (shapeOpen ? 1 : 0) else { return nil }
        let t = min(0.98, max(0.02, t))
        let j = (seg + 1) % shape.count
        let a = shape[seg], b = shape[j]
        let curved = a.hasOut || b.hasIn
        func lerp(_ p: (Double, Double), _ q: (Double, Double)) -> (Double, Double) {
            (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)
        }
        let p0 = (a.x, a.y), p3 = (b.x, b.y)
        let c1 = a.hasOut ? (a.ox!, a.oy!) : p0, c2 = b.hasIn ? (b.ix!, b.iy!) : p3
        let p01 = lerp(p0, c1), p12 = lerp(c1, c2), p23 = lerp(c2, p3)
        let p012 = lerp(p01, p12), p123 = lerp(p12, p23)
        let m = lerp(p012, p123)
        var q = CutPoint(m.0, m.1)
        if curved {
            q.ix = p012.0; q.iy = p012.1; q.ox = p123.0; q.oy = p123.1
            if a.hasOut { shape[seg].ox = p01.0; shape[seg].oy = p01.1 }
            if b.hasIn { shape[j].ix = p23.0; shape[j].iy = p23.1 }
        }
        shape.insert(q, at: seg + 1)
        return seg + 1
    }
}

/// A named part of a movie: a rectangle of its frame and, optionally, a polygon / Bezier outline
/// inside it. A layer that uses a Cut shows only that part, as if it were a movie of its own.
struct Cut: Codable, Equatable, Identifiable {
    var id: String
    var name: String
    /// The rectangle, as fractions of the movie frame (0,0 top-left).
    var x = 0.0, y = 0.0, w = 1.0, h = 1.0
    /// The first path inside the rectangle (closed, at least 3 points, unless `shapeOpen`). Empty = no path.
    var shape: [CutPoint] = []
    /// The first path is still open (a line being drawn): it does not cut anything.
    var shapeOpen = false
    /// Further paths (a Cut can hold several; JSON key "paths"). A Cut shows what is inside any closed path.
    var more: [CutPath] = []
    /// Swap inside and outside of the outline.
    var invert = false

    init(id: String, name: String, x: Double = 0, y: Double = 0, w: Double = 1, h: Double = 1) {
        self.id = id; self.name = name; self.x = x; self.y = y; self.w = w; self.h = h
    }

    enum CodingKeys: String, CodingKey { case id, name, x, y, w, h, shape, invert, shapeOpen = "open", more = "paths" }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? "Slice"
        x = try c.decodeIfPresent(Double.self, forKey: .x) ?? 0
        y = try c.decodeIfPresent(Double.self, forKey: .y) ?? 0
        w = try c.decodeIfPresent(Double.self, forKey: .w) ?? 1
        h = try c.decodeIfPresent(Double.self, forKey: .h) ?? 1
        shape = try c.decodeIfPresent([CutPoint].self, forKey: .shape) ?? []
        invert = try c.decodeIfPresent(Bool.self, forKey: .invert) ?? false
        shapeOpen = try c.decodeIfPresent(Bool.self, forKey: .shapeOpen) ?? false
        more = try c.decodeIfPresent([CutPath].self, forKey: .more) ?? []
        clamp()
        normalizePaths()
    }

    /// Same JSON as before for a Cut with one closed path (the open flag and the further paths are written only when used).
    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(name, forKey: .name)
        try c.encode(x, forKey: .x); try c.encode(y, forKey: .y)
        try c.encode(w, forKey: .w); try c.encode(h, forKey: .h)
        try c.encode(shape, forKey: .shape)
        try c.encode(invert, forKey: .invert)
        if shapeOpen { try c.encode(true, forKey: .shapeOpen) }
        if !more.isEmpty { try c.encode(more, forKey: .more) }
    }

    /// How many paths there are (the first one always exists, maybe empty).
    var pathCount: Int { 1 + more.count }

    func path(_ i: Int) -> CutPath {
        if i == 0 { return CutPath(points: shape, open: shapeOpen) }
        return i - 1 < more.count ? more[i - 1] : CutPath()
    }

    mutating func setPath(_ i: Int, _ p: CutPath) {
        if i == 0 { shape = p.points; shapeOpen = p.open }
        else if i - 1 < more.count { more[i - 1] = p }
    }

    /// The closed paths (at least 3 points, not open): the ones that cut.
    var closedPaths: [[CutPoint]] {
        (0..<pathCount).map { path($0) }.filter { !$0.open && $0.points.count >= 3 }.map(\.points)
    }

    /// True when the first path (the one the editor shows) is closed.
    var isClosed: Bool { !shapeOpen && shape.count >= 3 }

    /// Drops what is no path: a closed path with fewer than 3 points, an open one with no point; moves the first
    /// further path up when the first one is empty. Returns true when something changed.
    @discardableResult
    mutating func normalizePaths() -> Bool {
        let before = (shape, shapeOpen, more)
        if !shapeOpen && shape.count < 3 { shape = []; shapeOpen = false }
        if shapeOpen && shape.isEmpty { shapeOpen = false }
        more = more.filter { $0.open ? !$0.points.isEmpty : $0.points.count >= 3 }
        if shape.isEmpty, !more.isEmpty {
            let f = more.removeFirst()
            shape = f.points; shapeOpen = f.open
        }
        return before.0 != shape || before.1 != shapeOpen || before.2 != more
    }

    /// A copy that shows path `i` as its first path and has no further ones (the editor works on one path at a time).
    func viewing(_ i: Int) -> Cut {
        var v = self
        let p = path(i)
        v.shape = p.points; v.shapeOpen = p.open; v.more = []
        return v
    }

    /// Keep the rectangle inside the frame and not smaller than 1 %.
    mutating func clamp() {
        w = min(1, max(0.01, w)); h = min(1, max(0.01, h))
        x = min(1 - w, max(0, x)); y = min(1 - h, max(0, y))
    }

    /// Shape of the cut's picture: width over height of the part, for a movie of aspect `video`.
    func aspect(video: Double) -> Double { video * w / h }

    /// Shrink the rectangle to the box around the outline (curves included), so the layer's frame,
    /// corners and mesh sit on the shape and not on the empty rectangle around it. The outline keeps
    /// its place in the movie. Not for an inverted outline (its picture is the outside).
    mutating func fitRectToShape() {
        let closed = closedPaths
        guard !closed.isEmpty, !invert else { return }
        var lox = 1.0, hix = 0.0, loy = 1.0, hiy = 0.0
        func add(_ x: Double, _ y: Double) { lox = min(lox, x); hix = max(hix, x); loy = min(loy, y); hiy = max(hiy, y) }
        for pts in closed {
            for i in pts.indices {
                let a = pts[i], b = pts[(i + 1) % pts.count]
                let c1x = a.hasOut ? a.ox! : a.x, c1y = a.hasOut ? a.oy! : a.y
                let c2x = b.hasIn ? b.ix! : b.x, c2y = b.hasIn ? b.iy! : b.y
                for k in 0...24 {
                    let t = Double(k) / 24, u = 1 - t
                    let bx = u * u * u * a.x + 3 * u * u * t * c1x + 3 * u * t * t * c2x + t * t * t * b.x
                    let by = u * u * u * a.y + 3 * u * u * t * c1y + 3 * u * t * t * c2y + t * t * t * b.y
                    add(bx, by)
                }
            }
        }
        lox = max(0, lox); loy = max(0, loy); hix = min(1, hix); hiy = min(1, hiy)
        let bw = hix - lox, bh = hiy - loy
        guard bw > 0.01, bh > 0.01 else { return }
        func mx(_ v: Double) -> Double { (v - lox) / bw }
        func my(_ v: Double) -> Double { (v - loy) / bh }
        func remap(_ pts: inout [CutPoint]) {
            for i in pts.indices {
                pts[i].x = mx(pts[i].x); pts[i].y = my(pts[i].y)
                if pts[i].hasOut { pts[i].ox = mx(pts[i].ox!); pts[i].oy = my(pts[i].oy!) }
                if pts[i].hasIn { pts[i].ix = mx(pts[i].ix!); pts[i].iy = my(pts[i].iy!) }
            }
        }
        remap(&shape)
        for k in more.indices { remap(&more[k].points) }
        x += lox * w; y += loy * h; w *= bw; h *= bh
        clamp()
    }

    /// Undoes `fitRectToShape`: the rectangle goes back to the whole movie frame and every path keeps its place in
    /// the movie (its points are re-expressed against the frame). Does nothing when the rectangle is the frame.
    mutating func resetRectToFrame() {
        guard x != 0 || y != 0 || w != 1 || h != 1 else { return }
        let ox = x, oy = y, ow = w, oh = h
        func remap(_ pts: inout [CutPoint]) {
            for i in pts.indices {
                pts[i].x = ox + pts[i].x * ow; pts[i].y = oy + pts[i].y * oh
                if pts[i].hasOut { pts[i].ox = ox + pts[i].ox! * ow; pts[i].oy = oy + pts[i].oy! * oh }
                if pts[i].hasIn { pts[i].ix = ox + pts[i].ix! * ow; pts[i].iy = oy + pts[i].iy! * oh }
            }
        }
        remap(&shape)
        for k in more.indices { remap(&more[k].points) }
        x = 0; y = 0; w = 1; h = 1
    }

    /// Changes whenever the outline changes (so the mask picture is made again).
    var shapeKey: String {
        let closed = closedPaths
        guard !closed.isEmpty else { return "" }
        var s = invert ? "i" : "n"
        for pts in closed {
            s += "|"
            for p in pts { s += String(format: ";%.4f,%.4f,%.4f,%.4f,%.4f,%.4f", p.x, p.y, p.ox ?? -9, p.oy ?? -9, p.ix ?? -9, p.iy ?? -9) }
        }
        return s
    }
}
