import SwiftUI
import AppKit

/// The Screens list (the outputs of this Seat), its Display and Full Screen: one of the tabs under
/// Preview with Seat Map and Debug (Akira 2026-12-04; it was in the left column).
/// The full-screen switch: arrows pointing out = it is not full screen (press to go), pointing in = it is (press to leave).
/// A filled chip when on, an outline when off, half when only some of the screens are on (the header's all-screens one).
struct FullscreenButton: View {
    enum State { case off, some, on }
    let state: State
    /// On the selected (filled) row the colours flip to the row's text colour.
    let onRow: Bool
    let help: String
    let action: () -> Void
    var body: some View {
        let fill = Color(nsColor: onRow ? UIColors.selectText : UIColors.seatEdit)
        let glyph = Color(nsColor: onRow ? UIColors.select : UIColors.seatEditText)
        let line = onRow ? Color(nsColor: UIColors.selectText) : Color.secondary
        Button(action: action) {
            Image(systemName: state == .on ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right")
                .font(.system(size: 11, weight: .bold))
                .foregroundColor(state == .off ? line : glyph)
                .frame(width: 26, height: 20)
                .background(RoundedRectangle(cornerRadius: 5).fill(state == .on ? fill : (state == .some ? fill.opacity(0.55) : Color.clear)))
                .overlay(RoundedRectangle(cornerRadius: 5).stroke(state == .off ? line : fill, lineWidth: 1))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(help)
    }
}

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
        // On the selected (filled) row the accents flip to the row's text colour, or they vanish on the same fill.
        let picked = model.selectedOutput == o.id
        let accent = Color(nsColor: picked ? UIColors.selectText : UIColors.seatEdit)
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
                    .simultaneousGesture(TapGesture().onEnded { model.chooseScreen(o.id); model.deleteTarget = nil; model.arrowTarget = nil })
                    .help(L("ダブルクリックで名前を変える", "Double-click to rename"))
            }
            // One-screen devices (Pi box, iOS) that play this screen: their names, so it shows which screen goes where.
            let boxes = model.isMaster ? model.peers.filter { $0.screens == 1 && $0.seat == model.viewSeatName
                && model.screenOf(machine: $0.name, seat: $0.seat ?? "")?.id == o.id }.map(\.name) : []
            if !boxes.isEmpty {
                Text(boxes.joined(separator: ", ")).font(.system(size: 10, weight: .bold)).lineLimit(1)
                    .foregroundColor(Color(nsColor: picked ? UIColors.select : UIColors.seatEditText))
                    .padding(.horizontal, 5).padding(.vertical, 1)
                    .background(RoundedRectangle(cornerRadius: 4).fill(accent))
                    .help(L("この Screen だけを映している 1 画面用の機器", "One-screen device(s) playing only this screen"))
            }
            // Same Seat's one-screen devices playing another Screen: press to send that device to this Screen.
            let others = model.isMaster ? model.peers.filter { $0.screens == 1 && $0.seat == model.viewSeatName
                && model.screenOf(machine: $0.name, seat: $0.seat ?? "")?.id != o.id }.map(\.name) : []
            ForEach(others, id: \.self) { dev in
                Button { model.assignScreen(machine: dev, screen: o) } label: {
                    Text(L("← \(dev)", "← \(dev)")).font(.system(size: 10, weight: .bold)).lineLimit(1)
                        .foregroundColor(accent)
                        .padding(.horizontal, 5).padding(.vertical, 1)
                        .overlay(RoundedRectangle(cornerRadius: 4).stroke(accent, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .help(L("押すと「\(dev)」の再生をこの Screen「\(o.name)」に切り替える", "Press to make “\(dev)” play this screen “\(o.name)”"))
            }
            Spacer()
            Text("Display \(o.screen + 1)").foregroundColor(model.selectedOutput == o.id ? Color(nsColor: UIColors.selectText) : .secondary).font(.caption)
                .lineLimit(1).truncationMode(.tail).layoutPriority(-1)
            // Full Screen per Screen, in its own row (F key = the selected Screen).
            FullscreenButton(state: o.fullscreen ? .on : .off, onRow: picked,
                             help: o.fullscreen ? L("この Screen は全画面で表示中。押すと全画面をやめる（F）", "This screen is full screen. Press to leave full screen (F)")
                                                : L("押すと、この Screen を選んだ Display いっぱいに全画面表示する（F）", "Press to show this screen full screen on its display (F)")) {
                model.setOutputFullscreen(o.id, !o.fullscreen)
            }
            .disabled(model.isViewingOtherSeat)
        }
        .frame(height: 30)
        .listRowInsets(EdgeInsets(top: 3, leading: 8, bottom: 3, trailing: 8))
        .tag(Optional(o.id))
        // An output row is not a layer row: delete and ↑ ↓ stop acting on the layers (check 46 L5).
        .selectedRow(model.selectedOutput == o.id) { model.chooseScreen(o.id); model.deleteTarget = nil; model.arrowTarget = nil }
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
                FullscreenButton(state: model.allFullscreen ? .on : (n > 0 ? .some : .off), onRow: false,
                                 help: model.allFullscreen ? L("すべての Screen が全画面。押すと全部やめる", "All screens are full screen. Press to leave full screen on all")
                                                           : L("押すと、すべての Screen を全画面にする（一部だけ全画面のときも全部にする）。同じ Display の Screen は最後の 1 つだけが全画面になる", "Press to make all screens full screen (also when only some are). Of screens on one display only the last becomes full screen")) {
                    model.setAllFullscreen(!model.allFullscreen)
                }
            }
            if model.show.seats.count > 1 {
                // Which seat is shown (its name only). Switching the seat is done in the Seat Map (Akira 2026-12-07).
                Text("Seat " + model.viewSeatName).font(.system(size: 14, weight: .bold)).foregroundColor(Color(nsColor: UIColors.seatEdit))
                    .lineLimit(1).fixedSize()
                IconButton("square.grid.2x2", L("Seat Map を開く（Seat の切り替えはここで）", "Open the Seat Map (switch seats there)")) { model.showSeatMapWindow() }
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
                    FullscreenButton(state: sel.fullscreen ? .on : .off, onRow: false,
                                     help: sel.fullscreen ? L("全画面で表示中。押すとやめる（F）", "Full screen now. Press to leave (F)")
                                                          : L("押すと、この Display いっぱいに出す（F）。操作の窓とカーソルはその Display から消える", "Press to fill this display (F). The control window and pointer leave that display")) {
                        model.setOutputFullscreen(sel.id, !sel.fullscreen)
                    }
                    Spacer()
                }
            }
            .padding(8)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
        }
        }
    }
}
