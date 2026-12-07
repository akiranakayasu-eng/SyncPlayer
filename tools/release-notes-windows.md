[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.4.2（署名なし）。Mac 版 v0.5.3 と組んで使います（約束は **protocol 2**、合言葉つき。Mac v0.5.0 以降・Windows 0.4.0 以降とつながります）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。

Windows 0.3.3 以前・Mac v0.4.x 以前とはつながりません。

**0.4.1 からの主な変更**
- **ダークではメニューバーも暗い**: 見た目がダークのとき、操作の窓のメニューバーと開いたメニューも暗くなります。見た目を切り替えるとその場で変わります。
- **Footage の映像をプレビューに落とすとレイヤーに**: Footage の映像をプレビューの絵へドラッグして離すと、見ている Screen の新しいレイヤーになり、離した位置から始まります。選んだ複数の 1 本をドラッグすると選んだ全部が入ります（Mac と同じ）。
- **Preview で選んだレイヤーを Delete で消せる**: Preview でレイヤーを押して選び、Delete（Backspace）を押すと消せます。既定では確認が出ます（「次から確かめない」と設定の「確認」で切り替え、Ctrl+Z で戻せます）。四隅・メッシュの編集中は消えません。
- **再生ボタンの図をボタンの真ん中に**: 頭へ・戻る・再生／停止・進むの図が、ボタンの中心に来るようにしました。
- **Duration 列を右そろえ**: Layers と Footage の Duration の見出しと値が右端でそろいます（Mac と同じ）。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.4.2-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.4.2 (unsigned). Use it with the Mac version v0.5.3 (**protocol 2** with a passphrase; it connects to Mac v0.5.0 or later and Windows 0.4.0 or later). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README.

It does not connect to Windows 0.3.3 or earlier or to Mac v0.4.x or earlier.

**Main changes since 0.4.1**
- **Dark menu bar:** in the dark look the control window's menu bar and the menus it opens are dark too, and follow a change of look at once.
- **Drop a Footage movie on the preview:** a Footage movie dragged onto the preview's picture becomes a new layer of the shown Screen, starting where it was let go; dragging one of several picked movies brings them all (as on the Mac).
- **Delete a layer chosen in the preview:** press a layer in the preview, then Delete (or Backspace). You are asked first by default ("Don't ask again" and the Confirmations setting turn it off; Ctrl+Z brings it back). Not while its corners or mesh are being edited.
- **Transport icons centred:** the Start, Back, Play / Stop and Forward icons sit in the middle of their buttons.
- **Duration right-aligned:** the Duration heading and values in Layers and Footage end at the same place (as on the Mac).

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.4.2-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
