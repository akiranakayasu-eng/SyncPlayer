# AGENTS.md

[日本語](#日本語) | [English](#english)

## 日本語

Codex など自動のエージェントが、このリポジトリで作業するときの決まり。仕様の正本は Issue の本文。

### 構成
- `Sources/SyncPlayer/` Mac 版（Swift、macOS 13 以上）。`Tests/SyncPlayerTests/` Mac のロジック試験
- `cross/win-player/`（Windows、Rust）と `cross/proto/`、`ios/`: **Issue が名指ししたときだけ**触る（担当は別のスレッド）
- `docs/map.md`（機能と仕様の地図）、`docs/check-items.md`（チェック項目表）、`docs/protocol.md`、`docs/sync-player-guide.md`

### 実行するコマンド
```
swift build
swift test
python3 tools/check-docs.py
sh ios/check-shared.sh
```
画面の確認 `bash tools/ui-smoke.sh` は ffmpeg が要る（Mac 上で動かせるときだけ。動かせなければ PR に「実行できず」と理由を書く）。CI（`test` ワークフロー）と同じものを手元で通してから PR を出す。

### 決まり
1. 作業ブランチは `codex/<Issue番号>-<短い名前>`。main に直接 push しない。PR は小さく、1 つの PR に 1 つの話だけ
2. 不具合を直すときは、必ず自動テストと `docs/check-items.md` の行（あれば回帰項目）を足す。直したことを `CHANGELOG.md` の「未リリース」に日英で 1 行足す
3. 試験を消す・止める・緩めて通すことは禁止。`XCTExpectFailure` は、直さずに残すと決めた穴だけ、理由つきで使う
4. アプリの見た目・操作を変える修正は PR にせず、Issue に「Codex→Claude:」で提案を書いて止まる（見た目の好みと操作は Akira さんの判断）
5. 公開リポジトリなので、Issue・PR・README・docs は日本語と英語の併記（先頭に切り替えリンク）。コードのコメントとコミットメッセージは対象外
6. 秘密情報・個人情報・Wi-Fi の情報を書かない。実機の箱（10.7.157.223）には何も送らない。ネットワークの試験は 127.0.0.1 と専用のポートだけ
7. `.github/workflows/release*.yml`、署名・公証の設定、`tools/make-app.sh` は触らない
8. 分からないこと・迷うことは Issue に「Codex→Claude:」で質問し、推測で直さない

## English

Rules for automated agents (Codex and others) working in this repository. The Issue text is the source of truth for what to do.

### Layout
- `Sources/SyncPlayer/`: the Mac app (Swift, macOS 13+). `Tests/SyncPlayerTests/`: logic tests
- `cross/win-player/` (Windows, Rust), `cross/proto/`, `ios/`: touch **only when the Issue names them** (other threads own them)
- `docs/map.md` (feature and spec map), `docs/check-items.md` (check table), `docs/protocol.md`, `docs/sync-player-guide.md`

### Commands
```
swift build
swift test
python3 tools/check-docs.py
sh ios/check-shared.sh
```
`bash tools/ui-smoke.sh` needs ffmpeg and a Mac; if it cannot run, say so in the PR. Run what CI (`test` workflow) runs before opening a PR.

### Rules
1. Branch `codex/<issue number>-<short name>`; never push to main. Small PRs, one topic each
2. Every bug fix adds an automatic test and a row in `docs/check-items.md` (a regression item), plus one bilingual line under "Unreleased" in `CHANGELOG.md`
3. Never delete, skip or loosen a test to get green. `XCTExpectFailure` only for a gap that is knowingly left, with its reason
4. A fix that changes how the app looks or is operated is not a PR: write a proposal on the Issue ("Codex→Claude:") and stop (looks and operation are Akira's call)
5. Public repository: Issues, PRs, README and docs are bilingual Japanese + English (switch links on top). Code comments and commit messages are exempt
6. No secrets, personal data or Wi-Fi details. Send nothing to the real box (10.7.157.223); network tests use 127.0.0.1 and a dedicated port only
7. Do not touch `.github/workflows/release*.yml`, signing / notarization settings or `tools/make-app.sh`
8. When unsure, ask on the Issue ("Codex→Claude:"); do not guess
