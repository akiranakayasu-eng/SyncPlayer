# Sync ON/OFF and passphrase pairing — design / 同期の ON/OFF と合言葉の設計

[日本語](#日本語) | [English](#english)

Status: design draft 2026-12-06 (Akira decided "ON/OFF + passphrase"). Based on the network review of main 244d14e.

## 日本語

### 1. 目的と結論
同じネットワークにあるだけで同期する今の仕様は、大学などの共有ネットワークで、混信（他の授業の機器を巻き込む）と、なりすまし・素材の差し替え・盗み見を許す。次の 2 つで直す。
1. **同期の ON/OFF**: OFF の機器は同期のための待ち受けも放送も一切しない（単独で再生するだけ）。
2. **合言葉（プロトコル 2）**: ON でも、同じ合言葉を入れた機器の通信だけを受け付ける。合言葉は最初に 1 度だけ入れる。以後は自動で動く（展示の閉じた LAN で電源を入れるだけ、は変わらない）。

### 2. 状態と初期値（安全側）
| 状態 | 動き |
|---|---|
| OFF（単独） | ポート 47800/47801/47802 を開かない。ビーコン・`h`・ping・Bonjour（`_syncplayer._udp`、`_syncplayer-here._udp`）を出さず、探さない。ショー共有・素材配信・機器一覧を出さない。iOS はローカルネットワークの許可を求めない |
| ON・合言葉なし | OFF と同じ（何も送らず、何も聞かない）。「合言葉を入れてください」と表示するだけ |
| ON・合言葉あり | プロトコル 2 で動く。署名の合わない通信は捨てる |

初期値は **OFF**（Mac・Windows・iOS）。新しく入れた直後は共有ネットワークで何も出さない。Pi 箱は画面がないので、設定ファイルの `sync` と `passphrase` の両方があるときだけ動く（箱の目的である「電源だけで動く」は、設置時に 1 度合言葉を書けば保たれる）。既存の機器は更新後、OFF から始まり、1 度合言葉を入れれば元どおり自動で動く。`control port`（9310）は今までどおり別の設定（標準は切）。

### 3. 合言葉と鍵
- マスターにしたい機器で「同期を ON → 新しい部屋を作る」を選ぶと、合言葉を 1 度表示する（例 `K7QM-4XNP-R2`、紛らわしい文字を除いた 32 種の 10 文字、約 50 ビット）。あとから「合言葉を見る」でマスターだけが再表示できる。数字だけ 6 桁にすると、通信を録られたとき機器の外で総当たりされるので、既定は 10 文字（表示の形は決定カードで確認する）。
- 他の機器は「同期を ON → 合言葉を入れる」。入れたら鍵は機器に保存する（Mac・iOS は Keychain、Windows は DPAPI で包んだファイル、Pi は権限 600 の設定ファイル）。以後は入れ直し不要。
- 鍵の作り方: `K = PBKDF2-HMAC-SHA256(passphrase 正規化[大文字・ハイフン除去], salt="syncplayer-v2", 600000 回, 32 バイト)`。その先は HKDF-SHA256 で用途別に分ける: `K_auth`（UDP の署名）、`K_aead`（TCP の暗号）、`room`（部屋 ID、8 バイトを 16 進で）。
- 同じ LAN で複数の授業・展示が動いても、部屋が違えば互いに無視する（混信防止）。

### 4. UDP（ビーコン・ping・pong・存在 `h`）
データグラムの形（バイナリ）: `"SP2"` + 部屋 `room`(8) + 送り主 ID(8) + 連番 `n`(8, 大きい順) + タグ(16) + JSON 本体。タグ = `HMAC-SHA256(K_auth, 先頭からタグ直前まで ‖ JSON のバイト列)` の先頭 16 バイト。JSON の中身（`k`、`s`、`sa`、`ss` など）は今のまま。受け手は届いたバイト列にそのまま署名を確かめるので、JSON の正規化は要らない。
- 受け手は、部屋が違う・タグが合わない・同じ送り主 ID で `n` が最後に受けた値以下、のどれかなら黙って捨てる。`n` は送信開始時の壁時計のマイクロ秒から数え、再起動しても戻らない（壁時計が戻る機器は、起動時に最後の値より大きい値から始める）。
- 偽の `since` で本物に勝つ攻撃は、署名がないと送れなくなるので消える。`h`・ping の偽装、`sa`/`ss`/`se` の偽装、機器一覧の荒らしも同じく止まる。
- 時計合わせへの影響: 署名は t1/t2/t3/t4 の時刻を取ったあとに計算する。HMAC は数マイクロ秒で、時計の誤差（目標 4 ms）に出ない。Pi 4（約 9 ms 境界誤差）も同じ。実装後に 30 分の試験でずれが増えないことを確かめる。
- 残る穴: 受信開始直後の機器は、録っておいた古いビーコンを 1 度だけ受けうる（次の本物で上書きされる）。壁時計が合っている機器どうしでは、`n` の時刻が 30 秒以上古いものを捨てる（時計が合わない Pi は除く）。

### 5. TCP（ショー共有・素材配信・機器一覧、47802）
接続したら、いきなり HTTP を送らず次の握手をする。
1. クライアント: `"SP2T"` + room(8) + 乱数 c(16)。
2. サーバー: 乱数 s(16) + `HMAC(K_auth, "srv" ‖ c ‖ s)` の先頭 16 バイト（サーバーが鍵を持つ証明。偽マスターは出せない）。
3. クライアント: `HMAC(K_auth, "cli" ‖ c ‖ s)` の先頭 16 バイト。
4. 以後は `K_s = HKDF(K_aead, c ‖ s)` で ChaCha20-Poly1305 のレコード（長さ 4 バイト＋最大 64 KB の暗号文、連番が nonce）に包み、中で今の `GET /show`・`/devices`・`/footage`・`/footage/<名前>`（Range 含む）をそのまま使う。
→ 盗み見・素材の差し替え・偽マスターのショーの取り込みが止まる。素材の SHA-256 もショー JSON も暗号の内側なので、偽の値は作れない。上限（1 MB、同時 8 接続、4 素材、3 秒）はそのまま。握手に失敗した接続はすぐ閉じる。
- 状態ページ（Pi の 8047）は、`web` の鍵（合言葉から作る `K_auth` の派生）を標準で要求する。鍵なしは 401。標準で出さない設定も用意する。

### 6. プロトコルの版と移行（重要）
- これはプロトコル **2**。プロトコル 1 の機器とは同期しない（ビーコンが読めない）。**全機種（Mac・Windows・iOS・Pi 箱）が同じ版でそろっていないと同期しない。** 公開は全機種がそろってから。
- プロトコル 1 のビーコンを聞いた v2 機器は、同期はせず、「古い版のマスターがいます」とだけ表示する（鍵の要らない固定文）。
- ON/OFF だけの先行版（プロトコル 1 のまま）は出せる。ただし ON のあいだは守られない。
- 展示の Mac は更新後、1 度だけ合言葉を入れる必要がある。展示の準備手順（docs/sync-player-guide.md）に足す。

### 7. 実装の分担と順番
1. 仕様の固定: 試験ベクトル `docs/design/sync2-vectors.json`（PBKDF2・HKDF・タグ・AEAD の入出力）を Mac で先に作り、4 実装が同じ値を出すことを各自の試験にする。
2. Mac（Swift、`Sources/SyncPlayer/`）: Claude が作る。`Protocol.swift` の送受信、`Net.swift`、ShowShare・FootageShare の握手、設定画面（同期 ON/OFF、合言葉の表示・入力）。iOS は Shared のコードを使う。
3. Windows（`cross/proto/` と `cross/win-player/`）、Pi 箱（`box/syncbox.py`）、iOS の画面: Codex に issue（ファイル・禁止事項・試験・受け入れ条件つき）。見た目や操作を変える部分は、AGENTS.md の規則 4 により、先に Claude が Issue に決めを書く。
4. ON/OFF は Mac から先に（プロトコル 1 のまま）、他機種は Codex。

### 8. 手間
Mac: ON/OFF は半日、署名 UDP は約 1 日、TCP 暗号は約 1 日。Windows（Rust の `hmac`・`pbkdf2`・`chacha20poly1305`）と Pi（Python の `hashlib`・`cryptography`）は各 1 日ずつ並行。iOS は Shared を使うので画面だけ。

## English

### 1. Goal
Today any machine on the same network syncs automatically. On shared networks (a university) that allows crosstalk with other classes, spoofing, footage replacement and snooping. Fix: (1) a **sync ON/OFF**: an OFF machine opens no sync socket and sends nothing; (2) **passphrase pairing (protocol 2)**: when ON, only traffic made with the same passphrase is accepted. The passphrase is typed once; afterwards everything runs by itself (a closed exhibition LAN still "just works").

### 2. States and defaults (safe side)
OFF: ports 47800/47801/47802 closed; no beacon, `h`, ping, Bonjour (advertise or browse); no show/footage/device sharing; iOS does not ask for Local Network permission. ON without passphrase: same as OFF plus a "enter the passphrase" notice. ON with passphrase: protocol 2; unsigned or wrongly signed traffic is dropped. Default is **OFF** on Mac, Windows, iOS. A Pi box runs only when both `sync` and `passphrase` are in its config file (written once at setup). Existing machines start OFF after the update and need the passphrase once. The control port (9310) stays a separate setting (off by default).

### 3. Passphrase and keys
"Turn sync ON → Create a room" shows a passphrase once (10 characters from 32 unambiguous symbols, ~50 bits, e.g. `K7QM-4XNP-R2`); only the master can show it again. 6 digits would be brute-forceable offline from a captured packet, so the default is 10 characters (display format is Akira's call). Other machines enter it once; the derived key is stored (Keychain on Mac/iOS, DPAPI-wrapped file on Windows, mode-600 config on Pi). `K = PBKDF2-HMAC-SHA256(normalized passphrase, salt "syncplayer-v2", 600000, 32 bytes)`, then HKDF-SHA256 gives `K_auth`, `K_aead` and an 8-byte `room` id. Different rooms ignore each other, so several classes can share a LAN.

### 4. UDP
Datagram = `"SP2"` ‖ room(8) ‖ sender id(8) ‖ counter `n`(8) ‖ tag(16) ‖ JSON body. Tag = first 16 bytes of `HMAC-SHA256(K_auth, everything before the tag ‖ JSON bytes)`; verified over the received bytes (no JSON canonicalization). Drop on wrong room, bad tag, or `n` ≤ the last accepted for that sender. `n` counts wall-clock microseconds so it survives restarts. JSON fields are unchanged. Forged `since`, `sa/ss/se`, `h` and pings stop working. Clock sync: the tag is computed after t1–t4 are taken; HMAC costs microseconds, far below the 4 ms goal — verified by a 30-minute test after implementation. Residual: a freshly started machine may accept one recorded old beacon until the real one replaces it; machines with correct wall clocks also drop `n` older than 30 s.

### 5. TCP (47802)
Handshake before any HTTP: client `"SP2T"` ‖ room ‖ nonce c(16); server nonce s(16) ‖ `HMAC(K_auth,"srv"‖c‖s)[:16]`; client `HMAC(K_auth,"cli"‖c‖s)[:16]`. Then ChaCha20-Poly1305 records (4-byte length + up to 64 KB, counter nonce) with session key `HKDF(K_aead, c‖s)` carry today's `GET /show`, `/devices`, `/footage[/name]` (Range included) unchanged. This stops snooping, footage replacement and fake-master shows; SHA-256 and the show JSON are inside the encryption. Existing limits stay. Failed handshakes close at once. The Pi status page (8047) requires a key (derived from the passphrase) by default; 401 without it.

### 6. Protocol version and migration
This is protocol **2**; protocol-1 machines do not sync with it. **All four platforms (Mac, Windows, iOS, Pi box) must be on the same version before syncing works.** Publish only when all are ready. A v2 machine that hears a v1 beacon shows a fixed "older master present" notice and does not sync. An ON/OFF-only release (still protocol 1) is possible but does not protect while ON. Exhibition Macs need the passphrase once after updating; add to the setup steps in the guide.

### 7. Work split
1. Test vectors `docs/design/sync2-vectors.json` made first on Mac; each of the four implementations tests against them.
2. Mac (Swift): Claude. iOS reuses Shared code.
3. Windows (`cross/proto`, `cross/win-player`), Pi box, iOS screens: Codex issues (files, forbidden changes, tests, acceptance). Anything that changes looks/operation gets Claude's decision on the Issue first (AGENTS.md rule 4).
4. ON/OFF ships on Mac first (still protocol 1); other platforms via Codex.

### 8. Effort
Mac: ON/OFF ~half a day, signed UDP ~1 day, TCP encryption ~1 day. Windows and Pi ~1 day each in parallel; iOS mostly screens.
