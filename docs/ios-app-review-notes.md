# iOS App Store 審査メモ / iOS App Store Review Notes

[日本語](#日本語) | [English](#english)

<!-- 機能が入ったら確かめる -->
提出前に審査対象のビルドを実機1台と2台で試し、下記の手順と表示を確認する。App Review Information の Notes 欄には English 節の本文を貼り付ける。

Before submitting, verify the steps and screen labels with the review build on one iOS device and on two iOS devices. Paste the body of the English section into App Review Information → Notes.

## 日本語

SyncFollower は Mac やアカウントを使わずに審査できます。

端末1台の場合、iPhone または iPad で SyncFollower を開きます。情報パネルの「Follower」メニューを開いて「Master」を選び、再生ボタン（▶）を押します。同梱の13秒のカウンター映像が再生されます。

端末2台の場合、両方を同じ Wi-Fi ネットワークに接続します。ローカルネットワークへのアクセスを求められたら許可してください。1台目で上の手順を行い、2台目でアプリを開くだけで、2台目がマスターを自動で見つけて同じカウンター映像を追従再生します。

マスターの端末ではアプリを前面に表示し、画面を点灯したままにしてください。バックグラウンドに移すとマスターの動作が止まります。通信は同じローカルネットワーク内の端末間で行い、外部サーバーにはデータを送信しません。ログインは不要です。

## English

You can review SyncFollower without a Mac or an account.

One device: Open SyncFollower on an iPhone or iPad. In the information panel, open the Follower menu and choose Master, then tap Play (▶). The bundled 13-second counter video plays.

Two devices: Connect both to the same Wi-Fi network. Allow Local Network access if prompted. Start playback on the first device as described above, then open SyncFollower on the second device. It discovers the master and automatically plays the same counter in sync.

Keep the master app in the foreground and its screen awake. Master playback stops in the background. Devices communicate on the local network only. The app does not send data to external servers and requires no sign-in.
