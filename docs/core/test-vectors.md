# 共通の試験データ（vectors）の形 / Shared Test Data ("Vectors") Format

[日本語](#日本語) | [English](#english)

状態 / Status: draft v0, 2026-12-08. 関連 / See: [core-spec.md](core-spec.md), [gap-analysis.md](gap-analysis.md), [migration-order.md](migration-order.md)

## 日本語

**共通の試験データ**とは、「入力」と「期待する出力」を JSON に書いたファイル。Swift・Rust・Python の試験が同じファイルを読んで、同じ結果になるかを確かめる。1 つの規則を直すと、全部の言語の試験が同時に赤くなるので、食い違いを人が気づく前に見つけられる。

### 1. 今あるもの（流儀の元）

| ファイル | 件数 | 通す実装 | 流儀 |
|---|---|---|---|
| `docs/design/layout-vectors.json` | 59 件 | Swift `LayoutTreeTests`、Rust `layout_vectors.rs` | `name`・`input`・`op`・`expect`（できない操作は `expect: null`）。既定の配置と、壊れた文字列の読み込み（`text`）も入る |
| `docs/design/layout-geometry-vectors.json` | あり | Swift `LayoutGeometryTests`、Rust `layout_geometry.rs` | 窓の大きさから各エリアの矩形を返す（数値） |
| `docs/design/layout-fuzz-digest.txt` | 1 行 | Swift `LayoutFuzzTests`、Rust `layout_fuzz.rs` | 種つきの乱数で作った操作の列を両方で回し、結果の要約（hash）が同じかを見る。**期待値を人が書かなくてよい**代わりに、片方の間違いが両方に入る（同じ乱数の使い方をする）ことは見えない |
| `docs/design/sync2-vectors.json` | あり | Swift `Sp2Tests`、Rust `sp2_vectors.rs`、Python `test_sp2.py`（iOS はコピー） | 暗号の鍵・UDP の中身。項目ごとに名前を付けた固定値 |
| `docs/design/sync-vectors.json` | 20 件（今回） | Rust `sync_vectors.rs`、Python `test_sync_vectors.py`、Swift `SyncVectorTests` | 下の形 |

### 2. 形（version 1）

```jsonc
{
  "_doc": "何の試験データか（日英）。どこで作ったか",
  "version": 1,
  "tolerance": 1e-9,          // 数の比較の絶対誤差。ファイルごとに決める
  "cases": [
    { "name": "一意な短い名前（英語）",
      "op": "clock",          // 実装が呼ぶ入口の名前（core-spec 6 節の表）
      "input": { ... },       // 入口の引数
      "expect": { ... },      // 期待する出力。拒否される入力は null
      "note": "任意の説明",
      "knownGaps": { "box": "G-1" }   // 任意: この実装は既知の差で外す（理由の ID つき）
    }
  ]
}
```

決まり:

1. **期待値は、規則（[core-spec.md](core-spec.md)）から作る。** 試験の対象の実装の出力を写さない（写すと、その実装の間違いが固定される）。手で書くか、`tools/gen-*-vectors.py` のような**実装とは独立した**作成スクリプトで作り、スクリプトを一緒に置く（`tools/gen-sync-vectors.py` の例）。
2. **入口の名前（`op`）と JSON の形は核の API と同じ**にする。実装は、`op` ごとに自分の関数へ渡す薄い読み出し役（runner）だけを持つ。
3. **数の比較は絶対誤差**（`tolerance`）。桁を丸めた文字列で比べない。整数・真偽・文字列はそのまま。
4. **比べ方は「値」で、文字列の並び（バイト）ではない。** JSON の項目の順や空白は問わない。ただし「`null` を書かない」「知らない項目は残す／無視する」は、読み書きの往復の試験で見る。
5. **新しい id** が出る入力（重なった id の修正）は、期待値に `"$new"` と書く。runner は「その位置が、ほかの id と重ならない空でない文字列」であることだけを確かめる。決まった id（`k1`、`k2`…）はそのまま書く。
6. **既知の差は黙って外さない。** 外すときは `knownGaps` に `{ 実装名: G-番号 }` を書き、[gap-analysis.md](gap-analysis.md) に行を持つ。直したら印を消す。印の無い失敗は CI を赤くする。
7. **件数の下限を試験に書く**（`cases.len() >= N`）。ファイルが空になって何も確かめない状態を防ぐ。
8. **画面を使う確認の代わりにはしない。** 核が返すのは座標・判定・数。見た目（画素）は `tools/ui-smoke.sh` と Akira さんの確認に残る。

### 3. 作る試験データの一覧と順

| # | ファイル（予定） | 中身 | 入力 → 出力 | 通す実装 | 状態 |
|---|---|---|---|---|---|
| 1 | `sync-vectors.json` | 時計・時間線・クリップ内の位置 | 標本の列 → offset・rtt・ready／予定と時刻 → 位置 | Rust・Python・Swift | **済（3 言語）** |
| 2 | `follower-vectors.json` | 追従するマスターの選び方 | 出来事の列（ビーコン〔mid・since・予定〕、pong、時刻）→ 従うマスター・採った予定・出す ping の id | Rust（済）。Swift は G-14、箱は G-13 で、核の `Follower` に替わるまで不可 | **済（11 件）** |
| 3 | `master-vectors.json` | マスターの予定 | 操作の列（play・pause・jump・ループ設定・最長クリップの変化）→ 予定（epoch・anchor・cycle） | Swift・Rust・Python | 未 |
| 4 | `message-vectors.json` | メッセージの読み書き | JSON 文字列 → 読んだ項目／書き戻した JSON（`null` なし、知らない項目の扱い）。`protocol.md` の表の全項目 | Rust・Swift（済）。箱は辞書のまま扱うので対象外 | **済（16 件。G-5 は #467）** |
| 5 | `show-vectors.json` | ショーの読み込み・正規化・移行 | ショーの JSON（version 1・2・3、旧 `cutID`、重なった id、無いフォルダ、ループの値）→ 正規化したショー＋直した所の記録 | 全部（Win・iOS・Pi は読む部分だけ） | 未（G-2〜G-4 を見つける） |
| 6 | `slice-vectors.json` | Slice の見える範囲 | Slice ＋ 判定点の列 → 内外（真偽）。折れ線にした点数と許容差。`invert`・開いた経路・複数経路・ベジェ | Swift・Rust（iOS はコピー） | **データ済（22 件・3534 点、`tools/gen-slice-vectors.py`）。Swift と Windows の試験を足した（Windows で G-15 を見つけて直した）** |
| 7 | `meshfit-vectors.json`・`warp-vectors.json` | メッシュ合わせ・変形の式 | Slice と格子の大きさ → 格子点／点 → 出力位置（許容差 1e-6） | Swift・Rust | 未 |
| 8 | `share-vectors.json` | ショー・素材の配布 | ショーの本文 → `rev`・`size`、配る本文（ファイル名だけ）／`/footage` の一覧と `Range` の要求 → 返事／`.part` の継続の判断 | 全部 | 未 |
| 9 | `presence-vectors.json` | 存在の知らせ | 聞こえた `h`・Bonjour の列と時刻 → 一覧（6 秒で外れる、マスターの一覧が優先） | 全部 | 未 |
| 10 | `layout-*`、`sync2-vectors.json` | 既存 | — | 既存のまま | 済 |

順の理由は [migration-order.md](migration-order.md)。

### 4. 実装側の置き方

- Swift: `Tests/SyncPlayerTests/` に `…VectorTests.swift` を足し、`../../docs/design/<file>` を読む（`LayoutTreeTests` と同じ）。
- Rust: `cross/proto/tests/<name>_vectors.rs` で `include_str!`（`layout_vectors.rs` と同じ）。
- Python: `box/test_<name>_vectors.py`（`test_sp2.py` と同じ）。
- CI: Swift は `mac-logic`、Rust は `proto` ジョブ、Python はこの変更で `docs` ジョブに `box/` の試験全体（150 件）を足した（これまで CI で走っていなかった）。

## English

**Shared test data** ("vectors") are JSON files of inputs and expected outputs. The Swift, Rust and Python tests read the same file and must agree. When one rule changes, the tests of every language go red together, so a divergence is found before a person notices.

### 1. What exists (the style to follow)

| File | Cases | Run by | Style |
|---|---|---|---|
| `docs/design/layout-vectors.json` | 59 | Swift `LayoutTreeTests`, Rust `layout_vectors.rs` | `name`, `input`, `op`, `expect` (`expect: null` for a refused operation); also the default layout and loading of broken text |
| `docs/design/layout-geometry-vectors.json` | yes | Swift `LayoutGeometryTests`, Rust `layout_geometry.rs` | rectangles of every area for a window size (numbers) |
| `docs/design/layout-fuzz-digest.txt` | 1 line | Swift `LayoutFuzzTests`, Rust `layout_fuzz.rs` | a seeded random operation sequence run on both, comparing a digest. **No hand-written expectation**, but a mistake shared by both (same random use) stays invisible |
| `docs/design/sync2-vectors.json` | yes | Swift `Sp2Tests`, Rust `sp2_vectors.rs`, Python `test_sp2.py` (iOS is a copy) | keys and UDP bodies; named fixed values |
| `docs/design/sync-vectors.json` | 20 (this change) | Rust `sync_vectors.rs`, Python `test_sync_vectors.py`, Swift `SyncVectorTests` | the form below |

### 2. The form (version 1)

See the JSON sketch in the Japanese section (`_doc`, `version`, `tolerance`, `cases[]` with `name`, `op`, `input`, `expect`, optional `note` and `knownGaps`).

Rules:

1. **Expected values come from the rules** ([core-spec.md](core-spec.md)), never copied from the implementation under test (that would freeze its bugs). Write them by hand or with a script that is **independent of every implementation**, and keep the script next to the data (example: `tools/gen-sync-vectors.py`).
2. **`op` and the JSON shapes are those of the core API.** An implementation only needs a thin runner that passes each `op` to its own function.
3. **Numbers are compared with an absolute tolerance** (`tolerance`), never as rounded strings. Integers, booleans and strings are compared as they are.
4. **Compare values, not bytes.** JSON key order and whitespace do not matter. "No `null`" and "keep or ignore unknown fields" are checked by round-trip cases.
5. A **new id** (fixing a duplicate) is written `"$new"` in the expectation; the runner only checks that the position holds a non-empty string that collides with no other id. Fixed ids (`k1`, `k2`…) are written as they are.
6. **Known differences are not skipped silently.** Mark `knownGaps` with `{ implementation: G-number }` and give it a row in [gap-analysis.md](gap-analysis.md); remove the mark when fixed. A failure without a mark turns CI red.
7. **Tests assert a minimum case count** (`cases.len() >= N`), so an emptied file cannot pass by checking nothing.
8. **They do not replace screen checks.** The core returns coordinates, decisions and numbers; looks (pixels) stay with `tools/ui-smoke.sh` and Akira's eyes.

### 3. The files to build, in order

Same table as the Japanese section: 1 `sync-vectors.json` (done; Swift runner is an Issue); 2 `follower-vectors.json` (which master to follow); 3 `master-vectors.json` (schedule operations); 4 `message-vectors.json` (every field of the `protocol.md` table; will expose G-5); 5 `show-vectors.json` (read, normalise, migrate; will expose G-2 to G-4); 6 `slice-vectors.json` (inside/outside of test points; will expose G-6); 7 `meshfit-vectors.json`, `warp-vectors.json`; 8 `share-vectors.json` (show/footage hand-over); 9 `presence-vectors.json`; 10 the existing layout and sp2 files. Why this order: [migration-order.md](migration-order.md).

### 4. Where each runner lives

- Swift: add `…VectorTests.swift` to `Tests/SyncPlayerTests/` and read `../../docs/design/<file>` (as `LayoutTreeTests` does).
- Rust: `cross/proto/tests/<name>_vectors.rs` with `include_str!` (as `layout_vectors.rs`).
- Python: `box/test_<name>_vectors.py` (as `test_sp2.py`).
- CI: Swift runs in `mac-logic`, Rust in the `proto` job; this change adds the whole `box/` test suite (150 tests, which CI did not run before) to the `docs` job.


追加（2026-12-16）/ Added: `cue-vectors.json`（キュー命令 `cq` の読み書き 10 件と、受け側の待ち行列 16 件。`tools/gen-cue-vectors.py`、Rust の試験 `cross/proto/tests/cue_vectors.rs`。仕様は `docs/protocol.md` の案）。
Swift の runner（`CueVectorTests`）を追加（#531）/ Swift runner `CueVectorTests` added (#531).
追加（2026-12-18）/ Added: `master-out-vectors.json`（master が送るもの: ビーコン 2・ポン 5・送出 6 件。`tools/gen-master-out-vectors.py`、Rust の試験 `cross/proto/tests/master_out_vectors.rs`）。
追加（2026-12-18）/ Added: `live-vectors.json`（連続値 `lv`: 読み書き 4・規則 13 件。`tools/gen-live-vectors.py`、Rust の試験 `cross/proto/tests/live_vectors.rs`）。
