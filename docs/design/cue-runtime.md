# キュー命令の受信と実行の設計 / Receiving and Running Cue Commands

[日本語](#日本語) | [English](#english)

状態 / Status: design 2026-12-18（SyncCue 仕様 v0 §7 の決定が前提）。関連 / See: `docs/protocol.md` "Cue commands", `cross/proto/src/cue_msg.rs`, `Sources/SyncPlayer/CueQueue.swift`, `Sources/SyncPlayer/CueRuntime.swift`

## 日本語

### 前提（SyncCue 側の決定）
- 後入りのノードへは、master が生きているキューごとに位置を進めた `start` を `cq` で 1 回送る。ノードは状態を持たない。
- キューは Screen の既存のレイヤー構造の上に、名前 `cue:<Cue ID>` の層を動的に作って描く。位置・四隅・メッシュ・ブレンドは Screen の既存の設定をそのまま使う。終わったら層を消す。

### 流れ（Mac。iOS は共通ファイルの CueQueue・CueRuntime を使う）
1. 受信: `Roles.swift` の `Follower` のビーコン受信で、`k == "cq"` を `"h"` と同じ所で拾う（`m.mid` が今の master と同じで、時計が準備できている（`adopted`）ときだけ）。`CueQueue.offer(seq:cmd:now:offset:mySeat:)` に渡す（`offset` は `Follower` が持つ時計の offset、`mySeat` はこの機械の Seat 名）。拒否（`tooLate`・`tooFar`・`full`）は ping の `warn` に短く載せる。master が替わったら `CueQueue.clear()`。
2. 取り出し: 既存の `Follower` のタイマー（メインスレッド）で毎回 `takeDue(now: hostNow())` し、`CueRuntime.actions(for:)` で動作に直す。
3. 実行: 動作を Renderer 側が行う。`start` は Screen の最前面に `cue:<id>` の層を作り（`Layer` の `look` は Screen の既存の見え方、`clip` は素材棚から名前で探す。無ければ警告して何もしない）、`fromS` から `speed` で再生する。層は `.syncshow` に書かない（実行時だけの層）。`out` に着いたら層を消し、`CueRuntime.ended(cue:)` を呼ぶ。`fade` は `from` の不透明度を下げ `to` を上げる（長さ `durS`）。`pause` と `resume` は全キュー層に。`panic` は `pa` に従う。
4. 位置の合わせ: `start` の `fromS` は遅れを含めて進めてある。以降は、スケジュール `s` の再生と同じ仕組み（誤差 4 ms で再シーク）で、`startLocal` から数えた位置に合わせる（実装時に既存の `Transport` の位置合わせを層ごとに使えるか確かめる）。

### 決めたこと（見た目に関わる。戻しやすいので Claude が決めた）
- キュー層は、その Screen の既存の層の**最前面**に重ねる。複数キューは開始が新しい順に前へ。
- キュー命令は、自分の Seat の**全 Screen**に効く（1 画面の機器は、その機器が出している Screen）。`tg` で Seat を絞る。
- 素材は既存の素材配布で届いたものだけ。無い素材の `start` は警告して見送る。

### 試験
- 論理は `CueRuntimeTests`（Swift、CI の `mac-logic`）。受信と描画は実機（Akira さんの確認リストへ）: 2 台で同じキューが同時に始まる（ずれ最大 5 ms、ログで測る）。

### 次の作業
- 受信と実行の配線（Roles.swift・Renderer）は、Mac の画面と音に触れるので、ヘッドレスの試験を付けて Claude が実装する。Windows は `cross/win-player` に proto の `CueQueue` を組み込み、同じ設計で後続。

## English

### Premises (decided on the SyncCue side)
- For a late-joining node the master sends, per live cue, one `start` advanced to the current position as a `cq`. The node keeps no state.
- A cue is drawn as a layer named `cue:<Cue ID>`, created dynamically on top of the Screen's existing layer structure. Position, corners, mesh and blend are the Screen's existing settings. The layer is removed when the cue ends.

### Flow (Mac; iOS uses the shared files CueQueue and CueRuntime)
1. Receive: in `Follower`'s beacon receive (`Roles.swift`) take `k == "cq"` next to `"h"`, only when `m.mid` is the current master and the clock is ready (`adopted`); hand it to `CueQueue.offer(...)`. Refusals (`tooLate`, `tooFar`, `full`) go into the ping's `warn`. `CueQueue.clear()` when the master changes.
2. Take: the existing `Follower` timer (main thread) calls `takeDue(now: hostNow())` each tick and turns each into actions with `CueRuntime.actions(for:)`.
3. Run: the renderer does the actions. `start` creates a layer `cue:<id>` on top of the Screen (the Screen's own look; the clip is found by name in the footage shelf; if missing, warn and do nothing) and plays it from `fromS` at `speed`. The layer is never written to `.syncshow`. At `out` it is removed and `CueRuntime.ended(cue:)` is called. `fade` lowers `from` and raises `to` over `durS`. `pause`/`resume` act on every cue layer; `panic` follows `pa`.
4. Keeping position: `fromS` already includes the lateness; afterwards the same re-seek rule as the schedule (error above 4 ms) keeps the position (check at implementation whether `Transport`'s alignment can be used per layer).

### Decided (touches the look; easy to undo, so Claude decided)
- Cue layers go **on top** of the Screen's existing layers; newer cues in front.
- A command acts on **all Screens** of the node's Seat (a one-screen device: the Screen it plays); `tg` narrows by Seat.
- Only footage already delivered by the footage sharing; a `start` for missing footage warns and is skipped.

### Tests
- Logic: `CueRuntimeTests` (Swift, CI `mac-logic`). Receive and drawing need a real device (Akira's check list): two nodes start the same cue together (max 5 ms, measured in the log).

### Next
- Wiring receive and run (Roles.swift, Renderer) touches the Mac's picture and sound, so Claude implements it with headless tests. Windows adds proto's `CueQueue` to `cross/win-player` with the same design, later.
- Windows (done 2026-12-18): `cross/win-player/src/cues.rs` + `cross/proto/src/cue_runtime.rs` (CueRuntime, CueLayers ported). Cue layers use 8 extra picture places after the movies; each cue movie has its own ffmpeg decoder on its own clock. Not yet: cue sound (`au`), speed other than 1.
