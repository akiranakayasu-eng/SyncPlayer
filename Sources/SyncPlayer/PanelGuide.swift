import SwiftUI
import AppKit

/// The steps for learning alone: each line is ticked by the app when it sees it done on this Mac.
struct GuidePanel: View {
    @ObservedObject var model: AppModel
    @AppStorage("learn.reboot") private var rebootChecked = false

    var body: some View {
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
}
