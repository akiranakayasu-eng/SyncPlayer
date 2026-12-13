# 核への載せ替えの順序案 / Proposed Order for Moving Rules into the Core

[日本語](#日本語) | [English](#english)

状態 / Status: proposal v0, 2026-12-08（決定待ち / awaiting Akira's decision）. 関連 / See: [core-spec.md](core-spec.md), [gap-analysis.md](gap-analysis.md), [test-vectors.md](test-vectors.md)

## 日本語

### 1. 前提（決まっていること）

- 方向は「段階的に核だけ Rust 化」（Akira さん 2026-12-08 決定）。映像・音の出し方は Mac の測定のあとで決める（別スレッド、段階 5）。測る前に AVFoundation を捨てない。
- 公開版（Mac v0.5.4、Windows 0.4.3）は壊さない。`.syncshow` version 3 と protocol 1 は変えない。
- 規則を核へ替える条件は、その規則の共通の試験データ（[test-vectors.md](test-vectors.md)）が全実装で通ること。

### 2. 順序案

各段階の「やめ方」は共通: 核を呼ぶ側を 1 行で元の実装に戻せるようにしておく（切り替えの印を 1 つの設定にまとめる）。1 段階が終わるごとに、Mac の既存の試験（`swift test` の全部）、`docs/sync-measure.md` の同期の測定、Windows の試験が元と同じであることを確かめる。

| 段階 | 何を核へ | 共通の試験データ | 替わるもの | 直る差 | 終わりの条件 |
|---|---|---|---|---|---|
| **1 道を通す** | 時計合わせ、時間線、クリップ内の位置、メッセージ（G-5 を直した完全版）、追従するマスターの選び方。**すでに Rust にある物**を `cross/core`（仮の名前）に集める | `sync-vectors`（済）、`follower-vectors`、`message-vectors` | Mac の `ClockSync`・`Transport.timeline`・`Protocol` を核の呼び出しに（小さい）。iOS の同名のコピーを核に | G-1、G-5 | ① Mac・iOS・Windows が核をビルドして署名・公証・TestFlight まで通る ② WebAssembly でも同じ試験データが通る（土台の別スレッドが使える）③ `docs/sync-measure.md` の誤差が元と同じ |
| **2 ショーの形** | `Show.parse`（N1〜N9）、`validate`、`serve_body`（まず「読む」側だけ。編集は 2b） | `show-vectors` | Windows の `show.rs`・iOS の `ShowModel`・Pi の `seat_movie` の読む部分。Mac は Codable を残し、読み込みの結果を核と突き合わせる試験を足す | G-2、G-3、G-4 | 全実装が `show-vectors` に一致。公開中のショー（Akira さんの実際のファイル）を核で読み、Mac の読みと同じ内容になる |
| **2b ショーの編集** | 編集の操作（Seat・Screen・Layer の追加・複製・並べ替え、素材の差し替え）と元に戻す・やり直し | 操作の列の試験データ | Mac の `AppModel` の編集部分（約 4,300 行の一部）、Windows の `edit.rs` | （編集の食い違いを防ぐ） | **共通 UI 土台の「操作と Undo」の核と同じ設計**にする。別スレッドの土台案と合わせてから着手 |
| **3 形の計算** | Slice のマスク、メッシュ合わせ、変形の式、エッジブレンドの式 | `slice-vectors`、`meshfit-vectors`、`warp-vectors` | Mac の `SliceGeometry`・`MeshFit`・`Warp`、iOS のコピー、Windows の `cuts.rs` の計算部分・`meshfit.rs`・`warp.rs` | G-6 | 判定点の内外が全実装で一致。描画の結果は `ui-smoke` と実機で元と同じ（画素の細かい差は許す範囲を先に決める） |
| **4 状態機械と配布** | マスターの予定、ショー・素材の配布、存在の知らせ | `master-vectors`、`share-vectors`、`presence-vectors` | Mac の `Master`・`Roles`・`ShowShare`・`FootageShare/Fetch`・`Presence`、Windows の `master.rs`・`proto`、iOS のコピー全部 | G-9、G-10 | iOS の `Shared/` のコピーが無くなる。実機（Mac 2 台＋Windows＋iOS）で同期と配布が元と同じ |
| **5 Pi の箱を Rust に** | Python の箱（`syncbox.py` 約 2,600 行）の規則を核にし、箱は核＋映像（mpv か測定で決めた方法）の薄い殻に | 全部 | `syncbox.py`・`footage.py`・`sp2.py` | G-7（機能差を表にする） | 実機の箱で同期の誤差が今と同じかよい（今は 1.7 ms 程度、`docs` の測定）。**箱は未公開なので、公開版への影響は無い** |
| **6 配置の木** | LayoutTree・Workspace（すでに共通の試験データあり） | 既存 | Mac の `LayoutTree.swift`、Windows の `layout.rs` | — | 共通 UI 土台の核と同じ Rust にする（別スレッド） |

並行して（別スレッドの仕事）: 映像・音の出し方の測定（Mac の ffmpeg＋VideoToolbox、HAP、音）。結果は段階 5 の箱の映像の選び方にも効く。

### 3. 順序の理由（理想を軸にした説明）

案 v0 の順（形の計算 → ショー・同期・配布 → Pi → 配置）から、**同期の計算を段階 1 に前倒しし、形の計算を段階 3 に下げる**案。手間ではなく、危険の順で決めた。

1. **最初に確かめるのは、核を各 OS から使う「道」そのもの**（ビルド、署名・公証、TestFlight、WebAssembly）。これが通らないと後の全部が成り立たない。道を通すのに一番よい規則は、すでに Rust にあり、共通の試験データがあり、数値で正しさを測れる物（同期の計算）。万一道が通らなくても、公開版の同期の精度（0.1 ms 級）に触れずに済む。
2. **ショーの形（段階 2）が、見つかった差を一番多く直す**（G-2〜G-4）。Windows・iOS・Pi が同じ正規化で読むようになる。
3. **形の計算（段階 3）は描画と深くつながる。** 3 通りのマスターの作り方（G-6）があり、「判定点の内外で一致を確かめる」設計が実際に通るかを先に確かめる必要がある。段階 1・2 で道と形が固まってから、核の API を試験データで固める方が安全（推測）。
4. 案 v0 の順（形の計算が先）の利点は、見た目に関わる食い違いを早く無くせること。Slice は最近も直しが続いている領域なので、核へ移す間は、Slice の直しを核に入れる側と Swift 側の両方に出す負担がある（推測。段階 3 の前に Slice の仕様が落ち着いているかで決まる）。

### 4. 手間と期間（別の行。いずれも推測で、測っていない）

| 段階 | 規模の見込み（1 人・Codex 併用の目安） |
|---|---|
| 1 | 1〜2 週。ビルドと署名の確認が大半 |
| 2・2b | 2 は 2〜3 週。2b は土台の設計次第で 3〜4 週 |
| 3 | 2〜3 週 |
| 4 | 4〜6 週（コードの量が最大、実機での確認が多い） |
| 5 | 3〜4 週（映像の方法の測定の結果による） |
| 6 | 1〜2 週 |

案 v0 の予測図（段階 0〜4 で最短約 11 週、遅れて約 15 週）と合わせると、この順でも全体はほぼ同じ長さ。本当の長さは段階 1 の結果で見直す。

### 5. 各段階で Codex に出せる仕事（Issue で）

小さく・正解が決まっていて・試験で完了を確かめられる物は Codex に出す。ここで出す Issue（このスレッドで立てる）:

1. **Swift の `sync-vectors` の試験**（`Tests/SyncPlayerTests/SyncVectorTests.swift` だけを足す）。
2. **箱の ClockSync の同じ rtt の並べ方を直す**（G-1。`box/syncbox.py` と、`knownGaps` の印を消す）。
3. **`cross/proto` の `Message` に不足の項目を足す**（G-5。`message.rs` と往復の試験）。

段階 2 以降の試験データ作り（`show-vectors.json` など）は、期待値を**規則から**作る必要があるので、仕様のレビューが済んでから Issue にする（先に出すと、実装の出力を写してしまう危険がある）。

### 6. 判断してもらうこと（1 件）

**順序の選び方**: (A) この文書の順（同期 → ショー → 形の計算 …）／(B) 案 v0 の順（形の計算 → ショー・同期 …）。おすすめは A（理由は 3 節）。

## English

### 1. Premises (already decided)

- Direction: move only the core to Rust, in stages (Akira, 2026-12-08). How video and audio are produced is decided after Mac measurements (a separate thread, stage 5); AVFoundation is not dropped before measuring.
- Published apps (Mac v0.5.4, Windows 0.4.3) stay intact; `.syncshow` version 3 and protocol 1 do not change.
- A rule moves to the core only when its shared test data ([test-vectors.md](test-vectors.md)) passes on every implementation.

### 2. Proposed order

Common exit for each stage: the calling side can go back to the old implementation by flipping one switch. At the end of each stage, check that the Mac's whole `swift test`, the sync measurement of `docs/sync-measure.md` and the Windows tests are as before.

| Stage | Into the core | Test data | Replaced | Differences fixed | Done when |
|---|---|---|---|---|---|
| **1 Open the road** | Clock sync, timeline, position inside a clip, messages (complete, fixing G-5), which master to follow: **what already exists in Rust**, gathered into `cross/core` (working name) | `sync-vectors` (done), `follower-vectors`, `message-vectors` | Mac `ClockSync`, `Transport.timeline`, `Protocol` call the core (small); iOS's copies too | G-1, G-5 | ① Mac, iOS and Windows build the core and get through signing, notarization and TestFlight ② the same test data passes in WebAssembly (the UI-foundation thread can use it) ③ the error in `docs/sync-measure.md` is unchanged |
| **2 The show model** | `Show.parse` (N1–N9), `validate`, `serve_body` (the reading side first; editing is 2b) | `show-vectors` | the reading parts of Windows `show.rs`, iOS `ShowModel`, the Pi's `seat_movie`; Mac keeps Codable and gains a test comparing its reading with the core's | G-2, G-3, G-4 | every implementation matches `show-vectors`; Akira's real shows read the same through the core and through Mac |
| **2b Editing the show** | Edit operations (add, duplicate, reorder Seats, Screens, Layers; replace footage) with undo/redo | operation-sequence data | the editing part of Mac `AppModel` (part of ~4,300 lines) and Windows `edit.rs` | prevents edit divergence | **same design as the shared UI foundation's "commands and undo"**; start after aligning with that thread's proposal |
| **3 Shape maths** | Slice mask, mesh fit, warp formulas, edge-blend formula | `slice-vectors`, `meshfit-vectors`, `warp-vectors` | Mac `SliceGeometry`, `MeshFit`, `Warp`; iOS copy; Windows computing parts of `cuts.rs`, `meshfit.rs`, `warp.rs` | G-6 | test-point inside/outside agrees everywhere; rendering looks as before in `ui-smoke` and on real machines (decide the allowed pixel difference first) |
| **4 State machines and distribution** | Master schedule, show and footage hand-over, presence | `master-vectors`, `share-vectors`, `presence-vectors` | Mac `Master`, `Roles`, `ShowShare`, `FootageShare/Fetch`, `Presence`; Windows `master.rs` and `proto`; all iOS copies | G-9, G-10 | the iOS `Shared/` copies are gone; sync and hand-over on real machines (2 Macs + Windows + iOS) are as before |
| **5 The Pi box in Rust** | Turn the rules of the Python box (`syncbox.py`, ~2,600 lines) into the core; the box becomes a thin shell of the core plus video (mpv, or whatever the measurements pick) | all | `syncbox.py`, `footage.py`, `sp2.py` | G-7 (as a capability table) | on a real box, the sync error is at least as good as today's (about 1.7 ms measured). **The box is unpublished, so no published app is affected.** |
| **6 The layout tree** | LayoutTree and Workspace (shared test data already exist) | existing | Mac `LayoutTree.swift`, Windows `layout.rs` | — | the same Rust as the shared UI foundation's core (another thread) |

In parallel (another thread's job): measuring how video and audio are produced (Mac ffmpeg + VideoToolbox, HAP, audio). The result also informs the Pi box's video choice in stage 5.

### 3. Why this order (reasoned by the ideal, not by effort)

Compared with the v0 order (shape maths → show, sync, distribution → Pi → layout), this **moves sync maths up to stage 1 and shape maths down to stage 3**. The order follows risk, not effort.

1. **What must be proven first is the road itself** (build, signing and notarization, TestFlight, WebAssembly). Without it nothing later stands. The best rule for proving it is one that already exists in Rust, already has shared test data, and whose correctness is measurable in numbers (the sync maths). If the road fails, the published apps' sync precision (~0.1 ms) was never touched.
2. **The show model (stage 2) fixes the most differences found** (G-2 to G-4): Windows, iOS and the Pi read with the same normalisation.
3. **Shape maths (stage 3) is deeply tied to rendering.** There are three ways of building the mask (G-6), and the "agree on test points" design must be shown to work first. Settling the API with test data after stages 1–2 is safer (a guess).
4. The advantage of the v0 order (shape maths first) is removing look-related divergence sooner. Slices are an area still being fixed, so while it moves, each Slice fix must go to both the core side and the Swift side (a guess; it depends on whether the Slice spec has settled before stage 3).

### 4. Effort and duration (a separate line; all guesses, not measured)

Stage 1: 1–2 weeks (mostly build and signing checks). Stages 2 and 2b: 2–3 weeks, and 3–4 weeks depending on the UI-foundation design. Stage 3: 2–3. Stage 4: 4–6 (most code, most real-machine checks). Stage 5: 3–4 (depends on the video measurements). Stage 6: 1–2. Together with the v0 forecast chart (stages 0–4 about 11 weeks at best, about 15 if delayed) the total is about the same length in this order; stage 1's result will correct it.

### 5. Work for Codex (as Issues)

Small, with a fixed right answer and checkable by tests. Issues opened by this thread: (1) a Swift test for `sync-vectors` (adds only `Tests/SyncPlayerTests/SyncVectorTests.swift`); (2) fix the box's equal-rtt ordering (G-1: `box/syncbox.py` and remove the `knownGaps` mark); (3) add the missing fields to `Message` in `cross/proto` (G-5: `message.rs` and a round-trip test). Building the test data from stage 2 on (`show-vectors.json` and others) must derive expected values **from the rules**, so those Issues wait until the spec has been reviewed (opening them earlier risks copying an implementation's output).

### 6. The one decision needed

**Which order:** (A) this document's order (sync → show → shape maths …) or (B) the v0 order (shape maths → show and sync …). Recommended: A (reasons in section 3).

**配置の木の影運転 / Layout-tree shadow run (2026-12-13):** `cross/proto/tests/ui_core_shadow.rs` — 操作 36 件・乱数の指紋・種類名の写像・v1→v2 が ui-core（af6c42d）でも一致、読み込み 5 件だけ規則が違う。/ ops, fingerprint, kind mapping and v1→v2 agree through ui-core (af6c42d); only 5 loading cases differ by rule.
