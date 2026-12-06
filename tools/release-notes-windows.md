[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.3.1（署名なし）。Mac 版 v0.4.1 と組んで使います（約束は protocol 1）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。同期でつなぐ機械は、Mac も Windows も同じ時期の版にそろえてください。

**0.3.0 からの主な変更**
- **ネットワークの機器を一覧に出す**: フォロワーのとき 2 秒おきに「ここにいる」と知らせ（`h`）、聞こえた Mac・Windows・Pi の箱を Seat Map に出します。Bonjour で名乗る iPhone・iPad も一覧に出ます。マスターが機器一覧を出さないときに使います。
- **Seat のメニューに機器名**: Screens の Seat のプルダウンと「別の Seat へ移す」に、「Seat「B」 — NAKA-MOUSE」のようにその Seat の機器名が出ます。だれもいない Seat は「（空き）」。
- **上のバーも色に合わせる**: 設定の「操作の窓の色」で「ダーク」を選ぶと、窓の上のバー（タイトルバー）も暗くなります。「ライト」で明るく、「Windows に合わせる」は Windows のアプリ モードのとおり。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.3.1-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.3.1 (unsigned). Use it with the Mac version v0.4.1 (protocol 1). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README. Keep every synced machine, Mac and Windows, on versions of the same release.

**Main changes since 0.3.0**
- **Machines on the network are listed:** as a follower it says it is here every 2 s (`h`) and lists the Macs, Windows PCs and Pi boxes it hears in Seat Map; iPhones and iPads that say they are here over Bonjour are listed too. Used when the master gives no device list.
- **Seat menus name their machines:** the Screens Seat menu and "Move to Seat" show who is on each seat, e.g. "Seat「B」 — NAKA-MOUSE", or "(free)".
- **The title bar follows the colours:** choosing Dark in Settings → Colors also makes the window's title bar dark; Light makes it light; System follows Windows' app mode.

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.3.1-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
