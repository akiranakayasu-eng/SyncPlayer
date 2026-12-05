import SwiftUI
import AppKit

/// The Screens list (the outputs of this Seat), its Display and Full Screen: one of the tabs under
/// Preview with Seat Map and Debug (Akira 2026-12-04; it was in the left column).
struct ScreensPanel: View {
    @ObservedObject var model: AppModel
    @State private var renamingOutput: String?
    @State private var renameText = ""
    @FocusState private var renameFocused: Bool

    private func finishRename(_ id: String) {
        let t = renameText.trimmingCharacters(in: .whitespaces)
        renamingOutput = nil
        if !t.isEmpty, let i = model.editOutputs.firstIndex(where: { $0.id == id }), model.editOutputs[i].name != t {
            model.editOutputs[i].name = t
        }
        DispatchQueue.main.async { NSApp.keyWindow?.makeFirstResponder(nil) }
    }

    private var screenChoices: [Int] {
        let n = max(model.screenNames.count, (model.selectedOutputConfig?.screen ?? 0) + 1)
        return Array(0..<n)
    }

    var body: some View {
        ScrollView { content }
    }

    @ViewBuilder private var content: some View {
        VStack(alignment: .leading, spacing: 6) {
        HStack(spacing: 6) {
            Text("Screens").font(.caption).foregroundColor(.secondary)
            if model.show.seats.count > 1 {
                // Look at another seat's screens in the Preview (view only: this Mac still plays its own seat).
                Menu {
                    ForEach(model.show.seats) { st in
                        Button((st.id == model.show.seatID ? "● " : "") + "Seat「\(st.name)」" + (st.id == model.show.seatID ? L("（この Mac）", " (this Mac)") : "")) { model.viewSeat(st.id) }
                    }
                } label: { Text("Seat " + model.viewSeatName).font(.caption.weight(.semibold)).foregroundColor(Color(nsColor: UIColors.seatEdit)) }
                    .menuStyle(.borderlessButton).fixedSize().tint(Color(nsColor: UIColors.seatEdit))
                    .help(L("別の Seat の Screen を見て直す（再生はこの Mac の Seat のまま）", "Look at and edit another seat's screens (this Mac keeps playing its own seat)"))
            }
        }
        if model.isViewingOtherSeat {
            // Which seat is edited and the way back, big; wraps onto two lines when the panel is narrow.
            let tag = SeatTag(model: model, large: true)
            let back = Button { model.viewSeat(nil) } label: {
                Label(L("この Mac の Seat に戻る", "Back to this Mac's seat"), systemImage: "arrow.uturn.backward")
                    .font(.system(size: 13, weight: .semibold)).lineLimit(1).fixedSize()
                    .padding(.horizontal, 4).padding(.vertical, 2)
            }.buttonStyle(.bordered).tint(Color(nsColor: UIColors.seatEdit))
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 10) { tag; back }
                VStack(alignment: .leading, spacing: 6) { tag; back }
            }
        }
        List {
            ForEach(model.viewSeatOutputs) { o in
                HStack {
                    // Rename in place: double-click the name (Return sets, esc cancels), like Adobe.
                    if renamingOutput == o.id {
                        TextField("", text: $renameText)
                            .focused($renameFocused)
                            .onSubmit { finishRename(o.id) }
                            .onExitCommand { renamingOutput = nil }
                            .onChange(of: renameFocused) { f in if !f && renamingOutput == o.id { if FieldEsc.recent { renamingOutput = nil } else { finishRename(o.id) } } }
                            .onAppear { renameFocused = true }
                    } else {
                        Text(o.name)
                            .onTapGesture(count: 2) { renameText = o.name; renamingOutput = o.id }
                            .simultaneousGesture(TapGesture().onEnded { model.selectedOutput = o.id; model.deleteTarget = nil; model.arrowTarget = nil })
                            .help(L("ダブルクリックで名前を変える", "Double-click to rename"))
                    }
                    Spacer()
                    Text("Display \(o.screen + 1)" + (o.fullscreen ? L("・全画面", " · full screen") : "")).foregroundColor(.secondary).font(.caption)
                }
                .tag(Optional(o.id))
                // An output row is not a layer row: delete and ↑ ↓ stop acting on the layers (check 46 L5).
                .selectedRow(model.selectedOutput == o.id) { model.selectedOutput = o.id; model.deleteTarget = nil; model.arrowTarget = nil }
                .contextMenu {
                    if !model.isViewingOtherSeat {
                    Button(L("名前を変える", "Rename")) { renameText = o.name; renamingOutput = o.id }
                    if model.isMaster, model.show.seats.count > 1, model.show.outputs.count > 1 {
                        Menu(L("別の Seat へ移す", "Move to Seat")) {
                            ForEach(model.show.seats.filter { $0.id != model.show.seatID }) { st in
                                Button("Seat「\(st.name)」") { model.moveOutput(o.id, toSeat: st.id) }
                            }
                        }
                    }
                    Divider()
                    Button(L("Screen を消す…", "Delete Screen…"), role: .destructive) { model.selectedOutput = o.id; model.removeOutput() }
                        .disabled(model.show.outputs.count < 2)
                    }
                }
            }
        }
        .frame(height: CGFloat(min(max(model.viewSeatOutputs.count, 2), 8)) * 28 + 12)
        .scrollContentBackground(.hidden)
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
        ListBar {
            IconButton("plus", L("Screen を足す（別のディスプレイに出すとき）", "Add a screen (for another display)")) { model.addOutput() }
                .disabled(model.isViewingOtherSeat)
            IconButton("minus", L("選んだ Screen を消す", "Delete the selected screen")) { model.removeOutput() }
                .disabled(model.isViewingOtherSeat)
        }
        if model.selectedOutputConfig != nil && !model.isViewingOtherSeat {
            Picker("", selection: model.outputBinding(\.screen, 0)) {
                ForEach(screenChoices, id: \.self) { i in
                    Text(i < model.screenShort.count ? model.screenShort[i] : "Display \(i + 1)" + L("（つながっていない）", " (not connected)")).tag(i)
                }
            }
            .labelsHidden()
            .help(model.screenNames.joined(separator: "\n"))
            Toggle(L("全画面にする（F）", "Full Screen (F)"), isOn: model.outputBinding(\.fullscreen, false))
                .help(L("このディスプレイいっぱいに出す。操作の窓とカーソルはそのディスプレイから消える", "Fill this display. The control window and pointer leave that display"))
        }
        }
    }
}
