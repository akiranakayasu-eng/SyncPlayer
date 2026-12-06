[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.3.4（署名なし）。Mac 版 v0.4.3 と組んで使います（約束は protocol 1）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。同期でつなぐ機械は、Mac も Windows も同じ時期の版にそろえてください。

**0.3.3 からの主な変更**
- **Mac と同じメニューバー**: 操作の窓のタイトルバーの下に、ファイル・編集・表示・Screens・Sync・ヘルプのメニューが付きました。最近のショーを開く、すべての Screen を 1 つのディスプレイに集める、元に戻す・やり直し、キー操作の一覧なども、ここから選べます。
- **Sync 設定はメニューバーから**: 「Sync ▸ Sync 設定…」で窓を開きます（Setup のボタンからも同じ窓が開きます）。Sync / No-Sync の切り替えはスライドするスイッチで、確認してから変わり、開き直すと効きます。
- **ファイル ▸ 保存場所**: このアプリが自分で書くファイル（自動の控え、受け取ったショーと素材、練習用のファイル、新しいショー）の置き場所を表示し、変えられます。「フォルダを選ぶ…」は今のファイルを新しいフォルダに写します（元の場所のファイルは消さず、新しい場所にある同じ名前のファイルは上書きしません）。「エクスプローラーで開く」「標準の場所に戻す」もあります。標準の場所は `%APPDATA%\SyncPlayer` です。選んだフォルダが無いとき（外付けのディスク が外れているなど）は、起動時に 1 回知らせて標準の場所を使います。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.3.4-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.3.4 (unsigned). Use it with the Mac version v0.4.3 (protocol 1). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README. Keep every synced machine, Mac and Windows, on versions of the same release.

**Main changes since 0.3.3**
- **The Mac's menu bar:** the control window now has a menu bar under its title bar with File, Edit, View, Screens, Sync and Help. Open Recent Show, Gather All Screens on Display, Undo / Redo and the keyboard shortcut list are there too.
- **Sync Settings from the menu bar:** "Sync ▸ Sync Settings…" opens the window (the Setup button opens the same one). Sync / No-Sync is a sliding switch; the change is confirmed and takes effect after reopening.
- **File ▸ Storage Location:** shows and changes where the app keeps its own files (automatic backups, received shows and footage, practice files, new shows). "Choose Folder…" copies the current files to the new folder (nothing is deleted at the old place and no file of the same name at the new place is overwritten). "Show in Explorer" and "Use the Standard Location" are there too. The standard place is `%APPDATA%\SyncPlayer`. If the chosen folder is missing (an external disk not plugged in), the app says so once at start and uses the standard place.

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.3.4-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
