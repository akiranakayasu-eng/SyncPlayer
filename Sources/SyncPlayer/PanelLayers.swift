import SwiftUI
import AppKit
import UniformTypeIdentifiers

/// The Layers of the selected Screen: the list, its buttons and the selected layer's movie.
struct LayersPanel: View, SidebarListSizing {
    @ObservedObject var model: AppModel
    @Binding var ui: SidebarUI
    @AppStorage("ui.h.layers") private var hLayers: Double = 0

    @FocusState private var renameFocused: Bool

    /// Footage as a list or as icons (thumbnails), and the thumbnail size (pt); kept per Mac (Akira 2026-12-07).
    /// A small thumbnail in each Layers row (Akira 2026-12-07); the rows are 32 pt with it, 28 pt without.
    @AppStorage("ui.layers.thumb") private var layerThumbs = true

    @AppStorage("ui.layers.thumbSize") private var layerThumbSize = LayerThumbs.defaultSize

    var body: some View {
            FoldSection("Layers", key: "layers", help: "layers", seatTag: model) {
            // Column names: click Name or Duration to sort what the list shows, like Finder's list
            // view (Akira 2026-11-26). The front and back do not change (Akira 2026-11-30).
            layersHeader
            ScrollViewReader { proxy in
            List {
                // Numbered from the front (1 = frontmost, like After Effects). Drag a row to change
                // the order, like the tracks in Premiere.
                ForEach(model.layerRows) { row in
                    switch row {
                    case .folder(let f, let n, let hidden): layerFolderRow(f, count: n, allHidden: hidden)
                    case .layer(let l, let inFolder): layerRowView(l, inFolder: inFolder)
                    }
                }
                // The end of the list: drop here to put a layer at the very back, outside any folder.
                // A click on the empty part clears the selection (Akira 2026-12-05).
                Color.clear.frame(maxWidth: .infinity, minHeight: emptyRowHeight(listHeight: listH(hLayers, model.layerRows.count, max: 12, row: LayerThumbs.rowHeight(layerThumbs, size: layerThumbSize)), rows: model.layerRows.count, row: LayerThumbs.rowHeight(layerThumbs, size: layerThumbSize))).contentShape(Rectangle()).listRowSeparator(.hidden)
                    .onTapGesture { model.deselectLayers() }
                    // Drag from the empty part: a box that picks the rows it touches (⇧ / ⌘ add to the picked ones).
                    .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                        .onChanged { g in model.bandSelect(layers: true, rect: CGRect(origin: CGPoint(x: min(g.startLocation.x, g.location.x), y: min(g.startLocation.y, g.location.y)), size: CGSize(width: abs(g.location.x - g.startLocation.x), height: abs(g.location.y - g.startLocation.y))), started: false) }
                        .onEnded { _ in model.bandEnd() })
                    .onDrop(of: [.utf8PlainText], delegate: LayersEndDrop(model: model))
            }
            .onPreferenceChange(LayerRowFramesKey.self) { model.layerRowFrames = $0 }
            .onPreferenceChange(DurationEdgeKey.self) { if ui.layersEdge != $0 { ui.layersEdge = $0 } }
            .overlay(BandBox(model: model, layers: true))
            .frame(height: listH(hLayers, model.layerRows.count, max: 12, row: LayerThumbs.rowHeight(layerThumbs, size: layerThumbSize)))
            .scrollContentBackground(.hidden)
            .scrollIndicators(.hidden)   // a scroller narrowed one list only and moved its Duration column (Akira 2026-12-06)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
            // Keep the row picked with ↑ ↓ in view.
            .onChange(of: model.selectedLayer) { id in if let id { proxy.scrollTo(id) } }
            .onChange(of: model.layerRenameRequest) { startRenameFromKey($0) }
            }
            // One row of small icon buttons under the list, like the + − bar under macOS lists.
            ListBar {
                IconButton("plus", L("レイヤーを足す", "Add a layer")) { model.addLayer() }
                IconButton("folder.badge.plus", L("フォルダを作る（選んだレイヤーはその中へ）。レイヤーの行をドラッグして入れる。Footage のフォルダとは別", "New folder (picked layers go in). Drag layer rows onto it. Separate from the Footage folders")) {
                    let picks = model.layerPicks.isEmpty ? Set([model.selectedLayer].compactMap { $0 }) : model.layerPicks
                    ui.folderRenaming = model.newLayerFolder(with: picks); ui.folderText = L("新しいフォルダ", "New Folder")
                }
                IconButton("minus", L("選んだレイヤーを消す", "Delete the selected layer")) { model.removeLayer() }
                Divider().frame(height: 14)
                IconButton("arrow.up", L("選んだレイヤーを手前へ（ドラッグでも入れ替えられる）", "Bring the selected layer forward (or drag)")) { model.moveLayer(1) }
                IconButton("arrow.down", L("選んだレイヤーを奥へ", "Send the selected layer backward")) { model.moveLayer(-1) }
                Divider().frame(height: 14)
                IconButton(layerThumbs ? "photo.fill" : "photo", layerThumbs ? L("行のサムネイルを隠す", "Hide the row thumbnails") : L("行にサムネイルを出す", "Show a thumbnail in each row")) { layerThumbs.toggle() }
                if layerThumbs {
                    Slider(value: $layerThumbSize, in: LayerThumbs.sizeRange)
                        .controlSize(.mini).frame(width: 70)
                        .help(L("サムネイルの大きさ（\(Int(LayerThumbs.sizeRange.lowerBound))〜\(Int(LayerThumbs.sizeRange.upperBound)) pt）。ダブルクリックで元に戻す", "Thumbnail size (\(Int(LayerThumbs.sizeRange.lowerBound))–\(Int(LayerThumbs.sizeRange.upperBound)) pt). Double-click to reset"))
                        .simultaneousGesture(TapGesture(count: 2).onEnded { layerThumbSize = LayerThumbs.defaultSize })
                }
            }

            HeightHandle(height: $hLayers, auto: listHeight(model.layerRows.count, max: 12, row: LayerThumbs.rowHeight(layerThumbs, size: layerThumbSize)))
            // The selected layer's movie, as under Footage (Akira 2026-11-26).
            if let i = model.selectedLayerIndex, model.show.clip(model.editOutputs[i.o].layers[i.l].clipID) != nil {
                ClipDetails(model: model, id: model.editOutputs[i.o].layers[i.l].clipID, clipPreviewSound: $ui.clipPreviewSound)
            }
            }
    }

    private func finishLayerRename(_ id: String) {
        let t = ui.renameText.trimmingCharacters(in: .whitespaces)
        ui.renamingLayer = nil
        for o in model.editOutputs.indices {
            if let i = model.editOutputs[o].layers.firstIndex(where: { $0.id == id }) {
                let v: String? = t.isEmpty ? nil : t
                if model.editOutputs[o].layers[i].name != v { model.editOutputs[o].layers[i].name = v }
            }
        }
        DispatchQueue.main.async { NSApp.keyWindow?.makeFirstResponder(nil) }
    }

    // MARK: picking rows and the right-click menus

    // No # column: the numbers are not shown (Akira 2026-12-04). The order is still front-to-back.
    /// Return on the picked layer (from the key handler) opens the name field in its row.
    private func startRenameFromKey(_ id: String?) {
        guard let id, let l = model.layersInListOrder.first(where: { $0.id == id }) else { return }
        ui.renameText = l.name ?? ""; ui.renamingLayer = id
        model.layerRenameRequest = nil
    }

    private func clickLayer(_ id: String) {
        if Date().timeIntervalSince(model.lastEyeAt) < 0.4 { return }   // a press on the eye column does not select the row
        let order = model.layersInListOrder.map(\.id)
        model.layerListActive = true
        model.clickLayerRow(id, order: order)
        model.deleteTarget = { [weak m = model] in m?.removeLayer() }
        model.arrowTarget = { [weak m = model] d in m?.stepLayerRow(d) }
    }

    /// A right-click on a row that is not among the picked ones acts on that row only (like Finder).
    private func layerTarget(_ id: String) {
        if !model.layerPicks.contains(id) { model.layerPicks = []; model.selectedLayer = id }
    }

    /// The layer's row is the selected one (or one of the picked ones).
    private func layerRowSelected(_ id: String) -> Bool {
        model.layerPicks.isEmpty ? model.selectedLayer == id : model.layerPicks.contains(id)
    }

    @ViewBuilder private func layerMenu(_ l: Layer) -> some View {
        let many = model.layerPicks.contains(l.id) && model.layerPicks.count > 1
        if l.folder != nil {
            Button(L("フォルダから出す", "Take Out of Folder")) { layerTarget(l.id); model.moveLayers(model.layerPicks.isEmpty ? [l.id] : model.layerPicks, toFolder: nil) }
        }
        if let folders = model.selectedOutputConfig?.layerFolders, !folders.isEmpty {
            Menu(L("フォルダへ入れる", "Move to Folder")) {
                ForEach(folders) { f in
                    Button(f.name) { layerTarget(l.id); model.moveLayers(model.layerPicks.isEmpty ? [l.id] : model.layerPicks, toFolder: f.id) }
                }
                Divider()
                Button(L("フォルダから出す", "Take Out of Folder")) { layerTarget(l.id); model.moveLayers(model.layerPicks.isEmpty ? [l.id] : model.layerPicks, toFolder: nil) }
            }
        }
        if !many {
            Button(L("名前を変える", "Rename")) { layerTarget(l.id); ui.renameText = l.name ?? ""; ui.renamingLayer = l.id }
            Button(L("このレイヤーだけ映像を替える…", "Replace Clip in This Layer Only…")) { layerTarget(l.id); ui.replaceFor = l.id }   // select the layer first, so Properties shows the layer that is being changed
            Button(L("ソースの場所を Finder で開く", "Reveal Source in Finder")) { model.revealClip(l.clipID) }
            Button { model.toggleLoopToClip(l.clipID) } label: {
                let t = L("ループの長さをこの映像に合わせる", "Loop to This Clip's Length")
                if model.show.loopClip == l.clipID { Label(t, systemImage: "checkmark") } else { Text(t) }
            }
                .disabled(!model.isMaster && model.show.loopClip != l.clipID)   // turning it off always works
            Button(l.visible ? L("隠す", "Hide") : L("見せる", "Show")) { model.visibleBinding(l.id).wrappedValue.toggle() }
            Button(L("複製", "Duplicate")) { layerTarget(l.id); model.duplicateLayer() }
            // The mesh follows the Cut's outline (the same switch as Corner Pin & Mesh); greyed with no outline to follow.
            Button { layerTarget(l.id); model.setMeshFit(!l.look.meshFitOn) } label: {
                let t = L("メッシュを Slice の形に合わせる", "Mesh Follows the Slice's Shape")
                if l.look.meshFitOn { Label(t, systemImage: "checkmark") } else { Text(t) }
            }
            .disabled(!l.look.meshFitOn && !(model.show.cut(of: l).map { !$0.closedPaths.isEmpty && !$0.invert } ?? false))
            Divider()
            Button(L("手前へ", "Bring Forward")) { layerTarget(l.id); model.moveLayer(1) }
            Button(L("奥へ", "Send Backward")) { layerTarget(l.id); model.moveLayer(-1) }
            Button(L("最前面へ", "Bring to Front")) { layerTarget(l.id); model.orderLayers(toFront: true) }
            Button(L("最背面へ", "Send to Back")) { layerTarget(l.id); model.orderLayers(toFront: false) }
            Divider()
            Button(L("反転（左右）", "Flip Horizontal")) { layerTarget(l.id); model.flipSelectedLayer(horizontal: true) }
            Button(L("反転（上下）", "Flip Vertical")) { layerTarget(l.id); model.flipSelectedLayer(horizontal: false) }
            Divider()
        }
        if many {
            Menu(L("Screen に対して均等配置（縦横比を保つ）", "Distribute Evenly on Screen (keep aspect)")) {
                Button(L("水平に均等", "Horizontally")) { model.distributeOnScreen(.horizontal) }
                Button(L("垂直に均等", "Vertically")) { model.distributeOnScreen(.vertical) }
                Button(L("格子に均等（自動）", "Grid (auto)")) { model.distributeOnScreen(.grid(cols: Int(ceil(sqrt(Double(model.layerPicks.count)))))) }
            }
            Divider()
        }
        Button(many ? L("レイヤー \(model.layerPicks.count) つを消す…", "Delete \(model.layerPicks.count) Layers…") : L("レイヤーを消す…", "Delete Layer…"), role: .destructive) {
            layerTarget(l.id); model.removeLayer()
        }
    }

    /// "Replace Clip": the clip list, and beside it a small silent preview of the clip under the pointer.
    @ViewBuilder private func replacePopover(_ l: Layer) -> some View {
        HStack(alignment: .top, spacing: 10) {
            ScrollView {
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(model.show.clips) { c in
                        Button {
                            ui.replaceFor = nil; ui.replaceHover = nil
                            model.setLayerClip(l.id, c.id)
                        } label: {
                            HStack(spacing: 6) {
                                Image(systemName: "checkmark").opacity(c.id == l.clipID ? 1 : 0)
                                Text(c.name).lineLimit(1)
                                Spacer(minLength: 0)
                            }
                            .padding(.vertical, 3).padding(.horizontal, 6)
                            .background(ui.replaceHover == c.id ? Color.accentColor.opacity(0.25) : Color.clear)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .onHover { h in if h { ui.replaceHover = c.id } else if ui.replaceHover == c.id { ui.replaceHover = nil } }
                    }
                    Divider().padding(.vertical, 2)
                    Button(L("ファイルから選ぶ…", "Choose a File…")) { ui.replaceFor = nil; ui.replaceHover = nil; model.addClipsForLayer(l.id) }
                        .buttonStyle(.plain).padding(.horizontal, 6)
                }
            }
            .frame(width: 200, height: min(CGFloat(model.show.clips.count) * 24 + 40, 320))
            ZStack {
                Color.black
                if let id = ui.replaceHover, let c = model.show.clip(id) {
                    ClipHoverPreview(path: c.path).id(c.path)
                } else {
                    Text(L("映像に重ねると、ここに小さく再生", "Point at a clip to preview it here")).font(.caption).foregroundColor(.secondary)
                }
            }
            .frame(width: 224, height: 126)
        }
        .padding(10)
    }

    /// One layer's row of the Layers list.
    @ViewBuilder private func layerRowView(_ l: Layer, inFolder: Bool) -> some View {
                    HStack(spacing: 8) {   // spelled out: the column header above uses the same gap
                        // The layer's place from the front, kept with it when the view is sorted.
                        // An eye, like Adobe's layer panels (Akira 2026-11-25).
                        let vis = model.visibleBinding(l.id)
                        // Press to toggle; keep pressed and drag over other rows to give them the same state
                        // (like After Effects' eye column; Akira 2026-12-05).
                        Image(systemName: vis.wrappedValue ? "eye" : "eye.slash")
                            .foregroundColor(vis.wrappedValue ? .primary : .secondary)
                            .frame(width: 18, height: 22)
                            .contentShape(Rectangle())
                            .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .global)
                                .onChanged { g in
                                    model.lastEyeAt = Date()
                                    // ⌥ on the first touch: solo this layer (After Effects), no drag-to-set.
                                    if model.eyeDragTarget == nil, !model.eyeSolo, NSEvent.modifierFlags.contains(.option) {
                                        model.eyeSolo = true; model.toggleSolo(l.id)
                                    }
                                    if model.eyeSolo { return }
                                    if model.eyeDragTarget == nil { model.eyeDragTarget = !vis.wrappedValue }
                                    model.setLayerVisible(atGlobalY: g.location.y, to: model.eyeDragTarget ?? true, fallback: l.id)
                                }
                                .onEnded { _ in model.lastEyeAt = Date(); model.eyeDragTarget = nil; model.eyeSolo = false })
                            .help(vis.wrappedValue ? L("見えている（押すと隠す。押したまま縦になぞると、通った行も同じに切り替わる。⌥ を押しながら押すと、このレイヤーだけ見せる）", "Visible (click to hide; drag down or up to set the rows you pass over the same; ⌥-click shows only this layer)") : L("隠している（押すと見せる。押したまま縦になぞると、通った行も同じに切り替わる）", "Hidden (click to show; drag down or up to set the rows you pass over the same)"))
                        // The Layer's sound on / off, next to the eye (After Effects' audio column; Akira 2026-12-07). The same
                        // state as that movie's row in the Audio panel.
                        let soundOn = model.layerSoundOn(l)
                        Button { model.toggleLayerSound(l.id) } label: {
                            Image(systemName: soundOn ? "speaker.wave.2" : "speaker.slash")
                                .foregroundColor(soundOn ? .primary : .secondary)
                                .frame(width: 18, height: 22)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .help(soundOn ? L("音が出る（押すと消す。Audio の欄と同じ状態。同じ映像のレイヤーは 1 つの音を共有する）", "Sound on (click to mute; the same state as the Audio panel. Layers of the same movie share one sound)")
                                      : L("音は出ない（押すと出す。Seat の音も入る）", "Sound off (click to turn on; the seat's sound is switched on too)"))
                        lockButton(l)
                        // Inside a folder the name is indented; the eye stays in the one column at the left edge.
                        if inFolder { Color.clear.frame(width: 16, height: 1) }
                        if layerThumbs { layerThumb(l) }
                        // The layer's own name: double-click to type it (empty = the movie's name).
                        if ui.renamingLayer == l.id {
                            TextField(model.clipName(l.clipID), text: $ui.renameText)
                                .renameFieldStyle()
                                .focused($renameFocused)
                                .onSubmit { finishLayerRename(l.id) }
                                .onExitCommand { ui.renamingLayer = nil }
                                .onChange(of: renameFocused) { f in if !f && ui.renamingLayer == l.id { if FieldEsc.recent { ui.renamingLayer = nil } else { finishLayerRename(l.id) } } }
                                .onAppear { renameFocused = true }
                        } else {
                            Text(l.name ?? model.clipName(l.clipID))
                                .lineLimit(1).truncationMode(.middle)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .contentShape(Rectangle())
                                // An open hand over the Name, where the row can be grabbed.
                                .background(model.layerViewSort == nil ? CursorArea(cursor: .openHand).allowsHitTesting(false) : nil)
                                .onDrag {
                                    model.draggingLayer = l.id
                                    return NSItemProvider(object: (LayerDrag.prefix + l.id) as NSString)
                                }
                                .onTapGesture(count: 2) { ui.renameText = l.name ?? ""; ui.renamingLayer = l.id }
                                .simultaneousGesture(TapGesture().onEnded { clickLayer(l.id) })
                                .help(L("ダブルクリックで名前を付ける（空にすると映像の名前に戻る）", "Double-click to name (empty = the clip's name)"))
                        }
                        Spacer(minLength: 2)
                        // A layer that shows a Cut says so (the picture is only that part of the movie).
                        if let k = model.show.cut(of: l) {
                            // On the selected (orange) row the text takes the row's own light colour: the accent
                            // colour would be orange on orange.
                            Text("✂").font(.caption).help(L("このレイヤーは Slice（映像の一部分）を出しています", "This layer shows a Slice (a part of the movie)"))
                                .foregroundColor(layerRowSelected(l.id) ? Color(nsColor: UIColors.selectText) : .accentColor)
                                .lineLimit(1).truncationMode(.middle)
                        }
                        // A named layer also shows its movie (the movie is changed from the right-click menu).
                        if l.name != nil {
                            Text(model.clipName(l.clipID)).font(.caption)
                                .foregroundColor(layerRowSelected(l.id) ? Color(nsColor: UIColors.selectText) : .secondary)
                                .lineLimit(1).truncationMode(.middle)
                        }
                        LengthText(seconds: model.clipLength(l.clipID), loop: model.show.loopClip == l.clipID, selected: layerRowSelected(l.id))
                    }
                    .tag(Optional(l.id))
                    .background(ListMark(kind: .layers))
                    .selectedRow(model.layerPicks.isEmpty ? model.selectedLayer == l.id : model.layerPicks.contains(l.id)) { clickLayer(l.id) }
                    .contextMenu { layerMenu(l) }
                    .popover(isPresented: Binding(get: { ui.replaceFor == l.id }, set: { if !$0 { ui.replaceFor = nil; ui.replaceHover = nil } }), arrowEdge: .trailing) { replacePopover(l) }
                    // Dragging to reorder starts from the Name only (Akira 2026-12-05); the eye column only toggles.
                    // Drop on the row: the upper half puts the dragged layer above it, the lower half below
                    // it, with a blue line where it will go. A movie dragged from Footage onto a row
                    // shows there as before. The row is grabbed by the grip at its left.
                    .background(GeometryReader { g in Color.clear.onAppear { ui.layerRowH = g.size.height }.onChange(of: g.size.height) { ui.layerRowH = $0 }.preference(key: LayerRowFramesKey.self, value: [l.id: g.frame(in: .global)]) })
                    .overlay(alignment: ui.layerDropBelow ? .bottom : .top) {
                        if ui.layerDropTarget == l.id && model.draggingLayer != nil { Rectangle().fill(Color.accentColor).frame(height: 3).padding(.horizontal, -10) }
                    }
                    .onDrop(of: [.utf8PlainText], delegate: LayerRowDrop(model: model, rowID: l.id, rowHeight: ui.layerRowH,
                                                                          target: $ui.layerDropTarget, below: $ui.layerDropBelow))
                    .help(model.layerViewSort == nil ? L("ドラッグで順番を入れ替える（上が手前）", "Drag to reorder (top = front)")
                          : L("表示を並べ替えている間はドラッグで入れ替えられない（# の昇順に戻すと入れ替えられる）", "No dragging while the view is sorted (switch # back to ascending)"))
    }

    /// A Layers folder's row: open / close, an eye for all its layers, the name, the layer count.
    @ViewBuilder private func layerFolderRow(_ f: Folder, count: Int, allHidden: Bool) -> some View {
        HStack(spacing: 8) {
            Button { model.toggleLayerFolderVisible(f.id) } label: {
                Image(systemName: allHidden && count > 0 ? "eye.slash" : "eye")
                    .foregroundColor(allHidden && count > 0 ? .secondary : .primary).frame(width: 18)
            }
            .buttonStyle(.borderless)
            .help(L("フォルダの中のレイヤーを、まとめて見せる・隠す（それぞれの目はそのまま残る）", "Show or hide all the layers in this folder at once (each layer's own eye stays)"))
            Button { model.toggleLayerFolder(f.id) } label: {
                Image(systemName: "chevron.right").font(.system(size: 9, weight: .bold)).foregroundColor(.secondary)
                    .rotationEffect(.degrees(f.open ? 90 : 0)).frame(width: 18, height: 22).contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .help(f.open ? L("閉じる", "Close") : L("開く", "Open"))
            Image(systemName: f.open ? "folder.fill" : "folder").foregroundColor(.secondary).frame(minWidth: 16)
            if ui.folderRenaming == f.id {
                TextField(f.name, text: $ui.folderText)
                    .renameFieldStyle()
                    .onSubmit { model.renameLayerFolder(f.id, ui.folderText); ui.folderRenaming = nil }
                    .onExitCommand { ui.folderRenaming = nil }
            } else {
                Text(f.name).lineLimit(1).truncationMode(.middle)
                    .onTapGesture(count: 2) { ui.folderText = f.name; ui.folderRenaming = f.id }
            }
            Spacer(minLength: 2)
            Text("\(count)").font(.caption).foregroundColor(.secondary)
        }
        .contentShape(Rectangle())
        .onDrag {   // the whole folder row is grabbed: the folder moves with its layers
            model.draggingLayer = "folder:" + f.id
            return NSItemProvider(object: (LayerDrag.prefix + "folder:" + f.id) as NSString)
        }
        .foregroundColor(model.selectedLayerFolder == f.id ? Color(nsColor: UIColors.selectText) : nil)
        .listRowBackground(
            RoundedRectangle(cornerRadius: 5)
                .fill(model.selectedLayerFolder == f.id ? Color(nsColor: UIColors.select) : Color.clear)
                .padding(.horizontal, 4))
        // A click picks the folder (highlighted; Delete takes the folder away, its layers stay); the
        // arrow at the left opens and closes it.
        .simultaneousGesture(TapGesture().onEnded { if ui.folderRenaming != f.id { model.clickLayerFolderRow(f.id) } })
        .contextMenu {
            Button(L("名前を変える", "Rename")) { model.clickLayerFolderRow(f.id); ui.folderText = f.name; ui.folderRenaming = f.id }
            Button(f.open ? L("閉じる", "Close") : L("開く", "Open")) { model.toggleLayerFolder(f.id) }
            Divider()
            Button(L("フォルダを消す（中のレイヤーは外に出る）", "Delete Folder (layers move out)"), role: .destructive) { model.deleteLayerFolder(f.id) }
        }
        .help(L("フォルダ: 押すと開閉、ダブルクリックで名前、レイヤーの行をドラッグして入れる。フォルダの中のレイヤーは重ね順でひとかたまり。右クリックで消す（レイヤーは残る）", "Folder: click to open or close, double-click to rename, drag layer rows onto it. Its layers stay together in the stack. Right-click to delete (layers stay)"))
        // The upper part of the row puts the dragged layer (or folder) just above this folder, outside it
        // (a blue line shows it); the rest of the row puts it inside.
        .overlay(alignment: .top) {
            if ui.layerDropTarget == "folder:" + f.id && model.draggingLayer != nil { Rectangle().fill(Color.accentColor).frame(height: 3).padding(.horizontal, -10) }
        }
        .onDrop(of: [.utf8PlainText], delegate: FolderRowDrop(model: model, folderID: f.id, target: $ui.layerDropTarget))
    }

    private var layersHeader: some View {
        ColumnHeader(numberWidth: nil, gapForEye: true, extraGap: layerThumbs ? LayerThumbs.width(layerThumbSize) + 8 : 0, spacing: 8, sort: .constant(nil), nameKey: .layerName,
                     help: "", sortable: false, rowEdge: ui.layersEdge, lockGap: true)
    }

    /// The lock, next to the sound (Illustrator's layer panel): a locked layer is not picked, moved or deleted in the Preview.
    /// Split out so the row's body stays quick to type-check.
    private func lockButton(_ l: Layer) -> some View {
        Button { model.setLayersLocked([l.id], !l.isLocked) } label: {
            Image(systemName: l.isLocked ? "lock.fill" : "lock.open")
                .foregroundColor(l.isLocked ? .primary : .secondary.opacity(0.5))
                .frame(width: 18, height: 22)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(l.isLocked ? L("ロック中（押すと外す。Preview では選べず・動かせず・消えない。一覧からは選べる。⌘L ・ ⌥⌘L で全部外す）", "Locked (click to unlock). Not picked, moved or deleted in the Preview; still picked in this list. ⌥⌘L unlocks all")
                          : L("押すとロックする（Preview で選べず・動かせず・消えなくなる。⌘L）", "Click to lock (not picked, moved or deleted in the Preview; ⌘L)"))
    }

    /// The small picture of the Layer's movie (split out so the row's body stays quick to type-check).
    private func layerThumb(_ l: Layer) -> FootageThumbSmall {
        FootageThumbSmall(path: model.show.clip(l.clipID)?.path ?? "", playing: model.showPlaying, size: layerThumbSize)
    }
}
