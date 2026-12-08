# SyncPlayer 機能と仕様の地図 / Feature and Spec Map

[日本語](#日本語) | [English](#english)

[iOS の単独同期と審査メモ / iOS-only sync and App Review notes](ios-app-review-notes.md)

[核（core）の仕様と載せ替えの順序 / Core specification and migration order](core/core-spec.md)

## 日本語

最終更新: 2026-12-04（main 77b8e56 時点）。作った人: 自動チェックの仕組みのスレッド。チェック項目は [check-items.md](check-items.md) の ID（S-1 など）でこの地図の行に結びつく。

### 1. 全体の形（Mac 版のソース）

| 層 | 何をするか | ファイル | 行数の目安 |
|---|---|---|---|
| ショーの形（データ） | `.syncshow` の中身、読み書き、Slice・フォルダ・Seat の規則、素材をまとめる | `Show.swift`、`Settings.swift` | 870 + 90 |
| 同期（時刻合わせ・予約再生） | 知らせ（UDP）、時計合わせ、予約再生、ループ、役の切り替え | `Protocol.swift`、`Net.swift`、`ClockSync.swift`、`Transport.swift`、`SyncNode.swift`、`Roles.swift` | 80 / 110 / 30 / 100 / 390 / 470 |
| 描画 | Metal、四隅・メッシュ・Slice の形・エッジブレンド | `Renderer.swift`、`Warp.swift`、`MeshFit.swift`、`OutputWindow.swift` | 530 / 250 / 170 / 430 |
| 編集の重ね（プレビュー・Screen の上の点） | 四隅・メッシュ・ベジェの点をドラッグ | `EditOverlay.swift` | 530 |
| 操作の窓（UI） | 上の段、左（Screens・Footage）、まん中（プレビュー・状態）、右（Properties・Setup・Guide） | `ControlView.swift`、`PanelKind.swift`、`LayoutTree.swift`（配置の木。画面はまだ使わない）、`Panel*.swift`（パネル 1 つ = 1 ファイル。下の欄の入れ物は `PanelBottom.swift`）、`ClipDetails.swift`、`SidebarShared.swift`、`CutsView.swift`、`SeatMapView.swift`、`SeatsView.swift`、`ScreensPanel.swift`、`ClipPreview.swift`、`BlenderStyle.swift`、`WarningHelp.swift`、`Lang.swift` | 2570 / 510 / 540 / 160 / 80 / 100 / 260 / 135 / 60 |
| アプリの中心（状態と操作） | ショー・選択・キー・メニュー・保存・Seat・Screen・レイヤー・Footage・役・状態の言葉・点検 | `AppModel.swift`（1 ファイル） | 3415 |
| 配る | ショー・素材をほかの機器へ（TCP）、受け取り | `ShowShare.swift`、`FootageShare.swift`、`FootageFetch.swift` | 255 / 220 / 240 |
| 外から操作 | HTTP の命令（Claude・Max・TD） | `ControlPort.swift`、`ControlCommands.swift` | 190 / 180 |
| 起動・練習 | 引数、練習用のショー、音の出力先 | `main.swift`、`Practice.swift`、`AudioDevices.swift` | 130 / 120 / 50 |

ほかの OS: Windows 版 `cross/win-player`（Rust・egui、約 1.5 万行）、共通の通信 `cross/proto`（Rust）、iOS フォロワー `ios/SyncFollower`（Swift。`Protocol` `ClockSync` `Net` は Mac のコピーで、`ios/check-shared.sh` が同じかを見る）。Windows と iOS の中身は各スレッドの担当で、この地図では Mac を主にし、差は「Mac 以外」の列に書く。

### 2. 使う流れ（フロー）と、その流れを守る項目

| フロー | 手順 | 守る項目（check-items.md） |
|---|---|---|
| F1 ショーを作る | 練習用／映像を選ぶ → Screen・レイヤーができる → 保存 | S-8、S-15、U-1 |
| F2 素材を入れる | Footage に足す・フォルダ・差し替え・外す | S-5、S-9、U-2 |
| F3 Slice を作る | Layers でレイヤーを選ぶ → Properties の Slice 欄で矩形・形・点を編集 → Preview で確認 | C-1〜C-9、U-3 |
| F4 画面を調整する | 位置・大きさ・回転、四隅、メッシュ（Slice の形に合わせる）、切り取り、マスク、エッジブレンド | C-10〜C-14、S-11、S-12、U-4 |
| F5 Seat を割り当てる | Seat Map で足す・名前・この Mac をその Seat に・別の機器を動かす | S-4、S-7、S-14、N-6、U-5 |
| F6 同期する | マスター／フォロワー、時計合わせ、ループ、再生・停止・移動 | N-1〜N-5、S-6、U-6、P-1〜P-4 |
| F7 保存して開き直す | 自動保存、控え、別名で保存、素材をまとめる | S-1、S-2、S-15、S-16、U-7 |
| F8 展示にする | 起動順、全画面、点検、警告の表示、外からの操作 | D-5、U-8、P-5 |

### 3. 機能の一覧（何がどこにあるか）

| ID | 機能 | 画面での場所 | コード | Mac 以外 |
|---|---|---|---|---|
| M-1 | 役の切り替え（M） | 上の段の「マスター」スイッチ | `Roles.swift`、`AppModel.setRole` | Win・iOS はフォロワー、Win は匿名のマスターにもなる |
| M-2 | 再生・停止・移動（space ← → ↑ ↓ R） | 上の段、時刻の欄 | `Roles.Master`、`AppModel.key` | Win は同じ |
| M-3 | ループ（全部いっしょ、長さ、映像に合わせる） | 上の段の ▾、レイヤー・素材の右クリック | `Show.loop*`、`AppModel.loopToClip` | Win 同じ（#88 に合わせた） |
| M-4 | Screen（出す窓・全画面・ディスプレイ） | Screens タブ | `OutputConfig`、`OutputWindow`、`AppModel.syncOutputs` | Win 同じ |
| M-5 | レイヤー（順番・目・不透明度・名前・映像を替える） | Screens タブの Layers | `Layer`、`AppModel` の layer 系 | Win 同じ |
| M-6 | フォルダ（Footage と Layers は別々、1 段だけ） | 各一覧 | `Folder`、`regroupLayers`、`AppModel` の Folder 系（2 組） | Win 同じ |
| M-7 | Slice（レイヤーごとに独立した矩形と形） | Layers の Properties の Slice 欄、Preview 上のパス編集 | `Layer.cut`、`CutsView.swift`、`CutPathOverlay.swift`、`Show.migrateCutsToLayers` | Win は表示と編集、iOS・Pi は未対応（全体を出す） |
| M-8 | 四隅・メッシュ・ベジェ（E、W、B） | プレビューの下の帯、Properties | `Warp.swift`、`EditOverlay.swift`、`MeshFit.swift` | Win 同じ。メッシュの曲線は Win 0.2 の次の版から |
| M-9 | 切り取り・ぼかし・マスク | Properties | `DisplaySettings`、`Renderer` | Win 同じ |
| M-10 | エッジブレンド（Screen ごと） | Properties の Screen | `EdgeBlend` | Win 同じ |
| M-11 | Seat（Mac とそのプロジェクターのまとまり）と Seat Map | 上の札、Seat Map（⇧⌘M） | `Seat`、`SeatMapView`、`SeatsView`、`AppModel` の seat 系 | Win・iOS は自分の Seat を選ぶ |
| M-12 | 音（Seat ごとの音源・音量・出力先） | 上の段のスピーカー、Seat Map | `Seat.audio*`、`Transport.setAudio` | Win 同じ。iOS なし |
| M-13 | ショーの配布（マスターから TCP で） | 自動 | `ShowShare.swift`、`docs/protocol.md` | Win・iOS が受け取る |
| M-14 | 素材の配布 | 自動、Setup | `FootageShare/Fetch` | Win 同じ。iOS なし |
| M-15 | 素材をまとめる（フォルダ・zip） | ファイル ▸ 素材をまとめる（⇧⌘E） | `Collect`、`SeatsView.CollectView` | Win 同じ |
| M-16 | 状態の言葉・警告・「?」の説明 | 状態の札、まん中の詳しい状態 | `AppModel.statusLines`、`WarningHelp.swift` | Win は同じ種類 |
| M-17 | 展示の前の点検・展示のスイッチ | Setup | `AppModel.runExhibitCheck` | Win は 3 つのスイッチ |
| M-18 | 外から操作（HTTP） | 設定 ▸ ほかのソフトからの操作 | `ControlPort`、`ControlCommands` | Mac のみ |
| M-19 | 元に戻す・やり直す | ⌘Z、⇧⌘Z | `AppModel.undoShow/redoShow` | Win 同じ |
| M-20 | 練習用のショー | 初めて開いたとき、Guide | `Practice.swift` | なし |
| M-21 | 言語（日本語・英語）・見た目（ライト・ダーク） | Setup、設定 | `Lang.swift`、`BlenderStyle.swift` | Win は同じ |
| M-22 | 起動の引数（試験用を含む） | ターミナル | `main.swift` | Win は別の引数 |

### 4. 仕様の食い違い（README・ガイド・実装・要望のずれ）

| ID | 食い違い | 状態 |
|---|---|---|
| F-1 | ガイドと README に **Slice** の説明が無い（ガイドは ⌘A の行だけ。作り方・1 映像 1 つ・形・メッシュを形に合わせる、の節が無い）。Seat Map の Seat 操作の移動、フォルダの規則も一部しか書いていない | 未対応（check-docs の D-10 が見張る）。書くのは Slice スレッドの版に合わせて |
| F-2 | 同じ id のレイヤー・Screen が 1 つのファイルにあっても直さなかった（Seat と映像だけ直していた）。手で直したファイルや複製のバグで入ると、選択・ドラッグが別のものに効く | 直した（読み込みで 2 つ目以降に新しい id を振る。見た目は変わらない。S-4 が見張る） |
| F-3 | ガイドは「⌘S = 保存」と書いていたが、実際は「別名で保存」を開く（直した） | 直した（このスレッド） |
| F-4 | ガイドの版が v0.3.8、実際の最新リリースは v0.3.9（直した）。「未リリースの変更」を含むとも書いた | 直した（D-1 が毎回見張る） |
| F-5 | キー一覧の表に T・⇧Z・⌘0・⇧⌘Y が無かった（直した）。表に同じ行（⌘O / ⌘S）が 2 つあった（直した） | 直した（D-2、D-3） |
| F-6 | W と B が同じ動き（どちらも Mesh＋Bezier）。ガイドにも「同じ」と書いてあるので食い違いではないが、重複したキー | 仕様どおり。まとめるかは Akira さんの判断（R-2） |

### 5. 使われなくなったコード・重複（整理の候補）

| ID | 内容 | 場所 | 動作が変わるか | 整理の案 |
|---|---|---|---|---|
| R-1 | （済み）`EditMode.mesh` はどのキー・ボタンからも始まらなかった（W も B も `.bezier`）。`.mesh` を消した | `EditOverlay.swift`、`AppModel.swift`、`ControlView.swift` | 変わらない | `.mesh` を消す（Preview・Slice スレッドの作業が落ち着いてから） |
| R-2 | キー W と B が同じ。ボタンの表示も W と書いてある | `AppModel.key` | 変わる（B を空けるなら） | そのまま。変えるなら決定カード |
| R-3 | Footage のフォルダの操作（新規・名前・開閉・消す・移す）と Layers のフォルダの操作が、形のそっくりな 2 組の関数（約 80 行） | `AppModel.swift` 1575〜1670 行 | 変わらない | `FolderOps`（フォルダの配列と、持ち主の id の欄を渡す共通の関数）にまとめる。S-5 が守る |
| R-4 | `AppModel.swift` が 3400 行で、Seat・Screen・レイヤー・Footage・Slice・同期・状態の言葉・点検・キーが 1 つのクラス。テストしにくい（クラスを作るのに AppKit の窓が要る） | `AppModel.swift` | 変わらない | 拡張ごとにファイルを分ける（`AppModel+Seats.swift`、`+Layers.swift`、`+Footage.swift`、`+Keys.swift`、`+Status.swift`）。中身は動かさず移すだけ。ほかのスレッドが同じファイルを触っているので、PR を出す順番を決めてから |
| R-5 | （一部済み: レイヤーの並び替え・フォルダのドロップは `LayerOrder.swift` に出して L-1〜L-7 で固定）純粋な処理（レイヤーの並び替え・フォルダ・選択の計算・Seat の割り当て）が AppModel の中にあり、データだけのテストができない | `AppModel.swift` | 変わらない | `Show` の拡張に移し、AppModel は呼ぶだけにする。移すたびにテストを足す |
| R-6 | `ControlView.swift` が 2570 行。上の段・左・右・設定・列・スライダー・ドラッグが 1 ファイル | `ControlView.swift` | 変わらない | 部品ごとにファイルを分ける（`TopBar`、`Sidebar`、`Inspector`、`Controls`（スライダー・数字・列見出し）） |
| R-7 | 列幅をドラッグする部品が一覧ごとに作られていないか（今は共通の `ColumnHeader`）。同じ働きの部品が Layers・Footage・Seat Map・Setup にある | `ControlView.swift` ほか | 変わらない | 共通の部品に寄っているか点検（U-9）。残っていれば寄せる |
| R-8 | Mac の `Show.swift` と Windows の `show.rs`・`edit.rs` に同じ規則が 2 か所 | 2 つの言語 | 変わらない | 言語をまたぐ共通化はしない。同じ試験のデータ（`cross/win-player/test/*.syncshow`）を両方が読む試験で同じ結果になるのを見張る（P-6） |

### 6. 整理を進める順番

1. 先に挙動を試験で固定する（このスレッドの PR。`Tests/SyncPlayerTests`）。
2. 動作が変わらない小さな整理を、1 件ずつ PR に分ける（R-1、R-3、R-5、R-4、R-6 の順）。ほかのスレッド（Slice・Seat・Preview・Windows）が触っているファイルは、そのスレッドに知らせて、先にマージしてもらってから出す。
3. 見た目や操作が変わるもの（R-2、F-2 の直し方）は、おすすめ付きの決定カードで Akira さんに聞く。

## English

Last updated: 2026-12-04 (main 77b8e56). Check items in [check-items.md](check-items.md) point at rows of this map by ID (S-1 and so on).

### 1. Shape of the Mac source

| Layer | What it does | Files |
|---|---|---|
| Show (data) | `.syncshow` content, reading and writing, rules for Slices, folders and Seats, Collect Files | `Show.swift`, `Settings.swift` |
| Sync | UDP beacon, clock sync, scheduled playback, loop, role switching | `Protocol.swift`, `Net.swift`, `ClockSync.swift`, `Transport.swift`, `SyncNode.swift`, `Roles.swift` |
| Rendering | Metal, corner pin, mesh, Slice shape, edge blend | `Renderer.swift`, `Warp.swift`, `MeshFit.swift`, `OutputWindow.swift` |
| Edit overlay | dragging corner / mesh / Bezier points on the preview and the Screen | `EditOverlay.swift` |
| Control window (UI) | top bar, left (Screens, Footage), middle (preview, status), right (Properties, Setup, Guide) | `ControlView.swift`, `PanelKind.swift`, `LayoutTree.swift` (layout tree, not used on screen yet), `Panel*.swift` (one file per panel; the bottom area is `PanelBottom.swift`), `ClipDetails.swift`, `SidebarShared.swift`, `CutsView.swift`, `SeatMapView.swift`, `SeatsView.swift`, `ScreensPanel.swift`, `ClipPreview.swift`, `BlenderStyle.swift`, `WarningHelp.swift`, `Lang.swift` |
| App core (state and actions) | show, selection, keys, menus, saving, Seats, Screens, layers, Footage, roles, status text, pre-show check | `AppModel.swift` (one 3,400-line file) |
| Distribution | show and footage to other machines (TCP) | `ShowShare.swift`, `FootageShare.swift`, `FootageFetch.swift` |
| Remote control | HTTP commands | `ControlPort.swift`, `ControlCommands.swift` |
| Start-up, practice | arguments, practice show, audio output | `main.swift`, `Practice.swift`, `AudioDevices.swift` |

Other platforms: Windows player `cross/win-player` (Rust, egui), shared protocol `cross/proto` (Rust), iOS follower `ios/SyncFollower` (its `Protocol`, `ClockSync` and `Net` are copies of the Mac files, compared by `ios/check-shared.sh`). Windows and iOS content belongs to their own threads; this map is Mac first.

### 2. Flows and the checks that guard them

| Flow | Steps | Check items |
|---|---|---|
| F1 Make a show | practice show or pick movies → Screen and layers appear → save | S-8, S-15, U-1 |
| F2 Add footage | add to Footage, folders, replace, remove | S-5, S-9, U-2 |
| F3 Make a Slice | select a layer → edit its rectangle, shape and points in the Slice section of Properties → check it in Preview | C-1 to C-9, U-3 |
| F4 Adjust the picture | position / scale / rotation, corner pin, mesh (follow the Slice shape), crop, mask, edge blend | C-10 to C-14, S-11, S-12, U-4 |
| F5 Assign Seats | add, rename, make this Mac a Seat, move another machine in the Seat Map | S-4, S-7, S-14, N-6, U-5 |
| F6 Sync | master / follower, clock, loop, play / stop / seek | N-1 to N-5, S-6, U-6, P-1 to P-4 |
| F7 Save and reopen | auto-save, backup, Save As, Collect Files | S-1, S-2, S-15, S-16, U-7 |
| F8 Exhibition | start order, full screen, pre-show check, warnings, remote control | D-5, U-8, P-5 |

### 3. Feature list (what is where)

See the Japanese table above (M-1 to M-22): each row gives the feature, where it is on screen, the source file, and what other platforms do. IDs are shared, so a check item can name "M-7".

M-7 stores each Slice on its layer as `Layer.cut`. Open the Slice section in Properties to edit it, or edit its existing paths in Preview. Replacing the layer's clip preserves its Slice.

### 4. Spec drift (README, guide, code, requests)

| ID | Drift | State |
|---|---|---|
| F-1 | ガイドと README に **Slice** の説明が無い（ガイドは ⌘A の行だけ。作り方・1 映像 1 つ・形・メッシュを形に合わせる、の節が無い）。Seat Map の Seat 操作の移動、フォルダの規則も一部しか書いていない | 未対応（check-docs の D-10 が見張る）。書くのは Slice スレッドの版に合わせて |
| F-2 | Duplicate layer or Screen ids in one file were not repaired (only Seat ids and clips were) | Fixed: later duplicates get new ids when reading; S-4 watches it |
| F-3 | The guide said ⌘S = Save; the app opens Save As | Fixed here |
| F-4 | The guide targeted v0.3.8; the newest release is v0.3.9 | Fixed here; D-1 checks every run |
| F-5 | Key table lacked T, ⇧Z, ⌘0, ⇧⌘Y and had a duplicate row | Fixed here; D-2 and D-3 check every run |
| F-6 | W and B do the same thing (both Mesh + Bezier). The guide says so | As specified; merging is Akira's decision |

### 5. Dead code and duplicates (cleanup candidates)

See the Japanese table above (R-1 to R-8). In short: `EditMode.mesh` is unreachable; the Footage and Layers folder actions are two near-identical sets of functions; `AppModel.swift` (3,400 lines) and `ControlView.swift` (2,570 lines) hold many unrelated jobs and are hard to test; Mac and Windows implement the same show rules twice (guarded by shared sample files, not merged).

### 6. Order of the cleanup

1. Pin the current behaviour with automatic tests first (this thread's PR).
2. Behaviour-neutral cleanups as small separate PRs (R-1, R-3, R-5, R-4, R-6), after telling the thread that touches the same file (Slice, Seat, Preview, Windows) and letting its PR merge first.
3. Anything that changes looks or operation (R-2, the way to fix F-2) is asked on a decision card with a recommendation.
