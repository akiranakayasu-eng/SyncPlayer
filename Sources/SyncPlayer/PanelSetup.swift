import SwiftUI
import AppKit

/// Settings for an exhibition: after a restart the Mac comes back as it was.
struct SetupPanel: View {
    @ObservedObject var model: AppModel
    /// The Connected Macs table's column widths (drag the line at the right of a column name).
    @AppStorage("ui.cols.macs") private var macsCols = ""

    var body: some View {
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
}
