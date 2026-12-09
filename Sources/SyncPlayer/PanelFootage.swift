import SwiftUI
import AppKit
import UniformTypeIdentifiers

/// Footage: every movie of the show, as a list or as icons, and the selected movie's details.
struct FootagePanel: View, SidebarListSizing {
    @ObservedObject var model: AppModel
    @Binding var ui: SidebarUI
    @AppStorage("ui.h.clips") private var hClips: Double = 0

    @AppStorage("ui.footage.view") private var footageView = "list"

    @AppStorage("ui.footage.thumb") private var footageThumb = FootageGrid.defaultSize

    var body: some View {
                // Footage: added once, then rarely touched, so in its own tab (kept per Mac).
                VStack(alignment: .leading, spacing: 6) {
                // What Footage is: the show's store of all movies (the same for every Seat and Screen).
                // What is played, and every edit, is in Layers (Akira 2026-12-04).
                VStack(alignment: .leading, spacing: 1) {
                    Text(L("Footage（全素材の置き場）", "Footage (all the show's movies)")).font(.caption.bold())
                    Text(L("ショー全体の素材。取り込み・情報・配布。再生する配置と編集は Layers で。", "Every movie of the show: import, info, distribution. What plays, and editing, is in Layers."))
                        .font(.caption2).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
                }
                // One line per movie (the list was 2 lines a movie and made the column long). Replace and
                // remove act on the selected movie, like the layer buttons.
                footageViewBar
                if model.show.clips.isEmpty, model.sampleCount > 0 { sampleFootageBox }
                if footageView == "icons" { footageIcons } else {
                clipsHeader
                ScrollViewReader { proxy in
                List {
                    ForEach(model.footageRows) { row in
                    switch row {
                    case .folder(let f, let n):
                        footageFolderRow(f, count: n)
                    case .clip(let c, let inFolder):
                        clipRow(c, inFolder: inFolder)
                    }
                    }
                    // A click on the empty part clears the selection (Akira 2026-12-05).
                    Color.clear.frame(maxWidth: .infinity, minHeight: emptyRowHeight(listHeight: listH(hClips, model.footageRows.count, max: 6), rows: model.footageRows.count)).contentShape(Rectangle()).listRowSeparator(.hidden)
                        .onTapGesture { model.selectedClip = nil; model.clipPicks = [] }
                        .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                            .onChanged { g in model.bandSelect(layers: false, rect: CGRect(origin: CGPoint(x: min(g.startLocation.x, g.location.x), y: min(g.startLocation.y, g.location.y)), size: CGSize(width: abs(g.location.x - g.startLocation.x), height: abs(g.location.y - g.startLocation.y))), started: false) }
                            .onEnded { _ in model.bandEnd() })
                }
                // Dropped on the empty part of the list: out of any folder.
                .dropDestination(for: String.self) { items, _ in dropClips(items, into: nil) }
                .onPreferenceChange(ClipRowFramesKey.self) { model.clipRowFrames = $0 }
                .onPreferenceChange(DurationEdgeKey.self) { if ui.clipsEdge != $0 { ui.clipsEdge = $0 } }
                .overlay(BandBox(model: model, layers: false))
                .frame(height: listH(hClips, model.footageRows.count, max: 6))
                .scrollContentBackground(.hidden)
                .scrollIndicators(.hidden)
                .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
                .onChange(of: model.selectedClip) { id in if let id { proxy.scrollTo(id) } }
                }
                }
                ListBar {
                    IconButton("plus", L("映像を Footage に足す…（ファイルを選ぶ。Layers には入らない）", "Add clips to Footage… (choose files; they do not go on a Layer)")) { model.addClips() }
                    IconButton("folder.badge.plus", L("フォルダを作る（選んだ映像はその中へ）。映像をドラッグして入れる。Layers のフォルダとは別", "New folder (picked clips go in). Drag clips onto it. Separate from the Layers folders")) {
                        let picks = model.clipPicks.isEmpty ? Set([model.selectedClip].compactMap { $0 }) : model.clipPicks
                        ui.folderRenaming = model.newFootageFolder(with: picks); ui.folderText = L("新しいフォルダ", "New Folder")
                    }
                    HelpButton(anchor: "clips")
                }
                HeightHandle(height: $hClips, auto: footageView == "icons" ? 240 : listHeight(model.footageRows.count, max: 6))
                if let id = model.selectedClip, model.clipPicks.count < 2 { ClipDetails(model: model, id: id, clipPreviewSound: $ui.clipPreviewSound) }
                }
    }

    private func clickClip(_ id: String) {
        model.layerListActive = false
        model.clickClipRow(id)
        model.deleteTarget = { [weak m = model] in m?.removeSelectedClips() }
        model.arrowTarget = { [weak m = model] d in m?.stepClipRow(d) }
    }

    private func clipTarget(_ id: String) {
        if !model.clipPicks.contains(id) { model.clipPicks = []; model.selectedClip = id }
    }

    /// A movie (or the picked ones) dropped on a folder, a movie or the list.
    private func dropClips(_ items: [String], into folder: String?) -> Bool {
        var ids = Set(items.compactMap { $0.hasPrefix(ClipDrag.prefix) ? String($0.dropFirst(ClipDrag.prefix.count)) : nil })
        guard !ids.isEmpty else { return false }
        if ids.count == 1, let one = ids.first, model.clipPicks.contains(one) { ids = model.clipPicks }
        model.moveClips(ids, toFolder: folder)
        return true
    }

    /// A Footage folder's row: open / close, the name (double-click to rename), the movie count.
    @ViewBuilder private func footageFolderRow(_ f: Folder, count: Int) -> some View {
        HStack(spacing: 4) {
            Image(systemName: "chevron.right").font(.system(size: 9, weight: .bold)).foregroundColor(.secondary)
                .rotationEffect(.degrees(f.open ? 90 : 0)).frame(width: 10)
            Image(systemName: f.open ? "folder.fill" : "folder").foregroundColor(.secondary)
            if ui.folderRenaming == f.id {
                TextField(f.name, text: $ui.folderText)
                    .renameFieldStyle()
                    .onSubmit { model.renameFootageFolder(f.id, ui.folderText); ui.folderRenaming = nil }
                    .onExitCommand { ui.folderRenaming = nil }
            } else {
                Text(f.name).lineLimit(1).truncationMode(.middle)
                    .onTapGesture(count: 2) { ui.folderText = f.name; ui.folderRenaming = f.id }
            }
            Spacer(minLength: 4)
            Text("\(count)").font(.caption).foregroundColor(.secondary)
        }
        .contentShape(Rectangle())
        .onTapGesture { if ui.folderRenaming != f.id { model.toggleFootageFolder(f.id) } }
        .contextMenu {
            Button(L("名前を変える", "Rename")) { ui.folderText = f.name; ui.folderRenaming = f.id }
            Button(f.open ? L("閉じる", "Close") : L("開く", "Open")) { model.toggleFootageFolder(f.id) }
            Divider()
            Button(L("フォルダを消す（中の映像は外に出る）", "Delete Folder (clips move out)"), role: .destructive) { model.deleteFootageFolder(f.id) }
        }
        .help(L("フォルダ: 押すと開閉、ダブルクリックで名前、映像をドラッグして入れる。右クリックで消す（中身はショーに残る）", "Folder: click to open or close, double-click to rename, drag clips onto it. Right-click to delete (clips stay in the show)"))
        .dropDestination(for: String.self) { items, _ in dropClips(items, into: f.id) }
    }

    @ViewBuilder private func clipMenu(_ c: Clip) -> some View {
        let many = model.clipPicks.contains(c.id) && model.clipPicks.count > 1
        if many {
            Button(L("選んだ \(model.clipPicks.count) 本を新しいレイヤーに出す", "Add \(model.clipPicks.count) Clips as New Layers")) { model.addLayers(clips: model.clipPicks) }
        }
        if !many {
            Button(L("この素材を差し替える…（使っている全レイヤー・設定はそのまま）", "Replace Footage… (every layer that uses it; settings kept)")) { clipTarget(c.id); model.replaceClip(c.id) }
            if let lid = model.selectedLayer {
                Button(L("選んだレイヤーに出す", "Use in Selected Layer")) { model.setLayerClip(lid, c.id) }
            }
            Button(L("新しいレイヤーに出す", "Add as New Layer")) { clipTarget(c.id); model.addLayers(clips: [c.id]) }
            Button(L("ソースの場所を Finder で開く", "Reveal Source in Finder")) { model.revealClip(c.id) }
            Divider()
        }
        if !model.show.footageFolders.isEmpty {
            Menu(L("フォルダへ入れる", "Move to Folder")) {
                ForEach(model.show.footageFolders) { f in
                    Button(f.name) { clipTarget(c.id); model.moveClips(model.clipPicks.isEmpty ? [c.id] : model.clipPicks, toFolder: f.id) }
                }
                Divider()
                Button(L("フォルダから出す", "Take Out of Folder")) { clipTarget(c.id); model.moveClips(model.clipPicks.isEmpty ? [c.id] : model.clipPicks, toFolder: nil) }
            }
        }
        Button(many ? L("映像 \(model.clipPicks.count) 本をショーから外す…", "Remove \(model.clipPicks.count) Clips from Show…") : L("ショーから外す…", "Remove from Show…"), role: .destructive) {
            clipTarget(c.id); model.removeSelectedClips()
        }
    }

    private var clipsHeader: some View {
                ColumnHeader(numberWidth: nil, gapForEye: false, spacing: 4, sort: $model.clipViewSort, nameKey: .fileName,
                             help: L("押すと一覧の表示を並べ替え（昇順 → 降順 → 元の順に戻る）。ショーの中の順は変わらない",
                                     "Sorts what the list shows (ascending, descending, then the original order). The show's order doesn't change"),
                             colKey: "clips", rowEdge: ui.clipsEdge)
    }

    @ViewBuilder private func clipRow(_ c: Clip, inFolder: Bool) -> some View {
                        HStack(spacing: 4) {
                            if model.clipBroken(c.id) {
                                Text(model.clipUndecodable(c.id) ? L("⚠︎ この Mac では再生できない形式", "⚠︎ format not playable on this Mac") : L("⚠︎ 開けない", "⚠︎ can't open")).font(.caption).foregroundColor((model.clipPicks.isEmpty ? model.selectedClip == c.id : model.clipPicks.contains(c.id)) ? Color(nsColor: UIColors.selectText) : Color.red)
                                    .warningHelp("can't open")
                            }
                            Text(c.name).lineLimit(1).truncationMode(.middle)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .contentShape(Rectangle())
                                .draggable(ClipDrag.prefix + c.id)   // dragging starts from the Name only (Akira 2026-12-05)
                            LengthText(seconds: model.clipLength(c.id), loop: false,   // the loop mark is shown on Layers only (Akira 2026-12-05)
                                   selected: model.clipPicks.isEmpty ? model.selectedClip == c.id : model.clipPicks.contains(c.id), colKey: "clips")
                            // Replace and remove are in the right-click menu (Akira 2026-11-25, instead of icons).
                        }
                        .padding(.leading, inFolder ? 16 : 0)
                        .tag(Optional(c.id))
                        .background(ListMark(kind: .clips))
                        .background(GeometryReader { g in Color.clear.preference(key: ClipRowFramesKey.self, value: [c.id: g.frame(in: .global)]) })
                        .selectedRow(model.clipPicks.isEmpty ? model.selectedClip == c.id : model.clipPicks.contains(c.id)) { clickClip(c.id) }
                        .contextMenu { clipMenu(c) }
                        .help(L("\(c.name)\n右クリックで、選んだレイヤーに出す・差し替え・外すなど。⌘・⇧ クリックで複数選べる。フォルダへドラッグして入れる", "\(c.name)\nRight-click to use it in the selected layer, replace, remove and more. ⌘ / ⇧ click to pick several. Drag onto a folder to put it in"))
                        // Dropped on a movie: it goes where that movie is (its folder, or out of folders).
                        .dropDestination(for: String.self) { items, _ in dropClips(items, into: c.folder) }
    }

    /// List / icons switch, and for icons the thumbnail size and the sort (Finder and Premiere's Project panel).
    private var footageViewBar: some View {
        HStack(spacing: 6) {
            BarIcon("list.bullet", on: footageView != "icons", L("リスト表示", "List view")) { footageView = "list" }
            BarIcon("square.grid.2x2", on: footageView == "icons", L("アイコン表示（サムネイル）", "Icon view (thumbnails)")) { footageView = "icons" }
            if footageView == "icons" {
                Image(systemName: "photo").font(.system(size: 9)).foregroundColor(.secondary)
                Slider(value: $footageThumb, in: FootageGrid.sizeRange)
                    .controlSize(.mini).frame(maxWidth: 140)
                    .help(L("サムネイルの大きさ。ダブルクリックで元に戻す", "Thumbnail size. Double-click to reset"))
                    .simultaneousGesture(TapGesture(count: 2).onEnded { footageThumb = FootageGrid.defaultSize })
                Image(systemName: "photo").font(.system(size: 14)).foregroundColor(.secondary)
                Menu {
                    Button(L("元の順", "Original order")) { model.clipViewSort = nil }
                    Button(L("名前順", "By name")) { model.clipViewSort = AppModel.ListSort(key: .fileName, ascending: true) }
                    Button(L("長い順", "Longest first")) { model.clipViewSort = AppModel.ListSort(key: .length, ascending: false) }
                    Button(L("短い順", "Shortest first")) { model.clipViewSort = AppModel.ListSort(key: .length, ascending: true) }
                } label: { Image(systemName: "arrow.up.arrow.down") }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                    .help(L("並べ替え（ショーの中の順は変わらない）", "Sort (the show's own order does not change)"))
            }
            Spacer(minLength: 0)
        }
    }

    /// Footage as thumbnails: the same clips, selection, drag, menu and delete as the list rows.
    @ViewBuilder private var footageIcons: some View {
        let size = CGFloat(min(max(footageThumb, FootageGrid.sizeRange.lowerBound), FootageGrid.sizeRange.upperBound))
        ScrollView {
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(FootageGrid.runs(model.footageRows).enumerated()), id: \.offset) { _, run in
                    switch run {
                    case .folder(let f, let n): footageFolderRow(f, count: n)
                    case .clips(let cs, _):
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: size, maximum: size), spacing: FootageGrid.spacing, alignment: .top)],
                                  alignment: .leading, spacing: FootageGrid.spacing) {
                            ForEach(cs) { c in
                                let sel = model.clipPicks.isEmpty ? model.selectedClip == c.id : model.clipPicks.contains(c.id)
                                FootageThumb(clip: c, size: size, selected: sel, broken: model.clipBroken(c.id), playing: model.showPlaying)
                                    .contentShape(Rectangle())
                                    .onTapGesture { clickClip(c.id) }
                                    .draggable(ClipDrag.prefix + c.id)
                                    .contextMenu { clipMenu(c) }
                                    .background(GeometryReader { g in Color.clear.preference(key: ClipRowFramesKey.self, value: [c.id: g.frame(in: .global)]) })
                                    .help(c.name)
                            }
                        }
                    }
                }
            }
            // The whole area is the empty part, including the space right of and below the last thumbnails:
            // a click clears the selection and a drag draws the picking box (Akira 2026-12-08).
            .frame(maxWidth: .infinity, minHeight: CGFloat(max(hClips, 0) > 0 ? hClips : 240) - 12, alignment: .topLeading)
            .background(footageEmptyArea)
            .padding(6)
        }
        .onPreferenceChange(ClipRowFramesKey.self) { model.clipRowFrames = $0 }
        .overlay(BandBox(model: model, layers: false))
        .frame(height: CGFloat(max(hClips, 0) > 0 ? hClips : 240))
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
        .dropDestination(for: String.self) { items, _ in dropClips(items, into: nil) }
    }

    /// Behind the Footage thumbnails: clears the selection on a click and draws the picking box on a drag.
    private var footageEmptyArea: some View {
        Color.clear.contentShape(Rectangle())
            .onTapGesture { model.selectedClip = nil; model.clipPicks = [] }
            .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                .onChanged { g in model.bandSelect(layers: false, rect: CGRect(origin: CGPoint(x: min(g.startLocation.x, g.location.x), y: min(g.startLocation.y, g.location.y)), size: CGSize(width: abs(g.location.x - g.startLocation.x), height: abs(g.location.y - g.startLocation.y))), started: false) }
                .onEnded { _ in model.bandEnd() })
    }

    /// Shown while Footage is empty: loads the movies the app carries, so a new show can be tried at once.
    private var sampleFootageBox: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(L("Footage が空です。アプリに同封のサンプル映像（\(model.sampleCount) 本）を読み込めます。押すと Footage に並びます。Layers には入らず、あとで消せます。",
                   "Footage is empty. You can load the \(model.sampleCount) sample movies that come with the app. They are only put in Footage (not in Layers) and can be removed later."))
                .font(.caption2).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
            Button(L("サンプル映像を読み込む", "Load Sample Movies")) { model.addSampleClips() }
                .controlSize(.small)
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 6).fill(Color.secondary.opacity(0.1)))
    }
}
