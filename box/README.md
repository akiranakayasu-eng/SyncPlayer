# SyncBox 0.2.0（Raspberry Pi 用の再生の箱）

日本語 | [English](#english)

Raspberry Pi を、SyncPlayer の Mac といっしょに同期再生する「箱」にするソフト。電源を入れると、映像を 1 本全画面でループ再生し、同じ LAN の SyncPlayer に合わせる。Mac と箱を 1 つの展示に混ぜられる。箱どうしだけでも動く（どれか 1 台をマスターにする）。

- 同期の知らせは Mac の SyncPlayer とまったく同じ（UDP 47800・47801、時計合わせ、開始の予約、共通のループ）。つなぐ Mac は v0.3.0 以降にする。
- 再生は mpv に任せ、`syncbox.py`（Python の標準だけで書いた 1 ファイル）が mpv を操って時間を合わせる。
- できるのは、映像 1 本の全画面ループ（または順番再生）、フォロワーかマスター、Seat に合わせた映像の切り替え、素材の受け取り、状態ページ、電源を入れると始まる、まで。レイヤーの重ね合わせ・位置・四隅・メッシュ・マスク・Slice、照明、箱のボタンはまだ無い。
- 実機の確認は **Raspberry Pi 4**（Raspberry Pi OS Lite trixie、mpv 0.40）。Pi 5 では動かしていない。

## 用意するもの

| もの | 目安（税込） |
| --- | --- |
| Raspberry Pi 5 / 4GB | 22,990 円 |
| 公式ケース（ファン付き） | 2,200 円 |
| 27W USB-C 電源（公式） | 2,000 円前後 |
| microSD 32GB（できれば工業用） | 1,000〜3,000 円 |
| micro HDMI → HDMI ケーブル | 1,000 円前後 |
| LAN ケーブル（同期は有線をすすめる） | — |

表は Pi 5 の場合。Pi 4 では、電源は 5.1V 3A の USB-C（公式 15W）、HDMI は同じ micro HDMI。

## 電源の注意

- **公式の電源か、同じ容量の USB-C 電源を使う**（Pi 4 は 5.1V 3A、Pi 5 は 5.1V 5A）。パソコンの USB 端子や、スマホ用の小さな充電器からは取らない。細く長いケーブルも電圧が下がる原因になる。
- **小型の LCD の電源を、Pi の USB 端子から取らない**ことをすすめる（その分も Pi の電源が受け持つ）。LCD には別の電源を使う。
- 電圧が足りないと、Pi は自分で遅くなり、コマ落ちや同期の乱れの原因になる。実機の試験でも、数秒の電圧不足が記録されたことがある。
- 確かめ方: 状態ページの「電源の注意」を見る。箱の中では `vcgencmd get_throttled`（`throttled=0x0` なら起動してから問題なし。`0x50000` は、起動してから電圧不足と速度低下があった印）、`journalctl -k | grep -i voltage`。
- **電源を抜く前に `sudo shutdown -h now`** で止めると安全（動いているまま抜くと、microSD の中身が壊れることがある）。

## 入れ方

1. Raspberry Pi Imager で microSD に **Raspberry Pi OS Lite（64-bit）** を書く。設定の画面でユーザー名、SSH を入れる、ホスト名（例 `box-1`）を決めておく。
2. 箱を起動し、Mac からこのフォルダを写して入れる。

   ```sh
   scp -r box box-1.local:
   ssh box-1.local 'sudo sh box/install.sh'
   ```

3. 映像を HEVC（H.265）に変えて、箱の `~/syncbox/` に写す。Pi 5 が回路で解けるのは HEVC だけ（H.264 は CPU で解くので重い）。Pi 4 でも 1080p は HEVC をすすめる。

   ```sh
   ffmpeg -i 元の映像.mov -c:v libx265 -crf 20 -preset medium -g 30 -pix_fmt yuv420p -tag:v hvc1 -an movie.mp4
   scp movie.mp4 box-1.local:syncbox/
   ```

4. `~/syncbox/syncbox.json` を直して再起動する（`sudo systemctl restart syncbox`）。以後は電源を入れるだけで始まる。

## 設定（syncbox.json）

| 項目 | 意味 |
| --- | --- |
| `movie` | 映像のファイル（このファイルからの相対でよい） |
| `role` | `follower`（標準、マスターに合わせる）か `master` |
| `passphrase` | 部屋の合言葉（`XXXX-XXXX-XX`、Mac の Sync 設定で「新しい部屋を作る」と出るもの）。Sync には必要で、無いと箱は単独で再生する。同じ合言葉の機器とだけつながる / The room's passphrase. Sync needs it; without it the box plays alone. It only connects to machines with the same passphrase |
| `name` | 名前（マスターのとき Mac の札に出る） |
| `seat` | この箱の Seat 名（「Seat」の節を見る） |
| `autoplay` | マスターのとき、起動したら再生する（標準 true） |
| `loop` | マスターのとき、共通のループの長さを秒で決める（0 は自動: 全台で一番長い映像） |
| `ownLoop` | マスターのとき、true にすると映像ごとに自分の長さでループ |
| `audio` | 映像の音を出す（標準 false） |
| `volume` / `volumeR` / `audioDevice` | 音量（0.0〜1.0）、右チャンネルだけの音量（省略 = 左と同じ。Mac Audio の L / R 別音量、実機では未確認）、mpv の音の出力先（実機では未確認）。左右を別々の出力先へ送ることは、この箱では未対応 |
| `broadcast` / `to` | マスターのとき、知らせを送る先（ブロードキャストが通らない LAN では `to` に相手の番地を並べる） |
| `log` | 1 秒ごとにずれ・速さ・往復時間を出す（`journalctl -u syncbox -f` で見る） |
| `seam` | mpv 自身のループの継ぎ目の補正（標準 true。繰り返しリストで再生しないときだけ使う） |
| `gapless` | 映像 1 本は、同じ映像を並べたリストで切れ目なく繰り返す（標準 true。false で mpv 自身のループ） |
| `sync` | `false`（No-Sync、標準）か `true`（Sync、合言葉も要る）。No-Sync は同期のポート（47800・47801・47802）も Bonjour も開かず、何も送らず・聞かず、映像を単独で再生する。起動引数 `--sync` / `--no-sync` が設定に勝つ |
| `web` | 状態ページの番号（標準 8047。0 で出さない） |
| `webFrame` | 状態ページに映像のコマを出せるようにする（標準 true） |
| `shareDir` | マスターのとき、このフォルダのファイルを、フォロワーに配る（素材の配布。標準は配らない）。フォルダの直下のふつうのファイルだけ。`.` で始まるもの、`.part`、フォルダは配らない |
| `footagePort` | 素材を配る TCP の口（標準 47802） |
| `fetch` | フォロワーのとき、マスターが配る素材のうち、自分の映像（`movie` の名前）を、無ければ・違えば、取りに行く（標準 true） |
| `footageFrom` | フォロワーのとき、素材を**この番地から取る**（`192.168.1.9` や `mac.local:47802`）。**マスターが SyncPlayer の Mac など、素材を配れない場合**に使う。取得先では `python3 footage.py serve フォルダ`（Python があれば、どの機械でも）を動かす。無ければ、マスターの知らせの案内先から取る |
| `fetchAll` | マスターの一覧の全部を取る（標準 false） |
| `fetchMBps` | 再生中の映像の新しい版を取るときの速さの上限（標準 8、MB/秒） |
| `fetchReserveMB` | 取る前に、空きをこれだけ残す（標準 1024、MB） |
| `displayMode` | 画面のモード。`auto`（標準）は、つながった画面のモード一覧と映像のコマ数・大きさから、**コマ数の整数倍の更新周期**（30 fps なら 60 Hz）で、**画面本来の縦横比**（一覧の先頭＝画面の標準のモードの形。横長モニターなら 21:9、古いプロジェクターなら 4:3）のうち、映像と同じかやや大きい最小の解像度を選ぶ。**16:9 の信号を横長モニターに出すと、モニターが横に引き伸ばす**ので、画面本来の形のモードを選び、16:9 の映像には mpv が左右に黒い帯を足す。縦横比が合って、コマ数に合う更新周期のものが無ければ、縦横比より周期を優先する。何も合わなければ画面の標準のモードのまま。`preferred` は選ばない。`1920x1080@60` のように決めてもよい。`mpvArgs` に `--drm-mode` があればそちらが優先 |
| `mpvArgs` | mpv に渡すオプション（画面の出し方・ハードでの復号）。標準は `--vo=gpu --gpu-context=drm --hwdec=auto --profile=fast`。画面を使わず状態だけ見るときは `--vo=null --ao=null --hwdec=auto-copy` |

コマンドでも同じことができる: `python3 syncbox.py movie.mp4 --master --log`。

## Mac の一覧に出る

フォロワーの箱は、時計合わせの問い合わせに名前・種類（`linux`）・ずれ・注意・Seat・映像の名前を添える。Mac が**マスター**のとき、Setup タブの一覧と Seat Map（⇧⌘M）に、`box-1` が Linux の機器として並ぶ（v0.3.8 以降）。

- Seat Map は、ずれが 1 ms を超えると橙色にする。箱は mpv の位置を 30 fps の 1 コマ（約 33 ms）ずつ読むので、ならした値でも 1 ms 以下に収まらないことが多い。
- フォロワーの箱は存在を知らせる `h` を 2 秒おきに放送する。マスターが機器一覧を送らないときも、受信した Mac フォロワーの Seat Map に箱が出る。
- 注意に出る言葉は、mpv が止まったときと、電圧不足・速度低下・温度制限が「いま」起きているときだけ。
- 版は `syncbox-0.2.0` と送る。Setup の一覧は、Mac の版と違う機器に「版がちがう」と出す（Seat Map は Linux の版を比べない）。
- 箱がマスターのとき、フォロワーの名前などは受け取って覚えるが、まだどこにも表示しない。

## 状態ページ

同じ LAN の Mac や iPad のブラウザで `http://box-1.local:8047/`（box-1 は箱のホスト名）を開くと、状態の言葉、マスター、ずれ（直近 3 分のグラフ）、再生位置、コマ落ち、温度、電源の注意、空き容量が見られる。「数秒ごとに表示する」を入れると、箱が解いたコマも出る（HDMI に出ている画面そのものではない）。

`avahi-browse`（`avahi-utils`、`install.sh` が入れる）があれば、同じ LAN で Bonjour（`_syncplayer-here._udp`）で名乗っている iPhone・iPad を 5 秒おきに探し、「同じ LAN の機器（Bonjour）」の表（名前・OS・版・Seat・Screen 数・番地）に出す（聞くだけ。1 台も無ければ表は出ない）。`avahi-browse` が無いか失敗したときは「Bonjour 未対応」と出て、再生は止まらない。

見るだけのページで、再生は操作できない。パスワードは無いので、同じネットワークの誰でも状態と映像のコマを見られる。展示や公演の専用ネットワークで使う（コマを出さないなら `"webFrame": false`、ページごと止めるなら `"web": 0`）。

## 素材の配布（マスターが映像を配る）

マスターの箱が `shareDir` のフォルダを配り、フォロワーの箱が、自分の映像（`movie` のファイル名）を、**無ければ、または中身が違えば**取りに行く。仕様は [FOOTAGE-SHARING.md](FOOTAGE-SHARING.md)。

- **配る側**: `"role": "master"`、`"shareDir": "/home/<ユーザー名>/syncbox/share"` のように決める（または `--share フォルダ`）。そのフォルダに映像を置く。ファイルが増えたり変わったりすると、知らせの `fs`（一覧の rev）が変わる。
- **取る側**: 何も要らない（標準で `fetch` は true）。**映像のファイルが無いまま電源を入れてよい**（マスターが映像を配るのを待って、取り終えてから、再生を始める）。
- **再生中に、マスターが映像を差し替えたら**: フォロワーは**ゆっくり**取り（毎秒 8 MB まで）、**次のループの切れ目**で開き直して、また時間に合わせる（その一瞬は、映像が途切れる）。
- 取り終えてから、SHA-256 を確かめて、置き換える（途中で壊れたものは使わない）。**途中で止まっても、続きから取る**。空きが足りなければ、何も書かず、マスターの一覧に「容量不足」と出る。
- **名前で選ぶ**: フォロワーは、**自分の映像と同じ名前**のファイルだけを取る。マスターの一覧に無ければ「素材がない」と知らせる（手元のファイルは消さない）。
- **鍵はない**。同じネットワークの誰でも、配っているファイルを読める。**展示の専用ネットワークで使う**。
- 状態ページの「素材」に、配っている数と送った量、取っている映像の進み具合が出る。

### マスターが素材を配れないとき

新しい版の SyncPlayer の Mac がマスターなら、開いているショーの素材を配るので、何も要らない。素材を配れないマスター（古い版など）のときは、**素材のあるマシン（たとえば、マスターの Mac）で、フォルダを配るコマンドを動かし**、箱は、その番地から取る。マスターが誰でも、関係しない。

```sh
# 素材のあるマシンで（Python 3 が要る）
python3 box/footage.py serve ~/Movies/展示素材       # Ctrl+C で止める

# 箱の ~/syncbox/syncbox.json に
"footageFrom": "192.168.1.9"                         # 取得先の番地（`:番号` は省略可）
```

箱を使わずに、一度だけ素材を取るなら: `python3 box/footage.py fetch 192.168.1.9 保存先フォルダ [ファイル名...]`（名前を省くと、全部）。

## Seat（箱の席と、流す映像）

箱は Seat を持てる。決め方は 2 つ。

- 設定の `seat`（または `--seat B`）。
- マスターの割り当て（ビーコンの `sa`。箱の `name` あて）。割り当ては設定より新しいので、こちらに替わる。

**箱は 1 画面用の機器**。ping に `screens: 1` を添える。Seat があるときは、マスターのショー（`sh`）を読み、その Seat の **Screen を 1 つだけ**選んで、**見えているいちばん手前のレイヤーの映像**を全画面で流す（重ね合わせ・位置・マスク・Slice はしない）。

- どの Screen かは、マスターの指定（ビーコンの `ss`。箱の `name` あてに Screen の id）。指定が無い、または Seat にその id が無ければ、**最初の Screen**。
- 選んだ Screen に見えるレイヤーが無ければ**黒**（ほかの Screen の映像は借りない。映像の復号もしない）。黒は箱が作る小さな映像（`.syncbox-black.y4m`、設定ファイルの隣）で、画面は箱の標準の表示モードのままにする。
- HDMI の口の番号は関係ない。

箱に無い映像はマスターから取り（素材の配布）、届いてから切り替える。切り替えは SyncBox が自分で起動し直すので、数秒間絵が止まる／消える。`sequence` の箱は Seat を名乗るだけで映像は変えない。

Seat と映像は設定ファイルの隣の `seat-state.json` に覚え、再起動後も同じになる。設定の `seat` を書き替えると、覚えたものは捨てる。Seat がまだ無い箱は ping に `sc: false` を添え、`seat` を送らない。

**マスター側の対応が要る**: v0.4.0 の Mac のマスターは、箱（linux）に Seat を割り当てず、Screen の指定（`ss`）も送らない。どちらも、その後の main（#253、#256）に入っている。v0.4.0 のマスターのときは、設定の `seat` で決め、Seat の最初の Screen を流す。

## モニターを替えたとき

画面に直接出す設定では、SyncBox が 1 秒おきに HDMI の接続と画面の情報（EDID）を調べます。**別の画面に付け替えた、または抜いて挿し直した**と分かると、3 秒ほど落ち着くのを待ってから自分で起動し直し、新しい画面の表示モードで出し直します（数秒間絵が消える）。ログには `the screen was changed or plugged in again: starting again` と出ます。起動に失敗したときは、2 秒後にサービスがもう一度起動します（mpv のエラー文は `journalctl -u syncbox` に残ります）。何もつながっていない間と、一瞬の接触切れ（1 秒程度）では起動し直しません。

付け替えたのに前の画面向けの絵のまま（帯や潰れが出る。長く続けるとパネルに残像が残ることもある）のときは、Pi が気づいていません。ケーブルを Pi 側で抜いて、5 秒待ってから挿してください。

案 A の順番再生（`sequence`）: `syncbox.json` に `"sequence": ["a.mp4", "b.mp4"]`（同じフォルダ、名前は別々）。動画をつないで 1 本として扱い、共通のループは長さの合計。境目は mpv の先読みで止めずに進むが、実機（Pi 4、HEVC 1080p30）では次の動画の最初のコマが約 0.1 秒遅れ、速さの微調整で 1 秒ほどで戻る。

## Raspberry Pi 4 での注意（実機で分かったこと）

- **`--profile=fast` が要る。** 画面に出す設定（`--vo=gpu --gpu-context=drm`）のままだと、Pi 4（Raspberry Pi OS Lite trixie、mpv 0.40）で 1080p の HEVC を 1024×600 や大きな画面に出したとき、描画が間に合わず、再生が実時間の約 2 割しか進まなかった（コマ落ちの数字には出ない）。`--profile=fast`（描画を軽くする）を付けると、実時間で再生し、コマ落ち 0、ハードウェアでの復号（`hwdec: drm`）のまま動いた。`--vo=drm` は実時間で進むが、1 秒に約 20 コマを落とした。
- 画面（HDMI）がどの口にもつながっていないと、SyncBox は終わらずに待つ。ログに `no screen found (nothing connected on HDMI): waiting for one` と出し、2 秒おきに調べ、つながると `screen found` を出して始める（画面に直接出す設定のときだけ。`--vo=null` なら待たない）。待っている間は状態ページ（8047 番）は開かない。
- mpv は起動したときにつながっていた口に出す。口を差し替えると、SyncBox が自分で起動し直す（「モニターを替えたとき」）。
- 頭出しのあとの最初のコマは、画面に出す設定だと遅れて出ることがある。その遅れを最初の頭出しで測って学習し、次からは先の位置へ飛んで始める（Controller の `start_lag`）。

## 時間の合わせ方

- 時計合わせと予定は Mac と同じ（[README のしくみ](../README.md#しくみ)）。
- mpv には「この時刻に再生を始める」呼び出しが無いので、頭出しは「少し先へ飛んで止め、その時刻に再生を始める」で行う（0.5 秒先）。
- 走り出したあとは 0.05 秒ごとに再生位置と予定を比べ、ならしたずれが 4 ms を超えたら速さを 0.95〜1.05 倍の間で少し変えて戻す（mpv は速さを変えても止まらない）。1 回でも 0.25 秒を超えたら頭出しし直す。
- **映像 1 本のとき（標準）:** mpv 自身のループ（`loop-file`）は周ごとに約 1 コマ長く止まる（box-1、24 fps で約 42 ms）。そこで、同じ映像を何度も並べたリスト（ffmpeg の `ffconcat`、1 件の長さ = 映像の長さ、約 1 日ぶん・最大 1 万件）を作り、長い 1 本の映像として再生する。ループ点で止まらず、コマも抜けない。リストの終わり（4 秒の映像で約 11 時間後）だけ mpv が先頭に戻る。長さは `ffprobe` で読むので、読めないときは下の「mpv 自身のループ」に戻り、ログに残す。
- このときの再生位置は、**mpv が新しいコマを知らせた瞬間**から数える（`time-pos` の変化の通知）。聞いて返る値は表示中のコマの時刻で、最大 1 コマ古い。
- 順番再生・`"gapless": false`（`--no-gapless`）・リストにできないときは、mpv が返す再生位置（表示中のコマの時刻）に半コマぶん足して比べる（どちらの場合も `--pos-bias` で変えられる）。以下の継ぎ目の補正は、このうち映像 1 本の mpv 自身のループと順番再生のためのもの。
- 共通のループが自分の映像と同じ長さのときは mpv がそのままループする。ただし mpv のループは絵の再開が遅れる（Pi 4 で約 30 ms）。そこで、ループ点のあと 0.1〜1.1 秒の遅れを毎回測り、遅れていれば、次の周からループ点の**前**に頭出し（先頭へ seek）を送る（0.004〜0.15 秒前）。測っているあいだは速さで直さない。
- **2 種類の周は別々に学習する。** mpv 自身のループと、早めの頭出しで回した周は出方が違う（box-1 の実測では、前者は約 32 ms 遅れ、後者はほぼ早めた時間ぶんだけ早い）。mpv 自身の周は「早出しを使うか」を決めるだけで、何秒早く送るかは早出しで回した周だけから学ぶ。早出し量は 0 には戻さない（戻すと 2 種類の周が交互になり、ずれが早い・遅いに揺れる）。5 ms 未満のずれは直さない。ループが 10 秒より短いときは 4 周の平均で直す。
- 早出しで回した周が落ち着かないとき（4 周の平均が 20 ms を超えるか、ばらつきが 25 ms を超える、が 2 回続く）は、映像を入れ替えるまで補正を切って mpv 自身のループに戻し、ログに 1 行残す（ループの長さによらない）。`"seam": false` か `--no-seam` で最初から切れる。
- 共通のループが自分の映像より長いときは、最後のコマで止めて待ち、ループの点の 0.2 秒前に頭のコマを出して、その時刻に再生を始める。 繰り返しリストでは、絵が頭出しのあとすぐ動き出すぶん、再生を始める時刻を毎回の結果から学んで少し遅らせる（早める）。

## 試し方（Mac も箱も無いところで）

```sh
python3 -m unittest box/test_syncbox.py box/test_footage.py
```

仮の再生器と仮の時計で、頭出し・時計の差・速さの直し・ループ・最後のコマで待つ・止める／飛ぶ、と、同じ機械の中でのマスターとフォロワーのやりとりを確かめる。`fake_mpv.py` は mpv の代わりに IPC に答えるだけの試験用（画面は出ない）。

## 実機でまだ確かめること

1. Pi 5 で HEVC 1080p と 4K がハードで解けて、コマ落ちなく出るか（`mpvArgs` の `--hwdec` が効いているか）。
2. Mac（マスター）＋箱（フォロワー）で、`log` のずれ（mean）が数 ms 以内に落ち着くか、速さの直しが続かないか。
3. 箱がマスター、Mac がフォロワーでも合うか（Mac の札にマスターの名前が出るか）。
4. 2 台を並べてカメラで撮り、画面のずれが 1 コマ以内か。
5. mpv 自身のループの継ぎ目で止まりやすくないか、継ぎ目のあとにずれが残らないか。
6. 共通のループが長いとき、最後のコマで待って頭から合うか。
7. 電源を抜いて入れ直すと、自動で始まって合うか。

---

## English

# SyncBox 0.2.0 (a playback box on a Raspberry Pi)

SyncBox turns a Raspberry Pi into a "box" that plays in sync with SyncPlayer on Macs. Power it on and it loops one movie full screen, matched to the SyncPlayer on the same LAN. Macs and boxes can be mixed in one installation, and boxes also work among themselves (make one of them the master).

- The sync messages are exactly those of SyncPlayer for Mac (UDP 47800 and 47801: clock alignment, scheduled start, common loop). Use Macs on v0.3.0 or later.
- mpv does the playback; `syncbox.py` (a single file using only the Python standard library) drives mpv to keep time.
- It can loop one movie full screen (or play several in order), be a follower or the master, change movies with its Seat, receive footage, serve a status page and start at power-on. It has no layer compositing, positioning, four-corner warp, mesh, mask or Slice, no lighting and no buttons yet.
- Tried on a real **Raspberry Pi 4** (Raspberry Pi OS Lite trixie, mpv 0.40). It has not been run on a Pi 5.

## What you need

| Item | Rough price (JPY, tax included) |
| --- | --- |
| Raspberry Pi 5 / 4GB | 22,990 |
| Official case (with fan) | 2,200 |
| 27W USB-C power supply (official) | about 2,000 |
| microSD 32GB (industrial grade if possible) | 1,000 to 3,000 |
| micro HDMI to HDMI cable | about 1,000 |
| LAN cable (wired is recommended for sync) | - |

The table is for a Pi 5. A Pi 4 takes a 5.1V 3A USB-C supply (official 15W) and the same micro HDMI cable.

## Power

- **Use the official supply, or a USB-C supply of the same rating** (5.1V 3A for a Pi 4, 5.1V 5A for a Pi 5). Do not power it from a computer's USB port or a small phone charger. A thin or long cable also lowers the voltage.
- We recommend **not powering a small LCD from the Pi's USB ports** (the Pi's supply then has to carry it too). Give the LCD its own supply.
- When the voltage is too low the Pi slows itself down, which can drop frames and disturb the sync. A few seconds of under-voltage were recorded during testing on the real box.
- To check: look at the power note on the status page. On the box, `vcgencmd get_throttled` (`throttled=0x0` means no problem since boot; `0x50000` means under-voltage and throttling have happened since boot) and `journalctl -k | grep -i voltage`.
- It is safer to **run `sudo shutdown -h now` before unplugging** (pulling the power while it runs can damage the microSD card).

## Installing

1. With Raspberry Pi Imager, write **Raspberry Pi OS Lite (64-bit)** to the microSD card. In its settings choose a user name, enable SSH and set a host name (for example `box-1`).
2. Boot the box, copy this folder from the Mac and install.

   ```sh
   scp -r box box-1.local:
   ssh box-1.local 'sudo sh box/install.sh'
   ```

3. Convert the movie to HEVC (H.265) and copy it to `~/syncbox/` on the box. A Pi 5 decodes only HEVC in hardware (H.264 is decoded by the CPU and is heavy). HEVC is recommended for 1080p on a Pi 4 too.

   ```sh
   ffmpeg -i source.mov -c:v libx265 -crf 20 -preset medium -g 30 -pix_fmt yuv420p -tag:v hvc1 -an movie.mp4
   scp movie.mp4 box-1.local:syncbox/
   ```

4. Edit `~/syncbox/syncbox.json` and restart (`sudo systemctl restart syncbox`). From then on, powering on is all it takes.

## Settings (syncbox.json)

| Key | Meaning |
| --- | --- |
| `movie` | Movie file (may be relative to this settings file) |
| `role` | `follower` (default, follows the master) or `master` |
| `name` | Name (shown on the Mac) |
| `seat` | This box's Seat name (see "Seat") |
| `autoplay` | As master, start playing at boot (default true) |
| `loop` | As master, the common loop length in seconds (0 = automatic: the longest movie of all machines) |
| `ownLoop` | As master, true makes each movie loop at its own length |
| `audio` | Play the movie's sound (default false) |
| `volume` / `volumeR` / `audioDevice` | Volume (0.0 to 1.0), the right channel's own volume (absent = same as the left; Mac Audio's L / R volumes; not verified on hardware), and the mpv audio device (not verified on hardware). Sending L and R to different outputs is not supported on this box |
| `broadcast` / `to` | As master, where to send the messages (on a LAN where broadcast does not pass, list the other machines in `to`) |
| `log` | Print offset, speed and round-trip time every second (see with `journalctl -u syncbox -f`) |
| `seam` | Correction at the loop seam of mpv's own loop (default true; used only when the movie is not played as a repeated list) |
| `gapless` | One movie is played as a list of itself, without a stop at the loop point (default true; false uses mpv's own loop) |
| `sync` | `true` (Sync, default) or `false` (No-Sync). No-Sync opens no sync port (47800, 47801, 47802) or Bonjour, sends and hears nothing, and plays the movie alone. The argument `--sync` / `--no-sync` beats the config file |
| `web` | Port of the status page (default 8047; 0 turns it off) |
| `webFrame` | Let the status page show movie frames (default true) |
| `shareDir` | As master, hand the files of this folder to followers (default: no sharing). Only ordinary files directly in the folder; nothing starting with `.`, no `.part`, no folders |
| `footagePort` | TCP port for sharing footage (default 47802) |
| `fetch` | As follower, take its own movie from the master when it is missing or different (default true) |
| `footageFrom` | As follower, take footage **from this address** (`192.168.1.9` or `mac.local:47802`), for a master that cannot share. Run `python3 footage.py serve FOLDER` there (any machine with Python). Without it, the address in the master's messages is used |
| `fetchAll` | Take everything on the master's list (default false) |
| `fetchMBps` | Speed limit while taking a new version of the movie being played (default 8, MB/s) |
| `fetchReserveMB` | Free space to keep before fetching (default 1024, MB) |
| `displayMode` | Screen mode. `auto` (default) picks, from the connected screen's modes and the movie's frame rate and size, a **refresh rate that is a whole multiple of the frame rate** (60 Hz for 30 fps) and the **screen's own aspect ratio** (that of the first mode in the list), at the smallest resolution equal to or a little above the movie. A wide monitor fed a 16:9 signal stretches it, so the screen's own shape is chosen and mpv adds black bars. If no mode of that shape fits the frame rate, the frame rate wins over the shape; if nothing fits, the screen's default mode is used. `preferred` does not choose. A fixed value such as `1920x1080@60` also works. A `--drm-mode` in `mpvArgs` takes precedence |
| `mpvArgs` | Options passed to mpv (video output, hardware decoding). Default `--vo=gpu --gpu-context=drm --hwdec=auto --profile=fast`. To watch only the state without a screen: `--vo=null --ao=null --hwdec=auto-copy` |

The same can be done from the command line: `python3 syncbox.py movie.mp4 --master --log`.

## In the Mac's lists

A follower box adds its name, kind (`linux`), offset, notes, Seat and movie name to its clock queries. While a Mac is the **master**, the box appears as a Linux machine in the Setup list and the Seat Map (Shift+Cmd+M) (v0.3.8 and later).

- The Seat Map turns orange when the offset is above 1 ms. The box reads mpv's position one 30 fps frame (about 33 ms) at a time, so even the smoothed value often does not get below 1 ms.
- A follower box broadcasts its presence (`h`) every 2 s. Mac followers that hear it can list the box in Seat Map even when the master supplies no device list.
- Notes appear only when mpv has stopped, or while under-voltage, throttling or a temperature limit is happening.
- The version is sent as `syncbox-0.2.0`. The Setup list marks machines whose version differs from the Mac's.
- When the box is the master it records the followers' names but does not show them anywhere yet.

## Status page

Open `http://box-1.local:8047/` (box-1 being the box's host name) from a Mac or iPad on the same LAN to see the state, the master, the offset (graph of the last 3 minutes), the position, dropped frames, temperature, power notes and free space. Switching on the periodic display also shows the frame the box has decoded (not the HDMI output itself).

With `avahi-browse` (`avahi-utils`, installed by `install.sh`) the box looks every 5 s for iPhones and iPads that announce themselves over Bonjour (`_syncplayer-here._udp`) and lists them in a "Machines on this LAN (Bonjour)" table (name, OS, version, Seat, Screen count, address). It only listens, and the table is hidden when there are none. Without `avahi-browse`, or when it fails, the page says "Bonjour not available" and playback goes on.

The page is view only. **It has no password**, so anyone on the same network can see the state and the frames. Use it on a network of its own for the exhibition or show (`"webFrame": false` hides frames, `"web": 0` turns the page off).

## Footage sharing (the master hands out movies)

A master box serves the `shareDir` folder, and a follower box takes its own movie (the file name in `movie`) **when it is missing or different**. Specification: [FOOTAGE-SHARING.md](FOOTAGE-SHARING.md) (Japanese).

- **Serving side:** set `"role": "master"` and `"shareDir": "/home/<user name>/syncbox/share"` (or `--share FOLDER`) and put the movies there.
- **Receiving side:** nothing is needed (`fetch` is true by default). **The box may be powered on without its movie** (it waits for the master, fetches, then plays).
- **If the master replaces a movie during playback,** the follower fetches it slowly (up to 8 MB/s) and reopens it at the next loop point (the picture breaks for a moment).
- A file is checked by SHA-256 before it replaces anything. An interrupted fetch continues where it stopped. Without enough space nothing is written and the master's list says so.
- A follower takes only files **with the same name as its own movie**. If the master has none it reports that the footage is missing (local files are not deleted).
- **There is no key.** Anyone on the same network can read the shared files. **Use a network of its own.**

### When the master cannot share

A SyncPlayer Mac of a recent version serves the footage of its open show, so nothing is needed. For a master that cannot (an older version), run the sharing command on a machine that has the footage and point the box at it.

```sh
# On the machine with the footage (needs Python 3)
python3 box/footage.py serve ~/Movies/exhibit       # Ctrl+C stops it

# In ~/syncbox/syncbox.json on the box
"footageFrom": "192.168.1.9"                         # address to fetch from (":port" optional)
```

To fetch once without a box: `python3 box/footage.py fetch 192.168.1.9 DESTINATION [file names...]` (no names means everything).

## Seat (the box's place, and which movie it plays)

A box can have a Seat, decided in two ways.

- The `seat` setting (or `--seat B`).
- The master's assignment (beacon `sa`, addressed to the box's `name`). It is newer than the setting and replaces it.

**The box is a one-screen device.** Its ping says `screens: 1`. With a Seat it reads the master's show (`sh`), picks **one Screen** of that Seat and plays, full screen, **the movie of the frontmost visible layer** (no compositing, position, mask or Slice).

- The Screen is the one the master names (beacon `ss`, a Screen id for the box's `name`). Without one, or if the Seat has no such id, it is the **first Screen**.
- If that Screen has no visible layer the picture is **black** (no other Screen's movie is borrowed and nothing is decoded in the background). The black is a tiny movie the box writes itself (`.syncbox-black.y4m`, next to the settings).
- The HDMI port number does not matter.

Movies the box lacks are taken from the master, and it switches after they arrive by restarting itself, so the picture freezes or disappears for a few seconds. A `sequence` box reports its Seat but keeps its movies.

The Seat and movie are kept in `seat-state.json` next to the settings and survive a reboot. Changing `seat` in the settings discards what was kept. A box with no Seat yet sends `sc: false` and no `seat`.

**The master has to support this:** a v0.4.0 Mac master assigns no Seat to a box (linux) and sends no Screen choice (`ss`). Both are in main after that release (#253, #256). With a v0.4.0 master, set `seat` in the settings; the Seat's first Screen is played.

## Changing the display

When drawing straight to the screen, SyncBox looks at the HDMI connection and the screen's information (EDID) once a second. If **another screen was connected, or the same one was unplugged and plugged back in**, it waits about 3 seconds for things to settle and restarts itself, opening the picture in the new screen's mode (the picture disappears for a few seconds). The log says `the screen was changed or plugged in again: starting again`. If the start fails, the service starts again 2 seconds later (mpv's error text stays in `journalctl -u syncbox`). Nothing happens while no screen is connected, or for a blink of the contact (about a second).

If the picture still has the shape for the previous screen (bars or squashing; left for long it may cause image retention), the Pi has not noticed. Unplug the cable at the Pi, wait 5 seconds and plug it in again.

Playing in order (`sequence`): `"sequence": ["a.mp4", "b.mp4"]` in `syncbox.json` (same folder, different names). The movies are treated as one long movie and the common loop is their total. mpv prefetches the next one, but on a real Pi 4 (HEVC 1080p30) its first frame is about 0.1 s late and the speed trim recovers in about a second.

## Notes for Raspberry Pi 4 (found on real hardware)

- **`--profile=fast` is needed.** With plain `--vo=gpu --gpu-context=drm`, a Pi 4 showing 1080p HEVC on a 1024x600 or large screen could not draw in time and played at only about 20% of real time (the dropped-frame counter did not show it). With `--profile=fast` it played in real time with no drops, still decoding in hardware (`hwdec: drm`). `--vo=drm` ran in real time but dropped about 20 frames a second.
- With nothing connected to any HDMI port SyncBox waits instead of exiting. It logs `no screen found (nothing connected on HDMI): waiting for one`, looks every 2 seconds and starts after `screen found` (only when drawing to the screen; not with `--vo=null`). The status page is not open while it waits.
- mpv draws to the port that was connected when it started. Moving the cable makes SyncBox restart itself (see "Changing the display").
- The first frame after a seek can be late when drawing to the screen. The delay is measured at the first seek and later seeks aim ahead by that much (`start_lag` in the Controller).

## How time is kept

- Clock alignment and schedule are the same as on the Mac ([How it works](../README.md#how-it-works)).
- mpv has no "start playing at this time" call, so a seek jumps a little ahead (0.5 s), stops, and starts at that time.
- While playing, position and schedule are compared every 0.05 s. When the smoothed offset exceeds 4 ms the speed is changed slightly (0.95 to 1.05) to recover. A single offset above 0.25 s triggers a new seek.
- **One movie (default):** mpv's own loop (`loop-file`) holds about one frame too long every round (about 42 ms at 24 fps on box-1). So the box writes a list of the same movie over and over (ffmpeg's `ffconcat`, each entry as long as the movie, about a day of it, at most 10,000 entries) and plays it as one long movie. There is no stop at the loop point and no frame is lost. mpv goes back to the start only at the end of the list (after about 11 hours for a 4 s movie). The length is read with `ffprobe`; when it cannot be, mpv's own loop is used and the log says so.
- The position is then counted from **the moment mpv reports a new picture** (property changes of `time-pos`). Asked for, it is the time of the picture shown, up to a frame old.
- For a sequence, with `"gapless": false` (`--no-gapless`) or when no list can be made, half a frame is added to the position mpv returns before comparing (`--pos-bias` changes it in both cases). The seam correction below is for mpv's own loop of one movie and for sequences.
- When the common loop is as long as the movie, mpv loops by itself. Its loop resumes late (about 30 ms on a Pi 4), so the delay is measured 0.1 to 1.1 s after each loop point and, when it is late, a seek to the start is sent **before** the loop point from the next round (0.004 to 0.15 s before). The speed is left alone while measuring.
- **The two kinds of loop are learned apart.** mpv's own loop and a loop made by the early seek do not come out alike (measured on box-1: the first about 32 ms late, the second early by about as much as the seek was sent early). mpv's own loops only decide whether the early seek is wanted; how early it is sent is learned from the loops made by the seek alone. The lead never returns to zero (the two kinds would be taken in turn and the picture would swing between early and late). Offsets under 5 ms are not corrected. A loop shorter than 10 s is corrected on the mean of 4 loops.
- If the loops made by the seek do not settle (twice in a row: the mean of 4 loops is further out than 20 ms or they spread more than 25 ms), the correction is switched off until the movie is replaced, mpv's own loop is used and one line is logged (whatever the loop length). `"seam": false` or `--no-seam` turns it off from the start.
- When the common loop is longer than the movie, the box waits on the last frame, shows the first frame 0.2 s before the loop point and starts at that time. With the repeated list the picture moves on sooner after the seek, so the time the playback is started is learned from each round and shifted a little.

## Trying it without a Mac or a box

```sh
python3 -m unittest box/test_syncbox.py box/test_footage.py
```

A simulated player and clock check seeking, clock differences, speed trim, looping, waiting on the last frame, pause and jumps, and a master and follower talking on one machine. `fake_mpv.py` only answers mpv's IPC for testing (no picture).

## Still to be checked on hardware

1. On a Pi 5, HEVC 1080p and 4K decode in hardware and play without drops (whether `--hwdec` takes effect).
2. With a Mac as master and a box as follower, whether the logged mean offset settles within a few ms without constant speed trimming.
3. Whether it also matches with the box as master and the Mac as follower.
4. Two screens side by side filmed with a camera: whether they are within one frame.
5. Whether mpv's own loop seam stalls or leaves an offset.
6. With a longer common loop, waiting on the last frame and restarting from the top.
7. Whether it starts and matches by itself after power is removed and restored.
