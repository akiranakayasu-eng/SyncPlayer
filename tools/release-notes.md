v0.4.0: 素材の「Slice」、Seat の編集、新規ショーとクリア、保存場所の指定が入った版です。同期でつなぐ Mac は全台を同じ版にそろえてください。

**変わったこと**
- **Slice（旧「Cut」）**: 映像の一部を別の映像のように使う機能の名前を Slice にしました（日本語の画面でも Slice）。Slice はレイヤーが 1 つずつ持ちます。四角か、描いた多角形・ベジェで切り抜きます。古いショーは開くときに自動で変換され、見た目は変わりません。
- **Seat の編集**: Seat の追加・複製・名前変更・削除は Seat Map（⇧⌘M）に集めました。マスターのまま、別の Seat の Screen を編集できます（編集中は緑の帯と「戻る」ボタンが出ます）。
- **新規ショー／いまのショーをクリア**（ファイルメニュー、Layers の下のボタン）。**保存場所の指定**（ファイルメニュー）。
- **Layers・Footage**: 空白からドラッグして四角く選べます。Layers のコピーと貼り付けで複製できます。Footage は素材の棚として、同じファイルは 1 つだけになりました。
- **メッシュを Slice の形に合わせる**: Preview でメッシュを右クリックすると、「メッシュを Slice の形に合わせる」と「解除」が出ます。
- **Seat ごとの音**: 音量と出力先を Seat ごとに決められます。
- Windows 版は 0.3.0（Mac と同じ機能に追いつきました。署名はなし）、iOS フォロワー、Pi の箱は別の配布です。

**前の版から上げるときの注意**
- 前の版の `SyncPlayer 0.3.9.app`（それより前なら、その版の名前の .app）はごみ箱へ入れてください。
- 全台を 0.4.0 にしてください。古い版とも通信はできますが、新しい機能は新しい版どうしだけです。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.4.0.app`）。署名と Apple の公証を受けています。

---

**English**

v0.4.0: adds "Slice", Seat editing, New Show / Clear This Show and a choosable data folder. Keep all Macs on the same version.

**What changed**
- **Slice (formerly "Cut"):** the feature that uses part of a video as if it were a separate video is now called Slice (also in the Japanese UI). Each layer owns one Slice, cut out with a rectangle or a drawn polygon / Bezier shape. Older shows are converted when opened and look the same.
- **Seat editing:** adding, duplicating, renaming and deleting Seats lives in the Seat Map (Shift+Cmd+M). You can edit another Seat's Screens while staying the master (a green band and a "Back" button show while you do).
- **New Show / Clear This Show** (File menu and the buttons under Layers), and **choosing where data is stored** (File menu).
- **Layers and Footage:** drag from the empty area to box-select; copy and paste duplicates layers; Footage is the show's shelf of videos with one entry per file.
- **Fit mesh to Slice:** right-click the mesh in Preview for "Fit mesh to Slice" and "Release".
- **Per-Seat audio:** volume and output device for each Seat.
- The Windows player is 0.3.0 (caught up with the Mac, unsigned); the iOS follower and the Pi box are distributed separately.

**Upgrade notes**
- Move the previous `SyncPlayer 0.3.9.app` (or earlier) to the Trash.
- Put all Macs on 0.4.0. Older versions still talk to it, but the new features work only between new versions.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.4.0.app`). Signed and notarized by Apple.
