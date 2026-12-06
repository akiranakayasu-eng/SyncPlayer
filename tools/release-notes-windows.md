[日本語](#日本語) | [English](#english)

## 日本語

SyncPlayer Windows 版 0.3.2（署名なし）。Mac 版 v0.4.2 と組んで使います（約束は protocol 1）。開き方は同梱の「はじめにお読みください.txt」か README の「Windows 版」を見てください。同期でつなぐ機械は、Mac も Windows も同じ時期の版にそろえてください。

**0.3.1 からの主な変更**
- **映像の窓の上のバーも色に合わせる**: 「ダーク」のとき、全画面でない映像の窓の上のバーも暗くなります（0.3.1 は操作の窓などだけでした）。
- **映像は Footage にだけ入る**: 映像を足しても Layer は増えません（右クリックの「新しいレイヤーに出す」かドラッグで出します）。最後の映像も外せ、映像のないショーも開けます。同じ映像は Footage に 1 つにまとまり、Duration の列の幅は Layers と Footage で 1 つです。
- **最近のショーを開く**: 「開く」の右の ▾ に、開いた・保存したショーが「ショー名 — 2026-12-06 12:30」の形で新しい順に並びます（最大 20、今のショーに ✓）。下に自動バックアップが日時つきで並び、押すとコピーとして開きます（元のバックアップは変わりません）。
- **Properties に Layer / Screen タブ**: Layer は選んだレイヤーの設定、Screen は選んだ Screen の札（名前・Display）と Edge Blend。タブは覚えておき、E・W を押すと Layer に戻ります。

**確かめ方**: zip の SHA256 を、このリリースの `.sha256` と照らし合わせてください（PowerShell: `Get-FileHash .\SyncPlayer-0.3.2-Windows.zip`）。

素材を配る機能と HAP の再生は入っていません（Mac のマスターが配ります）。

## English

SyncPlayer for Windows 0.3.2 (unsigned). Use it with the Mac version v0.4.2 (protocol 1). How to start it: see the bundled "はじめにお読みください.txt" or the "Windows" section of the README. Keep every synced machine, Mac and Windows, on versions of the same release.

**Main changes since 0.3.1**
- **The video windows' title bars follow the colours too:** with Dark, a video window that is not full screen gets a dark title bar (0.3.1 did this only for the control windows).
- **Movies go into Footage only:** adding a movie no longer adds a layer (use "Add as New Layer" from the right-click menu, or drag it). The last movie can be removed and a show with no movies opens. The same movie is listed once in Footage, and Layers and Footage share one Duration column width.
- **Open Recent Show:** a ▾ next to Open lists the shows opened or saved, newest first, as "name — 2026-12-06 12:30" (up to 20, ✓ on the current one). Below, automatic backups with their times; choosing one opens a copy, so the backup never changes.
- **Layer / Screen tabs in Properties:** Layer holds the selected layer's settings; Screen holds the selected Screen's card (name, display) and Edge Blend. The tab is remembered; E or W returns to Layer.

**Checking the download:** compare the zip's SHA256 with this release's `.sha256` file (PowerShell: `Get-FileHash .\SyncPlayer-0.3.2-Windows.zip`).

This version does not distribute footage (the Mac master does) and does not play HAP.
