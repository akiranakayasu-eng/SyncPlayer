import Foundation
import UniformTypeIdentifiers

/// A movie file used by the show. All clips play on one shared timeline (same schedule);
/// each loops by its own length.
/// A folder in the Footage or the Layers list (Akira 2026-12-04). Footage and Layers folders are
/// separate: they are not linked. One level only (no folder inside a folder).
struct Folder: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var name: String
    /// Shown open (its items listed) or closed.
    var open = true
}

struct Clip: Codable, Equatable, Identifiable {
    var id: String
    var path: String
    /// The Footage folder this movie is in (nil = not in a folder).
    var folder: String?
    /// Legacy: older shows kept a movie's Cut here. Read only: opening a show moves every Cut onto the layer
    /// that showed it (Show.migrateCutsToLayers) and this is empty afterwards; it is never written.
    var cuts: [Cut] = []
    var name: String { (path as NSString).lastPathComponent }

    init(id: String, path: String, cuts: [Cut] = []) {
        self.id = id; self.path = path; self.cuts = cuts
    }

    enum CodingKeys: String, CodingKey { case id, path, cuts, folder }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        path = try c.decode(String.self, forKey: .path)
        folder = try c.decodeIfPresent(String.self, forKey: .folder)
        cuts = try c.decodeIfPresent([Cut].self, forKey: .cuts) ?? []
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(path, forKey: .path)
        // `cuts` is not written any more: a Cut belongs to its layer (Akira 2026-12-05).
        try c.encodeIfPresent(folder, forKey: .folder)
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

/// One picture on an output: which clip, and how it is placed (transform, crop, blend, warp).
/// Layers of an output are drawn in array order: the first is at the back.
struct Layer: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var clipID: String
    var visible = true
    var opacity = 1.0
    var look = DisplaySettings()
    /// Mask image (path): white shows the picture, black hides it, grey fades. It covers the
    /// whole movie frame (before cropping) and moves with the layer. nil = no mask.
    var mask: String?
    /// Swap white and black of the mask.
    var maskInvert = false
    /// The layer's own name (nil = shown by its movie's name).
    var name: String?
    /// Shows only this part of the movie (nil = the whole movie). The Cut belongs to the layer, like its position
    /// and corners: deleting the layer deletes it, a layer added from Footage starts without one (Akira 2026-12-05).
    var cut: Cut?
    /// Only while reading an older file: the id of the Cut in `Clip.cuts` this layer showed. Never written.
    var legacyCutID: String?
    var cutID: String? { cut?.id }
    /// The Layers folder (of its Screen) this layer is in (nil = not in a folder).
    var folder: String?

    init(clipID: String, look: DisplaySettings = DisplaySettings()) {
        self.clipID = clipID
        self.look = look
    }

    enum CodingKeys: String, CodingKey { case id, clipID, visible, opacity, look, mask, maskInvert, name, cut, folder }
    private enum LegacyKeys: String, CodingKey { case cutID }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        clipID = try c.decode(String.self, forKey: .clipID)
        cut = try c.decodeIfPresent(Cut.self, forKey: .cut)
        legacyCutID = try decoder.container(keyedBy: LegacyKeys.self).decodeIfPresent(String.self, forKey: .cutID)
        visible = try c.decodeIfPresent(Bool.self, forKey: .visible) ?? true
        opacity = try c.decodeIfPresent(Double.self, forKey: .opacity) ?? 1
        look = try c.decodeIfPresent(DisplaySettings.self, forKey: .look) ?? DisplaySettings()
        mask = try c.decodeIfPresent(String.self, forKey: .mask)
        maskInvert = try c.decodeIfPresent(Bool.self, forKey: .maskInvert) ?? false
        name = try c.decodeIfPresent(String.self, forKey: .name)
        folder = try c.decodeIfPresent(String.self, forKey: .folder)
    }
}

/// Edge blend of a Screen: its edges fade to black where two projectors overlap (fraction of the
/// Screen's width / height) and the gamma of that fade. It belongs to the Screen, not to a layer
/// (Akira 2026-11-26), and applies to every layer drawn on it.
struct EdgeBlend: Codable, Equatable {
    var l = 0.0, r = 0.0, t = 0.0, b = 0.0
    var gamma = 2.2

    init(l: Double = 0, r: Double = 0, t: Double = 0, b: Double = 0, gamma: Double = 2.2) {
        self.l = l; self.r = r; self.t = t; self.b = b; self.gamma = gamma
    }
    /// A missing value reads as its default (a file edited by hand still opens; check 63 L3).
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        l = try c.decodeIfPresent(Double.self, forKey: .l) ?? 0
        r = try c.decodeIfPresent(Double.self, forKey: .r) ?? 0
        t = try c.decodeIfPresent(Double.self, forKey: .t) ?? 0
        b = try c.decodeIfPresent(Double.self, forKey: .b) ?? 0
        gamma = try c.decodeIfPresent(Double.self, forKey: .gamma) ?? 2.2
    }
}

/// One output window (a Screen): the display or projector it goes to and the layers drawn on it.
struct OutputConfig: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var name: String
    var screen = 0
    var fullscreen = false
    var layers: [Layer] = []
    /// The Layers folders of this Screen (a layer's `folder` is one of these ids). Separate from the
    /// Footage folders. The layers of a folder always sit together in the stack.
    var layerFolders: [Folder] = []
    var blend = EdgeBlend()

    init(name: String, screen: Int = 0, fullscreen: Bool = false, layers: [Layer] = []) {
        self.name = name
        self.screen = screen
        self.fullscreen = fullscreen
        self.layers = layers
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? "Screen"
        // The default names of 0.3.4 and before ("出力 2", "Output 2", "出力", "練習の出力") read as
        // Screen (Akira 2026-11-26: one word, Screen). Only files of those versions (no "blend" key
        // on the Screen yet), so a name typed in this version stays as typed.
        if !c.contains(.blend) {
            for old in ["出力 ", "Output "] where name.hasPrefix(old) && Int(name.dropFirst(old.count)) != nil {
                name = "Screen " + name.dropFirst(old.count)
            }
            if name == "出力" || name == "Output" { name = "Screen" }
            if name == "練習の出力" { name = "練習の Screen" }
        }
        screen = try c.decodeIfPresent(Int.self, forKey: .screen) ?? 0
        fullscreen = try c.decodeIfPresent(Bool.self, forKey: .fullscreen) ?? false
        layers = try c.decodeIfPresent([Layer].self, forKey: .layers) ?? []
        layerFolders = try c.decodeIfPresent([Folder].self, forKey: .layerFolders) ?? []
        let fids = Set(layerFolders.map(\.id))
        for i in layers.indices { if let f = layers[i].folder, !fids.contains(f) { layers[i].folder = nil } }
        regroupLayers()
        if let b = try c.decodeIfPresent(EdgeBlend.self, forKey: .blend) {
            blend = b
        } else {
            // 0.3.4 and before kept the edge blend on each layer: the Screen takes the widest of each side.
            let looks = layers.map(\.look)
            blend.l = looks.map(\.blendL).max() ?? 0
            blend.r = looks.map(\.blendR).max() ?? 0
            blend.t = looks.map(\.blendT).max() ?? 0
            blend.b = looks.map(\.blendB).max() ?? 0
            if let g = looks.first(where: { $0.blendL + $0.blendR + $0.blendT + $0.blendB > 0 })?.blendGamma { blend.gamma = g }
        }
        blend.gamma = min(4, max(0.5, blend.gamma))
    }
}

extension OutputConfig {
    /// Keeps the layers of each folder together in the stack: a folder's layers sit where its
    /// frontmost one is, in their own order; the others do not move.
    mutating func regroupLayers() {
        guard !layerFolders.isEmpty, layers.contains(where: { $0.folder != nil }) else { return }
        var out: [Layer] = []
        var done = Set<String>()
        for l in layers.reversed() {   // front first
            guard let f = l.folder else { out.append(l); continue }
            if done.insert(f).inserted { out += layers.reversed().filter { $0.folder == f } }
        }
        let regrouped = Array(out.reversed())
        if regrouped.map(\.id) != layers.map(\.id) { layers = regrouped }
    }
}

/// One place in the exhibition: a Mac and the projectors / displays it drives. Each seat has its
/// own outputs (and their layers) and its own sound. Every Mac opens the same show file and
/// remembers which seat it is.
struct Seat: Codable, Equatable, Identifiable {
    var id = UUID().uuidString
    var name: String
    var outputs: [OutputConfig] = []
    /// The clip whose sound this seat plays (nil = the first clip it uses).
    var audioClip: String?
    /// This seat plays sound (nil = not set: only a Mac started as master).
    var audioOn: Bool?
    /// Sound volume of this seat, 0...1 (nil = 1, full). Added 0.4.0; older versions ignore it.
    var audioVolume: Double?
    /// Where this seat's sound goes: the unique ID of an audio output device on the machine (nil =
    /// the system's default output). Names are per machine; a machine without that device uses its default.
    var audioDevice: String?

    init(name: String, outputs: [OutputConfig] = [], audioClip: String? = nil, audioOn: Bool? = nil,
         audioVolume: Double? = nil, audioDevice: String? = nil) {
        self.name = name
        self.outputs = outputs
        self.audioClip = audioClip
        self.audioOn = audioOn
        self.audioVolume = audioVolume
        self.audioDevice = audioDevice
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        name = try c.decodeIfPresent(String.self, forKey: .name) ?? "A"
        outputs = try c.decodeIfPresent([OutputConfig].self, forKey: .outputs) ?? []
        audioClip = try c.decodeIfPresent(String.self, forKey: .audioClip)
        audioOn = try c.decodeIfPresent(Bool.self, forKey: .audioOn)
        audioVolume = (try c.decodeIfPresent(Double.self, forKey: .audioVolume)).map { min(1, max(0, $0)) }
        audioDevice = try c.decodeIfPresent(String.self, forKey: .audioDevice)
    }
}

/// The whole exhibition: the clips (shared by all seats), the seats with their outputs and layers,
/// and the loop. Saved as one .syncshow file (JSON) that every Mac opens.
/// outputs / audioClip / audioOn are those of the seat this Mac is (seatID, kept per Mac, not in the file).
struct Show: Codable, Equatable {
    /// 3 since 0.3.5: position / scale / rotation move the whole layer (before: the picture inside it).
    var version = 3
    /// Layers of this Mac's seat that moved, scaled or turned their picture in a file of version 2 or
    /// older: they look different since 0.3.5 (check 63 M2). 0 for a file of this version.
    var oldTransforms: Int {
        guard version < 3 else { return 0 }
        let d = DisplaySettings()
        return outputs.flatMap(\.layers).filter {
            $0.look.posX != d.posX || $0.look.posY != d.posY || $0.look.scale != d.scale || $0.look.rotation != d.rotation
        }.count
    }
    /// Identifies the exhibition, so each Mac can remember its seat in it (also after copying the file).
    var id = UUID().uuidString
    var clips: [Clip] = []
    /// Footage folders (a clip's `folder` is one of these ids).
    var footageFolders: [Folder] = []
    var seats: [Seat] = [Seat(name: "A")]
    /// The seat this Mac is (not saved in the file).
    var seatID = ""
    /// Loop all clips on all Macs together (a shorter clip holds its last frame). Used on the master.
    var loopTogether = true
    /// Loop length in seconds when looping together; 0 = the longest clip on any Mac.
    var loopLength = 0.0
    /// The clip the loop length follows (nil = the typed length, or the longest clip when 0).
    /// loopLength holds that clip's length too, so older versions and followers loop the same.
    var loopClip: String? = nil

    var seatIndex: Int {
        seats.firstIndex(where: { $0.id == seatID }) ?? 0
    }
    var seat: Seat { seats.isEmpty ? Seat(name: "A") : seats[seatIndex] }

    /// This Mac's outputs (those of its seat).
    var outputs: [OutputConfig] {
        get { seat.outputs }
        set { ensureSeat(); seats[seatIndex].outputs = newValue }
    }
    /// The clip whose sound is played on this Mac (nil = the first clip its seat uses).
    var audioClip: String? {
        get { seat.audioClip }
        set { ensureSeat(); seats[seatIndex].audioClip = newValue }
    }
    /// This Mac plays sound (nil = not set: only a Mac started with --master).
    var audioOn: Bool? {
        get { seat.audioOn }
        set { ensureSeat(); seats[seatIndex].audioOn = newValue }
    }
    /// This Mac's sound volume (0...1, nil = full).
    var audioVolume: Double? {
        get { seat.audioVolume }
        set { ensureSeat(); seats[seatIndex].audioVolume = newValue }
    }
    /// This Mac's sound output device (unique ID; nil = the system's default).
    var audioDevice: String? {
        get { seat.audioDevice }
        set { ensureSeat(); seats[seatIndex].audioDevice = newValue }
    }
    private mutating func ensureSeat() { if seats.isEmpty { seats = [Seat(name: "A")]; seatID = seats[0].id } }

    /// The sound clip actually played for a seat: its chosen clip while a layer of the seat uses it, else the first
    /// clip on its layers, else none (sound comes only from what is on a layer, Akira 2026-12-05).
    static func soundClip(of seat: Seat) -> String? {
        let ids = layerClipIDs(of: seat)
        if let a = seat.audioClip, ids.contains(a) { return a }
        return ids.first
    }
    /// Clips on a seat's layers, in order, without repeats.
    static func layerClipIDs(of seat: Seat) -> [String] {
        var out: [String] = []
        for id in seat.outputs.flatMap({ $0.layers.map(\.clipID) }) where !out.contains(id) { out.append(id) }
        return out
    }

    /// The clips this Mac plays: those on its seat's layers and its sound clip (the first clip when
    /// the seat uses none yet, so there is still a length and a clock to follow).
    var seatClips: [Clip] {
        var used = Set(outputs.flatMap { $0.layers.map(\.clipID) })
        if let a = audioClip { used.insert(a) }
        let c = clips.filter { used.contains($0.id) }
        return c.isEmpty ? Array(clips.prefix(1)) : c
    }

    init(clips: [Clip] = [], outputs: [OutputConfig] = [], audioClip: String? = nil) {
        self.clips = clips
        self.seats = [Seat(name: "A", outputs: outputs, audioClip: audioClip)]
        self.seatID = seats[0].id
    }

    enum CodingKeys: String, CodingKey {
        case version, id, clips, footageFolders, seats, loopTogether, loopLength, loopClip
        case outputs, audioClip, audioOn   // this seat's, also written so older versions can open the file
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decodeIfPresent(Int.self, forKey: .version) ?? 1
        id = try c.decodeIfPresent(String.self, forKey: .id) ?? UUID().uuidString
        clips = try c.decode([Clip].self, forKey: .clips)          // required: tells a show from an old preset
        footageFolders = try c.decodeIfPresent([Folder].self, forKey: .footageFolders) ?? []
        // A clip in a folder that is gone (hand-edited file) is not in a folder.
        let fids = Set(footageFolders.map(\.id))
        for i in clips.indices { if let f = clips[i].folder, !fids.contains(f) { clips[i].folder = nil } }
        if let ss = try c.decodeIfPresent([Seat].self, forKey: .seats), !ss.isEmpty {
            seats = ss
        } else {
            // A show from before seats: one seat with its outputs and sound.
            let outs = try c.decode([OutputConfig].self, forKey: .outputs)
            seats = [Seat(name: "A", outputs: outs,
                          audioClip: try c.decodeIfPresent(String.self, forKey: .audioClip),
                          audioOn: try c.decodeIfPresent(Bool.self, forKey: .audioOn))]
        }
        // Two seats with the same id (hand-edited file) would be one seat: give the later one a new id.
        var seen = Set<String>()
        for i in seats.indices { if !seen.insert(seats[i].id).inserted { seats[i].id = UUID().uuidString } }
        // The same for Screens and layers (a hand-edited file or an old duplicate): selection and drag go by id.
        var seenOutputs = Set<String>(), seenLayers = Set<String>()
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                if !seenOutputs.insert(seats[k].outputs[o].id).inserted { seats[k].outputs[o].id = UUID().uuidString }
                for l in seats[k].outputs[o].layers.indices
                where !seenLayers.insert(seats[k].outputs[o].layers[l].id).inserted {
                    seats[k].outputs[o].layers[l].id = UUID().uuidString
                }
            }
        }
        seatID = seats[0].id
        loopTogether = try c.decodeIfPresent(Bool.self, forKey: .loopTogether) ?? true
        loopLength = max(0, try c.decodeIfPresent(Double.self, forKey: .loopLength) ?? 0)
        if loopLength > 0 && loopLength < Show.minLoop { loopLength = Show.minLoop }
        loopClip = try c.decodeIfPresent(String.self, forKey: .loopClip)
        if let l = loopClip, !clips.contains(where: { $0.id == l }) { loopClip = nil }
        migrateCutsToLayers()
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(3, forKey: .version)
        try c.encode(id, forKey: .id)
        try c.encode(clips, forKey: .clips)
        if !footageFolders.isEmpty { try c.encode(footageFolders, forKey: .footageFolders) }
        try c.encode(seats, forKey: .seats)
        try c.encode(loopTogether, forKey: .loopTogether)
        try c.encode(loopLength, forKey: .loopLength)
        try c.encodeIfPresent(loopClip, forKey: .loopClip)
        try c.encode(outputs, forKey: .outputs)
        try c.encodeIfPresent(audioClip, forKey: .audioClip)
        try c.encodeIfPresent(audioOn, forKey: .audioOn)
    }

    /// The same exhibition as saved in the file (this Mac's seat choice left out), for comparing.
    var fileContent: Show { var s = self; s.seatID = ""; return s }

    /// A name for a new seat: the next free letter (A, B, C …), then numbers.
    func newSeatName() -> String {
        let names = Set(seats.map(\.name))
        for u in 65...90 {
            let n = String(Character(UnicodeScalar(UInt8(u))))
            if !names.contains(n) { return n }
        }
        var k = seats.count + 1
        while names.contains("\(k)") { k += 1 }
        return "\(k)"
    }

    func clip(_ id: String) -> Clip? { clips.first { $0.id == id } }

    /// The Cut a layer shows (nil = the whole movie, or the Cut is gone).
    func cut(of l: Layer) -> Cut? {
        l.cut
    }

    /// Show another movie on a layer. Only the source changes: position, scale, corners, mesh, opacity and the
    /// layer's own Cut all stay (Akira 2026-12-05: the Cut is a property of the layer). Returns false when the
    /// layer or the movie is not there.
    @discardableResult
    mutating func replaceLayerClip(_ layerID: String, with clipID: String) -> Bool {
        guard clips.contains(where: { $0.id == clipID }) else { return false }
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                guard let l = seats[k].outputs[o].layers.firstIndex(where: { $0.id == layerID }) else { continue }
                seats[k].outputs[o].layers[l].clipID = clipID
                return true
            }
        }
        return false
    }

    /// Where a layer is (seat, screen, layer index), whichever seat it is in.
    func layerPosition(_ layerID: String) -> (k: Int, o: Int, l: Int)? {
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                if let l = seats[k].outputs[o].layers.firstIndex(where: { $0.id == layerID }) { return (k, o, l) }
            }
        }
        return nil
    }

    /// Where the layer that owns the Cut with this id is.
    func layerPosition(cutID: String) -> (k: Int, o: Int, l: Int)? {
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                if let l = seats[k].outputs[o].layers.firstIndex(where: { $0.cut?.id == cutID }) { return (k, o, l) }
            }
        }
        return nil
    }

    /// An id no layer's Cut has (every Cut has its own, so the editor can find its layer by it).
    func newCutID() -> String {
        let taken = Set(seats.flatMap(\.outputs).flatMap(\.layers).compactMap { $0.cut?.id })
        var n = 1
        while taken.contains("k\(n)") { n += 1 }
        return "k\(n)"
    }

    /// Opening an older show: a Cut used to belong to its movie (`Clip.cuts`, a layer pointing at it by id). Now it
    /// belongs to the layer: every layer that showed a Cut gets its own copy (a movie's layers become independent),
    /// the movies' lists are emptied, and nothing looks different. Layers that showed the whole movie stay so.
    mutating func migrateCutsToLayers() {
        var used = Set(seats.flatMap(\.outputs).flatMap(\.layers).compactMap { $0.cut?.id })
        var seenInline = Set<String>()
        var n = 1
        func fresh() -> String { while used.contains("k\(n)") { n += 1 }; used.insert("k\(n)"); return "k\(n)" }
        for k in seats.indices {
            for o in seats[k].outputs.indices {
                for l in seats[k].outputs[o].layers.indices {
                    let layer = seats[k].outputs[o].layers[l]
                    defer { seats[k].outputs[o].layers[l].legacyCutID = nil }
                    if var cut = layer.cut {
                        if !seenInline.insert(cut.id).inserted {
                            cut.id = fresh()
                            seats[k].outputs[o].layers[l].cut = cut
                        }
                        continue
                    }
                    guard let key = layer.legacyCutID,
                          var cut = clip(layer.clipID)?.cuts.first(where: { $0.id == key }) else { continue }
                    cut.id = fresh()
                    seats[k].outputs[o].layers[l].cut = cut
                }
            }
        }
        for i in clips.indices { clips[i].cuts = [] }
    }

    /// The Footage entry for a file: one entry per file (Akira 2026-12-05). The entry is reused;
    /// a new one is made only when the file is not there yet (a Cut belongs to its layer, never to the entry).
    mutating func clipReusing(path: String) -> String {
        if let c = clips.first(where: { $0.path == path }) { return c.id }
        let c = Clip(id: newClipID(), path: path)
        clips.append(c)
        return c.id
    }

    /// Opening a show that has the same file twice in Footage: entries with the same path become one (layers,
    /// the audio and the loop clip follow). A Cut belongs to its layer, so nothing is lost.
    /// Returns true when something was merged.
    @discardableResult
    mutating func mergeDuplicateClips() -> Bool {
        var keep: [String: String] = [:]   // path -> id kept
        var remap: [String: String] = [:]
        var firstIDs = Set<String>()
        var keptClips: [Clip] = []
        for c in clips {
            // References to a repeated id resolve to its first entry, as in clip(_:).
            let firstID = firstIDs.insert(c.id).inserted
            if let keptID = keep[c.path] {
                if firstID && c.id != keptID { remap[c.id] = keptID }
            } else {
                keep[c.path] = c.id
                keptClips.append(c)
            }
        }
        guard keptClips.count < clips.count else { return false }
        clips = keptClips
        for k in seats.indices {
            if let a = seats[k].audioClip, let n = remap[a] { seats[k].audioClip = n }
            for o in seats[k].outputs.indices {
                for l in seats[k].outputs[o].layers.indices {
                    if let n = remap[seats[k].outputs[o].layers[l].clipID] { seats[k].outputs[o].layers[l].clipID = n }
                }
            }
        }
        if let l = loopClip, let n = remap[l] { loopClip = n }
        return true
    }

    /// Movie names, as the master announces them (followers warn when theirs differ).
    /// Kept under ~400 bytes so the announcement fits one packet; long lists become a count,
    /// the start of the names and a short hash (the same on every Mac with the same clips).
    var fileLabel: String {
        // In name order, so sorting Footage on one Mac doesn't look like another show (check 67 M2).
        let full = clips.map(\.name).sorted().joined(separator: " + ").precomposedStringWithCanonicalMapping
        guard full.utf8.count > 400 else { return full }
        var h: UInt32 = 2_166_136_261
        for b in full.utf8 { h = (h ^ UInt32(b)) &* 16_777_619 }
        return "\(clips.count) 本（\(String(full.prefix(60)))… #\(String(h, radix: 16))）"
    }

    /// Shortest fixed loop length (s); shorter ones would keep restarting.
    static let minLoop = Master.minLoop

    func newClipID() -> String {
        var n = clips.count + 1
        while clips.contains(where: { $0.id == "c\(n)" }) { n += 1 }
        return "c\(n)"
    }

    /// Place the given layers of an output in a grid (front layer top-left), each filling its cell.
    static func gridCorners(count n: Int) -> [[Double]] {
        guard n > 0 else { return [] }
        let cols = Int(ceil(sqrt(Double(n))))
        let rows = Int(ceil(Double(n) / Double(cols)))
        return (0..<n).map { k in
            let c = k % cols, r = k / cols
            let x0 = Double(c) / Double(cols), x1 = Double(c + 1) / Double(cols)
            let yT = 1 - Double(r) / Double(rows), yB = 1 - Double(r + 1) / Double(rows)
            return [x0, yB, x1, yB, x1, yT, x0, yT]
        }
    }

    /// A new show: these movies, one output, one layer per movie (in a grid when more than one).
    static func make(paths: [String], look: DisplaySettings = DisplaySettings()) -> Show {
        var show = Show()
        for p in paths { show.clips.append(Clip(id: show.newClipID(), path: p)) }
        var out = OutputConfig(name: "Screen 1", screen: look.screen, fullscreen: look.fullscreen)
        out.layers = show.clips.map { Layer(clipID: $0.id, look: look) }
        out.blend = EdgeBlend(l: look.blendL, r: look.blendR, t: look.blendT, b: look.blendB, gamma: look.blendGamma)
        show.outputs = [out]
        if out.layers.count > 1 { show.arrangeGrid(output: 0) }
        return show
    }

    mutating func arrangeGrid(output o: Int) {
        guard outputs.indices.contains(o) else { return }
        let n = outputs[o].layers.count
        let cells = Show.gridCorners(count: n)
        // The list shows the front layer (last in the array) first; give it the first cell.
        for (k, li) in outputs[o].layers.indices.reversed().enumerated() {
            outputs[o].layers[li].look.corners = cells[k]
            outputs[o].layers[li].look.resetMesh()
        }
    }
}

/// Files in ~/Library/Application Support/SyncPlayer/:
///   current.syncshow — the show in use, saved on every change
/// (presets/ from v0.3 and older is no longer used and is left as it is.)
enum ShowStore {
    /// Where the app keeps its own files: the folder chosen in File ▸ Storage Location, else the standard one.
    static var base: URL {
        resolveBase(custom: UserDefaults.standard.string(forKey: dataFolderKey), standard: standardBase)
    }
    static var standardBase: URL {
        let u = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("SyncPlayer", isDirectory: true)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }

    // MARK: the chosen storage folder (kept per Mac)

    static let dataFolderKey = "dataFolder"
    /// What the app writes in its folder (and takes along when the folder changes).
    static let dataItems = ["current.syncshow", "current.prev.syncshow", "backups", "received", "practice", "footage"]
    static var customBase: String? {
        UserDefaults.standard.string(forKey: dataFolderKey).flatMap { $0.isEmpty ? nil : $0 }
    }

    /// The chosen folder while it is there; a missing one (a disk not plugged in) is not made again.
    static func resolveBase(custom: String?, standard: URL) -> URL {
        var isDir: ObjCBool = false
        guard let c = custom, !c.isEmpty, FileManager.default.fileExists(atPath: c, isDirectory: &isDir), isDir.boolValue
        else { return standard }
        return URL(fileURLWithPath: c, isDirectory: true)
    }

    /// One folder is inside the other (copying between them would copy into itself).
    static func nested(_ a: URL, _ b: URL) -> Bool {
        let x = a.resolvingSymlinksInPath().standardizedFileURL.path + "/"
        let y = b.resolvingSymlinksInPath().standardizedFileURL.path + "/"
        return x != y && (x.hasPrefix(y) || y.hasPrefix(x))
    }

    /// Copy the app's files to a new storage folder. Nothing is deleted at the old place and no file
    /// at the new place is overwritten; a current.syncshow already there is kept beside as
    /// current.before-switch.syncshow (the show in use is saved over it next).
    static func copyData(from: URL, to: URL) throws {
        let fm = FileManager.default
        try fm.createDirectory(at: to, withIntermediateDirectories: true)
        let there = to.appendingPathComponent("current.syncshow")
        if fm.fileExists(atPath: there.path) {
            let aside = to.appendingPathComponent("current.before-switch.syncshow")
            if fm.fileExists(atPath: aside.path) { try fm.removeItem(at: aside) }
            try fm.moveItem(at: there, to: aside)
        }
        func merge(_ src: URL, _ dst: URL) throws {
            var isDir: ObjCBool = false
            guard fm.fileExists(atPath: src.path, isDirectory: &isDir) else { return }
            if isDir.boolValue {
                try fm.createDirectory(at: dst, withIntermediateDirectories: true)
                for n in try fm.contentsOfDirectory(atPath: src.path) {
                    try merge(src.appendingPathComponent(n), dst.appendingPathComponent(n))
                }
            } else if !fm.fileExists(atPath: dst.path) {
                try fm.copyItem(at: src, to: dst)
            }
        }
        for n in dataItems { try merge(from.appendingPathComponent(n), to.appendingPathComponent(n)) }
    }
    static var currentURL: URL { base.appendingPathComponent("current.syncshow") }
    static let fileType = UTType("com.nakayasu.syncshow") ?? UTType(filenameExtension: "syncshow", conformingTo: .json) ?? .json

    static func encode(_ show: Show) -> Data? {
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try? enc.encode(show)
    }

    static func write(_ show: Show, to url: URL) -> Bool {
        guard let d = encode(show) else { return false }
        return (try? d.write(to: url, options: .atomic)) != nil
    }

    /// Reads a show. Paths may be relative to the show file (a collected folder). A movie or mask
    /// that is not at its saved path is looked for next to the show file and in its movies/ and
    /// masks/ folders (so a folder with the show and its files can be copied to another Mac).
    static func read(_ url: URL) -> Show? {
        guard let d = try? Data(contentsOf: url), var s = try? JSONDecoder().decode(Show.self, from: d) else { return nil }
        s.mergeDuplicateClips()
        let folder = url.deletingLastPathComponent()
        let fm = FileManager.default
        func find(_ p: String, _ sub: String) -> String {
            if p.hasPrefix("/") && fm.fileExists(atPath: p) { return p }
            if !p.hasPrefix("/") {
                let rel = folder.appendingPathComponent(p).standardizedFileURL.path
                if fm.fileExists(atPath: rel) { return rel }
            }
            let name = (p as NSString).lastPathComponent
            for cand in [folder.appendingPathComponent(name), folder.appendingPathComponent(sub).appendingPathComponent(name)]
            where fm.fileExists(atPath: cand.path) { return cand.path }
            // Not found: keep it (absolute when it was relative, so it reads the same later).
            return p.hasPrefix("/") ? p : folder.appendingPathComponent(p).standardizedFileURL.path
        }
        for i in s.clips.indices { s.clips[i].path = find(s.clips[i].path, "movies") }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    if let m = s.seats[k].outputs[o].layers[l].mask { s.seats[k].outputs[o].layers[l].mask = find(m, "masks") }
                }
            }
        }
        return s
    }

    /// The show in use last time; on the first v0.3 start, made from v0.2's movie and settings.
    static func loadCurrent() -> Show? {
        if let s = read(currentURL) { return s }
        guard let movie = UserDefaults.standard.string(forKey: "lastMovie"),
              FileManager.default.fileExists(atPath: movie) else { return nil }
        var look = DisplaySettings()
        if let d = try? Data(contentsOf: base.appendingPathComponent("last.json")),
           let s = try? JSONDecoder().decode(DisplaySettings.self, from: d) { look = s }
        return Show.make(paths: [movie], look: look)
    }

    // MARK: this Mac's seat (kept per Mac, by the exhibition's id)

    static func rememberedSeat(_ show: Show) -> String? {
        (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String])?[show.id]
    }

    static func rememberSeat(_ seatID: String, for show: Show) {
        var d = (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String]) ?? [:]
        d[show.id] = seatID
        UserDefaults.standard.set(d, forKey: "seats")
    }
}

/// "Collect Files" (like After Effects): the show and every movie and mask it uses, copied into one
/// folder (or zip) with paths relative to the show, so the folder can be carried to any Mac.
enum Collect {
    struct Item: Identifiable, Equatable {
        var id: String { kind + ":" + path }
        var kind: String          // "movie" or "mask"
        var path: String
        var seats: [String]       // seat names that use it ("" for a clip no seat uses)
        var size: Int64?          // nil = not found
        var name: String { (path as NSString).lastPathComponent }
    }

    /// The show to write: every seat, or only the given seat (and only the clips it uses).
    static func scoped(_ show: Show, seat: String?) -> Show {
        guard let sid = seat, let st = show.seats.first(where: { $0.id == sid }) else { return show }
        var s = show
        s.seats = [st]; s.seatID = st.id
        let used = Set(st.outputs.flatMap { $0.layers.map(\.clipID) } + [st.audioClip].compactMap { $0 })
        s.clips = show.clips.filter { used.contains($0.id) }
        return s
    }

    /// Every file the show uses, with the seats that use it and its size.
    static func items(_ show: Show) -> [Item] {
        let fm = FileManager.default
        func size(_ p: String) -> Int64? {
            guard fm.fileExists(atPath: p) else { return nil }
            return (try? fm.attributesOfItem(atPath: p)[.size] as? NSNumber)?.int64Value ?? 0
        }
        var out: [Item] = []
        for c in show.clips {
            let names = show.seats.filter { st in
                st.audioClip == c.id || st.outputs.contains { $0.layers.contains { $0.clipID == c.id } }
            }.map(\.name)
            out.append(Item(kind: "movie", path: c.path, seats: names, size: size(c.path)))
        }
        var masks: [String: [String]] = [:]
        var order: [String] = []
        for st in show.seats {
            for o in st.outputs { for l in o.layers { if let m = l.mask {
                if masks[m] == nil { order.append(m); masks[m] = [] }
                if !masks[m]!.contains(st.name) { masks[m]!.append(st.name) }
            } } }
        }
        for m in order { out.append(Item(kind: "mask", path: m, seats: masks[m]!, size: size(m))) }
        return out
    }

    struct Result { var folder: URL; var copied: Int; var missing: [String] }

    /// Copies into dest (a new folder named after it): <name>.syncshow, movies/, masks/, report.txt.
    /// zip: makes dest.zip instead and leaves no folder. Runs the copying on the caller's thread.
    static func run(_ show: Show, to dest: URL, zip: Bool) throws -> Result {
        let fm = FileManager.default
        let showName = dest.deletingPathExtension().lastPathComponent
        let work: URL
        if zip {
            work = fm.temporaryDirectory.appendingPathComponent("SyncPlayer-collect-\(UUID().uuidString)")
                .appendingPathComponent(showName, isDirectory: true)
        } else {
            work = dest
            if fm.fileExists(atPath: work.path) {
                throw NSError(domain: "Collect", code: 1, userInfo: [NSLocalizedDescriptionKey:
                    L("「\(work.lastPathComponent)」はもうあります。別の名前にしてください", "“\(work.lastPathComponent)” already exists. Please choose another name")])
            }
        }
        try fm.createDirectory(at: work.appendingPathComponent("movies"), withIntermediateDirectories: true)
        // A failure part way (disk full …) leaves nothing behind, so the same name can be used again.
        var finished = false
        defer { if !finished { try? fm.removeItem(at: zip ? work.deletingLastPathComponent() : work) } }
        var s = show
        var copied = 0
        var missing: [String] = []
        var taken: Set<String> = []
        var done: [String: String] = [:]   // source path -> relative path in the folder
        func place(_ src: String, _ sub: String) throws -> String? {
            if let r = done[src] { return r }
            guard fm.fileExists(atPath: src) else { missing.append(src); return nil }
            let n = (src as NSString).lastPathComponent
            let base = (n as NSString).deletingPathExtension, ext = (n as NSString).pathExtension
            var name = n, k = 2
            while taken.contains(sub + "/" + name.lowercased()) {
                name = ext.isEmpty ? "\(base)-\(k)" : "\(base)-\(k).\(ext)"; k += 1
            }
            taken.insert(sub + "/" + name.lowercased())
            let dir = work.appendingPathComponent(sub, isDirectory: true)
            try fm.createDirectory(at: dir, withIntermediateDirectories: true)
            try fm.copyItem(at: URL(fileURLWithPath: src), to: dir.appendingPathComponent(name))
            copied += 1
            let rel = sub + "/" + name
            done[src] = rel
            return rel
        }
        for i in s.clips.indices { if let r = try place(s.clips[i].path, "movies") { s.clips[i].path = r } }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    if let m = s.seats[k].outputs[o].layers[l].mask, let r = try place(m, "masks") {
                        s.seats[k].outputs[o].layers[l].mask = r
                    }
                }
            }
        }
        guard ShowStore.write(s, to: work.appendingPathComponent(showName + ".syncshow")) else {
            throw NSError(domain: "Collect", code: 2, userInfo: [NSLocalizedDescriptionKey: L("ショーを書けませんでした", "Couldn't write the show")])
        }
        var report = "SyncPlayer \(AppModel.version)  \(Date())\n"
        report += "\(showName).syncshow  seats: \(s.seats.map(\.name).joined(separator: ", "))\n\n"
        report += "copied (\(copied)):\n" + done.values.sorted().map { "  " + $0 }.joined(separator: "\n") + "\n"
        if !missing.isEmpty { report += "\nnot found (\(missing.count)):\n" + missing.map { "  " + $0 }.joined(separator: "\n") + "\n" }
        try report.write(to: work.appendingPathComponent("report.txt"), atomically: true, encoding: .utf8)
        if zip {
            let z = dest.pathExtension.lowercased() == "zip" ? dest : dest.appendingPathExtension("zip")
            try? fm.removeItem(at: z)
            let p = Process()
            p.executableURL = URL(fileURLWithPath: "/usr/bin/ditto")
            p.arguments = ["-c", "-k", "--sequesterRsrc", "--keepParent", work.path, z.path]
            try p.run(); p.waitUntilExit()
            try? fm.removeItem(at: work.deletingLastPathComponent())
            guard p.terminationStatus == 0 else {
                throw NSError(domain: "Collect", code: 3, userInfo: [NSLocalizedDescriptionKey: L("zip を作れませんでした", "Couldn't make the zip")])
            }
            finished = true
            return Result(folder: z, copied: copied, missing: missing)
        }
        finished = true
        return Result(folder: work, copied: copied, missing: missing)
    }
}
