import Foundation
import simd

/// A mesh that follows a Cut's outline (Akira 2026-12-04). The mesh's points normally sit on a regular
/// lattice of the picture. With the switch on, the points on the edge sit on the outline (evenly spaced
/// along it, with the corners at the outline's own corners) and the points inside are spread smoothly,
/// so moving a point bends the part of the picture it holds. `nodes` is each point's place in the
/// layer's picture (u, v; v points up), in the order of DisplaySettings.mesh.
enum MeshFit {
    /// The outline as a closed polyline in (u, v), counter-clockwise.
    static func outline(_ cut: Cut) -> [SIMD2<Double>] {
        guard let sh = cut.closedPaths.first else { return [] }   // the first closed path
        var pts: [SIMD2<Double>] = []
        let steps = 16
        for i in sh.indices {
            let a = sh[i], b = sh[(i + 1) % sh.count]
            let c1x = a.hasOut ? a.ox! : a.x, c1y = a.hasOut ? a.oy! : a.y
            let c2x = b.hasIn ? b.ix! : b.x, c2y = b.hasIn ? b.iy! : b.y
            for k in 0..<steps {
                let t = Double(k) / Double(steps), u = 1 - t
                let x = u * u * u * a.x + 3 * u * u * t * c1x + 3 * u * t * t * c2x + t * t * t * b.x
                let y = u * u * u * a.y + 3 * u * u * t * c1y + 3 * u * t * t * c2y + t * t * t * b.y
                pts.append(SIMD2(x, 1 - y))
            }
        }
        var area = 0.0
        for i in pts.indices { let p = pts[i], q = pts[(i + 1) % pts.count]; area += p.x * q.y - q.x * p.y }
        return area < 0 ? Array(pts.reversed()) : pts
    }

    /// `count + 1` points spread evenly (by length) along a polyline, ends included.
    private static func resample(_ path: [SIMD2<Double>], _ count: Int) -> [SIMD2<Double>] {
        var acc: [Double] = [0]
        for i in 1..<path.count { acc.append(acc[i - 1] + simd_length(path[i] - path[i - 1])) }
        let total = acc.last ?? 0
        guard total > 1e-9 else { return Array(repeating: path[0], count: count + 1) }
        var out: [SIMD2<Double>] = []
        var seg = 1
        for k in 0...count {
            let d = total * Double(k) / Double(count)
            while seg < path.count - 1 && acc[seg] < d { seg += 1 }
            let l = acc[seg] - acc[seg - 1]
            let t = l > 1e-12 ? (d - acc[seg - 1]) / l : 0
            out.append(path[seg - 1] + (path[seg] - path[seg - 1]) * min(1, max(0, t)))
        }
        return out
    }

    /// The part of a closed polyline from vertex a to vertex b going forward (wrapping).
    private static func part(_ pts: [SIMD2<Double>], from a: Int, to b: Int) -> [SIMD2<Double>] {
        var out = [pts[a]]
        var i = a
        while i != b { i = (i + 1) % pts.count; out.append(pts[i]) }
        return out.count >= 2 ? out : [pts[a], pts[a]]
    }

    /// Each mesh point's place in the picture, or nil when the Cut has no outline to follow.
    static func nodes(for cut: Cut, cols: Int, rows: Int) -> [Double]? {
        guard !cut.closedPaths.isEmpty, !cut.invert, cols >= 2, rows >= 2 else { return nil }
        let pts = outline(cut)
        guard pts.count >= 4 else { return nil }
        var lo = pts[0], hi = pts[0]
        for p in pts { lo = simd_min(lo, p); hi = simd_max(hi, p) }
        // The outline's corners: its points nearest the four corners of its box, if they come in order.
        func nearest(_ c: SIMD2<Double>) -> Int {
            var best = 0, bd = Double.infinity
            for (i, p) in pts.enumerated() { let d = simd_length(p - c); if d < bd { bd = d; best = i } }
            return best
        }
        var idx = [nearest(SIMD2(lo.x, lo.y)), nearest(SIMD2(hi.x, lo.y)), nearest(SIMD2(hi.x, hi.y)), nearest(SIMD2(lo.x, hi.y))]
        let n = pts.count
        let d = idx.map { ($0 - idx[0] + n) % n }
        if !(d[1] > 0 && d[1] < d[2] && d[2] < d[3]) {
            idx = (0..<4).map { (idx[0] + n * $0 / 4) % n }
        }
        let bottom = resample(part(pts, from: idx[0], to: idx[1]), cols)   // left to right
        let right = resample(part(pts, from: idx[1], to: idx[2]), rows)    // bottom to top
        let top = resample(part(pts, from: idx[2], to: idx[3]), cols)      // right to left
        let left = resample(part(pts, from: idx[3], to: idx[0]), rows)     // top to bottom
        let W = cols + 1, H = rows + 1
        var g = [SIMD2<Double>](repeating: .zero, count: W * H)
        func at(_ i: Int, _ j: Int) -> Int { j * W + i }
        let bl = bottom[0], br = bottom[cols], tr = top[0], tl = top[cols]
        for j in 0..<H {
            for i in 0..<W {
                let s = Double(i) / Double(cols), t = Double(j) / Double(rows)
                let b = bottom[i], tp = top[cols - i], l = left[rows - j], r = right[j]
                let corners = bl * ((1 - s) * (1 - t)) + br * (s * (1 - t)) + tr * (s * t) + tl * ((1 - s) * t)
                g[at(i, j)] = b * (1 - t) + tp * t + l * (1 - s) + r * s - corners
            }
        }
        // The edge is the outline itself; the inside is smoothed (each point the mean of its four neighbours).
        for i in 0..<W { g[at(i, 0)] = bottom[i]; g[at(i, rows)] = top[cols - i] }
        for j in 0..<H { g[at(0, j)] = left[rows - j]; g[at(cols, j)] = right[j] }
        for _ in 0..<80 {
            for j in 1..<rows {
                for i in 1..<cols {
                    g[at(i, j)] = (g[at(i - 1, j)] + g[at(i + 1, j)] + g[at(i, j - 1)] + g[at(i, j + 1)]) / 4
                }
            }
        }
        return g.flatMap { [min(1, max(0, $0.x)), min(1, max(0, $0.y))] }
    }
}

extension MeshFit {
    /// How many inside points fall outside the outline plus how many mesh cells are folded over. 0 = the
    /// lattice follows the shape cleanly. A deep notch (a U or C shape) can't be covered by one four-sided
    /// lattice without this (Akira 2026-12-04), so the panel warns.
    static func trouble(_ cut: Cut, nodes: [Double], cols: Int, rows: Int) -> Int {
        let W = cols + 1, H = rows + 1
        guard nodes.count == W * H * 2 else { return 0 }
        let poly = outline(cut)
        guard poly.count >= 3 else { return 0 }
        func P(_ i: Int, _ j: Int) -> SIMD2<Double> { SIMD2(nodes[(j * W + i) * 2], nodes[(j * W + i) * 2 + 1]) }
        func inside(_ p: SIMD2<Double>) -> Bool {
            var c = false
            for i in poly.indices {
                let a = poly[i], b = poly[(i + 1) % poly.count]
                if (a.y > p.y) != (b.y > p.y), p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { c.toggle() }
            }
            return c
        }
        func cross(_ p: SIMD2<Double>, _ q: SIMD2<Double>, _ r: SIMD2<Double>) -> Double {
            (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
        }
        var bad = 0
        for j in 1..<rows { for i in 1..<cols where !inside(P(i, j)) { bad += 1 } }
        for j in 0..<rows {
            for i in 0..<cols {
                let a = P(i, j), b = P(i + 1, j), c = P(i + 1, j + 1), d = P(i, j + 1)
                if cross(a, b, d) <= 0 || cross(c, d, b) <= 0 { bad += 1 }
            }
        }
        return bad
    }
}

extension AppModel {
    /// The Cut with an outline that the selected layer shows (nil: the switch has nothing to follow).
    var selectedLayerShapeCut: Cut? {
        guard let i = selectedLayerIndex, let k = show.cut(of: editOutputs[i.o].layers[i.l]), !k.closedPaths.isEmpty, !k.invert else { return nil }
        return k
    }

    /// Recompute the lattice of every layer whose switch is on (its Cut's outline or the mesh size changed).
    func refreshMeshFits() {
        var s = show
        var changed = false
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices {
                    let layer = s.seats[k].outputs[o].layers[l]
                    guard layer.look.meshFitOn else { continue }
                    let cut = layer.cut
                    let nodes = cut.flatMap { MeshFit.nodes(for: $0, cols: layer.look.meshCols, rows: layer.look.meshRows) } ?? []
                    if nodes != layer.look.meshFit { s.seats[k].outputs[o].layers[l].look.meshFit = nodes; changed = true }
                }
            }
        }
        if changed { show = s }
    }

    /// The switch: the points follow the Cut's outline (their moves start again from there) or not.
    func setMeshFit(_ on: Bool) {
        guard var s = selectedLook, s.meshFitOn != on else { return }
        if on { s.startMeshFit() } else { s.releaseMeshFit() }
        updateLook(s)
    }
}

extension AppModel {
    /// Why "fit the mesh to the Slice" can't be used on the selected layer (nil = it can, or it is already on).
    var meshFitBlocker: String? {
        guard let i = selectedLayerIndex else { return L("レイヤーを選んでください", "Select a layer") }
        let layer = editOutputs[i.o].layers[i.l]
        if layer.look.meshFitOn { return nil }
        guard let k = show.cut(of: layer) else { return L("このレイヤーに Slice がありません（Properties の Slice の＋で作る）", "This layer has no Slice (make one with + in Properties)") }
        if k.closedPaths.isEmpty { return L("この Slice は四角だけで、形（多角形・ベジェ）がありません。形を描くと合わせられます", "This Slice is only a rectangle. Draw a shape (polygon / Bezier) first") }
        if k.invert { return L("内側と外側を入れ替えた Slice には合わせられません（輪郭が画面全体を囲むため）", "A Slice with inside and outside swapped can't be followed (the outline would surround the whole picture)") }
        return nil
    }

    /// The right-click menu's "Fit Mesh to the Slice" and "Release the Fit".
    func fitMeshToSlice(_ on: Bool) {
        setMeshFit(on)
        if on {
            refreshMeshFits()
            if let look = selectedLook, let cut = selectedLayerShapeCut,
               MeshFit.trouble(cut, nodes: look.meshFit, cols: look.meshCols, rows: look.meshRows) > 0 {
                notify(L("合わせました。ただしこの形は凹みが深く、点が輪郭の外に出たりメッシュが折れたりします。点を減らすか、凹みを浅くしてください", "Fitted, but this shape's notch is deep: points may land outside it or the mesh may fold. Use fewer points or a shallower notch"))
            } else { notify(L("メッシュを Slice の形に合わせました（⌘Z で戻す）", "Mesh fitted to the Slice (⌘Z to undo)")) }
        } else {
            notify(L("合わせを解除しました。合わせる前の点の位置に戻しました（⌘Z でやり直す）", "Fit released; the points are back where they were before the fit (⌘Z to redo)"))
        }
    }
}
