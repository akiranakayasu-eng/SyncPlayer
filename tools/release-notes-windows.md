[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.4.3（署名なし）。Mac 版 v0.5.4 と組んで使います（約束は **protocol 2**、合言葉つき。Mac v0.5.0 以降・Windows 0.4.0 以降とつながります）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。

Windows 0.3.3 以前・Mac v0.4.x 以前とはつながりません。

**0.4.2 からの主な変更**（Mac と同じ操作にそろえました）
- **Sync は `--sync on` のときだけ**: `--master` / `--follower` だけでは Sync になりません。**新規ショーを作ると No-Sync に戻ります**（保存した合言葉は残ります。確認の文とお知らせにも出ます）。
- **Footage をアイコンで**: Footage の上の 2 つのアイコンで、リストと絵（各映像の最初のコマ）の並びを切り替えます。大きさはスライダー（ダブルクリックで元に戻る）、並びは名前順・長さ順。再生中は新しい絵を読みません。
- **Layers の行に小さな絵**: 各行の名前の前に映像の最初のコマを出します。一覧の下の絵のボタンで出す・隠す、その横のスライダーで大きさを変えます。
- **Screens の行**: 各行に Display ▾ と全画面ボタン。全画面ボタンは色を変えず、矢印の向きで表します（外向き＝全画面でない、内向き＝全画面）。行の左の目で Screen の窓を隠す・出す（見出しの目で全部）。
- **Screens をまとめて**: Ctrl / Shift クリック、行の下の空いた所からの枠囲み、Ctrl+A で複数選び、右クリックで窓を隠す・全画面・Display 移動・複製（別の Seat へも）・Seat へ移す・削除（確認 1 回、Ctrl+Z 1 回で戻る）をまとめて行えます。緑の行でも Display の文字が読めます。
- **複数のレイヤーをまとめて**: Preview で 2 つ以上選ぶと 1 つの枠が出て、中をドラッグで全部移動、角で拡大縮小、角の少し外で回転（Shift で 15° ずつ）。1 回のドラッグが Ctrl+Z 1 回で戻ります。
- **Preview**: 選んだレイヤーに変形枠（角で拡大縮小、辺で伸ばす）。`'` で格子（間隔はプルダウン 2〜50 %）、`;` で吸着の入切。何もない所からの枠で複数のレイヤーを選び、「均等に並べる」。Footage の映像をプレビューに落とすとレイヤーに。Fit の周りに 16pt の余白。
- **音**: 新しいレイヤーの音は最初は切。音は Layer の映像からだけで、Audio タブの各行に使っている Screen が出ます。レイヤーを消すとその音も止まります。
- **空の Footage に練習用の映像**: Footage が空のとき、ボタン 1 つで練習用の映像 4 本を入れられます。
- **Screens の見出しを Audio と同じ帯に**: 左に大きな目（全 Screen の窓の表示・非表示）、右端に全 Screen の全画面ボタン。
- **フォロワーで消えていた所を灰色で表示**: ループの ▾ や Screen の複製・移す・全台やり直しは、フォロワーでは灰色で出ます（マスターで操作）。Properties の Layer / Screen の帯はパネルの下まで続きます。
- **素材のプレビュー**: 再生・シーク・音・フォルダを 1 行に。下の線で高さを変えられます。
- **画面のつくり**: 設定の窓は横長。Properties の Layer / Screen は縦のタブ。2 つの時間を大きく、ループの長さのメニューは Layer にある映像だけ。

**実機で見たもの**: NAKA-MOUSE（Windows 11）で、Footage のアイコン表示と矢印だけの全画面ボタンを画面で確かめました。それ以外は自動の試験（CI）で確かめています。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.4.3-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.4.3 (unsigned). Use it with the Mac version v0.5.4 (**protocol 2** with a passphrase; it connects to Mac v0.5.0 or later and Windows 0.4.0 or later). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README.

It does not connect to Windows 0.3.3 or earlier or to Mac v0.4.x or earlier.

**Main changes since 0.4.2** (the same operations as on the Mac)
- **Sync only with `--sync on`:** `--master` / `--follower` alone no longer turn Sync on. **A new show starts as No-Sync** (the saved passphrase stays; the question and the notice say so).
- **Footage as icons:** two icons above Footage switch between the list and pictures (each movie's first frame). A slider sizes them (double-click resets); sort by name or length. No new pictures are read while playing.
- **Small pictures in Layers:** each row shows its movie's first frame before the name; the picture button under the list shows or hides them, and the slider beside it sizes them.
- **Screens rows:** each row has a Display ▾ and a full-screen button. The button keeps one colour; its arrows tell the state (outward = not full screen, inward = full screen). The eye at a row's left hides or shows that Screen's window (the heading's eye does all).
- **Several Screens at once:** pick with Ctrl / Shift click, a box dragged from the empty part under the rows, or Ctrl+A; the right-click menu then hides, makes full screen, moves to a display, duplicates (also to another seat), moves to a seat or deletes them all (one question, one Ctrl+Z). The Display words stay readable on a green row.
- **Several layers together:** with two or more picked in the preview, one frame goes round them: drag inside to move them all, a corner to scale, just outside a corner to turn (Shift: 15° steps). One drag is one Ctrl+Z.
- **Preview:** the chosen layer has a transform frame (corners scale, edges stretch). `'` shows a grid (spacing pulldown 2–50 %), `;` turns snapping on or off. A box from empty space picks several layers; "Distribute Evenly". Drop a Footage movie on the preview to make a layer. A 16 pt margin around the fitted picture.
- **Sound:** a new layer's sound starts off. Sound comes only from Layers' movies, and each Audio row names the Screens using it. Deleting a layer stops its sound.
- **Sample movies for an empty Footage:** one button puts four practice movies into an empty Footage.
- **Screens heading as a band like Audio:** a large eye on the left (all windows hidden / shown) and the all-screens full-screen button on the right.
- **Master-only items greyed on a follower:** the loop menu ▾, Duplicate / Move Screen and Restart All now show greyed on a follower (they are done on the master). The Layer / Screen tab band runs the full height of Properties.
- **Footage preview:** play, seek, sound and folder in one row; the line under it sets its height.
- **Layout:** the settings window is landscape. Properties' Layer / Screen are vertical tabs. The two times are larger; the loop-length menu lists only movies on Layers.

**Seen on a real PC:** on NAKA-MOUSE (Windows 11) the Footage icon view and the arrow-only full-screen buttons were checked on screen. Everything else is checked by the automated tests (CI).

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.4.3-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
