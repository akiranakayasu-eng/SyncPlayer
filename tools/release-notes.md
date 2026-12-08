v0.5.4: Preview の複数選択と変形、Footage のアイコン表示、Screens・Audio・Layers の整理を入れた版です。プロトコルは v0.5.0 と同じ（プロトコル 2）なので、v0.5.0〜v0.5.3 と同期できます。旧版（v0.4.3 以前）とは同期できません。同期でつなぐ Mac と Windows は全台を同じ版にそろえてください。

**変わったこと**
- **Preview**: 選んだ Layer に Illustrator 風の変形枠が出ます（四隅で拡大縮小、⌘ で角だけ、⌥ で中心基準）。`'` で格子、`;` で吸着とガイドが入ります。格子の間隔は 2〜50% のプルダウンで選べます。複数の Layer を囲んで選ぶと、まとめて移動・拡大縮小・回転ができ、動かしたあとも選択が残ります。⌘A ですべて選べます。枠の外の余白からも範囲選択を始められます。選んだ Layer の右クリックメニューで、均等に並べられます。
- **Footage**: 一覧とアイコン（サムネイル）を切り替えられます。サムネイルの大きさと並べ替えがあり、空白からのドラッグで範囲選択できます。素材が空のときは「サンプル映像を読み込む」ボタンが出ます。
- **Screens**: 複数選択（⌘ / Shift / ドラッグ箱 / ⌘A）と右クリックの一括操作を足しました。各行に目（窓の表示／非表示）・Display ▾・全画面ボタンがあり、緑の選択行でも読めます。Screen を切り替えても Layer を選びません。見出しは Audio と同じ帯にしました。Seat Map では Screen の札を別の Seat へドラッグして移せます（Option で複製）。
- **Layers**: 各行に小さなサムネイルと切り替えスイッチ（大きさは 16〜40 pt）、スピーカーボタン（Layer ごとの音の入切）が付きました。新しい Layer の音は OFF で始まります。Layer を選んでも左の欄にスクロールバーが出ません。
- **Audio タブ**: 上のバーから Audio のタブへ移し、全体の音の帯と、各素材を使う Screen の名前を出します。Layer にある素材の音だけが並び、Layer を消すと音も止まります。
- **設定の窓**: 横型（左にサイドバー、右に中身）になり、Sync もこの窓から開けます。上のバーの文字が「…」で切れなくなりました。
- **直した不具合**: Preview 下の格子 % プルダウンで値を選ぶとアプリが終了する不具合を直しました。新規ショーを作ると No-Sync に戻ります（保存した合言葉は残ります）。

**前の版から上げるときの注意**
- v0.5.3 で合言葉を入れ直した Mac は、そのまま使えます（許可の確認は出ません）。まだの Mac は「Sync 設定 ▸ 合言葉を入れる…」で同じ合言葉を 1 回入れてください。
- 前の版の `.app` はごみ箱へ入れてください。
- iOS（0.3.0）と Raspberry Pi の箱（SyncBox 0.2.0）は、合言葉に対応した版が出るまで、この版の Mac・Windows とは同期しません。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.5.4.app`）。署名と Apple の公証を受けています。

---

**English**

v0.5.4: adds multi-select and transform in the Preview, the Footage icon view, and tidier Screens, Audio and Layers. The protocol is the same as v0.5.0 (protocol 2), so it syncs with v0.5.0 to v0.5.3. It does not sync with older versions (v0.4.3 and earlier). Keep all synced Macs and Windows PCs on the same version.

**What changed**
- **Preview:** the selected Layer shows an Illustrator-style transform frame (corners scale, ⌘ moves one corner only, ⌥ scales about the centre). `'` shows a grid and `;` turns on snapping with guides. The grid spacing is a pulldown (2 to 50 %). Pick several Layers with a rectangle to move, scale and turn them together; they stay picked afterwards. ⌘A picks all. A box-select can start from the margin outside the picture. Right-click picked Layers to distribute them evenly.
- **Footage:** switch between a list and an icon (thumbnail) view, with a thumbnail size and sorting; drag from empty space to box-select. While Footage is empty, a "Load Sample Movies" button appears.
- **Screens:** multi-select (⌘ / Shift / drag box / ⌘A) with a right-click menu for bulk actions. Each row has an eye (show / hide the window), a Display ▾ pulldown and a full-screen button, all readable on the green selected row. Switching Screens no longer picks a Layer. The header is the same band as the Audio header. In the Seat Map, drag a Screen's tag onto another Seat to move it (Option copies).
- **Layers:** each row has a small thumbnail with a show / hide switch (16 to 40 pt) and a speaker button for that Layer's sound. A new Layer's sound starts OFF. Picking a Layer no longer makes a scroll bar appear in the left column.
- **Audio tab:** audio moves from the top bar into a tab, with a master band and the Screens that use each movie. Only movies on Layers are listed, and deleting a Layer stops its sound.
- **Settings window:** landscape (sidebar on the left, pane on the right), and Sync opens from it. Words in the top bar are no longer cut to "…".
- **Fixed:** the app closed when a value was picked in the Preview grid's % pulldown. A new show starts as No-Sync (the saved passphrase stays).

**Upgrade notes**
- Macs that re-entered the passphrase in v0.5.3 keep working with no permission prompt. On any Mac that has not, type the same passphrase once in Sync Settings ▸ "Enter a passphrase…".
- Move the previous `.app` to the Trash.
- iOS (0.3.0) and the Raspberry Pi box (SyncBox 0.2.0) do not sync with this Mac or Windows version until passphrase-ready versions are released.

macOS 13 or later, Apple silicon and Intel (unpacks to `SyncPlayer 0.5.4.app`). Signed and notarized by Apple.
