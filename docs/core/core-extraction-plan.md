# 共有の核を独立リポジトリへ切り出す計画 / Plan: Extracting the Shared Core into Its Own Repository

[日本語](#日本語) | [English](#english)

状態 / Status: proposal v0, 2026-12-16（Akira さん 2026-12-16 決定「B: 2 製品＋共有の核」に基づく案。切り出しの実行は新アプリの最初のコミットの前）/ based on the 2026-12-16 decision "B: two products + a shared core". Related: [core-spec.md](core-spec.md), [migration-order.md](migration-order.md)

## 日本語

### 1. 目的と前提
- 展示向け SyncPlayer とリアルタイム演出向けの新アプリが、同じ核（`cross/` の proto・cue-core、今後の osc-core・timeline-core・calib-core）を使う。
- 実装の順番は今の A（同期→ショー→形）のまま変えない。切り出しは順番を変えず、置き場所だけ変える。
- nodebase・ui-core と同じ規則を核にも適用する: アプリ固有の違いはプラグイン（呼び出し側）で足す。核にアプリ名・アプリ固有の処理を入れない。核の改良は核のパッケージ自体を直す。

### 2. 境界検査（今回入れた）
- `tools/check-core-boundary.py` を CI の `docs` ジョブに追加。`cross/` のうちアプリ（win-player）以外のクレートについて、(a) アプリのクレートや核の外への path 依存が無い、(b) ソースに `tools/core-boundary-words.txt` の語（アプリ名・アプリ専用の枠組み）が無い、を調べる。
- 新アプリの名前が決まったら、その名前を語の一覧に足す（検査の回避・語の削除は禁止）。今は 0 件。
- 範囲外（次の案）: Swift / TypeScript 側の呼び出しコードの検査。核の外なので対象にしない。

### 3. 切り出しの手順
1. **名前と置き場**: 独立した公開リポジトリ（案: `sync-core`。MIT/Apache-2.0、README は和英併記）。名前はアプリ名を含めない。決めるのは Akira さん。
2. **履歴つきで移す**: `git subtree split`（または filter-repo）で `cross/proto`・`cross/cue-core` と `docs/core`・`docs/design/*-vectors.json`・生成スクリプトを履歴ごと移す。SyncPlayer 側は移したあと `Cargo.toml` の依存を git の版固定（`rev` か tag）にする。`cross/win-player` は SyncPlayer に残る。
3. **版固定**: 核は SemVer。アプリは tag か `rev` で固定して取り込む（ui-core を proto の dev-dependency に入れた方式と同じ）。互換が切れる変更は major を上げる。
4. **保存形式の移行**: 核が持つ形式（`.syncshow` version 3、protocol 1、試験データの `format` 番号）は、版ごとに「読める版の範囲」を docs に書き、major を上げるときは移行関数と移行の試験データを核に同梱する。アプリ固有の設定は `app.<appId>` 欄に別に持ち、核は中身を知らずに保存・読み込みする。
5. **試験の置き場**: 共通の試験データと runner（Rust・wasm）は核側。Swift の runner と実機の試験はアプリ側（核の試験データを版固定で取り込む）。
6. **CI**: 核側に `test`（cargo test・clippy）、`wasm`（Node で試験データ）、`boundary`（今回の検査）。アプリ側は核の版を上げる PR で自分の試験を回す。
7. **やめ方**: 切り出し後も、SyncPlayer が核を相対 path で読む形に 1 コミットで戻せるようにしておく。

### 4. 順序と担当
- 切り出しは新アプリの最初のコミットの前。その前に cue-core（#522）・osc-core（#523）が入るなら、先に入れてから移す（移したあとに追加でも構わない）。
- 保存形式の移行の試験データは、核の最初の major 更新までに用意すればよい。
- 担当: この Rust 核のスレッド。実行前に Akira さんの判断が要るのはリポジトリ名だけ。

## English

### 1. Purpose and assumptions
- The exhibition SyncPlayer and the new real-time performance app share one core (`cross/` proto and cue-core now; osc-core, timeline-core and calib-core later).
- The implementation order stays A (sync → show → shapes). Extraction changes only where the code lives.
- Same rules as nodebase and ui-core: app differences are added by plugins (the caller). No app names or app-specific logic in the core. Improve the core package itself.

### 2. Boundary check (added now)
- `tools/check-core-boundary.py`, run in the CI `docs` job. For every crate under `cross/` except apps (win-player) it checks (a) no dependency on an app crate or a path outside the core, and (b) no word from `tools/core-boundary-words.txt` (app names, app-only frameworks) in the sources.
- When the new app's name is decided, add it to the word list (never evade the check or delete words). Currently 0 findings.
- Out of scope for now: Swift / TypeScript caller code (outside the core).

### 3. Extraction steps
1. **Name and home**: a separate public repository (proposal: `sync-core`, MIT/Apache-2.0, bilingual README). The name has no app name. Akira decides.
2. **Move with history**: `git subtree split` (or filter-repo) for `cross/proto`, `cross/cue-core`, `docs/core`, `docs/design/*-vectors.json` and the generators. SyncPlayer then depends on the core pinned by git `rev`/tag. `cross/win-player` stays in SyncPlayer.
3. **Version pinning**: SemVer; apps pin a tag or `rev` (the same way ui-core is pulled into proto's dev-dependencies). Breaking changes bump major.
4. **Format migration**: for the formats the core owns (`.syncshow` v3, protocol 1, vector `format` numbers) the docs state the readable version range per release; a major bump ships a migration function and migration vectors in the core. App-specific settings live in `app.<appId>`; the core round-trips them without understanding them.
5. **Where tests live**: shared vectors and runners (Rust, wasm) in the core; Swift runners and device tests in the app (pinning the core's vectors).
6. **CI**: core repo has `test` (cargo test, clippy), `wasm` (vectors in Node) and `boundary`. Apps run their own tests in the PR that bumps the core version.
7. **Rollback**: keep a one-commit way to make SyncPlayer read the core by relative path again.

### 4. Order and owner
- Extract before the new app's first commit. If cue-core (#522) and osc-core (#523) land first, move them too (adding them later is fine).
- Migration vectors are needed by the core's first major bump.
- Owner: this Rust core thread. Akira's decision is needed only for the repository name.
