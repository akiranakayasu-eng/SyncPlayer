import SwiftUI
import AppKit

/// The Screens list (the outputs of this Seat), its Display and Full Screen: one of the tabs under
/// Preview with Seat Map and Debug (Akira 2026-12-04; it was in the left column).
struct ScreensPanel: View {
    @ObservedObject var model: AppModel
    @AppStorage("ui.h.screens") private var hScreens: Double = 0
    private var screensAuto: CGFloat { CGFloat(min(max(model.viewSeatOutputs.count, 2), 8)) * 40 + 16 }
    @State private var renamingOutput: String?
    @State private var renameText = ""
    @FocusState private var renameFocused: Bool

    private func finishRename(_ id: String) {
        let t = renameText.trimmingCharacters(in: .whitespaces)
        renamingOutput = nil
        if !t.isEmpty, let i = model.editOutputs.firstIndex(where: { $0.id == id }), model.editOutputs[i].name != t {
            model.renameOutput(id, t)
        }
        DispatchQueue.main.async { NSApp.keyWindow?.makeFirstResponder(nil) }
    }

    private var screenChoices: [Int] {
        let n = max(model.screenNames.count, (model.selectedOutputConfig?.screen ?? 0) + 1)
        return Array(0..<n)
    }

    /// Right-click: send this Screen to a display, or gather every Screen of the seat on one display.
    @ViewBuilder private func displayMenus(_ o: OutputConfig) -> some View {
        let n = max(model.screenShort.count, 1)
        Menu(L("このディスプレイへ移動", "Send to Display")) {
            ForEach(0..<n, id: \.self) { i in
                Button((o.screen == i ? "● " : "") + (i < model.screenShort.count ? model.screenShort[i] : "Display \(i + 1)")) { model.sendOutputs([o.id], toDisplay: i) }
            }
        }
        Menu(L("すべての Screen をディスプレイに集める", "Gather All Screens on Display")) {
            ForEach(0..<n, id: \.self) { i in
                Button(i < model.screenShort.count ? model.screenShort[i] : "Display \(i + 1)") { model.sendOutputs(toDisplay: i) }
            }
        }
    }

    @ViewBuilder private func outputRow(_ o: OutputConfig) -> some View {
        HStack {
            ScreenThumb(output: o, clips: model.show.clips, width: 40)
            // Rename in place: double-click the name (Return sets, esc cancels), like Adobe.
            if renamingOutput == o.id {
                TextField("", text: $renameText)
                    .renameFieldStyle()
                    .focused($renameFocused)
                    .onSubmit { finishRename(o.id) }
                    .onExitCommand { renamingOutput = nil }
                    .onChange(of: renameFocused) { f in if !f && renamingOutput == o.id { if FieldEsc.recent { renamingOutput = nil } else { finishRename(o.id) } } }
                    .onAppear { renameFocused = true }
            } else {
                Text(o.name).lineLimit(1).truncationMode(.tail)
                    .onTapGesture(count: 2) { renameText = o.name; renamingOutput = o.id }
                    .simultaneousGesture(TapGesture().onEnded { model.selectedOutput = o.id; model.deleteTarget = nil; model.arrowTarget = nil })
                    .help(L("ダブルクリックで名前を変える", "Double-click to rename"))
            }
            // One-screen devices (Pi box, iOS) that play this screen: their names, so it shows which screen goes where.
            let boxes = model.isMaster ? model.peers.filter { $0.screens == 1 && $0.seat == model.viewSeatName
                && model.screenOf(machine: $0.name, seat: $0.seat ?? "")?.id == o.id }.map(\.name) : []
            if !boxes.isEmpty {
                Text(boxes.joined(separator: ", ")).font(.system(size: 10, weight: .bold)).lineLimit(1)
                    .foregroundColor(Color(nsColor: UIColors.seatEditText))
                    .padding(.horizontal, 5).padding(.vertical, 1)
                    .background(RoundedRectangle(cornerRadius: 4).fill(Color(nsColor: UIColors.seatEdit)))
                    .help(L("この Screen だけを映している 1 画面用の機器", "One-screen device(s) playing only this screen"))
            }
            // Same Seat's one-screen devices playing another Screen: press to send that device to this Screen.
            let others = model.isMaster ? model.peers.filter { $0.screens == 1 && $0.seat == model.viewSeatName
                && model.screenOf(machine: $0.name, seat: $0.seat ?? "")?.id != o.id }.map(\.name) : []
            ForEach(others, id: \.self) { dev in
                Button { model.assignScreen(machine: dev, screen: o) } label: {
                    Text(L("← \(dev)", "← \(dev)")).font(.system(size: 10, weight: .bold)).lineLimit(1)
                        .foregroundColor(Color(nsColor: UIColors.seatEdit))
                        .padding(.horizontal, 5).padding(.vertical, 1)
                        .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color(nsColor: UIColors.seatEdit), lineWidth: 1))
                }
                .buttonStyle(.plain)
                .help(L("押すと「\(dev)」の再生をこの Screen「\(o.name)」に切り替える", "Press to make “\(dev)” play this screen “\(o.name)”"))
            }
            Spacer()
            Text("Display \(o.screen + 1)").foregroundColor(model.selectedOutput == o.id ? Color(nsColor: UIColors.selectText) : .secondary).font(.caption)
                .lineLimit(1).truncationMode(.tail).layoutPriority(-1)
            // Full Screen per Screen, in its own row (F key = the selected Screen).
            Button { model.setOutputFullscreen(o.id, !o.fullscreen) } label: {
                Image(systemName: o.fullscreen ? "rectangle.inset.filled" : "rectangle")
                    .font(.system(size: 13))
                    .foregroundColor(o.fullscreen ? Color(nsColor: UIColors.seatEdit) : .secondary)
            }
            .buttonStyle(.plain)
            .disabled(model.isViewingOtherSeat)
            .help(o.fullscreen ? L("全画面を戻す（F）", "Leave Full Screen (F)") : L("この Screen を全画面にする（F）", "Make this screen full screen (F)"))
        }
        .frame(height: 30)
        .listRowInsets(EdgeInsets(top: 3, leading: 8, bottom: 3, trailing: 8))
        .tag(Optional(o.id))
        // An output row is not a layer row: delete and ↑ ↓ stop acting on the layers (check 46 L5).
        .selectedRow(model.selectedOutput == o.id) { model.selectedOutput = o.id; model.deleteTarget = nil; model.arrowTarget = nil }
        .contextMenu {
            if !model.isViewingOtherSeat {
            Button(L("名前を変える", "Rename")) { renameText = o.name; renamingOutput = o.id }
                Button(L("Screen を複製", "Duplicate Screen")) { model.duplicateOutput(o.id) }
            if model.show.seats.count > 1 {
                if model.show.outputs.count > 1 {
                    Menu(L("別の Seat へ移す（元からは無くなる）", "Move to Seat (leaves this seat)")) {
                        ForEach(model.show.seats.filter { $0.id != model.show.seatID }) { st in
                            Button(model.seatMenuTitle(st)) { model.moveOutput(o.id, toSeat: st.id) }
                        }
                    }
                }
                Menu(L("別の Seat へ複製（元にも残る）", "Copy to Seat (stays here too)")) {
                    ForEach(model.show.seats.filter { $0.id != model.show.seatID }) { st in
                        Button(model.seatMenuTitle(st)) { model.duplicateOutput(o.id, toSeat: st.id) }
                    }
                }
            }
            Divider()
            displayMenus(o)
            Divider()
            Button(L("Screen を消す…", "Delete Screen…"), role: .destructive) { model.selectedOutput = o.id; model.removeOutput() }
                .disabled(model.show.outputs.count < 2)
            }
        }
    }

    var body: some View {
        ScrollView { content }
    }

    @ViewBuilder private func propRow<C: View>(_ title: String, @ViewBuilder _ c: () -> C) -> some View {
        HStack(spacing: 8) {
            Text(title).font(.system(size: 11, weight: .semibold)).foregroundColor(.secondary).frame(width: 66, alignment: .leading)
            c()
        }
    }

    @ViewBuilder private var content: some View {
        VStack(alignment: .leading, spacing: 6) {
        HStack(spacing: 6) {
            Text("Screens").font(.system(size: 14, weight: .semibold)).foregroundColor(.secondary)
            if !model.isViewingOtherSeat, model.editOutputs.count > 1 {
                // Parent switch of the row buttons: all on / all off; half-filled while only some are on.
                let n = model.editOutputs.filter(\.fullscreen).count
                Button { model.setAllFullscreen(!model.allFullscreen) } label: {
                    Image(systemName: model.allFullscreen ? "rectangle.inset.filled" : (n > 0 ? "rectangle.lefthalf.filled" : "rectangle"))
                        .font(.system(size: 13))
                        .foregroundColor(n > 0 ? Color(nsColor: UIColors.seatEdit) : .secondary)
                }
                .buttonStyle(.plain)
                .help(L("すべての Screen を全画面に / 戻す（一部だけ全画面のときは半分塗り）。同じディスプレイの Screen は最後の 1 つだけが全画面になる", "All screens full screen / back (half-filled when only some are). Of screens on one display only the last becomes full screen"))
            }
            if model.show.seats.count > 1 {
                // Look at another seat's screens in the Preview (view only: this Mac still plays its own seat).
                Menu {
                    ForEach(model.show.seats) { st in
                        Button((st.id == model.show.seatID ? "● " : "") + model.seatMenuTitle(st)) { model.viewSeat(st.id) }
                    }
                } label: {
                    HStack(spacing: 4) {
                        Text("Seat " + model.viewSeatName).font(.system(size: 13, weight: .bold))
                        Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
                    }
                    .lineLimit(1).fixedSize()
                    .modifier(ChipLook(fill: Color(nsColor: UIColors.seatEdit), text: Color(nsColor: UIColors.seatEditText)))
                }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                    .help(L("別の Seat の Screen を見て直す（再生はこの Mac の Seat のまま）", "Look at and edit another seat's screens (this Mac keeps playing its own seat)"))
                // The machines in the shown seat, beside its name (several: names in a row; long: cut with …).
                let names = model.deviceNames(inSeat: model.viewSeatName)
                Text(names.isEmpty ? L("機器なし", "no device") : names.joined(separator: ", "))
                    .font(.system(size: 12)).foregroundColor(.secondary).lineLimit(1).truncationMode(.tail)
                    .help(names.isEmpty ? L("この Seat に割り当てられた機器はありません", "No machine is in this seat") : L("この Seat で動いている機器", "Machines in this seat"))
            }
        }
        if model.isViewingOtherSeat {
            SeatBackButton(model: model)
        }
        List {
            ForEach(model.viewSeatOutputs) { o in
                outputRow(o)
            }
        }
        .frame(height: hScreens > 0 ? CGFloat(hScreens) : screensAuto)
        .scrollContentBackground(.hidden)
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
        ListBar {
            IconButton("plus", L("Screen を足す（別のディスプレイに出すとき）", "Add a screen (for another display)")) { model.addOutput() }
                .disabled(model.isViewingOtherSeat)
            IconButton("minus", L("選んだ Screen を消す", "Delete the selected screen")) { model.removeOutput() }
                .disabled(model.isViewingOtherSeat)
        }
        HeightHandle(height: $hScreens, auto: screensAuto, range: 60...900)
        if let sel = model.selectedOutputConfig, !model.isViewingOtherSeat {
            // Properties of the selected Screen, one titled row each.
            VStack(alignment: .leading, spacing: 6) {
                propRow("Name") {
                    Text(sel.name).lineLimit(1).truncationMode(.tail)
                        .onTapGesture(count: 2) { renameText = sel.name; renamingOutput = sel.id }
                        .help(L("ダブルクリックで名前を変える", "Double-click to rename"))
                    Spacer()
                }
                propRow("Display") {
                    Picker("", selection: model.outputBinding(\.screen, 0)) {
                        ForEach(screenChoices, id: \.self) { i in
                            Text(i < model.screenShort.count ? model.screenShort[i] : "Display \(i + 1)" + L("（つながっていない）", " (not connected)")).tag(i)
                        }
                    }
                    .labelsHidden()
                    .help(model.screenNames.joined(separator: "\n"))
                }
                propRow("Fullscreen") {
                    Button { model.setOutputFullscreen(sel.id, !sel.fullscreen) } label: {
                        Image(systemName: sel.fullscreen ? "rectangle.inset.filled" : "rectangle").font(.system(size: 14))
                            .foregroundColor(sel.fullscreen ? Color(nsColor: UIColors.seatEdit) : .secondary)
                    }
                    .buttonStyle(.plain)
                    .help(L("このディスプレイいっぱいに出す（F）。操作の窓とカーソルはそのディスプレイから消える", "Fill this display (F). The control window and pointer leave that display"))
                    Spacer()
                }
            }
            .padding(8)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
        }
        }
    }
}
