# SyncPlayer

日本語 | [English](#english)

10 台ほどの Mac で映像を同期再生するソフト（常設の展示や公演向け）。各 Mac が手元のファイルを再生し、LAN の UDP だけで時間を合わせる。どの Mac もマスターにもフォロワーにもなれる。

v0.3 から、1 台で複数の映像を重ねて出せる。版ごとの違いは [版の履歴](CHANGELOG.md) にある。

- **映像**（クリップ）: そのショーで使う映像ファイル。何本でも足せる。
- **Screen**: ディスプレイごとの窓。ノート PC 1 台から、つないだ外部ディスプレイの数だけ（MacBook Air の M1・M2 は外部 1 枚）。全画面にも窓にもできる。
- **レイヤー**: Screen の中に映像を重ねて並べる。レイヤーごとに位置・大きさ・回転、切り取りとぼかし、マスク、四隅、曲面メッシュ、不透明度をかける。エッジブレンドは Screen ごと（その Screen のすべてのレイヤーに効く）。
- **ショー**: 上の全部を 1 つの `.syncshow` ファイルに保存する。ダブルクリックで開ける。

v0.4 の主な追加（Mac と Windows、詳しくは [版の履歴](CHANGELOG.md)）:

- **Slice**（映像の一部を、別の映像のように使う。以前は「Cut」と呼んでいた）: レイヤーが 1 つずつ持つ。四角か、描いた多角形・ベジェの形で切り抜く。Properties の「Slice」の行で足す・消す。
- **Seat**（展示の中の 1 台ぶんの役割）: Seat の追加・複製・名前変更・削除は Seat Map（⇧⌘M）に集めた。別の Seat の Screen を、マスターのまま編集できる（編集中は緑の帯と「戻る」ボタンが出る）。
- **新規ショー／いまのショーをクリア**（ファイルメニュー）、**保存場所の指定**、Layers・Footage の空白からドラッグして四角く選ぶ操作。

## Raspberry Pi の箱（SyncBox 0.2.0）

`box/` に、Raspberry Pi を同じショーに加える再生の箱（SyncBox）がある。Mac と同じ知らせで同期し、Seat の Screen 1 つぶんの映像を全画面で流す。実機の確認は Raspberry Pi 4 で行った（Pi 5 は未確認）。入れ方は [box/README.md](box/README.md)、ダウンロードは [Releases の一覧](https://github.com/akiranakayasu-eng/SyncPlayer/releases)の `syncbox-v` で始まる最新のもの（`syncbox-<版>.tar.gz`）。

## しくみ

1. 時計合わせ: フォロワーがマスターに往復の問い合わせを送り、約 1 分ぶんのうち往復の短い 5 回から「マスターの時計 − 自分の時計」を出す（NTP と同じ考え）。
2. 開始の予約: マスターは「マスターの時計で T に、映像の P 秒から再生」と 0.2 秒おきに知らせる。各 Mac は自分の時計に直して `AVPlayer.setRate(_:time:atHostTime:)` で予約再生する。
3. ずれの直し: 再生はホストの時計で進める（`AVPlayer.sourceClock`）。0.05 秒おきに今の再生位置と予定の位置を比べ、平均で 4 ms を超えたら（1 回でも 40 ms を超えたら）予約し直す。速さの書き換えは AVPlayer が 10 ms ほど止まるので使わない。
4. ループ: 2 つのプレイヤーを交互に使い、次の周を継ぎ目の時刻ちょうどに予約するので、継ぎ目で止まらない。
   標準は「全部いっしょにループ」。すべての Mac のすべての映像が、いちばん長い映像の尺（または決めた秒数）で同時に頭へ戻る。短い映像は最後のコマで待つ。1 フレームだけ長さの違う映像が混ざっても、頭はそろう。切ると、映像ごとに自分の尺でループする。
   いちばん長い映像の尺は、フォロワーが知らせてくる長さから自動で決まる。長い映像の台が 5 分以上聞こえなくなると、残りの台の長さに縮む。展示では、操作の窓の「長さ」に秒数を入れて固定するのが確実。
5. 役の切り替え: M キーでマスターになると、今の再生をそのまま引き継ぐ。前のマスターは新しいマスターの知らせを聞いて自動でフォロワーに戻る（新しくマスターになった方が優先）。
6. 表示: 映像のフレームを YUV のまま（8 ビット。ProRes 422 は 4:2:2、ProRes 4444 は 4:4:4、ほかは 4:2:0。届かない Mac では次の形に下げる）GPU に渡し、Metal で描く。色の行列は映像の印に従う（印が無ければ 720 ライン未満は BT.601、ほかは BT.709。HDR は明るさを合わせない）。細かい三角形の格子で四隅・曲面メッシュ・位置・大きさ・回転をかけ、切り取り・ぼかし・エッジブレンド・確認用の格子は画素ごとに計算する。同期のタイミングには触れない。

## ダウンロードして使う

1. [Releases](https://github.com/akiranakayasu-eng/SyncPlayer/releases/latest) から `SyncPlayer-<版>-macOS.zip` をダウンロードし、ダブルクリックで展開する。出てきた `SyncPlayer <版>.app`（名前に版が入っている）を「アプリケーション」フォルダに入れ、前の版はごみ箱へ（macOS 13 以降、Apple シリコンと Intel の両方で動く）。
2. 初めて開くときだけ、macOS に止められる（Apple の公証を受けていないため）。
   - macOS 15 以降: ダブルクリックして出る画面で「完了」を押す。「システム設定」→「プライバシーとセキュリティ」を開き、下の方の「"SyncPlayer" は開かれませんでした」の横の「このまま開く」を押して、パスワードを入れる。
   - macOS 13・14: `SyncPlayer <版>.app` を右クリック（control キーを押しながらクリック）→「開く」→ 出た画面で「開く」。
3. 「ローカルネットワーク上のデバイスの検出と接続」を求められたら「許可」を押す（Mac 同士で時刻を合わせるのに要る）。新しい版を初めて開く 1 回目は、全画面にする前にダブルクリックで開いてこの許可を済ませておく（全画面の後ろに隠れないように）。
4. 映像を選ぶ画面で、再生する映像を選ぶ（複数選べる）。1 台で M キーを押してマスターにし、space で再生する。
5. 操作の窓で、Screen・レイヤー・映像を足したり、出すディスプレイを選んだりする。「保存…」で `.syncshow` にしておくと、次からはそのファイルをダブルクリックするだけで開く。

2 回目からはアプリのダブルクリックだけで開き、前のショーを読む。開いた `.syncshow` には、調整が自動で書き込まれる（初めて書く前の中身は `~/Library/Application Support/SyncPlayer/backups/` に 1 つ控える）。展示全体（全部の Seat）が 1 つの .syncshow に入り、どの Mac も同じファイルを開いて自分の Seat を選ぶ（Seat は Mac ごとに覚える）。ほかの Mac へは ファイル ▸ 素材をまとめる…（⇧⌘E）でフォルダか zip にまとめて運ぶ。

複数の Mac で使うときの注意:

- Mac ごとに自分のショーのファイルを持つ。1 つの `.syncshow` を同期フォルダに置いて何台もで開くと、各 Mac の調整が同じファイルに書かれて上書きし合う。
- 映像はショーのファイルと同じフォルダに置くと、別の Mac に写してもそのまま開ける（元の場所に映像が無ければ、ショーの隣を探す）。
- ループの設定（全部いっしょ・長さ）はマスターのショーのものが使われる。全台で同じにしておく。
- 全台を同じ版にする。v0.2 の台は共通のループを知らない。
- 版はビルドまで比べる（例「0.3 (77a15b9)」）。Releases の版と手元でビルドした版を混ぜると「版がちがう」と出る。v0.3.2 以前の台は版を送らないので「古い版」と出る。

### サンプル（映像と設定）

[Releases](https://github.com/akiranakayasu-eng/SyncPlayer/releases/latest) の `SyncPlayer-<版>-samples.zip`（v0.3.3 から）は、アプリとは別のダウンロード。展開すると `SyncPlayer-サンプル` フォルダに、音入りのサンプル映像 10 本（1280×720・30fps・20 秒。絵の変わり目と音が同じ瞬間に出るので、何台かのずれを目と耳で確かめられる）、丸いマスクの見本、Runway で作った音のはっきりした 4 秒の映像 10 本、そのままダブルクリックで開けるショー 7 つ（映像 1 本・4 分割・重ねとマスク・台形と切り取り・何台かでそろえる・Runway の映像 2 つ）と `使い方.txt` が入っている。フォルダの中は名前を変えずに、フォルダごと使う（ショーは同じフォルダの映像とマスクを探す）。何台かで試すときは、全部の Mac にフォルダを写す。映像は `tools/make-samples.sh`（ffmpeg）で作り直せる。

## Windows 版

Mac 版のマスターに合わせて映像を出す Windows 版（`cross/win-player`）。署名なしで配っています。

1. [Releases の一覧](https://github.com/akiranakayasu-eng/SyncPlayer/releases)（`win-v` で始まる最新のもの）から `SyncPlayer-<版>-Windows.zip` をダウンロードし、右クリック →「すべて展開」。中の `SyncPlayer.exe` `ffmpeg.exe` `ffprobe.exe` は同じフォルダに置いたままにする。
2. `SyncPlayer.exe` をダブルクリック。初めてのときだけ「Windows によって PC が保護されました」と出る（署名をしていないため）。**「詳細情報」→「実行」**を押す。zip が開けないときは zip の「プロパティ」で「許可する」にチェックしてから展開し直す。
3. ファイアウォールが聞いたら「プライベート ネットワーク」を許可する。UDP 47800/47801（時刻合わせ）と、マスターのとき TCP 47802（ショーと素材の配布・機器の一覧）を使う。許可しないとフォロワーはマスターを見つけられない。
4. 開く `.syncshow` を選ぶ。次からは前のショーを自動で開く。
5. ノートン（Avast 系）などが、同梱の `ffmpeg.exe` `ffprobe.exe` や `SyncPlayer.exe` を「脅威」「詳しく調査が必要」と止めることがある（署名のない exe は評判がまだ無く、ふるまい検査の誤検知になりやすい。zip は GitHub Actions で公開ソースから組み立てている）。止められたら次のとおり。
   - zip の SHA256 を Releases の `.sha256` と照らし合わせて、本物か確かめる: PowerShell で `Get-FileHash .\SyncPlayer-0.2.0-Windows.zip`（版は読み替える）。
   - ノートンの「セキュリティ履歴」から、止められたファイルを**復元**し、そのフォルダ（展開した `SyncPlayer` フォルダ）を「除外（例外）」に入れる。検疫への移動を拒まれて「脅威を削除できません」と出ても、ファイルは消えていないので、復元して除外すればよい。
   - 「SyncPlayer.exe を調査のため送信しました。分析は数時間」と出たときは、その間はブロックが続く。分析が終わるまで待つか、上の除外を入れる。
   - 署名つきの exe にするには証明書が要る（まだ買っていない）。署名すれば止められにくくなるが、評判がたまるまでは出ることがある。

**注意: 認証も暗号もありません。** 展示専用の閉じた LAN（インターネットにつながず、関係のない機器を入れない）で使ってください。学内・公衆のネットワークでは使わないでください。

詳しくは `cross/win-player/README.md`。Mac 版と同じ版の約束（`docs/protocol.md`）で話すので、全台を同じ版にそろえてください。

## 使い方

自分でビルドするときは `tools/make-app.sh` で `build/SyncPlayer <版> <コミット>.app` を作る（`UNIVERSAL=1` で Intel 用も入れる）。配布用の zip は GitHub Actions の release（Actions タブの「Run workflow」で版を入れる）が作って Releases に置く。起動するとフォロワーになり（M キーでマスターに）、前のショーを開く（初めてのときは映像を選ぶ画面が出る）。

```
swift build -c release
.build/release/SyncPlayer --master   movie.mov
.build/release/SyncPlayer --follower movie.mov
.build/release/SyncPlayer --show 展示.syncshow
```

映像を引数に付けると、前のショーの配置のまま映像だけ入れ替える（本数が同じとき）。映像を付けた起動では、ショーのファイルには書かない（試験用）。

テスト映像（60fps・20 秒・フレーム番号入り）は `tools/make-test-video.sh` で作る。drawtext の入った ffmpeg が要る（Homebrew の `ffmpeg` には入っていないことがある）。長さは `DUR=150 tools/make-test-video.sh` のように変えられる。

オプション: `--show ファイル`、`--name 名前`（状態とログに出す名前。標準は Mac の名前）、`--seat 名前`（その Seat で開く）、`--fullscreen`、`--screen 1`、`--audio` / `--mute`、`--to 192.168.1.23`（ブロードキャストが通らない LAN で、マスターから知らせを送る先を足す。何度でも）、`--broadcast 192.168.1.255`、`--log`（ずれ・予約し直しの回数・表示したコマ数・飛んだコマ数・描画の fps を 1 行ずつ出す）、`--log-interval 0.1`、`--autoplay 2`、`--quit-after 60`、`--select-clip 1`（試験用: Footage のタブで 1 本目を選んだ状態で開き、素材のプレビューを出す）、`--switch-after 30`（試験用: 30 秒後に役を切り替える）。`--bgra`（試験用: コマを以前の BGRA の形で受け取る。標準は YUV のまま GPU に渡して色をシェーダーで変える）。`--frames 420v`（試験用: コマの形を 1 つに決める。`420v`・`422v`・`x422`・`BGRA`）。

## キー

| キー | 働き |
|---|---|
| space | 再生／停止（マスター） |
| R | 頭へ（マスター） |
| ↑ ↓ | 頭へ／終わりの 3 秒前へ（マスター） |
| ← → | 1 コマ戻る／進む（止めているとき。shift で 1 秒、マスター） |
| ⌘/ | キー一覧の窓 |
| M | マスター ⇔ フォロワー |
| S | 操作の窓を出す／隠す（全画面の Screen の上にも出せる） |
| ⌘, | 設定（この Mac の見た目・言語・確かめの窓を出すか） |
| O / L | 次の Screen／次のレイヤーを選ぶ |
| ⌘O / ⌘S | ショーを開く／保存 |
| ⌘Z / ⇧⌘Z | 1 つ前に戻す／やり直す（文字の欄では、その欄の取り消し） |
| ⌘C / ⌘V | Layers で選んだレイヤーを複製（元の手前に重なる）。文字の欄では文字のコピー／貼り付け |
| ⌘A | Layers / Footage で行を押したあと、その一覧の行を全部選ぶ（Slice の形の編集中は点を全部選ぶ。文字の欄では文字を全選択） |
| ⌘D | Layers で選んだレイヤーを複製 |
| ⌘R | プレビューの定規とガイド線を出す／消す（定規からドラッグでガイド） |
| ⌘L / ⌥⌘L | 選んだレイヤーをロック／全部外す（Preview で選べず・動かせず・消えない） |
| ⌥ + ドラッグ（Preview） | レイヤーを ⌥ を押しながら動かすと、元の場所に複製を残して複製を動かす |
| ← → ↑ ↓（Preview を押したあと） | 選んだレイヤーを Screen の 1 画素動かす（⇧ で 10 画素）。ほかを押すと ← → は再生位置 |
| ⌘] / ⌘[ ・ ⇧⌘] / ⇧⌘[ | 選んだレイヤーを 1 つ手前へ／奥へ、最前面へ／最背面へ |
| ⌘C（Footage）→ ⌘V（Layers） | Footage の映像をコピーして Layers に貼ると新しいレイヤー。Finder でコピーした動画は Footage で ⌘V で読み込む |
| Esc / ⇧↑ ⇧↓ / Home End / Return | 一覧で: 選択を外す／範囲を広げる／先頭・末尾へ／レイヤーの名前を変える |
| N | この Mac の名前・ディスプレイの番号・Screen の名前を、Screen のまん中に大きく出す／消す（設営のとき、どのディスプレイがどれかを見分ける）。マスターで押すと全台に出る（そのあいだフォロワー側では消せない。展示中にマスターで押すと全台の映像に重なるので注意） |
| I / H | 情報の表示／キー一覧（全画面の Screen では、情報は標準で隠れている） |
| F / D | 全画面／次のディスプレイへ |
| A | この Mac で音を出す／消す（ショーに保存され、次の起動でも同じ。決めていなければ `--master` を付けて起動した台だけ音を出す。`--audio` / `--mute` はその起動だけ上書き） |
| G | 確認用の格子 |
| ' | プレビューだけの格子を出す／消す（Screen には出ない） |
| ; | 格子・ほかのレイヤー・Screen への吸着の入／切（ドラッグ中 ⌃ で逆） |
| E | 選んだレイヤーの変形（素材の中をドラッグで移動、角の外で回転、角の点で四隅。⇧ か ⌥ を押しながら角の点をドラッグで、縦横比を保って全体を拡大縮小。Tab で次の点、矢印で 1 px、shift で 10 px、esc で終える。編集中にほかのレイヤーを押すと、同じ編集のまま切り替わる） |
| W / B | 曲面メッシュ＋Bezier の編集（W と B は同じ。押した点のハンドルが出る。0 でハンドルを自動に戻す） |
| + − / [ ] | 選んだレイヤーの大きさ／回転（shift で大きく） |
| 0 | 戻す（編集中はその変形、ほかは位置・大きさ・回転） |
| ⌘O / ⌘S | 展示のファイルを開く／別名で保存 |
| ⇧⌘E | 素材をまとめる |
| ⇧⌘M | Seat Map（全部の Seat と機器） |
| Q（⌘Q） | 終了 |

キーは操作の窓と Screen の窓で効く（名前の欄に字を打っているあいだは効かない）。

展示のとき: Screen を全画面にすると、その Screen には映像だけが出る。マウスの矢印は全画面の Screen の上では消え（四隅・メッシュの編集中は出る）、状態の文字は I を押すまで出ない。全画面の Screen は操作の窓より手前に出るので、同じ画面にあっても操作の窓は映らない。操作の窓は S で手前に出し、もう一度 S で隠す。全画面の Screen はメニューバーと Dock より手前に出るので、どの画面でもそれらは映らない（ショーを開く・保存・画像を選ぶパネルを出しているあいだだけ、全画面の Screen を後ろに下げる）。ほかのアプリに切り替えたときや macOS の確認の窓が出たときは、メインの画面の全画面の Screen だけ後ろに下がり（その窓が隠れないように）、SyncPlayer に戻ると手前に戻る。ほかの画面の全画面の Screen は手前のまま。

再起動のあとも同じ状態に（展示、作者でない人が管理するとき）: 操作の窓の右のSetup のタブのタブで、Mac ごとに次の 2 つを決めておく。
- 「ログインしたら SyncPlayer を開く」: macOS のログイン項目に入れる（初めてのときは「システム設定 → 一般 → ログイン項目」で許可が要ることがある）。Mac に自動ログインを設定しておくと、電源を入れるだけで開く。
- 「この Mac を展示のマスターにする」: 全台のうち 1 台だけに入れる。入れるとすぐマスターになり、次から開くとマスターで始まって 3 秒後に自動で再生する。この設定は Mac ごとに覚え、ショーのファイルには入らない（ショーをほかの Mac に写してもマスターは増えない）。ほかの Mac は何もしなくてよい（開くとフォロワーになり、マスターに合わせる）。
- 「ログインしたら SyncPlayer を開く」は、SyncPlayer を「アプリケーション」フォルダに入れてから入れる。新しい版に入れ替えたら、新しい版を 1 度開けばログイン項目も替わる。

起動の順番（何台かをまとめて再起動したとき）:
- フォロワーが先に開いた: 止まったままマスターを待つ。マスターが開いて再生を始めると、数秒で時計を合わせて同じ位置から加わる。
- マスターが先に開いた: マスターは 3 秒後に再生を始める。あとから開いたフォロワーは、数秒で時計を合わせて、その時の位置へ飛んで途中から加わる。
- 展示中にマスターだけ再起動した: フォロワーは前の予定のまま再生を続ける。マスターが戻ると、全台がマスターの位置（頭から）にそろい直す。
- **「展示のマスター」は 1 台だけに入れる。** 2 台に入れると、あとから開いた方がマスターになり、全台が頭から再生し直す。
- 設営や点検で、ほかの Mac を M で一時的にマスターにしてもよい。展示のマスターの Mac は次に開いたときにまたマスターになる（そのあいだ、展示のマスターの Mac の状態欄には「ほかの Mac がマスターです」と注意が出る）。
再生中と全画面の Screen があるあいだは、画面が暗くなったり Mac が眠ったりしない（アプリが止める）。
ショー（全画面・画面の割り当て・変形・マスク・音）は、開くと前のまま戻る。映像は内蔵のディスクに置く（外付けのディスクは、ログインしたときにまだつながっていないことがあり、そのときは映像を選ぶ画面が出て止まる）。

展示の Mac で設営のときに一度しておくこと（macOS の設定）:
- 自動ログイン（システム設定 → ユーザとグループ。FileVault が入っていると使えない）
- 停電のあと自動で起動（システム設定 → エネルギー、デスクトップの Mac のみ）
- ソフトウェアアップデートの自動インストールを切る（展示中に勝手に再起動しないように）
- 通知を切る（集中モード）
- アプリが落ちたときに自動で開き直す仕組みはまだ無い。落ちたら SyncPlayer をダブルクリックで開き直せば、前の状態に戻る。

マスク: レイヤーに白黒の画像を重ねて、四角以外の形で隠せる（白は見える、黒は隠れる、灰色は半分。「白黒を入れ替える」で逆）。画像は映像の枠全体（切り取りの前）に重なり、レイヤーといっしょに動く・変形する。映像と同じ縦横比の画像を使う（PNG・JPEG など）。画像はショーと同じフォルダに置くと、別の Mac に写してもそのまま使える。画像を描き直して保存すると 2 秒ほどで反映される。透明な所は黒（隠れる）として扱う。写真の向きの情報（スマホで撮った JPEG の回転）は見ないので、向きを直して保存した画像を使う。画像が見つからない・読めないときはマスクなしで映り、操作の窓の状態欄とマスク欄に赤く出る。

音: 音を出すか（A キー・「この Mac で音を出す」）とどの映像の音かは、Seat ごとにショーに保存される。Seat を変えると、その Seat の音の設定になる。

ショーのファイルを手で書くとき: レイヤーの `corners` などの座標は、Screen の左下が 0、右上が 1（y は上向き）。

操作の窓には、上の段に「いまの状態」の札（例「再生中・マスター（…）に合わせている・ずれ 1.2 ms」「マスター待ち」。緑はそろって再生中、灰色は停止中、橙は確かめること。映像が開けない・マスクが読めない・コマが届かない・ずれが大きいときは、状態の言葉のすぐ後ろに ⚠︎ と短い言葉が出て橙になる。マスターと映像の名前がちがうときは、Mac ごとに別の映像を流す使い方もあるので、橙にはせず札の末尾に添えるだけ）・この Mac の役・この Mac で音を出す・ショーを開く／保存、再生の印（頭へ・戻る・再生／停止・進む。フォロワーでは薄くなる）・押して打てる時刻とループの長さ（After Effects のように 200 で 2 秒。左右ドラッグでも変わり、shift で細かく）・位置のスライダー・「全部いっしょにループ」が並ぶ。左は Screens（Screen とレイヤー）と Footage（素材）の 2 つのタブ（見出しを押すと閉じる。Seat は上の段の札から）。Screen（ダブルクリックで名前・ディスプレイ・全画面にする）、レイヤー（番号・目の印で表示・ダブルクリックで名前・右クリックで映像を替える・ドラッグで順番・足す・消す）、素材（ショーで使う映像の一覧。右クリックで差し替え・外す、レイヤーの行へドラッグで割り当て）。一覧は delete キーで消せ、行を押したあと ↑ ↓ で選びを動かせ、レイヤーと素材は ⌘・⇧ クリックで複数選べる。行の右クリックでその行のメニュー、一覧の下の線のドラッグで高さを変えられる。Seat・Screen・レイヤーを消すときと映像を外すときは、確かめの窓が出る（⌘Z で戻せる。映像を外すときは使っている所が並ぶ）。まん中にプレビューと「詳しい状態」（境の線を上下に動かして広げられる）。右は 3 つのタブ（Properties・Setup・Guide）で、Properties は上に選んだレイヤーの設定（映像・不透明度、たたんで開く「位置・大きさ・回転」「切り取り・ぼかし」「マスク」「四隅・曲面」）、下に選んでいる Screen の設定（「エッジブレンド」）。たたんだ見出しは文字を押しても開く（E・W で編集に入ると「四隅・曲面」が開く。数字は % と ° で出る。押して打つほか、左右ドラッグでも変わり、shift で細かく）、Setup はいまのこの Mac の一覧・ログインで開く・展示のマスター・名前と番号（N）・動作確認の文字（I）・困ったときの手順。右のタブの右端の Guide は、1 台で動かす → 画面を作る → 何台かでそろえる → 展示の形にする、の 4 段のチェックリスト（できたことにアプリが ✓ を付ける。ショーを保存するまではこのタブで開く）。「練習用のショーを開く」で、アプリに入っている Runway の映像 4 本と丸いマスクの見本を開く。⌘Z で 1 つ前に戻し、⇧⌘Z でやり直す。見出しにマウスを乗せると出る「?」か、見出しの右クリックで使い方のページを開く。Setup のタブの「点検する」で展示の前の設定をまとめて確かめ、マスターではつながっているフォロワーの名前・ずれ・版・注意が並ぶ。操作の窓の色（ライト・ダーク）と言語（English・日本語）は「いまのこの Mac」で選べる。

設定は Mac ごとに `~/Library/Application Support/SyncPlayer/` に保存される（`current.syncshow` が今のショー、この Mac の Seat（展示のファイルごと）は Mac の設定に、`backups/` が開いたショーの控え、`current.prev.syncshow` が映像を選び直して新しいショーにしたときの前のショー）。v0.2 の `last.json` と前の映像は、最初の起動で 1 枚目の Screen に引き継ぐ。

ポート: UDP 47800（知らせ）、47801（時計）。マスターは 1 台の Mac に 1 つだけ。

## 既知の制限

- ディスプレイの描画タイミングは揃わないので、最大 1 フレームの差は残る。
- 素材はフレーム間圧縮の少ないもの（ProRes、または全フレームがキーの H.264）を推奨。飛び先の読み込みが遅いと予約に間に合わない。HAP（HAP・HAP Alpha・HAP Q）は Mac で圧縮のまま GPU に渡して再生できる（音は出ない。HAP Q Alpha・HAP R は未対応）。
- ディスプレイは「何番目のディスプレイか」で覚える。つなぐ順が変わると、Screen が別のディスプレイに出ることがある。
- フォロワーの詳しい状態と札の末尾には、マスターと映像の名前が違うと知らせが出る。Mac ごとに別の映像を出す使い方では出続けるが、再生には関係しない（札は橙にならない）。
- 同じ Mac の上で、マスターが動いたまま別の窓をマスターにすることはできない（ポートが 1 つのため）。
- ブロードキャストが通らない LAN では、すべての Mac に同じ `--to` の一覧（全台の IP）を渡しておく。どの Mac がマスターになっても、ほかの全台に知らせが届くようにするため。
- 時計のずれの速さ（ドリフト）は推定していない。最長 60 秒前までの往復の短いサンプルを平均するので、時計の進みが違う Mac どうしでは少しずつ差が出て、4 ms を超えると予約し直しで戻す。
- 知らせに認証はない。閉じた LAN（公演や展示の専用ネットワーク）で使う前提で、同じネットワークの誰でも再生を操作できる。

## ライセンス

MIT

---

## English

**SyncPlayer** plays video in sync on about 10 Macs (for permanent exhibitions and live shows). Each Mac plays its own local copy of the files, and only UDP on the LAN is used to align time. Any Mac can be the master or a follower. A Windows follower player is also available.

Since v0.3, one Mac can output several videos layered together. See the [CHANGELOG](CHANGELOG.md) for differences between versions (the changelog is currently in Japanese, with English summaries for recent versions).

- **Footage (clips):** the video files used in a show. Add as many as you like.
- **Screen:** one window per display. From a single laptop up to as many external displays as are connected (an M1/M2 MacBook Air supports one external display). Each can be fullscreen or windowed.
- **Layers:** videos stacked inside a Screen. Each layer has position, size, rotation, crop and feather, mask, four-corner warp, curved mesh and opacity. Edge blending is set per Screen (it affects all layers in that Screen). "Arrange in a grid" tiles layers (for example 2x2).
- **Show:** everything above is saved in a single `.syncshow` file that opens by double-click.

Main additions in v0.4 (Mac and Windows; see the [CHANGELOG](CHANGELOG.md)):

- **Slice** (use part of a video as if it were a separate video; formerly called "Cut"): each layer owns one. Cut out with a rectangle or a drawn polygon / Bezier shape; add or remove it on the "Slice" row in Properties.
- **Seat** (one machine's role in an installation): adding, duplicating, renaming and deleting Seats is gathered in the Seat Map (Shift+Cmd+M). You can edit another Seat's Screens while staying the master (a green band and a "Back" button show while you do).
- **New Show / Clear This Show** (File menu), **choosing where data is stored**, and box selection by dragging from the empty area of Layers and Footage.

### Raspberry Pi box (SyncBox 0.2.0)

`box/` holds SyncBox, which adds a Raspberry Pi to the same show. It syncs with the same messages as the Mac and plays, full screen, the movie of one Screen of its Seat. It has been tried on a real Raspberry Pi 4 (not yet on a Pi 5). Installation is in [box/README.md](box/README.md#english); download `syncbox-<version>.tar.gz` from the newest release whose tag starts with `syncbox-v` in the [Releases list](https://github.com/akiranakayasu-eng/SyncPlayer/releases).

### How it works

1. **Clock alignment:** a follower sends round-trip queries to the master and, from the 5 fastest round trips within roughly the last minute, computes "master clock minus own clock" (the same idea as NTP).
2. **Scheduled start:** every 0.2 s the master announces "at time T on the master clock, play from P seconds". Each Mac converts that to its own clock and schedules playback with `AVPlayer.setRate(_:time:atHostTime:)`.
3. **Drift correction:** playback runs on the host clock (`AVPlayer.sourceClock`). Every 0.05 s the current and expected positions are compared; if the average error exceeds 4 ms (or a single sample exceeds 40 ms) playback is rescheduled. Changing the playback rate is avoided because AVPlayer stalls for about 10 ms.
4. **Looping:** two players alternate and the next loop is scheduled exactly at the seam, so playback does not stall.
   By default everything loops together: all videos on all Macs jump back to the start at the same moment, at the length of the longest video (or a length you set). Shorter videos hold on their last frame. Videos that differ by a single frame still restart together. When switched off, each video loops by its own length.
   The longest length is determined automatically from the lengths reported by followers. If the Mac with the longest video is unheard for 5 minutes, it shrinks to the remaining Macs' length. For exhibitions, it is safest to type a fixed number of seconds into "Length" in the control window.
5. **Switching roles:** pressing M makes this Mac the master and continues the current playback. The previous master hears the new master's announcements and automatically becomes a follower (the newer master wins).
6. **Display:** frames are handed to the GPU in YUV (8-bit; 4:2:2 for ProRes 422, 4:4:4 for ProRes 4444, otherwise 4:2:0, with fallback to a simpler format on Macs that cannot receive it) and drawn with Metal. The color matrix follows the video's tags (if untagged: BT.601 below 720 lines, otherwise BT.709; HDR brightness is not matched). Corner, mesh, position, size and rotation are applied on a fine triangle grid, while crop, feather, edge blend and the test grid are computed per pixel. Sync timing is not touched.

### Download and use (macOS)

1. Download `SyncPlayer-<version>-macOS.zip` from [Releases](https://github.com/akiranakayasu-eng/SyncPlayer/releases/latest) and double-click to unzip. Move the resulting `SyncPlayer <version>.app` to Applications and trash the previous version (macOS 13 or later; Apple silicon and Intel).
2. The first launch is blocked by macOS because the app is not notarized by Apple (older versions). On macOS 15 or later: double-click, press "Done", open System Settings -> Privacy & Security, press "Open Anyway" next to the SyncPlayer message and enter your password. See the Japanese section above for the exact steps on each macOS version.
3. Keep **all Macs on the same version** (a Mac on v0.2 does not understand the shared loop). Versions are compared including the build (e.g. "0.3 (77a15b9)"); mixing a Release build with a locally built one shows "version mismatch". Builds up to v0.3.2 do not send their version and show as "old version".
4. Put video files in the same folder as the show file: the show then opens on another Mac as is (if the footage is missing at its original location, the folder next to the show is searched).
5. Loop settings (loop together / length) come from the master's show; keep them identical on all Macs.

**Samples:** `SyncPlayer-<version>-samples.zip` (from v0.3.3) is a separate download containing 10 sample videos with sound (1280x720, 30 fps, 20 s; the picture change and sound happen at the same instant so you can judge sync between Macs by eye and ear), a round-mask sample, 10 short Runway videos with clear sound, and 7 ready-to-open shows. Use the folder as is, without renaming; copy the whole folder to every Mac when testing with several. The videos can be regenerated with `tools/make-samples.sh` (ffmpeg).

### Windows version

A Windows player (`cross/win-player`) follows a Mac master. It is distributed unsigned.

1. Download `SyncPlayer-<version>-Windows.zip` from the [Releases list](https://github.com/akiranakayasu-eng/SyncPlayer/releases) (the newest one whose tag starts with `win-v`), right-click -> Extract All. Keep `SyncPlayer.exe`, `ffmpeg.exe` and `ffprobe.exe` in the same folder.
2. Double-click `SyncPlayer.exe`. The first time, Windows shows "Windows protected your PC" (because the app is unsigned): choose **More info -> Run anyway**. If the zip will not open, tick "Unblock" in the zip's Properties and extract again.
3. Allow the firewall prompt for "Private networks". UDP 47800/47801 (time sync) and, for a master, TCP 47802 (show and footage distribution / device list) are used. Without this, followers cannot find the master.
4. Choose a `.syncshow`; later launches reopen the previous show.
5. Some antivirus products (e.g. Norton/Avast family) may block the bundled `ffmpeg.exe`, `ffprobe.exe` or `SyncPlayer.exe` as a threat or "needs investigation" (unsigned executables have no reputation yet; false positives are common). The zip is built by GitHub Actions from public source. If blocked: verify the zip's SHA256 against the `.sha256` file in Releases (`Get-FileHash .\SyncPlayer-0.2.0-Windows.zip` in PowerShell), restore the file from the antivirus history and add the extracted `SyncPlayer` folder to its exclusions. Code signing needs a certificate, which has not been purchased yet.

**Warning: there is no authentication or encryption.** Use only on a closed, dedicated LAN (not connected to the internet, with no unrelated devices). Do not use it on campus or public networks. See `cross/win-player/README.md` for details. The Windows player speaks the same protocol version as the Mac app (`docs/protocol.md`), so keep all machines on matching versions.

### Command line

To build it yourself, run `tools/make-app.sh` to create `build/SyncPlayer <version> <commit>.app` (`UNIVERSAL=1` also builds for Intel). Distribution zips are built by the GitHub Actions release workflow. On launch the app starts as a follower (press M to become master) and opens the previous show (the first time, a footage picker appears).

```
swift build -c release
.build/release/SyncPlayer --master   movie.mov
.build/release/SyncPlayer --follower movie.mov
.build/release/SyncPlayer --show exhibition.syncshow
```

Passing a video swaps only the footage while keeping the previous show's layout (when the number of videos matches); a launch with a video argument does not write to the show file (for testing). Test video (60 fps, 20 s, with frame numbers): `tools/make-test-video.sh` (needs ffmpeg with drawtext; `DUR=150 tools/make-test-video.sh` changes the length).

Options: `--show FILE`, `--name NAME`, `--seat NAME`, `--fullscreen`, `--screen 1`, `--audio` / `--mute`, `--to 192.168.1.23` (add a destination for the master's announcements on LANs where broadcast does not pass; repeatable), `--broadcast 192.168.1.255`, `--log` (one line per interval: offset, resync count, displayed/dropped frames, render fps), `--log-interval 0.1`, `--autoplay 2`, `--quit-after 60`, `--select-clip 1` (test), `--switch-after 30` (test: switch role after 30 s), `--bgra` (test: legacy BGRA frames), `--frames 420v` (test: force one frame format: `420v`, `422v`, `x422`, `BGRA`).

### Keys

| Key | Action |
|---|---|
| space | Play / stop (master) |
| R | Go to start (master) |
| Up / Down | Start / 3 s before the end (master) |
| Left / Right | Step one frame back / forward while paused (shift: 1 s; master) |
| Cmd+/ | Key list |
| M | Master <-> follower |
| S | Show / hide the control window (also over fullscreen Screens) |
| Cmd+, | Settings (appearance, language, whether to show the check window) |
| O / L | Select next Screen / next layer |
| Cmd+O / Cmd+S | Open / save show |
| Cmd+Z / Shift+Cmd+Z | Undo / redo |
| N | Show this Mac's name, display number and Screen name large in the middle of the Screen (to identify displays during setup). Pressed on the master it appears on all Macs and followers cannot clear it, so be careful during an exhibition. |
| I / H | Info overlay / key list (info is hidden by default on fullscreen Screens) |
| F / D | Fullscreen / move to next display |
| A | Sound on/off for this Mac (saved in the show; if undecided, only a Mac started with `--master` plays sound) |
| G | Test grid |
| ' | Preview-only grid on/off (never on a Screen) |
| ; | Snapping (grid, other layers, Screen) on/off; hold ⌃ while dragging for the opposite |
| E | Transform the selected layer (drag inside to move, outside a corner to rotate, a corner point for the four-corner warp; hold Shift or Option while dragging a corner point to scale the whole layer with its aspect kept. Tab: next point, arrows: 1 px, shift: 10 px, esc: finish) |
| W / B | Curved mesh + Bezier editing (W and B are the same; the picked point shows its handles; 0 resets the handles) |
| + - / [ ] | Scale / rotate the selected layer (shift: larger steps) |
| 0 | Reset (the warp while editing, otherwise position/size/rotation) |
| Shift+Cmd+E | Collect media |
| Shift+Cmd+M | Seat Map (all Seats and devices) |
| Q (Cmd+Q) | Quit |

**Exhibition use:** a fullscreen Screen shows only video; the mouse pointer is hidden over it (except while editing corners/mesh) and status text appears only after pressing I. Fullscreen Screens sit above the control window, the menu bar and the Dock; use S to bring the control window forward.

**Restoring state after restart (unattended exhibitions):** in the Setup tab, set per Mac: "Open SyncPlayer at login" (a macOS login item; with automatic login enabled the app opens as soon as the Mac is powered on) and "Make this Mac the exhibition master" (turn on for **exactly one** Mac; it then starts as master and auto-plays 3 s after launch. This setting is stored per Mac, not in the show file). All other Macs need nothing: they start as followers and follow the master. Install SyncPlayer in Applications before enabling login launch.

Startup order: if followers start first they wait paused and join within seconds once the master starts; if the master starts first it begins playing after 3 s and late followers jump in at the current position; if only the master restarts during an exhibition, followers keep playing on the old schedule and then all Macs realign to the master. Enabling "exhibition master" on two Macs makes the later one win and every Mac restarts from the beginning.

One-time macOS setup for exhibition Macs: automatic login (not available with FileVault), automatic start after power failure (desktop Macs), turn off automatic software-update installation, silence notifications (Focus mode). There is no auto-restart on crash yet: reopen SyncPlayer by double-click and the previous state returns. The screen does not dim or sleep while playing or while a fullscreen Screen exists. Put footage on the internal disk (external disks may not be mounted at login).

**Masks:** overlay a black-and-white image on a layer (white visible, black hidden, gray half; "invert" reverses). The image covers the whole video frame (before crop) and moves/deforms with the layer; use the same aspect ratio as the video (PNG, JPEG, ...). Put it in the show's folder to carry it between Macs. Redrawn images reload in about 2 s. Transparent areas count as black. EXIF orientation is ignored. A missing or unreadable mask shows no mask and a red warning.

**Audio:** whether to play sound (A key) and which video's sound is saved per Seat in the show.

**Writing show files by hand:** layer coordinates such as `corners` use 0 at the lower left and 1 at the upper right of the Screen (y points up).

**Control window:** the top row shows a status badge (green = playing in sync, gray = stopped, orange = needs attention, with a warning mark and short reason), this Mac's role, sound, open/save, transport buttons, a click-to-type time and loop length (After Effects style: "200" = 2 s; drag left/right to change, shift for fine steps), a position slider and "loop together". The left side has Screens (Screens and layers) and Footage tabs; the center holds the preview and detailed status; the right side has Properties / Setup / Guide tabs (Guide is a 4-step checklist: run on one Mac -> build screens -> sync several Macs -> exhibition setup). "Open practice show" opens 4 bundled Runway videos and a round-mask sample. Window color (Light/Dark) and language (English/Japanese) are set under "This Mac". Settings are stored per Mac in `~/Library/Application Support/SyncPlayer/`.

**Ports:** UDP 47800 (announcements) and 47801 (clock). Only one master per Mac.

### Known limitations

- Display refresh timing cannot be aligned, so up to one frame of difference remains.
- Footage with little inter-frame compression is recommended (ProRes, or H.264 with every frame a keyframe); slow seeks can miss the scheduled start. HAP (HAP, HAP Alpha, HAP Q) plays on the Mac with the picture kept compressed on the GPU (no sound; HAP Q Alpha and HAP R are not supported).
- Displays are remembered by index; if the connection order changes, a Screen may appear on a different display.
- When the master and the footage name differ, a note appears in the follower's detailed status; it does not affect playback.
- A second master window on the same Mac is not possible (one port).
- On LANs where broadcast does not pass, give every Mac the same `--to` list (all IPs) so announcements reach everyone whichever Mac becomes master.
- Clock drift rate is not estimated: round-trip-short samples from the last 60 s are averaged, so Macs with differing clock rates diverge slowly and are corrected by rescheduling once the error exceeds 4 ms.
- Announcements are unauthenticated. Use a closed LAN dedicated to the show; anyone on the same network can control playback.

### License

MIT
