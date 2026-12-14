# 核の規則と既存実装の差 / Core Rules vs. Existing Implementations

[日本語](#日本語) | [English](#english)

調べた版 / Read at: main 4c97b4c (2026-12-08). 行数は `wc -l` の値（目安）。「確認」は該当のコードを読んだ、「未確認」は読んでいない・動かしていない。Line counts are from `wc -l`. "Verified" = I read that code; "unverified" = I did not read or run it.
関連 / See: [core-spec.md](core-spec.md), [test-vectors.md](test-vectors.md), [migration-order.md](migration-order.md)

## 日本語

### 1. どの規則が、どこに、いくつあるか

記号: ● 全部ある ◐ 一部だけ（読むだけ・部品だけ） ― 無い。「コピー」は Mac のファイルを手でコピーして `ios/check-shared.sh` で同じかを見張るもの（共有コードではない）。

| 核の規則 | Mac（Swift） | iOS（Swift） | Windows（Rust） | Pi の箱（Python） | 共通の試験データ |
|---|---|---|---|---|---|
| ショーの読み込み・正規化・移行（N1〜N9） | ● `Show.swift` 929 | ◐ `ShowModel.swift`（読むだけ。Slice は旧 `cutID` も読む） | ◐ `win-player/src/show.rs` 643（読むだけ。編集は `edit.rs` ほか） | ◐ `syncbox.py` の `seat_movie`（辞書をたどって最前面の映像 1 本を選ぶだけ） | **無い**（各実装の試験だけ） |
| Slice の見える範囲（マスク） | ● `SliceGeometry.swift` 298（CGPath） | ● 同じファイルのコピー | ● `show.rs`＋`cuts.rs` 1048（画素に塗る `mask_picture`） | ― | **無い** |
| メッシュ合わせ | ● `MeshFit.swift` 197 | ― | ● `meshfit.rs` 212 | ― | **無い** |
| 四隅・メッシュ・ベジェの式 | ● `Warp.swift` 254 | ― | ● `warp.rs` 373 | ― | **無い** |
| 時計合わせ | ● `ClockSync.swift` 29 | ● コピー | ● `proto/clock.rs` 33 | ● `syncbox.py` の `ClockSync` | **sync-vectors.json（今回）** |
| 時間線・クリップ内の位置 | ● `Transport.swift` 124 | ● | ● `proto/message.rs` | ● `Timeline` | **sync-vectors.json（今回）** |
| 追従するマスターの選び方 | ● `Roles.swift` 230 | ● コピー | ● `proto/follower.rs` 123 | ● `syncbox.py` | **無い**（各実装の試験だけ） |
| マスターの予定（play・pause・jump・cycle） | ● `Master.swift` 355 | ● コピー | ● `win-player/src/master.rs` 293 | ◐ `syncbox.py`（箱がマスターになる部分） | **無い** |
| メッセージの読み書き | ● `Protocol.swift` 89 | ● コピー | ◐ `proto/message.rs` 111（G-5） | ◐ 辞書のまま | **無い**（形の例は `protocol.md`） |
| ショーの配布 | ● `ShowShare.swift` 244 | ● コピー | ● `proto/share.rs` 424 | ● `syncbox.py` | **無い** |
| 素材の配布 | ● `FootageShare/Fetch` 459 | ● コピー | ● `proto/footage.rs` 345、`serve_footage.rs` 367 | ● `footage.py` 630 | **無い** |
| 存在の知らせ（h・Bonjour） | ● `Presence*.swift` | ● コピー | ● `proto/mdns.rs` 193 | ● `syncbox.py` | **無い** |
| 暗号 sp2 | ● `Sp2.swift` 138 | ● コピー | ● `proto/sp2.rs` 130 | ● `sp2.py` 224 | **sync2-vectors.json**（4 つとも通す） |
| 配置の木 | ● `LayoutTree.swift` 247 | ― | ● `proto/layout.rs` 396 | ― | **layout-vectors.json 59 件・geometry・fuzz**（2 つとも通す） |

（Mac 以外の行数は、読んだファイルだけ書いた。iOS の `FollowerCore.swift` などは数えていない。）

### 2. 見つけた食い違い

重さ: 高 = 見た目か同期が変わる／中 = 手で直したファイルや将来の機能で壊れる／低 = いまは害が無い。「どれに合わせるか」は、公開中の Mac v0.5.4 の動きを基準にした提案。

| ID | 食い違い | 確認の仕方 | 重さ | どれに合わせるか／直し方 |
|---|---|---|---|---|
| G-1 | **時計の標本の並べ方**。rtt が同じ標本が 5 個を超えたとき、Swift と Rust は「先に届いた方」、Python（箱）は `sorted()` で (rtt, offset) の順＝offset が小さい方が先。例: 同じ rtt の 7 個が offset 7,6,5,4,3,2,1 の順に届くと、箱は 3.0、Swift と Rust は 5.0（先の 5 個）。 | `sync-vectors.json` の「equal round trips」を `box/syncbox.py` に通すと 3.0 対 5.0 で食い違う（実行して確かめた）。Rust は試験を足したが、このクラウドでは crates.io に届かず**実行していない**（CI で走る） | 低（実機では rtt がぴったり同じことはほぼ無い。推測） | **直した（2026-12-09）**: 先に届いた方に合わせ、`sorted(self.samples, key=lambda s: s[0])` にした |
| G-2 | **id の重なりの直し方**。Mac は読み込みで Seat・Screen・Layer の重なった id に新しい id を振る（N3・N4）。Windows は id が空の Layer に `auto-N` を振るだけで、重なりは直さない。iOS・Pi は直さない（iOS は未確認） | `Show.swift` の `init(from:)`、`show.rs` の `outputs_of` | 中 | Mac に合わせる。核の `Show.parse` が直す |
| G-3 | **Slice の移行で振る id**。Mac は旧形式の Slice を Layer ごとにコピーし、**新しい一意の id**（k1…）を振る。Windows は `cutID` で見つけた Slice を**同じ id のまま**コピーする（`show.rs` の `cloned()`）ので、2 つの Layer が同じ Slice の id を持ちうる | `show.rs` 427〜432 行付近、`Show.migrateCutsToLayers` | 中（id で Layer を探す編集で食い違う可能性。影響は未確認） | Mac に合わせる（N7）。核が行う |
| G-4 | **ループ設定の整え方**。Mac は `loopLength` を 0 以上・0.5 秒未満なら 0.5 に直し、`loopClip` が無い素材なら捨てる（N6）。Windows の `ShowFile` は書かれた値のまま読む | `Show.swift` 433〜435、`show.rs` の `parse` | 低（手で直したファイルだけ） | Mac に合わせる |
| G-5 | **メッセージの項目**。`cross/proto` の `Message` 型に、`screens`・`ss`・`rq`・`mv`・`scr`・`lk` の項目が無い（Mac と iOS の `Protocol.swift` には全部ある。`h` は `k` が `h` のメッセージとして同じ項目を使うので型の追加は要らない）。Windows がこれらをほかの場所で扱っているかは未確認 | `message.rs` と `Protocol.swift` を並べて確認 | 中（Windows が Seat Map の依頼 `rq`・`mv` や 1 画面の指定 `ss` を扱えるかに関わる。実機は未確認） | 核の `Message` を `protocol.md` の表そのものにする。表と型の一致を試験データで見張る |
| G-6 | **マスクを作る方法が 3 通り**。Mac と iOS は CGPath（巻き数が 0 でない塗り、経路ごと）、Windows は自前の点の内外判定で画素にする（`mask_picture`）。同じ Slice でも縁の画素が違う可能性。判定点の内外が全部一致するかは確かめていない | `SliceGeometry.swift`、`show.rs` | 中 | 核が「許容差つきの折れ線」と「点の内外」を返し、判定点の試験データで一致を確かめる（画素の一致は求めない） |
| G-7 | **機能の範囲の差**（設計どおりの差を含む）。iOS は Slice の形は出すが切り取り・ぼかし・四隅・メッシュは未対応（`protocol.md`）。Pi は 1 本の映像だけで、Slice・変形・複数レイヤーは無い | `protocol.md`、`syncbox.py` の `seat_movie` | 設計どおり | 核の段階で「どの機器がどこまで出すか」を機器の能力として表にする（核の API は全部持ち、出す側が使うかを決める） |
| G-8 | **共通の試験データが無い規則が多い**（1 節の表の「無い」）。Swift・Rust・Python の試験は各自の言語で書かれ、同じ入力を通していない | 1 節 | 高（食い違いを今は人が気づくまで見つけられない） | [test-vectors.md](test-vectors.md) の順に足す |
| G-9 | **マスターの予定の規則が 3 か所**（`Master.swift`、`master.rs`、`syncbox.py`）。数値（0.3 秒の先送り、0.0005 秒、最短 0.5 秒）は一致して見えたが、状態の遷移の全体は比べていない | 3 つを部分的に読んだ | 中 | 状態機械の試験データ（入力の列と出力の列）を作る |
| G-10 | **iOS は Mac のコピー**で、同じかを `ios/check-shared.sh` が見張る。コピーの検査は「同じ文字列か」だけで、規則の一致は確かめない | `ios/SyncFollower/Shared/` | 低〜中 | 核に替えるとコピーが無くなる（段階 2 の目標） |

**良い点（核へ移しやすい）:** 時計・時間線・暗号・配置の木は、すでに複数の言語で同じ試験データを通っている（または今回通した）ので、核へ最初に寄せやすい。

### 3. 確認していないこと

- 速度と遅延（Rust の核が Swift より遅いか速いか）は測っていない。
- Swift から Rust を呼ぶ道（UniFFI）、Web で動かす道（WebAssembly）は動かしていない。
- iOS の `ShowModel.swift` の id 重なりの扱い、`FollowerCore.swift` の中身は読んでいない。
- Windows の `edit.rs`・`folders.rs` など、編集側がショーの正規化をどう行うかは読んでいない。

## English

### 1. Which rule lives where, and how many times

Symbols: ● complete, ◐ partial (read-only or only pieces), ― none. "Copy" means a Mac file copied by hand and watched by `ios/check-shared.sh` (not shared code). The table in the Japanese section is the matrix; read it per row: Mac (Swift), iOS (Swift), Windows (Rust), Pi box (Python), shared test data. Rows: show read/normalise/migrate; Slice mask; mesh fit; warp formulas; clock sync; timeline and clip position; which master to follow; the master's schedule; message codec; show hand-over; footage hand-over; presence; sp2; layout tree.

Summary of the matrix: **only three rows have shared test data today** (sp2, layout tree, and, from this change, clock/timeline/clip position). Every other rule is checked only by each implementation's own tests.

### 2. Differences found

Weight: high = looks or sync change; medium = breaks on hand-edited files or future features; low = harmless today. "Wins" is a proposal that takes the published Mac v0.5.4 as the baseline.

| ID | Difference | Evidence | Weight | Which wins / fix |
|---|---|---|---|---|
| G-1 | **Clock sample ordering.** With more than 5 samples of equal rtt, Swift and Rust take the earlier arrivals; Python (the box) uses `sorted()` on (rtt, offset), i.e. the smaller offset first. Example: 7 equal-rtt samples arriving with offsets 7,6,5,4,3,2,1 give 3.0 on the box and 5.0 on Swift/Rust. | The vector "equal round trips" in `sync-vectors.json` run through `box/syncbox.py` gives 3.0 vs 5.0 (run and confirmed). The Rust test was added but **not run here** (no route to crates.io from this sandbox); CI runs it. | low (equal rtt is almost impossible on real hardware; a guess) | **Fixed (2026-12-09):** earlier arrival wins; `box/syncbox.py` now sorts by rtt only, stably. |
| G-2 | **Fixing duplicate ids.** Mac gives duplicated Seat, Screen and Layer ids new ids on read (N3, N4). Windows only fills empty Layer ids with `auto-N` and does not fix duplicates; iOS and Pi do not (iOS unverified). | `Show.swift` `init(from:)`, `show.rs` `outputs_of` | medium | Mac wins; the core's `Show.parse` fixes them. |
| G-3 | **Ids given during Slice migration.** Mac copies an old Slice per Layer with a **new unique id** (k1…). Windows copies the Slice found by `cutID` **with the same id** (`cloned()` in `show.rs`), so two Layers can carry the same Slice id. | `show.rs` ~427–432, `Show.migrateCutsToLayers` | medium (may break id-based editing; impact unverified) | Mac wins (N7); the core does it. |
| G-4 | **Tidying loop settings.** Mac clamps `loopLength` to ≥ 0 and 0.5 s minimum and drops a `loopClip` that is not in `clips` (N6). The Windows `ShowFile` reads the values as written. | `Show.swift` 433–435, `show.rs` `parse` | low (hand-edited files only) | Mac wins. |
| G-5 | **Message fields.** The `Message` type in `cross/proto` has no `screens`, `ss`, `rq`, `mv`, `scr`, `lk` fields (Mac and iOS `Protocol.swift` have all of them; `h` is a message with `k` = `h` using the same fields, so it needs no new type). Whether Windows handles them elsewhere is unverified. | `message.rs` vs `Protocol.swift` side by side | medium (affects whether Windows can use Seat Map requests `rq`/`mv` and the one-screen pick `ss`; not tried on a real PC) | Make the core's `Message` exactly the table in `protocol.md`; watch table and type with test data. |
| G-6 | **Three ways to build the mask.** Mac and iOS use CGPath (per-path nonzero winding); Windows uses its own point-in-polygon and paints pixels (`mask_picture`). Edge pixels may differ for the same Slice; I did not check that all test points agree. | `SliceGeometry.swift`, `show.rs` | medium | The core returns a tolerance-flattened polyline and an inside/outside test; agreement is checked on test points, not pixels. |
| G-7 | **Feature coverage differences** (some by design). iOS shows the Slice shape but has no crop, feather, corners or mesh (`protocol.md`). The Pi plays one movie only: no Slice, warp or multiple layers. | `protocol.md`, `seat_movie` in `syncbox.py` | by design | At core stage, write a capability table per device kind; the core API is complete and the presenting side decides what it uses. |
| G-8 | **Many rules have no shared test data** (the rows marked "none" above). Swift, Rust and Python tests are written per language and do not run the same inputs. | section 1 | high (a divergence is found only when a person notices) | Add them in the order of [test-vectors.md](test-vectors.md). |
| G-9 | **The master's schedule rules live in three places** (`Master.swift`, `master.rs`, `syncbox.py`). The constants (0.3 s lead, 0.0005 s, 0.5 s minimum) looked equal, but I did not compare the whole state transitions. | partial reading of all three | medium | Make state-machine test data (a list of inputs and a list of outputs). |
| G-10 | **iOS is a copy of Mac files**, watched by `ios/check-shared.sh`, which checks only that the text is identical, not that the rules agree. | `ios/SyncFollower/Shared/` | low–medium | Disappears when iOS calls the core (a goal of stage 2). |

**Good news:** clock, timeline, sp2 and the layout tree already pass shared test data in several languages (or do as of this change), so they are the easiest to move into the core first.

### 3. What I did not check

- Speed and latency (whether a Rust core is slower or faster than Swift) are not measured.
- Calling Rust from Swift (UniFFI) and running it on the web (WebAssembly) were not tried.
- I did not read how iOS `ShowModel.swift` treats duplicate ids, nor the inside of `FollowerCore.swift`.
- I did not read how the Windows editing side (`edit.rs`, `folders.rs`) normalises a show.

## 追加 / Addendum (2026-12-09)

| ID | 食い違い / Difference | 確認 / Evidence | 重さ / Weight | 合わせ方 / Wins |
|---|---|---|---|---|
| G-11 | **文書と実装**: `protocol.md` は「`since` が最大に従う（同じなら `mid` が大きい方）」と書いていたが、Swift（`Roles.swift`）・Rust（`follower.rs`）・Python（`syncbox.py`）のフォロワーは `since` が**大きいとき**だけ替え、同じ `since` では `mid` を見ない。`mid` で決めるのはマスターが身を引くときだけ（3 つとも）。 / `protocol.md` said "largest `since`, ties: larger `mid`", but all three followers switch only on a strictly larger `since` and never look at `mid`; only a master stepping down does. | 3 つのコードを並べて確認 / read side by side | 低（同じ `since` の 2 台は実際には起きにくい。推測）/ low | 実装に合わせて文書を直した（`protocol.md`、core-spec 3.5）。`follower-vectors` に 1 件 / Documentation fixed to match the code; one vector case. |
| G-12 | **箱の途絶えの長さ**: Mac・Rust は 5 秒、箱（`syncbox.py` の `Follower._on_beacon`）は **1 秒**（`now - self.last_beacon > 1.0`）。`protocol.md` は 2026-12-01 に 5 秒へ変えたと書く。中継の遅い回線で、止まった近くのマスターへ振り替わる危険（Mac で直した件）が箱には残る。 / Mac and Rust use 5 s; the box uses **1 s**. | `syncbox.py` 733〜735 行付近 | 中 / medium | **直した（2026-12-09）**: 5 秒に合わせた / **Fixed (2026-12-09):** now 5 s |
| G-13 | **箱のフォロワーは状態機械として切り出せない**: ソケット・スレッド・時計がコンストラクタに入っていて、`follower-vectors` を通せない（Swift・Rust は通せる形）。 / The box's follower owns sockets, a thread and the clock in its constructor, so `follower-vectors` cannot run on it. | `syncbox.py` `class Follower` | 中 / medium | 段階 5（箱を核の殻にする）で解消。それまでは箱の試験で別に確かめる / resolved in stage 5; until then covered by the box's own tests |

| G-14 | **Swift の追従は状態機械として切り出せない**（`Roles.swift` の `Follower` はソケット・タイマー・`Transport` に結びつく）ので `follower-vectors` を Swift で通せない。時計・時間線・クリップ内の位置は、`SyncNode.wrap` を純粋な関数に出して通した。 / The Swift `Follower` is tied to sockets, a timer and `Transport`, so `follower-vectors` cannot run on it; clock, timeline and position inside a clip run through `SyncNode.wrap`, now a pure function. | `Roles.swift` | 中 / medium | 核の段階 1（核の `Follower` を呼ぶ形にする）で解消 / resolved in stage 1 when Swift calls the core's `Follower` |
| G-15 | **Windows のマスクは経路を「偶奇」で塗っていた**（Mac・iOS は巻き数が 0 でない塗り）。自分と交わる形（五芒星など）の中央が Windows だけ抜けた。`slice-vectors.json` の「五芒星」で見つけ、`mask_picture` を巻き数が 0 でない塗りにして直した（Windows の試験が `slice-vectors.json` を通す）。 / **The Windows mask filled each path even-odd** (Mac/iOS: nonzero winding), so the middle of a self-crossing shape (a pentagram) was empty on Windows only. Found by the pentagram case of `slice-vectors.json`; fixed by filling `mask_picture` with nonzero winding (the Windows test runs `slice-vectors.json`). | `show.rs` | 低 / low | 解消 / fixed (G-6 の一部) |
