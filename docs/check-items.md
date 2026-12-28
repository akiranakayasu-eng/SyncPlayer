# SyncPlayer チェック項目表 / Check Items

[日本語](#日本語) | [English](#english)

## 日本語

地図（[map.md](map.md)）の機能と流れに結びついた、毎回通すチェック。Akira さんが画面で確かめなくても Claude 側で問題を拾えるようにするための表。項目の ID は試験のコメントとコミットに書いてあるので、`grep -rn "S-4" Tests` で試験が見つかる。

### 回し方

| 何を | どう回すか | いつ |
|---|---|---|
| 自動試験（S・C・N・L・H） | `swift test`（Mac。`Tests/SyncPlayerTests`）。CI の `test-mac` ワークフロー（`mac-logic`）がメインへの push ごとに自動で回す（macOS は分単価が高いので PR では回さない。PR では Linux の `test` が回る。手元の `swift test` は PR 前に各自）| main への push のたび（自動） |
| ドキュメントのずれ（D） | `python3 tools/check-docs.py`。CI の `docs` ジョブ。ほかに `ios/check-shared.sh`（iOS と Mac の共通ファイルが同じ） | PR のたび（自動） |
| Windows の共通の通信（proto） | `cargo test --release`（`cross/proto`）。CI の `proto` ジョブ。Windows 本体の試験は Windows スレッドの担当（`cross/win-player/回帰項目.md`） | PR のたび（自動） |
| 画面を操作する確認（U） | Pro が空いているとき Claude が自分で操作する（手順は下）。起動の前に Akira さんへ「何を・何のため・何秒」を 1 行で知らせ、Slice スレッドと調整する | 版を出す前・大きな変更のあと |
| 実機でしか分からないこと（P） | Akira さん向けの短い確認リスト（何を・どこで・何が見えればよいか）にして渡す | 公開の前 |

見つけた不具合は、直せるものは PR にする。直さずに残すと決めたものは、試験の `XCTExpectFailure`（既知の穴）か `tools/check-docs.py` の `KNOWN` に理由つきで書く。そこに無い失敗は、CI が赤になる。

### S: ショーのファイル（自動）

| ID | 守ること | 試験 |
|---|---|---|
| S-1 | 保存して読み直すと同じ。同じものを 2 度書いても同じバイト列 | `testRichShowRoundTrips`、`testEncodingIsStable` |
| S-2 | 古いショー（Seat なし・版なし）が 1 つの Seat A として開く。古い既定の名前は Screen に、自分で付けた名前はそのまま | `testOldShowWithoutSeats`、`testTypedNameStays` |
| S-3 | `clips` の無いファイルはショーとして読まない | `testClipsAreRequired` |
| S-4 | 同じ id が重なっても落ちない。Seat・Screen・レイヤーは新しい id にして直す（F-2 は直した） | `testDuplicateSeatIDsAreFixed`、`testDuplicateLayerIDsAreFixed`、`testDuplicateClipIDsDoNotCrash` |
| S-4b | 別のレイヤーに同じ Slice id があれば、後の Slice に未使用 id を振り、形を保つ / Repair later duplicate Slice IDs on load, preserving their geometry and edit targets | `testDuplicateInlineSliceIDsAreFixedOnRead` |
| S-5 | フォルダ: 無いフォルダを指す映像・レイヤーはフォルダ無しに。同じフォルダのレイヤーは並びが隣どうし | `testDanglingFoldersAreCleared`、`testRegroupKeepsFolderLayersTogether` |
| S-4c | 同じパスと id の Footage が重複しても、先頭の素材と各参照を保持する / Keep the first Footage record and its references when its path and ID repeat | `testOpeningDuplicateFootageRecordKeepsClipAndReferences` |
| S-6 | ループ: 短すぎる固定長は最小に、消えた映像への追従は外す、負の値は 0 | `testLoopSettingsAreCleaned` |
| S-7 | 新しい Seat の名前・映像の id は使われていない物 | `testNewSeatNameAndIDs` |
| S-8 | 新しいショー（1 つなら全面、複数なら格子）。格子は重ならず 0〜1 に収まる（1〜20 枚） | `testMakeShow`、`testGridCornersTile` |
| S-9 | 映像の名前の札は並び順に依らず同じで、400 バイト未満 | `testFileLabel` |
| S-10 | Seat の音量は 0〜1 に収める | `testSeatVolumeClamp` |
| S-11 | エッジブレンド: 足りない値は既定、ガンマは 0.5〜4、古い版のレイヤーごとの値は Screen に移る | `testEdgeBlendReading` |
| S-12 | 手で壊した四隅・メッシュの値は使える範囲に直す | `testLookIsSanitised` |
| S-13 | 古い変形（版 2 以下）の数え方 | `testOldTransformsCount` |
| S-14 | ファイルに「この Mac の Seat」は入らない（2 台が別の Seat でも Seat の中身は同じバイト） | `testSeatChoiceIsNotInTheFile` |
| S-15 | 読み書き: 映像が元の場所に無ければショーの隣・movies/ から探す、相対パス、壊れたファイルは nil | `testReadWriteOnDisk`、`testRelativePathsResolve` |
| S-16 | 素材をまとめる: Seat だけに絞ると使う映像だけ、一覧に Seat 名と「見つからない」 | `testCollectScopeAndItems` |
| S-17 | 保存場所: 選んだフォルダは在る間だけ使う。無ければ標準の場所（作り直さない） | `testResolveBase` |
| S-18 | 保存場所を変えると中身を写す。元は消さず、行き先のファイルは上書きしない（今のショーは脇に残す） | `testCopyData` |
| S-19 | いまの保存場所の中・外側のフォルダは断る | `testNested` |

### C: Slice・メッシュ・変形（自動）

| ID | 守ること | 試験 |
|---|---|---|
| C-1 | Slice の矩形はコマの中・1 % 以上 | `testClamp` |
| C-2 | 点が 3 つ未満の形は「形なし」 | `testShortOutlineIsDropped` |
| C-3 | 形の線の途中に点を足しても形が変わらない | `testInsertPointKeepsTheCurve`、`testInsertPointClampsT` |
| C-4 | 「形に合わせる」で矩形が縮んでも、形の映像上の位置は変わらない。反転の形は縮めない | `testFitRectToShapeKeepsPlace` |
| C-5 | 形が変わると shapeKey が変わる（マスク絵の作り直し） | `testShapeKey` |
| C-6 | Slice はレイヤーに属し、ファイルのレイヤーの `cut` に保存する | `testLayerOwnsItsCutInTheFile` |
| C-7 | 古いショーでは、参照していた Slice を各レイヤーに移す。素材項目は増えず、同じ Slice を参照していたレイヤーも個別に編集できる | `testMigrateCutsToLayers` |
| C-8 | レイヤーの複製には新しい id の Slice を割り当て、元のレイヤーと個別に編集できる | `testCutIDsAreUnique` |
| C-9 | レイヤーの映像を差し替えても、Slice と他のレイヤープロパティを保持する。Slice がなかったレイヤーはそのまま | `testReplaceLayerClip`、`testReplaceLayerClipKeepsEveryProperty`、`testSetLayerClipKeepsPropertiesInTheApp` |
| C-10 | 形に沿ったメッシュ: 点の数・0〜1・丸い形は警告 0 | `testMeshFitNodes` |
| C-11 | 深いへこみの形では警告の数が 0 より大きい | `testMeshFitWarnsOnDeepU` |
| C-11b | メッシュを Slice に合わせて解除すると、合わせる前の点とハンドルに戻る。点の数を変えると記録が消える | `testMeshFitRelease` |
| C-12 | 形の輪郭は点の順に依らず反時計回り | `testOutlineWinding` |
| C-13 | 最初の四隅は縦横比を保って Screen に収まる | `testFitCorners` |
| C-14 | 四隅の変換と逆変換が合う | `testHomographyRoundTrip` |
| C-15 | Slice の素材座標・閉じたパスの和集合・反転が Mac 描画と一致する / Shared Slice source coordinates, closed-path union and inversion match Mac rendering | `SliceGeometryTests` |

### N: 同期・通信（自動）

| ID | 守ること | 試験 |
|---|---|---|
| N-1 | 知らせの往復。新しい版の知らない項目は無視。null を書かない（他の OS が同じバイトを読む） | `testMessageRoundTripAndForwardCompat`、`testNoNulls` |
| N-2 | ループの長さの無い古い知らせが読める | `testScheduleWithoutCycle` |
| N-3 | 時計: 時刻のずれを 0.5 ms 以内で出す。往復が長い・負のサンプルは捨てる。120 個まで | `testClockSyncEstimatesOffset` |
| N-4 | 時間軸: 止まっていれば起点、再生中は起点＋経過、起点より前に戻らない | `testTimeline` |
| N-5 | 共通のループ長が最長の映像より優先 | `testTransportDuration` |
| N-6 | 版の比べ方は Mac だけ（Windows・iOS・Linux は除く） | `testComparesVersion` |
| N-7 | 列見出し: 昇順 → 降順 → 元の順 | `testNextSort` |
| N-8 | ポートは 47800・47801 のまま | `testPorts` |
| N-9 | マスターは MasterClock（Mac の Transport か iOS の再生）だけで動く: 再生・止める・頭出し・ping への返事・新しいマスターに譲る | `testStartsFromThePlayerAndControlsTheSchedule`・`testAnswersAPingWithItsClock`・`testStepsDownForANewerMaster` |
| N-10 | iPhone・iPad（ブロードキャストを聞けない）にはマスターがビーコンを直接（ユニキャストで）送る。Mac・Windows には送らない | `testSendsTheBeaconStraightToIOSDevices` |
| N-11 | Pi のフォロワーは 2 秒ごとに素材名・長さを含まない `h` を送り、受信した `h` を無視する / A Pi follower sends `h` every 2 s without movie name or duration and ignores incoming `h` | `box/test_syncbox.py: PresenceTests` |
| N-12 | 箱（SyncBox）: 継ぎ目の補正は mpv 自身の周と早出しの周を別々に学習し（交互にならない）、短いループは数周の平均、落ち着かなければ切る（`box/test_syncbox.py`） | `test_the_two_kinds_of_loop_are_learned_apart`、`test_a_short_loop_is_corrected_on_the_mean_of_several_loops`、`test_a_correction_that_does_not_settle_is_switched_off` |
| N-13 | 箱（SyncBox）: 映像 1 本は繰り返しリストで切れ目なく回り、位置は新しいコマの通知から数える。共通のループが長いときは最後のコマで待つ / A box plays one movie as a repeated list without a stop, takes the position from new-picture reports and still holds the last frame in a longer loop（`box/test_syncbox.py`） | `box/test_syncbox.py: GaplessTests` |
| N-14 | 箱（SyncBox）: 状態ページに Bonjour（`_syncplayer-here._udp`）の iPhone・iPad を出す。avahi-browse の出力を解く（IPv4 と IPv6 は 1 台、消えたサービスは外す）、無い・失敗したときは空の一覧と「Bonjour 未対応」 / The box's status page lists iPhones and iPads over Bonjour; the avahi-browse parser merges IPv4/IPv6 and drops vanished services, a missing or failing avahi-browse gives an empty list and "Bonjour not available" | `box/test_syncbox.py: BonjourTests` |
| N-15 | 同期が切の Mac はポート 47800・47801・47802 も Bonjour も開かず、何も送らず・聞かず、この Mac だけで再生・頭出しができる。標準は切 / A Mac with sync off opens no port or Bonjour, sends and hears nothing, and still plays and jumps on its own clock; off by default | `MasterTests: testSyncOffOpensNoPortAndStillPlays` |
| N-16 | 箱（SyncBox）: `sync` を false（No-Sync）にすると、ソケットを作らず、状態ページは `role: standalone`・`sync: false` を出し、映像を単独で再生する。標準は true、引数が設定に勝つ / A box with `sync` false (No-Sync) creates no socket, reports `role: standalone`, `sync: false`, and plays alone; default true, the argument beats the config file | `box/test_syncbox.py: SyncSettingTests` |
| N-17 | iOS: 標準は No-Sync（ソケットも Bonjour も作らず、単独で再生）。Sync 設定の画面で確認つきで変え、開き直すと効く / iOS starts in No-Sync (no socket or Bonjour, plays alone); Sync Settings changes it with a confirmation, effective after reopening | 実機: iPad・iPhone で確認（CI は ios-build のコンパイルのみ） |

### L: レイヤーの順番とフォルダ（自動）

| ID | 守ること | 試験 |
|---|---|---|
| L-1 | ↑↓ で 1 つずつ動く。端・範囲外では何も起きない | `testStepWithoutFolders` |
| L-2 | フォルダの端のレイヤーは、矢印では外に出ない（#98） | `testStepStopsAtFolderEdge` |
| L-3 | 隣がほかのフォルダの塊なら、塊ごと飛び越える（#98） | `testStepJumpsOverAFolderBlock` |
| L-4 | 行へのドロップ: 上・下、フォルダの中に落とすとそのフォルダに入り、外に落とすと出る | `testDropLayer` |
| L-5 | フォルダのドロップは塊ごと動き、ほかのフォルダの中には入らない | `testDropFolder` |
| L-6 | 無いフォルダには入らない | `testSetFolderNeedsTheFolder` |
| L-7 | どんな順に操作しても、レイヤーは増減せず、フォルダの塊は離れない（乱数 200 通り × 12 操作） | `testRandomMovesKeepTheStack` |
| L-8 | Screens で Screen を切り替えると Layer は選ばれない（解除して戻っても選ばれない） | `testChooseScreenLeavesNoLayerSelected` |
| L-9 | Screen の窓を目のアイコンで隠せる。隠れた Screen も Layer も残り、保存して開き直しても隠れたまま。古いショーは出た状態で開く | `testScreenHiddenFlagIsSavedAndOldFilesAreShown` |
| L-10 | Screens を ⌘ / ⇧ クリックで複数選べる。右クリックで、選んだ Screen をまとめて 窓の表示・非表示、全画面、複製、別の Seat へ移す／複製、Display へ移動、削除 できる | `testPickedScreensAreActedOnTogether` |
| L-11 | Screens の下の空きから箱をドラッグ、または ⌘A で、複数の Screen を選べる | `testScreensSelectAllAndBoxPick` |
| L-12 | Screens の見出しが Audio と同じ帯（左に大きな目、太い題、右に全画面ボタン）で、目と全画面ボタンが全 Screen に効く | 実機（目視） |

### A: 音声（自動）

| ID | 守ること | 試験 |
|---|---|---|
| A-1 | 音は映像ごとの行。行ごとに音量・出力先・ミュートを持ち、行を足す・消すができる。同じ映像は 2 行に入らない。最初の行は古い版のために従来の 1 組の項目にも書く。空の一覧は「音なし」で、1 本目に戻らない。Layer に無い映像の行は鳴らさない | `testSeveralSounds` |
| A-2 | 音の一覧は保存して読み直すと同じ。壊れた一覧（重複・空の ID・範囲外の音量）は直す。一覧の無い Seat は「未設定」として読む | `testSoundsAreSaved` |

### V: 映像の形式 HAP（自動）

| ID | 守ること | 試験 |
|---|---|---|
| V-1 | HAP（Hap1・Hap5・HapY）の mov を読み、種類・大きさ・コマ数・長さ・時刻からコマ番号を出せる。終わりを過ぎたら最後のコマ | `testHapContainerIsRead` |
| V-2 | どのコマも画面 1 枚分に展開できる。4 つに分けて詰めた mov は、1 つで詰めた mov と同じ中身になる | `testHapFramesUnpackAndChunksAgree` |
| V-3 | HAP でないファイルは HAP として扱わない。切れたコマ・壊れたコマは読まずに断る | `testNotHapAndDamagedFrames` |
| V-4 | Snappy: 文字の並びと、自分に重なるコピーを展開できる。入りきらない・途中で切れたデータは断る | `testSnappy` |
| V-5 | Windows 版が使う ffmpeg の命令（`-ss` つき・RGBA）で、HAP・HAP Alpha・HAP Q が先頭・途中・最後のコマまで取れる | `tools/test_hap_ffmpeg.py`（ffmpeg が無いと飛ぶ） |

### H: 配る・まとめる（自動）

| ID | 守ること | 試験 |
|---|---|---|
| H-1 | マスターが配るショーは、ファイル名だけで（ホームフォルダ名が出ない）、ほかは同じ | `testPayloadHasNoFolders` |
| H-2 | 改訂番号はショーが変わると変わり、同じなら同じ | `testRevision` |
| H-3 | 映像の無いショーと 1 MB を超えるショーは配らない | `testPayloadLimits` |
| H-4 | 素材をまとめる: 映像とマスクを写し、相対パスにし、同名は -2、見つからないものを報告、既にあるフォルダには書かない | `testCollectRun` |
| H-5 | 同じ映像を 2 回使っても写すのは 1 回 | `testCollectCopiesOnce` |

### M: 同期の測定用素材（自動）

| ID | 守ること | 試験 |
|---|---|---|
| M-1 | 白い 1 コマと「ポン」が同じ時刻に、間隔どおりに出る（30・25・60 fps） | `tools/test_make_sync_test.py`（ffmpeg が無いと飛ぶ） |

### D: ドキュメントと仕様のずれ（自動、`tools/check-docs.py`）

| ID | 守ること |
|---|---|
| D-1 | ガイドの「対象の版」が CHANGELOG の最新リリース |
| D-2 | コードが受けるキーが、ガイドのキー表にある |
| D-3 | キー表に同じ行が 2 つない |
| D-4 | コマンドの引数（試験用を除く）がガイドにある |
| D-5 | 外から操作の命令（/play など）がガイドにある |
| D-6 | ポート番号が Protocol.swift・protocol.md・README・ガイドで同じ |
| D-7 | README が和英併記（公開リポの決まり） |
| D-8 | README・ガイドのリンク先がリポジトリにある |
| D-9 | どこからも始まらない編集モードが無い（今は `.mesh` が既知） |
| D-10 | 主な機能の名前（Slice・Seat Map・Mesh・Edge Blend・素材をまとめる）がガイドにある（今は Slice が既知） |
| D-11 | C-6〜C-9 が参照する Slice の回帰試験が `CutTests.swift` にある |

### G: 動かせる UI の配置（自動、設計は docs/design/ui-check-plan.md）

| # | 確かめること | テスト |
|---|---|---|
| G-1 | 共通データ `docs/design/layout-vectors.json` の全件を Swift と Rust が同じ答えで返す | `LayoutTreeTests`、`layout_vectors.rs` |
| G-2 | 乱数の操作 600 通り × 60 手（拒否も含む）で、規則（Preview 1 つ・空の Area なし・比率 0.05〜0.95・深さ 32 以内）、保存して読み直すと同じ、タブが増減しない（分割は +1、閉じるは減る）が毎手守られる。`LAYOUT_FUZZ=30000` で長く回せる | `testRandomOperationsKeepEveryRule`（Swift・Rust） |
| G-3 | 同じ乱数の操作を Swift と Rust が流し、終わりの状態の指紋が `docs/design/layout-fuzz-digest.txt` と一致する（言語どうしのずれを、人が書いていない場合で見つける）。生成器を変えたら指紋を更新する | 同上 |
| G-7 | 6 つのワークスペース × 窓 3 サイズ × Light/Dark を画面の外で描き、画像が空でない。各 Area の画像（ばらつき）を CI のログに出し、画像は成果物 `scenes-out/` に残す | `LayoutSceneTests` |
| G-8 | 本物のアプリで、命令ポートからワークスペース 6 つを切り替え、タブを別の欄へ動かし、欄を分け、2 つめの Preview は 409 で断られ、最大化と解除ができ、再起動しても組み替えた配置が残る | `tools/ui-smoke.sh`（U-* と同じ回し方） |
| G-4 | 配置の場所の計算: 標準の配置を幅 320〜3840・高さ 240〜2160 で、乱数の木 2000 通りでも、Area と境目が重ならず、すき間なく窓全体を埋める。小さすぎる Area（120 未満）は一覧に出る。共通データ `docs/design/layout-geometry-vectors.json` を Swift と Rust が同じ数で返す | `LayoutGeometryTests`、`layout_geometry.rs` |
| G-5 | 画面への描き方: 窓の大きさと、左・右・下を隠す全組み合わせで、Area と境目が重ならず窓を埋め、各 Area が最小の大きさを守る。1 つの欄を隠しても他の欄の幅は変わらない。境目を動かすと、接する 2 つの Area だけが変わる。たたんだ Area は細い帯になる。前の版の欄の幅・タブの順・開いていたタブを引き継ぐ。乱数の操作で作った配置でも描ける | `LayoutDrawTests` |
| G-6 | ポインタでの組み替え: 角を中へ = ドラッグした向きに分割（小さすぎる分割はしない）、隣（同じ分割のもう半分）へ = 結合（Preview の欄は消えない。分割して結合すると元に戻る）、⌘ + ドラッグ = 入れ替え、タブを端に落とす = 分割、欄のメニュー、最大化。乱数の操作でも木は壊れない | `LayoutEditTests` |
| G-7 | ワークスペース: 最初の 6 つは木が正しく最小の窓にも収まる。切り替えても、それぞれの配置と隠した欄を覚え、次の起動で同じものを出す。ロック中は何も動かず、タブの切り替えだけできる。追加・名前・削除・既定に戻す・書き出しと読み込み。乱数の操作でも一覧は壊れず、保存して読み直すと同じ。前の版の配置は「編集」に引き継ぐ | `WorkspaceTests` |

### U: 画面を操作する確認（Claude が Pro で行う）

U-1・U-2・U-4・U-6・U-7・U-8 の一部は `tools/ui-smoke.sh`（本物のアプリを起動して命令ポートから動かす）が自動で確かめる。CI の `test-mac` の `ui-smoke` ジョブ（main への push 時）でも回る（今は参考情報）。そのほかは次のとおり、Pro で。起動は `tools/` のスクリプトか `--show 試験のショー --name … --hide-control` と外からの操作（`--control local`、`/status` `/layer` `/overlay` `/open`）で行い、実機の箱（10.7.157.223）には何も送らない。試験用のポートを指定する。窓の見た目は `screencapture` で撮って見る。起動の前に Akira さんへ 1 行（何を・何のため・何秒）知らせ、Pro の試験版を持つ Slice スレッドと調整する。ビルドは CI の成果物か自分でビルドしたもの。

| ID | 流れ | 見るもの（操作 → 期待する結果） |
|---|---|---|
| U-1 | ショーを開く | アプリが起動して /status に答える、Screen とレイヤーの数が合う（`tools/ui-smoke.sh` が自動で確かめる。CI の `ui-smoke`） |
| U-2 | 素材を入れる | Footage で映像を足す・フォルダに入れる・外す → 一覧と Layers の表示が合う、外す前に使っている所が出る |
| U-3 | Slice | Layers でレイヤーを選び Properties の Slice 欄で矩形・形を作る → そのレイヤーの形が Preview に出る。点の追加・削除・形ごと動かす |
| U-4 | 画面の調整 | E・W で点を動かす、0 で戻す → プレビューと Screen の窓が同じ形。ラベル・格子・Esc で終える |
| U-5 | Seat | Seat Map で Seat を足す・名前・消す。別の機器を動かす（機器が無いときは確認できる範囲のみ） |
| U-6 | 同期 | マスターで再生・停止・←→・↑↓ → 時刻とフォロワーの表示（もう 1 台があるとき） |
| U-7 | 保存と開き直し | 触る → ⌘S の別名保存 → 閉じて開く → 同じ。控え（backups）が変える前と同じ |
| U-8 | 展示 | 全画面・S で窓を隠す・点検の画面 |
| U-10 | 言葉と小さな表示（12/5 のマニュアル見直し） | Setup の切り替えが「起動したらマスターで始める」／映像を替える 3 つの名前が「このレイヤーだけ」「使っている全レイヤー」／保存ボタンの説明が「別名で保存…」／フォロワーの薄い再生ボタンに乗せると「マスターの Mac で操作します」／マスターでフォロワーがいるとき N を入れると確かめの窓（切るときは出ない・「次から確かめない」で止まる）／版ちがいの札に「マスターと同じ版を入れる」とリリースの場所 |
| U-11 | 落ちたら開き直す | Setup の「落ちたら 20 秒ほどで開き直す」を入れる → `kill -9` で止める → 20〜30 秒で同じショーが開く／⌘Q・Q・`kill`（SIGTERM）では開き直さない／切ると LaunchAgent が消える（実機。自動試験は RelaunchTests のスクリプトと印のみ） |
| U-15 | Preview の変形枠（Illustrator 風） | 選んだレイヤーに細い枠（選択の色）と、四隅と辺の中点の白い四角。四隅をドラッグ→反対の隅が動かず縦横比のまま拡縮、⌘ を押しながら→その隅だけ動く（カーソルが十字に変わる）、⌥→中心から拡縮。辺の点→その辺だけ伸び縮み、⇧→縦横比そのまま、⌘→辺の両端が動く（実機） |
| U-16 | Preview の格子と吸着 | ' で格子（Screen には出ない）、間隔の数字を押して打つ。; で吸着の入／切。レイヤー移動・四隅・メッシュの点・四隅の拡縮が格子と、ほかのレイヤーと Screen の端・中心に吸着し、ほかのレイヤー・Screen には桃色の線が出る。ドラッグ中 ⌃ で逆（実機） |
| U-17 | Preview で複数選択と均等配置 | Preview の何もない所からドラッグ→四角に触れたレイヤーが点線の枠で選ばれる（⇧・⌘ で足す）。⇧・⌘ クリックで 1 枚ずつ足し引き。選んだレイヤーの上で右クリック→「Screen に対して均等配置（縦横比を保つ）」→水平・垂直・格子。レイヤーが枠の中に縦横比そのままで並び、⌘Z で 1 回で戻る（実機） |
| U-18 | Layer の音の入切 | Layers の目の隣のスピーカー。押すとそのレイヤーの音が入り、Audio の欄にその映像の行ができる。Audio の欄で消音するとレイヤーのスピーカーも消える。入れたとき Seat の音のスイッチも入る（実機） |
| U-19 | Footage のアイコン表示 | Footage タブの一覧の上のアイコン（リスト／アイコン）。アイコンにするとサムネイルの格子になり、スライダーで大きさが変わる。クリック・⌘ / ⇧ クリック・空きからのドラッグで選べ、サムネイルを Layers の行や Preview へドラッグできる。再生中に開いても止まらない（絵は止めたあとに読む） | 小さい（56）〜大きい（200）で列が変わる。選んだ枠は選択の色。リストへ戻すと元の形 |
| U-20 | Layers の行のサムネイル | Layers の行の名前の左に小さい絵。リストの下の写真のアイコンで出し入れでき、隠すと行が詰まる。再生中でも止まらない | 行の絵が映像の最初のコマ。名前の列の見出し（Name）が行の名前の上にそろう |
| U-21 | 複数レイヤーのまとめ変形 | レイヤーを 2 つ以上選ぶと Preview に 1 つの枠と四隅の白い角。中をドラッグで全部移動、角で拡大縮小、角の外で回転（⇧ で 15°）。1 回のドラッグが元に戻す 1 回分 | 全レイヤーが枠と一緒に動き、メッシュも追従する |
| U-26 | 切り取りの枠 | Properties の Crop を開く（または C キー）。Preview に白い四角 8 つの枠が出て、変形枠は薄くなる。辺・角をドラッグすると Left / Right / Top / Bottom の数字が変わる。⇧ + 角で縦横比を保つ、⌥ で中心から。Crop を閉じると変形枠に戻る（実機） | ドラッグした辺だけが動く。数字を打つとその分枠が動く |
| U-27 | 定規・格子の単位 | 格子の間隔のメニューの下の % / px / mm を切り替える。定規の数字、ガイドをダブルクリックして出る数値入力、格子の間隔が同じ単位になる。mm は実機のディスプレイで定規の目盛りが物差しと合うか（実機） | 1920 px 幅の Screen で 10 % = 192 px。mm は実寸（物差し）と合う |
| U-25 | 定規とガイド線 | ⌘R で Preview の上と左に定規。左の定規から縦、上の定規から横のガイドをドラッグで出す。ガイドをドラッグで動かす、定規へ戻すと消える、ダブルクリックで % を入力。レイヤーをドラッグするとガイドに吸着（; で切り替え、⌃ で逆）。Screen を選び替えると、その Screen のガイドが出る（実機） | ガイドは選択の色の細い線。Screen の窓には出ない。アプリを閉じて開き直してもガイドが残る |
| U-23 | レイヤーのロック | Layers の鍵（または ⌘L）でロック。ロック中のレイヤーは Preview の上を押しても選べず、ドラッグで動かず、delete で消えない。一覧では選べて Properties が見える。⌥⌘L で全部外す（実機） | ロック中のレイヤーの上を押すと、下のレイヤーが選ばれる（なければ選択が外れる） |
| U-22 | Fit・Fill・Centre と反転 | Layer の Transform のアイコン。Fit は Screen に収まる最大、Fill は Screen を埋める、Centre は中心を Screen の中心へ。反転は四隅を入れ替え、もう一度で戻る。⌘Z で戻る（実機） | 4:3 と縦長の映像で Fit は余白つき、Fill は隙間なし。反転した絵が鏡写しになる |
| U-24 | 構図のガイド | Preview の上の段の ◻︎ のようなアイコン（viewfinder）を押して、中央の十字・三分割・セーフエリアを個別に入切。三分割が出ているあいだ、レイヤーをドラッグすると 1/3・2/3 に吸着（実機） | 線は選択の色。Screen の窓には出ない。セーフエリアは外が 93 %、内が 90 % |
| U-14 | リストの普通の操作 | Layers / Footage で、行を押したあと ⌘A 全選択・Esc 選択解除・⇧↑↓ 範囲を広げる・Home/End 先頭と末尾・Return で名前を変える（Layers）・⌘D 複製（Layers）・⌘C→⌘V（Layers 内は複製、Footage で ⌘C → Layers で ⌘V は新しいレイヤー）・Finder でコピーした動画を Footage で ⌘V で読み込む・delete で消す・⌘Z（実機） |
| U-12 | ボタンの図の中心 | 再生・頭へ・±5 秒・ほかのアイコンボタンの図が、ボタンの中心（左右・上下）から 0.5pt 以内にある。画面外描画で図のインクを測る（tools/check-icon-centre.sh、IconCentreTests。自動、画像は Actions の swift-test-log） |
| U-13 | プレビューで Delete | プレビューで選んだレイヤーを Delete（Backspace・fn+Delete）で消せる。既定で「消しますか？」の確かめの窓が出る（「次から確かめない」と設定の Ask before で切れる）。⌘Z で戻る。Slice などの編集中（E・W）は消えない（実機） |
| U-9 | 画面の幅 | 窓の幅を 800〜1600 px で細かく変えて（100 px 刻み）撮り、はみ出し・重なり・押せない所を探す。Seat Map・列の幅・タブも |

### P: 実機でしか分からないこと（Akira さん向けの短い確認リスト）

| ID | 何を | どこで | 何が見えれば良いか |
|---|---|---|---|
| P-1 | 複数台で同時に同じ絵 | 展示の機器 | 絵が変わる瞬間が 1 コマ以内でそろう |
| P-2 | ループの継ぎ目 | 展示の機器 | 継ぎ目で止まらない・飛ばない |
| P-3 | 音と映像 | 音の出る機器 | 白い光とビープが同時 |
| P-4 | ネットワーク | 展示の LAN | フォロワーがマスターを見つける。Wi-Fi 断で戻る |
| P-5 | 見た目の判断 | Pro・Windows | 色・文字の大きさ・押しやすさ（目でしか決められない） |
| P-6 | Mac と Windows で同じ結果 | 同じショーを両方で | 共通の試験用ショー（`cross/win-player/test/*.syncshow`）で Slice・四隅・メッシュの形が同じ |

### Windows への提案（実装は Windows のスレッドの判断）

Windows 版（`cross/win-player`）には回帰項目と `cargo test` がすでにある（`回帰項目.md`）。Mac の試験と同じ約束を Windows でも確かめるなら、次を足す候補。

| 元の項目 | Windows で足す試験の案 |
|---|---|
| S-4（同じ id の Seat・Screen・レイヤー） | 同じ id を含むショーを読んだあと id が重ならない（Mac は 12/4 に直した） |
| S-5・L-1〜L-7（フォルダと順番） | 乱数の操作（手前へ・奥へ・ドロップ・フォルダの出し入れ）を 200 通り流して、レイヤーが増減せずフォルダの塊が離れない |
| C-6・C-7（レイヤーごとの Slice と旧形式の移行） | 古いショーを開くと、参照していた Slice が各レイヤーに移り、形が Mac と一致する |
| P-6（Mac と同じ結果） | `cross/win-player/test/*.syncshow` を Mac の `Show` でも読み、Slice・四隅・メッシュの数値が同じ |
| N-1・N-3 | `cross/proto` の知らせと時計の試験は既にある。null を書かない・古い知らせが読めることを足す |

### 初回チェックの結果

2026-12-04 の最初の実行（main 77b8e56 から）。

- 自動試験 約 60 件・docs 検査・実アプリの起動確認がすべて通る状態にした。CI には Mac 側の試験が 1 つも無く、build だけだった
- 見つかって直した: 同じ id のレイヤー・Screen が 1 ファイルにあっても直されなかった（F-2）／ガイドの版とキー表のずれ（F-3〜F-5）／CI が赤を見逃す書き方（`swift test | tee` の終了コード）を最初から避けた
- 見つかって残した: ガイドと README に Slice の節が無い（F-1。D-10 が見張る）
- 整理した: 使われていない `EditMode.mesh`、AppModel から点検とキーを別ファイルへ（3415 → 2890 行）、レイヤーの並び替えを純粋な関数へ（L-1〜L-7）
- 続きの候補: Footage と Layers のフォルダ操作の共通化（R-3）、`ControlView.swift` の分割（R-6）、W と B の重複キー（R-2。Akira さんの判断）

## English

Checks tied to the features and flows of [map.md](map.md), run every time, so problems are found without Akira checking screens by hand. Each test names its item ID in a comment (`grep -rn "S-4" Tests`).

### How they run

| What | How | When |
|---|---|---|
| Automatic tests (S, C, N) | `swift test` (macOS, `Tests/SyncPlayerTests`); CI workflow `test-mac`, job `mac-logic` (macOS minutes cost 10x: push to main and manual only; PRs run the Linux `test` workflow) | every push to main |
| Docs drift (D) | `python3 tools/check-docs.py` plus `ios/check-shared.sh`; CI job `docs` | every PR |
| Shared protocol (Rust) | `cargo test --release` in `cross/proto`; CI job `proto`. Windows player tests belong to the Windows thread (`cross/win-player/回帰項目.md`) | every PR |
| Cue engine (Rust) | `cargo test --manifest-path cross/cue-core/Cargo.toml` (73 tests incl. JSON forms, units and the address list; OSC: 29 codec and address-table cases (round trips, padding, bundles, 7 malformed inputs, /mitti and /cue addresses, replies); engine: every command, pause at start/end, play count, goto, dissolve, panic ×3, loop, duplicate Cue ID, JSON round trip, idempotent tick); CI job `cue-core`. Pure logic, no screen or video | every PR touching `cross/cue-core` |
| Stage math (Rust) | `cargo test --manifest-path cross/stage-core/Cargo.toml` (25 tests incl. 48 shared points in `vectors/stage-vectors.json` made by an independent Python port; corners land on corners, quad and 3×2 / 16×16 mesh round trips, zero mesh equals bilinear, degenerate quads give none, NaN / inf rejected, bad mesh size, Screen stage ⇄ frame round trip, JSON round trip); CI job `stage-core`. Pure math, no screen or video | every PR touching `cross/stage-core` |
| LED pixel mapping core (Rust) | `cargo test --manifest-path cross/pixel-map-core/Cargo.toml` (37 tests: raster / serpentine × 4 origins, every origin is a permutation, universe straddle on and off, start channel and skip channels, all 6 color orders, RGBW subtract / zero and W-first, all black / all white, gamma, bad frame size, universe and slot range errors, and 8 sACN / Art-Net packets whose bytes equal the TypeScript output of lighting-nodes `packages/output` in `vectors/sacn-artnet-vectors.json`); CI job `pixel-map-core`. Pure functions, no sockets or video | every PR touching `cross/pixel-map-core` |
| Camera calibration core (Rust) | `cargo test --release --manifest-path cross/calib-core/Cargo.toml` (44 tests incl. stage 3 edge blend (side by side, swapped order, stacked, no overlap, stray pixels, holes, corner overlap not decided, camera size mismatch, widths in 0..1) and stage 2 mesh fit: pure homography gives offsets under 1 px, a curved (non-homography) surface is followed to 0.8 px at 8×4 nodes and beats the homography fit, sizes 1×1 to 16×16, nodes in a shadow or outside the camera view are dropped (not extrapolated), a low-resolution camera, bad arguments; stage 1: Gray code bit counts, frame count, neighbors differ in one bit, inverse is the complement, identity camera decodes every pixel, bad image count / size, dark / unclear / out-of-range pixels invalid, homography exact fit, degenerate / NaN / mismatched input gives none, RANSAC with 30% outliers, deterministic, all-outliers gives none, and a simulated camera (known homography) for clean, noise ±8, low contrast, a shadow region and 4 camera sizes: projector corners recovered within 0.5–1.0 px); CI job `calib-core`. Pure math: no camera, screen or files. Real camera exposure, lens distortion and latency are not covered (real-device list) | every PR touching `cross/calib-core` |
| Cue command codec and queue (Swift + Rust) | `swift test --filter CueVectorTests` and `cargo test --manifest-path cross/proto/Cargo.toml --test cue_vectors` (the shared `docs/design/cue-vectors.json`: 10 codec + 16 queue cases) | after any change to `cq` in `Protocol.swift`, `CueQueue.swift` or `cross/proto/src/cue_msg.rs` |
| Cue runtime and layers (Rust) + Windows receive | `cargo test --manifest-path cross/proto/Cargo.toml cue_runtime` (16 tests: every action, lateness seek, stop only when running, fade, pause/resume position, blackout, finished by out or clip end) and `cargo test --manifest-path cross/win-player/Cargo.toml cues` (8 tests: only the followed master, clock not known, wait for `at`, repeats once and the refusal note, other seat, new master starts over, missing footage dropped, live opacity); the picture on a real PC: two nodes start the same cue together | any change to `cue_runtime.rs`, `cross/win-player/src/cues.rs` |
| UI checks (U) | Claude drives the app on the Pro when it is free (see above); announce first, coordinate with the Slice thread, never send anything to the real box (10.7.157.223) | before a release and after big changes |
| Real-device checks (P) | a short list for Akira (what / where / what should be visible) | before publishing |

A defect that is found is fixed in a PR where possible. A gap that is knowingly left is recorded with its reason as `XCTExpectFailure` (tests) or in `KNOWN` of `tools/check-docs.py`; any other failure turns CI red.

### Items

The Japanese tables above list every item with its test name: S-1 to S-19 (show file and storage location), C-1 to C-14 (Slices, mesh, warp), N-1 to N-14 (sync and protocol; N-11 is the Pi box's presence broadcast, N-12 its loop-seam correction, N-13 its gapless loop, N-14 the Bonjour list on its status page), L-1 to L-7 (layer order and folders), G-1 to G-7 (the movable-UI layout tree: shared vectors, random-operation property test, Swift/Rust fingerprint, where the areas and dividers are drawn, how the Mac draws them, rearranging with the pointer, and workspaces), V-1 to V-5 (HAP movies; V-5 = the Windows ffmpeg path), H-1 to H-5 (sharing and Collect Files), M-1 (sync measurement clip), D-1 to D-10 (docs drift), U-1 to U-9 (UI procedure on the Pro, including a width sweep of 800–1600 px in 100 px steps), P-1 to P-6 (real devices only).

### Windows suggestions

For C-6 through C-9, a Slice is stored on its layer as `cut`. Legacy shows copy the referenced Slice onto each layer without adding Footage entries. Duplicating a layer gives its Slice a new ID. Replacing a layer's clip preserves the Slice and the layer's other properties. D-11 verifies that these rows cite regression tests that exist in `CutTests.swift`.

The Japanese table above lists tests worth adding on the Windows side (same ids / folder order / Slice rules and the shared sample shows read by both); the Windows thread decides.

### First run

First run on 2026-12-04 (from main 77b8e56): about 60 automatic tests, the docs check and a real-app start now pass in CI (before, CI only built the app and had no Mac tests). Fixed: duplicate layer / Screen ids (F-2), guide version and key-table drift (F-3 to F-5). Left: no Slice section in the guide or README (F-1, watched by D-10). Cleaned up: dead `EditMode.mesh`, `AppModel.swift` split (3,415 → 2,890 lines), layer ordering as pure functions (L-1 to L-7). Candidates next: R-3, R-6, and the duplicate W / B key (R-2, Akira's call).
