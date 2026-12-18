# 連続値の直送（Live values）の設計 / Live Values: Direct Feed of Continuous Values

[日本語](#日本語) | [English](#english)

状態 / Status: design proposal 2026-12-18（決めること 4 つは末尾。既定で進める）。関連 / See: `docs/protocol.md`（Cue commands, Master side）, `docs/design/cue-runtime.md`。ダンス連動の構成案（claude-shared-docs `projects/tool-develop/synccue/ダンス連動構成案v0.md`）が出どころ。

## 日本語

### 何のためか
ダンサーの動き（Kinect の特徴量）で、映像の不透明度などを**連続して**動かす。`cq` は「いつ何をするか」の予約で、再送して確実に届ける命令。連続値は逆で、**最新の 1 個だけが大事で、古いものは捨ててよく、遅れが小さいほうがよい**。そこで `cq` とは別の経路にする。

### 形（案）
- メッセージ `k:"lv"`（UDP、ビーコンと同じ経路。master が送り、ノードは今の master（`mid` が一致）からだけ受ける）。
- 項目: `mid`、`seq`（送り主ごとに増える整数。小さい・同じ `seq` は捨てる）、`t`（master の時計で作った時刻。ノードは遅れの計測と古い値の破棄に使う）、`v`（`{ "<対象>": 値, … }`）。再送しない。1 通に複数の対象を入れてよい。送る頻度は 30〜60 Hz。
- 対象の名前: `cue:<Cue ID>.opacity`（0〜1）。**対象は `cue:` の層だけ**。ショーの通常の層・設定には触れない（安全のため。ダンス連動が壊れても、展示のショーは変わらない）。将来 `cue:<Cue ID>.speed` や `.volume` を足せる（知らない対象は無視）。

### ノードの受け方
1. 受信（Follower のビーコン受信、`h`・`cq` と同じ所）で、`mid` が今の master でなければ捨てる。`seq` が直近より小さければ捨てる。`t` が今より 0.25 秒より古ければ捨てる（時計 offset で換算）。
2. 範囲外: 数でない値を含む通は読めない（捨てる）。NaN・無限は捨てる。0〜1 の外は 0〜1 に切る。知らない対象は無視。1 通の対象が 16 個を超えたら、その通を丸ごと捨てる。
3. 反映: 受けた値を**その場で**層の不透明度の「目標」にする。時間をかけた平滑化はノードではしない（遅れが増えるため。滑らかさは送り側が決める）。描画は次の画面更新で最新の目標を使う。
4. 保持と戻し: 最後の更新から `ttl`（既定 0.5 秒）たったら、その値は切れたとみなし、層の**元の不透明度**（キュー自身が指定した値。`cq` の `opacity` で変えた直近の値）へ 0.5 秒かけて戻す。送り主が止まっても層が暗いまま／消えたままにならない。
5. 層ができる前の値（まだ `start` していない対象）は捨てる。層が消えたら対象も消える。

### 遅れの目標
- ノードで受けてから描くまでは **1 画面更新（60 Hz で約 17 ms）以内**を目標にする（`lv` を受けたら次のフレームに載せる）。ネットワークは同じ LAN で数 ms。
- センサから画面までの全体の目標は**計測してから決める**（Kinect の取り込みと骨格推定が最大。数十 ms の見込み）。ノードは、`t` との差から「送ってから受けるまで」を測って ping の `warn` に出せるようにする。

### 実装の順
1. 純粋な論理を `cross/proto/src/live_values.rs`（受信の受理・範囲・古い値の破棄・ttl の戻し）に書き、共通の試験データ `live-vectors.json` を規則から作る。
2. Swift に同じ論理（`LiveValues.swift`、Mac と iOS の共通ファイル）と `LiveVectorTests`。
3. `cue-runtime` の配線に、不透明度の「目標」を足す（Roles.swift・Renderer）。
4. Windows。

### 決めること（既定で進める）
1. **ttl が切れたとき**: 既定 = 元の不透明度へ戻す（0.5 秒で）。別案 = 最後の値のまま保持。
2. **対象の範囲**: 既定 = `cue:` の層の `opacity` だけ。別案 = 通常の層にも許す（安全面でおすすめしない）。
3. **経路**: 既定 = ビーコンと同じ UDP 47800（ファイアウォールの設定が増えない）。別案 = 専用ポート 47803（高頻度の通信を分けられる）。
4. **遅れの目標**: 既定 = ノード内 1 フレーム以内、全体は計測後に決める。

## English

### Why
Dancer motion (Kinect features) should drive things like a video layer's opacity **continuously**. `cq` is a reservation of "what to do when", repeated so it surely arrives. A continuous value is the opposite: **only the latest one matters, old ones may be dropped, and a small delay is what counts**. So it gets its own route, separate from `cq`.

### Shape (proposal)
- Message `k:"lv"` (UDP, the beacon route; sent by the master; a node accepts it only from the current master, `mid` equal).
- Fields: `mid`, `seq` (integer increasing per sender; a smaller or equal `seq` is dropped), `t` (time made, master clock; used to measure delay and drop stale values), `v` (`{ "<target>": value, … }`). Never repeated. Several targets per message are fine. Send at 30–60 Hz.
- Target name: `cue:<Cue ID>.opacity` (0–1). **Only `cue:` layers are targets.** Normal show layers and settings are never touched (so a broken dance link cannot change the exhibition show). `.speed` and `.volume` can follow later (unknown targets are ignored).

### How a node takes it
1. Receive (in `Follower`'s beacon receive, next to `h` and `cq`): drop if `mid` is not the current master; drop if `seq` is lower than the latest; drop if `t` is more than 0.25 s older than now (converted with the clock offset).
2. Out of range: drop non-numbers, NaN and infinity; clamp to 0–1; ignore unknown targets; a message with more than 16 targets is dropped whole.
3. Apply: the value becomes the layer's opacity **target at once**. The node does no smoothing (it adds delay; smoothness is the sender's choice). The next screen update draws the latest target.
4. Hold and return: if no update came for `ttl` (default 0.5 s) the value is treated as expired and the layer eases back over 0.5 s to its **base opacity** (what the cue itself set; the latest `opacity` from `cq`). A stopped sender never leaves a layer dark or gone.
5. A value for a layer that does not exist yet is dropped; when the layer goes, its target goes.

### Delay goals
- From receipt to drawing: **within one screen update (about 17 ms at 60 Hz)**. Network on one LAN: a few ms.
- The sensor-to-screen goal is **decided after measuring** (Kinect capture and pose estimation dominate, tens of ms expected). The node can measure send-to-receive from `t` and report it in its ping `warn`.

### Order of work
1. Pure logic in `cross/proto/src/live_values.rs` (accept, range, stale drop, ttl return) and shared vectors `live-vectors.json` made from the rules.
2. The same logic in Swift (`LiveValues.swift`, shared Mac/iOS file) with `LiveVectorTests`.
3. Add the opacity "target" to the `cue-runtime` wiring (Roles.swift, Renderer).
4. Windows.

### To decide (we proceed on the defaults)
1. **After ttl expires**: default = ease back to the base opacity (0.5 s). Alternative = hold the last value.
2. **Scope of targets**: default = opacity of `cue:` layers only. Alternative = allow normal layers too (not recommended for safety).
3. **Route**: default = the beacon's UDP 47800 (no new firewall rule). Alternative = a dedicated port 47803 (keeps the high-rate traffic apart).
4. **Delay goal**: default = one frame inside the node; the whole chain is decided after measuring.
