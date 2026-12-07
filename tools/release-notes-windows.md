[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.4.1（署名なし）。Mac 版 v0.5.1 と組んで使います（約束は 0.4.0 と同じ **protocol 2**、合言葉つき。Mac v0.5.0・Windows 0.4.0 ともつながります）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。

Windows 0.3.3 以前・Mac v0.4.x 以前とはつながりません（0.4.0 と同じ）。

**0.4.0 からの主な変更**
- **Sync と合言葉は開き直さずにすぐ効く**: 「Sync ▸ Sync 設定…」で Sync / No-Sync を変えたり、合言葉を保存したりすると、その場で効きます。再生は止まりません。
- **No-Sync ではマスター・フォロワーがない**: No-Sync のときは上のバーにスイッチの代わりに「No-Sync」と出ます（押すと Sync 設定）。役を切り替えられるのは Sync のときだけです（Mac と同じ）。
- **Windows 本来のメニューバー**: ファイル・編集・表示・Screens・Sync・ヘルプが、ほかの Windows のアプリと同じメニューバーになりました（Alt・F10・矢印キー、ファイル(F) などの印）。
- **フォロワーの色**: フォロワーの選択（行・タブ・スイッチ）は、その Seat の色（標準は橙）、マスターは緑。Seat の色は、マスターの Seat Map で Seat 名の前の丸、または右クリック ▸ Seat の色 で選びます（Mac と同じ 16 色）。
- **Sync の状態は見えている台数で**: Sync 設定の「今の状態」は、ほかの機器が見えていないと「まだ見えていない」、見えていると「ほかの機器 N 台とつながっている」と出します。Sync の間ネットワークに何を出すか（ブロードキャストとマルチキャスト、ポート）も 1 文で書きました。
- **役はプルダウンで**: Sync のとき、上のバーの「マスター ▾ / フォロワー ▾」で役を選びます（マスターは緑、フォロワーは Seat の色、文字は黒）。
- **版がすぐわかる**: 操作の窓の上のバーの右端とタイトルに、版とコミット番号（例: 0.4.1 (9beba6c)）を出します。
- **タブの見た目を Mac に合わせた**: 選んだタブは角丸の色の箱、ほかは文字だけ。下の Screens / Seat Map / Debug は言葉の幅で並びます。

**合言葉の入れ方**
1. 1 台（ふつうはマスターの Mac）で「Sync ▸ Sync 設定…」→「新しい部屋を作る…」。`K7QM-4XNP-R2` のような 10 文字の合言葉が出ます。
2. この Windows では「Sync ▸ Sync 設定…」→「合言葉を入れる…」に、その 10 文字を入れて「保存」。
3. 同じ窓で Sync を選び、「変更する…」→「Sync にする」。すぐに「今の状態」が「Sync（ほかの機器とつながっている）」になります。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.4.1-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.4.1 (unsigned). Use it with the Mac version v0.5.1 (the same **protocol 2** with a passphrase as 0.4.0; it also connects to Mac v0.5.0 and Windows 0.4.0). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README.

As 0.4.0, it does not connect to Windows 0.3.3 or earlier or to Mac v0.4.x or earlier.

**Main changes since 0.4.0**
- **Sync and the passphrase take effect at once:** changing Sync / No-Sync or saving a passphrase in "Sync ▸ Sync Settings…" works immediately, without reopening; playback carries on.
- **No-Sync has no master or follower:** in No-Sync the top bar says "No-Sync" instead of the switch (a click opens Sync Settings). The role changes only in Sync, as on the Mac.
- **A standard Windows menu bar:** File, Edit, View, Screens, Sync and Help are now a normal Windows menu bar (Alt, F10, arrow keys, access keys such as File(F)).
- **Follower colour:** a follower's chosen rows, tabs and switches are its seat's colour (Orange by default); the master is green. Pick a seat's colour on the master in Seat Map (the dot before its name, or right-click ▸ Seat Colour), the same 16 colours as the Mac.
- **Sync state counts the devices seen:** Sync Settings says "no other device seen yet" or "connected to N other devices", with one line on what Sync sends on the network (broadcast and multicast, ports).
- **Role as a pull-down:** in Sync, choose Master or Follower from the top bar's pull-down (green for the master, the seat's colour for a follower, black words).
- **The version at a glance:** the control window's top bar (right end) and title show the version and commit, e.g. 0.4.1 (9beba6c).
- **Tabs look as the Mac's:** the chosen tab is a rounded coloured box, the others plain words; the bottom Screens / Seat Map / Debug tabs are as wide as their words.

**Setting the passphrase**
1. On one machine (usually the master Mac): "Sync ▸ Sync Settings…" → "Create a room…". A 10-character passphrase like `K7QM-4XNP-R2` appears.
2. On this Windows PC: "Sync ▸ Sync Settings…" → "Enter a passphrase…", type those 10 characters and press "Save".
3. In the same window choose Sync, then "Change…" → "Switch to Sync". "Current state" turns to "Sync (connected to other devices)" at once.

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.4.1-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
