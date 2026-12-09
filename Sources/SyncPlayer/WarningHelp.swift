import SwiftUI

/// Click a warning to see what happened and how to fix it, one click at a time (Akira 2026-12-04).
/// Every warning the app prints goes through `.warningHelp(text)`: the kind is found from the
/// warning's own words (Japanese or English), so a warning from another Mac is explained too.
enum WarningKind {
    case mask, clipMissing, clipCantOpen, loading, frames, error, network, version, anotherMaster, seatClash, oldShow, generic

    static func of(_ t: String) -> WarningKind {
        func has(_ ws: String...) -> Bool { ws.contains { t.localizedCaseInsensitiveContains($0) } }
        if has("マスクが読め", "can't read mask", "missing mask") { return .mask }
        if has("素材がない", "clip missing", "missing movie", "missing clip") { return .clipMissing }
        if has("映像が開けない", "開けない", "can't open") { return .clipCantOpen }
        if has("読み込み中", "loading") { return .loading }
        if has("コマが届かない", "frames not arriving") { return .frames }
        if has("ずれが大きい", "large error") { return .error }
        if has("ネットワークに届", "can't reach the network", "can't reach") { return .network }
        if has("版がちがう", "版が分からない", "古い版", "old version", "another version", "version differs", "version unknown", "版 ") { return .version }
        if has("ほかの mac がマスター", "another mac is master") { return .anotherMaster }
        if has("同じ seat", "two in one seat", "same seat") { return .seatClash }
        if has("前の版のショー", "earlier-version show") { return .oldShow }
        return .generic
    }

    /// (what happened, steps to fix: one click each)
    var help: (title: String, what: String, steps: [String]) {
        switch self {
        case .mask: return (L("マスクが読めない", "A mask can't be read"),
            L("レイヤーに付けたマスクの画像が、この Mac で見つからないか、開けません。そのレイヤーはマスクなしで出ます。", "The mask image set on a layer is missing on this Mac or can't be opened. That layer plays without the mask."),
            [L("右の Properties でそのレイヤーを選ぶ", "Select that layer, then open Properties on the right"),
             L("Mask を開いて「画像を選ぶ…」を押し、マスクの画像をもう一度選ぶ", "Open Mask, press Choose Image… and pick the mask image again"),
             L("画像が別の Mac にしかないときは、この Mac にコピーしてから、前の手順をやり直す", "If the image is only on another Mac, copy it to this Mac first, then redo the previous step"),
             L("マスクが要らないときは、Mask の「外す」を押す", "If you don't need the mask, press Remove in Mask")])
        case .clipMissing: return (L("素材のファイルがない", "A footage file is missing"),
            L("ショーが使う映像・画像のファイルが、この Mac の決まった場所にありません。", "A video or image the show uses is not where this Mac expects it."),
            [L("左の Footage タブを開く（⚠︎ の付いた行が対象）", "Open the Footage tab on the left (rows marked ⚠︎)"),
             L("その行を右クリックして「差し替え」を選ぶ", "Right-click the row and choose Replace Footage"),
             L("元のファイルを選ぶ", "Pick the original file")])
        case .clipCantOpen: return (L("映像が開けない", "A clip can't be opened"),
            L("ファイルはありますが、この Mac で開けません（壊れている、形式が合わない、など）。", "The file exists but this Mac can't open it (damaged, or an unsupported format)."),
            [L("Footage で ⚠︎ の行を選び、下の Info の「状態」を読む（「この Mac では再生できない形式」なら、4:4:4・10 ビットなどを古い Mac が復号できない）", "In Footage, select the ⚠︎ row and read Status in Info (\"not playable on this Mac\" means e.g. 4:4:4 or 10-bit that an older Mac can't decode)"),
             L("その映像を 4:2:0 の H.264 mp4 に変換する（例: ffmpeg -i 元.mp4 -pix_fmt yuv420p -c:a copy 新.mp4）", "Convert it to 4:2:0 H.264 mp4 (e.g. ffmpeg -i in.mp4 -pix_fmt yuv420p -c:a copy out.mp4)"),
             L("行を右クリックして「差し替え」で、変換したファイルを選ぶ", "Right-click the row, choose Replace Footage and pick the converted file")])
        case .loading: return (L("読み込み中", "Still loading"),
            L("映像を読み込んでいる途中です。大きい映像では少し待ちます。", "A clip is still loading. Large clips take a while."),
            [L("そのまま 10〜30 秒待つ", "Wait 10–30 seconds"),
             L("消えないときは Debug タブで、どの映像か確かめる", "If it stays, open the Debug tab to see which clip"),
             L("それでも消えないときは Footage の行を右クリックして「差し替え」", "Still there: right-click the row in Footage and choose Replace Footage")])
        case .frames: return (L("コマが届かない", "Frames are not arriving"),
            L("マスターから映像のコマが届いていません（ネットワークが遅い・切れている）。", "Frames from the master are not arriving (slow or broken network)."),
            [L("この Mac とマスターが同じネットワークにつながっているか確かめる", "Check that this Mac and the master are on the same network"),
             L("有線 LAN につなぎ直す（Wi-Fi が弱いとき）", "Use wired LAN if Wi-Fi is weak"),
             L("直らないときは Footage の ⚠︎ を右クリックして「差し替え」で、この Mac に映像を置く", "If it stays, put the clip on this Mac (Footage › right-click › Replace Footage)")])
        case .error: return (L("再生のずれが大きい", "Playback error is large"),
            L("この Mac の再生位置が、マスターとの基準からずれています。", "This Mac's playback position is off from the master's reference."),
            [L("マスターで停止 → 再生をやり直す", "On the master, stop and play again"),
             L("続くときは Debug タブで jumps・dropped が増えていないか見る", "If it continues, check jumps and dropped in the Debug tab"),
             L("Wi-Fi なら有線 LAN にする", "Use wired LAN instead of Wi-Fi")])
        case .network: return (L("ネットワークに届かない", "Can't reach the network"),
            L("この Mac から、ほかの機器へ通信できません。ローカルネットワークの許可が切れているか、つながっていません。", "This Mac can't talk to other devices. Local Network permission is off, or it isn't connected."),
            [L("システム設定 › プライバシーとセキュリティ › ローカルネットワークを開く", "Open System Settings › Privacy & Security › Local Network"),
             L("SyncPlayer をオンにする", "Turn SyncPlayer on"),
             L("SyncPlayer を終了して開き直す", "Quit and reopen SyncPlayer"),
             L("それでもだめなら、Wi-Fi か LAN ケーブルがマスターと同じネットワークか確かめる", "Still no: check that Wi-Fi or the LAN cable is on the master's network")])
        case .version: return (L("版がそろっていない", "Versions differ"),
            L("つないだ Mac の SyncPlayer の版が違います。版が違うと同期や表示が合わないことがあります。", "The connected Macs run different SyncPlayer versions, which can break sync or display."),
            [L("全部の Mac で SyncPlayer を同じ版にする（最新版を入れ直す）", "Install the same, latest version on every Mac"),
             L("入れ替えたら SyncPlayer を開き直す", "Reopen SyncPlayer after updating"),
             L("版は Seat Map の「Version」の列で確かめる", "Check versions in the Seat Map Version column")])
        case .anotherMaster: return (L("マスターが 2 台ある", "Two masters"),
            L("展示のマスターは 1 台だけです。ほかの Mac がすでにマスターです。", "An exhibition has one master. Another Mac is already master."),
            [L("この Mac のマスター/フォロワーの切り替えで「フォロワー」を選ぶ", "On this Mac, switch the role to Follower"),
             L("この Mac をマスターにしたいときは、先にもう一方をフォロワーにする", "To make this Mac master, set the other one to Follower first")])
        case .seatClash: return (L("同じ Seat に 2 台", "Two Macs in one seat"),
            L("1 つの Seat に Mac が 2 台あります。予備機なら問題ありません。そうでなければ Seat の選び間違いです。", "Two Macs are in one seat. Fine for a spare; otherwise a seat was chosen wrongly."),
            [L("Seat Map でその Seat の Mac を確かめる", "Open Seat Map and look at that seat"),
             L("違う方の Mac を、その Mac で正しい Seat に切り替える（カードの ⇄）", "On the wrong Mac, switch to the right seat (⇄ on the card)")])
        case .oldShow: return (L("前の版のショー", "Show from an earlier version"),
            L("前の版で作ったショーを開いたので、レイヤーの見え方（位置・大きさ・回転）が変わっています。", "This show was made in an earlier version, so layers may look different (position, scale, rotation)."),
            [L("右の Properties › Transform を開く", "Open Properties › Transform on the right"),
             L("位置・大きさ・回転を合わせ直す", "Adjust position, scale and rotation")])
        case .generic: return (L("お知らせ", "Notice"),
            L("全文は下の Debug タブにあります。", "The full text is in the Debug tab."),
            [L("下のタブの Debug を開く", "Open the Debug tab under Preview"),
             L("全文をコピーして報告に貼る", "Copy the text and paste it in a report")])
        }
    }
}

private struct WarningHelpModifier: ViewModifier {
    let text: String
    @State private var shown = false
    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .onTapGesture { shown = true }
            .onHover { if $0 { NSCursor.pointingHand.push() } else { NSCursor.pop() } }
            .popover(isPresented: $shown, arrowEdge: .bottom) { WarningHelpView(text: text) }
    }
}

struct WarningHelpView: View {
    let text: String
    var body: some View {
        let h = WarningKind.of(text).help
        VStack(alignment: .leading, spacing: 8) {
            Label(h.title, systemImage: "exclamationmark.triangle.fill").font(.headline).foregroundColor(.orange)
            Text(text).font(.caption).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
            Text(L("何が起きたか", "What happened")).font(.caption.bold())
            Text(h.what).fixedSize(horizontal: false, vertical: true)
            Text(L("直し方", "How to fix")).font(.caption.bold())
            ForEach(Array(h.steps.enumerated()), id: \.offset) { i, s in
                HStack(alignment: .top, spacing: 6) {
                    Text("\(i + 1).").monospacedDigit()
                    Text(s).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .font(.callout)
        .padding(14)
        .frame(width: 340, alignment: .leading)
    }
}

extension View {
    /// Click to see what happened and how to fix it.
    func warningHelp(_ text: String) -> some View { modifier(WarningHelpModifier(text: text)) }
}

/// `.warningHelp` only when there is a warning text.
struct WarnIf: ViewModifier {
    let text: String?
    func body(content: Content) -> some View {
        if let t = text { content.warningHelp(t) } else { content }
    }
}
