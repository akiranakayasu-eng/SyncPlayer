import SwiftUI
import AppKit
import UniformTypeIdentifiers

/// "1:23.5", "0:01:23" or "83.5" → seconds.
func parseTime(_ text: String) -> Double? {
    let half = text.applyingTransform(.fullwidthToHalfwidth, reverse: false) ?? text   // １：２３．５ too
    // Digits only read like an After Effects timecode, from the right: the last two are 1/100 s,
    // the two before them seconds, the rest minutes. "200" = 2 s, "1550" = 15.5 s, "10000" = 1:00.
    let digits = half.trimmingCharacters(in: .whitespaces)
    if !digits.isEmpty, digits.count <= 8, digits.allSatisfy(\.isASCII), digits.allSatisfy(\.isNumber), let n = Int(digits) {
        return Double(n / 10000) * 60 + Double((n / 100) % 100) + Double(n % 100) / 100
    }
    let parts = half.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "：", with: ":")
        .split(separator: ":", omittingEmptySubsequences: false).map { Double($0.trimmingCharacters(in: .whitespaces)) }
    guard !parts.isEmpty, parts.count <= 3, parts.allSatisfy({ $0 != nil && $0! >= 0 && $0!.isFinite }) else { return nil }
    return parts.reduce(0.0) { $0 * 60 + $1! }
}

func timeString(_ t: Double) -> String {
    let t = max(0, t.isFinite ? t : 0)
    let m = Int(t) / 60
    return String(format: "%d:%04.1f", m, t - Double(m * 60))
}

/// The control window: what is happening and playback on top; outputs, layers and movies on the
/// left; the selected output's preview and the detailed state in the middle; settings on the right
/// in three tabs (steps, adjusting the picture, the exhibition settings of this Mac); seats at the top left.
struct ControlView: View {
    @ObservedObject var model: AppModel
    let status: StatusModel
    @AppStorage("ui.sidebarWidth") private var sidebarWidth: Double = 250
    // The side columns can be hidden (⌘0 left, ⌥⌘0 right, or the buttons in the top bar; kept per Mac).
    @AppStorage("ui.hideLeft") private var hideLeft = false
    @AppStorage("ui.hideRight") private var hideRight = false
    @AppStorage("ui.hideStatus") private var hideStatus = false
    @AppStorage("ui.inspectorWidth") private var inspectorWidth: Double = 380
    /// The narrowest right column. The Cut editor's icon row wraps onto more lines and the sliders shrink,
    /// so Properties stays whole and usable down to here (Akira 2026-12-05).
    static let inspectorMin: Double = 260
    @AppStorage("ui.statusHeight") private var statusHeight: Double = 170
    /// The panel under the preview: 0 = Debug (Status), 1 = Seat Map; kept per Mac.
    @AppStorage("ui.bottomTab") private var bottomTab = 2
    /// Debug rows: wrap long lines (default) or keep one line with "…" at the end; kept per Mac.
    @AppStorage("ui.debugWrap") private var debugWrap = true

    var body: some View {
        VStack(spacing: 0) {
            TopBar(model: model, status: status)
                .padding(.horizontal, 12).padding(.vertical, 8)
                .panelSurface()
            if model.isViewingOtherSeat { SeatEditBand(model: model) }
            HStack(spacing: 0) {
                if !hideLeft {
                    Sidebar(model: model)
                        .frame(width: sidebarWidth)
                        .panelSurface()
                    // Drag the line to widen or narrow the left column (kept per Mac).
                    WidthHandle(width: $sidebarWidth, range: 200...520)
                }
                // Own line between the preview and Status (not VSplitView): it turns blue under the
                // pointer like the other handles, and the height is kept per Mac (Akira 2026-11-26).
                GeometryReader { geo in
                VStack(spacing: 0) {
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 6) {
                            Text(model.previewTitle).font(.caption).foregroundColor(.secondary)
                            SeatTag(model: model)
                        }
                        PreviewView(model: model)
                            .frame(minHeight: 160)
                            .overlay(Rectangle().stroke(Color(nsColor: UIColors.seatEdit), lineWidth: model.isViewingOtherSeat ? 3 : 0).allowsHitTesting(false))
                        PreviewBar(model: model)
                    }
                    .padding(8)
                    .frame(maxHeight: .infinity)
                    .panelSurface()
                    if !hideStatus {
                    HeightHandle(height: $statusHeight, auto: 170, range: 70...max(71, Double(geo.size.height) - 209), below: true,
                                 shown: max(70, min(statusHeight > 0 ? statusHeight : 170, Double(geo.size.height) - 209)))
                    VStack(alignment: .leading, spacing: 2) {
                        // Debug (the per-clip Status) and Seat Map as tabs in one place (Akira 2026-12-01).
                        HStack(spacing: 6) {
                            BlenderTabs(items: [(2, "Screens"), (1, "Seat Map"), (3, "Audio"), (0, "Debug")], selection: $bottomTab, spread: false, reorderKey: "bottom")
                            if bottomTab == 0 {
                            DebugLegend()
                            }
                            Spacer(minLength: 4)
                            if bottomTab == 0 {
                            Button { debugWrap.toggle() } label: { Image(systemName: "text.alignleft") }
                                .buttonStyle(BlenderButtonStyle(selected: debugWrap)).font(.caption)
                                .help(debugWrap ? L("折り返し中: 長い行を複数行で全部見せる。押すと 1 行に省略（…）", "Wrapping: long lines show in full over several rows. Click for one line with …")
                                                : L("1 行に省略中（…）: 全文は行にポインタを乗せるか選択。押すと折り返す", "One line with …: hover or select a row for the full text. Click to wrap"))
                            Button { StatusText.copyAll(status) } label: { Image(systemName: "doc.on.doc") }
                                .buttonStyle(BlenderButtonStyle()).font(.caption)
                                .help(L("Debug の全文をコピー（報告に貼れる）", "Copy the whole Debug text (to paste in a report)"))
                            Button { model.clearCounts() } label: { Label(L("数を 0 に", "Clear"), systemImage: "eraser") }
                                .buttonStyle(BlenderButtonStyle()).font(.caption)
                                .help(L("jumps・loops・dropped の数を 0 に戻す（再生には影響しない）。この画面は今の状態を毎回描き直すので、たまるのはこの数だけ", "Set jumps, loops and dropped back to 0 (playback is not affected). The rest is redrawn from the current state, so only these counts add up"))
                            }
                        }
                        if bottomTab == 0 { StatusText(status: status, wrap: debugWrap) } else if bottomTab == 1 { SeatMapView(model: model, embedded: true) } else if bottomTab == 3 { ScrollView { AudioSoundsList(model: model, inTab: true) } } else { ScreensPanel(model: model) }
                    }
                    .padding(.horizontal, 8).padding(.vertical, 4)
                    // The preview keeps at least 200 pt (the window is at least 600 tall).
                    .frame(height: CGFloat(max(70, min(statusHeight > 0 ? statusHeight : 170, Double(geo.size.height) - 209))))
                    .panelSurface()
                    }
                }
                }
                // Drag the line to widen or narrow the right column (kept per Mac; Akira 2026-12-03).
                if !hideRight { WidthHandle(width: $inspectorWidth, range: Self.inspectorMin...700, inverted: true).zIndex(1) }
                // Hidden by width, not removed, so its tabs and folds stay as they were (check 46 L1).
                Inspector(model: model)
                    // Never narrower than the toolbars inside need: a narrower frame centred the content and cut
                    // its left (the labels) off (Akira 2026-12-05). Anchored at the left edge.
                    .frame(width: hideRight ? 0 : CGFloat(max(inspectorWidth, Self.inspectorMin)), alignment: .leading)
                    .panelSurface()
                    .opacity(hideRight ? 0 : 1)
                    .allowsHitTesting(!hideRight)
                    .clipped()
            }
        }
        .padding(3)
        .background(Color(nsColor: UIColors.gap))
        .background(DarkScrollers().frame(width: 0, height: 0))
        .tint(Color(nsColor: UIColors.select))
        .accentColor(Color(nsColor: UIColors.select))
        .id(model.themeRev)
        .frame(minWidth: 900, minHeight: 600)
        // Hiding the left column also forgets what delete and ↑ ↓ act on (check 46 M2).
        .onChange(of: hideLeft) { h in if h { model.deleteTarget = nil; model.arrowTarget = nil } }
        .id(model.uiLang)   // redraw every part when the language changes
    }
}

struct StatusText: View {
    @ObservedObject var status: StatusModel
    var wrap = true
    /// Every row (and its "→ fix") as plain text on the clipboard.
    static func copyAll(_ status: StatusModel) {
        var out = status.lines.map { $0.text + ($0.fix.map { "\n  → " + $0 } ?? "") }
        if !status.headlineFull.isEmpty { out.insert(status.headlineFull, at: 0) }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(out.joined(separator: "\n"), forType: .string)
    }
    var body: some View {
        ScrollView(.vertical) {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(status.lines) { l in
                    StatusRow(line: l, wrap: wrap)
                        .background(l.id % 2 == 0 ? Color.secondary.opacity(0.08) : Color.clear)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
    }
}

/// The note above the rows: the same marks and colors as the rows themselves (Akira 2026-12-03).
struct DebugLegend: View {
    private func item(_ level: Int, _ words: String) -> some View {
        HStack(spacing: 3) {
            StatusMark(level: level)
            Text(words)
        }
    }
    var body: some View {
        HStack(spacing: 8) {
            item(1, L("よい", "OK"))
            item(2, L("見ておく", "check"))
            item(3, L("直す", "fix"))
            Text(L("→ のあとが対処", "After → is what to do"))
        }
        .font(.caption).foregroundColor(.secondary)
        .lineLimit(1).truncationMode(.tail)
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// The mark and color of a row's level (1 good, 2 check, 3 fix, 0 plain).
struct StatusMark: View {
    let level: Int
    var color: Color {
        switch level {
        case 1: return Color(nsColor: UIColors.ok)
        case 2: return Color(nsColor: UIColors.warn)
        case 3: return Color(nsColor: UIColors.bad)
        default: return .secondary
        }
    }
    var name: String {
        switch level {
        case 1: return "checkmark.circle.fill"
        case 2: return "exclamationmark.triangle.fill"
        case 3: return "xmark.octagon.fill"
        default: return "circle"
        }
    }
    var body: some View {
        Image(systemName: name).foregroundColor(color)
            .font(.system(size: 10)).frame(width: 14)
            .opacity(level == 0 ? 0.35 : 1)
    }
}

/// One row: a coloured mark, the line (wrapped by default), and below it what to do when something is wrong.
struct StatusRow: View {
    let line: StatusLine
    var wrap = true
    var color: Color {
        switch line.level {
        case 1: return Color(nsColor: UIColors.ok)
        case 2: return Color(nsColor: UIColors.warn)
        case 3: return Color(nsColor: UIColors.bad)
        default: return .secondary
        }
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                StatusMark(level: line.level)
                Text(line.text)
                    .font(.system(size: 11, weight: line.level >= 2 ? .semibold : .regular, design: .monospaced))
                    .foregroundColor(line.level == 3 ? Color(nsColor: UIColors.bad) : .primary)
                    .lineLimit(wrap ? nil : 1).truncationMode(.tail)
                    .fixedSize(horizontal: false, vertical: true)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .textSelection(.enabled)
            }
            if let fix = line.fix {
                Text("→ " + fix)
                    .font(.system(size: 11))
                    .foregroundColor(color)
                    .lineLimit(wrap ? nil : 1).truncationMode(.tail)
                    .fixedSize(horizontal: false, vertical: true)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.leading, 20)
                    .textSelection(.enabled)
            }
        }
        .padding(.horizontal, 4).padding(.vertical, 2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .help(wrap ? "" : line.text + (line.fix.map { "\n→ " + $0 } ?? ""))
    }
}

/// The key list window: groups with a heading, keys drawn as key caps, rows striped.
struct KeyListView: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                ForEach(AppModel.keyGroups, id: \.title) { g in
                    VStack(alignment: .leading, spacing: 0) {
                        Text(g.title).font(.system(size: 13, weight: .bold))
                            .padding(.bottom, 4)
                        ForEach(Array(g.keys.enumerated()), id: \.offset) { i, k in
                            HStack(spacing: 12) {
                                HStack(spacing: 4) {
                                    ForEach(k.key.components(separatedBy: "  "), id: \.self) { cap in
                                        Text(cap)
                                            .font(.system(size: 12, weight: .semibold, design: .monospaced))
                                            .padding(.horizontal, 6).padding(.vertical, 2)
                                            .background(RoundedRectangle(cornerRadius: 4).fill(Color.secondary.opacity(0.18)))
                                            .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color.secondary.opacity(0.4)))
                                    }
                                }
                                .frame(width: 150, alignment: .leading)
                                Text(k.what).font(.system(size: 13))
                                Spacer(minLength: 0)
                            }
                            .padding(.horizontal, 6).padding(.vertical, 4)
                            .background(i % 2 == 0 ? Color.secondary.opacity(0.07) : Color.clear)
                        }
                    }
                }
                Text(L("キーは、操作の窓で文字を入れていないときと、Screen で効きます。H を押すと Screen にもこの一覧が出ます。", "Keys work in the control window (when not typing) and on the screens. Press H to show this list on the screens too."))
                    .font(.caption).foregroundColor(.secondary)
            }
            .padding(16)
        }
        .frame(minWidth: 460, minHeight: 360)
    }
}

/// The role switch's tooltip: what on and off mean.
func isMaster_help(_ on: Bool) -> String {
    (on ? L("いま: マスター（この Mac が再生を決める）。", "Now: master (this Mac controls playback). ")
        : L("いま: フォロワー（マスターに付いていく）。", "Now: follower (follows the master). "))
    + L("入れるとマスター、切るとフォロワー（M キーでも切り替わる）。マスターは全台で 1 台だけ", "On = master, off = follower (M also switches). Only one master.")
}

/// A clearly pressable chip (Akira 2026-12-07): fill, a light border, a brighter fill on hover, a darker one while pressed.
struct ChipLook: ViewModifier {
    let fill: Color
    let text: Color
    var pressed = false
    @State private var hover = false
    func body(content: Content) -> some View {
        content
            .foregroundColor(text)
            .padding(.horizontal, 10).frame(height: 24)
            .background(RoundedRectangle(cornerRadius: 6).fill(fill).brightness(pressed ? -0.15 : (hover ? 0.12 : 0)))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(Color.white.opacity(hover ? 0.7 : 0.4), lineWidth: 1))
            .shadow(color: .black.opacity(pressed ? 0 : 0.35), radius: pressed ? 0 : 1.5, y: pressed ? 0 : 1)
            .offset(y: pressed ? 1 : 0)
            .onHover { hover = $0 }
    }
}
struct ChipButtonStyle: ButtonStyle {
    let fill: Color
    let text: Color
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.modifier(ChipLook(fill: fill, text: text, pressed: configuration.isPressed))
    }
}

/// Which seat the control window is editing (Akira 2026-12-05): a badge in the top row, "Seat B" tags on the
/// panels' titles, an orange band with a way back, and an orange frame on the Preview. Nothing shows while the
/// show has one seat; on this Mac's own seat only the grey badge "This Mac: Seat A".
struct EditSeatBadge: View {
    @ObservedObject var model: AppModel
    var body: some View {
        if model.show.seats.count > 1 {
            // "Screens: Seat A ▾": pick whose Screens the panels show and edit (the same menu as on the Screens tab).
            // This Mac keeps playing its own seat; its own seat is the one marked ●.
            let other = model.isViewingOtherSeat
            Menu {
                ForEach(model.show.seats) { st in
                    Button((st.id == model.show.seatID ? "● " : "") + model.seatMenuTitle(st)) { model.viewSeat(st.id) }
                }
            } label: {
                HStack(spacing: 4) {
                    if other { Image(systemName: "pencil") }
                    Text(model.show.seats.first(where: { $0.name == model.viewSeatName }).map { model.seatBarTitle($0) } ?? "Seat " + model.viewSeatName)
                    Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
                }
                .font(.system(size: 12, weight: .bold)).lineLimit(1).fixedSize()
                // Seat-linked UI is green (Akira 2026-12-05), whether this Mac's own seat or another one.
                .modifier(ChipLook(fill: Color(nsColor: UIColors.seatEdit), text: Color(nsColor: UIColors.seatEditText)))
            }
            .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
            .help(other ? L("いま編集している Seat の Screens。押すと別の Seat に切り替え（再生とプロジェクターはこの Mac の Seat のまま）", "Screens of the seat being edited. Click to switch seat (playback and projectors stay on this Mac's seat)")
                        : L("いま表示している Seat の Screens（この Mac が再生している Seat）。押すと別の Seat の Screens を見て直せる", "Screens of the seat shown (the one this Mac plays). Click to look at and edit another seat"))
        }
    }
}

/// A small "Seat B" tag for a panel's title while another seat is being edited.
struct SeatTag: View {
    @ObservedObject var model: AppModel
    /// The big one on the Screens row (Akira 2026-12-05: "小さめ、もっと大きくしてよい").
    var large = false
    var body: some View {
        if model.isViewingOtherSeat {
            Text("Seat " + model.viewSeatName)
                .font(.system(size: large ? 14 : 10, weight: .bold)).lineLimit(1).fixedSize()
                .foregroundColor(Color(nsColor: UIColors.seatEditText))
                .padding(.horizontal, large ? 10 : 6).padding(.vertical, large ? 3 : 1)
                .background(RoundedRectangle(cornerRadius: large ? 6 : 4).fill(Color(nsColor: UIColors.seatEdit)))
                .help(L("いま編集している Seat", "The seat being edited"))
        }
    }
}

/// "Back to Seat A": the one button for the way back, on the band and on the Screens row (same look, Akira 2026-12-05).
struct SeatBackButton: View {
    @ObservedObject var model: AppModel
    var body: some View {
        Button { model.viewSeat(nil) } label: {
            // Fixed height, content centred: the same space above and below.
            HStack(spacing: 6) {
                Image(systemName: "arrow.uturn.backward")
                Text(L("Seat \(model.show.seat.name) に戻る", "Back to Seat \(model.show.seat.name)"))
            }
            .font(.system(size: 12, weight: .bold)).lineLimit(1).fixedSize()
            .foregroundColor(Color(nsColor: UIColors.seatEdit))
            .padding(.horizontal, 12)
            .frame(height: 24)
            .background(RoundedRectangle(cornerRadius: 5).fill(Color.white))
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(Color(nsColor: UIColors.seatEdit), lineWidth: 1))
        }
        .buttonStyle(.plain)
        .help(L("この Mac の Seat の編集に戻る", "Go back to editing this Mac's seat"))
    }
}

/// The band under the top row while another seat is being edited, with the way back.
struct SeatEditBand: View {
    @ObservedObject var model: AppModel
    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            Image(systemName: "pencil")
            Text(L("Seat \(model.viewSeatName) を編集中", "Editing Seat \(model.viewSeatName)")).font(.system(size: 13, weight: .bold))
            Text(L("再生とプロジェクターは、この Mac の Seat \(model.show.seat.name) のまま", "Playback and projectors stay on this Mac's Seat \(model.show.seat.name)"))
                .font(.system(size: 12)).lineLimit(1).truncationMode(.tail).opacity(0.9)
            Spacer(minLength: 8)
            SeatBackButton(model: model)
        }
        .foregroundColor(Color(nsColor: UIColors.seatEditText))
        .padding(.horizontal, 12).padding(.vertical, 6)
        .frame(maxWidth: .infinity)
        .background(Color(nsColor: UIColors.seatEdit))
    }
}

struct RoleSwitch: View {
    let isMaster: Bool
    /// In No-Sync this Mac plays alone: there is no master or follower, so the switch is replaced by the word "No-Sync"
    /// (the same as Windows; click it to open Sync Settings).
    var sync: Bool = true
    var openSyncSettings: () -> Void = {}
    let set: (Bool) -> Void
    /// Amber for the master (Akira 2026-11-25: not blue; blue is for numbers to type, green/red for state).
    static let masterColor = Color(red: 0.96, green: 0.70, blue: 0.0)
    /// An on/off switch labelled only "Master" (Akira 2026-11-25): on = this Mac is the master (amber),
    /// off = follower (grey).
    var body: some View {
        if !sync {
            Button(action: openSyncSettings) {
                HStack(spacing: 5) {
                    Image(systemName: "arrow.triangle.2.circlepath").font(.system(size: 10, weight: .bold))
                    Text("No-Sync").font(.system(size: 12, weight: .bold))
                }
            }
                .buttonStyle(ChipButtonStyle(fill: Color(white: 0.38), text: .white))
                .help(L("No-Sync: この Mac だけで再生しています（マスター・フォロワーはありません）。クリックで Sync 設定を開く", "No-Sync: this Mac plays alone (no master or follower). Click to open Sync Settings"))
        } else {
        // A pulldown (Akira 2026-12-07): the word and the fill follow the role, like the theme: the master in orange,
        // a follower in its seat's colour (green by default), dark text on it.
        Menu {
            Button((isMaster ? "✓ " : "") + L("マスター", "Master")) { if !isMaster { set(true) } }
            Button((!isMaster ? "✓ " : "") + L("フォロワー", "Follower")) { if isMaster { set(false) } }
        } label: {
            HStack(spacing: 4) {
                Text(isMaster ? L("マスター", "Master") : L("フォロワー", "Follower")).font(.system(size: 12, weight: .bold))
                Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
            }
            .lineLimit(1).fixedSize()
            .modifier(ChipLook(fill: Color(nsColor: UIColors.select), text: Color(nsColor: UIColors.selectText)))
        }
        .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
        .help(L("Sync 中: 押すとマスター／フォロワーを切り替える", "Sync is on: click to switch Master / Follower"))
        }
    }
}

/// The layer being adjusted, at the top of the Properties tab: its number (1 = front) in a filled
/// badge, its name large, and the output it is on, so it is clear at a glance (Akira 2026-11-25).
struct SelectedLayerHeader: View {
    @ObservedObject var model: AppModel
    var body: some View {
        if let ix = model.selectedLayerIndex {
            let o = model.editOutputs[ix.o]
            let l = o.layers[ix.l]
            HStack(spacing: 8) {
                SeatTag(model: model)
                Text("\(o.layers.count - ix.l)")
                    .font(.system(size: 15, weight: .bold, design: .rounded))
                    .foregroundColor(Color(nsColor: UIColors.selectText))
                    .frame(minWidth: 26, minHeight: 26)
                    .background(RoundedRectangle(cornerRadius: 6).fill(Color.accentColor))
                VStack(alignment: .leading, spacing: 0) {
                    Text(l.name ?? model.clipName(l.clipID))
                        .font(.system(size: 14, weight: .semibold))
                        .lineLimit(1).truncationMode(.middle)
                    Text(L("レイヤー \(o.layers.count - ix.l) ・ \(o.name)", "Layer \(o.layers.count - ix.l) · \(o.name)") + (model.hasCut(l) ? " ・ ✂" : ""))
                        .font(.caption).foregroundColor(.secondary)
                        .lineLimit(1).truncationMode(.middle)
                }
                Spacer(minLength: 0)
            }
            .padding(8)
            .background(RoundedRectangle(cornerRadius: 8).fill(Color.accentColor.opacity(0.14)))
            .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color.accentColor.opacity(0.6), lineWidth: 1))
        } else {
            SectionTitle("Selected Layer")
        }
    }
}

extension View {
    /// A name being typed inside a list row: system text colour on the system text background, so it reads on
    /// Light and Dark, also on the orange selected row (whose text colour would otherwise reach the field; Akira 2026-12-05).
    func renameFieldStyle() -> some View {
        self.textFieldStyle(.plain)
            .foregroundColor(Color(nsColor: .textColor))
            .padding(.horizontal, 4).padding(.vertical, 1)
            .background(RoundedRectangle(cornerRadius: 3).fill(Color(nsColor: .textBackgroundColor)))
            .overlay(RoundedRectangle(cornerRadius: 3).stroke(Color(nsColor: .separatorColor), lineWidth: 1))
    }

    /// A list row chosen by a click and shown in light blue, also when the list is not focused
    /// (macOS greys out the built-in selection then; Akira 2026-11-25 asked for light blue).
    func selectedRow(_ on: Bool, select: @escaping () -> Void) -> some View {
        self.contentShape(Rectangle())
            .simultaneousGesture(TapGesture().onEnded { select() })
            .foregroundColor(on ? Color(nsColor: UIColors.selectText) : nil)
            .listRowBackground(
                RoundedRectangle(cornerRadius: 5)
                    .fill(on ? Color(nsColor: UIColors.select) : Color.clear)
                    .padding(.horizontal, 4))
    }
}

// MARK: top bar

/// The state of this Mac in words, with a coloured dot.
struct StatusBadge: View {
    @ObservedObject var status: StatusModel
    var body: some View {
        // Not enough room: the dot alone (the words are in the tooltip), never a word cut to "space…".
        let dot = Circle()
            .fill(status.tone == 1 ? Color.green : status.tone == 2 ? Color.orange : Color.gray)
            .frame(width: 10, height: 10)
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 6) {
                dot
                Text(status.headline.isEmpty ? L("準備中", "Starting") : status.headline)
                    .font(.system(size: 13, weight: .semibold))
                    .lineLimit(1).fixedSize()
            }
            dot
        }
        .padding(.horizontal, 10).padding(.vertical, 4)
        .background(Capsule().fill(Color.secondary.opacity(0.12)))
        .modifier(WarnIf(text: status.tone == 2 ? status.headlineFull : nil))
        .help(L("\(status.headlineFull)\n（この Mac がいま何をしているか。緑はそろって再生中、灰色は停止中、橙は確かめること。映像ごとの数字は真ん中の下の「詳しい状態」。「マスター待ち」が続くときは、同じネットワークにつながっているか、マスターの Mac で SyncPlayer が開いているか、初めて開いたときのローカルネットワークの許可を確かめる）", "\(status.headlineFull)\n(What this Mac is doing. Green: playing in sync, grey: stopped, orange: needs a look. Per-clip numbers are in Status below the preview. If it keeps waiting for the master, check the network, that SyncPlayer is open on the master, and the Local Network permission.)"))
    }
}

struct TopBar: View {
    @ObservedObject var model: AppModel
    @ObservedObject var status: StatusModel
    @AppStorage("ui.hideLeft") private var hideLeft = false
    @AppStorage("ui.hideRight") private var hideRight = false
    @AppStorage("ui.hideStatus") private var hideStatus = false
    @State private var dragging = false
    @State private var value = 0.0
    @State private var editingTime = false
    @State private var editingLoop = false
    @State private var loopText = ""
    @FocusState private var loopFocused: Bool

    /// Loop length typed in the time display: turns on "loop together" with that length (0 = auto).
    private func setLoopTyped(_ text: String) {
        guard let t = parseTime(text) else { model.notify(L("長さは 2000（20 秒）や 1:30 の形で", "Type the length like 2000 (20 s) or 1:30")); leaveField(); return }
        // Digits read like After Effects, so "20" is 0.2 s: ask for the right form instead of
        // looping every Mac at half a second.
        if t > 0 && t < 1 {
            model.notify(L("ループが 1 秒より短くなるので入れませんでした。20 秒なら 2000、1 分 30 秒なら 1:30 と打つ",
                           "Not set: shorter than 1 s. Type 2000 for 20 s, or 1:30"))
            leaveField(); return
        }
        setLoop(t <= 0 ? 0 : max(t, Show.minLoop))
    }

    @State private var loopScrub: Double?

    /// Loop every clip together at x seconds (0 = the longest clip).
    private func setLoop(_ x: Double) {
        var s = model.show
        s.loopTogether = true
        s.loopLength = x
        s.loopClip = nil   // a typed or dragged length no longer follows a clip
        if s != model.show { model.show = s }
        model.notify(x == 0 ? L("ループの長さ: いちばん長い映像に合わせる", "Loop length: the longest clip") : L("ループの長さ: \(timeString(x))", "Loop length: \(timeString(x))"))
        leaveField()
    }
    @State private var timeText = ""
    @FocusState private var timeFocused: Bool

    private func leaveField() {
        // Leave the field, so space and the arrows work again at once.
        DispatchQueue.main.async { NSApp.keyWindow?.makeFirstResponder(nil) }
    }

    private func jumpTyped(_ text: String) {
        if let t = parseTime(text) {
            model.master?.jump(to: t)
            if status.duration > 0, t >= status.duration {
                model.notify(L("尺（\(timeString(status.duration))）を超えたので、ループの中の位置へ折り返しました", "Past the length (\(timeString(status.duration))), so wrapped into the loop"))
            }
        } else {
            model.notify(L("位置は 200（2 秒）や 1:23.5 の形で", "Type the time like 200 (2 s) or 1:23.5"))
        }
        leaveField()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                // The master switch at the far left, the state to its right; seats are in the Seat Map
                // (Akira 2026-12-03): the tab under the preview, or ⇧⌘M.
                // Open / Save / Collect at the far left (Akira 2026-12-03).
                Button { model.newShow() } label: { Image(systemName: "doc.badge.plus") }
                    .buttonStyle(BlenderButtonStyle())
                    .help(L("新規ショー（⌘N）: Footage もない空のショーを作る。いまのショーは控えを保存する", "New Show (⌘N): an empty show with no Footage; the current show is kept as a copy"))
                Button { model.openShow() } label: { Image(systemName: "folder") }
                    .buttonStyle(BlenderButtonStyle())
                    .help(L("ショーを開く（⌘O）", "Open Show (⌘O)"))
                Button { model.saveShowAs() } label: { Image(systemName: "square.and.arrow.down") }
                    .buttonStyle(BlenderButtonStyle())
                    .help(L("別名で保存…（⌘S）。変更は開いているショーに自動で書き込まれます", "Save As… (⌘S). Changes are written to the open show automatically"))
                Button { model.showCollectWindow() } label: { Image(systemName: "shippingbox") }
                    .buttonStyle(BlenderButtonStyle())
                    .help(L("素材をまとめる（⇧⌘E）: ショーと映像・マスクを 1 つのフォルダか zip に写す。ほかの Mac へ運ぶとき", "Collect Files (⇧⌘E): copy the show, clips and masks into one folder or zip, to carry to other Macs"))
                Button { model.clearShow() } label: { Image(systemName: "eraser") }
                    .buttonStyle(BlenderButtonStyle())
                    .help(L("プロパティのクリア: ショー全体をクリア。全 Seat・全 Screen の Layer・Slice・設定・音をすべて消す（Footage は残る。⌘Z で戻せる）。この Screen だけではありません", "Clear Properties: clear the whole show: every layer, Slice, setting and sound of ALL seats and screens (Footage stays; ⌘Z undoes). Not just this screen"))
                Divider().frame(height: 18)
                EditSeatBadge(model: model)
                RoleSwitch(isMaster: model.isMaster, sync: model.syncEnabled, openSyncSettings: { model.showSyncSettingsWindow() }) { model.setRoleByHand(master: $0) }
                .help(isMaster_help(model.isMaster))
                if let why = model.passphraseProblem, model.syncWanted, !model.syncEnabled {
                    Button { model.showSyncSettingsWindow() } label: {
                        Label(L("合言葉を読めませんでした", "Passphrase unreadable"), systemImage: "exclamationmark.triangle.fill")
                            .font(.callout.bold()).foregroundColor(.red)
                    }
                    .buttonStyle(.plain).help(why)
                }
                StatusBadge(status: status)
                ControlChip(model: model)
                // The version at a glance (Akira 2026-12-07): small, digits only; the commit follows when built from source.
                Text("v" + AppModel.version).font(.system(size: 10, design: .monospaced)).foregroundColor(.secondary)
                    .lineLimit(1).fixedSize().layoutPriority(1)
                    .help(L("SyncPlayer のバージョン（括弧はビルドしたコミット）", "SyncPlayer version (the commit it was built from in brackets)"))
                Spacer(minLength: 8)
                Spacer(minLength: 0)
                Divider().frame(height: 18)
                // Hide or show the side columns, like the sidebar buttons in Xcode and Finder.
                Button { AppModel.toggleUI("ui.hideLeft") } label: { Image(systemName: "sidebar.left") }
                    .buttonStyle(BlenderButtonStyle(selected: !hideLeft))
                    .help(hideLeft ? L("左の欄を出す（⌘0）", "Show the left column (⌘0)") : L("左の欄を隠す（⌘0）", "Hide the left column (⌘0)"))
                Button { AppModel.toggleUI("ui.hideStatus") } label: { Image(systemName: "rectangle.bottomthird.inset.filled") }
                    .buttonStyle(BlenderButtonStyle(selected: !hideStatus))
                    .help(hideStatus ? L("詳しい状態を出す（⇧⌘Y）", "Show the status panel (⇧⌘Y)") : L("詳しい状態を隠す（⇧⌘Y）", "Hide the status panel (⇧⌘Y)"))
                Button { AppModel.toggleUI("ui.hideRight") } label: { Image(systemName: "sidebar.right") }
                    .buttonStyle(BlenderButtonStyle(selected: !hideRight))
                    .help(hideRight ? L("右の欄を出す（⌥⌘0）", "Show the right column (⌥⌘0)") : L("右の欄を隠す（⌥⌘0）", "Hide the right column (⌥⌘0)"))
            }
            HStack(spacing: 10) {
                // Transport as symbols only (Akira 2026-11-25: the icons say enough).
                HStack(spacing: 2) {
                    TransportButton("backward.end.fill", L("頭へ（R か ↑）", "Go to Start (R or ↑)")) { model.master?.jump(to: 0) }
                    TransportButton("gobackward.5", L("5 秒戻る（← で 1 コマ、shift+← で 1 秒）", "Back 5 s (← 1 frame, shift+← 1 s)")) { model.master?.jump(by: -5) }
                    TransportButton(status.playing ? "pause.fill" : "play.fill",
                                    L("再生・停止（space）。全部の Mac がいっしょに", "Play / Stop (space), on all Macs together"), big: true) { model.master?.togglePlay() }
                    TransportButton("goforward.5", L("5 秒進む（→ で 1 コマ、shift+→ で 1 秒）", "Forward 5 s (→ 1 frame, shift+→ 1 s)")) { model.master?.jump(by: 5) }
                }
                .disabled(!status.isMaster)
                .opacity(status.isMaster ? 1 : 0.35)
                .help(status.isMaster ? "" : L("再生と位置はマスターの Mac で操作する", "Playback is controlled on the master Mac"))

                HStack(spacing: 0) {
                // No caption over the two times and bigger digits (Akira 2026-12-07: "remove Current / Loop and make the
                // timecode larger"): "now / length" reads from the order of the numbers.
                CaptionedGroup(caption: EmptyView()) {
                HStack(spacing: 0) {
                    if editingTime {
                        TextField("", text: $timeText)
                            .renameFieldStyle()
                            .font(.system(size: 17, design: .monospaced))
                            .multilineTextAlignment(.trailing)
                            .frame(width: 80)
                            .focused($timeFocused)
                            .onSubmit { jumpTyped(timeText); editingTime = false }
                            .onExitCommand { editingTime = false; leaveField() }
                            .onChange(of: timeFocused) { f in if !f { editingTime = false } }
                            .onAppear { timeFocused = true }
                    } else {
                        Text(timeString(dragging ? value : status.position))
                            .editableNumber(status.isMaster)
                            .font(.system(size: 17, design: .monospaced))
                            .frame(width: 80, alignment: .trailing)
                            .numberBox()
                            .contentShape(Rectangle())
                            .onTapGesture {
                                guard status.isMaster else { return }
                                timeText = timeString(status.position); editingTime = true
                            }
                            // Drag left/right to move the playhead (0.1 s a point, shift: every 10 points); all Macs follow on release.
                            .modifier(Scrub(enabled: status.isMaster, step: 0.1,
                                            limit: 0...max(0, status.duration - 0.001),
                                            start: { status.position },
                                            change: { t, phase in
                                                switch phase {
                                                case .moving: dragging = true; value = t
                                                case .done: dragging = false; model.master?.jump(to: t)
                                                case .cancel: dragging = false
                                                }
                                            }))
                            .help(status.isMaster ? L("押すと位置を打てる。After Effects のように数字だけなら右から 1/100 秒・秒・分（200 で 2 秒、10000 で 1 分）。1:23.5 の形でもよい。Return で全部の Mac がその位置へ", "Click to type a time. Digits read from the right as 1/100 s, seconds, minutes, like After Effects (200 = 2 s, 10000 = 1 min). 1:23.5 also works. Return moves all Macs there") : L("いまの位置", "Current time"))
                    }
                    Text(" / ").font(.system(size: 17, design: .monospaced))
                    if editingLoop {
                        TextField("", text: $loopText)
                            .renameFieldStyle()
                            .font(.system(size: 17, design: .monospaced))
                            .frame(width: 80)
                            .focused($loopFocused)
                            .onSubmit { setLoopTyped(loopText); editingLoop = false }
                            .onExitCommand { editingLoop = false; leaveField() }
                            .onChange(of: loopFocused) { f in if !f { editingLoop = false } }
                            .onAppear { loopFocused = true }
                    } else {
                        Text(timeString(loopScrub ?? status.duration))
                            .editableNumber(status.isMaster)
                            .font(.system(size: 17, design: .monospaced))
                            .numberBox()
                            .contentShape(Rectangle())
                            .onTapGesture {
                                guard status.isMaster else { return }
                                loopText = timeString(status.duration); editingLoop = true
                            }
                            // Drag left/right to change the loop length (0.1 s a point, shift: every 10 points); set on release.
                            .modifier(Scrub(enabled: status.isMaster, step: 0.1, limit: 1...86_400,
                                            start: { max(status.duration, 1) },
                                            change: { x, phase in
                                                switch phase {
                                                case .moving: loopScrub = x
                                                case .done: loopScrub = nil; setLoop(x)
                                                case .cancel: loopScrub = nil
                                                }
                                            }))
                            .help(status.isMaster ? L("ループの長さ。押すと打てる（200 で 2 秒、1:30 で 1 分 30 秒。0 でいちばん長い映像の長さ）。全部の Mac がこの長さで頭へ戻る", "Loop length. Click to type (200 = 2 s, 1:30 = 1 min 30 s, 0 = longest clip). All Macs go back to the start at this length") : L("ループの長さ（マスターの Mac で変える）", "Loop length (changed on the master)"))
                    }
                }
                }
                    // What the loop length follows, switched in one place (Akira 2026-11-26: "ループ時間を
                    // 特定のレイヤーかフッテージに合わせられるように。UI は単純で切り替えられるように").
                    if status.isMaster {
                        Menu {
                            Button { model.loopToClip(nil) } label: {
                                let on = model.show.loopClip == nil && model.show.loopLength == 0
                                if on { Label(L("いちばん長い映像", "Longest Clip"), systemImage: "checkmark") } else { Text(L("いちばん長い映像", "Longest Clip")) }
                            }
                            Divider()
                            // Only movies that sit on a Layer of this Seat (Akira 2026-12-07), not all of Footage.
                            ForEach(model.viewAudioChoices) { c in
                                let len = model.clipLength(c.id)
                                Button { model.loopToClip(c.id) } label: {
                                    let t = "\(c.name)  " + (len > 0 ? timeString(len) : L("（長さが読めない）", "(length unknown)"))
                                    if model.show.loopClip == c.id { Label(t, systemImage: "checkmark") } else { Text(t) }
                                }
                                .disabled(len <= 0)   // not on this Mac (another seat's) or not read yet (check 67 L1)
                            }
                        } label: { Image(systemName: "chevron.down") }
                            .menuStyle(.borderlessButton)
                            .menuIndicator(.hidden)
                            .fixedSize()
                            .padding(.leading, 2)
                            .help((model.show.loopClip.map { L("ループ = ", "Loop = ") + model.clipName($0) + "。" } ?? "") + L("ループの長さを合わせる映像を選ぶ（数字を打つかドラッグすると、その長さに戻る）", "Choose the clip the loop length follows (typing or dragging the time sets a length instead)"))
                    }
                }
                .frame(minWidth: 120)
                Slider(value: Binding(get: { dragging ? value : min(status.position, max(0.1, status.duration)) },
                                      set: { value = $0 }),
                       in: 0...max(0.1, status.duration),
                       onEditingChanged: { editing in
                           if editing { dragging = true; value = status.position }
                           else { dragging = false; model.master?.jump(to: value) }
                       })
                    .disabled(!status.isMaster)
                    .help(L("ドラッグして離すと、全部の Mac がその位置へ", "Drag and release to move all Macs there"))
                // Next to the loop length it governs (Akira 2026-11-25: up here, not at the bottom of the left column).
                Toggle(L("全部いっしょにループ", "Loop Together"), isOn: Binding(get: { model.show.loopTogether },
                                                        set: { v in
                                                            guard model.show.loopTogether != v else { return }
                                                            var s = model.show
                                                            s.loopTogether = v
                                                            if !v { s.loopClip = nil }   // each clip's own length: nothing to follow (check 67 M1)
                                                            model.show = s
                                                        }))
                    .toggleStyle(CheckLabelToggleStyle())
                    .fixedSize()
                    .help(L("入れると、すべての Mac の映像が同じ長さ（左の / のあとの時刻。押すと打てる）で頭へ戻る。短い映像は最後のコマで待つ。切ると映像ごとに自分の長さでループする（マスターの設定が使われる）", "On: every clip on every Mac goes back to the start at one length (the time after / at the left; click to type). Shorter clips hold their last frame. Off: each clip loops at its own length (the master's setting is used)"))
            }
        }
    }
}

// MARK: left side

/// Seats (a Mac and its projectors), opened from the seat chip in the top bar: set up once, so not
/// always on screen (Akira 2026-11-25, left column plan 1). The one marked is this Mac.
struct Sidebar: View {
    @ObservedObject var model: AppModel
    // List heights set by dragging the line under each list (0 = as tall as its rows; kept per Mac).
    // Left tabs (Akira 2026-11-26): 0 = outputs and layers (the default), 1 = footage. Kept per Mac.
    @AppStorage("ui.leftTab") private var leftTab = 0
    /// Preview sound for the selected footage: off by default (the operator Mac drives the show speakers).
    @State private var clipPreviewSound = false
    /// The footage details close by clicking the name line, like a folded section (Akira 2026-11-26).
    @AppStorage("ui.fold.clipDetails") private var clipDetailsOpen = true
    /// The selected footage's details are three tabs (Akira 2026-12-04): 0 Preview, 1 Info, 2 Cuts.
    @AppStorage("ui.clipDetailTab") private var clipDetailTab = 0
    /// The footage preview's height (pt), dragged by the line under it (Akira 2026-12-07; it was a Size
    /// slider). The start is 100 pt, the old default. Kept per Mac.
    @AppStorage("ui.clipPreviewH") private var clipPreviewH = 100.0
    @AppStorage("ui.h.layers") private var hLayers: Double = 0
    @AppStorage("ui.h.clips") private var hClips: Double = 0
    /// Footage as a list or as icons (thumbnails), and the thumbnail size (pt); kept per Mac (Akira 2026-12-07).
    /// A small thumbnail in each Layers row (Akira 2026-12-07); the rows are 32 pt with it, 28 pt without.
    @AppStorage("ui.layers.thumb") private var layerThumbs = true
    @AppStorage("ui.footage.view") private var footageView = "list"
    @AppStorage("ui.footage.thumb") private var footageThumb = FootageGrid.defaultSize


    @State private var renamingOutput: String?
    @State private var renamingLayer: String?
    /// The layer whose "Replace Clip" popover is open, and the clip under the pointer in it (small silent preview).
    @State private var replaceFor: String?
    @State private var replaceHover: String?
    @State private var folderRenaming: String?
    @State private var folderText = ""
    /// The Layers row a layer is being dragged over (drawn with a blue line).
    @State private var layerDropTarget: String?
    @State private var layerDropBelow = false
    @State private var layerRowH: CGFloat = 24

    private func finishLayerRename(_ id: String) {
        let t = renameText.trimmingCharacters(in: .whitespaces)
        renamingLayer = nil
        for o in model.editOutputs.indices {
            if let i = model.editOutputs[o].layers.firstIndex(where: { $0.id == id }) {
                let v: String? = t.isEmpty ? nil : t
                if model.editOutputs[o].layers[i].name != v { model.editOutputs[o].layers[i].name = v }
            }
        }
        DispatchQueue.main.async { NSApp.keyWindow?.makeFirstResponder(nil) }
    }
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


    // MARK: picking rows and the right-click menus

    // No # column: the numbers are not shown (Akira 2026-12-04). The order is still front-to-back.
    /// Return on the picked layer (from the key handler) opens the name field in its row.
    private func startRenameFromKey(_ id: String?) {
        guard let id, let l = model.layersInListOrder.first(where: { $0.id == id }) else { return }
        renameText = l.name ?? ""; renamingLayer = id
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

    private func clickClip(_ id: String) {
        model.layerListActive = false
        model.clickClipRow(id)
        model.deleteTarget = { [weak m = model] in m?.removeSelectedClips() }
        model.arrowTarget = { [weak m = model] d in m?.stepClipRow(d) }
    }

    /// A right-click on a row that is not among the picked ones acts on that row only (like Finder).
    private func layerTarget(_ id: String) {
        if !model.layerPicks.contains(id) { model.layerPicks = []; model.selectedLayer = id }
    }
    private func clipTarget(_ id: String) {
        if !model.clipPicks.contains(id) { model.clipPicks = []; model.selectedClip = id }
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
            Button(L("名前を変える", "Rename")) { layerTarget(l.id); renameText = l.name ?? ""; renamingLayer = l.id }
            Button(L("このレイヤーだけ映像を替える…", "Replace Clip in This Layer Only…")) { layerTarget(l.id); replaceFor = l.id }   // select the layer first, so Properties shows the layer that is being changed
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
                            replaceFor = nil; replaceHover = nil
                            model.setLayerClip(l.id, c.id)
                        } label: {
                            HStack(spacing: 6) {
                                Image(systemName: "checkmark").opacity(c.id == l.clipID ? 1 : 0)
                                Text(c.name).lineLimit(1)
                                Spacer(minLength: 0)
                            }
                            .padding(.vertical, 3).padding(.horizontal, 6)
                            .background(replaceHover == c.id ? Color.accentColor.opacity(0.25) : Color.clear)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .onHover { h in if h { replaceHover = c.id } else if replaceHover == c.id { replaceHover = nil } }
                    }
                    Divider().padding(.vertical, 2)
                    Button(L("ファイルから選ぶ…", "Choose a File…")) { replaceFor = nil; replaceHover = nil; model.addClipsForLayer(l.id) }
                        .buttonStyle(.plain).padding(.horizontal, 6)
                }
            }
            .frame(width: 200, height: min(CGFloat(model.show.clips.count) * 24 + 40, 320))
            ZStack {
                Color.black
                if let id = replaceHover, let c = model.show.clip(id) {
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
                                    if model.eyeDragTarget == nil { model.eyeDragTarget = !vis.wrappedValue }
                                    model.setLayerVisible(atGlobalY: g.location.y, to: model.eyeDragTarget ?? true, fallback: l.id)
                                }
                                .onEnded { _ in model.lastEyeAt = Date(); model.eyeDragTarget = nil })
                            .help(vis.wrappedValue ? L("見えている（押すと隠す。押したまま縦になぞると、通った行も同じに切り替わる）", "Visible (click to hide; drag down or up to set the rows you pass over the same)") : L("隠している（押すと見せる。押したまま縦になぞると、通った行も同じに切り替わる）", "Hidden (click to show; drag down or up to set the rows you pass over the same)"))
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
                        // Inside a folder the name is indented; the eye stays in the one column at the left edge.
                        if inFolder { Color.clear.frame(width: 16, height: 1) }
                        if layerThumbs {
                            FootageThumbSmall(path: model.show.clip(l.clipID)?.path ?? "", playing: model.showPlaying)
                        }
                        // The layer's own name: double-click to type it (empty = the movie's name).
                        if renamingLayer == l.id {
                            TextField(model.clipName(l.clipID), text: $renameText)
                                .renameFieldStyle()
                                .focused($renameFocused)
                                .onSubmit { finishLayerRename(l.id) }
                                .onExitCommand { renamingLayer = nil }
                                .onChange(of: renameFocused) { f in if !f && renamingLayer == l.id { if FieldEsc.recent { renamingLayer = nil } else { finishLayerRename(l.id) } } }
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
                                .onTapGesture(count: 2) { renameText = l.name ?? ""; renamingLayer = l.id }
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
                    .popover(isPresented: Binding(get: { replaceFor == l.id }, set: { if !$0 { replaceFor = nil; replaceHover = nil } }), arrowEdge: .trailing) { replacePopover(l) }
                    // Dragging to reorder starts from the Name only (Akira 2026-12-05); the eye column only toggles.
                    // Drop on the row: the upper half puts the dragged layer above it, the lower half below
                    // it, with a blue line where it will go. A movie dragged from Footage onto a row
                    // shows there as before. The row is grabbed by the grip at its left.
                    .background(GeometryReader { g in Color.clear.onAppear { layerRowH = g.size.height }.onChange(of: g.size.height) { layerRowH = $0 }.preference(key: LayerRowFramesKey.self, value: [l.id: g.frame(in: .global)]) })
                    .overlay(alignment: layerDropBelow ? .bottom : .top) {
                        if layerDropTarget == l.id && model.draggingLayer != nil { Rectangle().fill(Color.accentColor).frame(height: 3).padding(.horizontal, -10) }
                    }
                    .onDrop(of: [.utf8PlainText], delegate: LayerRowDrop(model: model, rowID: l.id, rowHeight: layerRowH,
                                                                          target: $layerDropTarget, below: $layerDropBelow))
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
            if folderRenaming == f.id {
                TextField(f.name, text: $folderText)
                    .renameFieldStyle()
                    .onSubmit { model.renameLayerFolder(f.id, folderText); folderRenaming = nil }
                    .onExitCommand { folderRenaming = nil }
            } else {
                Text(f.name).lineLimit(1).truncationMode(.middle)
                    .onTapGesture(count: 2) { folderText = f.name; folderRenaming = f.id }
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
        .simultaneousGesture(TapGesture().onEnded { if folderRenaming != f.id { model.clickLayerFolderRow(f.id) } })
        .contextMenu {
            Button(L("名前を変える", "Rename")) { model.clickLayerFolderRow(f.id); folderText = f.name; folderRenaming = f.id }
            Button(f.open ? L("閉じる", "Close") : L("開く", "Open")) { model.toggleLayerFolder(f.id) }
            Divider()
            Button(L("フォルダを消す（中のレイヤーは外に出る）", "Delete Folder (layers move out)"), role: .destructive) { model.deleteLayerFolder(f.id) }
        }
        .help(L("フォルダ: 押すと開閉、ダブルクリックで名前、レイヤーの行をドラッグして入れる。フォルダの中のレイヤーは重ね順でひとかたまり。右クリックで消す（レイヤーは残る）", "Folder: click to open or close, double-click to rename, drag layer rows onto it. Its layers stay together in the stack. Right-click to delete (layers stay)"))
        // The upper part of the row puts the dragged layer (or folder) just above this folder, outside it
        // (a blue line shows it); the rest of the row puts it inside.
        .overlay(alignment: .top) {
            if layerDropTarget == "folder:" + f.id && model.draggingLayer != nil { Rectangle().fill(Color.accentColor).frame(height: 3).padding(.horizontal, -10) }
        }
        .onDrop(of: [.utf8PlainText], delegate: FolderRowDrop(model: model, folderID: f.id, target: $layerDropTarget))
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
            if folderRenaming == f.id {
                TextField(f.name, text: $folderText)
                    .renameFieldStyle()
                    .onSubmit { model.renameFootageFolder(f.id, folderText); folderRenaming = nil }
                    .onExitCommand { folderRenaming = nil }
            } else {
                Text(f.name).lineLimit(1).truncationMode(.middle)
                    .onTapGesture(count: 2) { folderText = f.name; folderRenaming = f.id }
            }
            Spacer(minLength: 4)
            Text("\(count)").font(.caption).foregroundColor(.secondary)
        }
        .contentShape(Rectangle())
        .onTapGesture { if folderRenaming != f.id { model.toggleFootageFolder(f.id) } }
        .contextMenu {
            Button(L("名前を変える", "Rename")) { folderText = f.name; folderRenaming = f.id }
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

    /// Where the rows' Duration column ends (global x), measured from the rows, so the header's Duration lines up
    /// with the values whatever insets the List puts around its rows (Akira 2026-12-07).
    @State private var layersEdge: CGFloat?
    @State private var clipsEdge: CGFloat?

    private var layersHeader: some View {
        ColumnHeader(numberWidth: nil, gapForEye: true, extraGap: layerThumbs ? LayerThumbs.width + 8 : 0, spacing: 8, sort: .constant(nil), nameKey: .layerName,
                     help: "", sortable: false, rowEdge: layersEdge)
    }

    private var clipsHeader: some View {
                ColumnHeader(numberWidth: nil, gapForEye: false, spacing: 4, sort: $model.clipViewSort, nameKey: .fileName,
                             help: L("押すと一覧の表示を並べ替え（昇順 → 降順 → 元の順に戻る）。ショーの中の順は変わらない",
                                     "Sorts what the list shows (ascending, descending, then the original order). The show's order doesn't change"),
                             colKey: "clips", rowEdge: clipsEdge)
    }

    @ViewBuilder private var layersSection: some View {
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
                Color.clear.frame(maxWidth: .infinity, minHeight: emptyRowHeight(listHeight: listH(hLayers, model.layerRows.count, max: 12, row: LayerThumbs.rowHeight(layerThumbs)), rows: model.layerRows.count, row: LayerThumbs.rowHeight(layerThumbs))).contentShape(Rectangle()).listRowSeparator(.hidden)
                    .onTapGesture { model.deselectLayers() }
                    // Drag from the empty part: a box that picks the rows it touches (⇧ / ⌘ add to the picked ones).
                    .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                        .onChanged { g in model.bandSelect(layers: true, rect: CGRect(origin: CGPoint(x: min(g.startLocation.x, g.location.x), y: min(g.startLocation.y, g.location.y)), size: CGSize(width: abs(g.location.x - g.startLocation.x), height: abs(g.location.y - g.startLocation.y))), started: false) }
                        .onEnded { _ in model.bandEnd() })
                    .onDrop(of: [.utf8PlainText], delegate: LayersEndDrop(model: model))
            }
            .onPreferenceChange(LayerRowFramesKey.self) { model.layerRowFrames = $0 }
            .onPreferenceChange(DurationEdgeKey.self) { if layersEdge != $0 { layersEdge = $0 } }
            .overlay(BandBox(model: model, layers: true))
            .frame(height: listH(hLayers, model.layerRows.count, max: 12, row: LayerThumbs.rowHeight(layerThumbs)))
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
                    folderRenaming = model.newLayerFolder(with: picks); folderText = L("新しいフォルダ", "New Folder")
                }
                IconButton("minus", L("選んだレイヤーを消す", "Delete the selected layer")) { model.removeLayer() }
                Divider().frame(height: 14)
                IconButton("arrow.up", L("選んだレイヤーを手前へ（ドラッグでも入れ替えられる）", "Bring the selected layer forward (or drag)")) { model.moveLayer(1) }
                IconButton("arrow.down", L("選んだレイヤーを奥へ", "Send the selected layer backward")) { model.moveLayer(-1) }
                Divider().frame(height: 14)
                IconButton(layerThumbs ? "photo.fill" : "photo", layerThumbs ? L("行のサムネイルを隠す", "Hide the row thumbnails") : L("行にサムネイルを出す", "Show a thumbnail in each row")) { layerThumbs.toggle() }
            }

            HeightHandle(height: $hLayers, auto: listHeight(model.layerRows.count, max: 12, row: LayerThumbs.rowHeight(layerThumbs)))
            // The selected layer's movie, as under Footage (Akira 2026-11-26).
            if let i = model.selectedLayerIndex, model.show.clip(model.editOutputs[i.o].layers[i.l].clipID) != nil {
                clipDetails(model.editOutputs[i.o].layers[i.l].clipID)
            }
            }
    }

    @ViewBuilder private func clipRow(_ c: Clip, inFolder: Bool) -> some View {
                        HStack(spacing: 4) {
                            if model.clipBroken(c.id) {
                                Text(L("⚠︎ 開けない", "⚠︎ can't open")).font(.caption).foregroundColor((model.clipPicks.isEmpty ? model.selectedClip == c.id : model.clipPicks.contains(c.id)) ? Color(nsColor: UIColors.selectText) : Color.red)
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
                // The empty part clears the selection, and a drag from it draws the picking box.
                Color.clear.frame(maxWidth: .infinity, minHeight: 24).contentShape(Rectangle())
                    .onTapGesture { model.selectedClip = nil; model.clipPicks = [] }
                    .gesture(DragGesture(minimumDistance: 4, coordinateSpace: .global)
                        .onChanged { g in model.bandSelect(layers: false, rect: CGRect(origin: CGPoint(x: min(g.startLocation.x, g.location.x), y: min(g.startLocation.y, g.location.y)), size: CGSize(width: abs(g.location.x - g.startLocation.x), height: abs(g.location.y - g.startLocation.y))), started: false) }
                        .onEnded { _ in model.bandEnd() })
            }
            .padding(6)
        }
        .onPreferenceChange(ClipRowFramesKey.self) { model.clipRowFrames = $0 }
        .overlay(BandBox(model: model, layers: false))
        .frame(height: CGFloat(max(hClips, 0) > 0 ? hClips : 240))
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
        .dropDestination(for: String.self) { items, _ in dropClips(items, into: nil) }
    }

    @ViewBuilder private var footageSection: some View {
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
                .onPreferenceChange(DurationEdgeKey.self) { if clipsEdge != $0 { clipsEdge = $0 } }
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
                        folderRenaming = model.newFootageFolder(with: picks); folderText = L("新しいフォルダ", "New Folder")
                    }
                    HelpButton(anchor: "clips")
                }
                HeightHandle(height: $hClips, auto: footageView == "icons" ? 240 : listHeight(model.footageRows.count, max: 6))
                if let id = model.selectedClip, model.clipPicks.count < 2 { clipDetails(id) }
                }
    }

    var body: some View {
        // Scrolls when the window is low, so the top bar is never pushed out. The lists are as tall
        // as their rows (they do not scroll themselves), so the wheel moves this column.
        ScrollView {
        VStack(alignment: .leading, spacing: 6) {
            // Two tabs, like the right side (Akira 2026-11-26): outputs and layers are shown by default;
            // footage is added once and then rarely touched, so it has its own tab. Seats are in the top bar.
            // Short words so both fit in the narrowest column (check 46 M3); the count is in the tooltip.
            BlenderTabs(items: [(0, "Layers"),
                                (1, "Footage" + (model.show.clips.contains(where: { model.clipBroken($0.id) }) ? " ⚠︎" : ""))],
                        selection: $leftTab, reorderKey: "left")
            .padding(.bottom, 2)
            .help(L("Footage（全素材の置き場）: \(model.show.clips.count) 本。再生の配置と編集は Layers", "Footage (all movies): \(model.show.clips.count) clips. What plays, and editing, is in Layers"))
            if leftTab == 0 {
            layersSection
            } else {
            footageSection
            }
        }
        .padding(8)
        }
        .scrollIndicators(.visible)
    }

    /// The selected footage's details: under Footage for the picked clip, and under Layers for the
    /// selected layer's clip (Akira 2026-11-26), so the movie can be checked without switching tabs.
    @ViewBuilder private func clipDetails(_ id: String) -> some View {
        // The selected footage's details, like the top of After Effects' Project panel: its
        // picture with a preview player, then one property a line (Akira 2026-11-26).
        if let c = model.show.clip(id) {
            let info = model.clipInfo(id)
            VStack(alignment: .leading, spacing: 4) {
                // Click the name line to close or open the details (kept per Mac; Akira 2026-11-26).
                HStack(spacing: 4) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 9, weight: .bold)).foregroundColor(.secondary)
                        .rotationEffect(.degrees(clipDetailsOpen ? 90 : 0))
                        .frame(width: 10)
                    Text(c.name).font(.caption.bold()).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 0)
                }
                .headerBar()   // the same title bar as the other folds, so it reads as one (Akira 2026-12-03)
                .contentShape(Rectangle())
                .onTapGesture { withAnimation(.easeInOut(duration: 0.15)) { clipDetailsOpen.toggle() } }
                .help(clipDetailsOpen ? L("見出しを押すと閉じる（プレビューと情報）", "Click the title to close (preview and info)") : L("見出しを押すと開く", "Click the title to open"))
                if clipDetailsOpen {
                BlenderTabs(items: [(0, "Preview"), (1, "Info")], selection: $clipDetailTab, reorderKey: "clipdetail")
                switch clipDetailTab {
                case 1:
                    if let info {
                        Grid(alignment: .leading, horizontalSpacing: 8, verticalSpacing: 1) {
                            ForEach(Array(info.rows.enumerated()), id: \.offset) { _, r in
                                GridRow {
                                    Text(r.0).foregroundColor(.secondary)
                                    Text(r.1).monospacedDigit().textSelection(.enabled)
                                }
                            }
                        }
                        .font(.caption)
                    } else {
                        Text(L("読み込み中…", "Reading…")).font(.caption).foregroundColor(.secondary)
                    }
                    // The source's folder, shortened; the full path on hover; a click opens it in Finder.
                    Button { model.revealClip(id) } label: {
                        Text(c.path).font(.caption2).foregroundColor(.secondary)
                            .lineLimit(1).truncationMode(.head)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .buttonStyle(.plain)
                    .help(c.path)
                default:
                    if model.showPlaying {
                        // While the show plays, one still picture instead of a player (it costs frames).
                        ClipStill(path: c.path)
                            .id(c.path + "#still")
                            .frame(maxWidth: .infinity)
                            .frame(height: CGFloat(min(max(clipPreviewH, 60), 600)))
                            .background(Color.black)
                            .clipShape(RoundedRectangle(cornerRadius: 4))
                        HeightHandle(height: $clipPreviewH, auto: 100, range: 60...600)
                    } else {
                        ClipPlayerView(path: c.path, sound: $clipPreviewSound, height: $clipPreviewH) { model.revealClip(id) }
                            .id(c.path)   // a new player for each clip, so the last one stops
                    }
                }
                }
            }
            .padding(6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
            .contextMenu { Button(L("ソースの場所を Finder で開く", "Reveal Source in Finder")) { model.revealClip(id) } }
        }
    }

    /// The height dragged for a list, or (0) just tall enough for its rows.
    private func listH(_ dragged: Double, _ rows: Int, max m: Int, row: CGFloat = 28) -> CGFloat {
        dragged > 0 ? CGFloat(dragged) : listHeight(rows, max: m, row: row)
    }

    /// A list just tall enough for its rows (up to max rows; more scroll inside the list).
    private func listHeight(_ rows: Int, max m: Int, row: CGFloat = 28) -> CGFloat { ListLayout.height(rows: rows, max: m, row: row) }
    private func emptyRowHeight(listHeight h: CGFloat, rows: Int, row: CGFloat = 28) -> CGFloat { ListLayout.emptyRow(listHeight: h, rows: rows, row: row) }

    private var screenChoices: [Int] {
        let n = max(model.screenNames.count, (model.selectedOutputConfig?.screen ?? 0) + 1)
        return Array(0..<n)
    }
}

/// A borderless transport symbol (play is larger).
/// Moves a symbol so that its visual centre (not its box) is at the button's centre (Akira 2026-12-07).
/// The amounts are fractions of the symbol's font size, from Tests/SyncPlayerTests/IconCentreTests.swift (it draws
/// every button's symbol offscreen and measures the ink). Measured on macOS 15: the play triangle needs no move (its
/// box is a little right of centre and its weight a little left, they cancel; an earlier push to the right made it
/// 1 pt off); the ±N-second arrows carry an arrowhead on top, so their circle sat 0.6 pt low; the folder with a badge
/// is 0.9 pt right because of the badge.
enum SymbolCentre {
    /// (dx, dy) as fractions of the font size; x to the right, y down.
    static let table: [String: (dx: CGFloat, dy: CGFloat)] = [
        "gobackward.5": (0, -0.0333),
        "goforward.5": (0, -0.0333),
        "folder.badge.plus": (-0.0677, 0),
    ]
    static func dx(_ icon: String, size: CGFloat) -> CGFloat { ((table[icon]?.dx ?? 0) * size * 2).rounded() / 2 }
    static func dy(_ icon: String, size: CGFloat) -> CGFloat { ((table[icon]?.dy ?? 0) * size * 2).rounded() / 2 }
}

struct TransportButton: View {
    let icon: String
    let help: String
    var big = false
    let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled
    init(_ icon: String, _ help: String, big: Bool = false, action: @escaping () -> Void) {
        self.icon = icon; self.help = help; self.big = big; self.action = action
    }
    /// The symbol in its button's label frame (the test measures this).
    static func glyph(_ icon: String, big: Bool = false, nudge: Bool = true) -> some View {
        let size: CGFloat = big ? 20 : 15
        return Image(systemName: icon)
            .font(.system(size: size, weight: .medium))
            .offset(x: nudge ? SymbolCentre.dx(icon, size: size) : 0, y: nudge ? SymbolCentre.dy(icon, size: size) : 0)
            .frame(width: big ? 34 : 26, height: 26)
    }
    var body: some View {
        Button(action: action) {
            Self.glyph(icon, big: big)
                .contentShape(Rectangle())
        }
        .buttonStyle(BlenderButtonStyle())
        // Dimmed on a follower: say why (the group's own help does not reach a child that has its own).
        .help(isEnabled ? help : L("マスターの Mac で操作します", "Use the master Mac to control playback"))
    }
}

/// A vertical line that can be dragged sideways to change the width of the column on its left.
struct WidthHandle: View {
    @Binding var width: Double
    let range: ClosedRange<Double>
    /// The column is on the right of the line: dragging left makes it wider.
    var inverted = false
    @State private var start: Double?
    @State private var hover = false
    var body: some View {
        // A wider grab area (9 pt) and a blue line while over it, like the list handles (Akira 2026-11-26).
        Rectangle()
            .fill(hover || start != nil ? Color.accentColor : Color(nsColor: .separatorColor))
            .frame(width: 1)
            .overlay(Rectangle().fill(hover || start != nil ? Color.accentColor : .clear).frame(width: 3))
            .padding(.horizontal, 4)
            .contentShape(Rectangle())
            .onHover { hover = $0 }
            // The cursor rect alone was reset by the neighbouring list / preview, so the arrow showed until
            // a drag started. Set it on every pointer move over the line as well (Akira 2026-12-03).
            .onContinuousHover { phase in
                if case .active = phase { NSCursor.resizeLeftRight.set() }
            }
            .background(CursorArea(cursor: .resizeLeftRight).allowsHitTesting(false))
            // Measured on the screen, not on the line itself: the line moves while dragged, which made it jitter (Akira 2026-11-26).
            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { g in
                    NSCursor.resizeLeftRight.set()
                    if start == nil { start = width }
                    let w = min(max(((start ?? width) + (inverted ? -g.translation.width : g.translation.width)).rounded(), range.lowerBound), range.upperBound)
                    if w != width { width = w }   // no rewrite (and re-layout) when nothing changed
                }
                .onEnded { _ in start = nil; cursorAfterDrag() })
            .help(L("ドラッグして欄の幅を変える", "Drag to change the width of the column"))
    }
}

/// The line under a list: drag it up or down to make the list shorter or taller (like the panel
/// edges in After Effects). Double-click goes back to "as tall as its rows". Kept per Mac.
struct HeightHandle: View {
    @Binding var height: Double
    let auto: CGFloat
    var range: ClosedRange<Double> = 40...900
    /// The part that grows is under the line (Status): dragging up makes it taller.
    var below = false
    /// The height on screen when it is cut by the window; a drag starts from it (check 72 L1).
    var shown: Double? = nil
    @State private var start: Double?
    @State private var hover = false
    var body: some View {
        Rectangle()
            .fill(hover || start != nil ? Color.accentColor : Color(nsColor: .separatorColor))
            .frame(height: 1)
            .overlay(Rectangle().fill(hover || start != nil ? Color.accentColor : .clear).frame(height: 3))
            .padding(.vertical, 5)   // a 11 pt tall target (it was 9)
            .contentShape(Rectangle())
            .onHover { inside in hover = inside }
            .background(CursorArea(cursor: .resizeUpDown).allowsHitTesting(false))
            // Measured on the screen, not on the line itself: the line moves while dragged, which made it jitter (Akira 2026-11-26).
            // highPriorityGesture, and the double-click beside it (not after it): a suspected macOS 13 (Ventura) quirk: a
            // double-tap added after a drag can take the first presses (MacBook Pro 2017, Akira 2026-12-07; not yet confirmed there).
            .highPriorityGesture(DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { g in
                    NSCursor.resizeUpDown.set()
                    if start == nil { start = shown ?? (height > 0 ? height : Double(auto)) }
                    let d = below ? -g.translation.height : g.translation.height
                    let h = min(max(((start ?? height) + d).rounded(), range.lowerBound), range.upperBound)
                    if h != height { height = h }
                }
                .onEnded { _ in start = nil; cursorAfterDrag() })
            .simultaneousGesture(TapGesture(count: 2).onEnded { height = 0 })
            .help(below ? L("ドラッグして下の Status の高さを変える（ダブルクリックで元の高さ）", "Drag to change the height of Status below (double-click: default height)")
                        : L("ドラッグして上の一覧の高さを変える（ダブルクリックで行の数に合わせた高さに戻る）", "Drag to change the height of the list above (double-click: fit to its rows)"))
    }
}

/// A movie dragged from the movie list (a plain string, so other text drops are told apart).
enum ClipDrag { static let prefix = "syncplayer-clip:" }
/// A Layers row being dragged to change the front-to-back order.
enum LayerDrag { static let prefix = "syncplayer-layer:" }

/// Each Layers row's frame in the window, so the eye column can tell which rows a drag passes over.
struct LayerRowFramesKey: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) { value.merge(nextValue()) { $1 } }
}

struct ClipRowFramesKey: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) { value.merge(nextValue()) { $1 } }
}

/// The box drawn while dragging from the empty part of Layers / Footage.
struct BandBox: View {
    @ObservedObject var model: AppModel
    let layers: Bool
    var body: some View {
        GeometryReader { g in
            if let b = model.band, b.layers == layers {
                let o = g.frame(in: .global)
                Rectangle().fill(Color.accentColor.opacity(0.15))
                    .overlay(Rectangle().stroke(Color.accentColor, lineWidth: 1))
                    .frame(width: b.rect.width, height: b.rect.height)
                    .position(x: b.rect.midX - o.minX, y: b.rect.midY - o.minY)
            }
        }
        .allowsHitTesting(false)
    }
}

/// A drop on a Layers folder's row: upper third = above the folder (outside it), else into it.
struct FolderRowDrop: DropDelegate {
    let model: AppModel
    let folderID: String
    @Binding var target: String?
    private func top(_ info: DropInfo) -> Bool { info.location.y < 8 }
    func validateDrop(info: DropInfo) -> Bool { info.hasItemsConforming(to: [.utf8PlainText]) }
    func dropUpdated(info: DropInfo) -> DropProposal? {
        target = top(info) ? "folder:" + folderID : nil
        return DropProposal(operation: .move)
    }
    func dropExited(info: DropInfo) { if target == "folder:" + folderID { target = nil } }
    func performDrop(info: DropInfo) -> Bool {
        let above = top(info)
        target = nil
        guard let item = info.itemProviders(for: [.utf8PlainText]).first else { model.draggingLayer = nil; return false }
        let f = folderID
        _ = item.loadObject(ofClass: NSString.self) { obj, _ in
            guard let text = obj as? String, text.hasPrefix(LayerDrag.prefix) else { return }
            let id = String(text.dropFirst(LayerDrag.prefix.count))
            DispatchQueue.main.async {
                model.draggingLayer = nil
                if id.hasPrefix("folder:") {   // a folder onto a folder: above that folder
                    if let first = model.selectedOutputConfig?.layers.last(where: { $0.folder == f }) {
                        model.moveFolder(String(id.dropFirst(7)), toRowOf: first.id, below: false)
                    }
                    return
                }
                let ids = model.layerPicks.contains(id) ? model.layerPicks : [id]
                if above { model.moveLayersAboveFolder(ids, f) } else { model.moveLayers(ids, toFolder: f) }
            }
        }
        return true
    }
}

/// The empty strip at the end of the Layers list: a layer dropped here goes to the very back, outside folders.
struct LayersEndDrop: DropDelegate {
    let model: AppModel
    func validateDrop(info: DropInfo) -> Bool { info.hasItemsConforming(to: [.utf8PlainText]) }
    func dropUpdated(info: DropInfo) -> DropProposal? { DropProposal(operation: .move) }
    func performDrop(info: DropInfo) -> Bool {
        guard let item = info.itemProviders(for: [.utf8PlainText]).first else { model.draggingLayer = nil; return false }
        _ = item.loadObject(ofClass: NSString.self) { obj, _ in
            guard let text = obj as? String, text.hasPrefix(LayerDrag.prefix) else { return }
            let id = String(text.dropFirst(LayerDrag.prefix.count))
            DispatchQueue.main.async {
                model.draggingLayer = nil
                if id.hasPrefix("folder:") { model.moveFolderToBack(String(id.dropFirst(7))) }
                else { model.moveLayersToBack(model.layerPicks.contains(id) ? model.layerPicks : [id]) }
            }
        }
        return true
    }
}

/// A trace of the Layers drag and drop, written to ~/Library/Logs/SyncPlayer-dnd.log while the
/// reorder is being tracked down (Akira 2026-12-03: it never worked on the real Mac).
enum DnDLog {
    private static let url = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Logs/SyncPlayer-dnd.log")
    static func w(_ s: String) {
        let line = "\(Date().timeIntervalSince1970) \(s)\n"
        if let h = try? FileHandle(forWritingTo: url) { h.seekToEndOfFile(); h.write(Data(line.utf8)); try? h.close() }
        else { try? Data(line.utf8).write(to: url) }
    }
}

/// Drop on a Layers row: shows the blue line above or below it (by the half of the row the pointer is
/// in) and moves the dragged layer there; a movie from Footage replaces the row's movie.
struct LayerRowDrop: DropDelegate {
    let model: AppModel
    let rowID: String
    let rowHeight: CGFloat
    @Binding var target: String?
    @Binding var below: Bool

    func validateDrop(info: DropInfo) -> Bool {
        let ok = info.hasItemsConforming(to: [.utf8PlainText])
        DnDLog.w("validateDrop row=\(rowID) ok=\(ok)")
        return ok
    }
    func dropEntered(info: DropInfo) { DnDLog.w("dropEntered row=\(rowID) y=\(info.location.y) h=\(rowHeight)"); target = rowID; below = info.location.y > rowHeight / 2 }
    func dropUpdated(info: DropInfo) -> DropProposal? {
        target = rowID; below = info.location.y > rowHeight / 2
        return DropProposal(operation: model.draggingLayer != nil && model.layerViewSort != nil ? .forbidden : .move)
    }
    func dropExited(info: DropInfo) { if target == rowID { target = nil } }
    func performDrop(info: DropInfo) -> Bool {
        let isBelow = info.location.y > rowHeight / 2
        target = nil
        DnDLog.w("performDrop row=\(rowID) below=\(isBelow) providers=\(info.itemProviders(for: [.utf8PlainText]).count)")
        guard let item = info.itemProviders(for: [.utf8PlainText]).first else { DnDLog.w("performDrop: no provider"); model.draggingLayer = nil; return false }
        let row = rowID
        _ = item.loadObject(ofClass: NSString.self) { obj, err in
            DnDLog.w("loadObject text=\(String(describing: obj)) err=\(String(describing: err))")
            guard let text = obj as? String else { return }
            DispatchQueue.main.async {
                DnDLog.w("drop on main sort=\(String(describing: model.layerViewSort)) text=\(text)")
                model.draggingLayer = nil
                if text.hasPrefix(ClipDrag.prefix) {
                    model.setLayerClip(row, String(text.dropFirst(ClipDrag.prefix.count)))
                } else if text.hasPrefix(LayerDrag.prefix), model.layerViewSort == nil {
                    let id = String(text.dropFirst(LayerDrag.prefix.count))
                    if id.hasPrefix("folder:") { model.moveFolder(String(id.dropFirst(7)), toRowOf: row, below: isBelow) }
                    else { model.moveLayer(id, toRowOf: row, below: isBelow) }
                }
            }
        }
        return true
    }
}

/// The row of small buttons under a list.
struct ListBar<Content: View>: View {
    @ViewBuilder let content: Content
    var body: some View {
        HStack(spacing: 2) { content; Spacer() }
            .controlSize(.small)
            .padding(.top, -2)
    }
}

/// A small icon-only button; the words are in the tooltip.
struct IconButton: View {
    let icon: String
    let help: String
    let action: () -> Void
    init(_ icon: String, _ help: String, action: @escaping () -> Void) { self.icon = icon; self.help = help; self.action = action }
    /// The symbol in its button's label frame (the test measures this).
    static func glyph(_ icon: String, nudge: Bool = true) -> some View {
        Image(systemName: icon)
            .offset(x: nudge ? SymbolCentre.dx(icon, size: 13) : 0, y: nudge ? SymbolCentre.dy(icon, size: 13) : 0)
            .frame(width: 18, height: 14)
    }
    var body: some View {
        Button(action: action) { Self.glyph(icon) }
            .buttonStyle(BlenderButtonStyle())
            .help(help)
    }
}

struct SectionTitle: View {
    let text: String
    let help: String?
    @State private var hover = false
    init(_ t: String, help: String? = nil) { text = t; self.help = help }
    var body: some View {
        HStack(spacing: 4) {
            Text(text).font(.system(size: 12, weight: .semibold))
            if let h = help { HelpButton(anchor: h, shown: hover) }
        }
        .headerBar()
        .contentShape(Rectangle())
        .onHover { hover = $0 }
        .guideMenu(help)
    }
}

/// "?" next to a title: opens that part of the manual in the browser. Beside a heading it shows only
/// while the pointer is over the heading (Akira 2026-11-26, card: 乗せたときだけ出す); it keeps its
/// place so the heading does not move. The heading's right-click menu opens the same page.
struct HelpButton: View {
    let anchor: String
    var shown = true
    var body: some View {
        Button { AppModel.openManual(anchor) } label: { Image(systemName: "questionmark.circle") }
            .buttonStyle(.borderless)
            .help(L("使い方のページのこの部分を開く", "Open this part of the guide"))
            .opacity(shown ? 1 : 0)
            .allowsHitTesting(shown)
            .disabled(!shown)   // also out of the Tab order with full keyboard access (check 53 L2)
            .accessibilityHidden(!shown)
    }
}

extension View {
    /// Right-click on a heading: "Open the guide" for that part (with the hover-only "?").
    @ViewBuilder func guideMenu(_ anchor: String?) -> some View {
        if let a = anchor {
            contextMenu {
                Button { AppModel.openManual(a) } label: {
                    Label(L("使い方を開く", "Open the guide"), systemImage: "questionmark.circle")
                }
            }
        } else { self }
    }
}

/// The full warning behind the short line in Settings ▸ Control (shown as a tooltip).
private var controlFullNote: String {
    L("入れると、ここで選んだ範囲の機器から、鍵を使って再生・停止・位置・役・音・レイヤーの表示と不透明度・N/I/G の表示・同じフォルダのショーを開く、ができるようになります。「ほかの Mac からも」は、インターネットにつながない展示用のネットワーク（有線ルーターか Wi‑Fi ルーター）でだけ入れてください。通信は暗号化されないので、同じネットワークの人には鍵が見えることがあります。大学や会場の共有 Wi‑Fi では入れないでください。消す・終了・設定を変える命令はありません。",
      "When on, devices in the range you choose can, with the key, play, stop, move, switch the role and sound, show or hide layers and set their opacity, toggle N/I/G, and open a show from the same folder. Use \"Also other Macs\" only on a closed exhibition network (a wired or Wi‑Fi router not connected to the internet). Traffic is not encrypted, so others on the same network may see the key. Do not turn it on over a shared campus or venue Wi‑Fi. There are no commands to delete, quit or change settings.")
}

/// Settings ▸ the command port (Akira 2026-11-26: off by default, turned on here, with the risk written out).
extension SettingsView {
    @ViewBuilder var controlSection: some View {
        Section("Control from other software (Claude, Max, TouchDesigner)") {
            Text(L("命令を受ける", "Accept commands"))
            BlenderTabs(items: [(0, L("切", "Off")), (1, L("この Mac の中だけ", "This Mac only")), (2, L("ほかの Mac からも", "Also other Macs"))],
                        selection: Binding(
                get: { model.controlMode.rawValue },
                set: { UserDefaults.standard.set($0, forKey: AppModel.controlModeKey); model.applyControlPort() }))
            .disabled(model.opts.control != nil)
            .help(model.opts.control != nil ? L("起動のときの --control で決めているので、ここでは変えられない", "Set by --control at launch") : "")
            Text(L("再生・停止・位置・役・音・レイヤー表示などを、鍵つきでほかのソフトから操作できる。「ほかの Mac からも」は、ネットにつながない展示用ネットワークだけで。通信は暗号化されません。",
                   "Other software can play, stop, move, switch role and sound, and show layers, with the key. Use \"Also other Macs\" only on a closed exhibition network. Traffic is not encrypted."))
                .font(.caption).foregroundColor(model.controlMode == .lan ? .orange : .secondary)
                .fixedSize(horizontal: false, vertical: true)
                .help(controlFullNote)
            if model.controlMode != .off {
                HStack {
                    Text(L("鍵", "Key"))
                    Spacer()
                    Text(model.controlKey).font(.system(.body, design: .monospaced)).textSelection(.enabled)
                    Button { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(model.controlKey, forType: .string) } label: { Image(systemName: "doc.on.doc") }
                        .buttonStyle(.borderless).help(L("鍵を写す", "Copy the key"))
                    Button { model.newControlKey() } label: { Image(systemName: "arrow.clockwise") }
                        .buttonStyle(.borderless).help(L("新しい鍵にする（前の鍵は使えなくなる）", "New key (the old one stops working)"))
                        .disabled(model.opts.controlKey != nil)
                }
                HStack {
                    Text(L("ポート", "Port"))
                    Spacer()
                    TextField("", text: $portText)
                        .renameFieldStyle()
                        .frame(width: 70).multilineTextAlignment(.trailing)
                        .onSubmit {
                            if let v = Int(portText), (1024...65535).contains(v) {
                                UserDefaults.standard.set(v, forKey: AppModel.controlPortKey); model.applyControlPort()
                            }
                            portText = String(model.controlPortNumber)
                        }
                        .disabled(model.opts.controlPort != nil)
                }
                if let e = model.controlError {
                    Text(e).font(.caption).foregroundColor(.red).fixedSize(horizontal: false, vertical: true)
                } else {
                    Text(L("例: curl -H \"X-Key: 鍵\" http://\(model.controlMode == .local ? "127.0.0.1" : L("この Mac の IP", "this-Mac-IP")):\(model.controlPortNumber)/status",
                           "e.g. curl -H \"X-Key: KEY\" http://\(model.controlMode == .local ? "127.0.0.1" : "this-Mac-IP"):\(model.controlPortNumber)/status"))
                        .font(.caption.monospaced()).foregroundColor(.secondary).textSelection(.enabled)
                }
            }
        }
        .onAppear { portText = String(model.controlPortNumber) }
    }
}

/// Top bar: the command port is on (always shown while on, so it is not left on by mistake);
/// orange for 10 s after a command came in.
struct ControlChip: View {
    @ObservedObject var model: AppModel
    var body: some View {
        if model.controlOn {
            TimelineView(.periodic(from: .now, by: 1)) { _ in
                let recent = hostNow() - model.controlLastAt < 10
                Image(systemName: "dot.radiowaves.left.and.right")
                    .foregroundColor(model.controlError != nil ? .red : recent ? .orange : .secondary)
                    .help(model.controlError ?? (recent ? L("外から操作中（設定 ⌘, で切れる）", "Being controlled from outside (turn off in Settings ⌘,)")
                                                        : L("ほかのソフトからの操作: 入（設定 ⌘, で切れる）", "Control from other software: on (turn off in Settings ⌘,)")))
            }
        }
    }
}

// MARK: preview

/// Under the preview, like the bottom of After Effects' Composition panel (Akira 2026-11-26): the zoom
/// (Fit, 25–400 %; the wheel zooms, a drag or the wheel button moves the picture) and the view switches
/// with their keys (G grid, N names, I info, E corners, W mesh, F full screen).
struct PreviewBar: View {
    @ObservedObject var model: AppModel
    @State private var bgOpen = false
    @State private var zoomOpen = false
    private static let zooms: [Double] = [0.25, 0.5, 1, 2, 4]

    private var zoomText: String {
        guard let z = model.previewZoom else { return L("全体", "Fit") }
        return "\(Int((z * 100).rounded())) %"
    }

    var body: some View {
        BarFlow(spacing: 2) {
            // A button with a popover (like the background button), not a Menu: a borderless Menu draws its
            // text itself and it sat higher than the icons beside it (Akira 2026-12-04).
            Button { zoomOpen.toggle() } label: {
                HStack(spacing: 3) {
                    Text(zoomText).font(.system(size: 11).monospacedDigit())
                    Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
                }
                // No colour of its own: the style draws it in the text colour, and in the select-text colour on
                // the green (open) state (a green label vanished there, Akira 2026-12-07).
                .frame(width: 58, height: 18)
            }
            .buttonStyle(BlenderButtonStyle(selected: zoomOpen))
            .popover(isPresented: $zoomOpen, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 2) {
                    Button(L("全体（画面に合わせる）", "Fit")) { model.setPreviewZoom(nil); zoomOpen = false }
                    Button(L("選んだレイヤーに合わせる（⇧Z）", "Fit Selected Layer (⇧Z)")) { model.fitPreviewToLayer(); zoomOpen = false }
                        .disabled(model.selectedLook == nil)
                    Divider()
                    ForEach(PreviewBar.zooms, id: \.self) { z in
                        Button("\(Int(z * 100)) %") { model.setPreviewZoom(z); zoomOpen = false }
                            .disabled(z > (model.previewBox?.maxZoom ?? 4) + 0.001)
                    }
                }
                .buttonStyle(.plain)
                .padding(10).frame(minWidth: 190, alignment: .leading)
            }
            .help(L("拡大率。ホイールで拡大・縮小、ドラッグかホイールのボタンを押したままのドラッグで動かす。100 % は Screen の画素そのまま", "Zoom. The wheel zooms; drag (or drag with the wheel button) to move. 100 % is the screen's own pixels"))
            BarIcon("arrow.up.left.and.down.right.and.arrow.up.right.and.down.left", on: model.previewZoom == nil,
                    L("全体を表示（画面に合わせる）", "Fit")) { model.setPreviewZoom(nil) }
            BarIcon("viewfinder", on: false, L("選んだレイヤーに合わせる（⇧Z）。まわりのレイヤーも少し見える", "Fit the selected layer (⇧Z), with a little of the others around it")) {
                model.fitPreviewToLayer()
            }
            .disabled(model.selectedLook == nil)
            BarSep()
            BarIcon("grid", on: model.selectedLook?.showGrid == true, L("確認用の格子（G）", "Grid (G)")) {
                model.lookBinding(\.showGrid, false).wrappedValue.toggle()
                model.reveal("warp")
            }
            .disabled(model.selectedLook == nil)
            // A button with a popover, not a Menu: a Menu's label is drawn by AppKit and a drawn swatch
            // (a rectangle with an edge) can be left blank there, so the button looked missing (Akira
            // 2026-12-03, the fourth time he asked). The popover shows each colour as a swatch.
            Button { bgOpen.toggle() } label: {
                BackgroundSwatch(mode: model.previewBackground)
                    .frame(width: 20, height: 18)
            }
            .buttonStyle(BlenderButtonStyle(selected: bgOpen))
            .help(L("背景色（黒・白・透明グリッド）。プレビューの絵の外側と透明な所の色。Screen には出ない", "Background colour (black, white, transparency grid): behind and around the picture in the preview. Not shown on the Screens"))
            .popover(isPresented: $bgOpen, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(L("プレビューの背景色", "Preview background")).font(.caption.bold()).foregroundColor(.secondary)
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
            BarIcon("cursorarrow", on: !model.handTool, L("選択ツール（V）。素材をドラッグで移動・回転", "Selection tool (V). Drag a layer to move or turn it")) {
                model.handTool = false
            }
            BarIcon("hand.raised", on: model.handTool, L("手のひらツール（P）。左ドラッグでプレビューを動かす。ダブルクリックで全体表示", "Hand tool (P). Left drag pans the preview. Double-click: fit the whole picture")) {
                model.handTool.toggle()
            }
            // Double-click = Fit (the two single clicks cancel out, so the tool stays as it was; Akira 2026-12-05).
            .simultaneousGesture(TapGesture(count: 2).onEnded { model.setPreviewZoom(nil) })
            BarIcon("rectangle.split.3x3", on: model.previewGrid, L("プレビューの格子（'）。Screen には出ない", "Preview grid ('). Not shown on the Screens")) {
                model.previewGrid.toggle()
            }
            if model.previewGrid { GridPercentField(model: model) }
            BarIcon("scope", on: model.snapToGrid, L("格子に吸着（;）。ドラッグ中に ⌃ を押すと逆", "Snap to the grid (;). Hold ⌃ while dragging for the opposite")) {
                model.snapToGrid.toggle()
            }
            BarIcon("align.horizontal.center", on: model.snapToObjects, L("ほかのレイヤーと Screen の端・中心に吸着（スマートガイド）。⌃ で逆", "Snap to other layers and the Screen's edges and middles (smart guides). ⌃ for the opposite")) {
                model.snapToObjects.toggle()
            }
            BarIcon("tag", on: model.showLabels, L("レイヤー名とファイル名（T）", "Layer and file names (T)")) {
                model.showLabels.toggle()
            }
            BarIcon("number.square", on: model.showIdent, L("Mac 名とディスプレイの番号（N）", "Mac names and display numbers (N)")) {
                model.toggleIdent()
                model.reveal("thisMac")
            }
            BarIcon("info.circle", on: model.infoShownNow, L("動作確認の文字（I）", "Info text (I)")) {
                model.setInfoShown(!model.infoShownNow)
                model.reveal("thisMac")
            }
            BarSep()
            BarIcon("perspective", on: model.editMode == .corners, L("変形（E）。素材の中をドラッグで移動、角の外で回転、角の点で四隅", "Transform (E). Drag inside to move, outside a corner to rotate, a corner point to pin")) { model.toggleEdit(.corners) }
                .disabled(model.selectedLook == nil)
            BarIcon("squareshape.split.3x3", on: model.editMode == .bezier, L("曲面メッシュ（W）。点をドラッグ、押した点のハンドルで曲げる", "Mesh (W). Drag points; bend with the picked point's handles")) { model.toggleEdit(.bezier) }
                .disabled(model.selectedLook == nil)
            BarIcon("scissors", on: model.cutPathMode, L("Slice のパス。選んだレイヤーの Slice のパス（閉じた形は白、開いた線は黄）がこの絵の上に出て、点やハンドルをドラッグで動かせる（Shift で複数選択、Delete で点を消す）。新しいパスは Slice の編集窓でペンで描く", "Slice paths. The selected layer's Slice paths (closed shapes white, open lines yellow) show on this picture; drag points and handles (Shift picks several, Delete removes points). Draw new paths with the pen in the Slice editor")) {
                model.cutPathMode.toggle()
            }
            .disabled(!model.selectedLayerHasCutPath)
            // Full screen is a setting of each Screen, so its button lives in the Screens rows (#412), not in
            // this bar (Akira 2026-12-07). The F key still does it for the selected Screen.
        }
        .padding(.top, 2)
    }
}

/// The preview bar wraps onto a second line when the preview is narrow, so no button is hidden
/// (Akira 2026-12-03: the background button vanished at a narrow width).
struct BarFlow: Layout {
    var spacing: CGFloat = 2
    var lineSpacing: CGFloat = 2
    private func place(_ subviews: Subviews, width: CGFloat) -> (pts: [CGPoint], size: CGSize) {
        var pts: [CGPoint] = [], x: CGFloat = 0, y: CGFloat = 0, rowH: CGFloat = 0, maxW: CGFloat = 0
        for v in subviews {
            let sz = v.sizeThatFits(.unspecified)
            if x > 0 && x + sz.width > width { x = 0; y += rowH + lineSpacing; rowH = 0 }
            pts.append(CGPoint(x: x, y: y))
            x += sz.width + spacing; rowH = max(rowH, sz.height); maxW = max(maxW, x - spacing)
        }
        return (pts, CGSize(width: maxW, height: y + rowH))
    }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        place(subviews, width: proposal.width ?? .infinity).size
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let r = place(subviews, width: bounds.width)
        for (v, pt) in zip(subviews, r.pts) {
            v.place(at: CGPoint(x: bounds.minX + pt.x, y: bounds.minY + pt.y), proposal: .unspecified)
        }
    }
}

/// A thin vertical line between groups of bar buttons.
struct BarSep: View {
    var body: some View { Rectangle().fill(Color(nsColor: .separatorColor)).frame(width: 1, height: 14).padding(.horizontal, 2) }
}

/// A small icon switch under the preview: highlighted while on.
struct BarIcon: View {
    let icon: String
    let on: Bool
    let help: String
    let action: () -> Void
    init(_ icon: String, on: Bool, _ help: String, action: @escaping () -> Void) {
        self.icon = icon; self.on = on; self.help = help; self.action = action
    }
    var body: some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: 12))
                .frame(width: 20, height: 18)
        }
        .buttonStyle(BlenderButtonStyle(selected: on))
        .help(help)
    }
}

/// The preview bar's background button: a square of what is in use (black, white, transparency
/// grid), as large as the glyphs beside it. Black and white get an orange edge so they do not
/// melt into the bar (Akira 2026-12-03).
struct BackgroundSwatch: View {
    let mode: Int
    var body: some View {
        let edge: Color = mode <= 1 ? .orange : Color.secondary
        ZStack {
            if mode == 2 {
                Canvas { ctx, size in
                    let cell = size.width / 3
                    ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(white: 0.8)))
                    for j in 0..<3 { for i in 0..<3 where (i + j) % 2 == 1 {
                        ctx.fill(Path(CGRect(x: CGFloat(i) * cell, y: CGFloat(j) * cell, width: cell, height: cell)), with: .color(Color(white: 0.55)))
                    } }
                }
            } else {
                Rectangle().fill(mode == 1 ? Color.white : Color.black)
            }
        }
        .frame(width: 14, height: 14)
        .overlay(Rectangle().stroke(edge, lineWidth: mode <= 1 ? 1.5 : 1))
    }
}

struct PreviewView: NSViewRepresentable {
    let model: AppModel
    func makeNSView(context: Context) -> NSView { model.previewBox ?? NSView() }
    func updateNSView(_ v: NSView, context: Context) {}
}

// MARK: right side

/// Drag a number left or right to change it, like After Effects (Akira 2026-11-25). One point is one
/// step of what is shown (1 %, 0.1°, 0.1 s); with shift, one step every 10 points (Akira asked shift
/// for finer moves, the other way round from AE). Values snap to the step, so nothing hidden is set.
/// The first few points are slack, so a click that slips a little stays a click. A drag is one undo step.
enum ScrubPhase { case moving, done, cancel }
struct Scrub: ViewModifier {
    let enabled: Bool
    /// Change per point dragged; with shift a tenth of it.
    let step: Double
    /// What the value snaps to (one digit of what is shown), so nothing hidden is set.
    var snap: Double? = nil
    let limit: ClosedRange<Double>
    let start: () -> Double
    let change: (Double, ScrubPhase) -> Void
    @State private var from: Double?
    @State private var lastX: CGFloat = 0
    @State private var points = 0.0
    @State private var moved = false
    private static let slack: CGFloat = 4

    private var grid: Double { snap ?? step }
    private func value() -> Double {
        let raw = (from ?? 0) + points * step
        let v = (raw / grid).rounded() * grid
        return min(max(v, limit.lowerBound), limit.upperBound)
    }
    private func finish(_ phase: ScrubPhase) {
        guard let f = from else { return }
        let v = value()
        let wasMoved = moved
        from = nil; moved = false
        AppModel.undoHold = false
        // A click that slipped a little, or stopped part way: leave it as it was (check 45 M4, L1).
        if phase == .done && wasMoved { change(v, .done) } else { change(f, .cancel) }
    }

    func body(content: Content) -> some View {
        content
            // The left/right cursor is a cursor rect (push/pop on hover was lost inside scroll views,
            // and leaked when the number turned into a field; Akira 2026-11-26, check 45 M1).
            .background(enabled ? CursorArea(cursor: .resizeLeftRight).allowsHitTesting(false) : nil)
            .onDisappear { if from != nil { finish(.cancel) } }
            .onChange(of: enabled) { on in if !on && from != nil { finish(.cancel) } }
            .gesture(DragGesture(minimumDistance: Scrub.slack)
                .onChanged { g in
                    guard enabled else { return }
                    NSCursor.resizeLeftRight.set()
                    if from == nil {
                        from = start(); lastX = g.translation.width; points = 0; moved = false
                        AppModel.undoHold = true; AppModel.undoHoldUsed = false
                    }
                    let dx = Double(g.translation.width - lastX)
                    lastX = g.translation.width
                    points += dx * (NSEvent.modifierFlags.contains(.shift) ? 0.1 : 1)
                    // Past an end, coming back moves at once (check 45 L2).
                    let f = from ?? 0
                    points = min(max(points, (limit.lowerBound - f - grid) / step), (limit.upperBound - f + grid) / step)
                    if abs(value() - (f / grid).rounded() * grid) >= grid / 2 { moved = true }
                    if moved { change(value(), .moving) }
                }
                .onEnded { _ in finish(.done); cursorAfterDrag() },
                including: enabled ? .all : .subviews)
    }
}

/// How a slider's value is shown and typed: shown = value * scale, with the suffix.
struct ValueUnit {
    let scale: Double
    let digits: Int
    let suffix: String
    var signed = false
    /// One step of what is shown (1 % is 0.01, 0.1° is 0.1).
    var step: Double { pow(10, Double(-digits)) / scale }
    /// Change per point when dragged: one whole unit (1 %, 1°, 0.01), shift a tenth (check 46 L6).
    var dragStep: Double { digits >= 2 ? step : 1 / scale }
    func text(_ v: Double) -> String {
        String(format: signed ? "%+.\(digits)f" : "%.\(digits)f", v * scale) + suffix
    }
    /// Typed text → value ("50", "50%", "+12.5", full-width digits too). Nil when not a number.
    func parse(_ t: String) -> Double? {
        var h = t.applyingTransform(.fullwidthToHalfwidth, reverse: false) ?? t
        for x in ["%", "°", "+", " "] { h = h.replacingOccurrences(of: x, with: "") }
        h = h.replacingOccurrences(of: "−", with: "-")
        guard let n = Double(h), n.isFinite else { return nil }
        return n / scale
    }
}

/// The units the sliders use.
enum ValueText {
    static let percent = ValueUnit(scale: 100, digits: 0, suffix: "%")
    static let signedPercent = ValueUnit(scale: 100, digits: 0, suffix: "%", signed: true)
    static let degrees = ValueUnit(scale: 1, digits: 1, suffix: "°")
    static let plain = ValueUnit(scale: 1, digits: 2, suffix: "")
}

/// A slider with its value. Like After Effects: click the number to type a value (Return to set,
/// esc to cancel), and the ↺ button (or a double-click on the name) puts the default back.
struct SliderRow: View {
    let label: String
    @Binding var value: Double
    let range: ClosedRange<Double>
    var defaultValue: Double? = nil
    var unit: ValueUnit = ValueText.plain
    var help = ""

    @State private var editing = false
    @State private var text = ""
    @FocusState private var focused: Bool

    private var atDefault: Bool { defaultValue.map { abs(value - $0) < 1e-9 } ?? true }

    var body: some View {
        HStack(spacing: 6) {
            Text(label).frame(width: 64, alignment: .leading)
                .contentShape(Rectangle())
                .onTapGesture(count: 2) { reset() }
            Slider(value: $value, in: range)
            if editing {
                TextField("", text: $text)
                    .renameFieldStyle()
                    .font(.system(size: 11, design: .monospaced))
                    .multilineTextAlignment(.trailing)
                    .frame(width: 52)
                    .focused($focused)
                    .onSubmit { commit() }
                    .onExitCommand { editing = false }
                    .onChange(of: focused) { f in if !f && editing { if FieldEsc.recent { editing = false } else { commit() } } }
                    .onAppear { focused = true }
            } else {
                Text(unit.text(value))
                    .editableNumber()
                    .font(.system(size: 11, design: .monospaced))
                    .frame(width: 52, alignment: .trailing)
                    .numberBox()
                    .contentShape(Rectangle())
                    .onTapGesture { text = unit.text(value); editing = true }
                    .modifier(Scrub(enabled: true, step: unit.dragStep, snap: unit.step, limit: range,
                                    start: { value },
                                    change: { v, phase in if phase != .cancel || value != v { value = v } }))
                    .help(L("押すと数字を打てる（Return で決める、esc でやめる）。左右にドラッグでも変わり、shift を押しながらだと細かく変わる", "Click to type a value (Return to set, esc to cancel). Drag left or right to change it; hold shift for fine steps"))
            }
            if defaultValue != nil {
                Button { reset() } label: { Image(systemName: "arrow.counterclockwise") }
                    .buttonStyle(BlenderButtonStyle())
                    .disabled(atDefault)
                    .opacity(atDefault ? 0.3 : 1)
                    .help(L("最初の値（\(unit.text(defaultValue ?? 0))）に戻す。名前のダブルクリックでも戻る", "Reset to the default (\(unit.text(defaultValue ?? 0))). Double-clicking the name also resets"))
            }
        }
        .help(help)
    }

    private func reset() { if let d = defaultValue { value = d } }

    private func commit() {
        editing = false
        if let v = unit.parse(text) { value = min(max(v, range.lowerBound), range.upperBound) }
        // Leave the field so the keys (space, arrows) work again at once.
        DispatchQueue.main.async { NSApp.keyWindow?.makeFirstResponder(nil) }
    }
}

/// A fold's title that opens and closes when the words are clicked too (not only the triangle).
struct FoldLabel: View {
    let title: String
    @Binding var isOpen: Bool
    var warn = false
    var help: String? = nil
    @State private var hover = false
    var body: some View {
        HStack(spacing: 4) {
            Text(title).font(.system(size: 12, weight: .semibold))
            if warn { Text(L("⚠︎ 読めない", "⚠︎ can't read")).font(.caption).foregroundColor(.red).warningHelp("can't read mask") }
            Spacer()
            if let h = help { HelpButton(anchor: h, shown: hover) }
        }
        .headerBar()
        .contentShape(Rectangle())
        .onHover { hover = $0 }
        .onTapGesture { withAnimation { isOpen.toggle() } }
        .guideMenu(help)
    }
}

/// Marks the rows of a left list, so ↑ ↓ can tell which list has the keyboard (the list's table
/// is the first responder after a click) even when the row's click handler did not run
/// (Akira 2026-11-26: ↑ ↓ did nothing in Layers or Footage).
struct ListMark: NSViewRepresentable {
    enum Kind { case layers, clips }
    let kind: Kind
    final class Mark: NSView {
        var kind: Kind = .layers
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
    }
    func makeNSView(context: Context) -> Mark { let m = Mark(); m.kind = kind; return m }
    func updateNSView(_ m: Mark, context: Context) { m.kind = kind }
    /// Which list this table shows, from the marks in its rows.
    static func kind(of v: NSView) -> Kind? {
        if let m = v as? Mark { return m.kind }
        for s in v.subviews { if let k = kind(of: s) { return k } }
        return nil
    }
}

/// A section that closes and opens by clicking its title, like After Effects (Akira 2026-11-26).
/// Open by default; kept per Mac.
struct FoldSection<Content: View>: View {
    let title: String
    var help: String?
    /// Shows the "Seat B" tag in the title bar while another seat is being edited.
    var seatTag: AppModel?
    @AppStorage private var open: Bool
    @State private var hover = false
    @ViewBuilder let content: () -> Content
    init(_ title: String, key: String, help: String? = nil, seatTag: AppModel? = nil, @ViewBuilder content: @escaping () -> Content) {
        self.title = title; self.help = help; self.seatTag = seatTag; self.content = content
        _open = AppStorage(wrappedValue: true, "ui.fold." + key)
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 4) {
                Image(systemName: "chevron.right")
                    .font(.system(size: 9, weight: .bold)).foregroundColor(.secondary)
                    .rotationEffect(.degrees(open ? 90 : 0))
                    .frame(width: 10)
                Text(title).font(.system(size: 12, weight: .semibold)).lineLimit(1).truncationMode(.middle)
                if let h = help { HelpButton(anchor: h, shown: hover) }
                if let m = seatTag { SeatTag(model: m) }
                Spacer(minLength: 0)
            }
            .headerBar()
            .contentShape(Rectangle())
            .onHover { hover = $0 }
            .onTapGesture { withAnimation(.easeInOut(duration: 0.15)) { open.toggle() } }
            .guideMenu(help)
            .help(open ? L("見出しを押すと閉じる", "Click the title to close") : L("見出しを押すと開く", "Click the title to open"))
            if open { content() }
        }
    }
}

/// Shows a cursor over its area with a cursor rect, which AppKit keeps right inside scroll views and
/// lists (NSCursor.push on hover was reset there, so the handles showed the arrow; Akira 2026-11-26).
/// Clicks and drags pass through to the view underneath.
struct CursorArea: NSViewRepresentable {
    let cursor: NSCursor
    final class Area: NSView {
        var cursor: NSCursor = .arrow
        override func resetCursorRects() { addCursorRect(bounds, cursor: cursor) }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        // Also a tracking area that sets the cursor itself: cursor rects alone may be skipped for a
        // view that takes no clicks (check 48). Tracking areas do not depend on hitTest.
        private var area: NSTrackingArea?
        override func updateTrackingAreas() {
            super.updateTrackingAreas()
            if let a = area { removeTrackingArea(a) }
            let a = NSTrackingArea(rect: .zero, options: [.cursorUpdate, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect],
                                   owner: self, userInfo: nil)
            addTrackingArea(a); area = a
        }
        /// The area the pointer last went into (to put its cursor back after a drag).
        static weak var last: Area?
        override func cursorUpdate(with event: NSEvent) { cursor.set() }
        override func mouseEntered(with event: NSEvent) { Area.last = self; cursor.set() }
        override func mouseExited(with event: NSEvent) { NSCursor.arrow.set() }
        func contains(windowPoint p: NSPoint) -> Bool { bounds.contains(convert(p, from: nil)) }
    }
    func makeNSView(context: Context) -> Area { let v = Area(); v.cursor = cursor; return v }
    func updateNSView(_ v: Area, context: Context) {
        if v.cursor !== cursor { v.cursor = cursor; v.window?.invalidateCursorRects(for: v) }
    }
}

/// After a drag ends: the arrow back, then the window decides again from where the pointer is (a
/// cursor area under it sets its own cursor again; check 49 M1).
func cursorAfterDrag() {
    // Still over the line or number: its cursor; elsewhere the arrow (check 50 L2).
    if let a = CursorArea.Area.last, let w = a.window, a.contains(windowPoint: w.mouseLocationOutsideOfEventStream) {
        a.cursor.set()
    } else {
        NSCursor.arrow.set()
    }
    DispatchQueue.main.async {
        if let w = NSApp.keyWindow, let v = w.contentView { w.invalidateCursorRects(for: v) }
    }
}

/// A row of items with a small caption centred over it. The caption adds no width of its own (it may be wider
/// than the items and overhangs both sides evenly), so the centres stay equal (checked by a test).
struct CaptionedGroup<Caption: View, Content: View>: View {
    let caption: Caption
    @ViewBuilder let content: () -> Content
    var body: some View {
        VStack(alignment: .center, spacing: 0) {
            caption.fixedSize().frame(width: 0)
            content()
        }
    }
}

/// The gap between two folded section headers in the inspector (Akira 2026-12-07: "too wide when
/// closed"): the column's spacing on each side of the 1 pt line. (A negative padding on the line did not
/// work: a view's layout height is not allowed below zero, so the spacing was left at 8 + 8.)
enum FoldLayout {
    static let spacing: CGFloat = 4
    /// Closed header to closed header: spacing + 1 pt line + spacing = 9 pt (it was 8 + 5 + 8 = 21 pt).
    static var closedGap: CGFloat { spacing + 1 + spacing }
}

/// A faint line between sections and property groups, like After Effects' Effect Controls (Akira 2026-11-26).
struct ThinLine: View {
    var body: some View {
        Rectangle().fill(Color(nsColor: .separatorColor)).frame(height: 1).opacity(0.7)
    }
}

struct StepHeader: View {
    let title: String
    let anchor: String
    @State private var hover = false
    var body: some View {
        HStack(spacing: 4) {
            Text(title).font(.headline)
            HelpButton(anchor: anchor, shown: hover)
        }
        .contentShape(Rectangle())
        .onHover { hover = $0 }
        .guideMenu(anchor)
        .padding(.top, 6)
    }
}

struct StepLine: View {
    let done: Bool
    let text: String
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Image(systemName: done ? "checkmark.circle.fill" : "circle")
                .foregroundColor(done ? .green : .secondary)
            Text(text).font(.callout).fixedSize(horizontal: false, vertical: true)
        }
    }
}

struct Inspector: View {
    @ObservedObject var model: AppModel
    /// Opens on 画面の調整 (or on 手順 until the show is saved), never on 展示の設定, which is
    /// touched once while setting up.
    @State private var tab = 0
    @AppStorage("learn.reboot") private var rebootChecked = false
    /// The Connected Macs table's column widths (drag the line at the right of a column name).
    @AppStorage("ui.cols.macs") private var macsCols = ""
    @State private var openPlace = true
    @State private var openCrop = false
    @State private var openMask = false
    @State private var openBlend = false
    @State private var openWarp = false
    @State private var openCut = false
    /// The tab inside Properties: 0 = Layer, 1 = Screen (kept per Mac).
    @AppStorage("ui.propTab") private var propTab = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // Properties at the left, Guide at the right; English names (Akira 2026-11-26).
            BlenderTabs(items: [(0, "Properties"), (1, "Setup"), (3, "Guide")], selection: $tab, reorderKey: "inspector")
                .padding(10)
                .onAppear { if model.showFile == nil { tab = 3 } }
            ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: FoldLayout.spacing) {
                    switch tab {
                    case 3: stepsSection
                    case 1: exhibitSection
                    default:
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
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            // A button under the preview: show where the same thing is set (Akira 2026-11-26).
            .onChange(of: model.inspectorReveal) { r in
                switch r.place {
                case "warp": tab = 0; propTab = 0; openWarp = true
                case "thisMac": tab = 1; UserDefaults.standard.set(true, forKey: "ui.fold.thisMac")
                default: return
                }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
                    withAnimation { proxy.scrollTo(r.place, anchor: .top) }
                }
            }
            // Editing corners or the mesh: show where it is controlled.
            .onChange(of: model.editMode) { m in
                guard m != .none else { return }
                tab = 0; propTab = 0; openWarp = true
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
                    withAnimation { proxy.scrollTo("warp", anchor: .bottom) }
                }
            }
            }
        }
    }

    /// The selected layer's mask is set but missing or unreadable.
    private var maskBroken: Bool {
        guard let p = model.selectedLayerIndex.flatMap({ model.editOutputs[$0.o].layers[$0.l].mask }) else { return false }
        return !FileManager.default.fileExists(atPath: p) || GPU.shared?.maskReady(p) == false
    }

    /// The steps for learning alone: each line is ticked by the app when it sees it done on this Mac.
    @ViewBuilder private var stepsSection: some View {
        Text(L("上から順に進めると、1 台で試すところから展示の形まで覚えられる。できたら ✓ が付く（この Mac で見えたことだけ）。", "Work from the top to learn everything from one Mac to an exhibition. A ✓ appears when done (only what this Mac can see)."))
            .font(.caption).foregroundColor(.secondary)
        Button(L("練習用のショーを開く", "Open the Practice Show")) { model.openPractice() }
            .help(L("Runway の映像 4 本と丸いマスクの見本。保存したショーはファイルに残る（保存前のショーは、替える前に確かめる）", "4 Runway clips and a round mask. Saved shows stay in their files (an unsaved show asks first)"))
        Button(L("サンプル（映像と設定）をダウンロード…", "Download Samples (clips and shows)…")) {
            if let u = URL(string: "https://github.com/akiranakayasu-eng/SyncPlayer/releases/latest") { NSWorkspace.shared.open(u) }
        }
        .help(L("音入りの映像と、そのまま開けるショーの一式（アプリとは別の zip、samples と付いたもの）を配っているページを開く。展開したら中の使い方.txt を見る", "Opens the page with clips with sound and ready-made shows (the zip named samples, separate from the app). Read the text file inside after unzipping"))

        StepHeader(title: "1. Play on one Mac", anchor: "step1")
        StepLine(done: !model.show.clips.isEmpty, text: L("映像を開く（練習用でも自分の映像でも）", "Open clips (practice or your own)"))
        StepLine(done: model.learnedSet.contains("played"), text: L("再生・停止する（space か上の「再生」）", "Play and stop (space or ▶ at the top)"))
        StepLine(done: model.learnedSet.contains("fullscreen"), text: L("Screens の各行の全画面ボタン（F）を押し、S で操作の窓を出し入れする", "Press the Full Screen button (F) on a Screen row; S shows and hides the control window"))

        StepHeader(title: "2. Build the picture", anchor: "step2")
        StepLine(done: model.learnedSet.contains("added"), text: L("左の Footage の ＋ か、右クリックの「差し替え」で自分の映像を入れる", "Add your clips with + or right-click › Replace Footage in Footage"))
        StepLine(done: model.learnedSet.contains("adjusted"), text: L("Properties のタブで位置・大きさ・四隅などを変える（⌘Z で戻せる）", "Change position, scale, corners in the Properties tab (⌘Z undoes)"))
        StepLine(done: model.learnedSet.contains("mask"), text: L("自分のマスク画像を使う（なくてもよい）", "Use your own mask image (optional)"))
        StepLine(done: model.showFile != nil, text: L("上の「別名で保存…」でショーを保存する", "Save the show with Save As… at the top"))

        StepHeader(title: "3. Sync several Macs", anchor: "step3")
        StepLine(done: model.learnedSet.contains("ident"), text: L("N で Mac の名前とディスプレイの番号を出す", "Press N to show Mac names and display numbers"))
        StepLine(done: model.learnedSet.contains("synced"), text: L("同じネットワークの別の Mac をフォロワーにして、札が緑になる（フォロワーの Mac で ✓）", "Make another Mac on the same network a follower; its badge turns green (✓ on the follower)"))

        StepHeader(title: "4. Set up the exhibition", anchor: "step4")
        StepLine(done: model.openAtLogin, text: L("Setup のタブで「ログインしたら開く」を入れる（全台）", "In Setup, turn on Open at Login (all Macs)"))
        StepLine(done: model.exhibitMaster, text: L("「起動したらマスターで始める」を 1 台だけに入れる（マスターの Mac で ✓）", "Turn on \"Start as master at launch\" on one Mac only (✓ on the master)"))
        Toggle(L("電源を切って入れ直し、同じ状態に戻るのを見た", "Restarted and saw it come back the same"), isOn: $rebootChecked)
            .font(.callout)

        Divider()
        Button(L("✓ の記録を消す", "Clear ✓ Marks")) { model.forgetLearned(); rebootChecked = false }
            .controlSize(.small)
            .help(L("次の人が最初から練習するとき", "For the next person to start from the beginning"))
    }

    /// Settings for an exhibition: after a restart the Mac comes back as it was.
    @ViewBuilder private var exhibitSection: some View {
        FoldSection("Pre-show Check", key: "check", help: "check") {
        HStack(spacing: 6) {
            Button(L("点検する", "Check")) { model.runExhibitCheck() }
                .help(L("展示に入る前に、この Mac の設定とつながりを一度に確かめる", "Check this Mac's settings and connections at once before the exhibition"))
            if model.checkedAt != nil {
                Button(L("クリア", "Clear")) { model.clearExhibitCheck() }
                    .help(L("点検の結果を消す（設定は変わらない）", "Clear the check results (settings are not changed)"))
            }
        }
        if let at = model.checkedAt {
            Text(L("点検した時刻 \(at.formatted(date: .omitted, time: .shortened))（直したら、もう一度押す）", "Checked at \(at.formatted(date: .omitted, time: .shortened)) (press again after fixing)"))
                .font(.caption).foregroundColor(.secondary)
            ForEach(model.checks) { c in
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Image(systemName: c.ok == true ? "checkmark.circle.fill" : c.ok == false ? "exclamationmark.triangle.fill" : "questionmark.circle")
                        .foregroundColor(c.ok == true ? .green : c.ok == false ? .orange : .secondary)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(c.text).font(.callout).fixedSize(horizontal: false, vertical: true)
                        if c.ok != true {
                            Text(c.ok == nil ? L("アプリからは確かめられない。", "Can't be checked from the app.") + c.fix : c.fix)
                                .font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
            }
        }
        }

        if model.isMaster || model.masterDevices != nil {
            ThinLine()
            FoldSection("Connected Macs", key: "macs", help: "macs") {
            Button { model.showSeatMapWindow() } label: { Label("Seat Map", systemImage: "square.grid.2x2") }
                .controlSize(.small)
                .help(L("全部の Seat と機器を図で見る（⇧⌘M）", "See every seat and machine as a map (⇧⌘M)"))
            // On the master: the followers it hears. On a follower: the master's list without this Mac, master first.
            let rows = model.isMaster ? model.peers.map { DeviceInfo(name: $0.name, os: $0.os, seat: $0.seat, ver: $0.ver, err: $0.err, warn: $0.warn) } : model.otherDevices
            if rows.isEmpty {
                Text(L("フォロワーはまだ見えない。ほかの Mac で SyncPlayer を開くと、ここに並ぶ。", "No followers yet. Open SyncPlayer on other Macs and they appear here."))
                    .font(.caption).foregroundColor(.secondary)
            } else {
                Grid(alignment: .leading, horizontalSpacing: 8, verticalSpacing: 3) {
                    GridRow {
                        ForEach(Array([L("名前", "Name"), "Seat", L("ずれ", "Error"), L("版・注意", "Version / Notes")].enumerated()), id: \.offset) { i, t in
                            ColumnTitle(title: t, index: i, count: 4, spec: $macsCols, padding: 0)
                        }
                    }
                    ForEach(Array(rows.enumerated()), id: \.offset) { _, p in
                        GridRow {
                            Text((p.master == true ? "♛ " : "") + p.name).lineLimit(1).truncationMode(.middle).columnWidth(macsCols, 0)
                            let clash = model.seatClash(p.seat)
                            Text(p.seat.map { clash ? "⚠︎ " + $0 : $0 } ?? "—").lineLimit(1)
                                .foregroundColor(clash ? .orange : .primary)
                                .modifier(WarnIf(text: clash ? "same seat" : nil))
                                .help(clash ? L("同じ Seat の Mac がほかにもあります。どちらかの Seat を変えてください", "Another Mac is the same seat. Change the seat on one of them") : "")
                                .columnWidth(macsCols, 1)
                            Text(p.err.map { String(format: "%.1f ms", abs($0)) } ?? "—")
                                .font(.system(size: 11, design: .monospaced)).columnWidth(macsCols, 2)
                            let other = (p.os == nil || p.os == "mac") && p.ver != AppModel.version   // Windows and iOS have their own version numbers
                            Text(other ? (p.ver == "?" ? L("⚠︎ 古い版", "⚠︎ old version") : L("⚠︎ 版 \(p.ver)", "⚠︎ version \(p.ver)")) : (p.warn.map { "⚠︎ " + $0 } ?? "OK"))
                                .foregroundColor(other || p.warn != nil ? .orange : .secondary)
                                .lineLimit(2).help(p.warn ?? p.ver)
                                .modifier(WarnIf(text: other ? (p.ver == "?" ? "old version" : "another version \(p.ver)") : p.warn))
                                .columnWidth(macsCols, 3)
                        }
                    }
                }
                .font(.caption)
            }
            }
        }

        ThinLine()
            .id("thisMac")   // scrolled to by the I and N buttons under the preview
        FoldSection("This Mac", key: "thisMac", help: "exhibit") {
        Grid(alignment: .leading, horizontalSpacing: 10, verticalSpacing: 3) {
            GridRow { Text(L("操作の窓の色", "Appearance")).foregroundColor(.secondary)
                      BlenderTabs(items: AppModel.UITheme.allCases.map { ($0, $0.label) },
                                  selection: Binding(get: { model.uiTheme }, set: { model.uiTheme = $0 }), spread: false)
                      .help(L("ライトかダーク。この Mac だけの設定", "Light or dark. This Mac only")) }
            GridRow { Text("Language / 言語").foregroundColor(.secondary)
                      BlenderTabs(items: UILang.allCases.map { ($0, $0.label) },
                                  selection: Binding(get: { model.uiLang }, set: { model.uiLang = $0 }), spread: false)
                      .help("English / 日本語 (this Mac only・この Mac だけ)") }
            GridRow { Text(L("名前", "Name")).foregroundColor(.secondary); Text(model.opts.name) }
            GridRow { Text(L("同期", "Sync")).foregroundColor(.secondary); Text(model.syncEnabled ? "Sync" : "No-Sync") }
            GridRow { Text(L("版", "Version")).foregroundColor(.secondary); Text(AppModel.version) }
            GridRow { Text(L("役", "Role")).foregroundColor(.secondary); Text(!model.syncEnabled ? "No-Sync" : model.isMaster ? L("マスター", "Master") : L("フォロワー", "Follower")) }
            GridRow { Text(L("起動したらマスターで始める", "Start as master at launch")).foregroundColor(.secondary); Text(model.exhibitMaster ? L("はい（開くとマスターで始まる）", "Yes (starts as master)") : L("いいえ", "No")) }
            GridRow { Text(L("操作の窓なしで開始", "Start without control window")).foregroundColor(.secondary); Text(model.startHidden ? L("はい", "Yes") : L("いいえ", "No")) }
            GridRow { Text(L("ログインで開く", "Open at login")).foregroundColor(.secondary); Text(model.openAtLogin ? L("はい", "Yes") : L("いいえ", "No")) }
            GridRow { Text(L("ショー", "Show")).foregroundColor(.secondary)
                      Text(model.showFile.map { ($0 as NSString).lastPathComponent } ?? L("まだ保存していない", "Not saved yet")).lineLimit(1).truncationMode(.middle) }
        }
        .font(.callout)
        }

        ThinLine()
        FoldSection("Exhibition Setup (once, when installing)", key: "setup") {
        Toggle(L("ログインしたら SyncPlayer を開く", "Open SyncPlayer at Login"), isOn: Binding(get: { model.openAtLogin }, set: { model.openAtLogin = $0 }))
        Text(L("全台で入れる。再起動のあとログインするだけで、前と同じ全画面・音・マスクに戻る。", "Turn on for all Macs. After a restart, logging in brings back the same full screen, sound and masks."))
            .font(.caption).foregroundColor(.secondary)
        Toggle(L("落ちたら 20 秒ほどで開き直す", "Reopen After a Crash (within ~20 s)"), isOn: Binding(get: { model.reopenAfterCrash }, set: { model.reopenAfterCrash = $0 }))
        Text(L("全台で入れる。クラッシュや強制終了で止まっても、自動で開き直して前と同じ状態に戻る。⌘Q・Q・再起動・シャットダウンでは開き直さない。強制終了で止めたいときは、先にこのスイッチを切る。", "Turn on for all Macs. After a crash or a force quit the app reopens by itself and returns to the same state. ⌘Q, Q, a restart and a shut down do not reopen it. To stop a force quit from coming back, turn this off first."))
            .font(.caption).foregroundColor(.secondary)
        Toggle(L("起動したとき操作の窓を出さない", "Start Without the Control Window"), isOn: $model.startHidden)
        Text(L("展示でフォロワーだけをする Mac に入れる。開くと前回のショーを、この Mac の Seat・全画面のまま開いて追従し、操作の窓は出ない。操作の窓は S で出し入れできる。", "For Macs that only follow in an exhibition. It opens the last show in this Mac's seat and full screen and follows the master, with no control window. S shows and hides the control window."))
            .font(.caption).foregroundColor(.secondary)
        Text(L("同期: ", "Sync: ") + (model.syncEnabled ? "Sync" : "No-Sync")).font(.callout)
        Text(L("変えるのは、メニューバーの Sync ▸ Sync 設定…（ここは表示だけ）。", "To change it: menu bar ▸ Sync ▸ Sync Settings… (this is only a display)."))
            .font(.caption).foregroundColor(.secondary)
        Toggle(L("起動したらマスターで始める（展示用・1 台だけ）", "Start as master at launch (exhibition, one Mac only)"), isOn: Binding(get: { model.exhibitMaster }, set: { model.setExhibitMaster($0) }))
        Text(L("全台のうち 1 台だけに入れる。入れるとすぐマスターになり、次から開くとマスターで始まって 3 秒後に自動で再生する。ほかの Mac は何もしなくてもフォロワーになり、どちらが先に開いても数秒でそろう。マスターを開き直すと、全台が頭から始め直す（2〜3 秒止まる）。", "One Mac only. It becomes master now, and from then on starts as master and plays 3 s after opening. The other Macs become followers by themselves and sync within seconds in any order. Reopening the master restarts all Macs from the top (2–3 s pause)."))
            .font(.caption).foregroundColor(.secondary)
        }

        ThinLine()
        FoldSection("Checks and Troubleshooting", key: "trouble", help: "trouble") {
        if model.netBlocked {
            Text(L("⚠︎ この Mac からネットワークに届いていない。ローカルネットワークの許可が切れているか、ネットワークにつながっていない。", "⚠︎ This Mac can't reach the network. Local Network permission is off, or it isn't connected."))
                .font(.caption).foregroundColor(.orange).warningHelp("can't reach the network")
            Button(L("ローカルネットワークの設定を開く", "Open Local Network Settings")) { model.openLocalNetworkSettings() }
        }
        Toggle(L("名前とディスプレイの番号を大きく出す（N）", "Show Names and Display Numbers (N)"), isOn: Binding(get: { model.showIdent }, set: { on in if on != model.showIdent { model.toggleIdent() } }))
        Text(L("どの Mac のどのディスプレイかを確かめる。マスターで入れると全台に出る。", "Find which Mac and display is which. On the master it shows on all Macs.")).font(.caption).foregroundColor(.secondary)
        Toggle(L("動作確認の文字を出す（I）", "Show Info Text (I)"), isOn: Binding(get: { model.infoShownNow }, set: { model.setInfoShown($0) }))
        Text(L("Screen の窓に、ずれなどの数字を出す。展示中は消しておく。", "Shows sync numbers on the screens. Turn off during the exhibition.")).font(.caption).foregroundColor(.secondary)
        if model.isMaster {
            Button(L("全台を頭からやり直す（R）", "Restart All from the Top (R)")) { model.master?.jump(to: 0) }
        }
        Text(L("1 台だけ映らない・ずれるときは、その Mac で Q キーを押して SyncPlayer を終了し、開き直す（数秒でそろう）。全部止まったときは、展示のマスターの Mac を開き直す。", "If one Mac is blank or off, press Q on it to quit SyncPlayer and reopen it (syncs in seconds). If all stopped, reopen the exhibition master."))
            .font(.caption).foregroundColor(.secondary)
        }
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
            DisclosureGroup(isExpanded: $openBlend) {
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
            } label: { FoldLabel(title: "Edge Blend", isOpen: $openBlend, help: "blend") }
        }
    }

    @ViewBuilder private var layerSection: some View {
        SelectedLayerHeader(model: model)
        Picker(L("映像", "Source"), selection: model.layerBinding(\.clipID, "")) {
            ForEach(model.show.clips) { c in Text(c.name).tag(c.id) }
        }
        SliderRow(label: L("不透明度", "Opacity"), value: model.layerBinding(\.opacity, 1), range: 0...1, defaultValue: 1, unit: ValueText.percent)

        // The Cut of the layer's footage (moved here from the Footage panel's tab; Akira 2026-12-04).
        ThinLine()
        DisclosureGroup(isExpanded: $openCut) {
            if let i = model.selectedLayerIndex, let clip = model.show.clip(model.editOutputs[i.o].layers[i.l].clipID) {
                CutsSection(model: model, layerID: model.editOutputs[i.o].layers[i.l].id, clipID: clip.id, path: clip.path)
                    .padding(.top, 4)
            } else {
                Text(L("このレイヤーには映像がありません", "This layer has no footage")).font(.caption).foregroundColor(.secondary)
            }
        } label: { FoldLabel(title: "Slice", isOpen: $openCut) }

        ThinLine()
        DisclosureGroup(isExpanded: $openPlace) {
            VStack(alignment: .leading, spacing: 6) {
                SliderRow(label: L("横の位置", "Position X"), value: model.lookBinding(\.posX, 0), range: -1...1, defaultValue: 0, unit: ValueText.signedPercent,
                          help: L("Screen の幅に対する割合。＋で右へ", "Fraction of the Screen's width. + is right"))
                SliderRow(label: L("縦の位置", "Position Y"), value: model.lookBinding(\.posY, 0), range: -1...1, defaultValue: 0, unit: ValueText.signedPercent,
                          help: L("Screen の高さに対する割合。＋で上へ", "Fraction of the Screen's height. + is up"))
                SliderRow(label: L("大きさ", "Scale"), value: model.lookBinding(\.scale, 1), range: 0.1...4, defaultValue: 1, unit: ValueText.percent,
                          help: L("レイヤーを四隅の真ん中を中心に大きく・小さく（Screen に映る大きさが変わる）。Slice の編集窓の「表示 ％」は編集窓の見え方だけで、これとは別", "Scales the layer about the middle of its corners (changes its size on the Screens). The Slice editor's \"View %\" only changes how that window is viewed and is separate from this"))
                SliderRow(label: L("回転", "Rotation"), value: model.lookBinding(\.rotation, 0), range: -180...180, defaultValue: 0, unit: ValueText.degrees)
                Button(L("位置・大きさ・回転を戻す（0）", "Reset Transform (0)")) {
                    guard var s = model.selectedLook else { return }
                    s.resetTransform(); model.updateLook(s)
                }
                Text(L("レイヤーを四隅・曲面ごと Screen の上で動かす（After Effects と同じ）。はみ出しは Screen の端でだけ切れる。", "Moves the whole layer, corners and mesh included, on the Screen (as in After Effects). Only the Screen's edge cuts it."))
                    .font(.caption).foregroundColor(.secondary)
            }
            .padding(.top, 4)
        } label: { FoldLabel(title: "Transform", isOpen: $openPlace, help: "place") }

        ThinLine()
        DisclosureGroup(isExpanded: $openCrop) {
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
        } label: { FoldLabel(title: "Crop", isOpen: $openCrop, help: "crop") }

        ThinLine()
        DisclosureGroup(isExpanded: $openMask) {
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
        } label: { FoldLabel(title: "Mask", isOpen: $openMask, warn: maskBroken, help: "mask") }

        ThinLine()
        DisclosureGroup(isExpanded: $openWarp) {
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
        } label: { FoldLabel(title: "Corner Pin & Mesh", isOpen: $openWarp, help: "warp") }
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

extension Text {
    /// A number that can be clicked and typed: bright text (the caller puts it in a rounded box,
    /// after Blender; Akira 2026-12-01). Plain when it cannot be changed here (e.g. on a follower).
    func editableNumber(_ on: Bool = true) -> Text {
        guard on else { return self }
        return self.foregroundColor(Color(nsColor: UIColors.editable))
    }
}

/// SyncPlayer ▸ Settings… (⌘,): this Mac's own preferences. The same look and language are also in
/// Setup › This Mac.
struct SettingsView: View {
    @ObservedObject var model: AppModel
    @State private var portText = ""
    @State private var pane: Pane = .appearance
    /// The window is fixed at 700 × 440 (landscape, a sidebar on the left like macOS Settings); a long pane scrolls inside it.
    static let size = CGSize(width: 700, height: 440)

    enum Pane: String, CaseIterable, Identifiable {
        case appearance = "Appearance", playing = "Playing", confirmations = "Confirmations", control = "Control", sync = "Sync"
        var id: String { rawValue }
        var icon: String {
            switch self {
            case .appearance: return "paintbrush"
            case .playing: return "play.rectangle"
            case .confirmations: return "checkmark.shield"
            case .control: return "antenna.radiowaves.left.and.right"
            case .sync: return "arrow.triangle.2.circlepath"
            }
        }
    }

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Pane.allCases) { p in
                    Button { pane = p } label: {
                        Label(p.rawValue, systemImage: p.icon)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.vertical, 6).padding(.horizontal, 8)
                            .background(RoundedRectangle(cornerRadius: 6).fill(pane == p ? Color.accentColor.opacity(0.3) : Color.clear))
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
                Spacer()
            }
            .padding(10).frame(width: 170)
            Divider()
            Group {
                switch pane {
                case .appearance: Form { appearanceSection }.formStyle(.grouped)
                case .playing: Form { playingSection }.formStyle(.grouped)
                case .confirmations: Form { confirmSection }.formStyle(.grouped)
                case .control: Form { controlSection }.formStyle(.grouped)
                case .sync: ScrollView { SyncSettingsView(model: model).frame(maxWidth: .infinity, alignment: .leading) }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .frame(width: Self.size.width, height: Self.size.height)
    }

    @ViewBuilder private var appearanceSection: some View {
        Section("Appearance") {
            Text(L("操作の窓の色", "Appearance"))
            BlenderTabs(items: AppModel.UITheme.allCases.map { ($0, $0.label) },
                        selection: Binding(get: { model.uiTheme }, set: { model.uiTheme = $0 }))
            Text("Language / 言語")
            BlenderTabs(items: UILang.allCases.map { ($0, $0.label) },
                        selection: Binding(get: { model.uiLang }, set: { model.uiLang = $0 }))
        }
    }

    @ViewBuilder private var playingSection: some View {
        Section("While Playing") {
            Picker(L("操作の窓を休ませる", "Rest the control window"), selection: Binding(get: { model.restAfter }, set: { model.restAfter = $0 })) {
                Text(L("10 秒さわらないと", "After 10 s unused")).tag(10.0)
                Text(L("1 分さわらないと", "After 1 min unused")).tag(60.0)
                Text(L("休ませない", "Never")).tag(0.0)
            }
            Text(L("使っていないと、プレビューを止めて文字の更新を減らす（Screen の映像は止まらない）。", "When unused, the preview stops and text updates slow down (the screens keep playing)."))
                .font(.caption).foregroundColor(.secondary)
                .help(L("再生中に操作の窓を使っていないと、プレビューを止め、文字の更新を 1 秒に 1 回にする（Screen の映像は止まらない）。マウスかキーで戻る。操作の窓を隠す（S）と、すぐ休む。本番は S で隠しておくのがいちばん軽い。",
                        "While playing and unused, the preview stops and the words update once a second (the screens keep playing). The mouse or a key wakes it. Hiding the control window (S) rests it at once; for a show, hiding it is the lightest."))
        }
    }

    @ViewBuilder private var confirmSection: some View {
        Section("Ask before (deletions can be undone with ⌘Z either way)") {
            ForEach(AppModel.ConfirmKind.allCases) { k in
                Toggle(k.label, isOn: model.asksBinding(k))
            }
        }
    }
}

/// A clip's length at the right of a list row (Akira 2026-11-26). The clip the loop follows is
/// marked with a loop sign.
/// The right edge (global x) of the rows' Duration column; the header reads it to line up.
struct DurationEdgeKey: PreferenceKey {
    static var defaultValue: CGFloat? = nil
    static func reduce(value: inout CGFloat?, nextValue: () -> CGFloat?) { if let n = nextValue() { value = n } }
}

struct LengthText: View {
    let seconds: Double
    let loop: Bool
    /// On a selected (orange) row: the row's own light text colour, not grey.
    var selected = false
    /// Which list's Duration column width it follows (the header's line moves it).
    var colKey = "layers"
    /// One width for both lists, so the Duration columns line up (Akira 2026-12-06).
    @AppStorage("ui.col.layers.duration") private var layersW = 0.0
    var body: some View {
        let w = layersW
        HStack(spacing: 2) {
            if loop { Image(systemName: "repeat").font(.system(size: 9, weight: .bold)) }
            Text(seconds > 0 ? timeString(seconds) : "–:––.–")
        }
        .frame(width: w > 0 ? CGFloat(w) : ColumnHeader.durationDefault, alignment: .trailing)   // right-aligned: the spare width of the column is on the left, not before the scroll bar (Akira 2026-12-07)
        .background(GeometryReader { g in Color.clear.preference(key: DurationEdgeKey.self, value: g.frame(in: .global).maxX) })
        .font(.system(size: 10, weight: loop ? .bold : .regular, design: .monospaced))
        .foregroundColor(loop ? Color(red: 0.42, green: 0.85, blue: 1.0) : selected ? Color(nsColor: UIColors.selectText) : .secondary)
        .help(loop ? L("長さ（ループの長さがこの映像に合わせてある。右クリックで外せる）", "Duration (the loop length follows this clip; right-click to turn off)") : L("長さ", "Duration"))
    }
}

/// Column names over a list (# · Name · Duration). Name and Duration sort what the list shows:
/// ascending, descending, then the list's own order again, with an arrow beside the sorted column
/// (like Finder). # switches the layer numbers between ascending and descending.
struct ColumnHeader: View {
    let numberWidth: CGFloat?
    let gapForEye: Bool
    /// Extra room before the Name column (the Layers thumbnail, 0 when hidden).
    var extraGap: CGFloat = 0
    /// The gap between columns: the same as the rows below (Layers 8, Footage 4), so Name starts
    /// over the rows' names.
    let spacing: CGFloat
    @Binding var sort: AppModel.ListSort?
    let nameKey: AppModel.SortKey
    let help: String
    /// "layers" or "clips": the Duration column's width is kept under it (ui.col.<key>.duration).
    var colKey = "layers"
    static let durationDefault: CGFloat = 64
    /// The same width in Layers and Footage, so the Duration columns line up (Akira 2026-12-06).
    @AppStorage("ui.col.layers.duration") private var layersW = 0.0
    private var durationW: CGFloat { layersW > 0 ? CGFloat(layersW) : Self.durationDefault }
    private func setDuration(_ w: CGFloat?) { layersW = Double(w ?? 0) }
    /// false: plain column names (Layers: the order is the stack, set by dragging rows).
    var sortable = true
    /// Where the rows' Duration column ends (global x); nil until a row has been measured.
    var rowEdge: CGFloat? = nil
    @State private var headerMaxX: CGFloat = 0
    var body: some View {
        HStack(spacing: spacing) {
            if let w = numberWidth, !sortable {
                Text("#").frame(width: w, alignment: .trailing).foregroundColor(.secondary)
            } else if let w = numberWidth {
                // # ascending (1 on top) is the list's own order (nil), so a press turns it round
                // from there, and from any other column goes back to it.
                let up: Bool? = sort == nil ? true : (sort?.key == .number ? false : nil)
                Button { sort = sort == nil ? AppModel.ListSort(key: .number, ascending: false) : nil } label: {
                    HStack(spacing: 1) {
                        Text("#")
                        if let up { Image(systemName: up ? "chevron.up" : "chevron.down").font(.system(size: 7, weight: .bold)) }
                    }
                    .fixedSize()
                    .frame(width: w, alignment: .trailing)
                    .foregroundColor(up == nil ? .secondary : .primary).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help(help)
            }
            if gapForEye { Color.clear.frame(width: 18, height: 1); Color.clear.frame(width: 18, height: 1) }   // eye, sound
            if extraGap > 0 { Color.clear.frame(width: extraGap - 8, height: 1) }
            // The press area runs along the column (Name to the middle, Duration from it), not just
            // over the letters (check 74 L2).
            head("Name", nameKey, alignment: .leading)
            // The line between Name and Duration: drag it left to widen Duration (inverted), ↔ pointer.
            ColumnGrip(current: { durationW }, set: setDuration, inverted: true)
                .padding(.horizontal, -4)
            head("Duration", .length, alignment: .trailing)
                .frame(width: durationW)
        }
        .font(.system(size: 10, weight: .semibold))
        // Lined up with the rows' text inside the list's inset: the right side follows where the rows' Duration
        // column really ends.
        .padding(.leading, 10)
        .padding(.trailing, rowEdge.map { max(0, headerMaxX - $0) } ?? 10)
        .padding(.bottom, -2)
        .background(GeometryReader { g in
            Color.clear.onAppear { headerMaxX = g.frame(in: .global).maxX }
                .onChange(of: g.frame(in: .global).maxX) { headerMaxX = $0 }
        })
    }
    private func head(_ title: String, _ key: AppModel.SortKey, alignment: Alignment) -> AnyView {
        if !sortable {
            return AnyView(Text(title).foregroundColor(.secondary).frame(maxWidth: .infinity, alignment: alignment))
        }
        let up: Bool? = sort?.key == key ? sort?.ascending : nil
        return AnyView(Button { sort = AppModel.nextSort(sort, key) } label: {
            HStack(spacing: 2) {
                Text(title)
                if let up { Image(systemName: up ? "chevron.up" : "chevron.down").font(.system(size: 8, weight: .bold)) }
            }
            .foregroundColor(up == nil ? .secondary : .primary)
            .frame(maxWidth: .infinity, alignment: alignment)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(help))
    }
}


/// The seat's sounds: a button (the first movie's name and how many more) that opens the list.
/// One row per sound: mute, movie, volume, output device, remove. "Add a sound" adds a row.
struct AudioSoundsList: View {
    @ObservedObject var model: AppModel
    /// In the Audio tab (full width, scrolls) instead of the old popover (Akira 2026-12-07).
    var inTab = false
    @State private var devices: [AudioDevices.Device] = []

    private func deviceName(_ uid: String?) -> String {
        guard let uid else { return L("システムの出力", "System output") }
        return devices.first { $0.id == uid }?.name ?? L("（この Mac に無い出力）", "(not on this Mac)")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            // The header is the master switch of the whole Seat's sound (Akira 2026-12-07: make it clear that it
            // is the whole): a larger icon, bigger bold title and its own band, like a master fader strip; the
            // rows below are the single movies.
            HStack(spacing: 10) {
                Button { model.setAudio(!model.viewAudioOn) } label: {
                    Image(systemName: model.viewAudioOn ? "speaker.wave.3.fill" : "speaker.slash.fill")
                        .font(.system(size: 18))
                        .foregroundColor(model.viewAudioOn ? .primary : .secondary).frame(width: 28, height: 24)
                }
                .buttonStyle(BlenderButtonStyle())
                .help(model.isViewingOtherSeat ? L("Seat \(model.viewSeatName) の音の入／切（その Seat の PC で鳴る）", "Sound on/off for Seat \(model.viewSeatName) (plays on that seat's PC)") : model.audioOn ? L("この Mac で音を出している（A キーで消す）", "Sound on for this Mac (A to mute)") : L("この Mac では音を出さない（A キーで出す）", "Sound off for this Mac (A to turn on)"))
                VStack(alignment: .leading, spacing: 1) {
                    Text(model.isViewingOtherSeat ? "Audio · Seat \(model.viewSeatName)" : "Audio").font(.system(size: 14, weight: .bold))
                        .foregroundColor(model.isViewingOtherSeat ? Color(nsColor: UIColors.seatEdit) : .primary)
                    Text(L("全体（この Seat の全 Screen の音）", "Master (all Screens of this Seat)")).font(.caption2).foregroundColor(.secondary)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8).padding(.vertical, 6)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color.primary.opacity(0.08)))
            // Sound exists only for movies on this seat's Layers (Akira 2026-12-07): one row per such movie, a switch each.
            if model.viewAudioChoices.isEmpty {
                Text(L("この Seat の Layer に映像がありません。音は Layer にある映像からだけ出せます", "No movie on this seat's layers. Sound can only come from movies on a layer")).font(.caption).foregroundColor(.secondary)
            }
            ForEach(model.viewAudioChoices) { c in
                row(model.viewSounds.first { $0.clip == c.id }, clip: c)
            }
            Text(L("音が出るのは、この Seat の Layer にある映像だけです。出力先の一覧は、この画面を開いたときのものです。", "Only movies on this seat's layers can play sound. The output list is from when this window opened."))
                .font(.caption2).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(inTab ? 4 : 12)
        .frame(width: inTab ? nil : 520, alignment: .leading)
        .frame(maxWidth: inTab ? .infinity : nil, alignment: .leading)
        .onAppear { devices = AudioDevices.outputs() }
    }

    /// Change this movie's sound row, making it first if it has none.
    private func edit(_ clip: String, _ f: @escaping (inout SeatSound) -> Void) {
        model.editSounds { l in
            if let k = l.firstIndex(where: { $0.clip == clip }) { f(&l[k]) } else { var n = SeatSound(clip: clip); f(&n); l.append(n) }
        }
    }

    private func row(_ cur: SeatSound?, clip c: Clip) -> some View {
        let s = cur ?? SeatSound(clip: c.id)
        let on = cur != nil && cur?.muted != true
        return HStack(spacing: 6) {
            Button { if cur == nil { edit(c.id) { _ in } } else { edit(c.id) { $0.muted = ($0.muted == true) ? nil : true } } } label: {
                Image(systemName: on ? "speaker.wave.2.fill" : "speaker.slash").frame(width: 18)
                    .foregroundColor(on ? .primary : .secondary)
            }
            .buttonStyle(BlenderButtonStyle())
            .help(on ? L("この映像の音を出している。押すと消す", "This movie's sound plays. Press to mute it") : L("この映像の音は出さない。押すと出す", "This movie's sound is off. Press to play it"))
            Label(c.name, systemImage: "waveform").lineLimit(1).truncationMode(.middle)
                .frame(minWidth: 140, maxWidth: inTab ? 420 : 140, alignment: .leading)
                .foregroundColor(on ? .primary : .secondary)
            Text(model.screensUsing(c.id)).font(.caption2).foregroundColor(.secondary).lineLimit(1)
                .frame(width: 70, alignment: .leading)
                .help(L("この映像を使っている Screen", "The Screens that use this movie"))
            Group {
                Slider(value: Binding(get: { s.level }, set: { v in edit(c.id) { $0.volume = v } }), in: 0...1)
                    .frame(width: 90)
                    .help(L("この音の音量", "Volume of this sound"))
                Text("\(Int((s.level * 100).rounded()))%").font(.caption.monospacedDigit()).frame(width: 38, alignment: .trailing)
                Menu {
                    Button { edit(c.id) { $0.device = nil } } label: {
                        Label(L("システムの出力", "System output"), systemImage: s.device == nil ? "checkmark" : "speaker")
                    }
                    Divider()
                    ForEach(devices) { d in
                        Button { edit(c.id) { $0.device = d.id } } label: {
                            Label(d.name, systemImage: s.device == d.id ? "checkmark" : "speaker")
                        }
                    }
                } label: {
                    Label(deviceName(s.device), systemImage: "hifispeaker").lineLimit(1)
                }
                .menuStyle(.borderlessButton)
                .frame(width: 120)
                .help(L("この音の出力先（スピーカー・HDMI・Bluetooth など）", "Where this sound plays (speakers, HDMI, Bluetooth...)"))
            }
            .disabled(cur == nil)
            .opacity(cur == nil ? 0.45 : 1)
        }
    }
}


/// Sizes of the Layers / Footage lists. The empty row at the end of a list is where a click clears the selection
/// and a drag draws the picking box, so it must always be in view.
enum ListLayout {
    /// Tall enough for the rows (up to `max`; more scroll) plus one empty row.
    static func height(rows: Int, max m: Int, row: CGFloat = 28) -> CGFloat {
        CGFloat(Swift.min(Swift.max(rows, 2), m) + 1) * row + 12
    }
    /// The empty row fills what the rows leave (a list dragged taller than its rows included), 28 pt at least.
    static func emptyRow(listHeight h: CGFloat, rows: Int, row: CGFloat = 28) -> CGFloat {
        Swift.max(row, h - CGFloat(rows) * row - 14)
    }
}


/// The preview grid's spacing (% of the Screen's width), chosen from a list like the zoom beside it
/// (Akira 2026-12-07: "make 10% a pulldown"); the same size and look as the other bar buttons.
struct GridPercentField: View {
    @ObservedObject var model: AppModel
    @State private var open = false
    static let choices: [Double] = [2, 5, 10, 12.5, 20, 25, 50]
    var body: some View {
        Button { open.toggle() } label: {
            HStack(spacing: 3) {
                Text(String(format: "%g%%", model.gridPercent)).font(.system(size: 11).monospacedDigit())
                Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold))
            }
            .frame(width: 58, height: 18)
        }
        .buttonStyle(BlenderButtonStyle(selected: open))
        .help(L("格子の間隔（Screen の幅の %）。押して選ぶ", "Grid spacing (% of the Screen's width). Press to choose"))
        .popover(isPresented: $open, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 2) {
                ForEach(GridPercentField.choices, id: \.self) { v in
                    Button {
                        model.gridPercent = v; open = false
                    } label: {
                        HStack {
                            Text(String(format: "%g %%", v))
                            Spacer(minLength: 12)
                            if model.gridPercent == v { Image(systemName: "checkmark") }
                        }
                        .contentShape(Rectangle())
                    }
                }
            }
            .buttonStyle(.plain)
            .padding(10).frame(minWidth: 110, alignment: .leading)
        }
    }
}
