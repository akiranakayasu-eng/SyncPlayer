# SyncPlayer 核（core）の仕様 v0 / SyncPlayer Core Specification v0

[日本語](#日本語) | [English](#english)

状態 / Status: draft v0, 2026-12-08 (main 4c97b4c). コードの載せ替えはまだ行っていない。This document describes what the code does today and fixes what the single Rust core must reproduce. No code has been moved yet.
関連 / Related: [gap-analysis.md](gap-analysis.md) (差の一覧 / differences), [test-vectors.md](test-vectors.md) (試験データ / test data), [migration-order.md](migration-order.md) (載せ替えの順 / order), [../protocol.md](../protocol.md) (protocol 1), [../design/layout-schema.md](../design/layout-schema.md) (配置の木 / layout tree)

## 日本語

### 0. 核とは何か

**核（core）** は、SyncPlayer の「画面にも OS にも触らない計算」を 1 つにまとめたもの。いまは同じ規則が Swift（Mac・iOS）・Rust（Windows、`cross/proto`）・Python（Pi の箱）に重ねて書かれ、食い違いを「コピーの比較」と「共通の試験データ」で見張っている。将来はこの文書の規則を Rust で 1 回だけ書き、各 OS から呼ぶ。

核に入れるもの（A 層）と入れないもの:

| 入れる（核） | 入れない（各 OS のまま） |
|---|---|
| 1. ショーの形（`.syncshow`）の読み書きと版の移行、規則の検査 | 映像のデコードと表示（AVFoundation、ffmpeg、mpv、Metal、wgpu） |
| 2. 形の計算（Slice の形・マスク判定・メッシュ合わせ・四隅の変形の式） | 音の出力（CoreAudio、cpal） |
| 3. 同期の計算（時計合わせ、追従するマスターの選び方、時間線、クリップ内の位置、再同期の判定） | ソケット、ファイル、タイマー、スレッド |
| 4. 配布とプロトコル（メッセージの読み書き、ショー・素材の配布の手順、存在の知らせ、暗号 sp2） | 画面（SwiftUI、egui）の描き方 |
| 5. 配置の木（LayoutTree、ワークスペース） | パネルの中身の描画 |

**作りの決まり（核が守ること）**

1. **入出力を持たない。** 時刻（現在の時計の値）、乱数、ファイル、ネットワークは外から渡す。核は「入力 → 出力」の純粋な計算か、「入力を 1 つ受けて状態を進める」状態機械（state machine）にする。これで同じ入力から必ず同じ結果になり、試験データで全 OS を同時に確かめられる。
2. **数は f64（倍精度）。** JSON の数と同じ。比較は絶対誤差つき（既定 1e-9）。
3. **JSON の境界。** 核とアプリの受け渡しは、この文書の JSON の形で行う（Swift・TypeScript・Python から呼びやすい）。内部の型は自由。
4. **知らない項目は捨てずに保つ**（ショー）／**無視する**（メッセージ）。古い版・新しい版の混在を壊さない（protocol 1 の約束）。
5. **公開版を壊さない。** `.syncshow` version 3 と protocol 1 を変えない。核が返す結果は、今の Mac v0.5.4 と Windows 0.4.3 と同じ（違いは [gap-analysis.md](gap-analysis.md) に「どちらに合わせるか」つきで書く）。

### 1. ショーのモデル

正本の実装は `Sources/SyncPlayer/Show.swift`（Mac）。JSON の項目名は「cut」という古い語を保つ（画面の文言は Slice）。

```
Show     = { version:3, id, clips:[Clip], footageFolders:[Folder]?, seats:[Seat],
             loopTogether:bool=true, loopLength:number>=0=0, loopClip:clipID? , outputs, audioClip?, audioOn? }   // 末尾 3 つは「先頭の Seat の写し」。古い版が開けるように書く
Clip     = { id, path, folder:folderID? }                    // 素材 1 本。Footage の 1 行
Folder   = { id, name, open }                                // 1 段だけ
Seat     = { id, name, color:0..15?, outputs:[Screen], audioClip?, audioOn?, audioVolume?, audioDevice?, sounds:[SeatSound]? }
Screen   = { id, name, screen:int, fullscreen, hidden?, layers:[Layer], layerFolders:[Folder], blend:EdgeBlend }   // JSON の名前は OutputConfig の `outputs`
Layer    = { id, clipID, visible=true, opacity=1, name?, look:Look, mask?, maskInvert=false, folder?, cut:Cut? }
Cut(Slice) = { id, name, x,y,w,h (素材の枠の割合), shape?:[Point], paths?:[{points,open?}], open?:bool, invert?:bool }
Point    = { x, y, ox?, oy?, ix?, iy? }                      // Slice 自身の矩形の割合。o* = 出る側のベジェの取っ手、i* = 入る側
EdgeBlend= { l,r,t,b (Screen の幅・高さの割合), gamma=2.2 }
Look     = 位置・拡大・回転・四隅・メッシュ・切り取り・ぼかし ほか（DisplaySettings）  // 規則は 2 節
```

**読み込みで必ず行う正規化（Mac の `Show.init(from:)`）**。核の `Show.parse` は同じ順で同じ結果を返す。

| # | 規則 | 備考 |
|---|---|---|
| N1 | `clips` が無ければ読み込み失敗（古い「プリセット」と区別するため） | |
| N2 | `version` が無ければ 1。`seats` が空または無ければ、トップの `outputs`・`audioClip`・`audioOn` から Seat "A" を 1 つ作る | version 1〜2 |
| N3 | Seat の `id` が重なれば、後のものに新しい id を振る | 手で直したファイル対策 |
| N4 | Screen と Layer の `id` が全 Seat を通して重なれば、後のものに新しい id を振る | 選択・ドラッグが id で動くため |
| N5 | `footageFolders` に無いフォルダを指す Clip は、フォルダ無しにする | |
| N6 | `loopLength` は 0 以上。0 でなく 0.5 秒（`Show.minLoop`）未満なら 0.5。`loopClip` が `clips` に無ければ nil | |
| N7 | **Slice の移行**: 古い版は `clips[].cuts` に Slice を持ち、Layer が `cutID` で指した。各 Layer が自分のコピーを持つ。コピーには全ショーで一意の新しい id（`k1`, `k2`…、使用中を避ける）を振る。Layer 内に書かれた `cut` の id が重なれば、後のものに新 id。移行後は `clips[].cuts` を空にし、`cutID` は書かない | `Show.migrateCutsToLayers` |
| N8 | 値の範囲の丸め: 座席の音量は 0〜1、空の出力先は無し、Look は `sanitised`、Slice の矩形と点は 0〜1 に収める | Look の細目は DisplaySettings |
| N9 | 保存時は version 3。Seat の選択（この Mac がどの Seat か）はファイルに書かない | `seatID` |

**不変条件**（核の `Show.validate` が検査）: Seat・Screen・Layer・Cut の id は全ショーで一意／Layer の `clipID` は `clips` にある（無いときは、読み込みは失敗させず、表示側が「素材がない」と警告する）／Cut の矩形は 0〜1 かつ `w,h > 0`／閉じた経路は点 3 つ以上。

**素材の探し方**（パス → ファイル）は OS の都合が混ざるので核に入れない。ただし**規則**は核で決める: ショーの保存時と配布時にはパスをファイル名だけにし（`/show` の配信）、受け手はファイル名で自分の場所を探す。

### 2. 形の計算

**2.1 Slice の見える範囲（マスク）** — `SliceGeometry.swift`（Mac・iOS のコピー）、`cross/win-player/src/show.rs`・`cuts.rs`（Windows）。

- 元の矩形: `(x, y, w, h)` は素材の枠に対する割合（左上が 0,0）。
- Slice の画: 矩形を切り出した絵。縦横比 = 素材の縦横比 × w / h。
- 経路: `shape` が 1 本目、`paths[]` が 2 本目以降。**閉じた経路だけが切る**（点が 3 つ以上で `open` でない）。閉じた経路が 1 つも無ければ矩形全体が見える。
- 見える範囲 = 閉じた経路すべての**和集合**。各経路を別々に「巻き数が 0 でない（nonzero winding）」で塗って和を取る（向きが逆の経路を 1 本にまとめると穴が空くため。Mac の `SliceGeometry.Mask` のコメント）。`invert` は矩形の中での補集合。閉じた経路が無いときは `invert` も効かない。
- 曲線: `o*`/`i*` があれば 3 次ベジェ（制御点 = 点, 点の出る取っ手, 次の点の入る取っ手, 次の点）。無ければ直線。
- **核が返すもの**: 「曲線を決まった許容差で折れ線にした経路」と「点が見える範囲に入るか」。ラスタライズ（画素への塗り）は各 OS が行うので、**一致を確かめるのは判定点の内外**で、画素ではない（境界の画素の差は許す）。

**2.2 メッシュ合わせ（Slice の形にメッシュを合わせる）** — `MeshFit.swift`、`meshfit.rs`。閉じた最初の経路の外形を等間隔に取り直し（resample）、`cols × rows` の格子の端の点を外形に寄せ、中を補う。折り返しの数（`trouble`）も返す。同じ入力で同じ格子点を返すこと。

**2.3 四隅・メッシュ・ベジェの変形の式** — `Warp.swift`、`warp.rs`。点の位置から出力位置を返す式。シェーダー（GPU）の側は各 OS。核は CPU 側の式（点の求め方、メッシュの接線、`mesh_offsets`）だけを持つ。

**2.4 エッジブレンド** — 幅の割合 `l,r,t,b` とガンマから、位置ごとの透明度を返す式（`gamma` は 0.5〜4 に丸める。Mac は `Show.swift`、Windows は `show.rs` で丸める＝一致を確認）。

### 3. 同期の計算（protocol 1 の計算の部分）

正本は [../protocol.md](../protocol.md)。ここに**計算だけ**を数式で固定する。共通の試験データ: [../design/sync-vectors.json](../design/sync-vectors.json)（clock・timeline・clipPosition の 20 件）。

**3.1 時計合わせ（ClockSync）**: 返事 1 つ（t1 自分の送信、t2 マスターの受信、t3 マスターの送信、t4 自分の受信）から `rtt = (t4 − t1) − (t3 − t2)`、`offset = ((t2 − t1) + (t3 − t4)) / 2`（offset = マスターの時計 − 自分の時計）。`0 ≤ rtt < 0.5` だけを採る（0.5 ちょうどは捨てる）。直近 **120 個** を持つ。offset は **rtt が小さい 5 個** の offset の平均、rtt は最小のもの。rtt が同じなら**先に届いたもの**を先に採る（Swift の安定な並べ替え、Rust の `sort_by`、試験データがこの順）。8 個たまれば ready。マスターが変わったら捨てて 0 から。

**3.2 時間線（timeline）**: ローカル時刻 h で、止まっていれば `anchorMedia`、再生中なら `anchorMedia + max(0, h + offset − anchorHost)`。

**3.3 クリップ内の位置**: クリップの長さ L。`cycle`（共通ループ長）が正なら `min(timeline を cycle で割った余り, L)`（短いクリップは最後の絵で止まる）。無ければ `timeline を L で割った余り`。余りは常に 0 以上（負の時間線は下から回す）。

**3.4 再同期の判定**: 平滑した誤差が 4 ms を超える、または 1 回の誤差が 40 ms を超えたら、予約し直す（seek）。

**3.5 追従するマスターの選び方（Follower）**: `since` が最大のマスターに従う。別の `mid` へ替えるのは、その `since` が**今のものより大きい**とき、または今のマスターのビーコンが **5 秒を超えて**途絶えたとき（ちょうど 5 秒は途絶えと数えない）。`since` が同じで `mid` が違うマスターには替えない（フォロワーは `mid` の大小で決めない。`mid` の大小で決めるのはマスターが身を引くときだけ: `since` が大きい方、同じなら `mid` が大きい方が残る。Swift・Rust・Python で確認、G-11）。共通の試験データ: [../design/follower-vectors.json](../design/follower-vectors.json)（11 件）。替えたら時計の標本を捨て、いまの ping の `id` を世代の始まりとして覚える（それ以下の `id` の pong は古いマスターのものとして捨てる）。新しい時計が ready になるまで古い予定で再生を続け、ready 後にビーコンの予定を採る。予定は前と違うときだけ採る。入力 = ビーコン・pong・現在時刻、出力 = 「どのマスターに従うか／時計／採った予定／出す ping」。

**3.6 マスターの予定の操作**: `play` は `epoch + 1`、`playing = true`、`anchorHost = now + 0.3`、`anchorMedia = いまの位置`。`pause` は `epoch + 1`、止める。`jump` は `anchorMedia` を替えて `epoch + 1`。共通ループ `cycle` は、`loopTogether` と `loopLength`（0 = 自動）と、全機の最長クリップから決める。`cycle` が前と 0.0005 秒以内なら更新しない。更新で予定を張り直すときの `anchorHost` は、再生中なら `now + 0.3`、止まっていれば `now`。最短は 0.5 秒（`minLoop`）。

### 4. 配布とプロトコル

正本は [../protocol.md](../protocol.md)（メッセージ表、`/show`・`/footage`・`/devices` の HTTP、`h` と Bonjour の存在の知らせ、`ss`・`sa`・`se` など）。核に入れる規則:

1. **メッセージ**: 1 データグラム = JSON 1 個（UTF-8）。共通の試験データ: [../design/message-vectors.json](../design/message-vectors.json)（16 件。型の違う項目が 1 つでもあるとメッセージ全体を読まない、`null` は無い扱い、など）。`k` が `b`（ビーコン）、`p`（ping）、`q`（pong）、`h`（存在）。知らない項目・知らない `k` は無視。無い項目は書かない（`null` を書かない）。
2. **ショーの配布**: ビーコンの `sh = {id, rev, size, port}`。`rev` は配る本文の SHA-256 の先頭 16 桁（小文字の 16 進）。受け手は `rev` が替わったときだけ（1 秒に 1 回まで、失敗は 2 秒後）取り、`size` と hash を確かめてから使う。配る本文は、素材と mask のパスをファイル名だけにしたもの。
3. **素材の配布**: `GET /footage` の一覧（name・size・sha256。sha256 は計算中なら無い）、`Range`、`.part` に落として検査してから本名に替える、1 度に 1 ファイル、という手順を状態機械にする。
4. **機器の一覧**: `GET /devices` の JSON（`master` の行が先頭）。
5. **存在**（`h` / Bonjour）: 2 秒おき、6 秒聞こえなければ外す。マスターの一覧があればそちらを優先。
6. **sp2（暗号）**: 既に共通の試験データがある（[../design/sync2-vectors.json](../design/sync2-vectors.json)）。核へはそのまま移す。
7. **1 画面の機器**（`screens: 1`）の規則: マスターが機器ごとに `ss`（機器名 → Screen の id）を送り、機器は自分の Seat のその Screen だけを出す。名前が無い・id が無ければ Seat の最初の Screen。層の無い Screen は黒。

### 5. 配置の木

[../design/layout-schema.md](../design/layout-schema.md) が正本で、すでに Swift（`LayoutTree.swift`）と Rust（`layout.rs`、`layout_geometry.rs`）の 2 実装が共通の試験データ（`layout-vectors.json` 59 件、`layout-geometry-vectors.json`、`layout-fuzz-digest.txt`）で一致を確かめている。核にそのまま移す。共通 UI 土台（別スレッドの案）の核と同じ Rust にそろえる。

### 6. 核の入口（API の形）

| 入口 | 入力 → 出力 |
|---|---|
| `show_parse(json) → {show, notes[]}` | 1 節の N1〜N9。`notes` は直した所の記録（例: 「Layer の id を替えた」）|
| `show_validate(show) → [error]` | 不変条件 |
| `show_serve_body(show) → json` | 配る本文（パスをファイル名だけに）|
| `slice_mask(cut, tolerance) → {rect, polylines[], invert}`、`slice_contains(cut, point) → bool` | 2.1 |
| `mesh_fit(cut, cols, rows) → nodes? / trouble` | 2.2 |
| `ClockSync.add(t1,t2,t3,t4)`、`.offset`、`.rtt`、`.ready` | 3.1 |
| `Schedule.timeline(h, offset)`、`.clip_position(timeline, L)` | 3.2・3.3 |
| `Follower.on_beacon / on_pong / due_ping(now)` | 3.5 |
| `MasterSchedule.play / pause / jump / update_cycle` | 3.6 |
| `Message.decode / encode`、`share_*`、`footage_*`、`presence_*`、`sp2_*` | 4 節 |
| `Layout.*`、`Workspace.*` | 5 節（`layout-schema.md`）|

呼び出し方（Swift は UniFFI、Web は WebAssembly、Pi は Rust の箱）は未確認の推測を含む。実際に動かして確かめるのは [migration-order.md](migration-order.md) の段階 1。

### 7. 互換の約束

- `.syncshow` version 3 と protocol 1 を変えない。核は version 1〜3 を読み、version 3 を書く。
- Mac・Windows・iOS・Pi が混ざる展示では、核の版ではなく「protocol の番号」が合っていればよい。ただし、同期する Mac は同じアプリの版にそろえる（CHANGELOG の決まり）。
- 核を差し替えるときは、その規則の共通の試験データが全実装で通ることを条件にする。

## English

### 0. What the core is

The **core** is the part of SyncPlayer that touches neither screens nor the OS: the same rules, today written in Swift (Mac, iOS), Rust (Windows, `cross/proto`) and Python (the Pi box), kept in step by comparing copies and by shared test data. The plan is to write the rules of this document once, in Rust, and call them from every platform.

| In the core | Stays per platform |
|---|---|
| 1. The show file (`.syncshow`): reading, writing, version migration, rule checks | Video decoding and display (AVFoundation, ffmpeg, mpv, Metal, wgpu) |
| 2. Shape maths: Slice outline, mask test, mesh fit, corner-warp formulas | Audio output (CoreAudio, cpal) |
| 3. Sync maths: clock sync, which master to follow, timeline, position inside a clip, resync test | Sockets, files, timers, threads |
| 4. Distribution and protocol: message read/write, show and footage hand-over procedure, presence, sp2 encryption | How screens (SwiftUI, egui) are drawn |
| 5. The layout tree (LayoutTree, workspaces) | Drawing of panel contents |

**Design rules the core keeps**

1. **No I/O.** Time (the current clock value), randomness, files and the network are passed in. The core is a pure function or a state machine ("take one input, advance the state"), so the same input always gives the same result and one set of test data checks every platform at once.
2. **Numbers are f64**, like JSON numbers. Comparisons use an absolute tolerance (default 1e-9).
3. **JSON at the boundary.** The app and the core exchange the JSON shapes of this document (easy to call from Swift, TypeScript, Python). Internal types are free.
4. **Unknown fields are kept** (show) or **ignored** (messages), so mixed old and new versions keep working (the protocol 1 promise).
5. **Do not break the published apps.** `.syncshow` version 3 and protocol 1 stay as they are. The core returns what Mac v0.5.4 and Windows 0.4.3 return today; where implementations differ, [gap-analysis.md](gap-analysis.md) says which one wins.

### 1. The show model

The reference implementation is `Sources/SyncPlayer/Show.swift` (Mac). The JSON keeps the old word "cut" (the screen text says Slice). The shapes are the ones in the Japanese section above (`Show`, `Clip`, `Folder`, `Seat`, `Screen` (JSON key `outputs`), `Layer`, `Cut`, `Point`, `EdgeBlend`, `Look`).

**Normalisation done on every read** (Mac `Show.init(from:)`); the core's `Show.parse` returns the same result in the same order:

| # | Rule |
|---|---|
| N1 | A file without `clips` fails to read (it tells a show from an old preset). |
| N2 | No `version` means 1. No or empty `seats`: build one Seat "A" from the top-level `outputs`, `audioClip`, `audioOn` (versions 1–2). |
| N3 | Seats with the same `id`: the later ones get a new id. |
| N4 | Screens and Layers with the same `id` anywhere in the show: the later ones get a new id (selection and drag go by id). |
| N5 | A Clip that points to a Folder missing from `footageFolders` is put outside any folder. |
| N6 | `loopLength` is ≥ 0; a non-zero value below 0.5 s (`Show.minLoop`) becomes 0.5. A `loopClip` not in `clips` becomes nil. |
| N7 | **Slice migration**: older files kept Slices on the movie (`clips[].cuts`) and a Layer pointed at one with `cutID`. Each Layer gets its own copy with a show-wide unique new id (`k1`, `k2`… avoiding ids in use). Duplicate inline `cut` ids get a new id for the later ones. Afterwards `clips[].cuts` is emptied and `cutID` is no longer written. |
| N8 | Range clamps: seat volume 0–1, an empty output device means none, `Look` is sanitised, Slice rectangle and points are kept within 0–1. |
| N9 | Saving writes version 3. Which Seat this machine is (`seatID`) is never written. |

**Invariants** (checked by the core's `Show.validate`): ids of Seat, Screen, Layer and Cut are unique across the show; a Layer's `clipID` is in `clips` (if not, reading does not fail; the display side warns "footage missing"); a Cut rectangle is within 0–1 with `w, h > 0`; a closed path has at least 3 points.

**Finding footage** (path → file) depends on the OS and stays outside the core, but the **rule** is in the core: when a show is saved for hand-over (`/show`) every movie and mask path is cut to its file name, and the receiver looks files up by name in its own folders.

### 2. Shape maths

**2.1 What a Slice shows (the mask)** — `SliceGeometry.swift` (Mac, and the iOS copy), `cross/win-player/src/show.rs` and `cuts.rs` (Windows).

- Source rectangle `(x, y, w, h)`: fractions of the movie frame, (0,0) top left. The Slice picture has aspect = movie aspect × w / h.
- Paths: `shape` is the first, `paths[]` the rest. **Only closed paths cut** (3+ points, not `open`). With no closed path the whole rectangle shows.
- The visible area is the **union** of all closed paths, each filled separately with nonzero winding (merging paths of opposite winding would cut holes; see the comment in Mac `SliceGeometry.Mask`). `invert` is the complement inside the rectangle, and has no effect when there is no closed path.
- Curves: cubic Bézier when `o*`/`i*` exist (control points: the point, its out handle, the next point's in handle, the next point); straight otherwise.
- **The core returns** the outline flattened to polylines at a fixed tolerance and an inside/outside test for a point. Filling pixels stays per platform, so **agreement is checked on test points, not pixels** (boundary pixels may differ).

**2.2 Mesh fit** — `MeshFit.swift`, `meshfit.rs`: resample the outline of the first closed path evenly, pull the edge nodes of a `cols × rows` grid onto it, fill the inside, and also return the fold count (`trouble`). Same input, same nodes.

**2.3 Corner / mesh / Bézier warp formulas** — `Warp.swift`, `warp.rs`: from a point to the output position. The GPU shader is per platform; the core owns the CPU formulas (point solving, mesh tangents, `mesh_offsets`).

**2.4 Edge blend** — opacity per position from the width fractions `l,r,t,b` and gamma (`gamma` is clamped to 0.5–4: Mac in `Show.swift`, Windows in `show.rs`; they agree).

### 3. Sync maths (the calculating part of protocol 1)

[../protocol.md](../protocol.md) is the reference; here only the **calculations** are fixed. Shared test data: [../design/sync-vectors.json](../design/sync-vectors.json) (20 cases of clock, timeline, clipPosition).

**3.1 Clock sync.** From one reply (t1 own send, t2 master receive, t3 master send, t4 own receive): `rtt = (t4 − t1) − (t3 − t2)`, `offset = ((t2 − t1) + (t3 − t4)) / 2` (offset = master clock − own clock). Keep only `0 ≤ rtt < 0.5` (exactly 0.5 is dropped). Keep the last **120** samples. `offset` = mean of the offsets of the **5 shortest rtt** samples, `rtt` = the smallest. Equal rtt: the **earlier arrival** goes first (Swift's stable sort, Rust `sort_by`, and the test data). Ready after 8 samples. A new master clears the samples.

**3.2 Timeline** at local time h: paused → `anchorMedia`; playing → `anchorMedia + max(0, h + offset − anchorHost)`.

**3.3 Position inside a clip of length L.** With `cycle` > 0: `min(timeline mod cycle, L)` (a shorter clip holds its last frame); otherwise `timeline mod L`. The remainder is never negative (a negative timeline wraps from the end).

**3.4 Resync test**: re-schedule (seek) when the smoothed error exceeds 4 ms or a single error exceeds 40 ms.

**3.5 Which master to follow (Follower).** Follow the master with the largest `since`. Switch to another `mid` only if its `since` is **greater than the current one's**, or the current master's beacon has been silent for **more than 5 s** (exactly 5 s does not count). A different master with an equal `since` is not followed: a follower never breaks ties by `mid`; only a master stepping down does (larger `since` stays, tie: larger `mid`). Verified in Swift, Rust and Python (G-11). Shared test data: [../design/follower-vectors.json](../design/follower-vectors.json) (11 cases). On switching: drop the clock samples, remember the current ping `id` as the generation start (pongs with an `id` at or below it belong to the old master and are dropped). Keep playing the old schedule until the new clock is ready, then adopt the beacon's schedule, only when it differs from the current one. Input: beacons, pongs, current time. Output: which master, the clock, the adopted schedule, the ping to send.

**3.6 The master's schedule operations.** `play`: `epoch + 1`, `playing = true`, `anchorHost = now + 0.3`, `anchorMedia = current position`. `pause`: `epoch + 1`, stop. `jump`: set `anchorMedia`, `epoch + 1`. The common loop `cycle` follows from `loopTogether`, `loopLength` (0 = automatic) and the longest clip of all machines; it is not updated when it moves by 0.0005 s or less; when an update re-anchors the schedule, `anchorHost` is `now + 0.3` while playing and `now` while paused; the minimum is 0.5 s (`minLoop`).

### 4. Distribution and protocol

[../protocol.md](../protocol.md) is the reference (message table, HTTP `/show`, `/footage`, `/devices`, presence `h` and Bonjour, `ss`, `sa`, `se`…). The rules the core owns:

1. **Messages**: one datagram = one JSON object (UTF-8); shared test data: [../design/message-vectors.json](../design/message-vectors.json) (16 cases: one field of the wrong type makes the whole message unreadable, `null` counts as absent, and so on); `k` is `b` (beacon), `p` (ping), `q` (pong) or `h` (presence). Unknown fields and unknown `k` are ignored; absent fields are omitted (never `null`).
2. **Show hand-over**: beacon `sh = {id, rev, size, port}`; `rev` = first 16 lower-case hex digits of the SHA-256 of the served body. The receiver fetches only when `rev` changes (at most once a second, retry after 2 s), checks `size` and hash, then uses it. The served body has movie and mask paths cut to file names.
3. **Footage hand-over**: the `GET /footage` list (name, size, sha256; sha256 absent while computing), `Range`, download to `.part`, verify, rename, one file at a time: a state machine.
4. **Device list**: `GET /devices` JSON, master row first.
5. **Presence** (`h` / Bonjour): every 2 s, dropped after 6 s of silence; the master's list wins when present.
6. **sp2 (encryption)**: shared test data exists already ([../design/sync2-vectors.json](../design/sync2-vectors.json)); move as is.
7. **One-screen devices** (`screens: 1`): the master sends `ss` (machine name → Screen id); the device shows only that Screen of its own Seat; no name or unknown id means the Seat's first Screen; a Screen without layers is black.

### 5. The layout tree

[../design/layout-schema.md](../design/layout-schema.md) is the reference. Swift (`LayoutTree.swift`) and Rust (`layout.rs`, `layout_geometry.rs`) already agree through shared test data (`layout-vectors.json` with 59 cases, `layout-geometry-vectors.json`, `layout-fuzz-digest.txt`). Move it into the core as is, and use the same Rust as the shared UI foundation's core.

### 6. Entry points (the shape of the API)

See the table in the Japanese section 6: `show_parse / show_validate / show_serve_body`, `slice_mask / slice_contains`, `mesh_fit`, `ClockSync`, `Schedule`, `Follower`, `MasterSchedule`, `Message / share / footage / presence / sp2`, `Layout / Workspace`. How each platform calls it (UniFFI for Swift, WebAssembly for the web, a Rust box for the Pi) contains unverified assumptions; stage 1 of [migration-order.md](migration-order.md) tests them for real.

### 7. Compatibility promises

- `.syncshow` version 3 and protocol 1 do not change. The core reads versions 1–3 and writes version 3.
- In a mixed exhibition the **protocol number** must match, not the core's version; Macs that sync still run the same app version (the CHANGELOG rule).
- A rule is replaced by the core only when its shared test data passes on every implementation.
