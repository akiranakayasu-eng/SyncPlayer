import AVFoundation
import SwiftUI

// Cut: one part of a movie (one Cut per movie since 2026-12-04). A Cut is a rectangle of the movie frame and,
// inside it, an outline made of corners and Bezier curves. A layer can show a Cut instead of the
// whole movie; the movie is still decoded once. Added 2026-12-03 (Akira's request).

extension AppModel {
    /// The movie's Cut (a movie has at most one; Akira 2026-12-04). Every layer of the movie shows it at once.
    /// It starts as the whole frame, so nothing jumps; the rectangle and the outline are edited from there.
    @discardableResult
    func addCut(clipID: String) -> String? {
        guard let ci = show.clips.firstIndex(where: { $0.id == clipID }) else { return nil }
        if let e = show.clips[ci].cuts.first { selectedCut = e.id; return e.id }
        let cut = Cut(id: show.newCutID(), name: "Cut")
        show.clips[ci].cuts = [cut]
        selectedCut = cut.id
        return cut.id
    }

    func updateCut(clipID: String, cutID: String, _ change: (inout Cut) -> Void) {
        guard let ci = show.clips.firstIndex(where: { $0.id == clipID }),
              let k = show.clips[ci].cuts.firstIndex(where: { $0.id == cutID }) else { return }
        var cut = show.clips[ci].cuts[k]
        change(&cut)
        cut.clamp()
        if cut != show.clips[ci].cuts[k] { show.clips[ci].cuts[k] = cut; redrawOverlays() }
    }

    /// Delete the movie's Cut; its layers show the whole movie again.
    func removeCut(clipID: String, cutID: String) {
        guard let ci = show.clips.firstIndex(where: { $0.id == clipID }) else { return }
        show.clips[ci].cuts.removeAll { $0.id == cutID }   // the layers follow (enforceOneCut)
        if selectedCut == cutID { selectedCut = nil }
    }

    /// Name of the Cut a layer shows ("" for the whole movie).
    func cutName(of l: Layer) -> String { show.cut(of: l)?.name ?? "" }
}

/// The selected footage's Cut: make it, then the rectangle's numbers and the outline editor.
struct CutsSection: View {
    @ObservedObject var model: AppModel
    let clipID: String
    let path: String
    @State private var frameAspect: Double = 16.0 / 9.0   // width / height of the movie frame (read from the file; 16/9 until then)

    private var cut: Cut? { model.show.clip(clipID)?.cuts.first }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 4) {
                Image(systemName: "scissors").font(.system(size: 10)).foregroundColor(.secondary)
                Text("Cut").font(.caption.bold())
                if let c = cut {
                    let n = usedBy(c.id)
                    Text(L("使うレイヤー ×\(n)", "Layers ×\(n)")).font(.caption2).opacity(0.7)
                }
                Spacer(minLength: 0)
                if let c = cut {
                    IconButton("minus", L("Cut を消す（この映像を使うレイヤーは映像全体に戻る）", "Delete the Cut (layers using this movie show the whole movie again)")) {
                        model.removeCut(clipID: clipID, cutID: c.id)
                    }
                } else {
                    IconButton("plus", L("この映像に Cut（一部分を切り出す形）を作る。作るとすぐ、この映像を使うレイヤーに反映される", "Make a Cut (a part of the movie, shaped as you like) for this movie. It shows at once on every layer using this movie")) {
                        model.addCut(clipID: clipID)
                    }
                }
            }
            if let c = cut {
                TextField("Name", text: Binding(
                    get: { c.name },
                    set: { v in model.updateCut(clipID: clipID, cutID: c.id) { $0.name = v } }))
                    .textFieldStyle(.roundedBorder).controlSize(.small)
                rectRow("X", c, \.x, 0...1)
                rectRow("Y", c, \.y, 0...1)
                rectRow("W", c, \.w, 0.01...1, def: 1)
                rectRow("H", c, \.h, 0.01...1, def: 1)
                CutShapeEditor(model: model, clipID: clipID, cutID: c.id, path: path, frameAspect: frameAspect)
                Text(L("別の形も欲しいときは、レイヤーを複製（右クリック → 複製）する。複製したレイヤーは Cut もコピーされ、別々に編集できる。", "For another shape, duplicate the layer (right-click, Duplicate). The copy gets its own copy of the Cut."))
                    .font(.caption2).foregroundColor(.secondary)
            } else {
                Text(L("＋で Cut を作る。長方形で切り出し、多角形やベジェ曲線で形も切れる。作ると、この映像を使うレイヤーにすぐ反映される。", "Press + to make a Cut: a rectangle of the frame, shaped with polygon corners and Bezier curves. It shows at once on layers using this movie."))
                    .font(.caption).foregroundColor(.secondary)
            }
        }
        .onAppear { model.selectedCut = cut?.id }
        .task(id: path) {
            let a = AVURLAsset(url: URL(fileURLWithPath: path))
            if let t = try? await a.loadTracks(withMediaType: .video).first, let sz = try? await t.load(.naturalSize, .preferredTransform) {
                let r = sz.0.applying(sz.1)
                if abs(r.width) > 0, abs(r.height) > 0 { frameAspect = Double(abs(r.width) / abs(r.height)) }
            }
        }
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
/// A drag in the picture's own pixels (the window's pixels minus the pan).
struct DV { var startLocation: CGPoint; var location: CGPoint; var translation: CGSize }

struct CutShapeEditor: View {
    @ObservedObject var model: AppModel
    let clipID: String
    let cutID: String
    let path: String
    let frameAspect: Double

    enum Tool { case move, pen }
    enum Drag { case point(Int), out(Int), inn(Int), pen(Int), shape, points, marquee, pan, scale(Int), rotate, idle }

    @State private var tool: Tool = .pen
    @State private var picked: Int? = nil           // the point whose handles show (the last one picked)
    @State private var picks: Set<Int> = []         // every picked point (Shift-click, a box, ⌘A; Illustrator)
    @State private var marquee: CGRect? = nil       // the box being dragged on empty space
    @State private var marqueeBase: Set<Int> = []
    @State private var tapReduce: Int? = nil        // a plain click on one of several picked points picks only it
    @State private var drag: Drag? = nil
    @State private var start: Cut? = nil
    @State private var still: NSImage? = nil
    /// Under the pointer: a spot on the outline's line (to add a point) or a point (pen: click deletes).
    @State private var hoverLine: (seg: Int, t: Double, at: CGPoint)? = nil
    @State private var hoverPoint: Int? = nil
    @State private var penTap: Int? = nil     // pen tool pressed on this point: a plain click deletes it
    // View zoom and pan (Illustrator): the picture is drawn in a box `zoom` times the window, shifted by `pan`.
    @State private var zoom: CGFloat = 1
    @State private var pan: CGSize = .zero
    @State private var pinchBase: CGFloat? = nil
    @State private var panBase: CGSize = .zero
    @State private var mouseBase: CGPoint = .zero
    @State private var midBase: CGSize = .zero            // the wheel pressed in and dragged (middle button): where the pan started
    @State private var midMouse: CGPoint = .zero
    @State private var midOn = false
    @State private var handOn = false                     // the hand tool: a drag moves the view
    @State private var bgOpen = false
    @State private var zoomOpen = false
    // The editor's own playback: independent of the show's play / stop and of the followers (nothing is sent anywhere).
    @State private var localPlaying = false
    @State private var edT: Double? = nil                 // the editor's own time (nil: follows the show's position)
    @State private var clipDur: Double = 0                // the movie's length (read with the pictures; 0 until then)
    @State private var scrubbing = false                  // the seek bar is being dragged
    @State private var timeEditing = false                // the time number is being typed
    @State private var timeText = ""
    @State private var boxSize: CGSize = .zero            // the visible window
    @State private var hoverBox: CGPoint? = nil           // the pointer in the visible window (nil: outside)
    @State private var monitors = CutViewMonitors()

    @State private var ap = 0                              // the path being edited (0 = the first one)

    /// The Cut as stored (every path).
    private var baseCut: Cut? { model.show.clip(clipID)?.cuts.first { $0.id == cutID } }
    /// The Cut as the editor works on it: the active path is its `shape`.
    private var cut: Cut? { baseCut.map { $0.viewing(min(ap, $0.pathCount - 1)) } }

    /// Changes the active path (and the Cut's own numbers) in the stored Cut.
    private func upd(_ f: (inout Cut) -> Void) {
        let i = ap
        model.updateCut(clipID: clipID, cutID: cutID) { full in
            let k = min(i, full.pathCount - 1)
            var v = full.viewing(k)
            f(&v)
            full.setPath(k, CutPath(points: v.shape, open: v.shapeOpen))
            full.x = v.x; full.y = v.y; full.w = v.w; full.h = v.h
            full.invert = v.invert; full.name = v.name
        }
    }

    var body: some View {
        if let c = cut {
            let aspect = max(0.2, min(5, frameAspect * c.w / c.h))
            VStack(alignment: .leading, spacing: 4) {
                WrapRow(spacing: 4) {
                    toolButton("cursorarrow", .move, L("矢印: 点とハンドルをドラッグで動かす", "Arrow: drag points and handles"))
                    toolButton("pencil.tip", .pen, L("ペン: クリックで角、ドラッグで曲線の点を足す", "Pen: click for a corner, click and drag for a curve point"))
                    IconButton(localPlaying ? "pause.fill" : "play.fill",
                               L("この窓の中だけで再生・停止。全体の再生やフォロワーとは無関係（何も送らない）。編集中の形のまま映りを見られる", "Play / stop inside this window only. Independent of the show's playback and the followers (nothing is sent). Watch the picture through the shape while you edit")) {
                        if localPlaying { localPlaying = false }
                        else { if edT == nil { edT = model.status.position }; localPlaying = true }
                    }
                    IconButton("backward.end.fill", L("この窓の再生を最初に戻す（全体の再生や位置は変わらない）", "Back to the start of this window's own playback (the show's playback and position do not change)")) {
                        edT = 0
                    }
                    // Like the preview's bar: the zoom, the hand tool (double-click: fit) and the background (no magnifier buttons).
                    Button { zoomOpen.toggle() } label: {
                        HStack(spacing: 3) {
                            Text(L("表示 ", "View ") + (abs(zoom - 1) < 0.001 ? L("全体", "Fit") : "\(Int((zoom * 100).rounded())) %")).font(.system(size: 12).monospacedDigit())
                            Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
                        }
                        .foregroundColor(Color(nsColor: UIColors.select))
                        .frame(minWidth: 80, minHeight: 18)
                    }
                    .buttonStyle(BlenderButtonStyle(selected: zoomOpen))
                    .popover(isPresented: $zoomOpen, arrowEdge: .bottom) {
                        VStack(alignment: .leading, spacing: 2) {
                            Button(L("全体（枠に合わせる）", "Fit")) { zoom = 1; pan = .zero; zoomOpen = false }
                            Divider()
                            ForEach([0.5, 2.0, 4.0, 8.0], id: \.self) { z in
                                Button("\(Int(z * 100)) %") {
                                    setZoom(z, anchor: CGPoint(x: boxSize.width / 2, y: boxSize.height / 2), box: boxSize); zoomOpen = false
                                }
                            }
                        }
                        .buttonStyle(.plain)
                        .padding(10).frame(minWidth: 160, alignment: .leading)
                    }
                    .help(L("この編集窓の「見え方」の拡大率だけ。Cut の形や、Layers の「大きさ（Scale）」は変わらない（Screen にも出ない）。全体 = 枠いっぱい、50 % まで縮小できる。ホイールで拡大縮小、ホイールを押し込んでドラッグか手のひらで動かす", "Only how this editor window is viewed. The Cut's shape and the layer's Scale in Layers do not change (and nothing shows on the Screens). Fit = the frame fills the window; down to 50 %. The wheel zooms; press the wheel in and drag, or use the hand, to move the view"))
                    BarIcon("hand.raised", on: handOn, L("手のひらツール。ドラッグで見る所を動かす。ダブルクリックで全体表示", "Hand tool. Drag to move the view. Double-click to fit")) { handOn.toggle() }
                        .onDoubleClick { zoom = 1; pan = .zero }
                    Button { bgOpen.toggle() } label: {
                        BackgroundSwatch(mode: model.previewBackground).frame(width: 20, height: 18)
                    }
                    .buttonStyle(BlenderButtonStyle(selected: bgOpen))
                    .help(L("背景色（黒・白・透明グリッド）。プレビューと同じ設定", "Background colour (black, white, transparency grid). The same setting as the preview"))
                    .popover(isPresented: $bgOpen, arrowEdge: .bottom) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(L("背景色", "Background")).font(.caption.bold()).foregroundColor(.secondary)
                            ForEach([(0, L("黒", "Black")), (1, L("白", "White")), (2, L("透明グリッド", "Transparency grid"))], id: \.0) { m in
                                Button { model.previewBackground = m.0; bgOpen = false } label: {
                                    HStack(spacing: 8) {
                                        BackgroundSwatch(mode: m.0).frame(width: 18, height: 18)
                                        Text(m.1)
                                        Spacer(minLength: 8)
                                        if model.previewBackground == m.0 { Image(systemName: "checkmark") }
                                    }
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(10).frame(minWidth: 170)
                    }
                    IconButton("plus.circle", L("線の途中に点を足す（線の上をクリック・右クリックでも）。点を選んでいれば、その次の線の真ん中に足す", "Add a point on the line (click the line or right-click). With a point selected, adds one in the middle of the next line")) { addPointAfterPicked() }
                        .disabled(c.shape.count < 2)
                    IconButton("wand.and.rays", L("選んだ点を角と曲線で切り替える", "Switch the selected point between corner and curve")) { toggleSmooth() }
                        .disabled(picks.isEmpty)
                    IconButton("minus.circle", L("選んだ点を消す（Delete キー・右クリックでも）。3 点から 1 つ消すと形は消えて長方形に戻る（⌘Z で戻せる）", "Delete the selected point (also the Delete key or a right-click). Deleting one of 3 points removes the outline (⌘Z brings it back)")) { deletePoint() }
                        .disabled(picks.isEmpty)
                    IconButton("circle.lefthalf.filled", L("内と外を入れ替える", "Swap inside and outside")) {
                        upd { $0.invert.toggle() }
                    }
                    .disabled(baseCut?.closedPaths.isEmpty ?? true)
                    IconButton("crop", L("枠を形にぴったり合わせる（レイヤーの枠・四隅・メッシュが形に合う）", "Fit the frame to the shape (the layer's frame, corners and mesh then sit on the shape)")) {
                        pick(nil)
                        model.updateCut(clipID: clipID, cutID: cutID) { $0.fitRectToShape() }
                    }
                    .disabled((baseCut?.closedPaths.isEmpty ?? true) || c.invert)
                    IconButton("rectangle.dashed", L("枠を映像全体に戻す（「枠を形にぴったり合わせる」を取り消す。形は映像の中の同じ場所に残る）", "Put the frame back to the whole movie (undoes \"Fit the frame to the shape\"; the paths stay where they are in the movie)")) {
                        pick(nil)
                        model.updateCut(clipID: clipID, cutID: cutID) { $0.resetRectToFrame() }
                    }
                    .disabled(c.x == 0 && c.y == 0 && c.w == 1 && c.h == 1)
                    IconButton("square.dashed", L("パス（形）を全部消して長方形に戻す（⌘Z で戻せる）", "Delete every path (back to the rectangle; ⌘Z brings it back)")) {
                        deleteAllPaths()
                    }
                    .disabled(c.shape.isEmpty && (baseCut?.more.isEmpty ?? true))
                }
                seekBar
                GeometryReader { g in
                    // The picture lives in a box `zoom` times the window; only the window's part is drawn (the canvas is
                    // window-sized and drawn shifted by the pan), so zooming in does not make the drawing slower.
                    let sz = CGSize(width: g.size.width * zoom, height: g.size.height * zoom)
                    let o = clampPan(pan, g.size)
                    let dv: (DragGesture.Value) -> DV = { v in
                        DV(startLocation: CGPoint(x: v.startLocation.x - o.width, y: v.startLocation.y - o.height),
                           location: CGPoint(x: v.location.x - o.width, y: v.location.y - o.height), translation: v.translation)
                    }
                    Canvas { ctx, _ in
                        paintBackground(ctx, CGSize(width: g.size.width, height: g.size.height))
                        var c2 = ctx
                        c2.translateBy(x: o.width, y: o.height)
                        paint(c2, sz, c)
                        if zoom < 1 { c2.stroke(Path(CGRect(origin: .zero, size: sz)), with: .color(.gray.opacity(0.7)), lineWidth: 1) }
                    }
                        .frame(width: g.size.width, height: g.size.height)
                        .contentShape(Rectangle())
                        .onAppear { if boxSize != g.size { boxSize = g.size } }           // the zoom buttons need the window's size before the pointer enters it
                        .onChange(of: g.size) { if boxSize != $0 { boxSize = $0 } }
                        .gesture(DragGesture(minimumDistance: 0)
                            .onChanged { v in change(dv(v), sz) }
                            .onEnded { v0 in
                                let v = dv(v0)
                                let still = hypot(v.translation.width, v.translation.height) < 3
                                var onHandle = false
                                if case .scale? = drag { onHandle = true }
                                if let k = penTap, still { pick(k); deletePoint() }
                                else if let k = tapReduce, still { pick(k) }
                                else if onHandle, still, let k = pointIndex(at: v.startLocation, sz) {
                                    pick(k, add: NSEvent.modifierFlags.contains(.shift))   // a click (no drag) on a point under a handle still picks it
                                }
                                penTap = nil; tapReduce = nil; marquee = nil; drag = nil; start = nil
                            })
                        .simultaneousGesture(MagnificationGesture()
                            .onChanged { m in
                                if pinchBase == nil { pinchBase = zoom }
                                setZoom((pinchBase ?? 1) * m, anchor: CGPoint(x: g.size.width / 2, y: g.size.height / 2), box: g.size)
                            }
                            .onEnded { _ in pinchBase = nil })
                        .onContinuousHover { phase in
                            switch phase {
                            case .active(let p):
                                // Set a state only when it really changed: a state set again (even to the same value) makes
                                // SwiftUI build the view again, which asks for a hover update, which sets it again... the main
                                // thread sat at 100 % while the pointer was over the editor (Pro sample 2026-12-04 22:13).
                                if boxSize != g.size { boxSize = g.size }
                                if hoverBox != p { hoverBox = p }
                                let pc = CGPoint(x: p.x - o.width, y: p.y - o.height)
                                let hp = pointIndex(at: pc, sz)
                                if hoverPoint != hp { hoverPoint = hp }
                                let hl = hp == nil ? lineHit(at: pc, sz) : nil
                                if hl?.seg != hoverLine?.seg || hl?.t != hoverLine?.t || hl?.at != hoverLine?.at { hoverLine = hl }
                            case .ended:
                                if hoverPoint != nil { hoverPoint = nil }
                                if hoverLine != nil { hoverLine = nil }
                                if hoverBox != nil { hoverBox = nil }
                            }
                        }
                        .overlay(CutContextMenu { p in contextItems(at: CGPoint(x: p.x - o.width, y: p.y - o.height), sz) })
                        // The pointer's shape over the view: the hand tool's open hand everywhere, a rotate arrow just outside a
                        // corner of the box around several picked points, a resize arrow on each handle. Cursor rects of views laid
                        // over the picture, so they change by hovering alone (not only while dragging); the later layer wins.
                        .overlay(CutCursorRects(rects: handOn ? [(CGRect(origin: .zero, size: g.size), CutCursorKind.hand)] : []))
                        .overlay(CutCursorRects(rects: rotateCursorRects(c, sz, o)))
                        .overlay(CutCursorRects(rects: scaleCursorRects(c, sz, o)))
                }
                .aspectRatio(aspect, contentMode: .fit)
                .frame(maxHeight: 260)
                .background(Color.black)
                .clipShape(RoundedRectangle(cornerRadius: 4))
                Text(baseCut?.closedPaths.isEmpty ?? true
                     ? L("ペンで点を打ち、最初の点をクリックすると閉じて形（クローズパス）になる。開いたままの線（オープンパス）は切り抜きに使わない。閉じたあとにペンで別の所をクリックすると、別のパスを描ける", "Click points with the pen, then click the first point to close the path. An open path is not used for the cut. After closing, click elsewhere with the pen to draw another path")
                     : L("\(c.shape.count) 点。形の中をドラッグで形ごと動かす。矢印で空きをドラッグした枠・Shift クリック・⌘A で点を複数選べる。線の上をクリックで点を足す（ペンで点をクリックすると消える）。ハンドルで曲線", "\(c.shape.count) points. Drag inside the shape to move all of it. With the arrow, drag a box on empty space, Shift-click or press ⌘A to pick several points. Click the line to add a point (with the pen, click a point to delete it). Drag handles for curves"))
                    .font(.caption2).foregroundColor(.secondary)
            }
            .task(id: path) { await loadStill() }
            .task(id: path) { await followPlayback() }
            .onAppear { if baseCut?.closedPaths.isEmpty == false { tool = .move }; installMonitors() }
            .onChange(of: cutID) { _ in zoom = 1; pan = .zero; ap = 0 }
            .onChange(of: picks) { _ in syncDeleteKey() }
            .onDisappear { model.cutPointDelete = nil; monitors.remove() }
        }
    }

    /// Delete / Backspace remove the selected point while one is selected.
    private func syncDeleteKey() {
        model.cutPointDelete = picks.isEmpty ? nil : { deletePoint() }
        model.cutSelectAll = { selectAll() }
    }

    private func selectAll() {
        guard let c = cut else { return }
        picks = Set(c.shape.indices)
        picked = c.shape.indices.last
        model.cutEditorClickAt = Date()
    }

    /// Picks one point (nil: none); `add` (Shift) toggles it in the picks instead.
    private func pick(_ i: Int?, add: Bool = false) {
        guard let i = i else { if !add { picks = []; picked = nil }; return }
        if add {
            if picks.contains(i) { picks.remove(i); picked = picks.first } else { picks.insert(i); picked = i }
        } else {
            picks = [i]; picked = i
        }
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
        guard let c = cut, c.shape.count >= 2 else { return nil }
        var best: (seg: Int, t: Double, at: CGPoint)?, bestD = 7.0
        let steps = 32
        for seg in 0..<(c.shape.count - (c.shapeOpen ? 1 : 0)) {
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
        upd { k = $0.insertPoint(onSegment: seg, at: t) }
        if let k = k { pick(k) }
    }

    private func addPointAfterPicked() {
        guard let c = cut, c.shape.count >= 2 else { return }
        addPoint(min(picked ?? c.shape.count - 1, c.shape.count - (c.shapeOpen ? 2 : 1)), 0.5)
    }

    /// The right-click menu (title, enabled, action). Its point is the spot that was clicked.
    private func contextItems(at p: CGPoint, _ size: CGSize) -> [(String, Bool, () -> Void)] {
        let k = pointIndex(at: p, size)
        let has = !(cut?.shape.isEmpty ?? true)
        let c0 = baseCut ?? Cut(id: "", name: "")
        let line = k == nil ? lineHit(at: p, size) : nil
        return [
            (L("ここに点を追加", "Add a Point Here"), line != nil, { if let l = line { addPoint(l.seg, l.t) } }),
            (L("この頂点を削除", "Delete This Point"), k != nil, { if let k = k, !picks.contains(k) { pick(k) }; deletePoint() }),
            (L("この頂点を角と曲線で切り替える", "Switch This Point Between Corner and Curve"), k != nil, { if let k = k, !picks.contains(k) { pick(k) }; toggleSmooth() }),
            (L("すべての点を選ぶ", "Select All Points"), has, { selectAll() }),
            (L("枠を映像全体に戻す", "Reset the Frame to the Whole Movie"), !(c0.x == 0 && c0.y == 0 && c0.w == 1 && c0.h == 1), {
                pick(nil)
                model.updateCut(clipID: clipID, cutID: cutID) { $0.resetRectToFrame() }
            }),
            (L("このパスを削除", "Delete This Path"), has, { deleteActivePath() }),
            (L("パス（形）を全部削除", "Delete Every Path"), has, { deleteAllPaths() }),
            (L("内と外を入れ替える", "Swap Inside and Outside"), baseCut?.closedPaths.isEmpty == false, {
                upd { $0.invert.toggle() }
            }),
        ]
    }

    private func deleteAllPaths() {
        pick(nil)
        ap = 0
        model.updateCut(clipID: clipID, cutID: cutID) { $0.shape = []; $0.shapeOpen = false; $0.more = []; $0.invert = false }
        model.notify(L("パスを全部消しました（⌘Z で戻せます）", "Every path deleted (⌘Z brings it back)"))
    }

    private func deleteActivePath() {
        let i = ap
        pick(nil)
        ap = 0
        model.updateCut(clipID: clipID, cutID: cutID) { full in
            if i == 0 { full.shape = []; full.shapeOpen = false }
            else if i - 1 < full.more.count { full.more.remove(at: i - 1) }
            full.normalizePaths()
        }
        model.notify(L("このパスを消しました（⌘Z で戻せます）", "This path deleted (⌘Z brings it back)"))
    }

    /// The editor's own play position: a bar to drag and the time as a number to click and type. Like the play and
    /// back-to-start buttons it only moves this window's picture; nothing is sent to the show or the followers.
    private var editorTime: Double {
        let d = max(clipDur, 0.1)
        return max(0, (edT ?? model.status.position).truncatingRemainder(dividingBy: d))
    }
    @ViewBuilder private var seekBar: some View {
        let d = max(clipDur, 0.1)
        HStack(spacing: 6) {
            if timeEditing {
                TextField("", text: $timeText)
                .onSubmit {
                    if let v = Double(timeText.trimmingCharacters(in: .whitespaces)) { edT = min(max(0, v), d) }
                    timeEditing = false
                }
                .textFieldStyle(.roundedBorder).font(.system(size: 11).monospacedDigit()).frame(width: 62)
            } else {
                Text(String(format: "%.2f", editorTime)).font(.system(size: 11).monospacedDigit())
                    .frame(width: 48, alignment: .trailing)
                    .contentShape(Rectangle())
                    .onTapGesture { timeText = String(format: "%.2f", editorTime); timeEditing = true }
                    .help(L("再生位置（秒）。押して数字を打つと、その位置へ（Return で決める）。この窓の中だけで、全体やフォロワーには何も送らない", "Play position in seconds. Click and type a number to go there (Return sets it). Only this window; nothing is sent to the show or the followers"))
            }
            Slider(value: Binding(get: { min(editorTime, d) }, set: { edT = $0 }),
                   in: 0...d,
                   onEditingChanged: { scrubbing = $0 })
                .controlSize(.small)
                .help(L("この窓だけの再生位置。ドラッグで動かせる（全体の再生やフォロワーには何も送らない）", "This window's own play position. Drag to move it (nothing is sent to the show or the followers)"))
            Text("/ " + String(format: "%.2f", clipDur)).font(.system(size: 11).monospacedDigit()).foregroundColor(.secondary)
                .frame(minWidth: 52, alignment: .leading)
        }
    }

    private func toolButton(_ icon: String, _ t: Tool, _ help: String) -> some View {
        Button { tool = t } label: { Image(systemName: icon).frame(width: 18, height: 14) }
            .buttonStyle(BlenderButtonStyle())
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(tool == t ? Color.accentColor : Color.clear, lineWidth: 1.5))
            .help(help)
    }

    /// The picture follows the playing position (the clip wraps by its own length), so the shape is seen on moving video.
    private func followPlayback() async {
        let asset = AVURLAsset(url: URL(fileURLWithPath: path))
        let dur = ((try? await asset.load(.duration))?.seconds) ?? 0
        guard dur > 0.05 else { return }
        clipDur = dur
        let g = AVAssetImageGenerator(asset: asset)
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 960, height: 960)
        g.requestedTimeToleranceBefore = CMTime(seconds: 0.08, preferredTimescale: 600)
        g.requestedTimeToleranceAfter = CMTime(seconds: 0.08, preferredTimescale: 600)
        var last = -1.0
        var tick = Date()
        while !Task.isCancelled {
            let now = Date()
            if localPlaying, !scrubbing { edT = (edT ?? 0) + now.timeIntervalSince(tick) }
            tick = now
            let pos = edT ?? model.status.position
            let t = max(0, pos.truncatingRemainder(dividingBy: dur))
            if pos > 0.01 || edT != nil, abs(t - last) > 0.03,
               let cg = try? await g.image(at: CMTime(seconds: min(t, dur - 0.05), preferredTimescale: 600)).image {
                still = NSImage(cgImage: cg, size: NSSize(width: cg.width, height: cg.height))
                last = t
            }
            try? await Task.sleep(nanoseconds: 120_000_000)
        }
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

    private func curve(_ pts: [CutPoint], _ size: CGSize, open: Bool = false) -> Path {
        var p = Path()
        guard pts.count >= 2 else { return p }
        func P(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * size.width, y: y * size.height) }
        p.move(to: P(pts[0].x, pts[0].y))
        for i in 0..<(pts.count - (open ? 1 : 0)) {
            let a = pts[i], b = pts[(i + 1) % pts.count]
            p.addCurve(to: P(b.x, b.y),
                       control1: a.hasOut ? P(a.ox!, a.oy!) : P(a.x, a.y),
                       control2: b.hasIn ? P(b.ix!, b.iy!) : P(b.x, b.y))
        }
        if !open { p.closeSubpath() }
        return p
    }

    /// The window's background (the preview's setting: black, white or a transparency grid).
    private func paintBackground(_ ctx: GraphicsContext, _ size: CGSize) {
        let full = CGRect(origin: .zero, size: size)
        switch model.previewBackground {
        case 1: ctx.fill(Path(full), with: .color(.white))
        case 2:
            ctx.fill(Path(full), with: .color(Color(white: 0.8)))
            let cell: CGFloat = 8
            for j in 0..<Int(size.height / cell) + 1 { for i in 0..<Int(size.width / cell) + 1 where (i + j) % 2 == 1 {
                ctx.fill(Path(CGRect(x: CGFloat(i) * cell, y: CGFloat(j) * cell, width: cell, height: cell)), with: .color(Color(white: 0.55)))
            } }
        default: ctx.fill(Path(full), with: .color(.black))
        }
    }

    private func paint(_ ctx: GraphicsContext, _ size: CGSize, _ c: Cut) {
        let full = CGRect(origin: .zero, size: size)
        // The part of the movie this Cut takes, filling the box.
        if let img = still {
            let r = CGRect(x: -c.x * size.width / c.w, y: -c.y * size.height / c.h,
                           width: size.width / c.w, height: size.height / c.h)
            ctx.draw(Image(nsImage: img), in: r)
        }
        // Every closed path cuts: outside all of them is dimmed (inside, when swapped). Open paths are only lines.
        if let b = baseCut {
            let closed = b.closedPaths.map { curve($0, size) }
            if !closed.isEmpty {
                if c.invert {
                    for sh in closed { ctx.fill(sh, with: .color(.black.opacity(0.6))) }
                } else {
                    ctx.drawLayer { l in
                        l.fill(Path(full), with: .color(.black.opacity(0.6)))
                        l.blendMode = .destinationOut
                        for sh in closed { l.fill(sh, with: .color(.black)) }
                    }
                }
            }
            for k in 0..<b.pathCount where k != min(ap, b.pathCount - 1) {     // the other paths: thin lines and small anchors (click one to edit it)
                let q = b.path(k)
                guard q.points.count >= 2 else { continue }
                let ln = curve(q.points, size, open: q.open)
                ctx.stroke(ln, with: .color(q.open ? .yellow.opacity(0.8) : .white.opacity(0.85)), lineWidth: 1)
                for pt in q.points {
                    let r = CGRect(x: pt.x * size.width - 2.5, y: pt.y * size.height - 2.5, width: 5, height: 5)
                    ctx.fill(Path(r), with: .color(.white.opacity(0.8)))
                    ctx.stroke(Path(r), with: .color(.black), lineWidth: 0.5)
                }
            }
        }
        if c.shape.count >= 2 {
            let shape = curve(c.shape, size, open: c.shapeOpen)
            ctx.stroke(shape, with: .color(c.shapeOpen ? .yellow : .white), lineWidth: 1.5)
            ctx.stroke(shape, with: .color(.black.opacity(0.5)), style: StrokeStyle(lineWidth: 0.5))
        }
        if tool == .pen, c.shapeOpen, c.shape.count >= 3 {      // the first point closes the path
            let f = CGPoint(x: c.shape[0].x * size.width, y: c.shape[0].y * size.height)
            ctx.stroke(Path(ellipseIn: CGRect(x: f.x - 8, y: f.y - 8, width: 16, height: 16)), with: .color(.green), lineWidth: 2)
        }
        for (i, p) in c.shape.enumerated() {
            let pt = CGPoint(x: p.x * size.width, y: p.y * size.height)
            if picks.contains(i) {
                for h in [(p.ox, p.oy), (p.ix, p.iy)] {
                    guard let hx = h.0, let hy = h.1 else { continue }
                    let hp = CGPoint(x: hx * size.width, y: hy * size.height)
                    var line = Path(); line.move(to: pt); line.addLine(to: hp)
                    ctx.stroke(line, with: .color(.cyan), lineWidth: 1)
                    ctx.fill(Path(ellipseIn: CGRect(x: hp.x - 3.5, y: hp.y - 3.5, width: 7, height: 7)), with: .color(.cyan))
                }
            }
            let box = CGRect(x: pt.x - 4, y: pt.y - 4, width: 8, height: 8)
            ctx.fill(Path(box), with: .color(picks.contains(i) ? .cyan : .white))
            ctx.stroke(Path(box), with: .color(.black), lineWidth: 1)
        }
        if picks.count >= 2, marquee == nil, let b = xformBox(c, size) {
            // The box around the picked points (Illustrator's bounding box): drag a handle to scale (Shift keeps the
            // proportions, ⌥ scales about the centre), drag just outside a corner to rotate (Shift: 15° steps).
            ctx.stroke(Path(b), with: .color(.cyan), lineWidth: 1)
            for h in xformHandles(b) {
                let r = CGRect(x: h.x - 4, y: h.y - 4, width: 8, height: 8)
                ctx.fill(Path(r), with: .color(.white))
                ctx.stroke(Path(r), with: .color(.cyan), lineWidth: 1)
            }
        }
        if let m = marquee {
            ctx.fill(Path(m), with: .color(.cyan.opacity(0.12)))
            ctx.stroke(Path(m), with: .color(.cyan), style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
        }
        // Where a click would add a point (+ on the line) or, with the pen, delete one (− on the point).
        if let h = hoverLine {
            let r = CGRect(x: h.at.x - 6, y: h.at.y - 6, width: 12, height: 12)
            ctx.fill(Path(ellipseIn: r), with: .color(.green))
            ctx.stroke(Path(ellipseIn: r), with: .color(.black), lineWidth: 1)
            var plus = Path(); plus.move(to: CGPoint(x: h.at.x - 3.5, y: h.at.y)); plus.addLine(to: CGPoint(x: h.at.x + 3.5, y: h.at.y))
            plus.move(to: CGPoint(x: h.at.x, y: h.at.y - 3.5)); plus.addLine(to: CGPoint(x: h.at.x, y: h.at.y + 3.5))
            ctx.stroke(plus, with: .color(.black), lineWidth: 1.5)
        } else if tool == .pen, c.shape.count >= 3, !(c.shapeOpen && hoverPoint == 0), let k = hoverPoint, k < c.shape.count {
            let pt = CGPoint(x: c.shape[k].x * size.width, y: c.shape[k].y * size.height)
            let r = CGRect(x: pt.x - 7, y: pt.y - 7, width: 14, height: 14)
            ctx.fill(Path(ellipseIn: r), with: .color(.red.opacity(0.85)))
            var minus = Path(); minus.move(to: CGPoint(x: pt.x - 4, y: pt.y)); minus.addLine(to: CGPoint(x: pt.x + 4, y: pt.y))
            ctx.stroke(minus, with: .color(.white), lineWidth: 1.8)
        }
    }

    // MARK: transform box of several picked points

    /// Rotate zones: a square around each corner of the box (the handle's own square is covered by the scale layer).
    private func rotateCursorRects(_ c: Cut, _ size: CGSize, _ o: CGSize) -> [(CGRect, CutCursorKind)] {
        guard !handOn, picks.count >= 2, marquee == nil, let b = xformBox(c, size) else { return [] }
        let hs = xformHandles(b)
        return [0, 2, 4, 6].map { (CGRect(x: hs[$0].x + o.width - 22, y: hs[$0].y + o.height - 22, width: 44, height: 44), .rotate) }
    }

    /// Resize arrows on the 8 handles (the corner ones slanted, the side ones straight).
    private func scaleCursorRects(_ c: Cut, _ size: CGSize, _ o: CGSize) -> [(CGRect, CutCursorKind)] {
        guard !handOn, picks.count >= 2, marquee == nil, let b = xformBox(c, size) else { return [] }
        let kinds: [CutCursorKind] = [.nwse, .ud, .nesw, .lr, .nwse, .ud, .nesw, .lr]
        return xformHandles(b).enumerated().map { (CGRect(x: $0.element.x + o.width - 7, y: $0.element.y + o.height - 7, width: 14, height: 14), kinds[$0.offset]) }
    }

    /// The box (in the editor's pixels) around the picked points' anchors; nil when it is flat.
    private func xformBox(_ c: Cut, _ size: CGSize) -> CGRect? {
        let pts = picks.filter { $0 < c.shape.count }.map { CGPoint(x: c.shape[$0].x * size.width, y: c.shape[$0].y * size.height) }
        guard pts.count >= 2 else { return nil }
        let x0 = pts.map(\.x).min()!, x1 = pts.map(\.x).max()!, y0 = pts.map(\.y).min()!, y1 = pts.map(\.y).max()!
        return CGRect(x: x0, y: y0, width: max(1, x1 - x0), height: max(1, y1 - y0))
    }

    /// The 8 handles: 0 top-left, 1 top, 2 top-right, 3 right, 4 bottom-right, 5 bottom, 6 bottom-left, 7 left.
    private func xformHandles(_ b: CGRect) -> [CGPoint] {
        [CGPoint(x: b.minX, y: b.minY), CGPoint(x: b.midX, y: b.minY), CGPoint(x: b.maxX, y: b.minY), CGPoint(x: b.maxX, y: b.midY),
         CGPoint(x: b.maxX, y: b.maxY), CGPoint(x: b.midX, y: b.maxY), CGPoint(x: b.minX, y: b.maxY), CGPoint(x: b.minX, y: b.midY)]
    }

    private func xformHit(_ c: Cut, _ at: CGPoint, _ size: CGSize) -> Drag? {
        guard let b = xformBox(c, size) else { return nil }
        let hs = xformHandles(b)
        for (i, h) in hs.enumerated() where hypot(h.x - at.x, h.y - at.y) <= 7 { return .scale(i) }
        for i in [0, 2, 4, 6] {                    // just outside a corner: rotate
            let d = hypot(hs[i].x - at.x, hs[i].y - at.y)
            if d > 7, d <= 22, !b.insetBy(dx: -1, dy: -1).contains(at) { return .rotate }
        }
        return nil
    }

    /// Scales or rotates the picked points (and their handles) from the start state `s`.
    private func applyXform(_ d: Drag, _ s: Cut, _ cut: inout Cut, _ from: CGPoint, _ to: CGPoint, _ size: CGSize) {
        guard s.shape.count == cut.shape.count, let b = xformBox(s, size) else { return }
        let shift = NSEvent.modifierFlags.contains(.shift), alt = NSEvent.modifierFlags.contains(.option)
        let hs = xformHandles(b)
        var map: (CGPoint) -> CGPoint
        switch d {
        case .scale(let h):
            let corner = h % 2 == 0
            let a = alt ? CGPoint(x: b.midX, y: b.midY) : hs[(h + 4) % 8]     // the opposite handle stays (⌥: the centre)
            let g = hs[h]
            var sx = 1.0, sy = 1.0
            if corner || h == 3 || h == 7 { let den = g.x - a.x; sx = abs(den) > 0.5 ? Double((to.x - a.x) / den) : 1 }
            if corner || h == 1 || h == 5 { let den = g.y - a.y; sy = abs(den) > 0.5 ? Double((to.y - a.y) / den) : 1 }
            if shift {
                let u = corner ? (abs(sx) > abs(sy) ? sx : sy) : (h == 1 || h == 5 ? sy : sx)
                sx = corner ? (sx < 0 ? -abs(u) : abs(u)) : u
                sy = corner ? (sy < 0 ? -abs(u) : abs(u)) : u
            }
            let ax = (h == 1 || h == 5) && !corner ? b.midX : a.x, ay = (h == 3 || h == 7) && !corner ? b.midY : a.y
            map = { p in CGPoint(x: ax + (p.x - ax) * sx, y: ay + (p.y - ay) * sy) }
        default:
            let c0 = CGPoint(x: b.midX, y: b.midY)
            var ang = atan2(to.y - c0.y, to.x - c0.x) - atan2(from.y - c0.y, from.x - c0.x)
            if shift { let st = Double.pi / 12; ang = (ang / st).rounded() * st }
            let co = cos(ang), si = sin(ang)
            map = { p in CGPoint(x: c0.x + (p.x - c0.x) * co - (p.y - c0.y) * si, y: c0.y + (p.x - c0.x) * si + (p.y - c0.y) * co) }
        }
        func conv(_ x: Double, _ y: Double) -> (Double, Double) {
            let q = map(CGPoint(x: x * size.width, y: y * size.height))
            return (min(1, max(0, Double(q.x / max(1, size.width)))), min(1, max(0, Double(q.y / max(1, size.height)))))
        }
        for i in picks where i < s.shape.count {
            var p = s.shape[i]
            (p.x, p.y) = conv(s.shape[i].x, s.shape[i].y)
            if let a = s.shape[i].ox, let bb = s.shape[i].oy { let r = conv(a, bb); p.ox = r.0; p.oy = r.1 }
            if let a = s.shape[i].ix, let bb = s.shape[i].iy { let r = conv(a, bb); p.ix = r.0; p.iy = r.1 }
            cut.shape[i] = p
        }
    }

    // MARK: view zoom and pan

    /// The pan kept so the picture covers the window (or stays inside it when zoomed out).
    private func clampPan(_ p: CGSize, _ box: CGSize) -> CGSize {
        // Zoomed in: the picture covers the window. Zoomed out (down to 50%): it stays inside the window.
        let dw = box.width - box.width * zoom, dh = box.height - box.height * zoom
        return CGSize(width: min(max(0, dw), max(min(0, dw), p.width)),
                      height: min(max(0, dh), max(min(0, dh), p.height)))
    }

    /// Zoom to `z` keeping the spot under `anchor` (a point of the visible window) where it is.
    private func setZoom(_ z: CGFloat, anchor: CGPoint, box: CGSize) {
        let nz = min(16, max(0.5, z))
        let cx = (anchor.x - pan.width) / zoom, cy = (anchor.y - pan.height) / zoom
        zoom = nz
        pan = clampPan(CGSize(width: anchor.x - cx * nz, height: anchor.y - cy * nz), box)
    }

    private func zoomBy(_ f: CGFloat) {
        guard boxSize.width > 0 else { return }
        setZoom(zoom * f, anchor: hoverBox ?? CGPoint(x: boxSize.width / 2, y: boxSize.height / 2), box: boxSize)
    }

    /// The mouse wheel turned zooms (around the pointer); two-finger scroll on a trackpad moves the view (⌥ or ⌘ + it zooms);
    /// the wheel pressed in (middle button) and dragged moves the view; ⌘ + drag also moves it.
    private func installMonitors() {
        monitors.remove()
        let scroll = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { e in
            guard let at = hoverBox, boxSize.width > 0, NSApp.keyWindow === model.control else { return e }
            let trackpad = e.hasPreciseScrollingDeltas || !e.phase.isEmpty || !e.momentumPhase.isEmpty
            if !trackpad || e.modifierFlags.contains(.option) || e.modifierFlags.contains(.command) {
                let d = trackpad ? e.scrollingDeltaY / 100 : e.scrollingDeltaY / 12
                setZoom(zoom * exp(d), anchor: at, box: boxSize)
            } else if abs(zoom - 1) > 0.001 {
                pan = clampPan(CGSize(width: pan.width + e.scrollingDeltaX, height: pan.height + e.scrollingDeltaY), boxSize)
            } else { return e }
            return nil
        }
        if let scroll = scroll { monitors.tokens.append(scroll) }
        let mid = NSEvent.addLocalMonitorForEvents(matching: [.otherMouseDown, .otherMouseDragged, .otherMouseUp]) { e in
            guard e.buttonNumber == 2 else { return e }
            switch e.type {
            case .otherMouseDown:
                guard hoverBox != nil, boxSize.width > 0, NSApp.keyWindow === model.control else { return e }
                midBase = pan; midMouse = NSEvent.mouseLocation; midOn = true
                return nil
            case .otherMouseDragged:
                guard midOn else { return e }
                let m = NSEvent.mouseLocation
                pan = clampPan(CGSize(width: midBase.width + (m.x - midMouse.x), height: midBase.height - (m.y - midMouse.y)), boxSize)
                return nil
            default:
                guard midOn else { return e }
                midOn = false
                return nil
            }
        }
        if let mid = mid { monitors.tokens.append(mid) }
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
        for k in picks.sorted() where k < c.shape.count {
            let p = c.shape[k]
            if let x = p.ox, let y = p.oy, near(x, y) { return .out(k) }
            if let x = p.ix, let y = p.iy, near(x, y) { return .inn(k) }
        }
        for i in c.shape.indices.reversed() where near(c.shape[i].x, c.shape[i].y) { return .point(i) }
        return nil
    }

    /// A point of a path other than the one being edited, under `at`: (path, point).
    private func otherPathPoint(at: CGPoint, _ size: CGSize) -> (Int, Int)? {
        guard let b = baseCut else { return nil }
        let cur = min(ap, b.pathCount - 1)
        for j in 0..<b.pathCount where j != cur {
            let pts = b.path(j).points
            for i in pts.indices.reversed() where hypot(pts[i].x * size.width - at.x, pts[i].y * size.height - at.y) <= 8 { return (j, i) }
        }
        return nil
    }

    /// The closed path (its index) whose inside is under `at`; the one being edited is looked at first.
    private func closedPathContaining(_ at: CGPoint, _ size: CGSize) -> Int? {
        guard let b = baseCut else { return nil }
        let cur = min(ap, b.pathCount - 1)
        for j in [cur] + (0..<b.pathCount).filter({ $0 != cur }) {
            let q = b.path(j)
            if !q.open, q.points.count >= 3, curve(q.points, size).contains(at) { return j }
        }
        return nil
    }

    private func change(_ v: DV, _ size: CGSize) {
        guard let c = cut else { return }
        if drag == nil, handOn || NSEvent.modifierFlags.contains(.command) {   // ⌘ + drag moves the view (Space plays here)
            model.cutEditorClickAt = Date()
            drag = .pan; panBase = pan; mouseBase = NSEvent.mouseLocation
        }
        if case .pan? = drag {
            let m = NSEvent.mouseLocation
            let box = CGSize(width: size.width / zoom, height: size.height / zoom)
            pan = clampPan(CGSize(width: panBase.width + (m.x - mouseBase.x), height: panBase.height - (m.y - mouseBase.y)), box)
            return
        }
        if drag == nil {
            model.cutEditorClickAt = Date()
            let shift = NSEvent.modifierFlags.contains(.shift)
            if tool == .pen, c.shapeOpen, c.shape.count >= 3,
               hypot(c.shape[0].x * size.width - v.startLocation.x, c.shape[0].y * size.height - v.startLocation.y) <= 8 {
                // The pen on the first point of an open path closes it (Illustrator). The path is a shape from now on.
                upd { $0.shapeOpen = false }
                pick(nil)
                drag = .idle
                model.notify(L("パスを閉じました。ペンで別の所をクリックすると、別のパスを描けます", "Path closed. Click elsewhere with the pen to draw another path"))
            } else if let h = (picks.count >= 2 ? xformHit(c, v.startLocation, size) : nil) ?? hit(c, v.startLocation, size) {
                drag = h
                if case .point(let i) = h {
                    if shift {
                        pick(i, add: true)          // Shift-click adds or takes away a point (Illustrator)
                        drag = .idle
                    } else if picks.contains(i) && picks.count > 1 {
                        drag = .points              // drag the whole selection; a plain click keeps only this one
                        tapReduce = i
                    } else {
                        pick(i)
                        if tool == .pen, c.isClosed || c.shapeOpen { penTap = i }   // a plain click with the pen deletes it
                    }
                }
            } else if let l = lineHit(at: v.startLocation, size) {
                // A click on the line adds a point there (pen or arrow); dragging it right away moves it.
                addPoint(l.seg, l.t)
                if let i = picked { drag = .point(i) }
            } else if let o = otherPathPoint(at: v.startLocation, size) {
                // A point of another path: that path becomes the one being edited, and the point is picked.
                ap = o.0
                pick(o.1)
                drag = .point(o.1)
            } else if let j = closedPathContaining(v.startLocation, size) {
                // Dragging inside a closed path moves that whole path (a plain click there does nothing).
                if j != ap { ap = j }
                if !shift { pick(nil) }
                drag = .shape
            } else if tool == .pen {
                let u = unit(v.startLocation, size)
                if c.shapeOpen {
                    upd { $0.shape.append(CutPoint(u.x, u.y)) }          // goes on with the open path
                } else if c.shape.isEmpty {
                    upd { $0.shape = [CutPoint(u.x, u.y)]; $0.shapeOpen = true }   // the first path starts open
                } else {
                    // The path being edited is closed: a new path starts here (open, until its first point is clicked).
                    model.updateCut(clipID: clipID, cutID: cutID) { $0.more.append(CutPath(points: [CutPoint(u.x, u.y)], open: true)) }
                    ap = (baseCut?.pathCount ?? 1) - 1
                }
                let i = (cut?.shape.count ?? 1) - 1
                pick(i)
                drag = .pen(i)
            } else {
                // Empty space with the arrow: a box that picks the points inside it (Shift adds).
                marqueeBase = shift ? picks : []
                if !shift { pick(nil) }
                drag = .marquee
            }
            start = cut
        }
        guard let d = drag, let s = start else { return }
        let dx = Double(v.translation.width / max(1, size.width)), dy = Double(v.translation.height / max(1, size.height))
        let u = unit(v.location, size)
        if case .idle = d { return }
        if case .marquee = d {
            let r = CGRect(x: min(v.startLocation.x, v.location.x), y: min(v.startLocation.y, v.location.y),
                           width: abs(v.translation.width), height: abs(v.translation.height))
            marquee = r
            var inBox = marqueeBase
            for (i, q) in s.shape.enumerated() where r.contains(CGPoint(x: q.x * size.width, y: q.y * size.height)) { inBox.insert(i) }
            if inBox != picks { picks = inBox; picked = inBox.sorted().last }
            return
        }
        upd { cut in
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
            case .scale, .rotate:
                applyXform(d, s, &cut, v.startLocation, v.location, size)
            case .points:
                guard s.shape.count == cut.shape.count else { return }
                let ids = picks.filter { $0 < s.shape.count }
                guard !ids.isEmpty else { return }
                var xs: [Double] = [], ys: [Double] = []
                for i in ids {
                    let p = s.shape[i]
                    xs.append(p.x); ys.append(p.y)
                    if let a = p.ox, let b = p.oy { xs.append(a); ys.append(b) }
                    if let a = p.ix, let b = p.iy { xs.append(a); ys.append(b) }
                }
                let mx = max(-(xs.min() ?? 0), min(1 - (xs.max() ?? 1), dx))
                let my = max(-(ys.min() ?? 0), min(1 - (ys.max() ?? 1), dy))
                for i in ids {
                    var p = s.shape[i]
                    p.x += mx; p.y += my
                    if let a = p.ox, let b = p.oy { p.ox = a + mx; p.oy = b + my }
                    if let a = p.ix, let b = p.iy { p.ix = a + mx; p.iy = b + my }
                    cut.shape[i] = p
                }
            case .shape:
                guard s.shape.count == cut.shape.count, !s.shape.isEmpty else { return }
                // Everything (points and handles) moves together, and stays inside the frame.
                var xs: [Double] = [], ys: [Double] = []
                for p in s.shape {
                    xs.append(p.x); ys.append(p.y)
                    if let a = p.ox, let b = p.oy { xs.append(a); ys.append(b) }
                    if let a = p.ix, let b = p.iy { xs.append(a); ys.append(b) }
                }
                let mx = max(-(xs.min() ?? 0), min(1 - (xs.max() ?? 1), dx))
                let my = max(-(ys.min() ?? 0), min(1 - (ys.max() ?? 1), dy))
                for i in s.shape.indices {
                    var p = s.shape[i]
                    p.x += mx; p.y += my
                    if let a = p.ox, let b = p.oy { p.ox = a + mx; p.oy = b + my }
                    if let a = p.ix, let b = p.iy { p.ix = a + mx; p.iy = b + my }
                    cut.shape[i] = p
                }
            case .marquee, .idle, .pan:
                return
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
        let ids = picks.sorted()
        guard !ids.isEmpty else { return }
        upd { cut in
            guard cut.shape.count >= 2 else { return }
            let n = cut.shape.count
            // All picked points go the way the first one needs: curves become corners, or corners become curves.
            let toCorner = ids.first.map { $0 < n && (cut.shape[$0].hasOut || cut.shape[$0].hasIn) } ?? false
            for i in ids where i < n {
                let p = cut.shape[i]
                if toCorner {
                    cut.shape[i].ox = nil; cut.shape[i].oy = nil; cut.shape[i].ix = nil; cut.shape[i].iy = nil
                } else {
                    // (an open path has no side before its first point or after its last one)
                    let a = cut.shapeOpen ? cut.shape[max(0, i - 1)] : cut.shape[(i + n - 1) % n]
                    let b = cut.shapeOpen ? cut.shape[min(n - 1, i + 1)] : cut.shape[(i + 1) % n]
                    let dx = (b.x - a.x) / 6, dy = (b.y - a.y) / 6
                    cut.shape[i].ox = p.x + dx; cut.shape[i].oy = p.y + dy
                    cut.shape[i].ix = p.x - dx; cut.shape[i].iy = p.y - dy
                }
            }
        }
    }

    private func deletePoint() {
        let ids = picks.sorted(by: >)
        guard !ids.isEmpty else { return }
        pick(nil)
        let i0 = ap
        var gone = false
        model.updateCut(clipID: clipID, cutID: cutID) { full in
            let k = min(i0, full.pathCount - 1)
            var q = full.path(k)
            for i in ids where i < q.points.count { q.points.remove(at: i) }
            if !q.open && q.points.count < 3 { q.points = []; gone = true }   // fewer than 3 points is no closed path
            if q.open && q.points.isEmpty { gone = true }
            full.setPath(k, q)
            full.normalizePaths()
        }
        if gone { ap = 0; model.notify(L("点が足りなくなったので、そのパスは消えました（⌘Z で戻せます）", "Not enough points left: that path is gone (⌘Z brings it back)")) }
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


/// The event monitors of one editor (removed when it goes away).
final class CutViewMonitors {
    var tokens: [Any] = []
    func remove() { for t in tokens { NSEvent.removeMonitor(t) }; tokens = [] }
    deinit { remove() }
}


extension View {
    /// A double-click on this view, alongside its own click (the hand tool's double-click fits the view: the preview and the Cut editor).
    func onDoubleClick(perform: @escaping () -> Void) -> some View {
        simultaneousGesture(TapGesture(count: 2).onEnded { perform() })
    }
}


/// The pointer shapes of the Cut editor's transform box and hand tool.
enum CutCursorKind: Int { case lr, ud, nwse, nesw, rotate, hand }

/// Cursor rects laid over the editor (a view that takes no clicks), so the pointer changes by hovering alone.
struct CutCursorRects: NSViewRepresentable {
    let rects: [(CGRect, CutCursorKind)]

    func makeNSView(context: Context) -> RectsView { RectsView() }
    func updateNSView(_ v: RectsView, context: Context) { v.set(rects) }

    /// A symbol drawn as a pointer: white with a black edge, so it shows on any picture.
    static func symbolCursor(_ name: String) -> NSCursor {
        let size = NSSize(width: 22, height: 22)
        guard let sym = NSImage(systemSymbolName: name, accessibilityDescription: nil) else { return .crosshair }
        func tinted(_ c: NSColor) -> NSImage {
            sym.withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: 15, weight: .bold).applying(.init(paletteColors: [c]))) ?? sym
        }
        let white = tinted(.white), black = tinted(.black)
        let img = NSImage(size: size, flipped: false) { r in
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                black.draw(in: r.offsetBy(dx: dx, dy: dy).insetBy(dx: 2, dy: 2))
            }
            white.draw(in: r.insetBy(dx: 2, dy: 2))
            return true
        }
        return NSCursor(image: img, hotSpot: NSPoint(x: size.width / 2, y: size.height / 2))
    }

    static let cache: [CutCursorKind: NSCursor] = [
        .lr: .resizeLeftRight, .ud: .resizeUpDown, .hand: .openHand,
        .nwse: symbolCursor("arrow.up.left.and.arrow.down.right"),
        .nesw: symbolCursor("arrow.up.right.and.arrow.down.left"),
        .rotate: symbolCursor("arrow.clockwise"),
    ]

    final class RectsView: NSView {
        private var current: [(CGRect, CutCursorKind)] = []
        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        func set(_ r: [(CGRect, CutCursorKind)]) {
            guard r.count != current.count || zip(r, current).contains(where: { $0.0.0 != $0.1.0 || $0.0.1 != $0.1.1 }) else { return }
            current = r
            window?.invalidateCursorRects(for: self)
        }
        override func resetCursorRects() {
            for (r, k) in current {
                let q = r.intersection(bounds)
                if !q.isNull, !q.isEmpty, let c = CutCursorRects.cache[k] { addCursorRect(q, cursor: c) }
            }
        }
        override func viewDidMoveToWindow() { window?.invalidateCursorRects(for: self) }
    }
}

/// A row of small controls that wraps onto a second line when the panel is narrow (the Cut editor's toolbar), so no icon is cut off.
struct WrapRow: Layout {
    var spacing: CGFloat = 4
    private func rows(_ subviews: Subviews, width: CGFloat) -> (frames: [CGRect], size: CGSize) {
        var frames: [CGRect] = []
        var x: CGFloat = 0, y: CGFloat = 0, rowH: CGFloat = 0, maxW: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(.unspecified)
            if x > 0, x + s.width > width { x = 0; y += rowH + spacing; rowH = 0 }
            frames.append(CGRect(x: x, y: y, width: s.width, height: s.height))
            x += s.width + spacing; rowH = max(rowH, s.height); maxW = max(maxW, x - spacing)
        }
        return (frames, CGSize(width: maxW, height: y + rowH))
    }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        rows(subviews, width: proposal.width ?? .infinity).size
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let r = rows(subviews, width: bounds.width)
        for (v, f) in zip(subviews, r.frames) {
            v.place(at: CGPoint(x: bounds.minX + f.minX, y: bounds.minY + f.minY), proposal: .unspecified)
        }
    }
}
