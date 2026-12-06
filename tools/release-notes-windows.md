[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.3.3（署名なし）。Mac 版 v0.4.3 と組んで使います（約束は protocol 1）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。同期でつなぐ機械は、Mac も Windows も同じ時期の版にそろえてください。

**0.3.2 からの主な変更**
- **同期は Sync / No-Sync の 2 つ**: 標準は **No-Sync** です。No-Sync のときはネットワークに何も出さず、何も聞かず、この PC だけで再生します（Windows のファイアウォールの許可も聞きません）。
- **変えるのは Setup の「Sync 設定…」だけ**: 窓で Sync / No-Sync を選び、確認してから変えます。開き直すと効きます。画面の状態の行は今の状態を表示するだけです。
- **今までの展示の機械は、各機で 1 回 Sync にしてください**: 0.3.2 までの機械は、この版に替えると No-Sync で始まります。マスターやほかの機械と同期させる機械は、それぞれ「Sync 設定…」で Sync にして開き直してください。
- **起動の `--master` / `--follower` は Sync として動きます**（設定は変わりません）。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.3.3-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.3.3 (unsigned). Use it with the Mac version v0.4.3 (protocol 1). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README. Keep every synced machine, Mac and Windows, on versions of the same release.

**Main changes since 0.3.2**
- **Sync has two states, Sync and No-Sync:** the default is **No-Sync**. In No-Sync nothing is sent or heard on the network and this PC plays alone (Windows does not ask for a firewall permission).
- **Only Setup → "Sync Settings…" changes it:** choose Sync or No-Sync in that window and confirm; it takes effect after reopening. The status line only shows the current state.
- **Existing installations: set each machine to Sync once.** A machine updated from 0.3.2 or earlier starts in No-Sync. On every machine that should sync with a master or others, choose Sync in "Sync Settings…" and reopen.
- **`--master` / `--follower` at launch run as Sync** (the setting itself is not changed).

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.3.3-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
