# 版の履歴

新しい版が上。各版の .app は [Releases](https://github.com/akiranakayasu-eng/SyncPlayer/releases) から落とせる（v0.1 は配っていない）。同期でつなぐ Mac は全台を同じ版にする。

## English summary of recent versions

Release history, newest first. Each version's app can be downloaded from [Releases](https://github.com/akiranakayasu-eng/SyncPlayer/releases). All Macs that sync must run the same version. The detailed Japanese entries below are the source of truth; older versions (v0.3.7 and earlier) are available in Japanese only so far.

### Next

- **Movable pivot (Mac, #392):** the small cross at the middle of a layer's transform frame can be dragged: scale and rotation then turn about that point (the picture does not jump when you move it). Double-click the cross to put it back in the middle. 変形枠の中心の十字をドラッグすると、拡大縮小・回転の中心を動かせます（動かしても絵は動きません）。十字をダブルクリックで中央に戻ります。
- **Units for rulers, guides and grid (Mac, #393):** the grid pulldown has a small % / px / mm switch (mm only when the display reports its real size; px is the Screen's output pixels). The ruler numbers, the value typed for a guide (double-click) and the grid spacing are shown in that unit; everything stored stays a fraction of the Screen, so the show file, the saved guides and the grid setting are unchanged. / 定規・ガイドの数値入力・格子の間隔の単位を % / px / mm で切り替え（mm は実寸が取れる画面のときだけ）。保存する値は今まで通り Screen に対する割合。
- **Rulers and guide lines on the Preview (Mac, #382):** ⌘R (or the ruler icon in the Preview bar) shows rulers along the top and left of the Preview (0–100 % of the Screen's width / height). Drag from the left ruler for a vertical guide and from the top ruler for a horizontal one; drag a guide to move it, back onto its ruler to remove it, double-click to type its value in %. Guides snap with the `;` switch (⌃ reverses) and are kept per Mac and per Screen, not in the show file; never drawn on a Screen. / Preview に定規（⌘R）とガイド線: 左の定規から縦、上の定規から横のガイドをドラッグで出す。動かす・定規へ戻すと消す・ダブルクリックで % を数値入力。吸着（;）の対象、Mac と Screen ごとに保存（ショーには入れない）、Screen には出さない。
- **Lock layers (Mac, #389):** a lock column next to the eye and sound in Layers; ⌘L locks the picked layers (all locked already: unlocks), ⌥⌘L unlocks every layer of the Screen. A locked layer is not picked, moved (also in a group), box-selected or deleted in the Preview; the Layers list still picks it and Properties show it. The lock is saved in the show as an optional `locked` (written only when locked; older files and versions ignore it). Illustrator's ⌘2 is a workspace here (⌘1–⌘6), so the key is ⌘L. / レイヤーのロック: Layers に鍵の列、⌘L でロック（すべてロック中なら外す）、⌥⌘L で全部外す。ロック中は Preview で選べず・動かせず・消えない（一覧からは選べる）。ショーには任意項目 locked（ロック時だけ書く）。⌘2 はワークスペースなので ⌘L にした。
- **⌥-drag duplicates a layer in the Preview (Mac, #390):** drag a layer with ⌥ held and a copy (the same copy as ⌘D, in front, with its own Slice) is left where the layer was while the copy moves; the cursor shows the copy mark. Rotating, scaling about the middle and the group frame are unchanged; one drag is one ⌘Z. / Preview でレイヤーを ⌥ を押しながらドラッグすると、元の場所に複製を残して複製を動かす（⌘D と同じ複製）。
- **Fit / Fill / Centre and Flip (Mac, #386 #387):** in Layer ▸ Transform, icon buttons Fit (largest size inside the Screen), Fill (size that covers the Screen, nothing cut) and Centre (middle on the Screen's middle), each also centring where it sizes; and left-right / top-bottom flip (also in the layer's right-click menu; the corners are swapped, pressing again restores them; the mesh is not mirrored). Corners and rotation are kept; ⌘Z undoes. No new saved field. / Layer の Transform に Fit・Fill・Centre と左右・上下反転のアイコンを追加（右クリックにも反転）。四隅と回転は保つ。保存形式は変えない。
- **Composition guides on the Preview (Mac, #383):** one icon in the Preview bar opens switches for a centre cross, rule-of-thirds lines and the two safe-area frames (action 93 %, title 90 %), each on or off, kept per Mac. While the thirds are shown, snapping (`;`) goes to them too. Preview only, never on a Screen; the grid is unchanged. / Preview の上の段のアイコンから、中央の十字・三分割・セーフエリア（アクション 93 %・タイトル 90 %）を個別に入切（Mac ごとに覚える）。三分割を出している間は吸着（;）の対象にもなる。Screen には出ない。
- **Arrow-key nudge in the Preview (Mac, #384):** after a click in the Preview, ← → ↑ ↓ move the picked layers (or the selected one) by 1 Screen pixel, ⇧ for 10; keys in quick succession are one ⌘Z step. A click anywhere else gives ← → back to the playhead. / Preview を押したあと、矢印キーで選んだレイヤーを Screen の 1 画素動かす（⇧ で 10 画素、続けて押すと ⌘Z 1 回で戻る）。ほかを押すと ← → は再生位置に戻る。
- **Solo with ⌥-click on the eye (Mac, #394):** ⌥-click on a layer's eye in Layers hides all the others; ⌥-click on it again brings back what was shown before. It changes the layers' own visibility, so the Screens follow (while playing, a window asks first). Plain clicks and the drag-over-rows are unchanged. / Layers の目を ⌥ クリックでそのレイヤーだけ表示、もう一度で元の表示に戻す（Screen にも効く。再生中は確かめの窓）。
- **Layer order keys (Mac, #385):** ⌘] / ⌘[ move the picked layers one step forward / backward, ⇧⌘] / ⇧⌘[ to the very front / back (Illustrator); right-click gets Bring to Front / Send to Back. Several picked layers keep their order; one already at the edge stays; sending to front / back takes layers out of folders. ⌘Z undoes. / レイヤーの前後順のキー: ⌘]・⌘[ で 1 つ手前／奥へ、⇧⌘]・⇧⌘[ で最前面／最背面へ（選んだ全部、順番は保つ）。右クリックに「最前面へ」「最背面へ」。
- **Missing movies are matched by name before the picker (Mac, #480):** when a saved show's movies are all gone, the app first looks for the same file names in the show file's folder, the folder each movie was in, the practice folder and the bundled sample movies (copied into the practice folder), and says "Replaced with the bundled sample movies or same-name files (N)". Only what still isn't found is asked for in the old window. / 映像が見つからないとき、選択窓の前に同じ名前の映像（ショーのファイルのフォルダ、元のフォルダ、練習用フォルダ、同封のサンプル）を自動で当てはめる。当てはまらない分だけ今までの窓で聞く。
- **Pi box status page (box):** the version (e.g. v0.2.0) is always shown under the name at the top. / Pi の箱の状態ページ: 名前の下に版（例 v0.2.0）を常時出す。
- **Builds with Xcode 26.4 (Mac, development):** the audio tap code compiles with both the newer SDK and the older one. / Xcode 26.4 でもビルドできるようにした（音の処理の型が新しい SDK で変わったため）。
- **Footage Info shows the color format (Mac):** the Codec row now adds chroma subsampling and bit depth for H.264 / HEVC (e.g. H.264 · 4:2:0 8-bit), so a movie older Macs cannot decode (4:4:4, 10-bit) is visible before it fails (Akira 2026-12-09).
- **Pi box follower (box):** another (older) master is taken only after the followed one was silent for more than 5 s, as on Mac and Windows (before: 1 s). / Pi の箱のフォロワー: 追従中のマスターが 5 秒を超えて黙ったときだけ別のマスターに替える（Mac・Windows と同じ。以前は 1 秒）。
- **Pi box: right-channel volume (`volumeR`, `--volume-r`):** the box's mpv can play the right channel at its own volume (config `volumeR` or `--volume-r`; absent = same as the left), as Mac Audio's L / R volumes (#483). Separate L / R outputs are not done on the box. Not heard on a real box. 箱の mpv が右チャンネルだけ別の音量で鳴らせる（実機では未確認、左右別の出力先は未対応）。
- **Windows: separate L / R volume and outputs (as Mac #483 #484):** in Audio, the link beside a movie's volume splits it into L and R sliders, and the speakers beside its output send L and R to two outputs (one stream per output, the left on one, the right on the other). Saved as the Mac's `volumeR` / `deviceR`. Two real output devices not yet checked. / Windows: Audio の左右別の音量と出力先（Mac #483 #484 と同じ。2 台の機器での実機確認はまだ）。
- **Audio: L and R to different outputs (Mac):** a speaker button beside a sound's output menu opens it into two menus, L and R (press again to join them on the L device). When the two resolve to different devices, the movie gets a second, audio-only player (its picture tracks are off) on the same schedule: the first plays the left channel on the L device, the second the right channel on the R device. Same device on both = one player as before. Saved as `deviceR` ("system-default" = the system's output). An older version plays both channels on `device` (Akira 2026-12-09). Not heard on real devices yet.
- **Audio: L and R volumes apart (Mac):** in the Audio tab a link button beside a sound's volume opens it into two sliders, L and R (press again to join them at the L value). A tap on the movie's audio scales the quieter channel; nothing changes while the two are equal. Saved as `volumeR` in the Seat's sounds (an older version plays both channels with `volume`). The L / R output devices are next (Akira 2026-12-09).
- **Windows tests keep away from this PC's settings:** under `cargo test` the app folder (%APPDATA%\SyncPlayer: settings, passphrase, backups, received shows) is a fresh temp folder, so building and testing on a PC never changes the installed app's settings; a test keeps APPDATA read in one place (as Mac #481). / Windows の試験はこの PC の設定に触れない（一時フォルダを使う。Mac #481 と同じ）。
- **Tests no longer touch this Mac's own data (development):** while XCTest runs (or when `SYNCPLAYER_DATA_DIR` names a folder) the app's files — the show, backups, the reopen marker, practice movies — live in a throwaway folder, and the reopen LaunchAgent is left alone; CI puts a sentinel show in the real folder and fails if `swift test` changes it. (On 2026-12-09 a test run replaced the Pro's real show.) / 試験が Mac 本来のデータに触れないように（開発）: XCTest 中（または環境変数 SYNCPLAYER_DATA_DIR を指定したとき）は、ショー・バックアップ・再起動の印・練習映像を使い捨てのフォルダに置き、再起動の LaunchAgent には触れない。CI は本来のフォルダに見張り用のショーを置き、swift test が変えたら失敗にする。
- **Switching workspaces holds playback less, and the Debug buttons stay in one row (Mac):** panels that both layouts have are now moved instead of built again (the main thread, which also draws the Screens, was held about 90–210 ms per switch in a measurement on the Pro; now about 80–160 ms, so a few frames can still be skipped at the moment of switching). In a narrow area the three Debug buttons no longer stack. / 切り替えで再生が詰まる時間を短くし、Debug のボタンを 1 段に: 両方の配置にあるパネルは作り直さず移すだけにした（映像も描くメインスレッドが、Pro の計測で 1 回あたり約 90〜210 ms 止まっていたのが約 80〜160 ms に。切り替えの瞬間の数コマ落ちは残る）。狭い欄で Debug の 3 つのボタンが 3 段に折り返さない。
- **Windows workspaces, fixes from the first real check (NAKA-MOUSE 2026-12-09):** the big Seat Map of the Seats workspace was empty (its data was made only for the old bottom tab); a divider drag in the locked Show workspace now says it is locked; "▸" in notices no longer shows as a box (Segoe UI Symbol added as a fallback font). / Windows のワークスペース、実機確認での直し: 配置の大きい Seat Map が空だった件、本番（ロック中）で境目を引くと知らせを出す、知らせの「▸」が □ になる件。
- **Windows: the status words win over the workspace icons:** where the six icons and the status words ("Waiting for the master…") do not both fit, the icons fold into one menu so the words stay whole (NAKA-MOUSE 2026-12-09, 0.4.4 showed only the dot). / Windows: 上の帯でアイコンと状態の文が並ばない幅では、アイコンを 1 つのメニューにまとめ、状態の文を全部出す。
- **Pi box clock sync (box):** samples with the same round trip are now taken in arrival order, as on Mac and Windows (before: the smaller offset first). / Pi の箱の時計合わせ: rtt が同じ標本は届いた順に採る（Mac・Windows と同じ。以前は offset が小さい方が先）。
- **Workspaces (Mac):** six ready layouts (Import, Edit, Slice, Adjust, Seats, Show) as icons in the top bar and in View ▸ Workspace; ⌘1–⌘6, ⌥⌘← / ⌥⌘→. Save, rename, duplicate, delete, reset, lock, export and import. Show is locked against accidental moves. Edit is the window you had. Hidden columns (⌘0, ⌥⌘0, ⇧⌘Y) are remembered per workspace. / ワークスペース: 取り込み・編集・Slice・調整・配置・本番の 6 つを上の帯のアイコンと View ▸ ワークスペースから切り替え（⌘1〜⌘6、⌥⌘←／→）。保存・名前変更・複製・削除・既定に戻す・ロック・書き出し／読み込み。本番は誤って動かさないようロック。編集はいままでの窓。隠した欄はワークスペースごとに覚える。
- **Split, join and swap areas (Mac):** drag an area's corner inward to split it, into the other half to join, ⌘-drag to swap; drop a tab on an edge to split; the icon at the top left of an area chooses its panel (Slice can be a panel of its own); ⌘↩ makes the area under the pointer fill the window. / 欄の分割・結合・入れ替え: 欄の角を中へドラッグで分割、隣へドラッグで結合、⌘ + ドラッグで入れ替え。タブを欄の端に落とすと分割。欄の左上のアイコンで出すパネルを選ぶ（Slice も単独のパネルに）。⌘↩ でポインタの下の欄を最大化。
- **Panels can be rearranged (Mac):** drag a tab to another area, drag any divider, right-click a tab to collapse an area, View ▸ Reset Layout to go back. The first screen looks as before, with this Mac's column widths and tab order; side columns now widen and narrow with the window, and no longer have a maximum width. / パネルを動かせるように: タブを別の欄へドラッグして移動、境目をドラッグ、タブの右クリックで欄をたたむ、View ▸ 配置を初期に戻す。最初の画面は今までと同じで、この Mac の欄の幅とタブの順を引き継ぐ。左右の欄は窓の大きさに合わせて広がり縮むようになり、幅の上限はなくなった。
- **Layout geometry (not visible yet):** the calculation of where each area and divider of a movable layout is drawn, shared by Mac and Windows. / 動かせる配置の、各 Area と境目の位置を出す計算を追加（Mac・Windows 共通。画面の見た目はまだ変わらない、#458）。
- **Properties tabs are turned 90° (Mac):** the Layer / Screen words are rotated (read bottom-up, like Blender's sidebar tabs) in a narrow 24 pt strip, so the panel gets about 40 pt more width (Akira 2026-12-08).
- **Thumbnail size tops at 40 pt; picks stay after a group drag (Mac):** at 64 pt the Layers thumbnail left no room for the name and Duration in the narrow left column, so the limit is now 16–40 pt. After moving / scaling / turning several picked Layers in the Preview, they stay picked (Akira 2026-12-08, Pro 03082fe).
- **Screens header like the Audio header (Mac):** the all-screens controls sit in one band: a large eye on the left (hide / show every window), a bold "Screens" title with a caption, and the all-screens full-screen button on the right, above the row buttons. / Screens の見出しを Audio の見出しと同じ形に: 左に大きな目（全窓の表示／非表示）、太い題とキャプション、右に全 Screen の全画面ボタン（Akira 2026-12-08）。
- **Loop-follow arrow stays visible on a follower (Mac):** the arrow beside the time fields was drawn only on the master, so on a follower it looked as if it had vanished. It is now always there, greyed on a follower, with a tip that says to choose on the master (Akira 2026-12-08, Pro check 8).
- **Properties tab strip is tall (Mac):** the Layer / Screen strip at the left of Properties now runs the full height of the panel (the text stays horizontal), like the tab strip of Blender's sidebar (Akira 2026-12-08).
- **Sample movies button in an empty Footage (Mac):** while Footage has no movie, a box above the list explains and offers "Load Sample Movies": the movies the app carries (runway01–10) are added to Footage only, not to Layers, and can be removed later. Hidden when the app carries none (Akira 2026-12-07).
- **Footage icon view: drag from any empty space (Mac):** the whole area behind the thumbnails counts as empty, including the space right of the last thumbnail of a row and below the last row, so a drag from there draws the picking box and a click clears the selection (Akira 2026-12-08).
- **Layers thumbnail size (Mac):** a small slider beside the picture icon under the Layers list sets the thumbnail height from 16 to 64 pt (default 24; double-click resets). Rows grow with it (never below 28 pt). Kept per Mac (Akira 2026-12-08).
- **Left column has no scroll bar (Mac):** picking a Layer made the left column's scroll bar appear, which narrowed every row so the selection band shrank and names were cut ("r…4"). The bar is hidden; the wheel and trackpad still scroll (Akira 2026-12-07, Pro d5d0622 check 4).
- **⌘A in the Preview (Mac):** after a click in the Preview (or anywhere in the window outside a text field and the lists), ⌘A picks every Layer of the shown Screen; the group frame then appears (Akira 2026-12-07).
- **Group transform of several picked Layers (Mac):** with two or more Layers picked, the Preview draws one solid frame around them with four square handles. Drag inside to move them all, a corner to scale all about the frame's centre, just outside a corner to turn all (⇧ = 15° steps). Each Layer's position / scale / rotation changes, so a mesh follows. One undo step per drag (Akira 2026-12-07).
- **Fixed: the app closed when a value was picked in the Preview grid's % pulldown (Mac):** the setting held itself inside 1–50 % by assigning to itself in `didSet`, which never ends for a published property. It now assigns only when the value is out of range (Akira 2026-12-07, Pro d5d0622).
- **New Show starts as No-Sync (Mac):** making a new show turns Sync off; the saved passphrase stays. 新規ショーを作ると No-Sync に戻る（保存した合言葉は残る）。
- **Layers rows show a small thumbnail (Mac):** the first frame of the Layer's movie (24 pt tall) sits before the name; rows are 32 pt tall with it. The picture icon under the list (next to the front / back arrows) hides it and packs the rows back to 28 pt. Kept per Mac; nothing new is read while the show plays (Akira 2026-12-07).
- **Layer / Screen are vertical tabs (Mac):** inside Properties the two are stacked in a column at the left of their content, instead of a row on top (Akira 2026-12-07).
- **Footage icon view (Mac):** two icons above the Footage list switch between the list and thumbnails (first frame of each movie, in a grid). A slider sets the thumbnail size (56–200 pt, double-click resets) and a menu sorts by name or length. Selecting (click, ⌘ / ⇧ click, a box from the empty part), dragging to Layers or the Preview, the right-click menu and Delete work as in the list. Nothing new is read while the show plays. Kept per Mac. ← → between thumbnails are not done yet (Akira 2026-12-07).
- **Footage says why a movie can't play (Mac):** when this Mac cannot decode a video (e.g. H.264 4:4:4 / 10-bit on an older Intel Mac), the Footage row reads "format not playable on this Mac", Info shows the reason, and the warning help explains converting to 4:2:0 H.264 (Akira 2026-12-09).
- **Sample movies runway06–10 re-encoded to 4:2:0 (all platforms):** they were H.264 4:4:4 (yuv444p), which the hardware decoder of older Intel Macs (e.g. MacBook Pro 2017) cannot play, so half of the sample show showed nothing there. Now H.264 Main yuv420p like runway01–05; picture and sound are unchanged in length and content (Akira 2026-12-09).
- **Loop menu lists Layer movies only (Mac):** the arrow beside the time fields ("Longest Clip" and the movies the loop can follow) now offers only the movies that sit on a Layer of the Seat, not all of Footage (Akira 2026-12-07).
- **Full screen button leaves the Preview bar (Mac):** full screen is a setting of each Screen, so it stays in the Screens rows only (Akira 2026-12-07: it sat next to the Slice scissors and did not work well there). The F key still switches the selected Screen.
- **Preview bar (Mac):** the grid spacing is now a pulldown (2 / 5 / 10 / 12.5 / 20 / 25 / 50 %) in the same size and look as the zoom beside it; the zoom's label no longer disappears in green while its list is open.
- **Preview margin (Mac):** a 16 pt strip of grey is kept around the fitted picture, so a box-select (or a click that clears the selection) can start just outside the Screen's edge. Presses from other panels cannot reach the preview, so the room is made inside it.
- **Audio tab header (Mac):** the "Audio" line is a band with a larger icon, a larger bold title and the words "Master (all Screens of this Seat)", so it reads as the whole Seat's sound and the rows below as single movies.
- **Transport time (Mac):** the "Current / Loop" caption is gone and the two times are larger ("now / length"); the loop clip's name is in the tip of the arrow beside them.
- **Audio tab shows the Screens (Mac):** each movie's row says which Screens use it ("Screen 1・2"). The Audio tab lists every movie of the Seat, while Layers shows one Screen, so a movie on another Screen looked as if it had been left behind (Akira 2026-12-07).
- **Deleting a Layer stops its sound (Mac):** after the change that makes sounds follow the Layers, deleting the last Layer of a movie in the Preview removed its sound row but left the movie playing (and sounding) in the transport. The follow-up change is now compared with the show before the delete, so the movie leaves the transport at once.
- **Layers:** a speaker button next to the eye turns that Layer's sound on / off. It is the same state as the movie's row in the Audio panel (muting in one shows in the other; switching a Layer on also switches the seat's sound on). Layers of the same movie share one sound. Sound follows the Layers: adding a Layer adds its movie's sound (OFF at first, so not every Layer sounds at once; press the speaker once to turn it on); removing the last Layer of a movie removes it.
- **Transport:** the small caption "Current / Loop" over the time fields is centred on them (it sat to the left).
- **Several layers in the Preview:** drag a rectangle from empty space to pick every layer it touches (⇧ / ⌘ adds), ⇧ / ⌘ click toggles one. Picked layers show dashed boxes. Right-click one of them: **Distribute Evenly on Screen (keep aspect)**: horizontally, vertically or in a grid (columns × rows). Each layer is fitted in its cell at its own aspect ratio and centred (a short last row is centred); one undo step. The Layers list's right-click menu has the same.
- **Properties:** the gap between closed section headers (Crop, Mask, Corner Pin & Mesh…) is 9 pt instead of about 21 pt.

- **Settings window is landscape (Mac):** a sidebar (Appearance / Playing / Confirmations / Control / Sync) and the pane on the right, 700 × 440, never taller than the screen; long warnings moved to tooltips. 設定の窓を横型（左にサイドバー、右に中身）にした。Sync もこの窓から開ける。
- **`--master` / `--follower` no longer turn Sync on by themselves (Mac and Windows):** the default is No-Sync, so a launch that needs Sync now says `--sync on` too. `--master` / `--follower` だけでは Sync にならない。Sync にしたい起動は `--sync on` を付ける。
- **Practice show uses Runway movies:** "Start with Practice Clips" / "Open the Practice Show" now opens four Runway movies (4 s, 854×480) bundled in the app, in a 2×2 grid with the round mask on the 4th layer. Nothing is generated any more. To compare sync across Macs, use the numbered test movies in the sample zip.

### Unreleased

- **Layout data for movable areas (no screen change):** the arrangement of the control window as a tree with split / join / swap / move-tab operations, the same on Mac and in the Windows library (docs/design/layout-schema.md). 動かせる UI エリアの配置データを足した（画面は変わらない）。
- **Preview transform frame, Illustrator style:** the selected layer shows a thin frame (in the selection colour) with white square handles at the corners and edge middles and a centre mark. Dragging a corner scales with the opposite corner held and the proportions kept (⌥: about the centre); ⌘ (Windows: Ctrl) pins that corner alone. Edge handles stretch one side (⇧ keeps the proportions, ⌘ moves the edge's two corners).
- **Preview grid and snapping:** `'` shows a preview-only grid (spacing in % of the Screen's width, click to type). `;` turns snapping on/off: dragging a layer, a corner/mesh point or a corner scale snaps to the grid and to other layers' and the Screen's edges and middles, with magenta smart guides. Hold ⌃ while dragging for the opposite.

### Unreleased (footage preview)

- **Footage preview:** the Size slider is gone; drag the line under the picture to change its height. Playback now has our own play / pause button, a seek slider and "now / length" (instead of the AVKit inline bar), with the sound and folder icons on the same row.
- **Audio moves into a tab (Mac):** the Audio button is gone from the top bar; the tabs are now Screens / Seat Map / Audio / Debug, and the Audio tab shows every sound (on/off, movie, volume, output) at the tab's full width. Sound only comes from movies on the seat's Layers: the tab lists exactly those movies with an on/off switch each (no "Add a sound", no movie picker). The speaker switch (A key) is at its top. 音声を上のバーから外し、Screens / Seat Map / Audio / Debug の Audio タブへ（広く表示）。
- **Top bar no longer cuts words to "…" (Mac):** the version is never shortened, and the status badge becomes a dot (words in the tooltip) when there is no room. 上のバーで文字が「…」に切れないように（版は常に全部、状態の札は幅がないとき丸だけ）。
- **Switch the Seat shown in Screens from the Seat Map (Mac):** every Seat card / row has a pencil button (and a context-menu item) that shows that Seat's Screens and Layers; the one shown is filled. The Screens title now only shows the Seat name, with a button that opens the Seat Map; seats are switched only in the Seat Map. Seat Map の各 Seat のえんぴつボタンで、その Seat の Screens を出す。
- **Seat and No-Sync / role look like buttons (Mac):** filled, bordered, brighter on hover, pressed-in on click; No-Sync is grey with a sync icon, Sync shows the role pulldown. Seat と No-Sync・役をボタンらしい見た目に。
- **Full Screen moves into each Screen row (Mac):** the "Full Screen (F)" checkbox under the Display pulldown is gone; every row of the Screens list has its own full-screen button, and the F key still toggles the selected Screen. The all-Screens switch is now an icon beside the "Screens" title (half-filled while only some are full screen). The selected Screen's settings now sit under titled rows (Name, Display, Fullscreen). 選んだ Screen の設定を Name / Display / Fullscreen の見出し付きの行にまとめた。 「全画面にする（F）」を Display の下から外し、Screens の各行のボタンにした（F キーは今までどおり）。
- **Switching Screens selects no Layer (Mac):** picking a Screen in the Screens list or menu no longer picks its front Layer; coming back to a Screen keeps it deselected. Screen を切り替えても Layer を選ばない（戻っても選ばない）。
- **Screens: the full-screen button and device tags stay visible on the selected row (Mac):** they now use the row's text colour instead of vanishing on the same green. Screens の選択中の行でも全画面ボタンと機器の札が見える。
- **Clearer full-screen button (Mac):** outward arrows in an outlined box = not full screen; inward arrows in a filled box = full screen now; the Screens title's all-screens one is half-filled when only some are. Tooltips say what pressing does. 全画面ボタンを矢印の形と塗りで分かりやすく（外向き＝まだ／内向き＝全画面中）。
- **Display is chosen in each Screen row (Mac):** the "Display N ▾" in a row is a pulldown; the Name / Display / Fullscreen box under the list is gone (rename by double-click in the row). 各 Screen の行の「Display N ▾」で出す Display を選ぶ。リスト下の Name / Display / Fullscreen の欄は廃止。
- **Screens title is only "Screens" and the all-screens full-screen button (Mac):** the Seat name, the Seat Map button and the device names are gone from it; Seat things are done in the Seat Map (the orange band still has "Back to Seat" while another seat is edited). Screens 見出しは「Screens」と全 Screen 用の全画面ボタンだけ。Seat 名・Seat Map ボタン・機器名は外した。
- **Drag a Screen between Seats in the Seat Map (Mac):** drag a Screen tab (S1, S2…) onto another Seat's card to move it there (hold Option to copy); the target card is highlighted while you drag. A follower asks the master. Seat Map で Screen の札（S1 など）をほかの Seat のカードへドラッグして移す（Option で複製）。
- **Show / hide a Screen's window (Mac):** an eye at the left of each Screens row hides that Screen's window (it stays see-through and playing, in sync; the Screen and its Layers are kept); the eye by the "Screens" title does all. Saved with the show. Screen の窓を隠す／出す目のアイコン（各行と見出しの全 Screen 用）。再生と同期は続き、ショーに保存される。
- **Pick several Screens (Mac):** ⌘-click adds / removes a Screen, ⇧-click picks a range in the Screens list; right-clicking a picked Screen shows what works on all of them: show / hide windows, full screen, duplicate, move / copy to a Seat, send to a Display, delete. Screens を ⌘／⇧ クリックで複数選び、右クリックで窓の表示・非表示、全画面、複製、Seat への移動・複製、Display への移動、削除をまとめて行える。
- **Screens rows: readable Display, one-colour full-screen button (Mac):** "Display N" is readable on the selected green row; the full-screen button no longer changes colour (orange looked like a follower) — large outward arrows = not full screen, small inward arrows = full screen. 選択行で Display の文字が読める。全画面ボタンは色を変えず、大きい外向き矢印＝まだ、小さい内向き矢印＝全画面中。
- **Pick Screens by dragging a box or with ⌘A (Mac):** drag from the empty part under the Screens rows to pick the rows the box touches (⇧ / ⌘ keep the picked ones); ⌘A in the Screens list picks every Screen. Screens は下の空きから箱をドラッグして選べる。⌘A で全選択。

### v0.5.3 (2026-12-07)

- **Click a Screen behind the control window:** when the control window is raised above a full-screen Screen and you click that Screen, the Screen comes to the front and the control window goes behind it (S or the Dock brings the control window back).
- **All Screens full screen:** one switch under the Screens list ("All Screens Full Screen"; also in the Screens menu) makes every Screen of the seat full screen at once, and puts them all back. Screens on one display keep only the last.
- **Passphrase unreadable no longer drops to No-Sync silently (Mac, #367):** when the Keychain will not give the passphrase back, Sync Settings and the log say why, and the passphrase is saved again in a way that does not raise the permission prompt on each new version. **Each Mac must re-enter the passphrase once** (Sync Settings ▸ "Enter a passphrase…"); after that no more Keychain prompts across versions. 合言葉をキーチェーンから読めないとき、黙って No-Sync に落とさず理由を画面とログに出す。各 Mac で 1 回だけ「合言葉を入れる…」で入れ直す（以降、版が変わっても許可の確認は出ない）。
- **Drag Footage onto the preview to add a Layer (Mac, #361):** a Footage movie dropped on the preview's picture becomes a new Layer. Footage をプレビューへドラッグしてレイヤー追加。
- **Delete removes the Layer chosen in the preview (Mac, #366):** with a confirmation. プレビューで選んだレイヤーを Delete で消す（確認つき）。
- **Duration column right-aligned (#363)** and **play-row icons centred, measured (#359).** Duration 列を右そろえ、再生ボタンの図を中心に。
- **Windows: workspaces, stage 4 (as Mac):** the six workspaces (Import, Edit, Slice, Adjust, Seats, Show) as icons in the top bar (one menu when the window is narrow) and in View ▸ Workspace; Ctrl+1–Ctrl+6, Ctrl+PageUp / Ctrl+PageDown (Ctrl+Alt+arrows turn the screen on many Windows PCs). Save, rename, duplicate, delete, reset, reset all, lock, export and import (the same JSON as the Mac). Show is locked; hidden columns are kept per workspace; the Slice panel shows the chosen layer's Slice editor. Windows 版もワークスペース 6 つ（上の帯のアイコン・表示 ▸ ワークスペース、Ctrl+1〜6、Ctrl+PageUp／PageDown）。保存・名前変更・複製・削除・既定に戻す・すべて初期に・ロック・書き出し／読み込み（Mac と同じ JSON）。本番はロック、隠した欄はワークスペースごと。
- **Windows: movable areas, stage 3 (as Mac 39c3ea2):** drag an area's corner inward to divide it, into the other half of its split to join, Ctrl-drag to swap two areas; a tab dropped on an area's outer quarter makes a new half there; the ▾ at the start of each tab row chooses what the area shows, adds a tab, collapses, fills the window or closes it; Ctrl+Enter makes the area under the pointer fill the window and back. Windows 版も角から分割・結合・Ctrl で入れ替え、タブを縁に落として分割、欄のメニュー、Ctrl+Enter で最大化。
- **Windows: movable areas, stage 2 (as Mac d874058):** the control window is drawn from the same layout tree as the Mac (docs/design/layout-schema.md): drag a divider to resize the two areas beside it (the others keep their size), drag a tab along its row to reorder or onto another area to move it there, collapse an area from its tab's right-click menu (a strip opens it again). Kept per PC; until the first change the window is today's, built from the kept widths and tabs. Windows 版も Mac と同じ配置データで欄を描く: 境目のドラッグ、タブの並べ替え・別の欄への移動、右クリックでたたむ。PC ごとに保存。
- **Windows: Properties side tabs turned (as Mac #452):** the Layer / Screen tabs are a 24-wide strip whose words read from bottom to top, like Blender's sidebar tabs. Windows 版も Properties の Layer / Screen のタブを幅 24 の細い帯にし、文字を 90° 回して下から上に読む形に。
- **Windows: Screens heading as a band like Audio (as Mac #446):** a large eye on the left (every Screen's window hidden / shown), a bold "Screens" with "Whole (all of this seat's Screens)", and the all-screens full-screen button at the right; the eye and the button show only with two or more Screens. Add / delete stay under the rows. Windows 版も Screens の見出しを Audio と同じ帯に。
- **Windows: tall Properties tab strip, and greyed master-only items on a follower (as Mac #444):** the Layer / Screen strip is a band down the whole Properties panel. On a follower the loop menu's ▾ stays, greyed with "Chosen on the master", and the Screens menu items Duplicate Screen / Duplicate to Seat / Move to Seat and "Restart All from the Top" stay greyed instead of vanishing. Windows 版も Properties のタブの帯をパネルの高さいっぱいに。フォロワーではループの ▾ と Screen の複製・移す・全台やり直しを消さずに灰色で出す。
- **Windows: the Audio tab names the Screens using each movie (as Mac):** small, under its name, e.g. "Screen 1・2" (only numbers when the Screens are named "Screen N"). The tab lists the whole seat's movies while Layers shows only the chosen Screen's. Windows 版も Audio タブの各行に使っている Screen を小さく表示。
- **Windows: preview bar, margin, Audio band and larger times (as Mac, Akira 2026-12-07):** the grid spacing is a pulldown (2 / 5 / 10 / 12.5 / 20 / 25 / 50 %) the same size as the zoom's, readable while open; the fitted preview keeps a 16 pt grey margin where a rectangle pick or an empty click can start; the Audio tab opens with a band (large icon, bold "Audio", "Whole (all of this seat's Screens)") over the movies' rows; the "Current / Loop" caption is gone and the two times are 17 pt (still click to edit); the preview bar's "selected screen full screen" button is gone (full screen is on each Screens row; F still works). Windows 版も格子の間隔をプルダウンに、Fit の周りに 16pt の余白、Audio の見出しの帯、2 つのタイムコードを大きく。
- **Windows: Footage as icons, and vertical Layer / Screen tabs (as Mac #424 and the Mac's Properties):** two icons over Footage switch between the list and icons (first-frame thumbnails in a grid); with icons, a slider sizes them (56–200 pt, double-click resets) and a menu orders them by name or duration. Picking, dragging, right-click and Delete work as in the list; no new pictures are read while playing; the view and size are kept per PC. Properties' Layer / Screen tabs now stand one over the other at the left of what they show. Windows 版も Footage をアイコン表示に切り替え、Properties の Layer / Screen は縦タブ。
- **Windows: several picked layers move, scale and turn together (as Mac #435):** with two or more layers picked in the preview, one frame goes round them all (white squares at its corners): drag inside to move them all (Shift: one axis), a corner to scale them about the opposite corner, just outside a corner to turn them about the frame's middle (Shift: 15° steps). Each layer's position, size and turn change, so corners and mesh follow; one drag is one Ctrl+Z. Windows 版も複数選んだレイヤーを 1 つの枠でまとめて移動・拡大縮小・回転。
- **Windows: sample movies for an empty Footage (as Mac #442):** while Footage is empty it says what the practice movies are and a button puts them into Footage (four movies showing their number and time, made once with ffmpeg; no layer). Windows has no bundled Runway movies, so these are the practice show's. Footage が空のとき、練習用の映像を読み込むボタン（Windows は同封の Runway 映像が無いので練習用の 4 本）。
- **Windows: the icon view's empty places (as Mac #440):** with Footage as icons, the space right of a row's last icon counts as the empty part too: a click there picks none, a drag from there is a box. Windows 版もアイコンの右の空きで選択解除・枠選択。
- **Windows: small pictures in Layers rows (as Mac #429):** each row shows its movie's first frame (24 high) before the name; the picture button under the list hides or shows them, and the slider beside it sizes them, 16–40 high (Mac #438, 40 at most since 2026-12-08; double-click resets to 24; rows grow; kept per PC). Windows 版も Layers の行に小さな絵（大きさはスライダー）。
- **Windows: pick Screens with a box and Ctrl+A (as Mac #434):** a box dragged from the empty part under the Screens rows picks the rows it touches (Shift / Ctrl keep the ones before); a click there picks none; Ctrl+A after pressing the Screens list picks every Screen. Windows 版も Screens を枠囲みと Ctrl+A で選ぶ。
- **Windows: New Show starts as No-Sync (as Mac #431):** making a new show turns Sync off (also over `--sync on` given at launch); the saved passphrase stays, and the question and the notice say so. Windows 版も新規ショーで No-Sync に戻す（保存した合言葉は残る）。
- **Windows: several Screens at once, readable Display words, arrow-only full-screen button (as Mac #423):** Ctrl / Shift click picks several Screens rows; their right-click menu hides or shows the windows, makes them full screen or not, moves them to a display, duplicates them (here or to another seat), moves them to a seat, or deletes them (one question, one Ctrl+Z). A single row's menu also has Hide Window and Full Screen. The Display words keep the row's text colour on a green (chosen or picked) row. The full-screen button keeps one colour: large outward arrows = not full screen, small inward arrows = full screen. Windows 版も Screens の複数選択と右クリックの一括操作、緑の行でも読める Display、色を変えない全画面ボタン。
- **Windows: the loop-length menu lists only the movies on Layers (as Mac):** the ▾ by the times offers "Longest Clip" and the movies on this seat's Layers, not the whole Footage. Windows 版もループの長さを合わせる映像のメニューは Layer にある映像だけ。
- **Windows: Screen windows hidden and shown (as Mac #419):** an eye at the left end of each Screens row hides that Screen's window and shows it again; the eye in the Screens heading does all of them (a ring while only some are hidden; pressing it then shows them all). Screens and layers stay, playback and sync go on; saved in the show as `hidden` (older shows open with every window shown). Windows 版も Screens の各行の左に目（窓を隠す／出す）、見出しの目で全部。
- **Windows: Screens rows as Mac #412:** each row has a Display ▾ pulldown and the full-screen button at its right; the Name / Display / Fullscreen pane under the list is gone (rename: double-click or right-click). The button shows arrows out in an outlined box (not full screen) or arrows in on a filled box (full screen), half filled for the heading's all-screens switch when only some are; on the chosen row it takes the row's text colour. The Screens heading holds only that switch (no seat name or Seat Map button). Choosing another Screen leaves no Layer chosen. Windows 版も Screens の各行に Display ▾ と全画面ボタン、下の設定欄は廃止。
- **Windows: Preview frame, grid, snapping and several layers (as Mac #379):** the chosen layer has the Illustrator-style frame (white squares at the corners and edge middles, a thin line in the selection colour, a middle cross): a corner scales about the opposite corner with the proportions kept (Alt: about the middle; Ctrl: that corner alone), an edge handle stretches its side (Shift: proportions kept; Ctrl: the edge's two corners). `'` shows a preview-only grid (spacing in % of the Screen's width, click to type), `;` turns snapping on/off (grid, other layers, the Screen's edges and middles, magenta guides; hold Ctrl while dragging for the opposite). A rectangle from empty space picks layers (Shift / Ctrl adds), Shift / Ctrl click toggles one; the group's right-click menu has "Distribute Evenly on Screen (keep aspect)". Windows 版も変形枠・格子と吸着・囲んで選ぶ・均等配置。`;` は拡大のキーではなくなった（拡大は + と =）。
- **Windows: Footage preview plays on its own (as Mac #380):** play / pause, seek, "now / length", sound (off at first) and folder in one row; the line under the picture sets its height. The playing picture is read with ffmpeg a frame at a time (about 8 frames a second). Windows 版の素材プレビューも再生・シーク・音・フォルダを 1 行に、下の線で高さ。
- **Windows: the 位置 / ループ caption is centred over its fields (as Mac #399).**
- **Windows: drop a movie on the preview (as Mac #361):** a Footage movie dragged onto the preview's picture becomes a new layer of the shown Screen, starting where it was let go; picked movies all come. Windows 版も Footage の映像をプレビューに落とすと、落とした位置に新しいレイヤー。
- **Windows: dark menu bar:** in the dark look the menu bar and the menus it opens are dark too (the bar drawn by SyncPlayer, the menus by Windows' dark app mode), and follow a change of look at once. Windows 版のメニューバーと開いたメニューもダークで暗く。
- **Windows: transport icons centred:** the play row's icons are placed by the middle of their drawn shape, so each sits in the middle of its button. Windows 版の再生ボタン列の図をボタンの真ん中に。
- **Windows: Delete in the preview:** a layer chosen in the preview is deleted with Delete, asked first by default ("Don't ask again" and the Confirmations setting as for the Layers list; Ctrl+Z brings it back). Windows 版も Preview で選んだレイヤーを Delete で消せる（既定で確認）。
- **Windows: Duration right-aligned (as Mac #363):** the Duration heading and values end at the row's margin. Windows 版の Duration 列を右そろえに。
- **Windows: the usual list keys in Footage and Layers (as Mac #371):** Ctrl+A selects every row, Esc selects none, Shift+↑ ↓ grows the range, Home / End (Shift: range), F2 / Enter renames the chosen layer, Ctrl+D duplicates, Ctrl+Y redoes; Ctrl+C in Footage then Ctrl+V in Layers adds those clips as new layers; movie files copied in Explorer are added with Ctrl+V in Footage, or by dragging them onto the window. Windows 版の Footage と Layers で、全選択・選択解除・範囲・先頭末尾・名前・複製・貼り付けなど、ふつうのキー操作を使えるように。
- **Windows: All Screens Full Screen (as Mac #370):** one switch under the Screens (and in the Screens menu) makes every Screen of the seat full screen at once, and puts them all back. Windows 版も Screens に「すべての Screen を全画面にする」。
- **Windows: a click on a full-screen Screen brings it in front (as Mac #373); drag down the eyes to hide or show many layers (as Mac #166); Duplicate Screen, also to another seat (as Mac #288); the Tile button under Layers is gone (as Mac #376).** Windows 版: 全画面の Screen を押すと前に来る、目のアイコンをなぞって一括で隠す・見せる、Screen の複製、Layers の田の字ボタンを撤去。
- **Windows: sound follows the Layers (as Mac #402, Akira 2026-12-07):** each movie on the seat's layers has its own sound with ON/OFF, volume and output in the Audio tab, and a speaker next to each layer's eye (the same switch; layers of one movie share it). A new layer's sound starts OFF; removing the last layer of a movie removes its sound; nothing is added or chosen in the Audio tab. Several sounds play at once, each to its own output. Windows 版の音を Layer に連動: Audio タブは映像ごとの ON/OFF・音量・出力先だけ、Layers の各行にスピーカー、Layer を足した直後の音は OFF。
- **Windows: Settings laid out sideways (as Mac #398):** one 700×440 window with Appearance / Playing / Confirmations / Sync on the left and the chosen pane on the right, scrolled inside when long; Sync and the passphrase are in it too (Sync ▸ Sync Settings… stays). Long notes are one line with the rest in the tooltip. Windows 版の設定の窓を横型に（左に項目、右に中身。Sync と合言葉も同じ窓に）。
- **Windows: as Mac #381:** each Screen row has its own full-screen button (F still switches the chosen one) and the checkboxes are gone; the mark beside the Screens title makes every Screen full screen and back (half filled while only some are); the chosen Screen's settings sit under Name / Display / Fullscreen. The Screens title only names the seat shown, with a button to the Seat Map, where each seat has a pencil that shows it (seats are switched only there). The seat badge and No-Sync are buttons (filled, edged, lighter on hover, pressed in); the top bar never cuts words (the version whole; the state becomes its dot when there is no room). Windows 版も Mac #381 に合わせる: 各 Screen の行に全画面ボタン、見出し横に全体のスイッチ、Name / Display / Fullscreen の見出し、Seat の切り替えは Seat Map のえんぴつだけ、ボタンらしい見た目、上のバーで文字を切らない。

### v0.5.2 (2026-12-07)

- **Seat Map in No-Sync (Mac):** this Mac's row no longer shows a crown or "Master" in No-Sync; the Role cell reads No-Sync. No-Sync のとき、Seat Map に王冠と「Master」を出さず、役は「No-Sync」と出す。
- **Master / Follower pulldown:** the role switch in the top bar is now a pulldown ("Master ⌄" / "Follower ⌄") filled in the current theme colour (master green, follower its seat's colour, orange by default) with dark text; No-Sync still shows the word "No-Sync".
- **Version in the header:** the top bar shows `v<version> (commit)` in small grey digits.
- **Windows: Sync state counts the devices seen:** Sync Settings no longer says "connected" when no other device is seen; it gives the count and one line on what Sync sends on the network. Windows 版の Sync の状態を、見えている台数とネットワークに出すものの説明に。
- **Windows: Master / Follower is a pull-down:** in Sync the top bar's role is a pull-down in the role's colour (green master, the seat's colour on a follower) with black words, as the Mac's. Windows 版の役の切り替えを、役の色のプルダウンに。
- **Windows: the version is in the header:** the control window's top bar (right end) and title show the version and commit, e.g. 0.4.1 (9beba6c). Windows 版も上のバーの右端とタイトルに版とコミット番号を出す。
- **Windows: the menu bar is Windows' own menu:** the control window's File / Edit / View / Screens / Sync / Help menus are now a standard Windows menu bar (the same look as Notepad and other Windows apps, Alt and access keys such as File(F), F10 and the arrow keys), with the same items as before. Windows 版のメニューバーを Windows 本来のメニューに（見た目・Alt キー・ファイル(F) などの印・キー操作がふつうの Windows アプリと同じ）。
- **Windows: Sync / No-Sync and the passphrase take effect at once:** no reopening; the network side is opened or closed in place and playback carries on. Windows 版の Sync / No-Sync と合言葉は、開き直さずにすぐ効く（再生は止まらない）。
- **Windows: tabs look as the Mac's:** the chosen tab is a rounded green (master) or seat-coloured (follower) box, the others plain words; the bottom Screens / Seat Map / Debug tabs are as wide as their words. Windows 版のタブを Mac と同じ見た目に。
- **Windows: theme colour by role (as Mac #334):** a follower's chosen rows, tabs and switches are its seat's colour (After Effects labels, default Orange); the master is green (Akira 2026-12-07). Pick a seat's colour in Seat Map (the dot before its name, or right-click ▸ Seat Colour) on the master. Windows 版はマスターが緑、フォロワーは Seat の色（標準は橙）。
- **Windows: No-Sync instead of a master switch that cannot be turned off:** in No-Sync the top bar says No-Sync (its tip says why; a click opens Sync Settings). No-Sync のときは上のバーに「No-Sync」と出す。

### v0.5.1 (2026-12-07)

- **A new passphrase takes effect at once (Mac, #342):** changing the room's passphrase in Sync Settings no longer needs the app to be reopened. 合言葉を変えても、アプリを開き直さずにすぐ効く。
- **No-Sync shows the word "No-Sync" (Mac and iOS, #344):** in No-Sync the top bar's master switch is replaced by the word No-Sync (as on Windows) and the Role row says No-Sync. No-Sync のとき、上のバーのマスタースイッチは「No-Sync」の語になる。

### v0.5.0 (2026-12-06)

- **Passphrase (protocol 2; Mac and Windows):** Sync now needs the room's **passphrase** (10 characters, shown as `XXXX-XXXX-XX`). In Sync Settings press "Create a room…" on one machine; it shows the passphrase once, and you type the same passphrase on every other machine of the room ("Enter a passphrase…"; "Show passphrase…" shows it again). The passphrase is kept in the Mac's Keychain (Windows: a DPAPI-protected file). A machine with another passphrase, or none, is not heard and hears nothing, even on the same network, so several classes or exhibitions can share one network. Without a passphrase, choosing Sync still runs as No-Sync. Changing the passphrase takes effect after the app is reopened; `--passphrase XXXX-XXXX-XX` sets it for one launch (tests). Beacons, clock pings and presence are signed; the show, devices and footage transfers are encrypted. パスフレーズ（合言葉、プロトコル 2）: Sync には部屋の合言葉（10 文字、`XXXX-XXXX-XX`）が要る。Sync 設定の「新しい部屋を作る…」で 1 台が合言葉を出し、同じ部屋の全台に「合言葉を入れる…」で同じ合言葉を入れる（「合言葉を見る…」で再表示）。Mac はキーチェーン、Windows は DPAPI で包んだファイルに保存。合言葉が違う・無い機器とは、同じネットワークでもつながらず何も聞こえない。合言葉がないと、Sync を選んでも No-Sync で動く。変えたあとは開き直すと効く。ビーコン・時計・存在の通信は署名、ショー・機器一覧・素材の受け渡しは暗号化。
- **Not compatible with older versions:** protocol 2 does not sync with v0.4.3 or earlier, Windows 0.3.3 or earlier, iOS 0.3.0 or SyncBox 0.2.0 (they do not speak it). **iOS and the Pi box keep their old versions until their passphrase versions are released, so they do not connect to the new Mac and Windows.** Update every machine of an exhibition together. 旧版とは互換がない: プロトコル 2 は v0.4.3 以前の Mac、0.3.3 以前の Windows、iOS 0.3.0、SyncBox 0.2.0 とはつながらない。iOS と Pi の箱は、合言葉版を出すまで旧版のままなので、新しい Mac・Windows にはつながらない。展示は全台をいっしょに更新する。
- **Pi box setup mode and iOS (in the code, not released yet):** for 10 minutes after power-up a Pi box shows a 6-digit number on its video output and a Mac's Sync Settings ▸ "Box setup…" sends Sync / No-Sync and the passphrase (3 wrong numbers close it). iOS has a passphrase field in its Sync Settings and now carries on alone when the master goes quiet (like Mac, Windows and the box). Pi 箱の設定待ち（電源を入れてから 10 分、映像出力に 6 桁の数字を出し、Mac の Sync 設定の「箱の設定…」から Sync と合言葉を送る。3 回違うと閉じる）と、iOS の合言葉入力・マスターが見えなくなっても続行する動きは、コードに入ったが未公開。
- **Storage Location (Windows):** File ▸ Storage Location shows where this PC keeps the app's own files (backups, received shows and footage, practice files, new shows); Choose Folder… copies them to another folder (nothing deleted or overwritten), Show in Explorer, Use the Standard Location. Windows 版にもファイル ▸ 保存場所（フォルダを選ぶ・エクスプローラーで開く・標準の場所に戻す）。
- **Menu bar (Windows):** the control window has a menu bar under its title bar with the Mac's menus (File, Edit, View, Screens, Sync, Help), including Open Recent Show, Gather All Screens on Display and Sync ▸ Sync Settings…. Windows 版の操作の窓のタイトルバーの下に、Mac と同じメニューバー（ファイル・編集・表示・Screens・Sync・ヘルプ）。「すべての Screen をディスプレイに集める」と「Sync ▸ Sync 設定…」も入った。

### v0.4.3 (2026-12-06)

- **Theme colour by role (Mac):** the master is green; a follower is coloured by its Seat's label colour (After Effects labels, default Orange). Pick it in Seat Map: the dot beside a seat's name, or right-click ▸ Seat Colour (a follower asks the master). The Seat Map's selected seat and each machine's dot follow the role too. マスターは緑、フォロワーは Seat の色（標準は橙）。
- **iOS: Sync / No-Sync:** the app starts in No-Sync (no network port, no Bonjour, nothing sent or heard; plays alone as a master with no network). A button on the info panel shows the state and opens Sync Settings (choose, "Change…", confirm; effective when the app is reopened). iOS の Sync / No-Sync: 標準は No-Sync（ポートも Bonjour も開かず、何も送らず・聞かず、単独で再生）。情報パネルのボタンで今の状態を見て、Sync 設定の画面で（選ぶ → 変更する… → 確認）変える。開き直すと効く。
- **Pi box: Sync / No-Sync (`sync`, `--sync` / `--no-sync`):** `"sync": false` (No-Sync) opens no sync port, sends and hears nothing, asks no Bonjour question, shares and fetches nothing, and plays the movie alone from 0; default `true` (Sync) as before. The status page shows `"role": "standalone"`, `"sync": false`. 箱の Sync / No-Sync: `sync` を false にすると、同期のポートを開かず、何も送らず・聞かず、Bonjour も素材の配信・取得もせず、映像を単独で再生する。標準は true（Sync）のまま。
- **Sync / No-Sync (Mac and Windows):** Sync is now either Sync or No-Sync, and the default is No-Sync: nothing is opened, sent or heard on the network and the machine plays alone. It is changed only in a settings window with a confirmation (Mac: menu bar ▸ Sync ▸ Sync Settings…; Windows: Setup ▸ Sync Settings…, effective after reopening); the other screens only show the state. `--sync on|off` sets it for one launch; `--master` / `--follower` count as Sync. Existing exhibitions: switch each machine to Sync once. 同期は Sync / No-Sync の 2 状態になり、標準は No-Sync（ネットワークに何も出さず、何も聞かず、その機器だけで再生）。変えるのは確認つきの設定窓だけ（Mac はメニューバーの Sync ▸ Sync 設定…、Windows は Setup の Sync 設定…で、開き直すと効く）。ほかの画面は状態の表示だけ。既存の展示は、各機で 1 回 Sync にする。合言葉は次の版。Design: docs/design/sync-onoff-passphrase.md.

### v0.4.2 (2026-12-06)

- **Windows: Layer / Screen tabs in Properties (Mac #307):** Layer holds the selected layer's settings; Screen holds the selected Screen's card (name, display) and Edge Blend. The tab is remembered; E or W returns to Layer.
- **Windows: Open Recent Show (Mac #309):** the ▾ beside Open lists the shows opened or saved lately as "name — 2026-12-06 12:30" (newest first, up to 20, the folder added when name and minute are the same, a check on the open show), then the automatic backups, opened as a copy.
- **Windows (Mac #299, #300):** adding movies puts them in Footage only (no layer; right-click "Add as New Layer" or drag); a show may have no movie (the last one can be removed, an empty show opens and is shared); the same movie is in Footage once (real path, or same name and size for a file that is there; merged whenever the show changes, layers/sound/loop follow); one Duration width for Layers and Footage.
- **Several sounds per seat (Mac):** the top bar's "Audio" opens a list of sound rows. Each row sets its own movie, volume, output device and mute (e.g. sound A at 80% to speaker 1, sound B at 50% to speaker 2); "Add a sound" and − change the rows. Only movies on the seat's layers play. The list is saved with the seat and travels with the show (the first row is also written to the old single-sound fields for older versions). Devices are per machine, so a PC without that output uses its default. Windows, iOS and the box still play one sound.
- **Resize the Screens list:** drag the line under the Screens list up or down (it turns blue; double-click goes back to automatic). The height is kept, like the Layers and Footage lists.
- **Send / Gather brings the Screens to the front:** after "Send to Display" or "Gather All Screens on Display", the moved Screens' windows are put in front of other windows.
- **iOS: layers drawn on the GPU like the Mac (view only):** position / scale / rotation, crop, feather, mask image, Slice, corner pin, mesh warp and the Screen's edge blend, several layers at once. Used only when a layer or the Screen needs it; plain shows keep the old player.
- **Text on the orange selection:** the "can't open" mark, the layer-number badge and the Display text of a selected Screen row use the dark selection text colour instead of red, white or grey.
- **Text fields in selected rows and panels:** every field you type a name or number in (Screen, Seat, loop, time, port, slider values) now uses the system text colour on the system text background, so it reads on the orange selected row and in Light and Dark.
- **Windows: the video windows' title bar follows the colours too:** with Dark chosen, a video window that is not full screen also gets a dark title bar (Windows 0.3.1 darkened only the control windows).

### v0.4.1 (2026-12-06)

- **Screens menu in the menu bar:** pick a Screen (⌃1–⌃9), "Send Selected Screen to Display" and "Gather All Screens on Display", each listing the connected displays; same actions as the right-click menu.
- **Send Screens to a display:** right-click a Screen in Screens: "Send to Display" (this Screen) and "Gather All Screens on Display" (every Screen of the seat), each listing the connected displays.
- **Screens list fits its rows:** every row is a fixed 30 pt plus 3 pt above and below, and the list is tall enough for up to 8 rows (more scroll inside the list), so the 4th row is no longer cut.
- **Screen menu on a follower:** Duplicate Screen, Copy to Seat, Move to Seat, Rename and Delete in the Screens list also work on a follower: it asks the master (ping `rq`, ops `odup` `omv` `orn` `odel`), which does it and sends the changed show back. Delete asks for confirmation on the follower.
- **Windows: the title bar follows the colours:** choosing Dark (Settings → Colors) also makes the title bar of the control window, Seat Map and the other windows dark; Light makes it light; System follows Windows' app mode.
- **Duplicate a Screen:** right-click a Screen in Screens: "Duplicate Screen" (copy next to it, layers included), "Copy to Seat" (stays here too) beside "Move to Seat" (leaves this seat).
- **Screens list no longer clips:** rows are taller for the small pictures (the list height follows), names and the Display text are cut with … in a narrow window.
- **Top bar seat pulldown:** "Screens:" is gone; it sits left of the master switch, is green, and shows device names ("Seat A — nakaMBP2024").
- **Seat edits from a follower:** adding, copying, renaming and deleting seats work on a follower too (ping `rq`): the master, whose show the followers copy, does it and sends the changed show back, so nothing is overwritten. A delete asks for confirmation on the follower. The master must be this version.
- **Move a machine from a follower's Seat Map:** the ⇄ beside iPhone, iPad, Windows and boxes now also shows on a follower (when the master gives its device list); it asks the master (ping `mv`), which moves the machine through `sa` as before. Needs the master to be this version.
- **Windows HAP check (#272):** the Windows player's ffmpeg path was checked against HAP, HAP Alpha and HAP Q movies (probe, seek, RGBA frames): it needs no change. A test (`tools/test_hap_ffmpeg.py`) keeps it that way; the window itself on a real PC is still to be checked.
- **Sync measurement clip (#273):** `tools/make-sync-test.py` makes a clip with a white flash and a 1 kHz beep on the same frame at a fixed interval, to measure the offset between devices by filming them together. See `docs/sync-measure.md`.
- **Windows: seat menus name their machines (Mac #268):** the seat menu on the Screens row and "Move to Seat" show "Seat「B」 — NAKA-MOUSE"; a seat with no machine says "(free)".
- **Windows lists iPhones and iPads that say they are here over Bonjour:** a following Windows player asks for `_syncplayer-here._udp` every 2 s (a one-shot mDNS question, answered to its own port) and lists those devices with the machines heard by `h`, as a Mac follower does.
- **HAP playback (Mac):** HAP, HAP Alpha and HAP Q movies play with the picture kept compressed (BC1 / BC3) all the way to the GPU. Frames are read straight from the movie file and chosen from the playback schedule's time, so there is no player to drift. HAP Q is turned back into colours on the GPU and HAP Alpha's transparency works. No sound; HAP Q Alpha and HAP R are not supported; Windows, iOS and the box do not play HAP yet.
- **Screen pictures:** Seat Map's Screen pick for a one-screen device is a popover with a small picture of each Screen (first frames of its visible layers); the Screens list also shows one per row.
- **Screens: send a one-screen device to another Screen:** in the Screens list, a one-screen device (iPad, Pi box) of the Seat shown appears as an outlined "← name" button on the other Screen rows; pressing it makes that device play that Screen (beacon `ss`).
- **Pi box presence (#263):** a follower broadcasts `h` every 2 s so Mac followers can list it in Seat Map when the master supplies no device list.
- **Windows says it is on the network (presence, #262):** as a follower, the Windows player broadcasts a small `h` message every 2 s (docs/protocol.md "Presence"), and lists the machines it hears in its Seat Map when the master gives no device list. Not sent while it is the master.
- **Raspberry Pi box (SyncBox, prototype, `box/`):** a Raspberry Pi follows a SyncPlayer master (or is the master), takes the footage of its Seat from the master, plays one Screen (black when it is empty), opens the picture again after the display is changed, and has a status page.
- **Raspberry Pi box, gapless loop:** one movie is played as a list of itself, so there is no stop of about one frame at every loop point, and the position is counted from the moment mpv reports a new picture. The offset on a Pi 4 became much smaller and steadier. `"gapless": false` goes back to mpv's own loop. Run `install.sh` again to update.
- **Raspberry Pi box, loop seam:** mpv's own loop and the loop made by the early seek are now learned apart, so the offset no longer swings between early and late, and a correction that does not settle switches itself off (any loop length).
- **The master reaches followers on a direct cable (Mac):** besides 255.255.255.255 (which leaves the Mac by the default route only) the master also sends its beacon to the broadcast address of each wired, Wi-Fi and bridge interface, re-read every 5 s, so a follower on an Internet Sharing cable (a Raspberry Pi box) hears it. With `--broadcast` given, only the named addresses are used. Not done for the Windows master.
- **iOS fetches footage from the master:** with a show received from the master, an iPhone or iPad downloads the movies it does not have (to Documents/footage, continuing after a break, checked by SHA-256) and replaces ones that differ when paused or at the loop start, as a Mac follower does.
- **iOS shows Slices:** a layer with a Slice shows only that part of the movie on iPhone and iPad, fitted like a movie of its shape and cut by its closed paths (inside shows; invert swaps), as on the Mac. Several layers can show different Slices of one movie. Crop, feather and warp are not on iOS yet.
- **iOS groundwork:** share the Mac Slice geometry and legacy-compatible Slice types with iOS.
- **iPhones and iPads find the master by themselves:** every master also announces itself by Bonjour, and sends its beacon straight to iPhones and iPads that ping it (they cannot hear broadcast). The iOS app no longer needs `--to <its IP>` on the master in the same network. The iOS app can now be the master for other iPhones and iPads (Master button: play, pause, jump; it hands out its show and footage like a Mac master). Macs and Windows PCs cannot follow an iOS master yet.
- **Reopen after a crash (Mac, Setup):** a new switch "Reopen After a Crash (within ~20 s)", off by default and per Mac. It writes a small LaunchAgent that, every 20 s, opens the app if it is not running and did not end on purpose (⌘Q, Q, `kill`, restart and shut down leave a marker; a crash or force quit does not). Turn it off before force-quitting for good.
- **Documentation:** align the Slice checks and feature map with layer ownership and preserve the expected behaviour for Replace Clip.
- **Groundwork for an iOS master (code only):** the master (`Master.swift`) now runs on anything that gives it a `MasterClock` (the Mac Transport, later the iPhone/iPad player), and the part of show sharing that needs the Mac show model is in its own file, so the iOS app can share both as they are. CI also builds the iOS app for the simulator. No change in behaviour.
- **Mac:** repair duplicate Slice IDs when opening a show so edits reach the intended layer.
- **Wording and small hints (Mac; manual review 2026-12-05):** the Setup switch is "Start as master at launch (exhibition, one Mac only)"; the three replace commands say how far they reach ("Replace Clip in This Layer Only…", "Replace Footage… (every layer that uses it)"); the save button's help says Save As… and that changes are written automatically; the dimmed transport buttons on a follower say "Use the master Mac to control playback"; pressing N on a master that has followers asks first (Settings ⌘, can turn the question off); a version mismatch says to install the master's version and where to get it.
- **Mac:** retain the original Footage entry and its references when the show contains a duplicate record.

### v0.4.0 (2026-12-05)

- **Fit Mesh to the Slice / Release the Fit (Windows):** the right-click menus of the preview and of a Layers row have both; releasing brings back the points and handles from before the fit (saved as `meshPre` / `meshTanPre`, cleared when the point count changes). Greyed with the reason in the tooltip with no Slice, a Slice without a shape, or an inverted Slice (Mac #227).
- **Two or more picked = nothing to adjust (Windows):** a box keeps every layer it touches picked; with two or more layers picked, Properties shows only "N layers are selected. Select just one to adjust it", and the preview's frame, transform, mesh and Slice paths wait for exactly one; Footage shows no details with two or more movies picked (Mac #221, #223).
- **New Show and Clear Properties in the top row (Windows):** New Show is the leftmost button and Clear Properties (eraser, was a broom) sits right of Open / Save / Collect; they are no longer under Layers. The Clear question says it clears every seat and screen (buttons Clear All / Cancel), and Enter answers Cancel there and for New Show (Mac #222).
- **Seat menu and the way back on the Screens row (Windows):** the green "Seat A ▾" menu is larger, the tag with only the seat name is gone, and while another seat is edited the row shows the same "Back to Seat A" button as the band (one part; "Back to this PC's seat" is no longer used) (Mac #219).
- **Ctrl+C / Ctrl+V duplicates layers; readable name boxes; the box always ends (Windows):** with Layers pressed last, Ctrl+C then Ctrl+V duplicates the picked layers (several too, as one step; each copy just in front of its layer with its own Slice; the copies are picked), and the right-click Duplicate takes all picked layers; in a name box they copy text as usual; listed in the key list (Mac #210). Name boxes in Layers and folder rows use the system's text and background colours in Light and Dark (Mac #213). The box drawn under Layers or Footage always ends and disappears on release, Esc, a right press, the window losing focus or files dragged over it, and picks are worked out again only when the rows under it change (Mac #214).
- **Sound only from a movie on the layers; seat colours (Windows):** this PC's sound comes from the chosen movie while one of its seat's layers shows it, else from the first movie on its layers, else none; the Audio menu lists only those movies (Mac #206). The Screens row's Seat menu is green, and while another seat is edited it shows a large green "Seat B" tag and a framed "Back to this PC's seat" button, wrapping onto a second line when narrow (Mac #212).
- **Storage Location (Mac):** File ▸ Storage Location chooses the folder for the app's own files (autosaved show, backups, received shows and movies, practice files). The current ones are copied and nothing is deleted; a show file you saved yourself stays where it is, and the app's preferences stay where macOS keeps them. If the folder is missing at launch (a disk not plugged in), the standard place is used and said so.
- **New Show and Clear This Show (Windows):** two buttons at the top (next to Open / Save / Collect) and under Layers. Clear This Show removes every layer, Slice, position, scale, corner, seat setting and sound and keeps the Footage (movies and folders); Ctrl+Z brings it back, and a copy is kept in backups first. New Show makes an empty show (no Footage, one "Screen 1") in its own file; the show in use is written and kept as a copy, its file is not touched. Both ask first (Mac #209).
- **No Slice name field (Windows):** a layer has one Slice, so its Properties section no longer has a name box; the saved `name` is kept for older versions (as on the Mac).
- **"Cut" is called "Slice" (Windows):** the Properties section, the editor, tooltips, the preview's path switch, the mesh switch and the delete confirmation say Slice (also in the Japanese UI); the + and − tips now say the Slice is this layer's own. Saved keys keep the word `cut` (Mac #196).
- **A Slice belongs to its layer (Windows):** the Cut is now kept on the layer (`cut`), not on the movie: each layer has its own, edited and deleted on its own; Duplicate copies it with a new id, Replace Clip keeps it, deleting the layer takes it, a layer added from Footage starts with none. Older shows are converted when opened (each layer that showed a Cut gets its own copy, the movies' lists and `cutID` go; nothing looks different), and a show still in the old form is played as before. Footage now has one entry per file whatever the Slices (Mac #196). The on-screen word stays "Cut" for now.
- **The master's chosen layer follows too (Windows):** when the beacon `se` also names a layer (`[seat, screen, layer]`), this PC chooses that layer after the Screen, once per new value; a layer chosen by hand stays until the master picks another, and an id the Screen does not have is ignored (Mac #197).
- **Cut editor play buttons (Windows):** the window's own play/stop and back-to-start buttons sit at the left of the position bar instead of in the toolbar (Mac #195).
- **Box selection in Layers and Footage (Windows):** a drag from the empty part under the rows draws a box; the rows it touches are picked, and with Shift or Ctrl they are added to what was picked. A click there still picks nothing (Mac #192).
- **One Footage entry per file (Windows):** adding a movie or choosing a layer's file reuses the entry of the same file (one without a Cut) instead of adding another; a show that has the same file twice without a Cut gets one entry when it is opened, and its layers, sound and loop follow (Mac #194).
- **Cut editor position bar (Windows):** under its tools, a row with the window's position (click to type seconds, Return sets), a bar to drag it, and the movie's length; it goes with the window's own play and back-to-start, and nothing is sent to the show or the followers (Mac #185).
- **Seat editing in green; the master's screen follows (Windows):** the badge, band, tags and preview frame for editing another seat are green (dark #4cc97f with dark text, light #1c7f46 with white text), and the band's "Back" button is 24 high, centred. When the master looks at this PC's seat and chooses a Screen (beacon `se`), this PC chooses the same Screen once per new choice; one chosen by hand stays until the master picks another (Mac #190, #191).
- **Which seat is edited (Windows):** with several seats the top row shows a grey "This PC: Seat A"; while another seat is edited it becomes an orange "Editing: Seat B", an orange band under the top row says "Editing Seat B" with a large "Back to Seat A", the Screens, Preview, Layers and Properties titles carry a "Seat B" tag, and the preview gets an orange frame. Nothing shows with one seat. The viewed seat's own movies were already read for its preview and are not counted in the sync numbers (Mac #187, #188).
- **Replace Clip keeps the Cut (Windows):** the layer's Cut now stays too. It goes onto the new movie when that has no Cut and no other layer shows it; otherwise onto another Footage entry of the same file, so no other layer changes. A layer without a Cut takes the new movie's (Mac #183).
- **Edit another seat's screens (Windows):** with several seats, the Screens header has a "Seat ▾" menu. Choosing another seat shows its Screens in the list and the preview, and its layers, properties, Cut and mask are edited here and written to that seat; this PC keeps playing and showing its own seat. Display, full screen, adding/removing/renaming Screens stay with this PC's own seat; "Back to this PC's seat" returns (Mac #148, #173).
- **Lists and the right column (Windows):** a click on the empty part under the Layers or Footage rows chooses nothing; hiding a layer with its eye keeps it chosen; the right column (Properties) can be made as narrow as 260, its Cut tools wrapping and its sliders shrinking (it still starts at 380) (Mac #176).
- **Replace Clip (Windows):** pointing at a movie in the "Replace Clip" list plays it small and silent beside the list. Replacing changes only the source: position, size, rotation, corners, mesh, opacity and a given name stay; the Cut is the one exception (it belongs to the movie), so a movie without a Cut leaves the layer with none, said in one line (Mac #168).
- **Cut frame reset (Windows):** next to "fit the frame to the shape" the Cut editor has "put the frame back to the whole movie" (dashed rectangle; also in the right-click menu). The frame goes back to 0, 0, 1, 1 and every path's points and handles keep their place in the movie; it is off when the frame already is the whole movie (Mac #169).
- **Cut paths on the preview (Windows):** a scissors switch under the preview shows the chosen layer's Cut paths on the picture (closed white, open yellow) through its position, rotation, corners and mesh; points and handles are dragged there (the point stays under the pointer, found back through the mesh by Newton's method), Shift picks several, Delete removes the picked points (a closed path under 3 points goes), a click on the line adds a point. Other presses are the preview's own (choosing, moving, turning layers, the hand). New paths are still drawn with the Cut editor's pen (Mac #167).
- **Deleting layers (Windows):** when no other layer uses the movie any more, its Cut goes with the layer (key, right-click and button alike), so a layer made from that movie again starts with the whole movie and default properties; Ctrl+Z brings the layer and the Cut back together. The confirmation says so (as on the Mac).
- **Footage rows (Windows):** no loop mark (repeat icon and cyan length) any more; the plain grey length stays, and the loop mark is shown in the Layers rows only (Mac #161).
- **Cut closed paths (Windows):** a Cut can hold several paths, read and written as the Mac does (`open`, `paths`; one closed path is written as before). Only closed paths cut, all of them together (swap inside/outside for the whole); open paths are only lines. In the editor the pen starts an open path (yellow), clicking its first point (green ring) closes it, and after that a pen click elsewhere starts another path; other paths are drawn thin, pressing one of their points or inside one edits that path. The menu has "Delete This Path" and "Delete Every Path"; fit-to-shape uses the box around every closed path; the mesh fit follows the first closed path (Mac #158).
- **Cut editor pointer (Windows):** with several points picked, the pointer already changes when it is only over the box: two-way arrows on its handles (straight on the sides, slanted on the corners), a turning arrow just outside a corner; the hand tool shows an open hand (closed while dragging) (Mac #158).
- **Right column (Windows):** Properties is never narrower than 380, so its tools are not cut at the left (Mac #154).
- **Preview (Windows):** right-click a layer to choose it and open its menu: Clear Properties (position/size/rotation, corner pin, mesh, all), Hide/Show, Duplicate, Bring Forward/Send Backward, Delete Layer (the movie stays in Footage); the same items end the mesh editing menu (Mac #152). The Cut editor zooms out to 50 % and the picture can be moved inside the window; like the preview it shows the zoom (as "View 200 %", only how the editor shows the picture; the Scale tooltip says it is a different thing), has a hand tool (double-click to show all, the preview's hand too) and the preview's background switch, and no magnifier buttons. Its "fit the frame to the shape" button now shows a crop mark.
- **Footage (Windows):** shown as the store of every movie of the show (a heading and one line: import, info, distribution; what plays, and editing, is in Layers). Its rows' menu no longer has the sound and loop items (Layers rows keep them), as on the Mac (#150).
- **Layers (Windows):** every eye stands in one column at the left, in a folder or not (only the name is indented), as on the Mac (#146). The # column and its numbers are hidden, as on the Mac (the order itself is unchanged). Dragging a column line now follows the pointer from where it was pressed, so widths no longer flicker while dragged.
- **Cut editor (Windows):** its play / stop button now plays inside the window only (nothing is sent, followers can use it; a back-to-start button returns it to 0 s (no button follows the show any more); Space still plays the show), as on the Mac (#149). The mouse wheel zooms about the pointer with no key held, and dragging with the wheel pressed moves the view, as on the Mac (#144). A touchpad's two-finger scroll still moves the view (Ctrl or Alt zooms).
- **Seat Map:** devices that do not name a Seat are shown separately as "No Seat selected" instead of being counted in Seat A (Mac and Windows). The warning for two devices in one Seat now reads "2 devices in the same Seat (fine for a spare)". Selected rows in the list are drawn as one continuous band.
- **Cut** (use part of one video as if it were a separate video; Mac only, Windows displays them): in Footage, add Cuts with a rectangle (X, Y, W, H) or a drawn polygon / Bezier shape; add a Cut to a layer by double-click, right-click "Add to layer", or the "Add layer" button. New Cuts start from the four quarters of the video. Creating, removing or changing a Cut keeps the layer's corner pin and mesh (Mac and Windows), and a "Fit frame to shape" button shrinks the Cut rectangle to the shape's bounds.
- **Seats:** adding, duplicating, renaming, deleting and "make this Mac this Seat" now live in the Seat Map (card menus, right-click, double-click to rename, "+" card). On followers these controls are greyed out with an explanation. Per-Seat audio volume and output device (`audioVolume`, `audioDevice`).
- Readability fixes for selected rows, and a clearer heading to collapse/expand the footage info panel.

### v0.3.9 (2026-12-02)

The master now distributes the show, the list of all devices, and the footage; the control window look changed. Windows version 0.2.0, iOS 0.2.2.

- **Master distributes the show** to followers automatically (Seats, Screens, layers; not the video files) over TCP 47802 (read-only). A Seat added on the master appears on all Macs without copying files.
- **Master distributes footage** (videos and mask images) on the same port: `GET /footage` lists name, size and SHA-256; `GET /footage/<name>` downloads one file (Range supported). Follower Macs fetch missing files automatically (to `.part`, verified by SHA-256, resumable) and replace files whose content differs.
- **Followers see all devices:** the master returns the list of names, Seats, states, types (Mac / Windows / iOS) and versions, shown in the follower's Seat Map and Setup.
- **Control window look closer to Blender:** lighter gray panels, rounded buttons and headers, orange for selection and active switches, click-to-type numbers in rounded boxes.
- A follower waits 5 s of silence before switching to another master.

### v0.3.8 (2026-11-30)

For exhibitions with many Macs.

- **Seat Map** (View menu, Shift+Cmd+M, or the Setup button): one window showing every Seat, its devices, offsets and versions (view only).
- **"Do not show the control window at launch"**: a follower-only exhibition Mac opens the previous show in its Seat and fullscreen, following the master, with no control window or menu-bar icon; S toggles the window.
- Column headers above the Layers and Footage lists, sortable by Name or Duration (display only).
- Adjustable Footage preview size (Size slider, 30-100 %, remembered per Mac).
- The site is now https://lecture.nakayasu.com/syncplayer/ and downloads are at github.com/akiranakayasu-eng/SyncPlayer (repository rename; old addresses redirect).

---

## 未公開

- **Footage の Info に色の形式を出す（Mac）:** 「形式」の行に、H.264・HEVC の色の間引き（4:2:0 / 4:2:2 / 4:4:4）とビット数を足した（例: H.264 · 4:2:0 8-bit）。古い Mac で再生できない映像を、開く前に見分けられる（Akira さん 2026-12-09）。 / Footage Info's Codec row now includes chroma subsampling and bit depth for H.264 / HEVC.
- **映像が再生できない理由を出す（Mac）:** この Mac が復号できない映像（古い Intel Mac での H.264 4:4:4・10 ビットなど）は、Footage の行に「この Mac では再生できない形式」と出し、Info の「状態」に理由、警告のヘルプに 4:2:0 の H.264 へ変換する手順を出す（Akira さん 2026-12-09）。 / Footage names the reason a movie can't play on this Mac.
- **サンプル映像 runway06〜10 を 4:2:0 に作り直した（全 OS）:** 4:4:4（yuv444p）の H.264 で、古い Intel Mac（MacBook Pro 2017 など）のハードウェアデコーダーでは再生できず、サンプルショーの半分が出なかった。runway01〜05 と同じ H.264 Main・yuv420p にした（長さ・絵・音は同じ）（Akira さん 2026-12-09）。 / runway06–10 re-encoded from H.264 4:4:4 to 4:2:0.
- **「4 分割などに並べる」ボタンを外した（Mac）:** Layers 一覧の下の田の字のボタン。16:9 のプロジェクターで横が細くなったため（Akira さん 2026-12-07）。 / The Layers list's Tile button is removed.
- **No-Sync の Seat Map（Mac）:** No-Sync のとき、この Mac の行に王冠と「Master」を出さず、役は「No-Sync」と出す。 / In No-Sync this Mac's Seat Map row shows no crown and no "Master"; the Role cell reads No-Sync.

## 未リリース（Layer の音）

- **Layers:** 目の隣のスピーカーのボタンで、そのレイヤーの音を入切できる。Audio の欄のその映像の行と同じ状態（片方で消音するともう片方にも出る。レイヤーの音を入れると Seat の音も入る）。同じ映像のレイヤーは 1 つの音を共有する。音はレイヤーに従う: レイヤーを足すとその映像の音が入り（ON）、その映像の最後のレイヤーを消すと音も消える。
## 未リリース（再生位置の見出し）

- **再生位置:** 時間の欄の上の「位置 / ループ」の見出しを、欄（時刻 / ループの長さ）の真上の中心にそろえた（左にずれていた）。
## 未リリース（Preview の複数選択）

- **Preview で複数のレイヤーを選ぶ・均等配置:** 何もない所からドラッグした四角に触れるレイヤーをまとめて選べる（⇧・⌘ で足す。⇧・⌘ クリックで 1 枚ずつ足し引き）。選んだレイヤーは点線の枠で示す。その上で右クリック →「Screen に対して均等配置（縦横比を保つ）」で、水平・垂直・格子（列 × 行）に並べる。各レイヤーは割り当てられた枠に自分の縦横比のまま最大の大きさで入り、真ん中に置く（最後の行が短いときも真ん中）。⌘Z で 1 回で戻せる。Layers の右クリックにも同じ項目。

## 未リリース（変形枠・格子）

- **Preview の変形枠を Illustrator 風に:** 選んだレイヤーに細い枠、四隅と辺の中点に白い四角、中心の印。四隅のドラッグは反対の隅を止めて縦横比のまま拡縮（⌥ で中心から）、⌘（Windows は Ctrl）を押しながらだとその隅だけ動く。辺の点はその辺だけ伸び縮み（⇧ で縦横比そのまま、⌘ で辺の両端が動く）。
- **Preview の格子と吸着:** `'` でプレビューだけの格子（間隔は Screen の幅の %、押して打てる）。`;` で吸着の入／切。レイヤーの移動・四隅やメッシュの点・四隅の拡縮が、格子とほかのレイヤー・Screen の端と中心に吸着し、桃色のガイドが出る。ドラッグ中 ⌃ で逆。

## 未リリース（素材のプレビュー）

- **素材のプレビュー:** Size のスライダーをやめ、絵の下の線をドラッグして高さを変える。再生は、再生／停止のボタン・シークのスライダー・「いま / 長さ」の表示（AVKit の帯をやめた）、同じ行に音とフォルダの印。
- **練習用のショーを Runway の映像に:** 「練習用の映像で始める」「練習用のショーを開く」は、アプリに入れた Runway の映像 4 本（4 秒・854×480）を 2×2 に並べ、4 枚目に丸いマスクをかけて開く。映像を作る処理はなくした。Mac どうしのずれを比べるときは、サンプルの zip にある番号入りの試験用の映像を使う。

## v0.5.4（2026-12-08）

Preview の複数選択と変形、Footage のアイコン表示、Screens・Audio・Layers の整理。詳しくは [Releases の v0.5.4](https://github.com/akiranakayasu-eng/SyncPlayer/releases/tag/v0.5.4)。それ以降の変更は上の「未リリース」の節。 / v0.5.4: multi-select and transform in the Preview, the Footage icon view, tidier Screens, Audio and Layers. Details in the Releases page; later changes are in the "Unreleased" sections above.

## v0.5.3（2026-12-07）

- **合言葉が読めないとき**（Mac）: 理由を画面とログに出し、許可を出し直さない保存にする。**各 Mac で 1 回だけ**「Sync 設定 ▸ 合言葉を入れる…」で入れ直す。**Footage をプレビューへドラッグでレイヤー追加**、**Delete で選んだレイヤーを消す（確認つき）**、Duration 右そろえ、再生ボタンの図の中心合わせ。Windows 0.4.2: 同じドロップ・Delete・右そろえ・ダークメニュー・図の中心合わせ。詳しい項目は上の English の v0.5.3 を参照。

## v0.5.2（2026-12-07）

- **色の反転（マスター緑・フォロワーは Seat の色、既定は橙）**、**マスター／フォロワーのプルダウン**、**ヘッダーに版とコミットを常時表示**、Seat Map の選択帯と機器の点を役に合わせる、No-Sync のとき Seat Map に王冠と Master を出さない（Mac）。Windows 0.4.1 も同じ見た目。詳しい項目は上の English の v0.5.2 を参照。

## v0.5.1（2026-12-07）

- **合言葉はすぐ効く（Mac）**、**No-Sync のときは上のバーが「No-Sync」の語に（Mac・iOS）**。詳しい項目は上の English の v0.5.1 を参照。

## v0.5.0（2026-12-06）

- **同期に合言葉（プロトコル 2、Mac・Windows）**: 旧版（v0.4.3 以前、Windows 0.3.3 以前）、iOS 0.3.0、SyncBox 0.2.0 とは同期できない。詳しい項目は上の English の v0.5.0 を参照。

## v0.4.3（2026-12-06）

- **同期の ON/OFF（Sync / No-Sync）**（Mac・Windows）: 同期は Sync と No-Sync の 2 状態になり、標準は No-Sync。メニューバーの Sync ▸ Sync 設定…（Windows は Setup の Sync 設定…）のスライドスイッチで、確認つきで変える。No-Sync のときはネットワークに何も出さず、何も聞かず、この機だけで再生する。`--sync on|off`、`--master` / `--follower` の起動は Sync として動く。既存の展示は各機で 1 回 Sync にする必要がある。詳しい項目は上の English の v0.4.3 を参照。

## v0.4.2（2026-12-06）

- **Windows: Properties に Layer / Screen タブ（Mac #307）:** Layer は選んだレイヤーの設定（映像・不透明度・Slice・位置・切り取り・マスク・四隅と曲面）、Screen は選んだ Screen の札（名前・Display）と Edge Blend。タブは覚えておき、E・W で Layer に戻る。
- **Windows: 最近のショーを開く（Mac #309）:** 「開く」の右の ▾ に、開いた・保存したショーを「ショー名 — 2026-12-06 12:30」で新しい順に出す（最大 20、同名同分は (フォルダ)、今のショーに ✓）。下に自動バックアップを日時つきで並べ、コピーとして開く。
- **Windows（Mac #299・#300）:** 映像を足すと Footage にだけ入る（Layer は足さない。右クリックの「新しいレイヤーに出す」かドラッグで）。映像 0 本のショーを許す（最後の映像も外せる、空のショーも開ける・配れる）。同じ映像は Footage に 1 つ（実パス、ある映像は同名・同サイズで判定。ショーが変わるたびにまとめ、Layer・音・ループは残る方を指す）。Duration の列の幅は Layers と Footage で 1 つ。
- **音声を複数に（Mac）:** 上のバーの「音声」を押すと、音の行の一覧が開く。行ごとに映像・音量・出力先・ミュートを決められ（例: 音 A はスピーカー 1 に 80%、音 B はスピーカー 2 に 50%）、「音を足す」と − で増減する。音が出るのは、その Seat の Layer にある映像だけ。一覧は Seat の保存に入り、ショーと一緒にほかの機器へ届く（古い版のために、最初の行は従来の項目にも書く）。出力先は機器ごとの ID なので、その機器が無い PC では標準の出力になる。Windows・iOS・箱はまだ 1 つの音だけ。
- **iOS: レイヤーを Mac と同じく GPU で描く（表示のみ）:** 位置・拡大・回転、切り抜き、ぼかし、マスク画像、Slice、四隅、メッシュ、Screen のエッジブレンド、複数レイヤー同時。レイヤーか Screen が必要とするときだけ使い、通常のショーは従来のプレーヤーのまま。

- **Windows: 映像の窓の上のバーも色に合わせる:** 「ダーク」のとき、全画面でない映像の窓の上のバーも暗くなる（Windows 0.3.1 は操作の窓などだけだった）。

## v0.4.1（2026-12-06）

- **Windows: 窓の上のバーも色に合わせる:** 設定の「操作の窓の色」で「ダーク」を選ぶと、操作の窓・Seat Map などの上のバー（タイトルバー）も暗くなる。「ライト」で明るく、「Windows に合わせる」は Windows のアプリ モードのとおり。
- **Windows の HAP の確認（#272）:** Windows 版の ffmpeg の道筋（プローブ・シーク・RGBA のコマ）を HAP・HAP Alpha・HAP Q で確かめた。直す所は無かった。`tools/test_hap_ffmpeg.py` で保つ。実機のウィンドウでの再生は未確認。
- **同期の測定用素材（#273）:** `tools/make-sync-test.py` が、一定の間隔で全面の白 1 コマと同じコマの 1 kHz の「ポン」が出る素材を作る。全機器を一緒に撮って、機器どうしのずれを測る。`docs/sync-measure.md` を参照。
- **Windows: Seat のメニューに機器名（Mac #268）:** Screens の行の Seat のメニューと「別の Seat へ移す」に「Seat「B」 — NAKA-MOUSE」の形で機器名を出す。だれもいない Seat は「（空き）」。
- **Windows も Bonjour で名乗る iPhone・iPad を一覧に出す:** フォロワーの Windows 版は 2 秒おきに `_syncplayer-here._udp` を問い合わせ（1 回きりの mDNS の問い。答えは自分のポートに届く）、`h` で聞こえた機器と同じく一覧に出す。Mac のフォロワーと同じ。
- **HAP の再生（Mac）:** HAP・HAP Alpha・HAP Q の mov を、絵を圧縮したまま（BC1・BC3）GPU に渡して再生する。コマは mov の中から直接読み、どのコマを出すかは再生の予約の時刻から決めるので、プレーヤーのずれが出ない。HAP Q は GPU で色を戻し、HAP Alpha は透明も効く。音は出ない。HAP Q Alpha・HAP R は未対応。Windows・iOS・箱は未対応。
- **Pi の箱の存在放送（#263）:** フォロワーの箱は 2 秒おきに `h` を放送し、マスターが機器一覧を送らないときも Mac フォロワーの Seat Map に表示されます。
- **Windows も「ここにいる」と知らせる（存在の放送、#262）:** フォロワーの Windows 版は 2 秒おきに小さな `h` を放送し（docs/protocol.md「Presence」）、マスターが機器一覧を出さないときは、聞こえた機器を Seat Map に出す。マスターのときは送らない。
- **Raspberry Pi の箱（SyncBox、試作、`box/`）:** Raspberry Pi がマスターに合わせて（またはマスターになって）再生する。Seat の映像をマスターから取り、Screen 1 つを流し（空なら黒）、画面を差し替えると出し直し、状態ページを持つ。 / **Raspberry Pi box (SyncBox, prototype):** a Pi follows or leads, fetches its Seat's footage, plays one Screen (black when empty), reopens after a display change and has a status page.
- **箱: 状態ページに Bonjour の iPhone・iPad を出す（#274）:** `avahi-browse` で `_syncplayer-here._udp` を 5 秒おきに探し、「同じ LAN の機器（Bonjour）」の表に出す（聞くだけ）。`avahi-browse` が無い・失敗したときは「Bonjour 未対応」と出て、再生は止まらない。`install.sh` が `avahi-utils` を入れる（入れられなくても続ける）。 / **Box: the status page lists iPhones and iPads over Bonjour (#274):** it looks for `_syncplayer-here._udp` with `avahi-browse` every 5 s and shows a "Machines on this LAN (Bonjour)" table (listening only). Without `avahi-browse`, or when it fails, the page says "Bonjour not available" and playback goes on. `install.sh` installs `avahi-utils` (and carries on if it cannot).
- **箱: 映像 1 本のループを切れ目なくした:** 同じ映像を並べたリストとして再生し、周ごとの約 1 コマの停止をなくした。再生位置は新しいコマの通知から数える。`"gapless": false` で今までのループに戻せる。更新には `install.sh` をもう一度実行する。 / **Box: gapless loop for one movie:** it is played as a list of itself, so the stop of about one frame at every loop is gone, and the position is counted from new-picture reports. `"gapless": false` goes back to the old loop. Run `install.sh` again to update.
- **箱: ループの継ぎ目の補正を直した:** mpv 自身のループと早出しの周を別々に学習し、ずれが早い・遅いに揺れないようにした。落ち着かなければ自動で切る（長さによらない）。 / **Box: fixed the loop-seam correction:** mpv's own loop and the early-seek loop are learned apart, so the offset no longer swings, and a correction that does not settle switches itself off at any loop length.
- **マスターが直結のネットワークにも信号を出す（Mac、Akira さんの依頼 2026-12-03）**: 255.255.255.255 宛ては Mac が既定経路の口にしか出さないため、Internet Sharing などの直結（例 192.168.2.x）にいるフォロワー（Raspberry Pi の箱）に届かなかった。有線・Wi-Fi・ブリッジの各口の専用ブロードキャストを 5 秒おきに調べ、ビーコンをそこにも送る。`--broadcast` を指定したときは指定した宛先だけ。Windows のマスターは未対応。

- **iOS がマスターから素材を取る:** マスターから受け取ったショーなら、iPhone・iPad は持っていない映像を取ってくる（Documents/footage へ。途中から続き、SHA-256 で確かめる）。中身の違う映像は、止めているときかループの頭で入れ替える。Mac のフォロワーと同じ。
- **iOS で Slice を表示:** Slice を持つレイヤーは、iPhone・iPad でも映像のその部分だけを出す（その形の映像として画面に合わせ、閉じたパスで切り抜く。内側が見え、反転で入れ替わる。Mac と同じ）。1 つの映像の別々の Slice を複数のレイヤーで出せる。切り取り・ぼかし・ワープは iOS にはまだ無い。
- **iOS の下準備:** Mac と iOS で Slice の形の計算と旧形式互換の型を共有します。
- **iPhone・iPad がマスターを自分で見つける:** マスターは Bonjour でも名乗り、ping してきた iPhone・iPad にはビーコンを直接送る（iPhone・iPad はブロードキャストを聞けないため）。同じネットワークなら、マスターに `--to <iPad の IP>` を付けなくてよい。iOS アプリ自身もほかの iPhone・iPad のマスターになれる（Master ボタン: 再生・止める・頭出し。Mac のマスターと同じくショーと素材を配る）。Mac・Windows はまだ iOS のマスターに追従できない。
- **落ちたら開き直す（Mac、Setup）**: 新しいスイッチ「落ちたら 20 秒ほどで開き直す」（既定は切、Mac ごと）。小さな LaunchAgent が 20 秒おきに、アプリが動いておらず、しかも自分で終わったのでなければ開き直す（⌘Q・Q・`kill`・再起動・シャットダウンは印を残し、クラッシュや強制終了は残さない）。強制終了で止めたいときは先にスイッチを切る。
- **ドキュメント:** Slice がレイヤーに属し、映像を差し替えても保持される仕様を、チェック項目表と機能地図に反映。
- **iOS のマスターの下準備（コードだけ）:** マスター（`Master.swift`）が `MasterClock`（Mac の Transport、のちに iPhone/iPad の再生）だけで動くようにし、ショーを配る部分の Mac のショーに頼る所を別のファイルに分けた。iOS アプリがそのまま使えるようにするため。CI で iOS アプリをシミュレーター向けに組み立てる確認も足した。動きは変わらない。
- **Mac:** ショーを開くときに重複 Slice ID を修復し、意図したレイヤーを編集できるようにしました。
- **言葉と小さな表示（Mac、マニュアル見直し 2026-12-05）**: Setup の切り替えを「起動したらマスターで始める（展示用・1 台だけ）」に。映像を替える 3 つの名前に効く範囲を書いた（「このレイヤーだけ映像を替える…」「この素材を差し替える…（使っている全レイヤー）」）。保存ボタンの説明は「別名で保存…」と自動で書き込まれること。フォロワーの薄い再生ボタンは「マスターの Mac で操作します」。マスターでフォロワーがいるときの N は先に確かめる（設定 ⌘, で止められる）。版ちがいは「マスターと同じ版を入れる」と入手先を出す。
- **Mac:** ショーに重複する素材項目があるとき、最初の素材と参照を保持します。

## v0.4.0（2026-12-05）

- **Windows: 右クリックに「メッシュを Slice の形に合わせる」と「合わせを解除」**（Mac #227）: プレビューとレイヤー一覧の右クリックに出る。解除すると合わせる前の点とハンドルに戻る（保存は `meshPre`・`meshTanPre`、点の数を変えると消える）。Slice が無い・形が無い・内外を入れ替えたときは灰色で、理由を説明に出す。
- **Windows: 2 つ以上選んでいるときは、1 つのための調整を出さない**（Mac #221・#223）: 枠選択で触れた行はすべて選ばれたまま。Layer を 2 つ以上選ぶと Properties は「N 本のレイヤーを選んでいます。1 つだけ選ぶと調整できます」の 1 行だけ、プレビューの枠・変形・メッシュ・Slice のパスは 1 つ選びのときだけ働く。Footage も 2 本以上で詳細を出さない。
- **Mac: Preview のメッシュ編集の右クリックに「メッシュを Slice の形に合わせる」と「合わせを解除」**（Akira さん 2026-12-05）: 合わせると、メッシュの外周の点が Slice の輪郭に並び、内側の点が等分に並び直る。解除すると、合わせる前の点とハンドルの位置に戻る（⌘Z でも戻る）。Slice が無い・形が無い（四角だけ）・内外を入れ替えた Slice のときは灰色で、理由はメニューの説明に出る。凹みの深い形は、合わせたあとに警告が出る。点の数を変えると、合わせる前の記録は消える。 Right-click menu in Mesh editing: "Fit Mesh to the Slice" and "Release the Fit". Fitting puts the mesh's edge points on the Slice's outline and respreads the inside points; releasing brings back the points and handles from before the fit (⌘Z works too). Greyed (reason in the tooltip) with no Slice, a Slice without a shape, or an inverted Slice; a deep notch warns after fitting. Changing the point count forgets the saved moves.
- **Windows: 「新規ショー」を上の段の一番左、「プロパティのクリア」（消しゴム）を開く・保存・まとめるの右へ**（Mac #222）: Layers の下のボタンは外した。クリアの確認は「全 Seat・全 Screen をクリアしますか？」、ボタンは「すべてクリア」と「やめる」。クリアと新規ショーの確認では Enter が「やめる」。
- **Mac: 「新規ショー」を操作窓の上の列の一番左、「プロパティのクリア」（消しゴム）を一番右へ**（Akira さん 2026-12-05）: Layers 一覧の下にあった 2 つのボタンをここへ移した（重複なし。ファイルメニューの項目は残る）。 New Show is now the leftmost icon of the top row and Clear Properties (eraser) the rightmost; both moved from under the Layers list (the File-menu items stay).
- **Mac: 「クリア」は全 Seat・全 Screen に効くと、確認・ボタンの説明に書いた**（Akira さん 2026-12-05）: 確認は「全 Seat・全 Screen をクリアしますか？」、ボタンは「すべてクリア」と「やめる」で、Return を押すと「やめる」（新規ショーの確認も同じ）。Layers の下の消しゴムの説明にも「この Screen だけではありません」と書いた。 The Clear confirmation says it clears every seat and screen (buttons Clear All / Cancel, Return = Cancel; same for New Show), and the eraser's hover says it is not just this screen.
- **Windows: Screens 行の Seat プルダウンを大きくし、Seat 名だけの札を外した**（Mac #219）: 別の Seat の編集中は、帯と同じ「Seat A に戻る」ボタン（同じ部品）だけが出る。「この PC の Seat に戻る」の言い回しはやめた。
- **Windows: Ctrl+C → Ctrl+V でレイヤーを複製・名前の欄を読みやすく・枠選択は必ず終わる**（Mac の #210・#213・#214 と同じ）: Layers を最後に押したとき、Ctrl+C → Ctrl+V で選んだレイヤーを複製する（複数も 1 手で。元の手前に重ね、Slice も別コピー、複製が選ばれる）。右クリックの「複製」も複数に対応。名前の入力中は普通の文字のコピー。キー一覧にも追加。Layers とフォルダの名前の入力欄は、Light・Dark ともシステムの文字色と背景色にした。Layers・Footage の枠選択は、離す・Esc・右クリック・窓が非アクティブ・ファイルを重ねたとき、必ず終わって枠が消える。選択の計算は枠の下の行が変わったときだけ。
- **Windows: 音は Layer にある映像からだけ・Seat の色**（Mac の #206・#212 と同じ）: この PC の音は、選んだ映像が Seat の Layer にあればそれ、無ければ Layer の最初の映像、Layer が無ければ無音。音声のメニューも Layer にある映像だけ。Screens の行の Seat メニューを緑に、別の Seat を編集中は大きな緑の「Seat B」の札と枠つきの「この PC の Seat に戻る」ボタンを出し、狭いと 2 行に折り返す。
- **保存場所（Mac）:** ファイル ▸ 保存場所 で、アプリ自身のファイル（自動保存のショー・控え・受け取ったショーと映像・練習用の素材）を置くフォルダを選べる。いまの中身は写し、何も消さない。自分で保存したショーのファイルはそのままの場所で、アプリの設定は macOS の標準の場所のまま。起動時にフォルダが無ければ（ディスクが未接続など）、標準の場所を使い、そう知らせる。
- **Windows: 「新規ショー」と「いまのショーをクリア」**（Mac の #209 と同じ）: 上の段（開く・保存・素材をまとめるの隣）と Layers の下にボタン。クリアは Layer・Slice・位置・拡大・四隅・Seat の設定・音を消し、Footage（素材とフォルダ）は残す。Ctrl+Z で戻せ、先に控えを backups に取る。新規ショーは Footage もない空のショー（Screen 1 だけ）を別のファイルに作る。いまのショーは書き込んで控えを取り、そのファイルは変えない。どちらも確認してから行う。
- **Windows: Slice の名前の欄をなくした**（Mac と同じ。Akira さん「Slice は 1 レイヤーに 1 つなので名前は不要」）: Properties の Slice 節から名前の入力欄を外した。保存形式の `name` は古い版と読み合うため残す（画面には出さない）。
- **Windows: 画面の「Cut」を「Slice」に**（Mac の #196 と同じ）: Properties の節、編集窓、ヒント、プレビューのパスのボタン、メッシュのスイッチ、削除の確認を Slice に直した（日本語の画面でも Slice）。＋と−のヒントは「このレイヤーだけの Slice」と言うようにした。保存形式のキー（`cut`）は変えない。
- **Windows: Slice（Cut）はレイヤーが持つ**（Mac の #196 と同じ）: Cut を映像ではなくレイヤーの `cut` に持つ。レイヤーごとに別々に編集・削除でき、複製は新しい番号でコピー、映像の差し替えでは残り、レイヤーを消すと一緒に消え、Footage から足したレイヤーは Slice なしで始まる。古いショーは開くときに、Cut を使っていたレイヤーごとにコピーを写し、映像側の一覧と `cutID` を消す（見た目は変わらない）。古い形のままのショーも今まで通り再生する。Footage は Slice に関係なく同じファイル 1 項目になった。画面の呼び名はまだ Cut（次の変更で Slice にする）。
- **Mac: Slice の名前の入力欄をなくした**（Akira さん 2026-12-05。Slice はレイヤーに 1 つだけなので名前は要らない）: Properties の Slice 節は「Slice」の行（＋/－）と、数字・形だけ。保存形式の `name` は古い版と読み合うため「Slice」固定で残るが、画面には出ない。 The Slice name field is gone (a layer has only one Slice); the saved `name` key stays for older versions but is never shown.
- **Mac: ファイル ▸ 新規ショー…／いまのショーをクリア…、Layers の下のボタン（消しゴム＝クリア、書類＋＝新規ショー）**（Akira さん 2026-12-05）: クリアは、すべての Layer・Slice・位置・拡大・四隅・Seat の設定・音を消して Footage の素材は残す。⌘Z で戻せる（控えも backups/ に保存）。新規ショーは Footage もない空のショー（⌘Z では戻せないので、いまのショーの控えを backups/ に保存。保存済みのファイルは変えない）。どちらも確認が出る。 File ▸ New Show… / Clear This Show…, and buttons under Layers (eraser = clear, doc+ = new show): Clear removes all layers, Slices, positions, scales, corners, seat settings and sounds but keeps the Footage (⌘Z undoes; a copy goes to backups/); New Show is empty with no Footage (a copy of the current show goes to backups/; ⌘Z cannot undo). Both ask first.
- **Windows: マスターが選んだ Layer もこの PC で選ぶ**（Mac の #197 と同じ）: ビーコンの `se` に Layer の id があれば、Screen に続けてその Layer を選ぶ。新しい値ごとに 1 回だけで、手で選んだ Layer はマスターが次を選ぶまでそのまま。その Screen に無い id は無視する。
- **Mac: この Mac の `kill <PID>`（SIGTERM）では終了の確認を出さずに、普通の終了と同じ手順（ショー・設定の保存）で終わる**（Akira さん 2026-12-05。試験版の入れ替え用）: ⌘Q・メニュー・Q キーの確認は今のまま。ネットワークからは何も受けない。Windows には入れない。 On this Mac, `kill <PID>` (SIGTERM) quits without the confirmation, through the normal quit path so the show and settings are saved; ⌘Q, the menu and Q still ask. Nothing from the network can trigger it.
- **Windows: Cut 編集窓の再生・戻るボタンを位置バーの隣へ**（Mac の #195 と同じ）: この窓だけの再生・停止と最初に戻るボタンを、ツールバーから再生位置のバーの左に移した。
- **Windows: Layers・Footage の空白からドラッグで四角く選ぶ**（Mac の #192 と同じ）: 行の下の空白からドラッグすると枠が出て、触れた行をまとめて選ぶ。Shift か Ctrl を押していれば今の選択に足す。空白のクリックで全部外れるのはそのまま。
- **Windows: Footage は同じファイルを 1 つだけに**（Mac の #194 と同じ）: 取り込みやレイヤーのファイル選びで、同じファイルの項目（Cut なし）があればそれを使い、増やさない。Cut なしで同じファイルが 2 つあるショーは、開くときに 1 つにまとめ、レイヤー・音・ループの参照も付け替える。
- **Mac: 「Cut」を「Slice」と呼ぶことにした（日本語の画面でも Slice）。Slice はレイヤーが持つ**（Akira さん 2026-12-05）。画面の文字・メニュー・ヘルプ・docs を Cut → Slice に直した。保存形式のキー（`cut` など）は互換のため変えない。Slice を映像（Footage）ではなくレイヤーが持つ形にした: レイヤーを消すと Slice も消え、Footage から足したレイヤーは Slice なしで始まり、複製は Slice もコピー、映像を替えても Slice は残る。同じ映像を出すレイヤーの Slice は、それぞれ独立になる。古いショーは開くときに、Slice を使っていたレイヤーごとにコピーを写し、見た目は変わらない。古い版はこの新しい形の Slice を読まず、映像全体を出す。 "Cut" is now called "Slice" on screen (also in the Japanese UI); a Slice belongs to its layer instead of the movie: deleted with the layer, none on a layer added from Footage, copied by Duplicate, kept by Replace Clip. Older shows are converted when opened (each layer that showed a Cut gets its own copy; nothing looks different). Older versions show the whole movie. The JSON keys keep the word `cut`.
- **Windows: Cut 編集窓に再生位置のバー**（Mac の #185 と同じ）: ツールの下に 1 行、位置の秒数（押して打ち、Return で決める）、ドラッグで動かせるバー、映像の長さ。窓だけの再生・最初に戻ると連動し、全体やフォロワーには何も送らない。
- **Mac: Cut 編集窓の再生・最初に戻るボタンを、再生位置バーの左隣へ移した**（Akira さんの依頼。ツールバーの上の段から、バーのすぐ近くへ）。 The Cut editor's play and back-to-start buttons now sit right beside the play-position bar instead of in the toolbar above.
- **Windows: Seat 編集中の色を緑に、マスターが選んだ Screen をこの PC も選ぶ**（Mac の #190・#191 と同じ）: 編集中の札・帯・見出しの札・Preview の枠を緑に（ダーク #4cc97f・文字は濃い緑、ライト #1c7f46・文字は白）、帯の戻るボタンは高さ 24 で縦中央。マスターがこの PC の Seat を見て Screen を選ぶと（ビーコンの `se`）、この PC も同じ Screen を選ぶ。新しい値ごとに 1 回だけで、手で選んだ Screen はマスターが次を選ぶまで変えない。
- **Windows: 編集中の Seat がひと目で分かる**（Mac の #187・#188 と同じ）: Seat が複数のとき、上の行に灰色の「この PC: Seat A」。別の Seat を編集中は橙の「編集中: Seat B」になり、上の行の下に橙の帯「Seat B を編集中」と大きな「Seat A に戻る」、Screens・Preview・Layers・Properties の見出しに「Seat B」の札、Preview に橙の枠。Seat が 1 つなら何も出さない。見ている Seat だけが使う素材は以前から Preview 用に読み込み、誤差の数には入れていない。
- **Windows: 「映像を替える」でレイヤーの Cut も残す**（Mac の #183 と同じ）: 替え先に Cut が無く、ほかのレイヤーも使っていなければその映像に Cut を写す。そうでなければ同じファイルの Footage 項目をもう 1 つ作ってそこへ写し、ほかのレイヤーは変わらない。Cut の無いレイヤーは替え先の Cut を使う（1 映像 1 Cut は保つ）。
- **Mac: Cut 編集窓に再生位置のバーを出した**（Akira さんの依頼）。ツールバーの下に、位置の数字（押して打てる）・バー（ドラッグで動かせる）・映像の長さ。独立再生の再生・最初に戻るボタンと連動し、全体やフォロワーには何も送らない。 The Cut editor has a play-position bar: the time as a number (click and type), a bar to drag and the movie's length; it goes with the window's own play / back buttons and sends nothing to the show or the followers.
- **Mac: 「映像を替える…」でレイヤーの Cut が保たれる**（Akira さん「Cut もプロパティでは？」）。位置・拡大・四隅・メッシュと同じく、替えても Cut はレイヤーに残る。替え先に Cut が無くほかのレイヤーも使っていなければ、その映像に Cut を写す。そうでなければ、同じ映像の項目を Footage にもう 1 つ作ってそこに写す（ほかのレイヤーは変わらない）。Cut の無いレイヤーは、替え先の Cut を使う。 Replace Clip now keeps the layer's Cut like every other property: it is copied onto the new movie when that has none (and nobody else shows it), otherwise onto a copy of the movie's Footage entry; a layer without a Cut takes the new movie's.
- **Mac: Layers 右クリック「映像を替える…」で、そのレイヤーを先に選ぶようにした**。前は選び直さないため、右の Properties には前から選んでいた別のレイヤーの値が出たままで、「プロパティが消えた」ように見えた（位置・拡大・回転・四隅・メッシュ・不透明度は替えても保たれる）。Right-click → "Replace Clip…" now selects that layer first; before, Properties kept showing the previously selected layer, which looked like the properties were lost.
- **Windows: 別の Seat の Screen をここで編集できるようにした**（Mac の #148・#173 と同じ）: Seat が 2 つ以上あると Screens の見出しに「Seat ▾」が出る。別の Seat を選ぶと、その Seat の Screen が一覧とプレビューに出て、レイヤー・プロパティ・Cut・マスクをここで直せる（書き込み先はその Seat）。再生と出力はこの PC の Seat のまま。Display・全画面・Screen の追加・削除・名前変更は自分の Seat のときだけ。「この PC の Seat に戻る」で戻る。
- **Windows: 一覧の空白のクリックで選択を外す・目玉で隠しても選択は残す・右の列を 260 まで狭くできる**（Mac の #176 と同じ）: Layers と Footage の行のない所をクリックすると何も選ばない。目玉でレイヤーを隠しても、そのレイヤーの選択は残る。Properties の列は 260 まで狭くでき、Cut のツールは折り返し、スライダーは縮む（開いたときの幅は 380 のまま）。
- **Mac: 「枠を形にぴったり合わせる」を元に戻せるようにした**（2026-12-05）: Cut 編集窓の切り抜きのアイコンの隣に「枠を映像全体に戻す」ボタン（点線の四角）を足した（右クリックにも同じ項目）。枠が映像全体に戻り、パスは映像の中の同じ場所に残る。枠がもともと全体のときは押せない。
- **Windows: 「映像を替える」で映像名に重ねると小さく無音で再生し、替えてもプロパティはそのまま**（Mac の #168 と同じ）: 一覧の横に重ねた映像が小さく映る。替えるのはソースだけで、位置・大きさ・回転・四隅・メッシュ・不透明度・自分で付けた名前は残る。例外は Cut だけで、新しい映像に Cut が無ければ Cut なしに戻し、一行で知らせる（前は Cut を新しい映像へ写していた）。
- **Windows: Cut の枠を映像全体に戻せるようにした**（Mac の #169 と同じ）: Cut 編集窓の「枠を形にぴったり合わせる」の隣に「枠を映像全体に戻す」（点線の四角）を足し、右クリックにも同じ項目を入れた。枠を 0, 0, 1, 1 に戻し、全パスの点とハンドルは映像の中の同じ場所に残る。枠がすでに全体なら押せない。
- **Windows: Preview の上で Cut のパスを直接直す**（Mac の #167 と同じ）: Preview の下のはさみのボタンで、選んだレイヤーの Cut のパス（閉じた形は白、開いた線は黄）を、位置・回転・四隅・メッシュを通した形で絵の上に出す。点とハンドルをドラッグで動かす（メッシュのときも点がポインタの下に来るよう逆算する）。Shift で複数選ぶ、Delete で選んだ点を消す（閉じたパスは 3 点未満で消える）、線の上をクリックで点を足す。そのほかの押し方はいつもの Preview の操作。新しいパスは Cut の編集窓のペンで描く。
- **Windows: レイヤーを消すと、ほかのレイヤーが使っていない映像の Cut も消える**（Mac と同じ）: キー・右クリック・ボタンのどれで消しても同じ。もう一度 Footage から入れたレイヤーは Cut なし・既定のプロパティで始まる。Ctrl+Z でレイヤーと Cut が一緒に戻る。確認の文にも書いた。
- **Mac: Cut 編集窓のツールバーを、パネルが狭いと 2 段に折り返すようにした**（Akira さんの依頼。アイコンが切れない。パネル幅そのものは Preview のスレッドの担当）。Cut editor's toolbar now wraps onto a second line when the panel is narrow, so no icon is cut off.
- **Mac: Preview の上で Cut のパスを編集できるモードを足した**（2026-12-05）: Preview の下のバーのはさみのボタンで、選んだレイヤーの Cut のパス（閉じた形は白、開いた線は黄）が絵の上に重なって出る。位置・回転・四隅・メッシュに合わせた形で出て、点とハンドルをドラッグで動かせる（メッシュで曲げたレイヤーでも、点が指の位置に来る）。Shift で複数選択、Delete で点を消す。新しいパスを描くのは、これまでどおり Cut の編集窓のペン。モードの中では、線・点・ハンドルの上のクリックだけを受け取り、それ以外は Preview のいつもの操作のまま。
- **Windows: Footage の行からループの青い印を外した**（Mac の #161 と同じ）: ループのアイコンと青い長さは Layers の行だけに出す。Footage の行は普通のグレーの長さ。
- **Mac: レイヤーを消すと、そのレイヤーの Cut も消えるようにした**（2026-12-05）: レイヤーを消したとき（キー・右クリック・＋－ボタンのどれでも）、その映像をほかのレイヤーが使っていなければ、映像に付いていた Cut も一緒に消える。もう一度 Footage から入れたレイヤーは、Cut なし・既定のプロパティで始まる。ほかのレイヤーが使っている映像の Cut は残る。⌘Z でレイヤーと Cut が一緒に戻る。確認の文にも書いた。
- **Windows: Cut のクローズパス（1 つの Cut に複数のパス）**（Mac の #158 と同じ）: ファイルの `open` と `paths` を Mac と同じに読み書きする（パスが 1 つで閉じていれば前と同じ書き方）。切り抜きに使うのは閉じたパスだけで、全部を合わせた形になる（内外の入れ替えも全体に）。開いたパスは線だけ。編集窓ではペンで打つと開いたパス（黄色）になり、最初の点（緑の輪）をクリックすると閉じる。閉じたあとにペンで別の所をクリックすると別のパスを描ける。ほかのパスは細い線で描き、その点か中を押すとそのパスの編集に移る。メニューに「このパスを削除」「パス（形）を全部削除」。「枠を形に合わせる」は閉じたパス全部を囲む。メッシュを形に合わせるのは最初の閉じたパス。
- **Windows: Cut 編集窓のポインタを、乗せただけで変える**（Mac の #158 と同じ）: 複数の点を選んだときの囲みのつまみの上では拡大縮小の矢印（辺は上下か左右、角は斜め）、角の少し外では回転の矢印、手のひらツールでは開いた手（ドラッグ中は握った手）。
- **Windows: 右の Properties 欄を 380 より狭くしない**（Mac の #154 と同じ）: 道具の列より狭くなって左が切れることが無いようにした。
- **Windows: Preview でレイヤーを右クリックするとメニュー、Cut の編集ウィンドウは 50% まで縮小**（2026-12-04、Mac の #152 などと同じ）: 右クリックでそのレイヤーを選び、「プロパティをクリア」（位置・大きさ・回転／四隅／メッシュ／変形すべて）、隠す・見せる、複製、手前へ・奥へ、レイヤーを消す（Footage の映像は残る）。メッシュ編集中のメニューの末尾にも同じ項目。Cut の編集ウィンドウは 50% まで縮小でき、縮小中は絵を窓の中で動かせる。Preview と同じく拡大率の表示（「表示 200 %」。編集窓の見え方だけで、Properties の「大きさ」とは別とホバーで説明）・手のひらツール（ダブルクリックで全体を表示。Preview の手のひらも同じ）・背景の切り替え（Preview と同じ設定）を足し、虫眼鏡の＋−は外した。「枠を形にぴったり合わせる」のアイコンを切り抜きの図にした。CI の自動試験で確認。
- **Mac: Cut 編集窓の複数点の変形で、ポインタの形が変わるようにした**（2026-12-04）: 囲みのつまみの上では拡大縮小の矢印（辺は両矢印、角は斜めの矢印）、角の少し外では回転の矢印、手のひらツールでは開いた手。ドラッグ中だけでなく、乗せただけで変わる（編集窓の上にカーソル領域の透明な層を重ねた）。
- **Mac: Cut 編集窓にクローズパスの考え方を入れた**（2026-12-04）: ペンで点を打つと最初は開いた線（オープンパス、黄色）で、最初の点をクリックすると閉じて形（クローズパス）になる。閉じたあとにペンで別の所をクリックすると別のパスを描ける（1 つの Cut に複数）。切り抜きに使うのはクローズパスだけ（複数は「どれかの中なら見える」）。ほかのパスの点をクリックするとそのパスの編集に移る。右クリックに「このパスを削除」。古いファイルの 1 つの形はクローズ扱い。docs/protocol.md の Cuts に追記。
- **Mac: Cut 編集窓の独立再生のボタンを、再生/停止と「最初に戻す」だけにした**（2026-12-04）: 「全体の再生位置に合わせる」リンクのボタンを外し、この窓の再生を 0 秒に戻すボタンを足した。
- **Mac: Cut 編集窓の拡大率と、Layer の大きさ（Scale）の違いを書いた**（2026-12-04）: Cut 編集窓のズームの表示を「表示 全体 / 表示 200 %」にし、ホバーの説明に「編集窓の見え方だけ。Cut の形や Layers の大きさ（Scale）は変わらない」と書いた。Layers の「大きさ」（Scale）のホバーの説明に、「Screen に映る大きさが変わる。Cut 編集窓の『表示 ％』とは別」と書いた。
- **Mac: Cut の編集ウィンドウに、Preview と同じ「ズーム％」「手のひらツール」「背景色」を足した。虫眼鏡のボタンは外した**（2026-12-04）: 拡大率の表示（全体 / 50〜800 %、ホイールのズームは今までどおり）、手のひらツール（ドラッグで見る所を動かす。ダブルクリックで全体表示）、背景色（黒・白・透明グリッド。Preview と同じ設定）。あわせて、「枠を形にぴったり合わせる」のアイコンを Preview の「全体を表示」と同じ四隅の矢印から、切り抜きの図に変えた（意味が違うのに同じ図だった）。
- **Mac: Cut の編集ウィンドウを 50% まで縮小できるようにした**（2026-12-04）: ホイール・縮小ボタンとも、全体表示（100%）より小さく、50% まで。小さくした絵は窓の中で動かせる（窓の外には出ない）。「表示を全体に戻す」で 100% に戻る。
- **Windows: Footage を「全素材の置き場」にした**（2026-12-04、Mac の #150 と同じ）: 見出しと説明 1 行（取り込み・情報・配布。再生の配置と編集は Layers）、タブのツールチップに本数。Footage の行の右クリックから「この映像の音を出す」「ループの長さをこの映像に合わせる」を外した（Layers には残る）。CI の自動試験で確認。
- **Windows: Layers の目玉を左端の 1 列にそろえた（Mac の #146 と同じ。フォルダの中は名前だけ下げる）・# の欄と番号を隠した・幅のドラッグのちらつきを防いだ**（2026-12-04、Mac の #140・#141 と同じ）: Layers とフォルダの行に番号が出なくなった（並び順は変えていない）。列の線のドラッグは、押した位置からの画面上の移動量で幅を決め、変わらないときは書き直さない。パネルの境界・下の一覧の高さも、変わったときだけ覚える。CI の自動試験で確認（実機でのドラッグはまだ）。
- **別の Seat の Screen をプレビューで見られる（見るだけ。段階 1）**（Akira さんの依頼 2026-12-04、Mac）: Screens の見出しの「Seat A ▾」から別の Seat を選ぶと、その Seat の Screen の一覧がそこに出て、選んだ Screen がプレビューに映る。プレビューの題に「Seat B / Screen 4（見るだけ）」と出る。この段階では編集はできず（何を押しても書き換わらない）、再生はこの Mac の Seat のまま。「この Mac の Seat に戻る」で戻る。レイヤー一覧・Cut の編集は次の段階。まだ手元でビルドしていない（CI で確認）。
- **Windows: Cut の編集ウィンドウの再生・停止を窓の中だけにした（Mac の #149 と同じ。何も送らず、フォロワーでも使える。「最初に戻す」ボタンで 0 秒に戻る（全体の位置に合わせるボタンは外した）。スペースは全体の再生のまま）。ホイールだけで拡大縮小、ホイールを押してドラッグで移動**（2026-12-04、Mac の #144 と同じ）: マウスのホイールはカーソル位置を中心に拡大・縮小。タッチパッドの 2 本指スクロールは移動のまま（Ctrl か Alt を押すと拡大・縮小）。CI の自動試験で確認（実機のマウスではまだ）。
- **Cut の編集ウィンドウの再生・停止を、全体の再生と無関係にした**（Akira さんの依頼 2026-12-04、Mac）: これまでは再生ボタンが全体（マスター）の再生・停止を動かしていた（マスターでないと押せない）。今は、再生・停止はこの窓の中だけで動き、全体の再生やフォロワーの同期には何も送らない。フォロワーでも使える。止めると、その位置で止まる。リンクのボタンを押すと、全体の再生位置に合わせる表示に戻る。スペースキーは今までどおり全体の再生・停止。まだ手元でビルドしていない（CI で確認）。
- **Cut の編集ウィンドウ: マウスのホイールで拡大縮小、ホイールを押し込んでドラッグで移動**（Akira さんの依頼 2026-12-04、Mac）: マウスのホイールを回すだけで、カーソルの位置を中心に拡大縮小（⌥ や ⌘ は不要）。ホイールを押し込んだまま（中ボタン）ドラッグすると見る所が動く。トラックパッドの 2 本指スクロールは今までどおり移動（⌥ か ⌘ を押すと拡大縮小）、⌘＋ドラッグでも移動できる。トラックパッドとマウスは、スクロールの細かさと開始・終了の合図で見分ける。まだ手元でビルドしていない（CI で確認）。Windows は別スレッドで合わせる。
- **Seat Map のリスト⇄アイコン切り替えが効かない不具合を直した**（Akira さんの報告 2026-12-04、Mac）: #101 で上の行に入れた「幅に合わせて切り替える」部品が、右上の表示切り替えボタンの反応を奪っていた疑い。幅を測って決める方式に替えた（見た目は同じ）。まだ手元でビルドしていない（CI で確認）。
- **Cut の編集ウィンドウの拡大縮小が効かない・重い不具合を直した**（Akira さんの報告 2026-12-04、Mac）: ＋/− ボタンは、窓の上にカーソルを一度入れるまで何も起きなかった（窓の大きさを、カーソルが入ったときにしか覚えていなかった）。また拡大すると、拡大した大きさの絵を毎回丸ごと描いていたので、拡大するほど重くなり、カーソルを動かすだけで固まることがあった。描くのは窓の大きさだけにして（ずらして描く）、拡大しても軽くした。さらに、カーソルが編集ウィンドウの上にあるあいだ主スレッドが 100 % になり数十秒止まる原因（Pro の sample で確認）を直した: ホバーの状態を、値が変わっていなくても毎回書き直していたため、画面の作り直し → ホバー更新 → また書き直し、がくり返されていた。変わったときだけ書く。まだ手元でビルドしていない（CI で確認）。
- **Windows: Screen を別の Seat へ移せる**（2026-12-04、Mac の #133 と同じ、マスターのみ）: Screens の一覧で右クリック →「別の Seat へ移す」。レイヤーと調整ごと移り、Ctrl+Z で戻せる。今の Seat には Screen が 1 つは残る。受け取った側の Screen の増減は自動の試験で確かめた（2 台の実機では未確認）。
- **Windows: Layers のフォルダの中の行を、ドラッグして外へ出せる**（2026-12-04、Mac の #132 に合わせた）: フォルダの行の上 3 割ほどに落とすとそのフォルダのすぐ前（外）、一覧の末尾の空き帯に落とすと最背面（フォルダごとも）。青い線が出る。自動の試験で確かめた（実機の画面でのドラッグはまだ）。
- **Windows: Seat を名前ではなく ID で追う。版を 0.2.0 に**（2026-12-04、Mac と同じ）: マスターが Seat の名前を変えても、その Seat のまま（表示の名前だけ変わる）。覚えておく Seat も ID が主（名前は古い版のために残す）。同じフォルダのショーの取り込み（ほかの Seat の変更の併合）も自分の Seat を ID で見分ける。--seat は名前でも ID でもよい。名乗る版は Cargo.toml の版から作る（0.2.0-win。今まで 0.1.0-win のままだった）。実機の 2 台ではまだ確かめていない（自動の試験）。
- **Windows: Cut の形で、複数の点をまとめて拡大縮小・回転できる**（2026-12-04、Mac の #129 に合わせた）: 点を 2 つ以上選ぶと、枠と 8 つのハンドルが出る。ハンドルで拡大縮小（Shift で縦横比を保つ、Alt で中心から）、角のすぐ外側のドラッグで回転（Shift で 15 度刻み）。曲線のハンドルも一緒に変わる。ハンドルに重なる点は、ドラッグせずにクリックすると今まで通り選べる（Shift で追加・解除）。NAKA-MOUSE の画面で枠・拡大縮小・回転を確かめた。
- **Cut の形: 変形の枠のハンドルに重なる点も、クリックで選べる・Shift クリックで外せる**（Mac）: ハンドルが点より先に効くので、重なる点をクリックしても何も起きなかった。ドラッグせずにクリックしたときだけ、その点を選ぶ（Shift で選択に足す・外す）。Windows #134 と同じ動き。まだ手元でビルドしていない（CI で確認）。
- **Screen を別の Seat へ移せる**（Akira さんの依頼 2026-12-04、Mac、マスターのみ）: Screens の一覧で Screen を右クリック →「別の Seat へ移す」→ Seat を選ぶ。レイヤーと調整ごと移り、⌘Z で戻せる。1 台で 5 Screen のショーを作り、3 つを Seat A、2 つを Seat B に分けて配る流れの 2 手順目。元の Seat には Screen が 1 つは残る。まだ手元でビルドしていない（CI で確認）。
- **Cut の形で、複数の点をまとめて拡大縮小・回転できる**（Akira さんの依頼 2026-12-04、Mac）: 点を 2 つ以上選ぶ（⌘A、枠、Shift クリック）と、選んだ点の周りに水色の枠と 8 つの白いハンドルが出る（Illustrator のバウンディングボックス）。ハンドルのドラッグで拡大縮小（Shift で縦横比を保つ、⌥ で中心から）、角のすぐ外側のドラッグで回転（Shift で 15 度刻み）。曲線のハンドルも一緒に変わる。まだ手元でビルドしていない（CI で確認）。Windows は別スレッドで合わせる。
- **Footage のプレビューを片付けるとき、まれにアプリが落ちるのを直した（推測による予防）**（Mac）: Pro の試験で 12/4 20:39 に落ちた記録の主スレッドが、プレビューの再生部品を外す所（`dismantleNSView`）から、SwiftUI の画面計算が入れ子になって止まっていた。再生を止めたあと、部品を外すのを次の回に回した。まだ手元でビルド・再現していない（CI で確認）。
- **レイヤーの右クリックに「メッシュを Cut の形に合わせる」を入れた**（Akira さんの依頼 2026-12-04、Mac）: Layers のレイヤーを右クリック →「複製」の下。チェックが付けばオン（押すたびに切り替え）。Cut が無い・形（3 点以上）が無いときは押せない（すでにオンのときだけは、切るために押せる）。Corner Pin & Mesh の同じスイッチと同じ動き。まだ手元でビルドしていない（CI で確認）。Windows は別スレッドで合わせる。
- **Cut の作成・編集を Layers 側に移した**（Akira さんの決定 2026-12-04、Mac）: Cut は、Layers でレイヤーを選んだときの右の Properties の「Cut」の欄（不透明度のすぐ下）で作る・消す・編集する（数字・形の編集・拡大縮小・再生は今までと同じ）。Footage の詳細から Cuts のタブは外した（Preview と Info の 2 つ）。Cut は映像に 1 つで、その映像を使う全レイヤーに効くのは今までどおり。まだ手元でビルドしていない（CI で確認）。Windows は別スレッドで合わせる。
- **Cut の編集ウィンドウで、拡大縮小・移動・再生ができる**（Akira さんの依頼 2026-12-04、Mac）: 虫眼鏡の「＋」「−」、⌥（または ⌘）＋スクロール、ピンチで拡大縮小（最大 16 倍、カーソルの位置を中心に）。拡大中はスクロール（2 本指）か ⌘＋ドラッグで見る所を動かす。「戻す」ボタンで全体表示に戻る。編集ウィンドウに再生・停止ボタン（スペースキーでも。再生できるのは Master だけ）を付け、再生中は映像が動いて、編集中の形のまま映りを見られる（止めているときも今の位置の絵を出す）。まだ手元でビルドしていない（CI で確認）。
- **Seat Map のリストの見出しの区切りを列の境目に合わせた**（Akira さんの依頼 2026-12-04、Mac）: 見出しの区切り線が文字の幅で止まり、下の行の列とずれていた。見出しを列いっぱいに広げ、区切り線を列の右端に置く。Role などは 1 行のまま（入りきらなければ … で省く）。右端の入れ替え・削除ボタンの列にも見出しの場所を同じ幅で取った。まだ手元でビルドしていない（CI で確認）。
- **Cut の形の点を、Illustrator のように複数選べる**（Akira さんの依頼 2026-12-04）: 矢印ツールで空いた所をドラッグすると、枠で囲んだ点が選ばれる（Shift を押しながらで追加）。点を Shift クリックで追加・解除、⌘A（または右クリック「すべての点を選ぶ」）で全選択。選んだ点は、どれか 1 つをドラッグしてまとめて動かせ（ハンドルごと、枠の外には出ない）、Delete・「−」・右クリックでまとめて消え、角と曲線の切り替えもまとめて効く。形が 3 点以上あるとき、編集を開くと最初から矢印ツール。Mac のみ（Windows に Cut の形の編集が入ったら同じ操作をそろえる）。まだ手元でビルドしていない（CI で確認）。
- **レイヤーにマスク画像があっても、Cut の形が効く**（Akira さんの指摘 2026-12-04）: 今までは、レイヤーに自分のマスク画像（丸いマスク.png など）があると、Cut の形（輪郭）が無視されて Preview にも出力にも映らなかった。Cut の形とマスク画像を両方かけるようにした（形の内側かつマスクの白い所だけ出る）。マスク画像は映像の枠全体にかかり（Cut は枠の一部分を使うので、マスクもその部分に当たる）。Mac のみ（Windows も同じ。Windows スレッドに伝える）。まだ手元でビルドしていない（CI で確認）。
- **Cut の形の中をドラッグして、形ごと動かす**（Akira さんの依頼 2026-12-04）: 形（パス）で囲まれた中をドラッグすると、点とハンドルをまとめて動かす（枠の外には出ない。点・ハンドル・線の上は今まで通り）。ペンツールでも、形の中のクリックは何もしない（点は線の上か形の外で足す）。Mac のみ（Windows に Cut の形の編集が入ったら同じ操作をそろえる）。まだ手元でビルドしていない（CI で確認）。
- **Layers の行で名前を二重に出さない**（Akira さんの依頼 2026-12-04）: Cut の付いたレイヤーの行は、右に「✂ Cut 1」のように Cut の名前を出さず、レイヤーの名前だけにして、Cut があることを「✂」の印だけで示す（印にカーソルを置くと説明）。選んだレイヤーの上の見出しも同じ。Mac のみ（Windows は別スレッドで合わせる）。まだ手元でビルドしていない（CI で確認）。
- **Seat Map が狭い幅で崩れない**（Akira さんの依頼 2026-12-04、Mac）: 上の「Seats / Online / Max error / ＋ Seat」は折り返さず 1 行のまま、入りきらないときは項目名を省いて数字だけ・「＋」だけにする。リストは列名と行を同じ幅で揃え、狭いときは横にスクロールする。Seat 列は名前が先に短くなり、クラウンと ⚠︎ は名前の右に決まった位置で残る。まだ手元でビルドしていない（CI で確認）。
- **一覧・表の列幅をドラッグで変えられる（共通の部品）**（Akira さんの依頼 2026-12-04、Mac）: 列名の右の区切り線にカーソルを置くと左右矢印になり、ドラッグで幅を変え、ダブルクリックで自動の幅に戻る。幅は Mac に保存され、再起動後も残る。Seat Map のリスト（#81）と同じ部品を、Layers と Footage の Name / Duration の境目、Setup の Connected Macs の表（名前・Seat・ずれ・版）にも使った。Debug の行と Screens の一覧には列名が無いので対象外。まだ手元でビルドしていない（CI で確認）。Windows は Windows スレッドへ連絡。
- **Windows: Footage を新しいレイヤーに出す、# のフォルダ連番、ループ行の青**（2026-12-04、Mac の #122・#125・#128 に合わせた）: Footage の右クリックに「新しいレイヤーに出す」（複数なら「選んだ N 本を…」、1 回の元に戻すで消える）。Layers の + は Footage で選んでいる映像を使う。# はフォルダも数え、中は 1.1、1.2、…。ループを合わせた映像の長さは、ループ印と同じ青で、選択行でも同じ色。NAKA-MOUSE の画面で確かめた（複数の選択は自動の試験だけ）。
- **Windows: Seat Map が狭い幅で崩れない**（2026-12-04、Mac の #101 に合わせた）: 上の数字の行は 1 行のまま（狭いときは項目名を省き、「＋」だけ。もっと狭いと横にスクロール）。タブ名は縦に並ばず「…」で切れる。一覧の Seat の列を狭くすると名前が先に短くなり、王冠と ⚠ は残る。札の中の行も 1 行で「…」。NAKA-MOUSE の画面で確かめた。
- **Cut を作る・消す・替えても、レイヤーの四隅合わせとメッシュを残す**（Akira さんの依頼 2026-12-04、Mac は #100、Windows も同じ）: 映像の差し替えで Cut が変わるときも残る。確認の窓は出ない。「メッシュを Cut の形に合わせる」がオンのレイヤーは、これまでどおり新しい形で自動で作り直す。
- **Windows: Layers の行で名前を二重に出さない**（2026-12-04、Mac の #103 に合わせた）: Cut の付いたレイヤーの行は ✂ の印だけにした（乗せると説明が出る）。Properties の見出しにも「✂」だけを付ける。
- **Windows: Cut の形の編集を Mac にそろえた**（2026-12-04）: 中のドラッグで形ごと移動。枠・Shift・Ctrl+A で点を複数選び、まとめて移動・削除・角と曲線の切り替え。線の上のクリックで点を足し、ペンで点をクリックすると消える。
- **Windows: マスク画像があっても Cut の形が効く**（2026-12-04）: 両方をかける。マスク画像は映像の枠全体に合わせる（Mac の #105 と同じ）。
- **Windows: Seat の切り替えが捨てられないように**（2026-12-04）: ファイルの窓や読み込みの最中の ⇄ は、終わってから当てる。マスターのショーが届いたあとは、割り当てられた Seat にもう一度合わせる。手元のショーの読み直しが、届いたショーを上書きしない。
- **Windows: Cut の形の右クリックのメニューと「線に点を足す」ボタン**（2026-12-04）: 項目と文言は Mac と同じ。
- **Windows: Cut の作成・編集を Layers 側に移し、編集で再生・拡大・移動**（2026-12-04）: Properties の「Cut」の欄（不透明度のすぐ下）で作る・消す・編集する。映像の詳細は Preview と Info の 2 つ。レイヤーの右クリックと四隅・曲面の欄に「メッシュを Cut の形に合わせる」（Mac の #121・#123・#124 と同じ。Windows の拡大は Ctrl か Alt＋スクロール、移動は Ctrl＋ドラッグ）。
- **Windows: 一覧で続けて Delete、# の列は選択しない**（2026-12-04）: Layers で Delete で消した直後に選ばれた行を、押し直さずに続けて Delete・↑↓ で操作できる。確かめの窓で「やめる」と選択はそのまま。# の数字の列を押しても行は選ばれない（Mac の #119・#120 と同じ）。
- **Windows: 手前へ・奥へでフォルダがばらけない**（2026-12-04）: フォルダの端のレイヤーは矢印では外へ出ず、隣のフォルダは全体を飛び越す（Mac の #98 と同じ）。
- **Windows: Shift か Alt + 角の点で全体を拡大・縮小**（2026-12-04）: 縦横比を保って中心から（Mac の ⇧ / ⌥ と同じ）。プレビューと Screen の窓の両方。NAKA-MOUSE の画面で確かめた。
- **Windows: Layers のフォルダ**（2026-12-04）: 開閉は矢印だけ。行を押すと選べて、Delete でフォルダだけ消える（レイヤーは残る）。行のドラッグで中のレイヤーごと移動。レイヤーを落とした行のフォルダに入る・出る（Mac と同じ）。右クリックのいちばん上に「フォルダから出す」。NAKA-MOUSE の画面で確かめた。
- **Windows: Layers は並べ替えず、行のどこでもドラッグ**（2026-12-04）: 見出し（# / Name / Duration）での並べ替えと行頭の ≡ をやめた（Mac と同じ）。
- **Windows: 「ループの長さをこの映像に合わせる」が入り切りの切り替えに**（Mac の #88 に合わせた）: オンのときはメニューにチェック、Layers と Footage の Duration が水色の太字。もう一度押すと外れる（長さはそのまま。外すのはマスターでなくてもできる、Mac の #96）。その映像を使う最後のレイヤーを消しても外れる。
- **Windows: Cut は 1 つの映像に 1 つだけ**（Mac の #87 に合わせた）: Cut は「＋で作る／−で消す」になり、作るとその映像を使うレイヤーすべてにすぐ出る（Cut の一覧・「新しいレイヤーに出す」・レイヤーごとの Cut 選びは無くした）。Cut の付いたレイヤーを複製すると、映像の項目と Cut がコピーされ、別々に編集できる。映像を替えると新しい映像の Cut を使う（新しい映像に Cut が無く、ほかのレイヤーも使っていなければ、元の Cut をコピー）。複数の Cut がある古いショーは、見た目を変えずに分けて読み込む。
- **Windows: 一覧と表の列幅をドラッグで変える**（2026-12-04）: Layers・Footage の Name と Duration の境目、Setup の Connected Machines の表、Seat Map。ダブルクリックで自動の幅。幅は覚える。NAKA-MOUSE の画面で確かめた。
- **Windows: 既定で取った Seat は覚えない**（2026-12-04）: ping に sc（Seat を選んだか）を載せる。選んだとき・マスターに動かされたとき・--seat の指定だけ覚える。ループバックの試験用ビーコンで確かめた。Mac のマスターとはまだ確かめていない。
- **Windows: タブの並べ替えと Cuts タブ**（2026-12-04）: ドラッグ中はつかむ手のカーソルと青い縦線。映像の詳細の Cuts は、下の別の節ではなく Cuts タブの中に出る（Windows でも Cut を作れる）。選んだタブは覚える。NAKA-MOUSE の画面で確かめた。
- **Seat を選んでいない機器は、すでに誰かがいる Seat に入らない**（Akira さんの依頼 2026-12-04、Mac・iOS。Windows は Windows スレッドが追って対応）: 1 つの Seat には 1 台が基本。初めて参加して Seat を一度も選んでいない機器（最初の Seat を既定で取っただけのもの）が、すでに別の機器のいる Seat に入っていたら、マスターが空いている最初の Seat（A が埋まっていれば B）に入れる。Seat を自分で選んで覚えている機器、`--seat` で指定した機器は動かさない（予備機を同じ Seat に置きたいときは、自分でその Seat を選べばよい）。全部の Seat が埋まっているときは動かさない。機器は ping の `sc`（Seat を選んだか）で伝え、マスターが `sa`（#84）で動かす。まだ手元でビルドしていない（CI で確認）。
- **メッシュを Cut の形に合わせるとき、凹みが深すぎる形には警告を出す**（Akira さんの質問 2026-12-04）: 凹みと細い突起のある多角形（Akira さんの 8 点の形）は、点が輪郭に沿う（試算で外に出る点・折れるセルは 0）。U 字・C 字のように凹みが深い形は、4 辺の格子では覆いきれず、内側の点が輪郭の外に出たりセルが折れたりする（試算: 8×8 で 49 点中 15 点）ので、Corner Pin & Mesh に橙の警告を出す。Mac のみ。まだ手元でビルドしていない（CI で確認）。
- **タブを横ドラッグで入れ替えるとき、手のひらのカーソルと、入る位置の縦ライン**（Akira さんの依頼 2026-12-04、Mac）: タブの名前をドラッグしている間、マウスカーソルがつかんでいる手になり、離したら入る位置（入る先のタブの左端、いちばん右なら最後のタブの右端）に縦のラインが出る。入れ替えられるすべてのタブ（下の Screens / Seat Map / Debug、左、Preview / Info / Cuts、右の Properties など）に同じ部品が効く。まだ手元でビルドしていない（CI で確認）。Windows は Windows スレッドへ連絡。
- **Cut は 1 つの映像に 1 つだけ。作るとその映像を使うレイヤーにすぐ反映**（Akira さんの決定 2026-12-04。12/3 の「1 つの映像に複数の Cut」を置き換える）: 映像の Cuts タブは「＋で Cut を作る」だけになり（Cut の一覧・「新しいレイヤーに出す」・レイヤーごとの Cut 選びは無くした）、作った Cut はその映像を使うすべてのレイヤーに出る（最初は枠全体なので何も動かない。長方形・形を編集するとすぐ映る）。別の形が欲しいときは、レイヤーを複製する（右クリック → 複製）: Cut の付いたレイヤーは、映像の項目（同じファイル）と Cut ごとコピーされ、別々に編集できる。映像を替えると、そのレイヤーは新しい映像の Cut を使う（新しい映像に Cut が無く、ほかのレイヤーも使っていなければ、元の Cut をコピーして形を残す）。古いショー（1 つの映像に複数の Cut）を開くと、最初の Cut は映像に残り、別の Cut を使っていたレイヤーと、映像全体を出していたレイヤーは、それぞれ映像の項目のコピー（同じファイル）に移るので見た目は変わらない（どのレイヤーも使っていない Cut は消える）。Mac のみ（Windows は別スレッドで合わせる）。まだ手元でビルドしていない（CI で確認）。
- **Cut の形（パス）の途中に点を足す・ペンで点を消す**（Akira さんの依頼 2026-12-04）: 形の線の上にカーソルを置くと緑の「＋」が出て、クリックするとそこに点が増える（曲線は見た目を変えずに分割される。矢印・ペンのどちらでも。足した点はそのままドラッグで動かせる）。線の上で右クリック →「ここに点を追加」、上の「＋」ボタン（点を選んでいればその次の線の真ん中に足す）でも足せる。ペンツールでは、点にカーソルを置くと赤い「−」が出て、クリックするとその点が消える（動かしたいときはドラッグ、または矢印ツール）。3 点未満になると形は消える（⌘Z で戻せる）。Mac のみ（Windows に Cut の形の編集が入ったら同じ操作をそろえる）。まだ手元でビルドしていない（CI で確認）。
- **選んだ映像の詳細を Preview / Info / Cuts の 3 つのタブに分けた**（Akira さんの依頼 2026-12-04: 縦に長いため）: Footage でも Layers の下でも、映像の詳細は、Preview（プレビューと再生・Size・音・Finder で開く）、Info（大きさ・コマ数・長さなど、ファイルの場所）、Cuts（Cut の一覧と X/Y/W/H・黒い窓・形の編集）のタブになった。Mac は、ほかのタブと同じ部品で、タブ名を横ドラッグして並べ替えできる（Mac ごとに記憶）。Windows は 3 つのタブに分けた（Cuts は Cut の作り方の案内。Windows に Cut の編集は無い）。Windows のタブの並べ替えは、別の変更（Screens をタブへ）が入ったあとに足す。Mac・Windows ともまだ手元でビルドしていない（実機で確認が要る）。
- **Windows: Seat Map の一覧の列幅を変えられる**（2026-12-04）: 見出しの右の線をドラッグする。ダブルクリックで自動の幅に戻る。幅は覚える。
- **Windows: マスターの指定で Seat が切り替わる**（2026-12-04）: Mac のマスターの Seat Map から、この PC の Seat を変えられる（ビーコンの sa）。NAKA-MOUSE で試験用のビーコンを送って確かめた。Mac のマスターとはまだ確かめていない。
- **Windows: 「ネットワークに届かない」の直し方を書き直した**（2026-12-04）: Windows セキュリティの画面の名前（Microsoft のサポートの表記）と、ほかのソフトがファイアウォールの PC の案内。
- **Windows: 2 つ目を起動すると、動いている窓が前に出る**（2026-12-04）: これまでは「すでに起動しています」と出すだけだった。Mac と同じく、動いている SyncPlayer の窓を前に出して（最小化していれば戻して）、2 つ目は終わる。NAKA-MOUSE で試験用の 2 つで確かめた。
- **Windows: 中央が狭いときに、帯が切れる・見出しが重なるのを直した**（2026-12-04）: プレビューの下の帯が 2 段になると 2 段目が下の欄に隠れた。Seat Map の見出しは「＋ Seat」が数字に重なった。
- **Windows: タブを押しても切り替わらない不具合を直した**（2026-12-04）: タブの並べ替えを入れてから（#75）、左・右・下のどのタブも、押しても開かなかった（ドラッグの当たりが押す操作を取っていた）。押すと開き、ドラッグで並べ替えられる。
- **Windows: 形に合わせたメッシュを、Windows の編集でも作り直す**（Akira さんの依頼 2026-12-04）: Mac が保存した `meshFit` の再生は PR #80 のまま（NAKA-MOUSE の画面で確かめた）。Windows で Cut の形・レイヤーの Cut・メッシュの数を変えたときは、Mac と同じ計算で `meshFit` を作り直す（作り直さないと古い形のまま残る）。オン・オフの画面は Windows には無い。
- **Windows がマスターのときも素材を配る**（Akira さんの依頼 2026-12-04）: Windows のマスターも、開いているショーの映像とマスク画像を 47802 番で配る（`GET /footage` と `GET /footage/<名前>`。約束は docs/protocol.md の「Footage sharing」で、変えていない）。足りない素材のあるフォロワー（Windows・Mac）は Windows のマスターから取れる。NAKA-MOUSE の 1 台でマスターとフォロワーを動かして確かめた。Mac のフォロワーとはまだ確かめていない。
- **マスターの Seat Map から、ほかの機器の Seat を変える**（Akira さんの依頼 2026-12-04、Mac・iOS。Windows は Windows スレッドが追って対応）: Seat Map の機器の行（リスト・札・Seat の無い機器）の ⇄ を押して Seat を選ぶと、その機器が自分でその Seat に切り替わる（マスターがビーコンで伝える。1〜2 秒）。これまでは各機器で Seat を選ぶしかなく、マスターの ⇄ は「この Mac」用だった。Pi の箱は Seat を持たないので対象外。選んだあとで機器の手元で Seat を変えたら、その選びが残る（マスターの指定は同じ値では繰り返さない）。まだ手元でビルドしていない（CI で確認）。
- **Windows: 警告をクリックすると、何が起きたかと直し方を出す**（Akira さんの依頼 2026-12-04）: Seat Map の橙の警告（「missing mask …」「missing movie …」「版がちがう」「同じ Seat に 2 台」など）と Footage の「⚠ 開けない」を押すと、何が起きたか・直し方（1 クリックずつ）の小さな窓が出る。ほかの警告が出ている機器でも、同じ Seat に 2 台あるときは Seat 名の横に ⚠ が付く。Mac は PR #73 で対応済み。まだ手元でビルドしていない（CI のビルドで確認）。
- **Seat Map のリスト: 列の幅を変えられる／同じ Seat の警告が隠れない**（Akira さんの依頼 2026-12-04、Mac）: 見出し（Seat / 機器 / 種類 / Role / Error / Version / Screens）の境目を横にドラッグすると、その列の幅を変えられる。ダブルクリックで自動の幅に戻る。幅は Mac に残る。また、ほかの警告（マスクが読めない等）が出ている機器でも、同じ Seat に 2 台あるときは Seat 名の横に ⚠︎ が付き、押すと説明が出る。Windows の「missing mask / missing movie」の警告も、押すと直し方が出る。まだ手元でビルドしていない（CI で確認）。
- **メッシュを Cut の形に合わせるスイッチ（レイヤーごと）**（Akira さんの依頼 2026-12-04）: Corner Pin & Mesh の「メッシュを Cut の形に合わせる」をオンにすると、メッシュの点が Cut の形（輪郭）に沿って並び直す。複雑な形に切り抜いたレイヤーを、その形のままメッシュで変形できる。オフで普通の格子に戻る（動かした点はオン・オフで消える）。形のない Cut・内外を入れ替えた Cut・3 点未満では使えない。Mac が輪郭から点の位置を計算して保存し、Windows はその保存値で再生する（Windows 側に編集 UI はまだ無い）。まだ手元でビルドしていない（CI と実機で確認が要る）。
- **Windows: Screens をプレビュー下のタブに移し、タブを横ドラッグで並べ替え**（Akira さんの依頼 2026-12-04）: 左の列の「Screens」を下の「Screens / Debug」のタブに移した（左の列のタブは「Layers / Footage」）。タブの名前を横にドラッグすると順番を入れ替えられる（左・右・下のタブ。順番は PC ごとに残る）。Windows では Seat Map は別の窓のままなので、下のタブには入れていない。まだ手元でビルドしていない（CI のビルドで確認）。
- **Cut の形（パス）と頂点を消す操作を増やした**（Akira さんの依頼 2026-12-04）: Footage の Cut の形の編集で、(1) 頂点をクリックで選び、Delete（または Backspace）キーで消せる（レイヤーや映像の行を消す Delete より先に効くのは、形の編集欄を最後にクリックしたときだけ）。(2) 黒い窓の上で右クリックすると、「この頂点を削除」「この頂点を角と曲線で切り替える」「パス（形）を全部削除」「内と外を入れ替える」が出る（頂点の上で右クリックしたときだけ、頂点の項目が使える）。(3) 上のアイコン「選んだ点を消す」「形を消して長方形に戻す」の説明に Delete キーと ⌘Z を書いた。3 点の形から 1 点消すと形は消えて長方形に戻り、知らせが出る（⌘Z で戻せるので確認は出さない）。Windows には Cut の形の編集がまだ無いので Mac だけ。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **警告をクリックすると、何が起きたかと直し方を出す**（Akira さんの依頼 2026-12-04）: Seat Map の Version 欄などに出る橙の警告（「マスクが読めない」「映像が開けない」「版がちがう」「ネットワークに届かない」「同じ Seat に 2 台」など）をクリックすると、何が起きたか・直し方（1 クリックずつ）の小さな窓が出る。上の帯の橙の状態表示、Footage の「⚠︎ 開けない」、Mask の「⚠︎ 読めない」、Checks の「ネットワークに届かない」も同じ。他の Mac から届いた警告も同じ仕組みで説明する。Mac のみ（Windows は次の PR）。まだ手元でビルドしていない（CI で確認）。
- **Screens をプレビュー下のタブに移し、タブを横ドラッグで並べ替え**（Akira さんの依頼 2026-12-04）: 左の列の「Screens」（Screen 一覧・＋/−・Display・全画面にする）を、プレビュー下の「Screens / Seat Map / Debug」のタブにまとめた（左の列のタブは「Layers / Footage」）。タブの名前を横にドラッグすると順番を入れ替えられる（下のタブ・左のタブ・右の Properties などで、順番は Mac ごとに残る。ライト/ダークなどの小さな選択は対象外）。Mac のみ（Windows は次）。まだ手元でビルドしていない（CI のビルドで確認）。
- **Cut の付いたレイヤーの映像を替えても Cut を残す**（Akira さんの依頼 2026-12-04）: Layers の右クリック「映像を替える」（一覧から選ぶ・ファイルから選ぶ。ドロップも同じ）で、Cut の付いたレイヤーの映像を替えても、Cut（名前・長方形・形・内外の入れ替え）は消えない。Cut は映像の持ち物なので、新しい映像に同じ Cut のコピーが作られ、レイヤーはそれを使う（新しい映像に同じ Cut がすでにあれば、それを使う）。長方形と形は映像の大きさに対する割合なので、縦横比の違う映像でも同じ位置に当たる。Mac と Windows の両方。四隅やメッシュを動かしていたレイヤーは、その動かした状態のまま。Mac・Windows ともまだ手元でビルドしていない（実機で確認が要る）。
- **Seat Map: Seat を言っていない機器は Seat A に入れず「Seat 未選択」として別に出す**（2026-12-03）: 今までは、Seat が 1 つだけのショーで Seat を言わないフォロワー（Pi の箱や古い版）を、その Seat にいるものとして数えていた（Pro と Pi が同じ Seat A に重なって見えた）。Mac・Windows。
- **Seat Map: 同じ Seat に 2 台あるときの警告の文言**（2026-12-03）: 「同じ Seat に 2 台（予備機なら問題なし）」に変えた（警告するだけで、選べなくはしない。Mac・Windows）。
- **Seat Map のリスト: 選んだ行の帯の上下の隙間もなくす**（2026-12-03）: 背の低い列（文字だけの列）も行の高さまで同じ色で塗る（⇄・ゴミ箱のある行で、列ごとに四角が残っていた）。
- **Cut の枠を形にぴったり合わせるボタン**（Akira さんの報告 2026-12-03「Cut の形にメッシュが合わない」）: 形（多角形・ベジェ）を描いた Cut でも、レイヤーの枠・四隅・メッシュは Cut の長方形にかかるため、形が小さいと格子だけ画面いっぱいに出ていた。Cut の形の編集欄に「枠を形にぴったり合わせる」ボタンを足した。押すと Cut の長方形を形（曲線を含む）の外接の長方形まで縮め、形は映像の同じ場所に残る。そのレイヤーは新しい枠に合わせて表示され、四隅とメッシュも形に重なる。逆転（内外入れ替え）した形では使えない。四隅を動かしたレイヤーはその四隅のまま（Cut を選び直すと戻る）。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **Seat Map のリスト: 選んだ行の色を 1 本の帯につなげる**（2026-12-03）: 列の間の隙間をなくし、行の右端の ⇄・ゴミ箱の下まで同じ色で塗る。
- **レイヤーの Cut を変えたら、四隅とメッシュを新しい絵の枠に合わせ直す**（Akira さんの提案 2026-12-03）: 今までは前の絵の四隅・メッシュが残り、小さな Cut の絵の上に画面いっぱいの格子が出ていた。Cut を選ぶ・外すと、そのレイヤーの四隅とメッシュを初期（絵の枠ぴったり）に戻す。位置・大きさ・回転は変えない。メッシュの枠は Cut の外接の長方形（多角形の外形には沿わせない: メッシュは長方形の絵を曲げる仕組みで、外形は切り抜きだけのため）。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **選んだ行の文字が見えない所を直す**（Akira さんの報告 2026-12-03）: Layers・Footage の選んだ行（オレンジ地）で、「✂ Cut の名前」がオレンジ文字で地に溶けていた。選んだ行では行と同じ明るい文字色にする。同じく灰色だった、名前を付けたレイヤーの映像名と長さの表示も、選んだ行では同じ色にする。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **Cut の見分けやすさ**（Akira さんの報告 2026-12-03「Cut で変わってなくないか」）: Layers の行に、Cut を使っているレイヤーは「✂ Cut の名前」を出す。新しい Cut は、映像の左上・右上・左下・右下の 4 分の 1 から順に始まる（以前は全部まん中で、Cut 1 と Cut 2 が同じ絵になっていた）。グラデーションのように場所で絵が変わらない映像は、どこを切っても同じに見える。試すときは、番号入りのように場所ごとに絵が違う映像を使う。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **Cut をレイヤーとして出す入口**（Akira さんの質問 2026-12-03）: Footage の Cuts で、Cut の行をダブルクリック、右クリックの「レイヤーに追加」、または上の「レイヤーを足す」ボタンで、選んでいる Screen の手前に、その Cut のレイヤーが増える（名前は Cut と同じ）。今までは、先にレイヤーを作ってから右クリックで Cut を選ぶしかなかった。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **Seat Map のリストで行を選べる・Seat 名をダブルクリックで変えられる・札と同じ ⇄ とゴミ箱の列**（2026-12-03）: 行をクリックすると強調表示され、Seat 名のダブルクリックでその場で名前を打てる（フォロワーでは名前の変更は効かない）。右クリックのメニューは今までどおり。
- **Seat Map のリスト表示でも右クリックで Seat の操作、王冠は Seat 名の右**（2026-12-03）: 行を右クリックすると、名前・複製・この Mac にする・消すが出る（札と同じメニュー、フォロワーでは編集は灰色）。
- **Seat Map: フォロワーのとき、追加・削除などが効かない理由を窓の上に出す**（2026-12-03）: 今までは知らせが操作の窓にしか出ず、Seat Map では押しても何も起きないように見えた。フォロワーでは追加・複製・名前・削除のボタンを灰色にして押せなくし（「＋」カードは出さない）、Seat Map の上に帯を出して「マスターにする」ボタンで切り替えられる。
- **Seat Map の追加・削除の入口を目立たせる**（Akira さんの決定 2026-12-03）: ヘッダーに文字つきの「＋ Seat」、各カードにゴミ箱を常に出す。フォロワーでも出し、押すと「マスターの Mac で行う」と知らせる（今まではフォロワーでは何も出なかった）。
- **Windows 版も Cut を表示する**（Akira さんの依頼 2026-12-03）: ショーの `cuts` と `cutID` を読み、Cut の部分だけを、多角形・ベジェの形で切り抜いて出す（編集の枠・クリックの当たりも Cut の形で）。Cut を作る・直すのは Mac 版だけ。Windows はまだ手元で動かしていない（CI のビルドとテストで確認）。
- **Cut（1 本の映像の一部分を、別の映像のように使う）**（Akira さんの依頼 2026-12-03、Mac 版のみ。案 B）: Footage で映像を選ぶと「Cuts」。＋で足し、長方形（X・Y・W・H）で切り出し、ペン（クリックで角、ドラッグで曲線）と矢印（点とハンドルを動かす）で多角形・ベジェ曲線の形も描く。画像のマスクは使わない。Layer は Layers の右クリック「Cut」か、選んだレイヤーの上の ✂ で Cut を選ぶ。Cut を直すと使っている全レイヤーに反映。映像のデコードは 1 回のまま。ショーファイルは clip の `cuts` と layer の `cutID` が増える（Cut のない file は今までと同じ）。古い版・Windows・iOS・Pi は Cut を知らず映像全体を出す。Windows 以降は次の PR。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **Seat の追加と切り替えを Seat Map に集める**（Akira さんの決定 2026-12-03、Mac 版）: Seat の追加・複製・名前の変更・削除・「この Mac をこの Seat にする」を Seat Map のカード（⋯ メニュー・右クリック・名前のダブルクリック・末尾の ＋ カード・ヘッダーの ＋）に移した。フォロワーでは「この Mac にする」だけ。操作の窓の上の段は、Seat 札をなくして左端にマスターのスイッチ、その右に「停止中」などの表示、右に Seat Map を開くボタン（⇧⌘M と同じ）。ショーファイルの形は変わらない。Windows 版は次の PR。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **素材の情報欄を閉じる・開く見出しを分かりやすく**（Akira さんの依頼 2026-12-03）: Layers・Footage の下の素材の情報（プレビュー・Size・大きさ/コマ数/長さ…・パス）は v0.3.7 から見出しで閉じられたが、見出しが他の節と違って文字だけに見えた。他の節と同じ帯にして、押すと閉じる・開く（既定は開く、状態は覚える）。Mac はまだ手元でビルドしていない（実機で確認が要る）。Windows は元から同じ見出しで閉じる・開くが効く。

- **Seat ごとの音量と出力先**（Akira さんの決定 2026-12-02）: Seat に `audioVolume`（0〜1、無いときは 1）と `audioDevice`（出力デバイス。無いときはシステムの出力）を足した。Mac は音声欄の横のスライダーと出力先メニュー（`AVPlayer.volume` / `audioOutputDeviceUniqueID`、デバイスは CoreAudio の UID）、Windows は同じ欄のスライダーと出力先の選択（デバイス名）。その PC に無いデバイスを指すショーはシステムの出力で鳴る。iOS は OS が出力先を決めるので対象外。古い版は 2 つの項目を読み飛ばす。Mac はまだ手元でビルドしていない（実機で確認が要る）。
- **別の Seat の Screen を、この Mac の Seat のまま編集できる（段階 2、Layers・プロパティ）**（Akira さんの依頼 2026-12-04、Mac）: Screens の見出しで別の Seat（例 B）を選ぶと、B の Screen のレイヤー一覧・位置・四隅・メッシュ・Cut・マスクなどの編集が、B の中身に書き込まれる。再生とプロジェクターの出力は、この Mac の Seat のまま変わらない。見出しに「編集中」と出る。Display・全画面・Screen の追加と削除は、この Mac の窓に関わるので、自分の Seat を選んでいるときだけ。まだ手元でビルドしていない（CI で確認）。
- **別の Seat を編集中、Footage から足した映像が Master の Preview に出ない不具合を直した**（Akira さんの報告 2026-12-05、Mac）: Master は自分の Seat の映像しか読み込んでいなかったため、B だけが使う映像の絵が Master に無かった。見ている Seat の映像も読み込む（再生の時間や誤差には数えない）。レイヤー追加・Footage の追加・ドラッグの経路を自動テストで固めた（E-1〜E-4）。まだ手元でビルドしていない（CI で確認）。
- **別の Seat を編集中であることをはっきり出す**（Akira さんの依頼 2026-12-05、案 2、Mac）: 上の行（マスターのスイッチの行）に札「編集中: Seat B」（自分の Seat のときは灰色の「この Mac: Seat A」）。編集中は窓の上にオレンジの帯「Seat B を編集中」と大きな「Seat A に戻る」ボタン。Screens・Preview・Layers・Properties の見出しに「Seat B」の札、Preview の枠もオレンジ。自分の Seat に戻ると全部消える。まだ手元でビルドしていない（CI で確認）。
- **マスターが別の Seat の Screen を選ぶと、その Seat の PC でも同じ Screen が選ばれる**（Akira さんの報告 2026-12-05、Mac）: マスターが Seat B を見て Screen 2 を選ぶと、ビーコンの `se`（Seat 名と Screen の id）で B の PC に伝え、B の PC の操作の窓でも Screen 2 が選ばれる。あとから B の PC で手で選んだ Screen は、マスターが次の Screen を選ぶまで変わらない。Windows と iOS は `se` を読まなければ今までどおり（iOS は読まない）。まだ手元でビルドしていない（CI で確認）。
- **Seat を編集中の色を橙から緑に変えた。帯のボタンの上下の余白をそろえた**（Akira さんの提案 2026-12-05、Mac）: 編集中の札・帯・見出しの Seat 札・Preview の枠は緑（警告の橙と区別できる。Light / Dark で別の値、`UIColors.seatEdit` の 1 か所）。帯の「Seat A に戻る」は高さを固定して縦中央に置き、上下の余白が同じになる。まだ手元でビルドしていない（CI で確認）。
- **マスターが別の Seat で選んだ Layer も、その Seat の PC で選ばれる**（Akira さんの依頼 2026-12-05、Mac）: ビーコンの `se` に選んだ Layer の id を足した（3 つ目、なくても動く）。B の PC の Layers 一覧でも同じ行が選ばれる。手で選んだ Layer は、マスターが次を選ぶまで変わらない。まだ手元でビルドしていない（CI で確認）。
- **Mac: 他の Seat を編集中は、音声の入／切・音声のもと・音量・出力先がその Seat に書かれ、その Seat の PC で鳴る**（Akira さんの「音声再生の対象の切り替えが、masterとseatで切り替わらない」。これまでは Master の Mac の Seat だけに効いていた）。
- **Mac: 音は Layer にある映像からだけ鳴る**（Akira さんの依頼 2026-12-05）: 「音声」メニューには、その Seat のどれかの Layer に使われている映像だけが並ぶ（Footage にだけある素材は選べない）。選んだ映像が Layer から無くなったら、残っている Layer の最初の映像に、Layer が無ければ音なしになる。
- **Mac: Screens の行の「Seat B」札と「この Mac の Seat に戻る」を大きくした**（Akira さんの依頼 2026-12-05）: 札は文字 14pt・余白を増やし、戻るは枠つきボタン。パネルが狭いときは 2 行に折り返す。まだ手元でビルドしていない（CI で確認）。
- **Mac: Seat に関わる表示は緑、橙は選択だけ**（Akira さんの指摘 2026-12-05）: Screens の「Seat B ▾」の選択ボタンと「この Mac の Seat に戻る」も緑にした（橙は選択中の行など選択の表示だけ）。
- **Mac: 別の Seat に関わる UI は緑、と決めた**（Akira さん 2026-12-05）: 他の Seat を編集中は、音声の枠と「音声」の字も緑になる。決まりはガイド 4.5 に 1 行。⚠︎ の注意の橙と、選択中の行の橙はそのまま。
- **Mac: Screens 行の「Screens」と Seat のプルダウンを大きくし、Seat 名だけの札は外した**（Akira さん 2026-12-05）: どの Seat かはプルダウン（14pt・緑）で分かる。他の Seat の編集中は「この Mac の Seat に戻る」ボタンだけが下に出る。
- **Mac: Screens 行の戻るボタンを帯と同じ「Seat A に戻る」にそろえた**（Akira さん 2026-12-05）: 帯と Screens 行は 1 つの部品（見た目も同じ）。「この Mac の Seat に戻る」の言い回しはやめた。
- **Mac: Seat Map の ⇄ が Pi の箱（Linux）にも出る**（Akira さんの質問 2026-12-05「box-1 は別シートになる想定」）: マスターが箱に Seat 名を割り当てられる（ビーコンの `sa`、機器名 → Seat 名）。箱側が `sa` を読んで自分の Seat を切り替えるまでは、割り当てても箱は動かない（害はない）。箱には、ほかの機器がいない Seat を先に並べ、ほかの機器がいる Seat には「⚠︎ …（ほかの機器がいる）」を付ける（Akira さん「箱は専用の Seat に」）。Seat を名乗らない箱は、マスターの自動割り振りでも空いている Seat に入る（空きが無ければそのまま）。
- **Mac: Screens 行の Seat 名の隣に、その Seat の機器名を出す**（Akira さん 2026-12-05）: 例「Seat A　ProTest, box-1」。いない Seat は「機器なし」。長いときは … で切る。マスターは聞こえている機器、フォロワーはマスターの機器一覧から。上の段の「この Mac: Seat A」の札は「Screens: Seat A ▾」のプルダウンになり、Screens タブと同じく、どの Seat の Screens を見て直すかをここから選べる（再生はこの Mac の Seat のまま）。
- **Mac: 1 画面用の機器（Pi の箱・iOS）が映す Screen を、マスターが選べる**（Akira さんの方針 2026-12-05）: ping の新しい項目 `screens: 1`（1 画面用）と、ビーコンの新しい項目 `ss`（機器名 → Screen の id）を足した（なくても今までどおり動く）。Seat Map の機器の行に「1 画面用」の札と Screen のプルダウン（選ぶとすぐ切り替わる、ほかの Screen は映さない）、Screens タブの Screen の行には、それを映している機器の札が出る。Seat を変えるとその Seat の最初の Screen に戻る。箱と iOS 側の対応はそれぞれのスレッド。
- **Mac: Seat Map の「1 画面用」の札と Screen のプルダウンを、機器名の下の段に出す**（Pro の実機で、一覧の列が狭いと札が潰れて機器名も切れた）: 札は幅を取り、機器名は 1 段目いっぱいに出る。「ほかの Screen は映さない」の注意はカードだけ。まだ手元でビルドしていない（CI で確認）。
- **Mac: フォロワーの Seat Map に、マスターから一覧が来ないときもマスターを出す**（Akira さん 2026-12-05「自身が master でなくても、ネットワーク上で認識できるものは出していい」）: マスターの機器一覧（GET /devices）が来ないときは、この Mac に加えて、ビーコンで分かるマスター（名前・版）の行を出す。ほかのフォロワーはマスターにだけ ping を送るので、一覧が来ない間は見えない。まだ手元でビルドしていない（CI で確認）。
- **Mac: フォロワーの Seat Map に、ネットワークで聞こえる機器を出す（存在の放送）**（Akira さんの決定 2026-12-05「全デバイスを出す」）: フォロワーは 2 秒おきに自分の名前・版・Seat などを `h` メッセージでビーコンのポートへ放送し、ほかのフォロワーはそれを聞いて一覧に出す（6 秒聞こえなければ外す）。マスターが機器一覧を出さないとき（古い版・まだ届かない）の代わりで、一覧があればそちらを使う。古い版は `h` を無視するので影響しない。iPhone・iPad は放送できないので、マスターの一覧に出る。仕様は docs/protocol.md の Presence。まだ手元でビルドしていない（CI で確認）。
- **Mac: Seat のプルダウンに、その Seat の機器名も出す**（Akira さん 2026-12-05「Seat 名だけではデバイスがわからない」）: 「Seat「B」— NAKA-MOUSE, box-1」、機器がいない Seat は「（空き）」。Screens タブと上の段の Seat のプルダウン、Screen を別の Seat へ移すメニュー、Seat Map の割り当て（⇄）で同じ表示にそろえた。

## v0.3.9（2026-12-02）

マスターがショー・全台の一覧・素材を配る版と、操作の窓の見た目の変更。同期でつなぐ Mac は全台を同じ版にする（Windows 版は 0.2.0、iOS は 0.2.2）。フォロワーが別のマスターに乗り換えるまでの無音時間は 5 秒（約束の更新、Mac・Windows・iOS とも入っている）。素材を取りに行く側（Mac・Windows のフォロワー）はまだ無い。

- **マスターが素材を配る**（Akira さんの決定 2026-12-02。まず配る側だけ）: マスターが開いているショーの映像とマスク画像を、同じ 47802 番で配る。`GET /footage` で一覧（名前・大きさ・SHA-256）、`GET /footage/<名前>` で 1 本（`Range` 対応、HEAD も可）。SHA-256 はマスターが裏でゆっくり計算する（終わるまで一覧に出ない）。同時に取れるのは 4 本まで（超えると 503）。ショーにある名前だけを配り、パスやフォルダの一覧は出さない。フォロワー側（Pi の箱が先、Mac は次）は `.part` に落として SHA-256 を確かめてから本名にする。約束は docs/protocol.md の「Footage sharing」。
- **フォロワーの Mac が素材を取りに行く**（同 2026-12-02）: マスターから受け取ったショーの映像・マスクのうち、足りないものを自動で取る（`GET /footage` の一覧と見比べ、`.part` に落として SHA-256 を確かめてから本名に。途切れたら続きから）。ある名前でも中身（大きさか SHA-256）がちがえばマスターのものに入れ替える（ループの頭で。止まっているときはすぐ）。取っている間は状態に「素材を取得中: 名前 45%」。マスターの SHA-256 計算が終わるまで待つ。

- **マスターがショーをフォロワーへ配る**（Akira さんの決定 2026-12-01）: マスターが開いているショー（Seat・Screen・レイヤー。映像は含まない）を、フォロワーの Mac が自動で受け取って使う。マスターで足した Seat が、ファイルを配らなくても全台に出る。マスターは 47802 番（TCP、読むだけ、1 MB まで）で配り、ビーコンの `sh` で知らせる。フォロワーはショーが変わるたびに取り直し、映像・マスクはファイル名で、自分のショーの置き場所から探す（見つからない映像は状態に「素材がない: 名前」）。この Mac のショーのファイルは書き換えず、受け取った写しは `received/` に置く。手でほかのショーを開くと、受け取ったショーは使わなくなる。古い版とは共存できる（古い版は `sh` を読み飛ばす）。約束は docs/protocol.md の「Show sharing」。
- **操作の窓の見た目を Blender 寄りに**（Akira さんの決定 2026-12-01。Windows 版で選んだ案 B を Mac にも）: やや明るいグレーの面と、その間の暗いすき間、角の丸いボタン、見出しは角の丸い帯、選んだ行・タブ・入っているスイッチはオレンジ、押して打てる数字は丸い箱の中（青字・点線の下線はやめた）。ライト・ダークとも。配置と操作は今のまま。

- **フォロワーの Mac でも全台が見える**（Akira さんの決定 2026-12-01）: マスターが、名前・Seat・状態・種類（Mac / Windows / iOS）・版の一覧を、各フォロワーに返す。フォロワーの Seat Map と Setup の Connected Macs に、マスターとほかのフォロワーも出る（今まではこの Mac だけ）。マスターは 47802 番（TCP、読むだけ、64 KB まで）の `GET /devices` で返し、ビーコンの `dv` で知らせる。フォロワーは Seat Map か Connected Macs が見えているあいだだけ 2 秒おきに取る。古い版のマスターは一覧を返さないので、そのときは今までどおりこの Mac だけ。約束は docs/protocol.md の「Device list」。

## v0.3.8（2026-11-30）

展示で何台も使うための版（Seat Map、操作の窓を出さない起動）と、一覧の見出し。同期する Mac は全台を同じ版にする。

- **Seat Map**（Akira さんの決定 2026-11-28）: 表示メニュー・⇧⌘M・Setup の Connected Macs のボタンで開く窓。展示の全部の Seat と、入っている機器、ずれ、版を一目で見る（札と一覧）。見るだけの窓。機器の種類を送らない古い版の Windows は「Mac?」と出る。
- **起動したとき操作の窓を出さない**（Akira さんの決定 2026-11-28）: Setup の「起動したとき操作の窓を出さない」を入れた Mac（展示でフォロワーだけをする Mac）は、開くと前回のショーを Seat・全画面のまま開いて追従し、操作の窓も、メニューバーの印も出ない。操作の窓は S で出し入れできる。この設定は Mac ごとに覚え、ショーには入らない。その起動だけなら `--hide-control`。
- **一覧の上に列の名前**（Akira さんの希望 2026-11-26）: Layers の一覧の上に「# ・ Name ・ Duration」、Footage の一覧の上に「Name ・ Duration」。Name か Duration を押すと昇順、もう一度で降順、3 回目で元の順。押した列の横に矢印が出る。変わるのは一覧の表示だけで、Layers の手前・奥は変わらない（# はレイヤーの重なり順のまま。# も押すたびに番号の昇順（1 が上、元の表示）と降順が切り替わる。表示を並べ替えている間はドラッグで入れ替えられない）。下の ⇅ のメニューはなくした（重なり順を変えるのはドラッグと手前へ・奥へ）。
- **Footage のプレビューの大きさを変えられる**（Akira さんの希望 2026-11-30）: プレビューの下の「Size」のスライダー（30〜100 %）。100 % が今までの大きさ、最初は半分の 50 %。数字をクリックで入力、↺ か名前のダブルクリックで 50 % に戻る。Mac ごとに覚える。
- 使い方のページの住所が https://lecture.nakayasu.com/syncplayer/、ダウンロードの住所が github.com/akiranakayasu-eng/SyncPlayer に変わった（リポジトリの改名。古い住所は転送される）。

## v0.3.7（2026-11-26）

ループの変わり目のコマ落ちを減らす版と、操作の窓の小さな直し。

- **ループの変わり目の絵を先に読んでおく**（Akira さんの案 2026-11-26）: 前の周を終えたプレイヤーを、すぐ 0 秒目へ戻して最初のコマを読んでおく（映像ごとに 0〜0.4 秒ずらす。ずらし方はどの Mac でも同じ）。変わり目では読んである絵から始めるだけにする。Pro の 5 分テストで 20 秒ごとに 8〜32 コマ落ちていた所。ログに loop_warm（読んであった）・loop_cold（間に合わなかった）の数。
- **プレビューと詳しい状態の境の線**（Akira さんの指摘 2026-11-26）: ほかの境と同じく、マウスを乗せると青くなり上下の矢印が出る。高さは Mac ごとに覚える（ダブルクリックで元の高さ）。
- **映像の詳しい欄を閉じられる**（Akira さんの希望 2026-11-26）: Footage と Layers の下の欄は、いちばん上の名前の行を押すと閉じる・開く（Mac ごとに覚える）。閉じているあいだはプレビューも止まる。
- 外からの命令 `/reset-counts` も「数を 0 に」と同じく、再生してからのコマ落ちの数を 0 に戻す。

## v0.3.6（2026-11-26）

再生中のコマ落ちを減らした版（Pro で 16 本、素材プレビューを出したまま 5 分のコマ落ちが 4761 から 324 に）。ループの長さを映像に合わせる、長さの表示と並べ替え、再生の時間とコマ落ちの表示。

- **再生中は操作の窓を休ませる**（Akira さんの希望 2026-11-26）: 再生中に操作の窓を 10 秒使っていないと、プレビューを止め（最後の絵のまま「再生中は休んでいます」）、文字の更新を 1 秒に 1 回にする。Screen の映像は止まらない。マウスを動かすかキーで戻る。操作の窓を隠す（S）とすぐ休む。設定（⌘,）の While Playing で 10 秒・1 分・休ませないを選べる（この Mac だけ）。四隅・曲面の編集中は休まない。
- **大事な知らせは上の段にも**: 前の版のショーを開いたときの知らせは、上の状態の行と詳しい状態のいちばん上に出る（Pro での確認で、Screen の文字にしか出ていなかった）。
- **再生中は素材のプレビューを静止画に**: 左下の素材プレイヤーが再生中のコマ落ちの主な原因だった（Pro で 16 本、4 分で 4089 コマ対 2000 コマ、描画の最低 38 fps 対 55 fps）。再生中はプレイヤーを作らず 1 枚の絵を出す。止めるとプレビューできる。
- **ループの長さを映像に合わせる**（Akira さんの希望 2026-11-26）: 上の「位置 / ループ」の時刻の右の ▾ で、いちばん長い映像か、どれか 1 本の映像を選ぶ。レイヤーと素材の右クリックにも「ループの長さをこの映像に合わせる」。合わせた映像は差し替えて長さが変わってもついていく。数字を打つかドラッグすると、その長さに戻る。見出しは「ループ = 映像の名前」。
- **長さの表示と並べ替え**（Akira さんの希望 2026-11-26）: Layers と Footage の行の右に長さ（ループが合わせている映像には ↻）。下の ⇅ で並べ替え。Layers はレイヤー名順・ファイル名順・長さ順（上が手前なので手前・奥も変わる）、Footage は名前順・長さ順。同じものをもう一度選ぶと逆順。⌘Z で戻せる。
- 同じショーかを見る映像の名前の並びを、名前の順にした（Footage を並べ替えても、ほかの Mac に「マスターの映像は…」が出ない）。v0.3.5 以前の Mac と混ぜると、この注意が出ることがある（全台を同じ版にする）。
- **再生の時間とコマ落ちを詳しい状態に**（Akira さんの希望 2026-11-26）: 詳しい状態の 1 行目に「再生 1:23:45  落ちたコマ（再生してから）（直前の 1 分）  描画の最低 fps」。直前の 1 分が 300 を超えると橙で直し方を出す。ログにも played・dropped_since_play・dropped_last_min。止めると 0 から。
- 試験用の起動オプション `--select-clip N`（Footage で N 本目を選んで開く）。

## v0.3.5（2026-11-26）

設定が「素材・レイヤー・Screen」のどれに効くかを整理した版。**前の版で位置・大きさ・回転を変えたショーは見え方が変わる**（開くと知らせが出る。合わせ直す）。アプリの名前に版が入った（前の `SyncPlayer.app` はごみ箱へ）。同期する Mac は全台を同じ版にする。

- **前の版のショーを開いたときの知らせ**（チェック 63）: 位置・大きさ・回転を変えていたレイヤーがあると、その数と合わせ直しの案内を 1 度出す。「ログインしたら開く」を 0.3.4 で入れていた Mac も、0.3.5 を開くと入れ直す。

- **素材のプレビュー**（Akira さんの希望 2026-11-26）: Footage のタブで選んだ映像の絵を出し、その場で再生・一時停止・コマ送り（下の帯をドラッグ）ができる。ショーの時刻やほかの Mac には影響しない。音は既定で切（スピーカーの印で入れる。入れると展示のスピーカーからも出る）。
- **素材の情報は 1 行に 1 つ**: 大きさ・コマ数・長さ・形式・音・ファイルの大きさを、名前と値の 2 列で並べた。
- **選んだレイヤーの素材も下に**（Akira さんの希望 2026-11-26）: Screens のタブで Layers のレイヤーを選ぶと、一覧の下にそのレイヤーの映像の絵・プレイヤー・情報が出る（Footage と同じもの）。
- **ソースの場所を Finder で開く**: 素材の情報の下のフォルダの印、場所の文字を押す、素材とレイヤーの右クリック。場所の文字に乗せるとフルパスが出る。
- **選んだレイヤーの枠**（Akira さんの希望 2026-11-26）: プレビューで、選んだレイヤーの縁（位置・大きさ・回転・切り取り・四隅・メッシュのあとの、実際に絵が出ている縁）を水色の線と角の小さな四角で出す。B キーかプレビューの下の帯の点線の四角で出す／消す（既定は出す、この Mac に覚える）。プロジェクターには出ない。
- **「出力」を「Screen」に**（Akira さんの決定 2026-11-26）: 映像を出す 1 枚の絵の呼び名を、日本語の画面でも Screen にそろえた（Seat と同じ）。左のタブ・見出し・行（Screen 1）・知らせ・確かめの窓・使い方。前の版で付いた「出力 2」「Output 2」の名前は、開くと「Screen 2」になる（自分で付けた名前はそのまま）。つないだ画面は今までどおり Display。
- **見出しとタブはすべて英語**（Akira さんの決定 2026-11-26）: 左のタブ Screens・Footage、右のタブ Properties・Setup・Guide、プレビューと Status の見出し、キー一覧の見出しも、日本語の画面で英語。
- **編集中にほかのレイヤーを押すと切り替わる**（Akira さんの希望 2026-11-26）: 四隅（E）・曲面（W）の編集中に、プレビューで点のない所のほかのレイヤーを押すと、同じ編集のままそのレイヤーを選ぶ。
- **プレビューの下の印から右の設定へ**（Akira さんの希望 2026-11-26）: 格子・四隅・曲面の印を押すと、右の Properties のタブで Corner Pin & Mesh が開いて見える所まで動く。名前と番号（N）・動作確認の文字（I）の印は Setup のタブの This Mac を開く。右の欄を隠していたら出す。
- **ダウンロードとアプリの名前に版**（Akira さんの希望 2026-11-26）: アプリのファイルは `SyncPlayer 0.3.5.app` のように版が入った名前に（PR のビルドは `SyncPlayer 0.3.4-dev 0eac096`、Actions から落とすファイルも同じ名前）。ログインで開く設定は、新しい版を開くと新しい版に入れ直す。
- **窓の題に版**（Akira さんの希望 2026-11-26）: 操作の窓と出力の窓の題に「SyncPlayer 0.3.4 (72fa558)」のように版とビルド（もとのコミット）を出す。リリースでないビルドは「0.3.4-dev」。

- **右のタブを Properties に、エッジブレンドは Screen の設定に**（Akira さんの決定 2026-11-26）: 設定が「素材」「レイヤー」「Screen」のどれに効くかがまぎれていたのを整理した。Properties のタブは上に選んだレイヤー、下に選んでいる Screen（札と Edge Blend）。エッジブレンドは Screen の縁に、その Screen のすべてのレイヤーに効く（0.3.4 まではレイヤーごと。前のショーを開くと各辺のいちばん広い値が Screen に移る）。各節の下に、何に対して効くかを一言。
- **位置・大きさ・回転はレイヤーごと動かす**（Akira さんの決定 2026-11-26）: After Effects と同じく、Transform は四隅・曲面ごとレイヤー全体を Screen の上で動かす。前は「レイヤーの中で絵を動かす」作りで、動かすとレイヤーの縁で絵が切れていた。いまは Screen の端でだけ切れる。位置は Screen の幅・高さに対する割合、大きさと回転は四隅の真ん中が中心。**前の版で位置・大きさ・回転を変えたショーは、見え方が変わる**（開いたら合わせ直す）。
- **レイヤーの縁のぼかし**（Akira さんの希望 2026-11-26）: Crop に「ぼかし」（Feather）。素材の縁（切り取ったときは切った縁）を、素材の大きさに対する割合でやわらげる。

## v0.3.4（2026-11-26）

Seat（展示 1 ファイルで何台も）・素材をまとめる・多くの映像の同時ループで固まる不具合の直し・英語の画面・After Effects に寄せた操作。同期する Mac は全台を同じ版にする（0.3.3 で保存すると Seat の情報が消える）。「ほかのソフトからの操作」は試しの機能（既定は切、実機での確かめはこれから）。

- **レイヤー名とファイル名を大きく**（Akira さんの希望 2026-11-26）: T キーかプレビューの下の帯の札の印で、プレビューと出力の画面の、見えている各レイヤーの真ん中に、レイヤー名（大きく）とファイル名を出す／消す。大きさはレイヤーに合わせる。この Mac だけ。展示の前の点検で、出たままなら知らせる。
- **Seat を切り替える確かめの窓のボタン**（Akira さんの指摘 2026-11-26）: 「消す」になっていたのを「切り替える」に。確かめの窓はどれもボタンの言葉を必ず指定する作りにした。 確かめの窓にアプリのロゴは出さず、Seat の切り替えは「いまの Seat → 新しい Seat」の小さな図、消すときはごみ箱、終了は電源の印にした。
- **Seat を切り替える印**（Akira さんの指示 2026-11-26）: Seat の一覧の下の「この Mac を選んだ Seat にする」を、パソコンの印から左右の矢印（切り替え）の印にした。
- **ディスプレイの名前は英語**（Akira さんの指示 2026-11-26）: 出力のディスプレイの選択と出力の行は、日本語の画面でも「Display 1 (2560×1080)」。言語を替えても古い言葉が残らない。
- **右のタブの順**（Akira さんの指示 2026-11-26）: 画面の調整（Layer）を左端、手順を右端に。英語の名前は Exhibit を Setup、Steps を Guide に（Akira さんの決定 2026-11-26）。
- **「席」を「Seat」に、節の見出しは英語に**（Akira さんの決定 2026-11-26）: 日本語の画面でも Seat と書く。節の見出し（Outputs・Layers・Transform・Crop・Mask・Edge Blend・Corner Pin & Mesh・Pre-show Check・This Mac など）は日本語の画面でも英語。タブは日本語のまま。対応は使い方の 3 章。
- **プレビューを選んだレイヤーに合わせる**（Akira さんの希望 2026-11-26）: プレビューの下の帯の印（ファインダー）か拡大率のメニュー、⇧Z で、選んだレイヤー（四隅・曲面の形）がプレビューの 9 割ほどに収まるよう拡大して真ん中に寄せる。まわりのレイヤーも少し見える。
- **「映像ライブラリ」を「素材」に**（Akira さんの決定 2026-11-26）: 左のタブ・確かめの窓・手順・使い方の言葉。「素材をまとめる」とそろえた。英語は Footage のまま。
- **ほかのソフトからの操作**（Akira さんの決定 2026-11-26）: 設定（⌘,）で入れると、Claude・Max・TouchDesigner などから HTTP で命令を受ける（再生・停止・位置・役・音・レイヤーの表示と不透明度・N/I/G・同じフォルダのショーを開く・状態を読む）。既定は切。「この Mac の中だけ」か「ほかの Mac からも」を選び、鍵が要る。ほかの Mac からは、インターネットにつながない展示用のネットワークでだけ使う（リスクを設定と使い方に書いた）。入れている間は上の段に印。口が使用中のときは 2 秒おきに 5 回まで開け直し、開けなければ赤い文。`--control` `--control-port` `--control-key` でも。
- **見出しの ? は乗せたときだけ**（Akira さんの決定 2026-11-26）: 見出しの横の ? はふだん出さず、見出しにマウスを乗せると出る（場所は空けておくので見出しは動かない）。見出しの右クリック「使い方を開く」でも同じページが開く。素材の下の帯の ? はそのまま。
- **数字は左右ドラッグで変わる**（After Effects と同じ）: 押して打てる数字（つまみの右の値、上の段の位置とループの長さ）は、左右にドラッグしても変わる。1 px で 1 %・1°・0.1 秒動き、shift を押しながらだと 1/10 の細かさ（Akira さんの指定。After Effects の shift は粗くなる向きだが、ここでは細かく）。値は表示のけたにそろう。少しすべっただけのクリックでは変わらず、1 回のドラッグは ⌘Z 1 回で戻る。位置とループの長さはマスターだけで、指を離したときに全部の Mac へ。カーソルは左右の矢印になる。
- **左の欄は 2 つのタブ**（Akira さんの決定 2026-11-26。前の案 1 を直した）: 「レイヤー」（最初はこちら。出力は隠さず上に出す）と「素材」をタブで切り替える。Seat は上の段の札から開く。選んだ映像の情報（大きさ・コマ数・長さ・形式・音の有無・ファイルの大きさ・場所）を映像の一覧の下に出す。
- **見出しを押して閉じる**（After Effects と同じ）: 出力・レイヤーと、「展示の設定」の各節は、見出しを押すと閉じる（Mac ごとに覚える）。「画面の調整」の節のあいだと左の 2 つの節のあいだに薄い区切り線。
- **終了の前に確かめる**（Akira さんの希望 2026-11-26）: ⌘Q・Q・メニューで終了するとき「SyncPlayer を終了しますか？」と聞く。「次から確かめない」で聞かなくなり、設定（⌘,）で戻せる。Mac の再起動・システム終了・ログアウトのときは聞かない（展示の自動の再起動を止めないため）。
- **1 つのディスプレイに全画面は 1 つ**（Akira さんの指示 2026-11-26）: 同じディスプレイで 2 つ目を全画面にすると、後から操作した方が全画面になり、前の方は窓に戻る（知らせが出る。⌘Z で戻せる）。重なるときの決まりを使い方にまとめた。
- **窓の出力を手で別のディスプレイへ動かすと設定も変わる**（Akira さんの指摘 2026-11-26）: 操作の窓の「ディスプレイ」がその番号になり、窓はそのディスプレイの比になる（前は N の表示だけ変わり、操作の窓は前の番号のままだった）。
- **境の線を引いてもびくつかない**（Akira さんの指摘 2026-11-26）: 左の欄の幅・一覧の高さ・プレビューと詳しい状態の境を引くとき、プレビューの描画の大きさは引き終わってから合わせる（引いているあいだは前の絵を伸ばす）。引く量は窓を基準に測る。線の上と引いているあいだはカーソルが矢印に変わる。プレビューの拡大は出力とこの画面で決まる上限まで（帯の % と合う）、絵は枠の外へ出し切れない。
- **上の段の並び**（Akira さんの希望 2026-11-26）: Seat の札はいちばん左、状態の札とマスターのスイッチはまん中、音声とファイルの印・欄を隠す印は右。
- **プレビューの拡大と移動**（After Effects と同じ、Akira さんの希望 2026-11-26）: プレビューの上でホイールを回すとマウスの所を中心に拡大・縮小、ドラッグかホイールのボタンを押したままのドラッグで動かす（トラックパッドは 2 本指で動かし、つまんで拡大）。プレビューの下の帯に、拡大率（全体・25〜400 %。100 % は出力のディスプレイの画素そのまま）、全体を表示、格子（G）・Mac 名と番号（N）・動作確認の文字（I）・四隅（E）・曲面（W）・全画面（F）の印。プレビューを押してレイヤーを選ぶのは、指を離したとき（ドラッグしたときは選ばない）。
- **窓の出力もディスプレイの形**: 全画面でない出力の窓も、出すディスプレイと同じ縦横比にした（窓の大きさを変えても比は保つ）。これでプレビューとレイヤーの並びが、全画面にする前から本番と同じになる（前は F を押すまで 16:9 だった）。
- **左右の欄と詳しい状態を隠せる**（Akira さんの希望 2026-11-26）: 上の段の右の印か、表示メニュー・⌘0（左の欄）・⌥⌘0（右の欄）・⇧⌘Y（詳しい状態）で隠す／出す（Xcode と同じキー。Mac ごとに覚える）。
- **ディスプレイを替えても全画面のまま**: 全画面の出力のディスプレイを替えると、新しいディスプレイで全画面のまま前に出る（消えたように見え、後ろの Chrome などが前に出ていた）。SyncPlayer が前のまま、操作の窓が見えていればそちらが打てる窓になる。
- **点検のクリア**: 「展示の前の点検」の「点検する」の横に、点検のあと「クリア」（結果を消す）。
- **↑ ↓ で行を選ぶ**: レイヤーと素材の行を押したあと、↑ ↓ キーで上下の行へ選びが動く（一覧の外を押すまで）。一覧にキーが入っているときは、行を押した知らせが届かなくても効く（Akira さんの指摘 2026-11-26「カーソル上下効かない」。選んだ行が無ければいちばん上を選ぶ）。 四隅・曲面の編集中（E・W）でも、一覧を押したあとは ↑ ↓ が一覧に効く（プレビューを押すと点を動かす向きに戻る）。
- **音声のもと**: 上の段のスピーカーと映像の選択を 1 つの枠にまとめ、「音声」（英語 Audio）と書いた。選ぶ一覧には波形の印を付けた。
- **左の一覧を使いやすく**: 一覧（Seat・出力・レイヤー・素材）の下の線を上下にドラッグして高さを変えられる（ダブルクリックで元の高さ）。行を押して delete キーで消せる（確かめの窓が出る）。レイヤーと素材は ⌘・⇧ クリックで複数選んでまとめて消せる。行の右クリックでその行のメニュー（名前を変える・複製・消す、レイヤーは映像を替える・隠す・手前へ／奥へ、映像は差し替え・選んだレイヤーに出す・音を出す・Finder で表示）。映像の行の ⟳・ⓧ とレイヤーの行のフィルムの印は右クリックに移した。映像を外すときは、使っている Seat・出力・レイヤーの番号を確かめの窓に並べる。確かめの窓に「次から確かめない」（⌘Z で戻せるため。最初は必ず聞く）。SyncPlayer メニューに「設定…」（⌘,）を足し、見た目・言語と、レイヤー・素材・出力・Seat を消すときの確かめの窓を種類ごとに入り切りできる。⌘, は操作の窓の出し入れから設定に変えた（出し入れは S）。見出しを短くし、「映像」を「素材」（英語は Footage）にした。
- **押して打てる数字は青と点線**: 押すと打てる数字（つまみの右の値、上の段の位置とループの長さ）を、After Effects のように青い字と点線の下線で見せる。フォロワーの時刻のように、ここでは変えられない数字は普通の字のまま。
- **展示を 1 ファイルに、Mac は Seat を選ぶ**: .syncshow に「Seat」を入れた。Seat は Mac 1 台とそのプロジェクターの組で、Seat ごとに出力・レイヤー・音を持つ（映像の一覧はすべての Seat で共通）。どの Mac も同じファイルを開き、Seat が 2 つ以上なら最初に「この Mac はどの Seat ですか」で選ぶ（Mac ごとに覚える、`--seat 名前` でも）。左上の「Seat」で足す・複製・消す・名前・この Mac をその Seat にする、上の段の札でも変えられる。この Mac は自分の Seat が使う映像だけを読む。マスターの一覧に各 Mac の Seat が出て、同じ Seat が 2 台なら橙。共有フォルダで何台かが同じファイルに書くときは、ほかの Seat の変更を取り込んでから書く。前の .syncshow は Seat 1 つとして開ける。0.3.3 で新しいファイルを開くと、最後にそのファイルへ書いた Mac の Seat の出力で動き、0.3.3 で保存すると Seat の情報は消える（同期する Mac は全台を同じ版に）。
- **素材をまとめる**: ファイル ▸ 素材をまとめる…（⇧⌘E）。ショーと映像・マスクを新しいフォルダか zip に写し（movies/・masks/・report.txt）、ショーの中の場所を相対にする。見つからない物は先に「探す…」で直せる。すべての Seat か、この Mac の Seat だけか選べる。
- **プリセットをなくした**: 1〜9・⌘1〜⌘9 のキー、プリセットのタブ、`--preset` をなくした（展示の違う形は別の .syncshow にする）。~/Library/Application Support/SyncPlayer/presets/ は消さずに残る。
- **ダークの明るさ**: ダークの地を少し明るい灰色にし、一覧と詳しい状態は一段暗い面にした（Adobe のパネルのように面が分かれる）。
- **選んだ行は薄い青**: 出力・レイヤー・映像の一覧で選んだ行は、一覧を押していないときも灰色にならず薄い青のまま。
- **選んでいるレイヤーを一目で**: Layer タブのいちばん上に、レイヤーの番号（色の札）・名前（大きく）・どの出力か、を色の枠で出す。
- **詳しい状態の数を 0 に**: 見出しの右の「Clear／数を 0 に」で、jumps・loops・dropped の数を 0 に戻す（再生には影響しない）。
- **ロゴとアプリのアイコン**: 3 重の輪の切れ目がそろい、黄色い点が「今」を示す形（2026-11-25 Akira さんが選んだ案 H）。docs/logo.png、アイコンの元は tools/icon/。
- **役の色分け**: 上の段の役を「マスター」と書いた 1 つの入り切りのスイッチにした（フォロワーの文字は出さない。2 つ並ぶと取り違えるため）。入れるとマスター（黄）、切るとフォロワー（灰色）。青は押して打てる数字、緑・赤は状態に使うため。
- **時刻の見出し**: 上の段の 2 つの時刻の上に、小さく「位置 / ループ」（英語では Current / Loop）と出す。
- **欄の esc**: 数字・名前の欄で esc を押すと、打ちかけをやめて元の値に戻る（前は決まってしまった）。欄の外を押して抜けるとき、別の欄を押したならその欄に入る。左の一覧を押したあとの ↑ ↓ は再生位置を動かさない（一覧の外を押すと、また再生位置が動く）。ループの長さで 1 秒より短くなる数字（20 など）は入れず、打ち方を知らせる。言葉を切り替えると窓の題名もすぐ替わる。使い方のガイドと README を今の画面に合わせた。
- **English／日本語**: 操作の窓・メニュー・知らせ・詳しい状態・キー一覧・展示の前の点検を、英語と日本語で切り替えられる。「展示の設定」タブの「Language / 言語」で選ぶ（この Mac だけ）。何も選んでいないときは Mac の言語に合わせる。英語の言葉は After Effects にそろえた（Transform・Position・Scale・Rotation・Opacity・Crop・Mask・Edge Blend・Corner Pin・Mesh）。タブは Steps・Layer・Exhibit・Presets。
- **詳しい状態を 1 行ずつ**: 真ん中の下の「詳しい状態」を、1 行ずつ縞の帯で区切り、折り返さない（長い行は横に動かして読む）。行の頭の印と色で、緑はよい、橙は見ておく、赤は直す。問題のある行には、すぐ下に「→ 対処」を出す（開けない映像、マスクが無い、大きなずれ、コマが落ちる・届かない、描画が遅い、マスター待ち、時計合わせ中、マスターと別のショー、展示のマスターが 2 台など）。
- **キー一覧の窓**: ヘルプメニューの「キー一覧」（⌘/）で、キーを種類ごとに分けて、キーの形で並べた窓を開く。出力の画面に H で出す一覧も同じ分け方にした。
- **数字を押して打てる**: 「画面の調整」のつまみの右の数字（%・°）を押すと、数字を打てる（Return で決める、esc でやめる）。上の段の再生位置も、マスターでは押して打つと全部の Mac がその位置へ。After Effects のタイムコードのように数字だけなら右から 1/100 秒・秒・分と読む（200 で 2 秒、10000 で 1 分。1:23.5 の形でもよい）。これで「ここへ飛ぶ」の欄はなくした。右のループの長さ（/ 0:20.0）も押して打てる（0 でいちばん長い映像の長さ）。「全部いっしょにループ」は左の欄の下から、上の段の再生位置の横へ移した（左の「長さ」の欄はなくした）。「音を出す映像」も左の欄の下から、上の段の「この Mac で音を出す」のすぐ右へ移した。
- **つまみを最初の値に戻す**: つまみの右の ↺ で最初の値（位置 0%・大きさ 100%・回転 0°・不透明度 100% など）に戻す。名前をダブルクリックしても戻る（After Effects のリセットと同じ）。
- **左の「映像」を短く**: 映像を 1 行ずつにして、6 本を超えるとその中でスクロールする。
- **左の欄のボタンを小さな記号に**: 出力・レイヤー・映像の下のボタンを、＋（足す）・−（消す・外す）・↑↓（手前へ・奥へ）・格子（4 分割などに並べる）・⟳（差し替え）の 1 列にした。言葉は記号にマウスを置くと出る。映像の「差し替え」「外す」は、各行の名前の右に小さな記号（⟳・ⓧ）で横一列に並べた。
- **レイヤーに番号とドラッグ**: レイヤーの行に番号（1 がいちばん手前）を付け、行をドラッグして順番を入れ替えられるようにした（Premiere のトラックのように）。
- **操作の窓の色はライトとダークの 2 つに**: 白・グレー・黒・自動の 4 つから、ライト・ダークの 2 つにした（前にグレーか黒を選んでいた Mac はダーク、自動は今の Mac の外観に合わせて決まる）。
- **レイヤーの映像を左の欄で替える**: レイヤーの行の映像の名前を押すと、横に小さな選び窓が出て、ショーの映像から選べる（ファイルからも足せる）。下の映像の行をレイヤーの行へドラッグしても替わる。
- **左の欄の幅を変えられる**: 左の欄と真ん中の境の線をドラッグする（200〜520 pt、Mac ごとに覚える）。
- **矢印キーを Premiere・After Effects のように**: ← → で 1 コマ戻る・進む（shift で 1 秒）、↑ で頭へ、↓ でループの終わりの 3 秒前へ（継ぎ目を見る）。四隅・曲面の編集中は今までどおり点を動かす。
- **space が効かなくなる不具合を直した**: 名前や数字の欄を一度押すと、その欄が文字を受け取ったままになり、space で再生されなかった。欄の外を押すか esc で欄から抜けるようにした。
- **上の段を記号に**: 頭へ・5 秒戻る・再生／停止・5 秒進む、音（スピーカー）、ショーを開く（フォルダ）・保存は記号だけにした。言葉はマウスを置くと出る。フォロワーでは再生の記号が薄くなる。
- **レイヤーの表示は目玉**: チェックボックスを、Adobe のように目のマークにした（押すと隠す・見せる）。
- **出力の名前はダブルクリックで**: 出力の名前をダブルクリックすると、その場で名前を打てる（Return で決める、esc でやめる）。下の「名前」の欄はなくした。
- **プレビューを押してレイヤーを選ぶ**: プレビューで映像を押すと、その場所に映っているいちばん手前のレイヤーが選ばれる（隠したレイヤーと切り取った所は飛ばす）。
- **レイヤーに名前**: レイヤーの名前をダブルクリックすると名前を付けられる（空にすると映像の名前に戻る）。映像は行の右のフィルムの記号から選ぶ。名前はショーに保存される。
- **AI に聞くためのガイド**: 仕様と使い方を 1 枚にまとめた docs/sync-player-guide.md と docs/llms.txt を足した。ChatGPT や Claude に読ませて使い方を聞ける。
- **多くの映像が同時にループすると固まる不具合を直した**: 20 秒の映像 16 本を同じ長さでループさせていると、全部が同時に終わりに着いた瞬間に固まった（Pro、v0.3.3、CPU 200% のまま操作できない）。消音にした映像も音の再生の部品を動かしたまま、ループのたびに止めて起こしていて、その最中に位置を読みに行くと macOS の中で互いを待ってしまっていた。音を出さない映像は音のトラックを切り、位置は再生の部品を待たずに読める時計から読むようにした。

## v0.3.3（2026-11-25）

学生が独りで学べるようにした版。

（同じ日にサンプルの zip だけ差し替え: Runway の映像を 5 本足して 10 本に、ショー「7_Runwayの映像2」を足した。アプリは変わらない。）

- **練習用のショー**: 番号・時刻・コマの数が入った映像 4 本と丸いマスクの見本を、その Mac で作って開く（ダウンロード不要、数秒）。はじめての起動で「練習用の映像で始める」を選べ、右の「手順」タブからも開ける。どの Mac でも同じものができるので、何台かで同期する練習にも使える。
- **手順のタブ**: 1 台で動かす → 画面を作る → 何台かでそろえる → 展示の形にする、の 4 段のチェックリスト。できたことにアプリが ✓ を付ける。
- **取り消し**: ⌘Z で 1 つ前に戻し、⇧⌘Z でやり直す（位置・四隅・マスク・消した出力やレイヤーなど）。
- **「?」**: 各見出しの「?」で、使い方のページのその部分を開く。
- **全台の一覧**: マスターの「展示の設定」に、つながっているフォロワーの名前・ずれ・版・注意を並べる。札にもフォロワーの台数が出る。版がちがう Mac があると札が橙になる。
- **展示の前の点検**: 「展示の設定」の「点検する」で、保存・映像・マスク・全画面・ログインで開く・展示のマスター・版・ネットワーク・I と N・停電のあとの起動・自動ログイン・自動アップデートを一度に確かめ、直し方を出す。
- **全画面の案内**: 手で全画面にした直後だけ、「S で操作の窓・I で動作確認の文字・H でキー一覧」を数秒出す（起動して展示が始まるときは出さない）。
- **ネットワークの知らせ**: この Mac からネットワークに届かないとき（ローカルネットワークの許可が無い、つながっていない）、「展示の設定」に知らせと設定を開くボタンが出る（フォロワーがつながっているときや、フォロワーの Mac では札も橙になる。1 台だけのマスターでは札は橙にしない）。
- **操作の窓の色**: 「展示の設定」の「いまのこの Mac」で、白・グレー・黒・自動（Mac の外観に合わせる）から選べる。確かめの窓も同じ色になる。この Mac だけの設定。
- **音入りのサンプル映像 10 本**: カウントダウン・跳ねる四角・横切る帯・拍子木・模様・ライフ・色の移り変わり・音階・左右・試験パターン（1280×720、30fps、20 秒、H.264＋AAC）。絵の変わり目と音が同じ瞬間に出るので、何台かのずれを目と耳で確かめられる。Runway で作った音入りの 4 秒の映像 10 本、そのまま開けるショー 7 つと使い方.txt を添えて、Releases に `SyncPlayer-<版>-samples.zip` として別に置く（アプリには入れない）。作り方は tools/make-samples.sh（ffmpeg）と samples/。

## v0.3.2（2026-11-25）

展示を作者でない人が預かれるようにした版。

- **さわればわかる操作の窓**: 上にいまの状態を言葉と色で出す札（再生中・マスター待ち・マスターが見えない・ずれ）。再生のボタンに文字を付け、フォロワーでは「マスターの Mac で行う」と出す。位置の欄に「ここへ飛ぶ」。右を「画面の調整」「展示の設定」「プリセット」のタブに分け、レイヤーの設定はたためるようにしてスクロールを減らした。数字を % と ° で出す。「画面」の呼び方を「ディスプレイ」にそろえ、映像の行は「差し替え」「外す」の文字のボタンに。詳しい状態の欄は境の線で広げられる。ショーを保存するまで「はじめての手順」を出す。映像が開けない・マスクが読めない・コマが届かない・ずれが大きいときは、札が橙になり状態の言葉のすぐ後ろに理由が出る（映像の名前がマスターとちがうときは、末尾に添えるだけ）。出力・レイヤー・プリセットを消すときと映像を外すときは確かめる。新しい出力の名前は「出力 1」のように。窓の出力は右上に小さく出て、操作の窓を隠さない。フォロワーの札にはマスターの Mac の名前が出る。
- **再起動のあとも同じ状態に**: 操作の窓の「展示の設定」に、ログインしたら SyncPlayer を開く・この Mac を展示のマスターにする（開くとマスターで始まり、3 秒後に自動で再生。Mac ごとに覚え、ショーには入らない）を足した。電源を入れてログインするだけで、前と同じ展示の状態に戻る。再生中と全画面のあいだは、画面が暗くなったり Mac が眠ったりしない。
- **名前とディスプレイの番号**: N キー（操作の窓の「展示の設定」）で、各出力のまん中にこの Mac の名前・ディスプレイの番号・出力の名前を大きく出す。設営で、どの画面がどの Mac のどの出力かを見分ける。マスターで押すと、つながっている全台に出る。

## v0.3.1（2026-11-24）

展示で使う学生さんの希望に合わせた版。

- **展示の全画面**: 全画面の出力には映像だけが出る。マウスの矢印は全画面の出力の上で消え（四隅・メッシュの編集中は出る）、状態の文字は I を押すまで出ない。全画面の出力は操作の窓より手前に出るので、同じ画面でも操作の窓が映り込まない（S で手前に出す／隠す）。メニューバーと Dock も、どの画面でも映らない。
- **マスク**: レイヤーに白黒の画像を重ねて、四角以外の形で隠せる（白は見える、黒は隠れる、入れ替えもできる）。レイヤーといっしょに動き、変形もかかる。
- **位置を打って一斉に移動**: 操作の窓で 分:秒（または秒）を打って Return を押すと、全台がその位置へ飛ぶ。
- **音を Mac ごとに保存**: この Mac で音を出すか（A キー・「音」）をショーに保存し、次の起動でも同じにする。どの映像の音を出すかと合わせて、Mac ごとに別の音を出せる。

## v0.3.0（2026-11-24）

1 台の Mac で、複数の映像を複数の画面に重ねて出せるようにした版。

- **複数の映像とレイヤー**: 1 つのショーに映像を何本でも足し、出力の中にレイヤーとして重ねる。レイヤーごとに位置・大きさ・回転、切り取り、四隅、曲面メッシュ、エッジブレンド、不透明度。「格子に並べる」で 4 分割など。
- **出力の窓を画面ごとに**: つないだ外部画面の数だけ出力を作り、全画面にも窓にもできる。
- **操作の窓**: 出力・レイヤー・映像の追加と選択、画面の割り当て、ループの設定をまとめた窓。
- **ショーのファイル（.syncshow）**: 上の全部を 1 つのファイルに保存し、ダブルクリックで開く。開いたファイルには調整を自動で書き込み、最初に書く前の中身を控えとして残す。映像が元の場所に無ければショーの隣を探す。
- **共通のループ**: 長さの違う映像をいっしょにループさせる。標準では一番長い映像の長さで全部が頭に戻り、短い映像は最後のコマで止まって待つ。長さを数字で決めることもできる。全台でマスターのループに合わせる。
- **速い描画**: 映像のコマを YUV のまま GPU に渡して色を変換する。4K を 4 本でも、Apple シリコン（M1）で H.264・HEVC はほぼ全コマ出る（2026-11-24 の測定）。ProRes 422 は 4:2:2、4444 は 4:4:4 のまま受け取る。
- **確かめるための表示**: 状態欄とログに、映像の大きさ、受け取ったコマの形、落ちたコマの数、描画の回数を出す。
- v0.2 の設定（`last.json` と前の映像）は、最初の起動で 1 枚目の出力に引き継ぐ。
- v0.2 の Mac とは共通のループのやり取りが合わないので、全台を v0.3 にそろえる。

まだできないこと: HAP（次の版で入れる予定）。音を出すのは 1 本の映像だけ（ショーで選んだ 1 本、選ばなければ 1 本目）。

## v0.2.0（2026-11-24）

1 本の映像を、Mac ごとに形を合わせて同期再生する版。初めて Releases で配った版。

- 同期再生: どの Mac もマスターにもフォロワーにもなれる（M キー）。新しくマスターになった Mac が再生をそのまま引き継ぎ、前のマスターは自動でフォロワーに戻る。
- ループ: 継ぎ目で止まらずに繰り返す。
- 変形（Mac ごと）: 位置・大きさ・回転、切り取り、四隅の変形（台形の補正）、曲面メッシュ（2×2〜8×8）、エッジブレンド、合わせるための格子。Metal で描く。
- プリセット: 名前をつけて保存し、1〜9 キーで呼び出す。
- 設定パネル（S キー）、全画面、出力する画面の選択、音の入り切り。
- ダブルクリックで開く .app（映像を選ぶ画面、前の映像を覚える）。Apple シリコンと Intel の両方で動く。

## v0.1（試作、配布なし）

コマンドラインで動かした試作。UDP の時計合わせ、開始時刻の予約、4 ms を超えたら予約し直す仕組み、2 つのプレイヤーを交互に使う継ぎ目のないループを作り、同期の精度を測った。
