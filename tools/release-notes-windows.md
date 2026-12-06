[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.4.0（署名なし）。Mac 版 v0.5.0 と組んで使います（約束は **protocol 2**、合言葉つき）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。

**大事: 旧版とは同期できません。** 0.4.0 は合言葉で守られた新しい約束（protocol 2）で話すので、Windows 0.3.3 以前・Mac v0.4.x 以前とはつながりません。同期でつなぐ機械は、Mac を v0.5.0、Windows を 0.4.0 にそろえてください。iPhone・iPad（SyncFollower）と SyncBox（Pi の箱）は、protocol 2 の版が出るまで更新待ちです（今の版のままでは新しい Mac・Windows とは同期しません）。

**0.3.3 からの主な変更**
- **合言葉（同じ部屋の機器だけがつながる）**: Sync には合言葉が要ります。合言葉が違う機器とは、同じネットワークでもつながらず、何も聞こえません。ビーコン・時計・機器の一覧は署名つき、ショー・素材・Seat 一覧の受け渡しは暗号化されます。合言葉はこの PC に Windows の保護（DPAPI）をかけて保存します。Sync を選んでいても合言葉がないときは No-Sync で動き、起動時に知らせます。
- **Mac と同じメニューバー**: 操作の窓のタイトルバーの下に、ファイル・編集・表示・Screens・Sync・ヘルプのメニューが付きました。最近のショーを開く、すべての Screen を 1 つのディスプレイに集める、元に戻す・やり直し、キー操作の一覧なども、ここから選べます。
- **Sync 設定の窓**: 「Sync ▸ Sync 設定…」（Setup のボタンからも同じ窓）。Sync / No-Sync はスライドするスイッチで、確認してから変わります。合言葉の欄もここにあります。
- **ファイル ▸ 保存場所**: このアプリが自分で書くファイル（自動の控え、受け取ったショーと素材、練習用のファイル、新しいショー）の置き場所を表示し、変えられます。「フォルダを選ぶ…」は今のファイルを新しいフォルダに写します（元の場所のファイルは消さず、新しい場所にある同じ名前のファイルは上書きしません）。標準の場所は `%APPDATA%\SyncPlayer` です。

**合言葉の入れ方**
1. 1 台（ふつうはマスターの Mac）で「Sync ▸ Sync 設定…」→「新しい部屋を作る…」。`K7QM-4XNP-R2` のような 10 文字の合言葉が出ます。
2. この Windows では「Sync ▸ Sync 設定…」→「合言葉を入れる…」に、その 10 文字を入れて「保存」（大文字小文字とハイフンは気にしません）。
3. 同じ窓で Sync を選び、「変更する…」→「Sync にする」。
4. SyncPlayer を開き直します。窓の「今の状態」が「Sync（ほかの機器とつながっている）」になれば完了です。合言葉は「合言葉を見る…」でいつでも見られます。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.4.0-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.4.0 (unsigned). Use it with the Mac version v0.5.0 (**protocol 2**, with a passphrase). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README.

**Important: it does not sync with older versions.** 0.4.0 speaks the new passphrase-protected protocol 2, so it does not connect to Windows 0.3.3 or earlier or to Mac v0.4.x or earlier. Put every synced machine on Mac v0.5.0 and Windows 0.4.0. iPhone / iPad (SyncFollower) and the SyncBox (Pi) wait for their protocol 2 versions; until then they do not sync with the new Mac and Windows.

**Main changes since 0.3.3**
- **Passphrase (only machines of the same room connect):** Sync needs a passphrase. Machines with another passphrase do not connect and hear nothing, even on the same network. Beacons, the clock and the device list are signed; shows, footage and the seat list travel encrypted. The passphrase is kept on this PC protected by Windows (DPAPI). With Sync chosen but no passphrase the PC runs No-Sync and says so at start.
- **The Mac's menu bar:** the control window has a menu bar under its title bar with File, Edit, View, Screens, Sync and Help, including Open Recent Show, Gather All Screens on Display, Undo / Redo and the keyboard shortcut list.
- **Sync Settings window:** "Sync ▸ Sync Settings…" (the Setup button opens the same window). Sync / No-Sync is a sliding switch and changes only after a confirmation. The passphrase is set here too.
- **File ▸ Storage Location:** shows and changes where the app keeps its own files (automatic backups, received shows and footage, practice files, new shows). "Choose Folder…" copies the current files to the new folder (nothing deleted, nothing of the same name overwritten). The standard place is `%APPDATA%\SyncPlayer`.

**Setting the passphrase**
1. On one machine (usually the master Mac): "Sync ▸ Sync Settings…" → "Create a room…". A 10-character passphrase like `K7QM-4XNP-R2` appears.
2. On this Windows PC: "Sync ▸ Sync Settings…" → "Enter a passphrase…", type those 10 characters and press "Save" (case and hyphens do not matter).
3. In the same window choose Sync, then "Change…" → "Switch to Sync".
4. Reopen SyncPlayer. When "Current state" says "Sync (connected to other devices)", it is done. "Show passphrase…" shows it again at any time.

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.4.0-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
