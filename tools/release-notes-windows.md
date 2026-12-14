[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.4.4（署名なし）。Mac 版 v0.5.4 と組んで使います（約束は **protocol 2**、合言葉つき。Mac v0.5.0 以降・Windows 0.4.0 以降とつながります）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。

Windows 0.3.3 以前・Mac v0.4.x 以前とはつながりません。

**0.4.3 からの主な変更**（Mac と同じ操作にそろえました）
- **欄を自由に組み替え**: 境目をドラッグして大きさを変える、タブを別の欄へドラッグして移す、タブの右クリックで欄をたたむ（細い帯を押すと開く）。最初の画面は今までと同じで、この PC の欄の幅とタブの順を引き継ぎます。
- **分割・結合・入れ替え**: 欄の角を中へドラッグすると分割、隣の欄へドラッグすると結合、Ctrl を押しながらだと 2 つの欄が入れ替わります。タブを欄の端に落とすとその側に新しい欄ができます。タブ行の左の ▾ で、欄に出すもの（Layers・Footage・Properties・Slice など）を選べます。Ctrl+Enter でポインタの下の欄が窓いっぱいになり、もう一度で戻ります。
- **ワークスペース 6 つ**: 上の帯のアイコンと 表示 ▸ ワークスペース から、取り込み・編集・Slice・調整・配置・本番を切り替えます（Ctrl+1〜6、前後は Ctrl+PageUp／PageDown）。編集は今までの窓です。隠した欄はワークスペースごとに覚えます。
- **ワークスペースの管理**: いまの配置を新しいワークスペースとして保存・名前を変える・複製・削除・既定に戻す・すべて初期に戻す・ロック。本番は最初からロックされ、誤って動かしません。書き出した JSON は Mac 版でも読めます。
- **Properties のタブ**: Layer / Screen の文字を 90° 回した細い帯（24pt）にして、Properties が広くなりました。
- **音の左右**: Audio で左右の音量を別々に、左右を別の出力機器へ出せます。
- **Preview の道具**（Mac と同じ）: レイヤーのロック（Ctrl+L）、並び順（Ctrl+] / Ctrl+[）、プレビューを押したあと矢印で 1 画素ずつ移動、Alt ドラッグで複製、Alt + 目玉でそのレイヤーだけ表示、Fit / Fill / 中央と左右・上下の反転。
- **ガイドと定規**: 中央の十字・三分割・セーフエリア、Ctrl+R で定規、定規から引き出すガイド線（吸着つき）、単位 % / px。C で切り抜き枠、変形の枠で中心点をドラッグ。
- **Slice の形**: 重なった形の抜け方を Mac と同じ規則にそろえました。

**実機で見たもの**: Windows 11 のノート PC で、6 つのワークスペースの切り替え（キーとメニュー）、本番のロック、角を引いての分割と既定に戻す、Ctrl+Enter を画面で確かめました。そこで見つかった 3 点（配置の Seat Map が空、ロック中に境目を引いても知らせが出ない、知らせの「▸」が □ になる）と、上の帯の状態の文がアイコンに押し出される件を直してあります（直した後は自動の試験で確認）。音の左右・Preview の道具・ガイドと定規・Slice の形は自動の試験で確かめ、この PC で起動して動くことを見ました（一つずつの操作は画面ではまだ見ていません）。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.4.4-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.4.4 (unsigned). Use it with the Mac version v0.5.4 (**protocol 2** with a passphrase; it connects to Mac v0.5.0 or later and Windows 0.4.0 or later). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README.

It does not connect to Windows 0.3.3 or earlier or to Mac v0.4.x or earlier.

**Main changes since 0.4.3** (the same operations as on the Mac)
- **Rearrange the areas:** drag a divider to resize, drag a tab to another area to move it, right-click a tab to collapse its area (press the thin strip to open it). The first screen looks as before, keeping this PC's column widths and tab order.
- **Split, join and swap:** drag an area's corner inward to split it, into the neighbouring area to join, with Ctrl to swap the two areas. Drop a tab on an area's edge to make a new area on that side. The ▾ at the start of a tab row chooses what the area shows (Layers, Footage, Properties, Slice and so on). Ctrl+Enter makes the area under the pointer fill the window, and again brings it back.
- **Six workspaces:** the icons in the top bar and View ▸ Workspace switch between Import, Edit, Slice, Adjust, Seats and Show (Ctrl+1–6; previous / next with Ctrl+PageUp / PageDown). Edit is the window you had. Hidden columns are remembered per workspace.
- **Managing workspaces:** save the current layout as a new workspace, rename, duplicate, delete, reset, reset all, lock. Show starts locked so it is not moved by accident. Exported JSON can be read by the Mac version too.
- **Properties tabs:** the Layer / Screen words are turned 90° in a narrow 24 pt strip, so Properties gets wider.
- **Left / right sound:** Audio sets the left and right volume separately and can send each side to its own output device.
- **Preview tools** (as on the Mac): lock layers (Ctrl+L), layer order (Ctrl+] / Ctrl+[), arrow keys nudge by one pixel after a click in the preview, Alt-drag copies, Alt-click on an eye shows only that layer, Fit / Fill / Centre and flips.
- **Guides and rulers:** centre cross, rule of thirds and safe areas; Ctrl+R rulers with guide lines pulled from them (snapped to); units % / px. C shows a crop frame; the transform frame lets you drag the pivot.
- **Slice shapes:** overlapping shapes now cut out by the same rule as on the Mac.

**Seen on a real PC:** on a Windows 11 laptop we checked switching the six workspaces (keys and menu), the locked Show, splitting by a corner and resetting, and Ctrl+Enter. The three things found there (an empty Seat Map in Seats, no notice when a divider is dragged while locked, "▸" drawn as a box) and the status words pushed out of the top bar by the icons are fixed (the fixes checked by the automated tests). Left / right sound, the Preview tools, guides and rulers and Slice shapes are checked by the automated tests and the build was started on that PC (each operation not yet looked at on screen).

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.4.4-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
