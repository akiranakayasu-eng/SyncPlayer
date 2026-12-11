import SwiftUI
import AppKit

/// Which folds of Properties are open. Kept by the column that holds the panel (not by the panel), so they
/// stay as they are while another tab is shown.
struct PropertiesFolds: Equatable {
    var place = true
    var crop = false
    var mask = false
    var blend = false
    var warp = false
    var cut = false
}

/// Properties: the selected Layer's settings, or its Screen's.
struct PropertiesPanel: View {
    @ObservedObject var model: AppModel
    @Binding var folds: PropertiesFolds
    /// The tab inside Properties: 0 = Layer, 1 = Screen (kept per Mac).
    @AppStorage("ui.propTab") private var propTab = 0

    var body: some View {
        // Two tabs inside Properties (Akira 2026-12-06): what belongs to the selected Layer, and what
        // belongs to the Screen it is on (its name and Display, Edge Blend). The chosen tab is kept.
        // Vertical tabs at the left (Akira 2026-12-07): the two stacked, the chosen one in the select colour.
        HStack(alignment: .top, spacing: 8) {
            VerticalTabs(items: [(0, "Layer"), (1, "Screen")], selection: $propTab)
            VStack(alignment: .leading, spacing: FoldLayout.spacing) {
            if propTab == 1 {
                if model.selectedOutputConfig != nil {
                    screenSection
                } else {
                    Text(L("左の Screens で 1 つ選ぶと、ここで Edge Blend を調整できる", "Select a Screen at the left to adjust its Edge Blend here"))
                        .foregroundColor(.secondary)
                }
            } else if model.multipleLayersPicked {
                Text(L("\(model.layerPicks.count) 本のレイヤーを選んでいます。1 つだけ選ぶと、ここで調整できる", "\(model.layerPicks.count) layers are picked. Pick just one to adjust it here"))
                    .foregroundColor(.secondary)
            } else if model.selectedLayerIndex == nil {
                Text(L("左の Layers で 1 つ選ぶと、ここで位置・大きさ・切り取り・マスク・四隅を調整できる", "Select a layer at the left to adjust its transform, crop, mask and corner pin here"))
                    .foregroundColor(.secondary)
            } else {
                layerSection
            }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// The selected layer's mask is set but missing or unreadable.
    private var maskBroken: Bool {
        guard let p = model.selectedLayerIndex.flatMap({ model.editOutputs[$0.o].layers[$0.l].mask }) else { return false }
        return !FileManager.default.fileExists(atPath: p) || GPU.shared?.maskReady(p) == false
    }

    /// The selected Screen's own settings: what applies to the whole picture sent to its display.
    @ViewBuilder private var screenSection: some View {
        if let o = model.selectedOutputConfig {
            HStack(spacing: 8) {
                Image(systemName: "rectangle.on.rectangle")
                    .font(.system(size: 13, weight: .semibold))
                    .frame(minWidth: 26, minHeight: 26)
                    .background(RoundedRectangle(cornerRadius: 6).stroke(Color.secondary.opacity(0.6), lineWidth: 1))
                VStack(alignment: .leading, spacing: 0) {
                    Text(o.name).font(.system(size: 14, weight: .semibold)).lineLimit(1).truncationMode(.middle)
                    Text("Screen · Display \(o.screen + 1)").font(.caption).foregroundColor(.secondary)
                }
                Spacer(minLength: 0)
            }
            .padding(8)
            .background(RoundedRectangle(cornerRadius: 8).stroke(Color.secondary.opacity(0.4), lineWidth: 1))
            DisclosureGroup(isExpanded: $folds.blend) {
                VStack(alignment: .leading, spacing: 6) {
                    SliderRow(label: L("左", "Left"), value: model.outputBinding(\.blend.l, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                    SliderRow(label: L("右", "Right"), value: model.outputBinding(\.blend.r, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                    SliderRow(label: L("上", "Top"), value: model.outputBinding(\.blend.t, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                    SliderRow(label: L("下", "Bottom"), value: model.outputBinding(\.blend.b, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                    SliderRow(label: L("ガンマ", "Gamma"), value: model.outputBinding(\.blend.gamma, 2.2), range: 0.5...4, defaultValue: 2.2,
                              help: L("重なりの明るさの合い方。ふつうは 2.2", "How brightness matches in the overlap. Usually 2.2"))
                    Text(L("Screen の縁を暗くする（2 台のプロジェクターが重なる所）。Screen の幅（高さ）に対する割合で、この Screen のすべてのレイヤーに効く。レイヤーの縁をぼかすのは Crop の「ぼかし」。", "Darkens the Screen's edges where two projectors overlap, as a fraction of the Screen's width (height). Applies to every layer on this Screen. To soften a layer's edge, use Feather under Crop."))
                        .font(.caption).foregroundColor(.secondary)
                }
                .padding(.top, 4)
            } label: { FoldLabel(title: "Edge Blend", isOpen: $folds.blend, help: "blend") }
        }
    }

    /// Fit / Fill / Centre and the two flips of the selected layer (icons; one layer at a time).
    private var placeButtons: some View {
        HStack(spacing: 4) {
            IconButton("arrow.down.right.and.arrow.up.left", L("Fit: Screen に収まる最大の大きさにして中央へ", "Fit: the largest size that fits the Screen, centred")) { model.placeSelectedLayer(.fit) }
            IconButton("arrow.up.left.and.arrow.down.right", L("Fill: Screen を埋める大きさにして中央へ（はみ出しは切らない）", "Fill: size that covers the Screen, centred (nothing is cut)")) { model.placeSelectedLayer(.fill) }
            IconButton("scope", L("Centre: 中心を Screen の中心へ（大きさはそのまま）", "Centre: the layer's middle on the Screen's middle (size unchanged)")) { model.placeSelectedLayer(.centre) }
            Divider().frame(height: 14)
            IconButton("arrow.left.and.right.righttriangle.left.righttriangle.right", L("左右を反転（もう一度押すと戻る）", "Flip left-right (again to undo)")) { model.flipSelectedLayer(horizontal: true) }
            IconButton("arrow.up.and.down.righttriangle.up.righttriangle.down", L("上下を反転（もう一度押すと戻る）", "Flip top-bottom (again to undo)")) { model.flipSelectedLayer(horizontal: false) }
            Spacer()
        }
        .disabled(model.selectedLayerIndex == nil)
    }

    @ViewBuilder private var layerSection: some View {
        SelectedLayerHeader(model: model)
        Picker(L("映像", "Source"), selection: model.layerBinding(\.clipID, "")) {
            ForEach(model.show.clips) { c in Text(c.name).tag(c.id) }
        }
        SliderRow(label: L("不透明度", "Opacity"), value: model.layerBinding(\.opacity, 1), range: 0...1, defaultValue: 1, unit: ValueText.percent)

        // The Cut of the layer's footage (moved here from the Footage panel's tab; Akira 2026-12-04).
        ThinLine()
        DisclosureGroup(isExpanded: $folds.cut) {
            if let i = model.selectedLayerIndex, let clip = model.show.clip(model.editOutputs[i.o].layers[i.l].clipID) {
                CutsSection(model: model, layerID: model.editOutputs[i.o].layers[i.l].id, clipID: clip.id, path: clip.path)
                    .padding(.top, 4)
            } else {
                Text(L("このレイヤーには映像がありません", "This layer has no footage")).font(.caption).foregroundColor(.secondary)
            }
        } label: { FoldLabel(title: "Slice", isOpen: $folds.cut) }

        ThinLine()
        DisclosureGroup(isExpanded: $folds.place) {
            VStack(alignment: .leading, spacing: 6) {
                SliderRow(label: L("横の位置", "Position X"), value: model.lookBinding(\.posX, 0), range: -1...1, defaultValue: 0, unit: ValueText.signedPercent,
                          help: L("Screen の幅に対する割合。＋で右へ", "Fraction of the Screen's width. + is right"))
                SliderRow(label: L("縦の位置", "Position Y"), value: model.lookBinding(\.posY, 0), range: -1...1, defaultValue: 0, unit: ValueText.signedPercent,
                          help: L("Screen の高さに対する割合。＋で上へ", "Fraction of the Screen's height. + is up"))
                SliderRow(label: L("大きさ", "Scale"), value: model.lookBinding(\.scale, 1), range: 0.1...4, defaultValue: 1, unit: ValueText.percent,
                          help: L("レイヤーを四隅の真ん中を中心に大きく・小さく（Screen に映る大きさが変わる）。Slice の編集窓の「表示 ％」は編集窓の見え方だけで、これとは別", "Scales the layer about the middle of its corners (changes its size on the Screens). The Slice editor's \"View %\" only changes how that window is viewed and is separate from this"))
                SliderRow(label: L("回転", "Rotation"), value: model.lookBinding(\.rotation, 0), range: -180...180, defaultValue: 0, unit: ValueText.degrees)
                placeButtons
                Button(L("位置・大きさ・回転を戻す（0）", "Reset Transform (0)")) {
                    guard var s = model.selectedLook else { return }
                    s.resetTransform(); model.updateLook(s)
                }
                Text(L("レイヤーを四隅・曲面ごと Screen の上で動かす（After Effects と同じ）。はみ出しは Screen の端でだけ切れる。", "Moves the whole layer, corners and mesh included, on the Screen (as in After Effects). Only the Screen's edge cuts it."))
                    .font(.caption).foregroundColor(.secondary)
            }
            .padding(.top, 4)
        } label: { FoldLabel(title: "Transform", isOpen: $folds.place, help: "place") }

        ThinLine()
        DisclosureGroup(isExpanded: $folds.crop) {
            VStack(alignment: .leading, spacing: 6) {
                SliderRow(label: L("左", "Left"), value: model.lookBinding(\.cropL, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                SliderRow(label: L("右", "Right"), value: model.lookBinding(\.cropR, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                SliderRow(label: L("上", "Top"), value: model.lookBinding(\.cropT, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                SliderRow(label: L("下", "Bottom"), value: model.lookBinding(\.cropB, 0), range: 0...0.5, defaultValue: 0, unit: ValueText.percent)
                SliderRow(label: L("ぼかし", "Feather"), value: model.lookBinding(\.feather, 0), range: 0...0.25, defaultValue: 0, unit: ValueText.percent,
                          help: L("素材の縁（切り取ったときは切った縁）を、素材の大きさに対するこの割合でやわらげる", "Softens the clip's edge (the cropped edge when cropped) over this fraction of the clip"))
                Text(L("素材の縁を切る・ぼかす。素材の大きさに対する割合。", "Cuts and softens the clip's edges, as a fraction of the clip."))
                    .font(.caption).foregroundColor(.secondary)
            }
            .padding(.top, 4)
        } label: { FoldLabel(title: "Crop", isOpen: $folds.crop, help: "crop") }
        .onChange(of: folds.crop) { model.cropOpen = $0 }
        .onAppear { model.cropOpen = folds.crop }
        .onDisappear { model.cropOpen = false }

        ThinLine()
        DisclosureGroup(isExpanded: $folds.mask) {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Button(L("画像を選ぶ…", "Choose Image…")) { model.pickMask() }
                    Button(L("外す", "Remove")) { model.layerBinding(\.mask, nil as String?).wrappedValue = nil }
                        .disabled(model.selectedLayerIndex.map { model.editOutputs[$0.o].layers[$0.l].mask == nil } ?? true)
                }
                let maskPath = model.selectedLayerIndex.flatMap { model.editOutputs[$0.o].layers[$0.l].mask }
                let maskOK = maskPath.map { FileManager.default.fileExists(atPath: $0) && GPU.shared?.maskReady($0) != false } ?? true
                Text(maskPath.map { ($0 as NSString).lastPathComponent + (maskOK ? "" : L("（見つからない・読めない）", " (missing or unreadable)")) } ?? L("なし", "None"))
                    .font(.caption).foregroundColor(maskOK ? .secondary : .red)
                Toggle(L("白黒を入れ替える", "Invert"), isOn: model.layerBinding(\.maskInvert, false))
                Text(L("白は見え、黒は隠れる（灰色は半分）。画像は映像の枠全体に重なり、レイヤーといっしょに動く。映像と同じ縦横比の画像にする。", "White shows, black hides (grey is half). The image covers the whole clip and moves with the layer. Use the clip's aspect ratio."))
                    .font(.caption).foregroundColor(.secondary)
            }
            .padding(.top, 4)
        } label: { FoldLabel(title: "Mask", isOpen: $folds.mask, warn: maskBroken, help: "mask") }

        ThinLine()
        DisclosureGroup(isExpanded: $folds.warp) {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Button(model.editMode == .corners ? L("四隅の編集を終える", "Done") : L("四隅を動かす（E）", "Corner Pin (E)")) { model.toggleEdit(.corners) }
                    Button(model.editMode == .bezier ? L("曲面の編集を終える", "Done") : L("曲面メッシュ（W）", "Mesh (W)")) { model.toggleEdit(.bezier) }
                }
                Stepper(L("メッシュの点 \(model.selectedLook?.meshCols ?? 4)×\(model.selectedLook?.meshRows ?? 4)", "Mesh Points \(model.selectedLook?.meshCols ?? 4)×\(model.selectedLook?.meshRows ?? 4)"),
                        onIncrement: { meshSize(+1) }, onDecrement: { meshSize(-1) })
                HStack {
                    Button(L("四隅を戻す", "Reset Corners")) { guard var s = model.selectedLook else { return }; s.resetCorners(); model.updateLook(s) }
                    Button(L("ハンドルを戻す", "Reset Handles")) { guard var s = model.selectedLook else { return }; s.resetMeshTangents(); model.updateLook(s) }
                    Button(L("メッシュを戻す", "Reset Mesh")) { guard var s = model.selectedLook else { return }; s.resetMesh(); model.updateLook(s) }
                }
                Toggle(L("メッシュを Slice の形に合わせる", "Mesh Follows the Slice's Shape"),
                       isOn: Binding(get: { model.selectedLook?.meshFitOn ?? false }, set: { model.setMeshFit($0) }))
                    .disabled(model.selectedLayerShapeCut == nil && !(model.selectedLook?.meshFitOn ?? false))
                    .help(L("形（多角形・ベジェ）を描いた Slice のレイヤーで使える。メッシュの外側の点が形の輪郭に並び、点を動かすと形ごと曲がる。切り替えるとメッシュの動かした分は戻る", "For a layer whose Slice has an outline. The mesh's edge points sit on the outline; moving a point bends the shape with it. Switching resets the mesh's moves"))
                if let look = model.selectedLook, look.meshFitOn, let cut = model.selectedLayerShapeCut,
                   MeshFit.trouble(cut, nodes: look.meshFit, cols: look.meshCols, rows: look.meshRows) > 0 {
                    Text(L("⚠︎ この形は凹みが深く、点が輪郭の外に出たり、メッシュが折れたりします（4 辺の格子で 1 つの形を覆う方式の限界）。点の数を減らす・凹みを浅くする・Slice を 2 つのレイヤーに分けると直ります。", "⚠︎ This shape's notch is too deep: points land outside the outline or the mesh folds (a limit of covering one shape with a four-sided lattice). Use fewer points, a shallower notch, or split it over two layers."))
                        .font(.caption).foregroundColor(.orange)
                }
                Toggle(L("確認用の格子（G）", "Grid (G)"), isOn: model.lookBinding(\.showGrid, false))
                Text(L("レイヤーの 4 つの角と曲面の点を、Screen の上で動かす。点はプレビューか Screen の窓でドラッグ。Tab で次の点、矢印で 1 px（shift で 10 px）。", "Moves the layer's corners and mesh points on the Screen. Drag points in the preview or a screen. Tab: next point, arrows: 1 px (shift: 10 px)."))
                    .font(.caption).foregroundColor(.secondary)
            }
            .padding(.top, 4)
        } label: { FoldLabel(title: "Corner Pin & Mesh", isOpen: $folds.warp, help: "warp") }
        .id("warp")
    }

    private func meshSize(_ d: Int) {
        guard var s = model.selectedLook else { return }
        let n = min(8, max(2, s.meshCols + d))
        guard n != s.meshCols || s.meshRows != n else { return }
        s.setMeshSize(n)
        model.updateLook(s)
    }
}
