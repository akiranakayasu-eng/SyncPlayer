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
- **一覧のふつうのキー操作**: Footage と Layers で Ctrl+A（全選択）・Esc（選択解除）・Shift+↑↓（範囲）・Home / End・F2 / Enter（名前）・Ctrl+D（複製）・Ctrl+Y（やり直し）が使えます。Footage で Ctrl+C → Layers で Ctrl+V でレイヤーに、エクスプローラーでコピーした映像は Footage で Ctrl+V か窓へのドラッグで入ります。
- **すべての Screen を全画面に**: Screens の「すべての Screen を全画面にする」（Screens メニューにも）で、この Seat の Screen を一度に全画面にし、まとめて戻せます。
- **Mac と同じ操作に**: 全画面の Screen を押すと Screen が前に来ます。目のアイコンを縦になぞると通った行をまとめて隠す・見せる。Screen の複製（別の Seat へも）。Layers の「4 分割などに並べる」ボタンは外しました。
- **音は Audio タブへ**: 音の入切・映像・音量・出力先はプレビューの下の Audio タブに移り、映像の名前が切れずに出ます。キー一覧は日本語の見出しで、長い説明は折り返します。Sync 設定のスイッチは今の状態から始まります。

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
- **The usual list keys:** in Footage and Layers, Ctrl+A (select all), Esc (select none), Shift+↑ ↓ (range), Home / End, F2 / Enter (rename), Ctrl+D (duplicate), Ctrl+Y (redo). Ctrl+C in Footage then Ctrl+V in Layers adds layers; movie files copied in Explorer go into Footage with Ctrl+V or by dropping them on the window.
- **All Screens Full Screen:** one switch under the Screens (and in the Screens menu) makes every Screen of the seat full screen at once, and puts them back.
- **As on the Mac:** a click on a full-screen Screen brings it in front; drag down the eyes to hide or show many layers; Duplicate Screen (also to another seat); the Tile button under Layers is gone.
- **Sound in the Audio tab:** sound on/off, clip, volume and output moved to the Audio tab under the preview, with whole movie names. The key list has Japanese headings and wraps long lines. The Sync Settings switch starts from the current state.

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.4.2-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
