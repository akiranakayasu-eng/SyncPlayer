[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.3.0（署名なし）。Mac 版 v0.4.0 と組んで使います（約束は protocol 1）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。同期でつなぐ機械は、Mac も Windows も同じ時期の版にそろえてください。

**0.2.0 からの主な変更**
- **Slice（素材の一部を別の素材のように使う）**: 各 Layer が自分の Slice を 1 つ持ち、Properties と Slice 編集窓（矩形・多角形・ベジェ、複数の閉じたパス、位置バー、窓だけの再生）で直せます。プレビューの上に Slice の線を出せます。
- **ほかの Seat の画面を編集**: Screens の「Seat ▾」でほかの Seat を選ぶと、その Screen・Layer・Properties を見て直せます（緑の帯と札で編集中の Seat を示し、戻るボタンで自分の Seat に戻る）。
- **マスターに付いていく**: マスターで選んだ Screen と Layer が、この PC でも選ばれます。
- **新規ショー・このショーをクリア**: 上の段と Layers の下のボタン。消す前に控えを自動で残します。
- **Layers と Footage**: 目のアイコンは左の 1 列、# 列は非表示、枠で囲んで複数選択、Ctrl+C → Ctrl+V で選んだ Layer を複製、1 つのファイルは Footage に 1 回だけ、Replace Clip は Slice と位置を保ったまま映像だけ替えます。
- **音**: その Seat の Layer に載っている映像からだけ鳴らします。
- **プレビュー**: 右クリックで Layer を選んでメニュー（Properties の初期化、表示/非表示、複製、前後、削除）。
- 名前の欄が Light/Dark どちらでも読める色になりました。

**セキュリティソフトに止められたとき**（署名がなく評判が無いため、誤検知されることがあります）
1. zip の SHA256 を、このリリースの `.sha256` と照らし合わせる（PowerShell: `Get-FileHash .\SyncPlayer-0.3.0-Windows.zip`）。
2. ノートンの「セキュリティ履歴」から止められたファイルを復元し、展開したフォルダを除外に入れる（「脅威を削除できません」と出てもファイルは消えていません）。
3. 「調査のため送信しました、分析は数時間」と出たときは、分析が終わるか、上の除外を入れるまでブロックが続きます。
4. 誤検知はノートンに報告済みです。署名つきの exe は、証明書を買ったあとの版で出します。

素材を配る機能は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.3.0 (unsigned). Use it with the Mac version v0.4.0 (protocol 1). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README. Keep every synced machine, Mac and Windows, on versions of the same release.

**Main changes since 0.2.0**
- **Slices (use part of a movie as if it were a separate movie):** each layer owns one Slice, edited in Properties and in the Slice editor (rectangle, polygon, Bezier, several closed paths, a position bar, play inside the window only). The Slice paths can be shown on the preview.
- **Edit another seat's screens:** choose another seat in the Screens "Seat ▾" menu to view and edit its screens, layers and properties (a green band and tag show which seat is edited; the back button returns to this PC's seat).
- **Following the master:** the Screen and layer chosen on the master are chosen on this PC too.
- **New Show / Clear This Show:** buttons in the top row and under Layers. A backup copy is kept before anything is cleared.
- **Layers and Footage:** eyes in one column at the left, the # column hidden, box selection, Ctrl+C then Ctrl+V duplicates the picked layers, one Footage entry per file, and Replace Clip swaps only the movie while keeping the Slice and position.
- **Sound:** comes only from a movie on this seat's layers.
- **Preview:** right-click a layer to choose it and open its menu (clear properties, hide/show, duplicate, forward/backward, delete).
- The name fields are readable in both Light and Dark.

**If your antivirus blocks it** (unsigned files have no reputation yet, so false positives happen)
1. Check the zip's SHA256 against this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.3.0-Windows.zip`).
2. Restore the blocked file from Norton's Security History and add the extracted folder to its exclusions ("could not remove the threat" does not mean the file is gone).
3. If it says the file was sent for analysis (a few hours), the block stays until the analysis ends or the exclusion above is added.
4. The false positive has been reported to Norton. A signed exe will come in a version after a certificate is bought.

This version does not distribute footage (the Mac master does).
