import AVFoundation
import SwiftUI

// Cuts: named parts of one movie ("virtual footage"). A Cut is a rectangle of the movie frame and,
// inside it, an outline made of corners and Bezier curves. A layer can show a Cut instead of the
// whole movie; the movie is still decoded once. Added 2026-12-03 (Akira's request).

extension AppModel {
    /// A new Cut on a movie (a quarter of the frame); it becomes the selected one.
    @discardableResult
    func addCut(clipID: String) -> String? {
        guard let ci = show.clips.firstIndex(where: { $0.id == clipID }) else { return nil }
        let taken = Set(show.clips.flatMap { $0.cuts.map(\.id) })
        var n = 1
        while taken.contains("k\(n)") { n += 1 }
        // Each new Cut takes the next quarter of the frame (top left, top right, bottom left, bottom
        // right, then again), so two Cuts never start out as the same picture.
        let k = show.clips[ci].cuts.count % 4
        let cut = Cut(id: "k\(n)", name: "Cut \(show.clips[ci].cuts.count + 1)",
                      x: k % 2 == 0 ? 0 : 0.5, y: k < 2 ? 0 : 0.5, w: 0.5, h: 0.5)
        show.clips[ci].cuts.append(cut)
        selectedCut = cut.id
        return cut.id
    }

    func updateCut(clipID: String, cutID: String, _ change: (inout Cut) -> Void) {
        guard let ci = show.clips.firstIndex(where: { $0.id == clipID }),
              let k = show.clips[ci].cuts.firstIndex(where: { $0.id == cutID }) else { return }
        var cut = show.clips[ci].cuts[k]
        change(&cut)
        cut.clamp()
        if cut != show.clips[ci].cuts[k] { show.clips[ci].cuts[k] = cut }
    }

    /// Delete a Cut; layers that showed it show the whole movie again.
    func removeCut(clipID: String, cutID: String) {
        var s = show
        guard let ci = s.clips.firstIndex(where: { $0.id == clipID }) else { return }
        s.clips[ci].cuts.removeAll { $0.id == cutID }
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices {
                for l in s.seats[k].outputs[o].layers.indices where s.seats[k].outputs[o].layers[l].cutID == cutID {
                    s.seats[k].outputs[o].layers[l].cutID = nil
                }
            }
        }
        show = s
        if selectedCut == cutID { selectedCut = nil }
    }

    /// Show a Cut of the layer's movie on a layer (nil = the whole movie).
    func setLayerCut(_ layerID: String, _ cutID: String?) {
        for o in show.outputs.indices {
            if let l = show.outputs[o].layers.firstIndex(where: { $0.id == layerID }), show.outputs[o].layers[l].cutID != cutID {
                show.outputs[o].layers[l].cutID = cutID
                // Corners and mesh were set for the old picture: start again from the new shape's frame.
                show.outputs[o].layers[l].look.corners = nil
                show.outputs[o].layers[l].look.resetMesh()
            }
        }
    }

    /// A new layer on the selected Screen that shows a Cut (named like it), in front; it becomes the selected layer.
    func addLayer(clipID: String, cutID: String) {
        guard let o = selectedOutputIndex, let cut = show.clip(clipID)?.cuts.first(where: { $0.id == cutID }) else {
            notify(L("先に Screen を選んでください", "Select a Screen first"))
            return
        }
        var l = Layer(clipID: clipID)
        l.cutID = cutID
        l.name = cut.name
        show.outputs[o].layers.append(l)
        selectedLayer = l.id
        notify(L("レイヤーに追加: \(cut.name)", "Added as a layer: \(cut.name)"))
    }

    /// Name of the Cut a layer shows ("" for the whole movie).
    func cutName(of l: Layer) -> String { show.cut(of: l)?.name ?? "" }
}

/// The Cuts of the selected footage: a list, the rectangle's numbers and the outline editor.
struct CutsSection: View {
    @ObservedObject var model: AppModel
    let clipID: String
    let path: String
    let frameAspect: Double   // width / height of the movie frame (16/9 when not known)

    private var cuts: [Cut] { model.show.clip(clipID)?.cuts ?? [] }
    private var selected: Cut? { cuts.first { $0.id == model.selectedCut } }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 4) {
                Image(systemName: "scissors").font(.system(size: 10)).foregroundColor(.secondary)
                Text("Cuts").font(.caption.bold())
                Spacer(minLength: 0)
                IconButton("plus", L("この映像から Cut（一部分を 1 つの映像として扱うもの）を足す", "Add a Cut: a part of this movie used like a movie of its own")) {
                    model.addCut(clipID: clipID)
                }
                IconButton("rectangle.stack.badge.plus", L("選んだ Cut を、選んでいる Screen の新しいレイヤーとして出す（Cut の行のダブルクリック、右クリックでも）", "Show the selected Cut as a new layer on the selected Screen (also: double-click a Cut, or right-click it)")) {
                    if let c = selected { model.addLayer(clipID: clipID, cutID: c.id) }
                }
                .disabled(selected == nil)
                IconButton("minus", L("選んだ Cut を消す（使っているレイヤーは映像全体に戻る）", "Delete the selected Cut (layers using it show the whole movie again)")) {
                    if let c = selected { model.removeCut(clipID: clipID, cutID: c.id) }
                }
                .disabled(selected == nil)
            }
            if cuts.isEmpty {
                Text(L("＋で Cut を足す。長方形で切り出し、多角形やベジェ曲線で形も切れる。Cut の行をダブルクリックか右クリックで、レイヤーとして出せる。", "Press + to add a Cut: a rectangle of the frame, shaped with polygon corners and Bezier curves. Double-click a Cut (or right-click) to show it as a layer."))
                    .font(.caption).foregroundColor(.secondary)
            }
            ForEach(cuts) { c in
                HStack(spacing: 4) {
                    Image(systemName: "scissors").font(.system(size: 9)).foregroundColor(.secondary)
                    Text(c.name).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 0)
                    let n = usedBy(c.id)
                    if n > 0 { Text("×\(n)").font(.caption2).opacity(0.7) }
                }
                .padding(.leading, 12).padding(.vertical, 1)
                .selectedRow(model.selectedCut == c.id) { model.selectedCut = c.id }
                .onTapGesture(count: 2) { model.selectedCut = c.id; model.addLayer(clipID: clipID, cutID: c.id) }
                .contextMenu {
                    Button(L("レイヤーに追加", "Add as Layer")) { model.addLayer(clipID: clipID, cutID: c.id) }
                    Button(L("Cut を消す", "Delete Cut")) { model.removeCut(clipID: clipID, cutID: c.id) }
                }
                .background(RoundedRectangle(cornerRadius: 4).fill(model.selectedCut == c.id ? Color.accentColor.opacity(0.25) : Color.clear))
            }
            if let c = selected {
                TextField("Name", text: Binding(
                    get: { c.name },
                    set: { v in model.updateCut(clipID: clipID, cutID: c.id) { $0.name = v } }))
                    .textFieldStyle(.roundedBorder).controlSize(.small)
                rectRow("X", c, \.x, 0...1)
                rectRow("Y", c, \.y, 0...1)
                rectRow("W", c, \.w, 0.01...1, def: 1)
                rectRow("H", c, \.h, 0.01...1, def: 1)
                CutShapeEditor(model: model, clipID: clipID, cutID: c.id, path: path, frameAspect: frameAspect)
            }
        }
        .onAppear { if selected == nil { model.selectedCut = cuts.first?.id } }
    }

    private func usedBy(_ cutID: String) -> Int {
        model.show.seats.flatMap(\.outputs).reduce(0) { $0 + $1.layers.filter { $0.cutID == cutID }.count }
    }

    private func rectRow(_ label: String, _ c: Cut, _ key: WritableKeyPath<Cut, Double>, _ range: ClosedRange<Double>, def: Double = 0) -> some View {
        SliderRow(label: label,
                  value: Binding(get: { c[keyPath: key] },
                                 set: { v in model.updateCut(clipID: clipID, cutID: c.id) { $0[keyPath: key] = v } }),
                  range: range, defaultValue: def, unit: ValueText.percent,
                  help: L("この Cut の長方形（映像の枠に対する割合、左上が 0）", "The Cut's rectangle (fraction of the movie frame, 0 = top left)"))
    }
}

/// Draws and edits a Cut's outline on its part of the picture. Pen tool (Adobe's way): click for a
/// corner, click and drag for a curve. Arrow tool: drag points and handles.
struct CutShapeEditor: View {
    @ObservedObject var model: AppModel
    let clipID: String
    let cutID: String
    let path: String
    let frameAspect: Double

    enum Tool { case move, pen }
    enum Drag { case point(Int), out(Int), inn(Int), pen(Int) }

    @State private var tool: Tool = .pen
    @State private var picked: Int? = nil
    @State private var drag: Drag? = nil
    @State private var start: Cut? = nil
    @State private var still: NSImage? = nil
    /// Under the pointer: a spot on the outline's line (to add a point) or a point (pen: click deletes).
    @State private var hoverLine: (seg: Int, t: Double, at: CGPoint)? = nil
    @State private var hoverPoint: Int? = nil
    @State private var penTap: Int? = nil     // pen tool pressed on this point: a plain click deletes it

    private var cut: Cut? { model.show.clip(clipID)?.cuts.first { $0.id == cutID } }

    var body: some View {
        if let c = cut {
            let aspect = max(0.2, min(5, frameAspect * c.w / c.h))
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 4) {
                    toolButton("cursorarrow", .move, L("矢印: 点とハンドルをドラッグで動かす", "Arrow: drag points and handles"))
                    toolButton("pencil.tip", .pen, L("ペン: クリックで角、ドラッグで曲線の点を足す", "Pen: click for a corner, click and drag for a curve point"))
                    Spacer(minLength: 0)
                    IconButton("plus.circle", L("線の途中に点を足す（線の上をクリック・右クリックでも）。点を選んでいれば、その次の線の真ん中に足す", "Add a point on the line (click the line or right-click). With a point selected, adds one in the middle of the next line")) { addPointAfterPicked() }
                        .disabled(c.shape.count < 3)
                    IconButton("wand.and.rays", L("選んだ点を角と曲線で切り替える", "Switch the selected point between corner and curve")) { toggleSmooth() }
                        .disabled(picked == nil)
                    IconButton("minus.circle", L("選んだ点を消す（Delete キー・右クリックでも）。3 点から 1 つ消すと形は消えて長方形に戻る（⌘Z で戻せる）", "Delete the selected point (also the Delete key or a right-click). Deleting one of 3 points removes the outline (⌘Z brings it back)")) { deletePoint() }
                        .disabled(picked == nil)
                    IconButton("circle.lefthalf.filled", L("内と外を入れ替える", "Swap inside and outside")) {
                        model.updateCut(clipID: clipID, cutID: cutID) { $0.invert.toggle() }
                    }
                    .disabled(c.shape.isEmpty)
                    IconButton("arrow.up.left.and.down.right.and.arrow.up.right.and.down.left", L("枠を形にぴったり合わせる（レイヤーの枠・四隅・メッシュが形に合う）", "Fit the frame to the shape (the layer's frame, corners and mesh then sit on the shape)")) {
                        picked = nil
                        model.updateCut(clipID: clipID, cutID: cutID) { $0.fitRectToShape() }
                    }
                    .disabled(c.shape.count < 3 || c.invert)
                    IconButton("square.dashed", L("形（パス）を全部消して長方形に戻す（⌘Z で戻せる）", "Delete the whole outline (back to the rectangle; ⌘Z brings it back)")) {
                        picked = nil
                        model.updateCut(clipID: clipID, cutID: cutID) { $0.shape = []; $0.invert = false }
                    }
                    .disabled(c.shape.isEmpty)
                }
                GeometryReader { g in
                    Canvas { ctx, size in paint(ctx, size, c) }
                        .frame(width: g.size.width, height: g.size.height)
                        .contentShape(Rectangle())
                        .gesture(DragGesture(minimumDistance: 0)
                            .onChanged { v in change(v, g.size) }
                            .onEnded { v in
                                if let k = penTap, hypot(v.translation.width, v.translation.height) < 3 { picked = k; deletePoint() }
                                penTap = nil; drag = nil; start = nil
                            })
                        .onContinuousHover { phase in
                            switch phase {
                            case .active(let p):
                                hoverPoint = pointIndex(at: p, g.size)
                                hoverLine = hoverPoint == nil ? lineHit(at: p, g.size) : nil
                            case .ended:
                                hoverPoint = nil; hoverLine = nil
                            }
                        }
                        .overlay(CutContextMenu { p in contextItems(at: p, g.size) })
                }
                .aspectRatio(aspect, contentMode: .fit)
                .frame(maxHeight: 260)
                .background(Color.black)
                .clipShape(RoundedRectangle(cornerRadius: 4))
                Text(c.shape.count < 3
                     ? L("ペンで 3 点以上クリックすると形ができる（まだ長方形のまま）", "Click 3 or more points with the pen to make a shape (still the plain rectangle)")
                     : L("\(c.shape.count) 点。線の上をクリックで点を足す（ペンで点をクリックすると消える）。ハンドルで曲線", "\(c.shape.count) points. Click the line to add a point (with the pen, click a point to delete it). Drag handles for curves"))
                    .font(.caption2).foregroundColor(.secondary)
            }
            .task(id: path) { await loadStill() }
            .onChange(of: picked) { _ in syncDeleteKey() }
            .onDisappear { model.cutPointDelete = nil }
        }
    }

    /// Delete / Backspace remove the selected point while one is selected.
    private func syncDeleteKey() {
        model.cutPointDelete = picked == nil ? nil : { deletePoint() }
    }

    /// The point under p (a spot in the editor's box), nil when there is none.
    private func pointIndex(at p: CGPoint, _ size: CGSize) -> Int? {
        guard let c = cut else { return nil }
        var best: Int?, bestD = 12.0
        for (i, q) in c.shape.enumerated() {
            let d = hypot(q.x * size.width - p.x, q.y * size.height - p.y)
            if d <= bestD { best = i; bestD = d }
        }
        return best
    }

    /// The spot of the outline's line nearest p (within 7 px), as segment, t and the spot in the box.
    private func lineHit(at p: CGPoint, _ size: CGSize) -> (seg: Int, t: Double, at: CGPoint)? {
        guard let c = cut, c.shape.count >= 3 else { return nil }
        var best: (seg: Int, t: Double, at: CGPoint)?, bestD = 7.0
        let steps = 32
        for seg in c.shape.indices {
            for k in 1..<steps {
                let t = Double(k) / Double(steps)
                guard let q = c.segmentPoint(seg, t) else { continue }
                let pt = CGPoint(x: q.x * size.width, y: q.y * size.height)
                let d = hypot(pt.x - p.x, pt.y - p.y)
                if d < bestD { bestD = d; best = (seg, t, pt) }
            }
        }
        return best
    }

    private func addPoint(_ seg: Int, _ t: Double) {
        var k: Int?
        model.updateCut(clipID: clipID, cutID: cutID) { k = $0.insertPoint(onSegment: seg, at: t) }
        picked = k
    }

    private func addPointAfterPicked() {
        guard let c = cut, c.shape.count >= 3 else { return }
        addPoint(picked ?? c.shape.count - 1, 0.5)
    }

    /// The right-click menu (title, enabled, action). Its point is the spot that was clicked.
    private func contextItems(at p: CGPoint, _ size: CGSize) -> [(String, Bool, () -> Void)] {
        let k = pointIndex(at: p, size)
        let has = !(cut?.shape.isEmpty ?? true)
        let line = k == nil ? lineHit(at: p, size) : nil
        return [
            (L("ここに点を追加", "Add a Point Here"), line != nil, { if let l = line { addPoint(l.seg, l.t) } }),
            (L("この頂点を削除", "Delete This Point"), k != nil, { picked = k; deletePoint() }),
            (L("この頂点を角と曲線で切り替える", "Switch This Point Between Corner and Curve"), k != nil, { picked = k; toggleSmooth() }),
            (L("パス（形）を全部削除", "Delete the Whole Outline"), has, {
                picked = nil
                model.updateCut(clipID: clipID, cutID: cutID) { $0.shape = []; $0.invert = false }
                model.notify(L("形を消しました（⌘Z で戻せます）", "Outline deleted (⌘Z brings it back)"))
            }),
            (L("内と外を入れ替える", "Swap Inside and Outside"), has, {
                model.updateCut(clipID: clipID, cutID: cutID) { $0.invert.toggle() }
            }),
        ]
    }

    private func toolButton(_ icon: String, _ t: Tool, _ help: String) -> some View {
        Button { tool = t } label: { Image(systemName: icon).frame(width: 18, height: 14) }
            .buttonStyle(BlenderButtonStyle())
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(tool == t ? Color.accentColor : Color.clear, lineWidth: 1.5))
            .help(help)
    }

    private func loadStill() async {
        let g = AVAssetImageGenerator(asset: AVURLAsset(url: URL(fileURLWithPath: path)))
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 1280, height: 1280)
        if let cg = try? await g.image(at: CMTime(seconds: 0.5, preferredTimescale: 600)).image {
            still = NSImage(cgImage: cg, size: NSSize(width: cg.width, height: cg.height))
        }
    }

    // MARK: drawing

    private func curve(_ pts: [CutPoint], _ size: CGSize) -> Path {
        var p = Path()
        guard pts.count >= 2 else { return p }
        func P(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * size.width, y: y * size.height) }
        p.move(to: P(pts[0].x, pts[0].y))
        for i in pts.indices {
            let a = pts[i], b = pts[(i + 1) % pts.count]
            p.addCurve(to: P(b.x, b.y),
                       control1: a.hasOut ? P(a.ox!, a.oy!) : P(a.x, a.y),
                       control2: b.hasIn ? P(b.ix!, b.iy!) : P(b.x, b.y))
        }
        p.closeSubpath()
        return p
    }

    private func paint(_ ctx: GraphicsContext, _ size: CGSize, _ c: Cut) {
        let full = CGRect(origin: .zero, size: size)
        // The part of the movie this Cut takes, filling the box.
        if let img = still {
            let r = CGRect(x: -c.x * size.width / c.w, y: -c.y * size.height / c.h,
                           width: size.width / c.w, height: size.height / c.h)
            ctx.draw(Image(nsImage: img), in: r)
        }
        if c.shape.count >= 3 {
            let shape = curve(c.shape, size)
            var outside = Path(); outside.addRect(full); outside.addPath(shape)
            // Outside dimmed (inside dimmed when swapped).
            ctx.fill(c.invert ? shape : outside, with: .color(.black.opacity(0.6)), style: FillStyle(eoFill: !c.invert))
            ctx.stroke(shape, with: .color(.white), lineWidth: 1.5)
            ctx.stroke(shape, with: .color(.black.opacity(0.5)), style: StrokeStyle(lineWidth: 0.5))
        } else if c.shape.count == 2 {
            ctx.stroke(curve(c.shape, size), with: .color(.white), lineWidth: 1.5)
        }
        for (i, p) in c.shape.enumerated() {
            let pt = CGPoint(x: p.x * size.width, y: p.y * size.height)
            if picked == i {
                for h in [(p.ox, p.oy), (p.ix, p.iy)] {
                    guard let hx = h.0, let hy = h.1 else { continue }
                    let hp = CGPoint(x: hx * size.width, y: hy * size.height)
                    var line = Path(); line.move(to: pt); line.addLine(to: hp)
                    ctx.stroke(line, with: .color(.cyan), lineWidth: 1)
                    ctx.fill(Path(ellipseIn: CGRect(x: hp.x - 3.5, y: hp.y - 3.5, width: 7, height: 7)), with: .color(.cyan))
                }
            }
            let box = CGRect(x: pt.x - 4, y: pt.y - 4, width: 8, height: 8)
            ctx.fill(Path(box), with: .color(picked == i ? .cyan : .white))
            ctx.stroke(Path(box), with: .color(.black), lineWidth: 1)
        }
        // Where a click would add a point (+ on the line) or, with the pen, delete one (− on the point).
        if let h = hoverLine {
            let r = CGRect(x: h.at.x - 6, y: h.at.y - 6, width: 12, height: 12)
            ctx.fill(Path(ellipseIn: r), with: .color(.green))
            ctx.stroke(Path(ellipseIn: r), with: .color(.black), lineWidth: 1)
            var plus = Path(); plus.move(to: CGPoint(x: h.at.x - 3.5, y: h.at.y)); plus.addLine(to: CGPoint(x: h.at.x + 3.5, y: h.at.y))
            plus.move(to: CGPoint(x: h.at.x, y: h.at.y - 3.5)); plus.addLine(to: CGPoint(x: h.at.x, y: h.at.y + 3.5))
            ctx.stroke(plus, with: .color(.black), lineWidth: 1.5)
        } else if tool == .pen, c.shape.count >= 3, let k = hoverPoint, k < c.shape.count {
            let pt = CGPoint(x: c.shape[k].x * size.width, y: c.shape[k].y * size.height)
            let r = CGRect(x: pt.x - 7, y: pt.y - 7, width: 14, height: 14)
            ctx.fill(Path(ellipseIn: r), with: .color(.red.opacity(0.85)))
            var minus = Path(); minus.move(to: CGPoint(x: pt.x - 4, y: pt.y)); minus.addLine(to: CGPoint(x: pt.x + 4, y: pt.y))
            ctx.stroke(minus, with: .color(.white), lineWidth: 1.8)
        }
    }

    // MARK: editing

    private func unit(_ p: CGPoint, _ size: CGSize) -> (x: Double, y: Double) {
        (min(1, max(0, Double(p.x / max(1, size.width)))), min(1, max(0, Double(p.y / max(1, size.height)))))
    }

    /// What is under a point of the box (handles of the selected point first).
    private func hit(_ c: Cut, _ at: CGPoint, _ size: CGSize) -> Drag? {
        func near(_ x: Double, _ y: Double) -> Bool {
            hypot(x * size.width - at.x, y * size.height - at.y) <= 8
        }
        if let k = picked, k < c.shape.count {
            let p = c.shape[k]
            if let x = p.ox, let y = p.oy, near(x, y) { return .out(k) }
            if let x = p.ix, let y = p.iy, near(x, y) { return .inn(k) }
        }
        for i in c.shape.indices.reversed() where near(c.shape[i].x, c.shape[i].y) { return .point(i) }
        return nil
    }

    private func change(_ v: DragGesture.Value, _ size: CGSize) {
        guard let c = cut else { return }
        if drag == nil {
            model.cutEditorClickAt = Date()
            if let h = hit(c, v.startLocation, size) {
                drag = h
                if case .point(let i) = h {
                    picked = i
                    if tool == .pen, c.shape.count >= 3 { penTap = i }   // a plain click with the pen deletes it
                }
            } else if let l = lineHit(at: v.startLocation, size) {
                // A click on the line adds a point there (pen or arrow); dragging it right away moves it.
                addPoint(l.seg, l.t)
                if let i = picked { drag = .point(i) }
            } else if tool == .pen {
                let u = unit(v.startLocation, size)
                model.updateCut(clipID: clipID, cutID: cutID) { $0.shape.append(CutPoint(u.x, u.y)) }
                let i = (cut?.shape.count ?? 1) - 1
                picked = i
                drag = .pen(i)
            } else {
                picked = nil
                return
            }
            start = cut
        }
        guard let d = drag, let s = start else { return }
        let dx = Double(v.translation.width / max(1, size.width)), dy = Double(v.translation.height / max(1, size.height))
        let u = unit(v.location, size)
        model.updateCut(clipID: clipID, cutID: cutID) { cut in
            switch d {
            case .point(let i):
                guard i < s.shape.count, i < cut.shape.count else { return }
                var p = s.shape[i]
                p.x = min(1, max(0, p.x + dx)); p.y = min(1, max(0, p.y + dy))
                if let a = s.shape[i].ox, let b = s.shape[i].oy { p.ox = a + (p.x - s.shape[i].x); p.oy = b + (p.y - s.shape[i].y) }
                if let a = s.shape[i].ix, let b = s.shape[i].iy { p.ix = a + (p.x - s.shape[i].x); p.iy = b + (p.y - s.shape[i].y) }
                cut.shape[i] = p
            case .out(let i):
                guard i < cut.shape.count else { return }
                cut.shape[i].ox = u.x; cut.shape[i].oy = u.y
                // Smooth: the other handle mirrors it (hold option for a sharp corner).
                if !NSEvent.modifierFlags.contains(.option) {
                    let p = cut.shape[i]
                    cut.shape[i].ix = 2 * p.x - u.x; cut.shape[i].iy = 2 * p.y - u.y
                }
            case .inn(let i):
                guard i < cut.shape.count else { return }
                cut.shape[i].ix = u.x; cut.shape[i].iy = u.y
                if !NSEvent.modifierFlags.contains(.option) {
                    let p = cut.shape[i]
                    cut.shape[i].ox = 2 * p.x - u.x; cut.shape[i].oy = 2 * p.y - u.y
                }
            case .pen(let i):
                guard i < cut.shape.count else { return }
                // Dragging out of a new point pulls its curve handles out (Adobe pen).
                if abs(dx) + abs(dy) > 0.01 {
                    let p = cut.shape[i]
                    cut.shape[i].ox = u.x; cut.shape[i].oy = u.y
                    cut.shape[i].ix = 2 * p.x - u.x; cut.shape[i].iy = 2 * p.y - u.y
                }
            }
        }
    }

    private func toggleSmooth() {
        guard let i = picked else { return }
        model.updateCut(clipID: clipID, cutID: cutID) { cut in
            guard i < cut.shape.count, cut.shape.count >= 3 else { return }
            let n = cut.shape.count
            let p = cut.shape[i]
            if p.hasOut || p.hasIn {
                cut.shape[i].ox = nil; cut.shape[i].oy = nil; cut.shape[i].ix = nil; cut.shape[i].iy = nil
            } else {
                let a = cut.shape[(i + n - 1) % n], b = cut.shape[(i + 1) % n]
                let dx = (b.x - a.x) / 6, dy = (b.y - a.y) / 6
                cut.shape[i].ox = p.x + dx; cut.shape[i].oy = p.y + dy
                cut.shape[i].ix = p.x - dx; cut.shape[i].iy = p.y - dy
            }
        }
    }

    private func deletePoint() {
        guard let i = picked else { return }
        picked = nil
        model.updateCut(clipID: clipID, cutID: cutID) { cut in
            guard i < cut.shape.count else { return }
            cut.shape.remove(at: i)
            if cut.shape.count < 3 { cut.shape = [] }   // fewer than 3 points is no outline
        }
        if (cut?.shape.isEmpty ?? true) { model.notify(L("点が 3 つ未満になったので、形は消えました（⌘Z で戻せます）", "Fewer than 3 points: the outline is gone (⌘Z brings it back)")) }
    }
}


/// A right-click menu over a view, built when the click happens (so its items can depend on the spot).
/// It takes only right clicks (and control-clicks); other events pass through to the view below.
struct CutContextMenu: NSViewRepresentable {
    let items: (CGPoint) -> [(String, Bool, () -> Void)]

    func makeNSView(context: Context) -> MenuView { let v = MenuView(); v.items = items; return v }
    func updateNSView(_ v: MenuView, context: Context) { v.items = items }

    final class ActionItem: NSMenuItem {
        var block: () -> Void = {}
        @objc func fire() { block() }
    }

    final class MenuView: NSView {
        var items: (CGPoint) -> [(String, Bool, () -> Void)] = { _ in [] }
        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? {
            guard let t = NSApp.currentEvent?.type else { return nil }
            let ctrl = t == .leftMouseDown && NSEvent.modifierFlags.contains(.control)
            return (t == .rightMouseDown || ctrl) ? super.hitTest(point) : nil
        }
        override func menu(for event: NSEvent) -> NSMenu? {
            let local = convert(event.locationInWindow, from: nil)
            let m = NSMenu()
            m.autoenablesItems = false
            for (title, on, act) in items(local) {
                let it = ActionItem(title: title, action: #selector(ActionItem.fire), keyEquivalent: "")
                it.target = it
                it.block = act
                it.isEnabled = on
                m.addItem(it)
            }
            return m
        }
    }
}
