# SyncPlayer sync protocol 1

The wire protocol Mac v0.3.7 speaks, written down so other OSes (Windows, iOS, Linux/Pi) can follow a Mac master. Source of truth is `Sources/SyncPlayer/Protocol.swift`, `Roles.swift`, `ClockSync.swift`, `Transport.swift`; this file mirrors them. Reference implementation for non-Mac: `cross/proto` (Rust).

Rule: all machines in one show must speak the same *protocol number*. Mac app versions must still match each other as before. A change that older machines cannot read bumps the protocol number.

## Transport
- UDP, one JSON object per datagram (UTF-8). Unknown fields are ignored; absent optional fields are omitted (not `null`).
- **Beacon** (port 47800): master → everyone. Sent every 0.2 s to the subnet broadcast address, to 127.0.0.1, and to each `--to` address (unicast, for networks that drop broadcast and for iOS). A Mac master whose broadcast address is the default 255.255.255.255 also sends it to the directed broadcast address of each up wired, Wi-Fi and bridge interface (`en*`, `bridge*`), re-read every 5 s, because 255.255.255.255 leaves by the default route only; with `--broadcast` given, only the named addresses are used.
- **Clock** (port 47801): follower ⇄ master, unicast. The follower sends pings from any free port to the master's address (the beacon's source address) on 47801; the master replies to the ping's source.
- Times are seconds (f64) on each machine's own monotonic host clock (Mac: `CMClockGetHostTimeClock`). Machines never compare wall clocks except `since`.

## Messages (field `k`)
| k | from | fields |
|---|---|---|
| `b` beacon | master | `s` (schedule), `mid` (master id), `since` (wall-clock time this master took over; newest wins), `file`, `ident`, `name`, `ver`, `sa` (seat assignments: machine name → seat name; the named machine switches to that seat), `se` (`[seat name, screen id]` or `[seat name, screen id, layer id]` the master is editing while it looks at another seat; the machine of that seat selects that screen and layer) |
| `p` ping | follower | `id` (1, 2, … per master), `t1` (follower send time), `dur` (longest clip, s), `name`, `ver`, `err` (ms), `warn`, `file`, `seat`, `sc` (false: the seat is only the default, not chosen; the master may move it off a taken seat), `os` ("mac" / "win" / "ios" / "linux", so the master can show the device kind), `screens` (optional, 1 = a one-screen device: Pi box, iOS; it plays only one screen of its seat), `rq` (optional, `[nonce, op, seat name, argument]`: a follower asks the master to add (`add`), copy (`dup`), rename (`ren`, argument = new name) or delete (`del`) a seat, or `odup` / `omv` (argument = target seat id) / `orn` (argument = new name) / `odel` a screen (the 3rd item is then the screen id), or `scol` (argument = label colour index 0–15) a seat's theme colour (`Seat.color` in the show); sent for ~10 s, taken once per nonce; the master changes the show and hands it out as usual), `mv` (optional, `[machine name, seat name]`: a follower asks the master to move that machine to that seat; sent for ~10 s, the master takes each new request once and then says it in `sa`) |
| `q` pong | master | `id`, `t1` (echoed), `t2` (master receive time), `t3` (master send time) |

Schedule `s`: `epoch` (int, bumps on every play/pause/jump), `playing`, `anchorHost` (master host seconds), `anchorMedia` (media seconds at anchorHost), `cycle` (optional common loop length in s).

## Finding a master without broadcast (added 2026-12-05, still protocol 1)
- iPhones and iPads cannot send or hear broadcast without an entitlement Apple grants on request. So every master (Mac, iOS) also announces itself by Bonjour: service type `_syncplayer._udp`, port = the clock port (47801), name `SyncPlayer <first 8 characters of mid>`.
- The iOS app browses for it, and while it hears no master it sends a ping (`id` 0, `name`, `ver`, `os` "ios") to each master found, once a second. Pongs with `id` 0 are dropped.
- A master sends its beacon by unicast to every device whose pings say `os` "ios" (or, from an older iOS app, whose `ver` ends with "-ios"), on the beacon port of the ping's source address, until that device has been silent for 10 s. Others keep hearing the broadcast.
- `--to` still works and is still needed across networks (Tailscale).

## Clock sync (follower)
`rtt = (t4 − t1) − (t3 − t2)`, `offset = ((t2 − t1) + (t3 − t4)) / 2` with t4 = follower receive time. Drop samples with rtt < 0 or ≥ 0.5 s. Keep the last 120 samples; offset = mean of the offsets of the 5 shortest-rtt samples. Ready after 8 samples. Ping every 0.1 s until 40 samples, then every 0.5 s. A pong whose `id` is not above the id at the time this master was adopted belongs to an earlier master: drop it.

## Following a master
- Follow the master with the largest `since`. Switch to a different `mid` only if its `since` is greater than the current one's, or the current one has been silent for more than 5 s (a master with an equal `since` is not followed; the larger-`mid` tie-break is only for a master deciding whether to step down) (1 s until 2026-12-01: a 1 s gap on a relayed link made followers flip to a stopped master nearby).
- On switching: reset the clock samples, remember the current ping id as the generation start. Keep playing the old schedule until the new clock is ready, then adopt the beacon's schedule.
- Adopt a new schedule only when it differs from the current one.

## Where the picture is
- Timeline (not wrapped) at local time h: if not playing, `anchorMedia`; else `anchorMedia + max(0, h + offset − anchorHost)`.
- A clip of length L shows: with `cycle` c > 0, `min(timeline mod c, L)` (shorter clips hold the last frame); without, `timeline mod L`.
- Re-schedule (re-seek) when the smoothed error passes 4 ms or a single error passes 40 ms.

## Show file
`.syncshow` JSON, version 3 (see `Show.swift`); movie and mask paths may be relative to the show file (a "Collect Files" folder). Followers only read it.

### Pivot (Mac, 2026-12-11; optional, Windows/iOS can ignore it, still protocol 1)
`look.pivot` (optional, `[u, v]`, a place in the layer's picture, 0...1 across the movie, as mapped by the corner pin): the point scale and rotation turn about. Absent = the middle of the four corners (the old behaviour). Place: `c = H(corners).map(u, v)` instead of the mean of the corners; the rest of the layer place formula (`c + turn(p - c) + pos`) is unchanged.

### Slices (called Cuts until 2026-12-05; added 2026-12-03; Mac, Windows and iOS 0.3.0 (no crop, feather or warp there yet), not yet the Pi box; still protocol 1)
`clips[].cuts` (optional, array): `{ "id", "name", "x", "y", "w", "h", "shape"?, "invert"? }`. The rectangle `x,y,w,h` is a fraction of the movie frame (0,0 = top left). `shape` (optional, at least 3 points, closed): `{ "x", "y", "ox"?, "oy"?, "ix"?, "iy"? }` in fractions of the cut's own rectangle; `ox,oy` / `ix,iy` are the Bezier handles out of / into the point (absolute, same space; absent = straight side). A layer with `cutID` shows only that cut, fitted like a movie of the cut's aspect (movie aspect × w / h): the picture is that rectangle, the outline is its mask (inside shows; `invert` swaps), and the layer's own crop / feather / warp apply to the cut's picture. One decoder per movie as before. Followers that do not know cuts show the whole movie.

**Closed paths (2026-12-04, still protocol 1).** A cut can hold several paths. The first stays in `shape` (as before); further paths are `paths` (optional array of `{ "points": [same point objects as shape], "open"?: true }`). `open: true` on a path (`"open": true` on the cut itself for the first path, since `shape` is a plain array) marks a line that is still being drawn: **only closed paths cut** (a closed path has at least 3 points and no `open` flag). A layer shows what is inside **any** closed path (their union); `invert` swaps inside and outside of that union. A file without `paths` and `open` is one closed path, as before. Older versions read only `shape`, so they show the first path (an open first path with 3+ points looks closed to them). The mesh fit follows the first closed path; "fit the frame to the shape" uses the box around all closed paths.

**A Slice belongs to its layer (2026-12-05, still protocol 1).** The Slice is no longer stored on the movie: a layer has an optional `cut` object (the same fields as an entry of `clips[].cuts` above, with `id` unique in the whole show) and shows only that Slice; `clips[].cuts` and the layer's `cutID` are **no longer written**. A layer with no `cut` shows the whole movie. Opening an older show moves each Slice onto the layers that pointed at it by `cutID` (each layer gets its own copy and a new unique `id`, a `cutID` that points at nothing is dropped, and the movies' `cuts` are emptied), so nothing looks different. Versions from before this change read neither `cut` nor the missing `cuts`, so they show the whole movie. The JSON keys keep the old word "cut" for compatibility; only the screen text says "Slice" (Akira 2026-12-05). Deleting a layer deletes its Slice; a layer added from Footage starts without one; Replace Clip keeps the layer's Slice.

## Show sharing (added 2026-12-01, still protocol 1)
The master hands its show (seats, screens, layers; not the footage) to every follower, so a seat added on the master appears on every follower without copying files. Decided by Akira 2026-12-01.

- **Beacon field `sh`** (optional): `{ "id": show id, "rev": first 16 hex chars of the SHA-256 of the served bytes, "size": bytes, "port": 47802 }`. Present only while the master has a show open. Old followers ignore it.
- **Fetch**: the follower opens TCP to the beacon's source address on `sh.port` and sends `GET /show HTTP/1.0\r\n\r\n`. The master answers `HTTP/1.0 200 OK`, `Content-Type: application/json`, `Content-Length`, then the bytes, and closes. Anything else is 404. Read-only, no key, at most 1 MB, at most 8 connections at once (at most 4 of them footage downloads); the master closes a connection 3 s after it opens (one deadline for the whole connection, not per read). A follower gives up a fetch after 5 s in all.
- **What is served**: the open show as saved, with every movie and mask path cut to its file name (followers cut them again on receipt) (so no home folder names leave the machine, and the follower looks the files up by name). Same JSON otherwise; `rev` changes on every save.
- **Follower**: when `sh.rev` differs from the show it has from this master, fetch (not more than once a second; retry after 2 s on failure), check `size` and the hash, then use it as the show: same seats and layouts; the seat the follower chose is kept by show id as before. Footage is looked up by file name in the folder of the follower's own show (Mac/Windows: the last show opened there; iOS: that show's folder, else Documents), then the usual places. A missing movie goes in the ping's `warn` (`素材がない: name`).
- The follower never writes over its own show file. It keeps the fetched copy (app data `received/<show id>.syncshow`) and keeps using it if the master goes away; opening another show by hand drops it until the next new `rev`.
- Footage sharing: see the next section.

## Footage sharing (added 2026-12-02, still protocol 1)
The master hands the movies and mask images of its open show to every follower, so a follower (Mac, Windows, Pi box) can fetch what it lacks instead of being copied by hand. Same TCP service and port as Show sharing (the beacon's `dv`/`sh.port`, 47802). Read only, no key, local network only.

- **List**: `GET /footage` → `200`, `application/json`: `{ "v": 1, "files": [ { "name": "a.mov", "size": 123456, "sha256": "<64 lower-case hex>" } ] }`. `name` is the file name only (the same name the shared show uses for the movie or mask). `sha256` is of the whole file and is **absent while the master is still computing it** (it does this in the background, gently): ask again in a few seconds. Two files with one name: only the first is offered.
- **File**: `GET /footage/<name>` (name percent-encoded) → `200` with the file, or `206` for a `Range`. Answers `Accept-Ranges: bytes`, `Content-Length`, `X-SHA256` (when known), `Connection: close`. Single ranges `bytes=a-b`, `a-`, `-n`; an impossible range → `416` with `Content-Range: bytes */size`; several ranges → the whole file. Unknown name → `404`. `HEAD` answers the same headers without the body.
- **Busy**: at most 4 footage downloads at once; more get `503` with `Retry-After: 5` (`/show` and `/devices` keep answering). A connection with no progress for 10 s is closed; there is no limit on the total time of a download.
- **Follower**: compare the list with the files it has (by name, then size, then SHA-256). Download a missing or different file to `<name>.part`, continue it with `Range: bytes=<size of .part>-` after a break, check size and SHA-256 when complete, then rename it to `<name>` (never leave a half file under the real name). Fetch one file at a time, a little after the show arrives, never while hashing is incomplete for that file. Report progress or a failure in the ping's `warn`.
- **Mac follower** (as built): fetches only the files of a show it received from the master, into the folder where that show's footage is looked up; a missing file is put in place and opened at once; a file that is there with another size or SHA-256 is downloaded beside it as `<name>.part` and put in place at the next loop start (at once when stopped, at the latest after the loop length + 5 s, at least 30 s). The master's file wins over the Mac's own file of that name. Lists again every 3 s (5 s after a failure or `503`).
- **iOS follower** (0.3.0, as built): the same as the Mac follower, with the shared code (`FootageFetch.swift`): only for a show received from the master; a movie it does not have goes to `Documents/footage/`; a different one is put in place when paused or right after the loop starts again. An iOS master offers its show's movies the same way.
- The master only offers files of its open show, by exact name from that list (no paths, no folder listing).

## Device list (added 2026-12-01, still protocol 1)
The master hands the list of every machine to every follower, so a follower's Seat Map and Connected Macs show all of them, not only itself. Decided by Akira 2026-12-01 ("フォロワーの Mac でも全台が見える").

- **Beacon field `dv`** (optional, int): the TCP port that answers `GET /devices` (the same port as Show sharing, 47802). Present whenever the master's TCP service is up. A master without it (older version) gives no list: the follower shows only itself, as before. Old followers ignore it.
- **Fetch**: `GET /devices HTTP/1.0\r\n\r\n` to the beacon's source address on `dv`. Answer `HTTP/1.0 200 OK`, `Content-Type: application/json`, `Content-Length`, the JSON, close. At most 64 KB and 200 devices. Same limits as `/show` (4 connections, 3 s).
- **JSON**: `{ "v": 1, "devices": [ { "name", "os", "seat", "ver", "err", "warn", "master" } ] }`. The first row is the master (`"master": true`; `err` omitted). Then every follower heard in the last 3 s, from the fields of its last ping (`name`, `os`, `seat`, `ver`, `err` in ms rounded to 0.1, `warn`). Absent optional fields are omitted.
- **Follower**: ask only while something shows the list (a Seat Map or Connected Macs on screen), at most once every 2 s (1 s after a failure); forget the list when the master changes, the beacon has no `dv`, or 6 s pass without an answer. The list includes this follower: find its own row by name (and seat), take its own offset from its own measurement. Read only, no key.
- Versions: a Mac compares another Mac's `ver` with its own; Windows and iOS rows have their own version numbers (the protocol number must match, not that string).
- A Windows master must serve it too (same port and path) so Mac followers see every machine; a Windows/iOS follower may show it the same way.

## Cue commands (`cq`; proposal 2026-12-16, still protocol 1, not yet implemented in any app) / キュー命令

**English.** For a master that plays clips by cue (SyncCue) instead of one show timeline. It sends a timed command on the beacon's UDP route; a node turns the time into its own clock and runs it then. An older version ignores an unknown `k`, so this is still protocol 1. (`q` is already the pong; the cue command is `cq`.)
- Message: `k:"cq"`, `mid` (master id), `seq` (integer, +1 per command from this master, first 1; reset when the master changes), `cmd`. The beacon carries `cs`, the highest `seq` sent.
- `cmd.c` and its fields: `start` (`cue`, `clip`, `in` s, `out` s, `sp` speed, `au` true = play the sound too; absent = silent, and the sound follows the layer's opacity), `stop` (`cue`), `fade` (`cue` from, `to` cue, `dur` s), `pause`, `resume`, `panic` (`pa` "stop" / "pause" / "black"), `opacity` (`cue`, `v` 0–1). Common: `at` = master host seconds to run it (absent = now), `tg` = list of seat names it is for (absent = every node). The words are `cue-core`'s Events one to one. A node that does not know a `c` queues and drops it without error.
- Time: a node runs it at local `at − offset` (offset = master clock − local clock, the same as for the schedule). A master should send commands at least 0.5 s ahead.
- Repeats: UDP loses datagrams, so the master sends every command 5 times, 0.1 s apart, with the same `seq`; a node runs it once and remembers the last 128 `seq`s. Commands sent less than 0.5 s ahead may not be repeated in time.
- Limits (node): refuse a command more than 30 s ahead, or more than 2 s late (and warn through `warn` in its ping); hold at most 256 commands; a command that arrives late within 2 s is run at once and a `start` seeks ahead by the lateness × `sp`.
- Order: commands due together run by `at`, then `seq`. A command not for this node's seat (`tg`) is ignored.
- A node that joins (or loses datagrams) does not learn running cues from this; the master repeats the state it wants with a new `start` (a state snapshot is an open point). Cue commands never change the show schedule `s`.
- Reference: `cross/proto/src/cue_msg.rs`; shared test data `docs/design/cue-vectors.json` (from `tools/gen-cue-vectors.py`).

**日本語.** 1 本のショーの時間軸でなく、キューごとに映像を出すマスター（SyncCue）用。ビーコンと同じ UDP の経路で時刻つきの命令を送り、ノードは時刻を自分の時計に直してその時に実行する。知らない `k` は古い版が無視するので protocol 1 のまま。（`q` はすでにポンなので、キュー命令は `cq`。）
- メッセージ: `k:"cq"`、`mid`、`seq`（マスターごとに 1 から +1、マスターが替わったら戻す）、`cmd`。ビーコンには送った最大の `seq` を `cs` で載せる。
- `cmd.c` と項目: `start`（`cue`、`clip`、`in` 秒、`out` 秒、`sp` 速さ、`au` true = 音も出す。無ければ無音。音量は層の不透明度に連動）、`stop`（`cue`）、`fade`（`cue` から、`to` へ、`dur` 秒）、`pause`、`resume`、`panic`（`pa` "stop"/"pause"/"black"）、`opacity`（`cue`、`v` 0〜1）。共通: `at` = 実行するマスターの時計の秒（無ければ今）、`tg` = 対象の Seat 名の一覧（無ければ全ノード）。語は `cue-core` の Event と 1 対 1。知らない `c` はエラーにせず捨てる。
- 時刻: ノードは自分の時計の `at − offset`（offset = マスター時計 − 自分の時計。スケジュールと同じ）に実行する。マスターは 0.5 秒以上先の時刻で送る。
- 再送: UDP は落ちるので、マスターは各命令を同じ `seq` で 0.1 秒おきに 5 回送る。ノードは 1 回だけ実行し、直近 128 個の `seq` を覚える。0.5 秒未満の先の命令は再送が間に合わないことがある。
- 限度（ノード）: 30 秒より先の命令、2 秒より遅れて着いた命令は断り（ping の `warn` で知らせる）、待ちは最大 256 個。2 秒以内の遅れは直ちに実行し、`start` は遅れ × `sp` だけ先へシークする。
- 順序: 同時に時刻が来たものは `at`、次に `seq` の順。自分の Seat が `tg` に無い命令は無視する。
- あとから入ったノードや落ちた分は、この命令だけでは動いているキューを知れない（マスターが新しい `start` で状態を出し直す。状態の一括送信は未決）。キュー命令はショーのスケジュール `s` を変えない。
- 実装の見本: `cross/proto/src/cue_msg.rs`、共通の試験データ `docs/design/cue-vectors.json`（`tools/gen-cue-vectors.py` で作る）。

## Master side (what an app other than the Mac must send to be followed; 2026-12-18, still protocol 1) / マスター側

**English.** Reference: `cross/proto/src/master_out.rs` (pure: the caller passes the time and does the UDP); shared test data `docs/design/master-out-vectors.json`.
- **Beacon** (port 47800): `k:"b"` at least every 0.2 s on the beacon route (broadcast and each `--to` address), with `mid`, `since` (wall-clock time this master took over; the newest wins), `name`, `ver`, and `cs` (the highest `cq` seq sent) once a command was sent. A master with no show timeline (a cue app) still sends `s`: a stopped schedule `{epoch:0, playing:false, anchorHost:0, anchorMedia:0}`, because followers drop a beacon without `s`. The node's show then stays stopped and only cue layers play.
- **Pong** (port 47801): for a ping (`k:"p"` with `id` and `t1`) reply to the ping's source with `k:"q"`, the same `id` and `t1`, `t2` = master receive time, `t3` = master send time (master clock). A ping without `id` or `t1` is not answered. `id` 0 (an iOS discovery ping) is answered.
- **Cue commands**: each `cq` is sent 5 times, 0.1 s apart, with the same `seq` (1, 2, … per master); one copy per command per poll. A command should have `at` at least 0.5 s ahead of the send time; otherwise the last copies may arrive late (`short_lead`).

**日本語.** 実装の見本は `cross/proto/src/master_out.rs`（純粋: 時刻は呼ぶ側が渡し、UDP も呼ぶ側）。共通の試験データは `docs/design/master-out-vectors.json`。
- **ビーコン**（47800）: `k:"b"` を 0.2 秒以上あけずにビーコンの経路（ブロードキャストと各 `--to`）へ。項目は `mid`、`since`（この master が引き継いだ壁時計の時刻。新しい方が勝つ）、`name`、`ver`、命令を送ったあとは `cs`（送った `cq` の最大 seq）。ショーの時間軸を持たない master（キュー式のアプリ）も、止まったスケジュール `{epoch:0, playing:false, anchorHost:0, anchorMedia:0}` を `s` に載せる（follower は `s` の無いビーコンを捨てるため）。ノードのショーは止まり、キュー層だけが動く。
- **ポン**（47801）: ping（`k:"p"` で `id` と `t1` がある）には、送り主へ `k:"q"`、同じ `id` と `t1`、`t2` = master の受信時刻、`t3` = master の送信時刻（master の時計）を返す。`id` か `t1` が無い ping には返さない。`id` 0（iOS の探し用の ping）には返す。
- **キュー命令**: 各 `cq` を同じ `seq`（master ごとに 1, 2, …）で 0.1 秒おきに 5 回送る。1 回の呼び出しで命令ごとに 1 通まで。`at` は送る時刻より 0.5 秒以上先にする。足りないと最後の写しが遅れて着くことがある（`short_lead`）。

## Open points (verify on real machines)
- iOS receiving broadcast beacons needs the local-network permission; unicast `--to` is the fallback.
- Windows firewall prompt on first run (UDP in, and TCP 47802 in for a master).
- Show sharing and the device list have no key: anyone on the network can name a show. Exhibitions run on a closed network of their own (a later version may sign the beacon with a shared key).

### One-screen devices (`screens`, `ss`; added 2026-12-05, still protocol 1)

A Pi box or an iOS follower plays one screen only. It says so in its ping (`screens: 1`). The master picks the screen per machine and sends it in every beacon as `ss` (machine name → screen id, like `sa`). The machine plays only that screen of its own seat; a name that is not in `ss`, or an id its seat does not have, means the seat's first screen. A screen without layers is black; no other screen's picture is borrowed and the other screens are not played or decoded in the background. Changing the seat (`sa`) resets the pick to the first screen.

### Presence (`h`; added 2026-12-05, still protocol 1) / 存在の放送

**English.** A follower says it is on the network: every 2 s it broadcasts a small `h` message to the beacon port (47800-range beacon port, same addresses the master's beacon goes to). Fields: `k:"h"`, `name`, `ver`, `os`, `seat` (when the show has several), `sc`, `err` (ms), `warn`, and `screens` (1 for a one-screen device). Any follower that hears it lists the sender; one not heard for 6 s is dropped. It is a fallback for a follower's Seat Map when the master gives no device list (an older master, or the list has not arrived); when the master's list is there, that is used. A machine that cannot broadcast (an iPhone or iPad without the multicast entitlement) is not heard this way; it is in the master's list. The master does not send `h` (its beacon says it is here). Receivers ignore any `k` they do not know, so older versions are not affected; `h` is never answered and never changes playback.

**日本語.** フォロワーは「自分はここにいる」と、2 秒おきにビーコンのポートへ小さな `h` を放送する。項目は `k:"h"`、`name`、`ver`、`os`、`seat`（ショーに Seat が複数あるとき）、`sc`、`err`（ms）、`warn`、`screens`（1 画面用の機器は 1）。聞いたフォロワーは送り主を一覧に出し、6 秒聞こえなければ外す。マスターが機器一覧を出さないとき（古い版、まだ届かない）の、フォロワーの Seat Map の代わりの情報で、マスターの一覧があればそちらを使う。放送できない機器（マルチキャストの許可の無い iPhone・iPad）はこの方法では聞こえず、マスターの一覧に出る。マスターは `h` を送らない（ビーコンが存在を知らせる）。知らない `k` は受け手が無視するので古い版に影響せず、`h` に返事はなく、再生も変えない。

### Presence over Bonjour (added 2026-12-05, still protocol 1)

**English.** A machine that cannot broadcast `h` (an iPhone or iPad without Apple's multicast entitlement) advertises a Bonjour service of type `_syncplayer-here._udp.` (instance name = the machine name, port 47801). Its TXT record holds the `h` fields: `n` (name), `os`, `ver`, `seat`, `sc` ("1"/"0"), `screens`. It is updated when the seat or name changes, not every 2 s, and carries no `err`. A Mac or Windows follower browses this type (Windows: a one-shot mDNS PTR question to 224.0.0.251:5353 from its own port every 2 s, answered by unicast) and lists the machines like heard `h` messages (the same fallback for the Seat Map, used only while the master gives no list); a service that disappears is dropped. Apps that use Bonjour must declare the type in Info.plist `NSBonjourServices` (iOS); no multicast entitlement is needed for advertising and browsing declared Bonjour types, only the Local Network permission.

**日本語.** `h` を放送できない機器（Apple のマルチキャスト許可の無い iPhone・iPad）は、Bonjour のサービス `_syncplayer-here._udp.`（名前 = 機器名、ポート 47801）で存在を知らせる。TXT に `h` の項目（`n` 名前、`os`、`ver`、`seat`、`sc` "1"/"0"、`screens`）を入れ、Seat や名前が変わったときだけ更新する（2 秒おきではない。`err` は載せない）。フォロワーの Mac と Windows はこの種類を探して（Windows は 2 秒おきに自分のポートから 224.0.0.251:5353 へ 1 回きりの mDNS の PTR の問いを送り、答えは自分のポートに届く）、聞こえた `h` と同じ扱いで一覧に出す（マスターが一覧を出さないときの代わり）。消えたサービスは外す。iOS では Info.plist の `NSBonjourServices` に種類を書く。宣言した Bonjour の公開と検索にマルチキャスト許可は要らず、ローカルネットワークの許可だけでよい。
