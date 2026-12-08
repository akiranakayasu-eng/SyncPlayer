---
title: SyncPlayer の UI を Blender 式に動かせる設計（可否と設計案 v0）
作成: 2026-12-07（スレッド「Blender 式に UI を移動できる設計を調べる」）
対象: Mac（Swift/SwiftUI）と Windows（Rust/egui）。iOS・Pi は対象外
状態: 調べと設計のみ。コードは書いていない
---

# 結論

**できる。** Mac も Windows も、画面は「固定の配置」で組んであるだけで、パネルの中身はすでに別々の部品になっている。足りないのは「配置を木（ツリー）のデータとして持ち、描き分ける層」。これを足せば、分割・結合・入れ替え・タブ化・保存・ワークスペース・別窓への切り離しが順に載せられる。いちばん大きな準備は、いま 1 つの塊になっている左の列（Sidebar）と右の列（Inspector）を「パネル 1 つ = 1 種類」に分けること。

# 1. 現在の構成（読んだ所）

Mac `Sources/SyncPlayer/ControlView.swift`（main 0457087 時点）の `ControlView.body`（29〜135 行）は固定の並び:
上の段（TopBar）／左 Sidebar（幅 `ui.sidebarWidth`）／まん中（Preview + PreviewBar、その下に Screens・Seat Map・Audio・Debug のタブ）／右 Inspector（Properties・Setup・Guide のタブ）。隠すのは `ui.hideLeft / hideRight / hideStatus` の 3 つだけ（⌘0・⌥⌘0・⇧⌘Y）。タブの並び替えは `BlenderTabs(reorderKey:)` が UserDefaults に順番を保存している。別窓は Seat Map・設定・素材をまとめる等が `NSWindow` + `NSHostingView` で出ている（`AppModel.showSeatMapWindow` など）。

Windows `cross/win-player/src/panels.rs` は egui 0.37 の `egui::Panel`（top / left / right / bottom / Central）を `main` の描画関数で並べている。egui は eframe でなく自前の `egui_winit` + wgpu（`ui.rs`）。設定は `Prefs`（`hide_left`、`left_width`、`bottom_tab` など Mac の ui.* と同じ名前の対応）。

## パネル（エリアの種類）の候補

| 種類 | 今ある場所（Mac） | 分け方 |
|---|---|---|
| Preview | まん中上（PreviewView + PreviewBar） | そのまま 1 つ。Metal の重い部品なので同時に 1 枚だけ（Blender は同種を何枚も置けるが、ここは 1 枚から） |
| Layers | Sidebar の tab 0 の下半分 | Sidebar から切り出す |
| Screens（出力の一覧） | Sidebar tab 0 の上半分、まん中下のタブ（ScreensPanel）にも | 2 か所にある。1 種類にそろえる |
| Footage | Sidebar tab 1 | 切り出す |
| Properties（Layer / Screen） | Inspector の Properties | Inspector から切り出す |
| Slice（Cuts エディタ） | Properties の中の Slice 欄 | 段階 3 以降で独立（いまは Properties の一部） |
| Seat Map | まん中下タブ + 別窓 | すでに `embedded:` で両対応 |
| Audio | まん中下タブ | そのまま |
| Debug（状態） | まん中下タブ | そのまま |
| Setup / Guide | Inspector のタブ | 切り出す |
| TopBar（役・再生・時刻） | 最上段 | 固定の「ヘッダ」として動かさない（Blender の Top Bar と同じ扱い） |

# 2. 設計（Mac）

## 2.1 データ（Mac と Windows で同じ形）

```
Layout   = { version, root: Node }
Node     = Split{ axis: h|v, ratio: 0.05–0.95, a: Node, b: Node }
         | Area { tabs: [PanelKind], active: Int, collapsed: Bool }
Workspace = { id, name, icon, layout: Layout, locked: Bool }
```
JSON で保存し、**Mac と Windows で同じスキーマ**にする（既存の `docs/design/sync2-vectors.json` と同じやり方で、共通のテスト用データを Swift と Rust の両方で読んで同じ結果になるのを確かめる）。操作は純粋な関数（木 → 木）: `split` `join` `swap` `moveToTab` `resize` `close` `maximize`。最小幅・最小高さ、重いパネルの重複禁止、壊れた JSON は既定に戻す、はここで守る。画面を使わないので試験を厚く書ける。

## 2.2 描画
`ControlView.body` の HStack を「木を再帰で描く View」に置き換える。各 Area は上にタブ行（既存の `BlenderTabs` を流用。ドラッグで他の Area にタブごと移す）、下にパネルの中身。パネルの中身は「種類 → View」の登録表（registry）を 1 つ持ち、既存の View をそのまま呼ぶ。状態は今と同じ `AppModel` を全員で共有するので、別の窓に出しても同期の心配はない。

## 2.3 操作（Blender に合わせる所と、Akira さんの決まりで変える所）
- **分割**: Area の隅から内側へドラッグ。方向はドラッグの向き（Blender と同じ）。
- **結合**: 隅から隣の Area へドラッグ。消える側に暗い覆いが出る。
- **入れ替え**: ⌘（Windows は Ctrl）を押しながら隅から別の Area へドラッグ（Blender は Ctrl+ドラッグ）。
- **タブ化・ドッキング**: タブ名をつかんで他の Area の真ん中に落とすとタブに入る、縁に落とすとそこで分割（Blender 4.x と After Effects・Premiere に近い）。
- **種類の切り替え**: Area 左上のアイコンのメニューで種類を選ぶ（Blender のエディタタイプ）。アイコン優先の決まりに合わせ、文字は出さずツールチップに。
- **最大化**: ポインタが乗っている Area を ⌘↩ で全面に出す／戻す（Blender は Ctrl+Space。mac の ⌃Space は入力ソース切り替えと衝突するので使わない）。
- **別窓に切り離す**: Area のメニュー「新しい窓に出す」。窓は `NSWindow` + `NSHostingView`（Seat Map の窓と同じ作り）。窓の位置・大きさ・中の Layout を保存。
- 数値はクリックで編集、Light/Dark のみ、高コントラスト（枠の線と分割の境目を 3:1 以上）は今の決まりのまま。
- 境目は今の `WidthHandle`/`HeightHandle` と同じ青いハイライトの線に統一。

## 2.4 ワークスペース（メニューに追加）
メニュー **View ▸ ワークスペース**（Windows は View/表示 ▸ Workspace）に次を出す。上段にもアイコンのタブ列（現在のは強調、名前はツールチップ）。
- 一覧（⌘1〜⌘6 で直接切り替え、⌥⌘← / ⌥⌘→ で前後。Blender の Ctrl+PageUp/Down に相当。⌃1〜9 は mac の Mission Control と衝突するので避ける）
- 「いまの配置を新しいワークスペースとして保存…」「名前を変える」「複製」「削除」「この配置を既定に戻す」「すべて初期に戻す」
- 「配置をロック」（本番用。誤ってドラッグしても崩れない）
- 「配置を書き出す／読み込む…」（JSON。Mac と Windows の間で持ち運べる）

保存先は **この Mac／PC ごと**（今の `ui.*` と同じ。Seat ごとに画面の大きさが違い、ショーのファイルを機器に依存させたくないため）。ショーには入れない。編集しても初期のワークスペースは「初期に戻す」で戻る。切り替え時にパネルの選択（Layer・Screen の選択）や再生は止めない（配置だけが変わる）。
現在の `ui.hideLeft/Right/Status` と ⌘0・⌥⌘0・⇧⌘Y は、いまのワークスペースの「左端／右端／下の Area をたたむ」に読み替えて残す（キーを変えない）。

## 2.5 ワークフローを想定したワークスペース（初期の 6 つ）
SyncPlayer の作業の流れ（`docs/map.md` の F1〜F8）に沿う。各配置は「幅の比」で書いた初期案。

| # | 名前 / アイコン | 流れ | 配置（左 → 右、上 → 下） |
|---|---|---|---|
| 1 | 取り込み（📥） | F1・F2 素材を入れる、フォルダ分け、配る | 左 45%: Footage（広く）。中 35%: Footage の Preview/Info。右 20%: Layers。下: Debug は畳む |
| 2 | 編集（🎞） | F1・F3 レイヤーを重ねる・名前・目・順番・音 | 左 22%: Layers（上）+ Footage（下）。中 50%: Preview。右 28%: Properties（Layer）。下: Audio タブ。**いまの標準の見た目に近い** |
| 3 | Slice（✂） | F3 1 つの素材を複数の素材として扱う | 左 15%: Layers（細く）。中 55%: Preview（最大）。右 30%: Properties の Slice を広く（Slice エディタを独立エリアにしたとき） |
| 4 | 調整（📐） | F4 位置・大きさ・四隅・メッシュ・マスク・エッジブレンド | 左 15%: Layers + Screens。中 60%: Preview。右 25%: Properties（Layer と Screen を並べて表示） |
| 5 | 配置（🗺） | F5・F6 Seat・機器・同期 | 上 60%: Seat Map（広く）。下 40%: Screens + Setup（機器の表）。右: Properties は畳む |
| 6 | 本番（▶） | F8 展示・本番再生・点検 | 左 70%: Preview（大きく）。右 30%: Debug（状態）+ Seat Map（小）。Footage・Properties は無し。**ロック付き**。TopBar の再生・役・時刻は常に出る |

前回使ったワークスペースを起動時に復元。ショーを開いたとき自動で切り替える設定はしない（勝手に配置が変わらないため）。展示モードで起動したときだけ「本番」に入る（既存の展示起動の引数と同じ扱いにするのは段階 4 で決める）。

# 3. Windows への移し方
- **データとスキーマ・操作関数は同じ**（Rust 側に `layout` モジュールを足し、共通のテスト用 JSON を読む）。
- **描画**: 今の `egui::Panel` の 4 本（`panels.rs` の 718〜735 行付近）を、木を再帰で描く関数に置き換える。左・右・下・中央の中身は既に `left()` `right()` `bottom()` `preview()` の関数なので、種類 → 関数の登録表に直す。egui の標準部品（`allocate_ui_at_rect`）で矩形を切って描く。
- **ライブラリを使うか**: egui_dock（docs.rs の案内では 0.21 が egui 0.36 対応。このプロジェクトは egui 0.37 なので、対応版が出ているかは**未確認**）と egui_tiles があるが、(1) Mac と同じスキーマ・同じ操作にしたい、(2) egui のバージョンが先に進んでも追従に縛られたくない、(3) Blender 式の「隅から分割・結合」は両ライブラリに無い、ので**自前で作る案をおすすめ**。ライブラリは、ドラッグの当たり判定の参考に読む。
- **別窓への切り離し**は Windows の方が重い。いまは自前の `egui_winit` + wgpu で窓 1 つ分だけを組んでいるので、窓ごとに surface と egui 状態を持つ必要がある。段階 5 は Mac を先にし、Windows は「同じ Layout を別モニターに出す全画面の第 2 窓」から（工数は Mac の 1.5〜2 倍の見込み。推測）。
- メニューは Windows 標準（`winmenu.rs`）。キーは ⌘ を Ctrl に読み替え。

iOS・Pi は編集画面を持たない（フォロワー、1 画面）ので対象外。Pi の状態ページ（`box/statuspage.py`）も対象外。

# 4. 進行中のスレッドとの衝突と、段階

衝突が出る場所は主に **`ControlView.body`（29〜135 行）、`Sidebar`（790 行〜）、`Inspector`（2430 行〜）、`BlenderTabs`**（Windows は `panels.rs` の描画関数）。担当は、Preview・Layers・Footage の UI、Seat Map・Screens、Slice・Properties、縦タブ、Windows の各スレッド。中身（パネルの内側）を直す変更は、登録表を通すだけなので衝突しない。衝突するのは「外側の組み方」を触る変更。

| 段階 | 何を足す | 終わると使えること | 衝突と対策 | 実装を渡す先 |
|---|---|---|---|---|
| 0 | Sidebar と Inspector を 1 パネル 1 種類の View に切り出し、種類 → View の登録表を作る。見た目は変えない | 何も変わらない（準備） | 他スレッドが Sidebar/Inspector を直している間は競合する。**小さな PR に分け、先に出して他スレッドに rebase してもらう**。切り出しは移動だけで中身は変えない | Claude（画面で見た目が変わらないことを確かめる必要がある） |
| 1 | Layout の木・操作関数・JSON・共通のテスト用データ（Swift と Rust）。**画面に出さない** | 試験で配置の正しさが守られる | 衝突なし（新しいファイルのみ） | **Codex**（見た目が変わらず、試験で完了を確かめられるため。AGENTS.md の 4 番に当たらない） |
| 2 | 木を描く（既定の Layout = いまの見た目）。境目のドラッグ、タブの移動、たたむ。保存・復元 | 境目を動かす、パネルのタブを別の場所に移す、配置が残る | `ControlView.body` を差し替える。ここだけは**他スレッドの body 変更を一時止める**（1〜2 日） | Claude |
| 3 | 隅からの分割・結合、入れ替え、種類メニュー、最大化 | Blender 式の編集が一通り | Area 内のタブ行を触る。縦タブのスレッドと調整 | Claude |
| 4 | ワークスペース（メニュー・タブ列・⌘1〜6・保存・初期 6 つ・ロック・書き出し） | ワークフロー別の切り替え | 衝突なし（メニューと新しい部品） | Claude（初期配置の数値は Codex でも可） |
| 5 | 別窓に切り離し（Mac） | 別画面にパネルを出す | 窓の保存。Seat Map の窓を新方式に統合 | Claude |
| 6 | Windows 版の 2〜4 を移植、別窓は第 2 窓 | Windows でも同じ | Windows スレッドと調整 | Windows スレッド |

工数の目安（推測）: 段階 0 約 0.5 日、1 約 1 日、2 約 2〜3 日、3 約 2 日、4 約 1〜2 日、5 約 2 日（Mac）。Windows は各段階の 1.5〜2 倍。**ここまでが理想形の見積もりで、手間が少ない順ではない。**

# 5. 先行例の要点（事実と推測を分ける）

事実（Blender マニュアル。docs.blender.org の検索結果の要約で確認。ページ本文を直接開くことはこの環境ではできなかった）:
- 分割: エリアの隅にカーソルを置くと十字になり、内側へドラッグで新しいエリア。方向はドラッグの向き（Tab で縦横切替）。
- 結合: 隅から外側へドラッグ。消えるエリアが暗く覆われる。古い版は同じ辺の長さのエリア同士だけ。
- 入れ替え: Ctrl+左ドラッグで隅から別エリアへ。同じ窓の中なら隣り合っていなくてもよい。
- 4.3 のマニュアルは「Docking」の節を設け、エリアを別のエリアの真ん中へドラッグすると置き換える（入れ替え）と書く。
- 新しい窓: View ▸ Area ▸ Duplicate Area into New Window。
- 出典: [Blender 4.3 Areas](https://docs.blender.org/manual/id/4.3/interface/window_system/areas.html)、[2.93 Areas](https://docs.blender.org/manual/en/2.93/interface/window_system/areas.html)。

事実（docs.rs の検索結果）: egui_dock 0.21.0 は egui 0.36、0.19 は egui 0.34 とペア（[egui_dock 0.21.0](https://docs.rs/crate/egui_dock/0.21.0)）。egui_tiles は横・縦・グリッド・タブ・ドラッグでドッキングを持つ（[egui_tiles](https://docs.rs/crate/egui_tiles/^0.1)）。egui との対応表は未確認。

推測（記憶による。出典は開いていない）: Blender のワークスペースは上のタブで切り替え、Ctrl+PageUp/PageDown で前後、画面配置と編集モードを .blend に保存する。Ctrl+Space でエリア最大化。Premiere・After Effects は Window ▸ Workspace で保存・リセットでき、パネルのつまみをドラッグして落とす位置でドッキング・タブ化が決まる。実装前に公式ページで確かめる。

# 6. 決めてほしい点
Claude が決めた小さな点: 保存先は機器ごと（ショーに入れない）、⌘1〜6 と ⌥⌘←→、最大化は ⌘↩、Windows は自前実装。いずれも後で変えやすい。
Akira さんに聞く点は 1 つ: 段階 0 と 1 をいま始めるか（スレッドへの返事に決定カード）。
