import SwiftUI
import AppKit

/// The Screens list (the outputs of this Seat), its Display and Full Screen: one of the tabs under
/// Preview with Seat Map and Debug (Akira 2026-12-04; it was in the left column).
/// The full-screen switch, one colour always (a colour change read as "follower" in orange; Akira 2026-12-07): the picture's
/// size and direction tell the state. Off = large arrows pointing out (press to enlarge), on = small arrows pointing in
/// (press to shrink back), some (the header's all-screens one) = in between.
struct FullscreenButton: View {
    enum State { case off, some, on }
    let state: State
    /// On the selected (filled) row the colour is the row's text colour.
    let onRow: Bool
    let help: String
    let action: () -> Void
    var body: some View {
        let c = onRow ? Color(nsColor: UIColors.selectText) : Color.primary.opacity(0.75)
        Button(action: action) {
            Image(systemName: state == .on ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right")
                .font(.system(size: state == .off ? 12 : (state == .some ? 10 : 8), weight: .bold))
                .foregroundColor(c)
                .frame(width: 24, height: 20)
                .overlay(RoundedRectangle(cornerRadius: 5).stroke(c.opacity(0.7), lineWidth: 1))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(help)
    }
}

struct ScreenRowFramesKey: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) { value.merge(nextValue()) { $1 } }
}

struct ScreensPanel: View {
    @ObservedObject var model: AppModel
    @AppStorage("ui.h.screens") private var hScreens: Double = 0
    private var screensAuto: CGFloat { CGFloat(min(max(model.viewSeatOutputs.count, 2), 8)) * 40 + 40 }
    /// The rows' frames (window coordinates) and the box being dragged from the empty part below them.
    @State private var rowFrames: [String: CGRect] = [:]
    @State private var band: CGRect?
    @State private var bandBase: Set<String>?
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


    /// Right-click: send this Screen to a display, or gather every Screen of the seat on one display.
    @ViewBuilder private func displayMenus(_ o: OutputConfig, ids: [String]) -> some View {
        let n = max(model.screenShort.count, 1)
        Menu(L("このディスプレイへ移動", "Send to Display")) {
            ForEach(0..<n, id: \.self) { i in
                Button((o.screen == i ? "● " : "") + (i < model.screenShort.count ? model.screenShort[i] : "Display \(i + 1)")) { model.sendOutputs(ids, toDisplay: i) }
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
        let picked = model.pickedOutputs.contains(o.id)
        let accent = Color(nsColor: picked ? UIColors.selectText : UIColors.seatEdit)
        HStack {
            // The eye column (Adobe): the Screen's window shown / hidden. Hidden keeps the Screen, its Layers and playback.
            Button { model.setOutputHidden(o.id, !o.hidden) } label: {
                Image(systemName: o.hidden ? "eye.slash" : "eye").font(.system(size: 13))
                    .frame(width: 20)
                    .foregroundColor(picked ? Color(nsColor: UIColors.selectText) : (o.hidden ? .secondary : .primary))
            }
            .buttonStyle(.plain)
            .disabled(model.isViewingOtherSeat)
            .help(o.hidden ? L("この Screen の窓は隠れている。押すと出す（Screen・Layer・再生はそのまま）", "This screen's window is hidden. Press to show it (the screen, layers and playback are unchanged)")
                           : L("押すと、この Screen の窓を隠す（Screen・Layer は消えず、再生の同期は続く）", "Press to hide this screen's window (the screen and layers stay and playback stays in sync)"))
            ScreenThumb(output: o, clips: model.show.clips, width: 40)
                .opacity(o.hidden ? 0.4 : 1)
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
                    .simultaneousGesture(TapGesture().onEnded { model.clickScreenRow(o.id); model.deleteTarget = nil; model.arrowTarget = nil })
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
            // Which display this Screen is on, changed here in the row (Akira 2026-12-07).
            Menu {
                ForEach(0..<max(model.screenNames.count, o.screen + 1), id: \.self) { i in
                    Button((o.screen == i ? "● " : "") + (i < model.screenShort.count ? model.screenShort[i] : "Display \(i + 1)" + L("（つながっていない）", " (not connected)"))) {
                        model.sendOutputs([o.id], toDisplay: i)
                    }
                }
            } label: {
                HStack(spacing: 3) {
                    Text("Display \(o.screen + 1)").font(.caption).lineLimit(1)
                    Image(systemName: "chevron.down").font(.system(size: 7, weight: .bold))
                }
                .foregroundColor(picked ? Color(nsColor: UIColors.selectText) : Color.primary.opacity(0.75))
            }
            // .button + .plain keeps the label's own colour (a borderless Menu tinted it green: unreadable on the green row).
            .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
            .disabled(model.isViewingOtherSeat)
            .help((o.screen < model.screenNames.count ? model.screenNames[o.screen] + "\n" : "") + L("押すと、この Screen を出す Display を選ぶ", "Press to choose the display this screen plays on"))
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
        .selectedRow(picked) { model.clickScreenRow(o.id); model.deleteTarget = nil; model.arrowTarget = nil }
        .contextMenu {
            if !model.isViewingOtherSeat {
                // Right-click on one of several picked Screens acts on all of them; on another row, on that row only (like Finder).
                let picks = model.pickedOutputs
                let ids = picks.count > 1 && picks.contains(o.id) ? picks : [o.id]
                let many = ids.count > 1
                let cfg = model.editOutputs.filter { ids.contains($0.id) }
                if many {
                    Text(L("\(ids.count) つの Screen", "\(ids.count) screens"))
                } else {
                    Button(L("名前を変える", "Rename")) { renameText = o.name; renamingOutput = o.id }
                }
                let allHidden = cfg.allSatisfy(\.hidden)
                Button(allHidden ? L("窓を出す", "Show Windows") : L("窓を隠す", "Hide Windows")) { model.setOutputsHidden(ids, !allHidden) }
                let allFull = cfg.allSatisfy(\.fullscreen)
                Button(allFull ? L("全画面をやめる", "Leave Full Screen") : L("全画面にする", "Full Screen")) { model.setOutputsFullscreen(ids, !allFull) }
                Divider()
                Button(many ? L("Screen を複製（\(ids.count) つ）", "Duplicate \(ids.count) Screens") : L("Screen を複製", "Duplicate Screen")) { model.duplicateOutputs(ids) }
                if model.show.seats.count > 1 {
                    if model.show.outputs.count > ids.count {
                        Menu(L("別の Seat へ移す（元からは無くなる）", "Move to Seat (leaves this seat)")) {
                            ForEach(model.show.seats.filter { $0.id != model.show.seatID }) { st in
                                Button(model.seatMenuTitle(st)) { model.moveOutputs(ids, toSeat: st.id) }
                            }
                        }
                    }
                    Menu(L("別の Seat へ複製（元にも残る）", "Copy to Seat (stays here too)")) {
                        ForEach(model.show.seats.filter { $0.id != model.show.seatID }) { st in
                            Button(model.seatMenuTitle(st)) { model.duplicateOutputs(ids, toSeat: st.id) }
                        }
                    }
                }
                Divider()
                displayMenus(o, ids: ids)
                Divider()
                Button(many ? L("Screen \(ids.count) つを消す…", "Delete \(ids.count) Screens…") : L("Screen を消す…", "Delete Screen…"), role: .destructive) { model.removeOutputs(ids) }
                    .disabled(model.show.outputs.count <= ids.count)
            }
        }
    }

    var body: some View {
        ScrollView { content }
    }

    @ViewBuilder private var content: some View {
        VStack(alignment: .leading, spacing: 6) {
        // The header is the master strip of the whole Seat's Screens, the same form as the Audio header: a large
        // icon on the left (all windows hide / show), a bold title with a caption, its own band, and the
        // all-screens full-screen button on the right, above the row buttons (Akira 2026-12-08).
        let multi = !model.isViewingOtherSeat && model.editOutputs.count > 1
        HStack(spacing: 10) {
            if multi {
                let hn = model.editOutputs.filter(\.hidden).count
                Button { model.setAllHidden(!model.allHidden) } label: {
                    Image(systemName: model.allHidden ? "eye.slash.fill" : (hn > 0 ? "eye.circle.fill" : "eye.fill"))
                        .font(.system(size: 18))
                        .foregroundColor(hn > 0 ? Color(nsColor: UIColors.seatEdit) : .primary).frame(width: 28, height: 24)
                }
                .buttonStyle(BlenderButtonStyle())
                .help(model.allHidden ? L("すべての Screen の窓を出す", "Show all screen windows")
                                      : L("すべての Screen の窓を隠す（一部だけ隠れているときも全部隠す）。Screen・Layer・再生は続く", "Hide all screen windows (also when only some are hidden). Screens, layers and playback go on"))
            }
            VStack(alignment: .leading, spacing: 1) {
                Text("Screens").font(.system(size: 14, weight: .bold))
                Text(L("全体（この Seat の全 Screen）", "Master (all Screens of this Seat)")).font(.caption2).foregroundColor(.secondary)
            }
            Spacer(minLength: 0)
            if multi {
                // Parent switch of the row buttons: all on / all off; half-filled while only some are on.
                let n = model.editOutputs.filter(\.fullscreen).count
                FullscreenButton(state: model.allFullscreen ? .on : (n > 0 ? .some : .off), onRow: false,
                                 help: model.allFullscreen ? L("すべての Screen が全画面。押すと全部やめる", "All screens are full screen. Press to leave full screen on all")
                                                           : L("押すと、すべての Screen を全画面にする（一部だけ全画面のときも全部にする）。同じ Display の Screen は最後の 1 つだけが全画面になる", "Press to make all screens full screen (also when only some are). Of screens on one display only the last becomes full screen")) {
                    model.setAllFullscreen(!model.allFullscreen)
                }
            }
        }
        .padding(.horizontal, 8).padding(.vertical, 6)
        .background(RoundedRectangle(cornerRadius: 6).fill(Color.primary.opacity(0.08)))
        List {
            ForEach(model.viewSeatOutputs) { o in
                outputRow(o)
                    .background(GeometryReader { g in Color.clear.preference(key: ScreenRowFramesKey.self, value: [o.id: g.frame(in: .global)]) })
            }
            // The empty part under the rows: drag from it to pick the rows the box touches (⇧ / ⌘ add to the picked ones).
            Color.clear.frame(maxWidth: .infinity, minHeight: 24).contentShape(Rectangle()).listRowSeparator(.hidden)
                .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                    .onChanged { g in
                        let r = CGRect(x: min(g.startLocation.x, g.location.x), y: min(g.startLocation.y, g.location.y),
                                       width: abs(g.location.x - g.startLocation.x), height: abs(g.location.y - g.startLocation.y))
                        if bandBase == nil {
                            let f = NSEvent.modifierFlags
                            bandBase = f.contains(.shift) || f.contains(.command) ? Set(model.pickedOutputs) : []
                        }
                        band = r
                        let touched = Set(rowFrames.filter { $0.value.intersects(r) }.map(\.key))
                        model.pickScreens(Array(touched.union(bandBase ?? [])))
                    }
                    .onEnded { _ in band = nil; bandBase = nil })
        }
        .onPreferenceChange(ScreenRowFramesKey.self) { rowFrames = $0 }
        .overlay(GeometryReader { g in
            if let b = band {
                let o = g.frame(in: .global)
                Rectangle().fill(Color.accentColor.opacity(0.15))
                    .overlay(Rectangle().stroke(Color.accentColor, lineWidth: 1))
                    .frame(width: b.width, height: b.height)
                    .position(x: b.midX - o.minX, y: b.midY - o.minY)
            }
        }.allowsHitTesting(false))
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
        }
    }
}
