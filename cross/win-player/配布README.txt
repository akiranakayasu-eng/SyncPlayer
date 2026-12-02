SyncPlayer（Windows 版）

Mac 版 SyncPlayer のマスターに合わせて映像を出す Windows 版です。Mac 版と同じ .syncshow を開きます。
署名（Windows の発行元の証明）はしていません。最初の 1 回だけ Windows が警告を出します。

■ 使い方
1. zip を右クリック →「すべて展開」。できたフォルダを、消えない場所（例: C:\SyncPlayer）に置く。
   フォルダの中の SyncPlayer.exe・ffmpeg.exe・ffprobe.exe は同じフォルダに置いたままにする。
2. SyncPlayer.exe をダブルクリック。初めてのときは、開く .syncshow を選ぶ窓が出る。
   次からは前に開いたショーを自動で開く。.syncshow を SyncPlayer.exe に重ねて開いてもよい。
3. S キーで操作の窓を出し入れ。F で全画面、Esc で窓に戻る。

■ 最初の警告（SmartScreen）
「Windows によって PC が保護されました」と出たら、
  「詳細情報」を押す →「実行」を押す。
ダウンロードした zip が開けないときは、zip を右クリック →「プロパティ」→ 下の「許可する」に
チェックして OK、のあとで展開し直す。

■ ファイアウォール
初めて起動すると Windows ファイアウォールが許可を聞く。「プライベート ネットワーク」にチェックして
「アクセスを許可する」を押す。使う通信は次のとおり。
  UDP 47800 / 47801 … マスターと時刻を合わせる
  TCP 47802         … ショーの配布と機器の一覧（この PC がマスターのとき）
許可しないと、フォロワーはマスターを見つけられない。間違えて「キャンセル」したときは、ファイアウォールの
ブロックの規則は exe の場所に結びつく。exe を別のフォルダに置き直すと、もう一度聞かれる。

■ ウイルス対策ソフトの警告（ノートンなど）
同梱の ffprobe.exe（映像の長さや大きさを読む ffmpeg の部品）を、ノートンが「疑わしい」（SONAR、
IDP.HELU.PSD11）と判定することがあります。署名のない exe に出るふるまい検査の誤検知で、
ffmpeg の公式ビルドそのものです（BtbN 版、ffmpeg-SOURCE.txt）。SyncPlayer.exe には出ていません。
- 止められたら、ノートンの履歴（セキュリティ履歴）から ffprobe.exe を「復元して除外」します。
- 気になるときは、ダウンロードした zip の SHA256 を、Releases にある .sha256 と照らし合わせます
  （PowerShell で  Get-FileHash .\SyncPlayer-<版>-Windows.zip）。一致すれば、配った物のままです。
- ffprobe.exe が消えると、映像の読み込みで「ffprobe could not start」と出ます。

■ 展示で使うときの注意（認証なしです）
SyncPlayer の通信には、パスワードも暗号もありません。同じネットワークにいる機器なら、誰でもマスターや
フォロワーとして話しかけられます。展示専用の閉じた LAN（インターネットにつながない、
関係のない機器を入れない）で使ってください。公衆 Wi-Fi・学内の共有ネットワークでは使わないでください。

■ 必要なもの
Windows 10 / 11（64 ビット）、Direct3D 12 か Vulkan の使えるグラフィックス。
ffmpeg.exe と ffprobe.exe は同梱しています（LGPL 版、ffmpeg-SOURCE.txt を見てください）。
Mac との時刻合わせの確認は、全台を同じ版にそろえてください。

■ 困ったとき
- 「cannot listen on UDP 47800」: 別の SyncPlayer やフォロワーが動いている。閉じる。
- 映像が出ない: 映像が .syncshow と同じ場所（Mac で「素材をまとめる」したフォルダ）にあるか確かめる。
- ログ: 起動したフォルダの follow-log.csv。

ライセンス: MIT（LICENSE.txt）、ffmpeg は LGPL、アイコンは Phosphor（MIT）。
https://github.com/akiranakayasu-eng/SyncPlayer
