[日本語](#日本語) | [English](#english)

## 日本語

# 動かせる UI の自動チェック体制

目的: パネルを自由に配置でき、ワークスペースを切り替えられる UI（設計案 ui-layout/設計案v0.md）を、Akira さんが目で確かめなくても、Claude だけで漏れなく確かめる。組み合わせは爆発するので、**全部を試すのでなく、規則を決めて機械に大量に試させる**。

### 5 つの層

| 層 | 何を確かめるか | 方法 | 段階 | 状態 |
|---|---|---|---|---|
| 1 配置データ | 分割・結合・入れ替え・タブ移動・閉じる・保存と読み込みで、規則（Preview 1 つ、空の Area なし、比率 0.05〜0.95、同じ種類は 1 回、Area が窓を隙間なく埋める）が崩れない。壊れた・古いデータは標準の配置に戻る | 共通データ（`layout-vectors.json`）を Swift と Rust が同じ答えで返す。乱数の操作 600 通り × 60 手を Swift と Rust が**同じ生成器**で流し、規則と往復を毎手確かめ、終わりの状態の指紋（`layout-fuzz-digest.txt`）が一致する（`LAYOUT_FUZZ=30000` で長時間版） | 1 | 共通データは #454、乱数の性質テストと指紋はこの PR（G-1〜G-3） |
| 2 描画の幾何 | どんな窓の大きさでも、各 Area に最小の幅・高さが残る。境目のつまみが重ならない。タブ行が溢れたら畳む | `rects(width:height:)` を 320〜3840 px を細かく刻んで、乱数の木と標準・ワークスペース 6 つに当てる（純粋な計算なので画面なしで速い） | 2 | 段階 2 の PR と一緒に |
| 3 場面画像 | 全パネル種類 × 代表の配置 × 窓の大きさ × Light/Dark を画面の外で描き、はみ出し・重なり・空白・文字切れ・コントラストを調べ、前回の画像と並べて差を出す | `ImageRenderer` による場面（既存の `IconCentreTests`・`CaptionCentreTests` と同じ方法）を CI に画像として残す。比較は画素差の割合と「空白でない」「枠に収まる」の条件 | 2 以降 | 段階 2 の後 |
| 4 ファジング | ドラッグ・分割・結合・ワークスペース切替のランダムな列を数万回流し、落ちない・規則違反が出ない・保存して読み直した配置が同じ | 層 1 と同じ生成器に、ワークスペース操作とロックを足して `LAYOUT_FUZZ` で回す。失敗は種（seed）と操作列をログに出し、再現できる | 2〜4 | 層 1 の生成器が土台 |
| 5 実画面 | 本物のアプリで代表の手順（タブをつかんで別の Area へ、境目を動かす、⌘1〜6 でワークスペース、保存して再起動）が通る | `tools/ui-smoke.sh`（CI の `ui-smoke`）に配置の命令を足す。実際のドラッグは Pro の画面操作で撮って見る | 2〜4 | 段階 2 以降 |

失敗したときは、ログ・種・画像が CI の成果物（Artifacts）に残る。

### Akira さんに残す項目（目で見て好みを決めるものだけ）
- 境目のつまみの見た目・太さ、ドロップ位置の強調の色、アニメーションの有無
- 初期の 6 つのワークスペースの配置が使いやすいか（設計案 2.5）
- タブの並びとアイコンの好み
上のうち機械で確かめられること（溢れない・重ならない・最小の大きさ・コントラスト）は、先に機械が確かめて、通ったものだけを渡す。

### 作る順番と担当
1. **段階 1（この PR）**: 層 1。Swift の `LayoutTree.swift`、Rust の `layout.rs`、共通データ、試験（#454）。この PR が乱数の性質テストと 2 言語の指紋を足す。
2. 層 2〜5 の部品のうち、純粋な計算（最小の大きさ・つまみの重なり・場面の画素検査の道具）は Codex に出す（Issue、`owner:codex`）。
3. 段階 2（木を描く）と同時に層 2・3・5。描画のコードを書く側が、同じ PR で試験も書く。
4. 段階 4（ワークスペース）で層 4 を広げる。

### 規則（回帰項目）
Akira さんが指摘した配置の不具合は、必ず (1) 共通データか性質テストの規則、(2) `docs/check-items.md` の G の行、のどちらにも足す。

## English

# Automatic checks for the movable UI

Goal: for the UI where panels can be placed freely and workspaces switched (design draft ui-layout/設計案v0.md), let Claude alone check everything without Akira looking at the screen. The combinations explode, so **we do not try them all: we fix the rules and let machines try huge numbers of cases.**

### Five layers

| Layer | What it checks | How | Stage | State |
|---|---|---|---|---|
| 1 Layout data | Split, join, swap, move tab, close, save and load never break the rules (one Preview, no empty area, ratio 0.05–0.95, each kind once, areas tile the window exactly). Broken or old data falls back to the standard layout | One shared file (`layout-vectors.json`) answered identically by Swift and Rust; 600 random sequences × 60 steps made by the **same generator** in Swift and Rust, rules and round trip checked at every step, and the end-state fingerprint (`layout-fuzz-digest.txt`) must match (`LAYOUT_FUZZ=30000` for a long run) | 1 | shared data is #454; the random property test and fingerprint are this PR (G-1 to G-3) |
| 2 Drawing geometry | At any window size every area keeps a minimum width and height; divider handles never overlap; a tab row that overflows collapses | `rects(width:height:)` swept finely from 320 to 3840 px over random trees, the standard layout and the six workspaces (pure arithmetic, fast, no screen) | 2 | with the stage 2 PR |
| 3 Scene images | Every panel kind × representative layouts × window sizes × Light/Dark is drawn off screen; look for overflow, overlap, blank areas, clipped text and contrast; compare with the previous image | Scenes through `ImageRenderer` (the way `IconCentreTests` and `CaptionCentreTests` already work), kept as CI images; comparison by pixel-difference share plus "not blank" and "fits its frame" conditions | 2 on | after stage 2 |
| 4 Fuzzing | Tens of thousands of random drags, splits, joins and workspace switches: no crash, no rule broken, a saved and reloaded layout is identical | The layer 1 generator plus workspace and lock operations, run via `LAYOUT_FUZZ`; a failure prints the seed and the operation list so it can be replayed | 2–4 | built on the layer 1 generator |
| 5 Real screen | The real app passes the representative flows (drag a tab to another area, move a divider, ⌘1–6 workspaces, save and relaunch) | Layout commands added to `tools/ui-smoke.sh` (CI `ui-smoke`); real drags on the Pro through screen control, with screenshots | 2–4 | stage 2 on |

On a failure the log, the seed and the images stay in the CI artifacts.

### What is left for Akira (only taste that needs eyes)
- Look and thickness of divider handles, colour of the drop highlight, animations or not
- Whether the six starting workspaces are comfortable to use (design draft 2.5)
- Tab order and icon taste
Whatever a machine can check among these (no overflow, no overlap, minimum size, contrast) is checked first, and only what passes is handed over.

### Order and owners
1. **Stage 1 (this PR):** layer 1: Swift `LayoutTree.swift`, Rust `layout.rs`, shared data, tests (#454). This PR adds the random property test and the two-language fingerprint.
2. The pure-arithmetic parts of layers 2–5 (minimum sizes, divider overlap, pixel-check helpers for scenes) go to Codex (Issue, `owner:codex`).
3. Layers 2, 3 and 5 arrive with stage 2 (drawing the tree); whoever writes the drawing code writes its tests in the same PR.
4. Layer 4 grows with stage 4 (workspaces).

### Rule (regression items)
Any layout bug Akira reports is added both to (1) the shared data or a property-test rule and (2) a G row in `docs/check-items.md`.
