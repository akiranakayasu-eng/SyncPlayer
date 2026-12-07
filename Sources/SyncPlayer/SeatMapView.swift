import SwiftUI

/// View ▸ Seat Map (⇧⌘M): every seat of the show at a glance, with the machine in it, whether it is
/// heard and following, its offset, version, role and kind (Mac / Windows / iOS) (Akira 2026-11-28,
/// chosen on the card: its own window). Seats are added, copied, renamed, deleted and switched here (Akira 2026-12-03); screens and layers are in the control window.
/// On the master it shows every follower; on a follower only this Mac (the master alone hears all).
/// It stays open into the show on the control Mac's own display, never above an output, and is
/// closed only when it sits on a display with a full-screen output (regression 28). Opened over such a
/// display it moves to another one, or does not open when there is none.
struct SeatMapView: View {
    @ObservedObject var model: AppModel
    /// Inside the control window (under the preview, as a tab): no tabs of its own and no minimum size.
    var embedded = false
    @AppStorage("ui.seatMap.list") private var asList = false
    @State private var panelWidth: CGFloat = 1000
    /// 0 = Seat Map, 1 = Debug (the per-clip Status); kept per Mac.
    @AppStorage("ui.seatMap.tab") private var tab = 0
    /// The seat whose name is being typed (double-click the name), and the text.
    @State private var renamingSeat: String?
    @State private var renameText = ""
    /// The row selected in the list (highlighted); the right-click menu works on the row clicked.
    @State private var selectedSeat: String?
    /// The seat card a dragged Screen is over (highlighted as a place to drop).
    @State private var dropSeat: String?
    /// The list's column widths ("w0,w1,…"; 0 or empty = as wide as its words), set by dragging the
    /// line between the column names; double-click the line to put one back (Akira 2026-12-04).
    @AppStorage("ui.seatMap.cols") private var colSpec = ""
    @FocusState private var renameFocused: Bool

    /// One machine as the map shows it.
    struct Device: Identifiable {
        /// The position in the list: two Macs may have the same name (check 1 L1).
        var id = 0
        var name: String
        var os: String?          // "mac", "win", "ios", "linux", nil = not told
        var master: Bool
        var thisMac: Bool
        var err: Double?         // ms; nil = not known (or the master itself)
        var ver: String
        var warn: String?
        var seat: String?
        /// Something to look at: another version, more than 1 ms off, a problem, two in one seat.
        var issue: String?
        /// Another machine is in the same seat (shown by its own mark even when `issue` is something else).
        var clash = false
        /// This Mac is in No-Sync: it is nobody's master, so no crown and the role reads "No-Sync".
        var noSync = false
    }

    private static let errLimit = 1.0   // ms, above this the card turns orange

    private func kindSymbol(_ os: String?) -> String {
        switch os {
        case "win": return "pc"
        case "ios": return "ipad"
        case "linux": return "server.rack"
        default: return "laptopcomputer"
        }
    }
    private func kindName(_ os: String?) -> String {
        switch os {
        case "win": return "Windows"
        case "ios": return "iOS"
        case "linux": return "Linux"
        case "mac": return "Mac"
        default: return "Mac?"
        }
    }

    /// Every machine: this Mac first, then the followers the master hears.
    private func devices(ownErr: Double?) -> [Device] {
        let show = model.show
        var out: [Device] = []
        var me = Device(name: model.opts.name, os: "mac", master: model.isMaster && model.syncEnabled, thisMac: true,
                        err: model.isMaster ? nil : ownErr.map { abs($0) }, ver: AppModel.version, warn: nil,
                        seat: show.seat.name, issue: nil, noSync: !model.syncEnabled)
        // On a follower this Mac's own problem and offset count too (check 1 M2). The master's own row
        // has its own problems only: what it hears from the followers is in their rows.
        if !model.isMaster {
            if let w = model.problemNow() { me.issue = w }
            else if let e = me.err, e > Self.errLimit { me.issue = String(format: L("ずれ %.1f ms", "%.1f ms off"), e) }
        } else if let w = model.ownProblem() {
            me.issue = w   // the master's own movie or mask problem (check 2 N2)
        }
        out.append(me)
        /// Another machine: a version that differs (Macs only: Windows and iOS have their own numbers, the
        /// protocol number must match, not this one), its own problem, or an offset over the limit.
        func other(_ i: DeviceInfo) -> Device {
            // A machine that names no seat has not chosen one: it is listed apart as "no seat chosen" and is not
            // put in Seat A by default (Akira 2026-12-03: the Pi box landed in Seat A beside the Pro).
            let seat = i.seat
            var d = Device(name: i.name, os: i.os, master: i.master == true, thisMac: false, err: i.err.map { abs($0) },
                           ver: i.ver, warn: i.warn, seat: seat, issue: nil)
            let isMac = i.os == nil || i.os == "mac"
            if i.ver == "?" { d.issue = L("古い版", "old version") }
            else if isMac && i.ver != AppModel.version { d.issue = L("版 \(i.ver)", "another version \(i.ver)") }
            else if let w = i.warn { d.issue = w }
            else if let e = d.err, e > Self.errLimit { d.issue = String(format: L("ずれ %.1f ms", "%.1f ms off"), e) }
            return d
        }
        if model.isMaster {
            for p in model.peers {
                out.append(other(DeviceInfo(name: p.name, os: p.os, seat: p.seat, ver: p.ver, err: p.err, warn: p.warn)))
            }
        } else if let all = model.masterDevices {
            // The master's list has this Mac in it too: drop the first row that is this Mac (same name and seat).
            var skipped = false
            for i in all {
                if !skipped, i.master != true, i.name == model.opts.name, i.seat == nil || i.seat == show.seat.name { skipped = true; continue }
                out.append(other(i))
            }
        }
        // No list from the master: the machines heard saying they are here (presence, docs/protocol.md "Presence").
        if !model.isMaster, model.masterDevices == nil {
            let masterName = model.follower?.masterName
            for i in model.presenceDevices where i.name != masterName && i.name != model.opts.name { out.append(other(i)) }
        }
        // No list from the master (an older master, or not received yet): at least the master itself is known from its beacon.
        if !model.isMaster, model.masterDevices == nil, let f = model.follower, f.masterAlive, let n = f.masterName {
            out.append(Device(name: n, os: nil, master: true, thisMac: false, err: nil, ver: f.masterVer ?? "?", warn: nil, seat: nil, issue: nil))
        }
        // Two machines in one seat.
        let named = out.compactMap(\.seat)
        for i in out.indices {
            if let s = out[i].seat, show.seats.count > 1, named.filter({ $0 == s }).count > 1 {
                out[i].clash = true
                if out[i].issue == nil { out[i].issue = L("同じ Seat に 2 台（予備機なら問題なし）", "two in one seat (fine for a spare)") }
            }
        }
        for i in out.indices { out[i].id = i }
        return out
    }

    var body: some View {
        // Once a second for this Mac's own offset; the followers come with model.peers (at most once a second).
        TimelineView(.periodic(from: .now, by: 1)) { _ in
            let ownErr = model.transport.schedule != nil ? model.transport.maxError * 1000 : nil
            let devs = devices(ownErr: ownErr)
            VStack(alignment: .leading, spacing: 0) {
                header(devs)
                Divider()
                // A follower cannot change the show's seats (the master's show replaces its own): say it
                // here, where the buttons are, and offer the switch (Akira 2026-12-03: the buttons seemed dead).
                if !model.isMaster {
                    HStack(spacing: 8) {
                        Image(systemName: "info.circle.fill").foregroundColor(.orange)
                        Text(L("この Mac はフォロワーです。Seat の追加・複製・名前・削除・機器の移動は、マスターに頼んで行います（マスターが新しい版のとき）。",
                               "This Mac is a follower. Adding, copying, renaming and deleting seats, and moving machines, are asked of the master (it must be this version)."))
                            .font(.caption)
                        Spacer(minLength: 8)
                        Button { model.setRoleByHand(master: true) } label: {
                            Label(L("マスターにする", "Make master"), systemImage: "crown.fill").font(.caption.weight(.semibold))
                        }
                        .buttonStyle(BlenderButtonStyle())
                    }
                    .padding(.horizontal, 14).padding(.vertical, 8)
                    .background(Color.orange.opacity(0.15))
                }
                if !model.isMaster && model.masterDevices == nil {
                    Text(L("この Mac と、ネットワークで聞こえる機器（マスターのビーコンと、各機器の存在の放送）を出しています。マスターから一覧が来ない（マスターが古い版か、まだ受け取っていない）。",
                           "Showing this Mac and the machines heard on the network (the master's beacon and each machine's presence message): no list from the master (an older version, or not received yet)."))
                        .font(.caption).foregroundColor(.secondary)
                        .padding(.horizontal, 14).padding(.top, 10)
                }
                // Seat Map / Debug as tabs (Akira 2026-12-01): Debug is the control window's Status (per clip).
                if !embedded {
                BlenderTabs(items: [(0, "Seat Map"), (1, "Debug")], selection: $tab, spread: false, reorderKey: "seatwin")
                    .padding(.horizontal, 14).padding(.vertical, 8)
                }
                if tab == 1 && !embedded {
                    VStack(alignment: .leading, spacing: 8) {
                        DebugHeadline(status: model.status)
                        StatusText(status: model.status)
                    }
                    .padding(.horizontal, 14).padding(.bottom, 12)
                } else {
                ScrollView {
                    if asList {
                        // Narrow panel: the table keeps its columns (header and rows share them) and scrolls sideways.
                        ScrollView(.horizontal) { list(devs).fixedSize(horizontal: true, vertical: false) }
                    } else { cards(devs) }
                    loose(devs)
                }
                }
            }
        }
        .background(GeometryReader { g in
            Color.clear.onAppear { panelWidth = g.size.width }.onChange(of: g.size.width) { panelWidth = $0 }
        })
        .frame(minWidth: embedded ? 0 : 460, minHeight: embedded ? 0 : 300)
        .background(Color(nsColor: UIColors.base))
    }

    // MARK: header

    private func header(_ devs: [Device]) -> some View {
        let seats = model.show.seats
        let filled = seats.filter { s in devs.contains { $0.seat == s.name } }.count
        let errs = devs.compactMap(\.err)
        let known = Set(seats.map(\.name))
        // A machine without a seat counts too (its dot is orange, check 2 N3).
        let issues = devs.filter { $0.issue != nil || $0.seat == nil || !known.contains($0.seat!) }.count
        // Compact by the panel's measured width (not ViewThatFits: with it the cards / list buttons did not
        // respond, Akira 2026-12-04).
        return headerRow(devs, seats: seats, filled: filled, errs: errs, issues: issues, compact: panelWidth < 560)
            .padding(.horizontal, 14).padding(.vertical, 8)
    }

    /// One line, never wrapped: if the full row does not fit, the compact one drops the stat names and
    /// the "Seat" word of the add button (Akira 2026-12-04: the header broke into two lines when narrow).
    private func headerRow(_ devs: [Device], seats: [Seat], filled: Int, errs: [Double], issues: Int, compact: Bool) -> some View {
        HStack(spacing: compact ? 10 : 16) {
            stat("Seats", "\(seats.count)", compact: compact)
            // A follower without the master's list hears only itself: the other seats are not "offline", they are unknown.
            let heard = model.isMaster || model.masterDevices != nil
            stat("Online", heard ? "\(filled)/\(seats.count)" : "—", bad: heard && filled < seats.count, compact: compact)
            stat("Max error", errs.max().map { String(format: "%.1f ms", $0) } ?? "—",
                 bad: (errs.max() ?? 0) > Self.errLimit, compact: compact)
            if issues > 0 {
                Label("\(issues)", systemImage: "exclamationmark.triangle.fill")
                    .foregroundColor(.orange).font(.callout.weight(.semibold)).lineLimit(1).fixedSize()
                    .help(L("確かめることがある機器の数", "Machines that need a look"))
            }
            Spacer()
            // Seats are added, copied, renamed, deleted and switched here (Akira 2026-12-03). The master
            // alone edits the show's seats; on a follower the buttons say so.
            Button { anyDo { model.addSeat() } } label: {
                Group {
                    if compact { Image(systemName: "plus") } else { Label("Seat", systemImage: "plus") }
                }.font(.callout.weight(.semibold)).lineLimit(1).fixedSize()
            }
            .buttonStyle(BlenderButtonStyle())
            .help(model.isMaster ? L("Seat を足す（Mac をもう 1 台使うとき）", "Add a seat (for another Mac)")
                                 : L("マスターに頼んで Seat を足す", "Ask the master to add a seat"))
            BlenderTabs(items: [(false, "square.grid.2x2"), (true, "list.bullet")], selection: $asList, icons: true, spread: false)
                .help(L("札で並べる / 一覧で並べる", "Cards / List"))
        }
    }

    private func stat(_ title: String, _ value: String, bad: Bool = false, compact: Bool = false) -> some View {
        HStack(spacing: 5) {
            if !compact { Text(title).foregroundColor(.secondary) }
            Text(value).font(.system(.callout, design: .monospaced).weight(.semibold))
                .foregroundColor(bad ? .orange : .primary)
        }
        .font(.callout).lineLimit(1).fixedSize()
        .help(title)
    }

    // MARK: cards

    private func cards(_ devs: [Device]) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 210), spacing: 12)], spacing: 12) {
            ForEach(Array(model.show.seats.enumerated()), id: \.element.id) { i, seat in
                card(index: i, seat: seat, devs: devs.filter { $0.seat == seat.name })
            }
            addCard
        }
        .padding(14)
    }

    /// The dashed card at the end of the cards: add a seat.
    private var addCard: some View {
        Button { anyDo { model.addSeat() } } label: {
            VStack(spacing: 6) {
                Image(systemName: "plus").font(.title2.weight(.semibold))
                Text(L("Seat を足す", "Add seat")).font(.caption)
            }
            .foregroundColor(.secondary)
            .frame(maxWidth: .infinity, minHeight: 90)
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.secondary.opacity(0.6), style: StrokeStyle(lineWidth: 1, dash: [5, 4])))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(L("Seat を足す（Mac をもう 1 台使うとき）", "Add a seat (for another Mac)"))
    }

    private func finishRename(_ id: String) {
        renamingSeat = nil
        model.renameSeat(id, renameText)
    }

    /// Adding, copying, renaming and deleting seats change the show, which the master owns: a follower's model asks the master (ping rq).
    private func anyDo(_ f: () -> Void) { f() }

    /// The seat's theme colour (After Effects' label colours): what its follower's window is coloured in. Master or follower.
    @ViewBuilder private func colorItems(_ seat: Seat) -> some View {
        ForEach(Array(UIColors.labels.enumerated()), id: \.offset) { i, c in
            Button { model.setSeatColor(seat.id, i) } label: {
                Label { Text((i == (seat.color ?? UIColors.defaultLabel) ? "✓ " : "") + L(c.ja, c.en)) } icon: { Image(nsImage: UIColors.labelSwatch(i)) }
            }
        }
    }
    private func colorDot(_ seat: Seat) -> some View {
        Menu { colorItems(seat) } label: { Image(nsImage: UIColors.labelSwatch(seat.color ?? UIColors.defaultLabel)) }
            .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
            .help(L("この Seat の色（フォロワーの画面の色）。押すと選べる（標準は橙）", "This seat's colour (its follower's window). Click to choose (default: orange)"))
    }

    /// The seat's actions: the ⋯ menu and the right-click menu share it.
    @ViewBuilder private func seatMenu(_ seat: Seat) -> some View {
        Menu(L("Seat の色", "Seat Colour")) { colorItems(seat) }
        Button(L("名前を変える", "Rename")) { anyDo { renameText = seat.name; renamingSeat = seat.id } }
        Button(L("複製", "Duplicate")) { anyDo { model.duplicateSeat(seat.id) } }
        Button(L("この Seat の Screens を見て直す", "Edit This Seat's Screens")) { model.viewSeat(seat.id) }
            .disabled(seat.name == model.viewSeatName)
        Button(L("この Mac をこの Seat にする", "Make This Mac This Seat")) { model.switchSeat(seat.id) }
            .disabled(seat.id == model.show.seatID)
        Divider()
        Button(L("Seat を消す…", "Delete Seat…"), role: .destructive) { anyDo { model.deleteSeat(seat.id) } }
            .disabled(model.show.seats.count < 2)
    }

    /// A Screen dragged onto a seat's card: moved there (Option held: a copy stays in the old seat too). The master does it
    /// at once; a follower asks the master like the menu does (the same functions).
    private func dropScreens(_ items: [String], onto seat: Seat) -> Bool {
        let ids = items.compactMap { $0.hasPrefix("screen:") ? String($0.dropFirst(7)) : nil }
        guard !ids.isEmpty else { return false }
        let copy = NSEvent.modifierFlags.contains(.option)
        var did = false
        for id in ids {
            guard let from = model.show.seats.first(where: { $0.outputs.contains { $0.id == id } }), from.id != seat.id else { continue }
            if copy { model.duplicateOutput(id, toSeat: seat.id) } else { model.moveOutput(id, toSeat: seat.id) }
            did = true
        }
        return did
    }

    private func card(index: Int, seat: Seat, devs: [Device]) -> some View {
        let master = devs.contains { $0.master }
        let issue = devs.contains { $0.issue != nil }
        let empty = devs.isEmpty
        let layers = seat.outputs.reduce(0) { $0 + $1.layers.count }
        let edge: Color = issue ? .orange : master ? Color(nsColor: UIColors.masterText) : Color.secondary.opacity(0.35)
        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 5) {
                colorDot(seat)
                if renamingSeat == seat.id {
                    TextField("", text: $renameText)
                        .renameFieldStyle()
                        .font(.headline)
                        .focused($renameFocused)
                        .onSubmit { finishRename(seat.id) }
                        .onExitCommand { renamingSeat = nil }
                        .onChange(of: renameFocused) { f in if !f && renamingSeat == seat.id { if FieldEsc.recent { renamingSeat = nil } else { finishRename(seat.id) } } }
                        .onAppear { renameFocused = true }
                } else {
                    Text(seat.name).font(.headline).lineLimit(1)
                        .onTapGesture(count: 2) { anyDo { renameText = seat.name; renamingSeat = seat.id } }
                        .help(L("ダブルクリックで名前を変える", "Double-click to rename"))
                }
                if master { Image(systemName: "crown.fill").foregroundColor(Color(nsColor: UIColors.masterText)).font(.caption) }
                Spacer()
                Text("Seat \(index + 1)").font(.caption2).foregroundColor(.secondary)
                IconButton(seat.name == model.viewSeatName ? "pencil.circle.fill" : "pencil.circle", seat.name == model.viewSeatName ? L("いま Screens とレイヤーに出している Seat", "The seat shown in Screens and Layers") : L("この Seat の Screens を見て直す（再生はこの Mac の Seat のまま）", "Look at and edit this seat's screens (this Mac keeps playing its own seat)")) { model.viewSeat(seat.id) }
                .disabled(seat.name == model.viewSeatName)
                IconButton("trash", L("この Seat を消す（⌘Z で戻せる）", "Delete this seat (⌘Z brings it back)")) { anyDo { model.deleteSeat(seat.id) } }
                    .disabled(model.show.seats.count < 2)
                Menu { seatMenu(seat) } label: { Image(systemName: "ellipsis") }
                    .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                    .help(L("Seat の操作", "Seat actions"))
            }
            screens(seat, on: !empty)
            if empty {
                HStack(spacing: 6) {
                    dot(.gray)
                    Text(model.isMaster || model.masterDevices != nil ? L("機器なし", "No machine") : L("マスターで見る", "See it on the master"))
                        .font(.caption).foregroundColor(.secondary)
                }
            }
            ForEach(devs) { d in
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        dot(d.issue != nil ? .orange : roleColor(d))
                        Image(systemName: kindSymbol(d.os)).help(kindName(d.os))
                        Text(d.name + (d.thisMac ? L("（この Mac）", " (this Mac)") : "")).lineLimit(1).truncationMode(.middle)
                        assignMenu(d)
                    }
                    .font(.caption)
                    screenPick(d, note: true).font(.caption)
                    HStack(spacing: 10) {
                        Text(d.master ? L("基準", "ref") : d.err.map { String(format: "%.1f ms", $0) } ?? "—")
                        Text(d.ver).lineLimit(1).truncationMode(.tail)
                        Text("Layers \(layers)")
                    }
                    .font(.system(size: 10, design: .monospaced)).foregroundColor(.secondary)
                    if d.clash, d.issue != nil, d.issue != L("同じ Seat に 2 台（予備機なら問題なし）", "two in one seat (fine for a spare)") {
                        Text("⚠︎ " + L("同じ Seat に 2 台（予備機なら問題なし）", "two in one seat (fine for a spare)")).font(.caption2).foregroundColor(.orange).lineLimit(2)
                            .warningHelp("same seat")
                    }
                    if let s = d.issue {
                        Text("⚠︎ " + s).font(.caption2).foregroundColor(.orange).lineLimit(2)
                            .warningHelp(s).help(L("押すと、何が起きたかと直し方が出る", "Click to see what happened and how to fix it"))
                    }
                }
            }
            if seat.id != model.show.seatID {
                IconButton("arrow.left.arrow.right", L("この Mac をこの Seat にする（Screen・レイヤー・音がこの Seat のものになる）", "Make this Mac this seat (its screens, layers and sound)")) { model.switchSeat(seat.id) }
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .background(empty ? Color.clear : Color(nsColor: UIColors.panel))
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .strokeBorder(edge, style: StrokeStyle(lineWidth: master || issue ? 2 : 1, dash: empty && (model.isMaster || model.masterDevices != nil) ? [5, 4] : []))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .strokeBorder(Color(nsColor: UIColors.seatEdit), lineWidth: 3)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color(nsColor: UIColors.seatEdit).opacity(0.12)))
                .opacity(dropSeat == seat.id ? 1 : 0)
        )
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .dropDestination(for: String.self) { items, _ in dropScreens(items, onto: seat) } isTargeted: { dropSeat = $0 ? seat.id : (dropSeat == seat.id ? nil : dropSeat) }
        .contextMenu { seatMenu(seat) }
    }

    /// The seat's screens as small 16:9 boxes (S1, S2 …), hatched when no machine is in the seat.
    private func screens(_ seat: Seat, on: Bool) -> some View {
        HStack(spacing: 6) {
            if seat.outputs.isEmpty {
                Text(L("Screen なし", "No screens")).font(.caption2).foregroundColor(.secondary)
            }
            ForEach(Array(seat.outputs.prefix(6).enumerated()), id: \.offset) { i, o in
                ZStack(alignment: .bottomLeading) {
                    RoundedRectangle(cornerRadius: 3)
                        .fill(on ? Color(nsColor: UIColors.editable).opacity(0.25) : Color.secondary.opacity(0.12))
                    RoundedRectangle(cornerRadius: 3).strokeBorder(Color.secondary.opacity(0.4))
                    Text("S\(i + 1)").font(.system(size: 9, weight: .semibold)).padding(3)
                }
                .aspectRatio(16 / 9, contentMode: .fit)
                .frame(maxWidth: 70)
                .draggable("screen:" + o.id) {
                    Text(o.name).font(.caption.bold()).padding(.horizontal, 8).padding(.vertical, 3)
                        .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: UIColors.seatEdit)))
                        .foregroundColor(Color(nsColor: UIColors.seatEditText))
                }
                .help(o.name + "\n" + L("ほかの Seat のカードへドラッグすると、その Seat へ移す（Option を押しながら落とすと複製）", "Drag onto another seat's card to move it there (hold Option while dropping to copy)"))
            }
            if seat.outputs.count > 6 { Text("+\(seat.outputs.count - 6)").font(.caption2).foregroundColor(.secondary) }
        }
    }

    /// A healthy machine's dot follows its role, like the theme: the master green, a follower in its seat's colour (orange by default).
    private func roleColor(_ d: Device) -> Color {
        let i: Int
        if d.master { i = 8 } else { i = model.show.seats.first(where: { $0.name == d.seat })?.color ?? UIColors.defaultLabel }
        let c = UIColors.labels.indices.contains(i) ? UIColors.labels[i].dark : UIColors.labels[UIColors.defaultLabel].dark
        return Color(red: Double((c >> 16) & 0xff) / 255, green: Double((c >> 8) & 0xff) / 255, blue: Double(c & 0xff) / 255)
    }
    private func dot(_ c: Color) -> some View { Circle().fill(c).frame(width: 8, height: 8) }

    // MARK: list

    /// A list cell with the seat's menu on right-click (Akira 2026-12-03: also in the list).
    /// Another machine's seat is changed here, on the master: the master tells it (beacon) and it switches.
    /// Not for this Mac (use ⇄), the Pi box (it has no seats) or a machine the master cannot ask.
    @ViewBuilder private func assignMenu(_ d: Device) -> some View {
        if (model.isMaster || model.masterDevices != nil), !d.thisMac, !d.master, model.show.seats.count > 1 {   // A follower asks the master (ping mv). Pi boxes too: one that does not read `sa` just stays where it is
            // A box plays one clip alone: seats nobody else is in come first, and a taken seat carries a warning mark.
            let all = devices(ownErr: nil)
            let taken: (Seat) -> Bool = { st in all.contains { $0.seat == st.name && $0.name != d.name } }
            let ordered = d.os == "linux" ? model.show.seats.filter { !taken($0) } + model.show.seats.filter(taken) : model.show.seats
            Menu {
                ForEach(ordered) { st in
                    let busy = taken(st)
                    Button((busy ? "⚠︎ " : "") + L("にする: ", "Make it: ") + model.seatMenuTitle(st) + (busy ? L("（ほかの機器がいる）", " (other machines there)") : "")) { model.requestMove(machine: d.name, seat: st.name) }
                        .disabled(st.name == d.seat)
                }
            } label: { Image(systemName: "arrow.left.arrow.right") }
                .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                .help(L("この機器を別の Seat にする（その機器が自分で切り替わる）", "Move this machine to another seat (it switches by itself)") + (model.isMaster ? "" : L("（マスターに頼む）", " (asks the master)")))
        }
    }

    /// A one-screen device (Pi box, iOS) plays only one screen of its seat: say so, and let the master pick which.
    @State private var screenPickOpen: String?
    @ViewBuilder private func screenPick(_ d: Device, note: Bool) -> some View {
        if model.isMaster, !d.thisMac, let seat = d.seat, model.peers.first(where: { $0.name == d.name })?.screens == 1,
           let st = model.show.seats.first(where: { $0.name == seat }) {
            let cur = model.screenOf(machine: d.name, seat: seat)
            VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 6) {
            Button { screenPickOpen = d.name } label: {
                HStack(spacing: 3) {
                    Text(cur.map { $0.name } ?? L("Screen なし", "no screen")).font(.caption.weight(.semibold))
                    Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
                }
                .foregroundColor(Color(nsColor: UIColors.seatEdit))
            }
            .buttonStyle(.plain).fixedSize()
            .popover(isPresented: Binding(get: { screenPickOpen == d.name }, set: { if !$0 { screenPickOpen = nil } }), arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(L("映す Screen を選ぶ（小さな絵は各 Screen の最初の映像）", "Pick the screen to play (pictures are each screen's first frames)")).font(.caption2).foregroundColor(.secondary)
                    ForEach(st.outputs) { o in
                        Button { model.assignScreen(machine: d.name, screen: o); screenPickOpen = nil } label: {
                            HStack(spacing: 8) {
                                ScreenThumb(output: o, clips: model.show.clips, width: 96)
                                Text((o.id == cur?.id ? "● " : "") + o.name).font(.system(size: 12, weight: o.id == cur?.id ? .bold : .regular))
                                Spacer(minLength: 4)
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(10).frame(minWidth: 230)
            }
            .help(L("1 画面用の機器: Seat の Screen のうち、選んだ 1 つだけを映す（ほかの Screen は裏でも再生しない）。選ぶとすぐ切り替わる",
                    "One-screen device: plays only the one screen picked here (the other screens are not played, even in the background). Picking switches it at once"))
            Text(L("1 画面用", "1 screen")).font(.system(size: 10, weight: .bold)).lineLimit(1).fixedSize()
                .padding(.horizontal, 5).padding(.vertical, 1)
                .background(RoundedRectangle(cornerRadius: 4).fill(Color.secondary.opacity(0.25)))
                .help(L("この機器は 1 つの Screen しか映さない", "This device plays one screen only"))
            }
            if note, st.outputs.count > 1 {
                Text(L("※ほかの Screen は映さない", "other screens are not shown")).font(.caption2).foregroundColor(.secondary).lineLimit(2)
            }
            }
        }
    }

    private func menu<V: View>(_ v: V, _ seat: Seat, col: Int? = nil) -> some View {
        // No gaps between the cells (the grid spacing is 0, the cells carry the padding), so the selected row is
        // one continuous band (Akira 2026-12-03).
        // maxHeight too: a cell shorter than its row (text beside the ⇄ / trash buttons) is stretched to the
        // row's height, so the band has no gaps above or below it.
        v.padding(.horizontal, 7).padding(.vertical, 3)
            .lineLimit(1)
            .frame(width: col.flatMap { ColumnSpec.width(colSpec, $0) }, alignment: .leading)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .background(selectedSeat == seat.id ? Color(nsColor: UIColors.select).opacity(0.3) : Color.clear)
            .contentShape(Rectangle())
            .onTapGesture { selectedSeat = seat.id }
            .contextMenu { seatMenu(seat) }
    }

    /// The row's two icon buttons, as on the card: make this Mac the seat, delete the seat.
    private func rowActions(_ seat: Seat) -> some View {
        menu(HStack(spacing: 4) {
            IconButton(seat.name == model.viewSeatName ? "pencil.circle.fill" : "pencil.circle", seat.name == model.viewSeatName ? L("いま Screens とレイヤーに出している Seat", "The seat shown in Screens and Layers") : L("この Seat の Screens を見て直す（再生はこの Mac の Seat のまま）", "Look at and edit this seat's screens (this Mac keeps playing its own seat)")) { model.viewSeat(seat.id) }
                .disabled(seat.name == model.viewSeatName)
            IconButton("arrow.left.arrow.right", L("この Mac をこの Seat にする", "Make this Mac this seat")) { model.switchSeat(seat.id) }
                .disabled(seat.id == model.show.seatID)
            IconButton("trash", L("この Seat を消す（⌘Z で戻せる）", "Delete this seat (⌘Z brings it back)")) { anyDo { model.deleteSeat(seat.id) } }
                .disabled(model.show.seats.count < 2)
        }, seat)
        .frame(width: Self.actionsWidth)
    }

    static let actionsWidth: CGFloat = 96

    /// The Seat column: the name (double-click to rename in place) and the crown at its right.
    @ViewBuilder private func seatNameCell(_ seat: Seat, crown: Bool, dim: Bool, clash: Bool = false) -> some View {
        if renamingSeat == seat.id {
            TextField("", text: $renameText)
                .renameFieldStyle()
                .focused($renameFocused)
                .onSubmit { finishRename(seat.id) }
                .onExitCommand { renamingSeat = nil }
                .onChange(of: renameFocused) { f in if !f && renamingSeat == seat.id { if FieldEsc.recent { renamingSeat = nil } else { finishRename(seat.id) } } }
                .onAppear { renameFocused = true }
                .padding(.horizontal, 7).padding(.vertical, 3)
        } else {
            menu(HStack(spacing: 4) {
                // Icons keep their place at the right of the name and never shrink; the name shortens first.
                Text(seat.name).foregroundColor(dim ? .secondary : .primary).lineLimit(1).truncationMode(.tail)
                if crown { Image(systemName: "crown.fill").foregroundColor(Color(nsColor: UIColors.masterText)).fixedSize().layoutPriority(1) }
                if clash {
                    Image(systemName: "exclamationmark.triangle.fill").foregroundColor(.orange).font(.system(size: 10))
                        .fixedSize().layoutPriority(1)
                        .warningHelp("same seat")
                        .help(L("同じ Seat に 2 台。押すと説明", "Two in one seat. Click for details"))
                }
            }, seat, col: 0)
            .onTapGesture(count: 2) { selectedSeat = seat.id; anyDo { renameText = seat.name; renamingSeat = seat.id } }
            .help(L("ダブルクリックで名前を変える", "Double-click to rename"))
        }
    }

    private func list(_ devs: [Device]) -> some View {
        Grid(alignment: .leading, horizontalSpacing: 0, verticalSpacing: 0) {
            GridRow {
                ForEach(Array(["Seat", L("機器", "Machine"), L("種類", "Kind"), "Role", "Error", "Version", "Screens"].enumerated()), id: \.offset) { i, t in
                    ColumnTitle(title: t, index: i, count: 7, spec: $colSpec, fill: true)
                }
                // The buttons' column: same width as the rows' cells, so nothing shifts.
                Color.clear.frame(width: Self.actionsWidth, height: 1)
            }
            Divider().gridCellUnsizedAxes(.horizontal)
            ForEach(model.show.seats) { seat in
                let ds = devs.filter { $0.seat == seat.name }
                if ds.isEmpty {
                    GridRow {
                        seatNameCell(seat, crown: false, dim: true)
                        menu(HStack(spacing: 5) { dot(.gray); Text("—") }, seat, col: 1)
                        menu(Text("—"), seat, col: 2); menu(Text("—"), seat, col: 3); menu(Text("—"), seat, col: 4); menu(Text("—"), seat, col: 5)
                        menu(Text("\(seat.outputs.count)"), seat, col: 6)
                        rowActions(seat)
                    }
                    .foregroundColor(.secondary)
                }
                ForEach(ds) { d in
                    GridRow {
                        seatNameCell(seat, crown: d.master, dim: false, clash: d.clash)
                        menu(VStack(alignment: .leading, spacing: 2) { HStack(spacing: 5) { dot(d.issue != nil ? .orange : roleColor(d)); Text(d.name).lineLimit(1).truncationMode(.middle); assignMenu(d) }; screenPick(d, note: false) }, seat, col: 1)
                        menu(Text(kindName(d.os)), seat, col: 2)
                        menu(Text(d.noSync ? "No-Sync" : d.master ? "Master" : "Follower"), seat, col: 3)
                        menu(Text(d.master ? "—" : d.err.map { String(format: "%.1f ms", $0) } ?? "—")
                            .font(.system(size: 11, design: .monospaced)), seat, col: 4)
                        menu(Group { if let w = d.issue { Text("⚠︎ " + w).foregroundColor(.orange).lineLimit(1).warningHelp(w) } else { Text(d.ver).lineLimit(1) } }, seat, col: 5)
                        menu(Text("\(seat.outputs.count)"), seat, col: 6)
                        if ds.first?.id == d.id { rowActions(seat) } else { menu(Color.clear.frame(width: 1, height: 1), seat).frame(width: Self.actionsWidth) }
                    }
                }
            }
        }
        .font(.caption).lineLimit(1)
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // MARK: machines without a seat

    @ViewBuilder private func loose(_ devs: [Device]) -> some View {
        let names = Set(model.show.seats.map(\.name))
        let out = devs.filter { $0.seat == nil || !names.contains($0.seat!) }
        if !out.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                Text(L("Seat の無い機器", "Machines without a seat")).font(.caption.weight(.semibold)).foregroundColor(.secondary)
                ForEach(out) { d in
                    HStack(spacing: 6) {
                        dot(.orange)
                        Image(systemName: kindSymbol(d.os))
                        Text(d.name).lineLimit(1)
                        assignMenu(d)
                        Text(d.seat.map { L("Seat「\($0)」は展示に無い", "seat \"\($0)\" is not in this show") }
                             ?? L("Seat 未選択（Seat を言っていない。古い版か、別の展示も）", "no seat chosen (names no seat: an old version or another show)"))
                            .foregroundColor(.secondary)
                        if let w = d.issue { Text("⚠︎ " + w).foregroundColor(.orange).lineLimit(1).warningHelp(w) }
                    }
                    .font(.caption)
                }
            }
            .padding(.horizontal, 14).padding(.bottom, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// The top bar's state with every detail, wrapped (the bar itself shows a short form).
struct DebugHeadline: View {
    @ObservedObject var status: StatusModel
    var body: some View {
        HStack(alignment: .top, spacing: 6) {
            Circle()
                .fill(status.tone == 1 ? Color.green : status.tone == 2 ? Color.orange : Color.gray)
                .frame(width: 10, height: 10).padding(.top, 4)
            Text(status.headlineFull.isEmpty ? L("準備中", "Starting") : status.headlineFull.replacingOccurrences(of: " ・ ", with: "\n"))
                .font(.system(size: 12))
                .fixedSize(horizontal: false, vertical: true)
                .textSelection(.enabled)
            Spacer(minLength: 0)
        }
    }
}
