v0.4.1: Seat の移し替えと上のバーの整理、HAP の再生、iPhone・iPad の自動接続への対応、Raspberry Pi の箱の試作が入った版です。同期でつなぐ Mac は全台を同じ版にそろえてください。

**変わったこと**
- **Seat の操作**: フォロワーの Mac からも、Seat の追加・複製・名前変更・削除と、機器の別の Seat への移動ができます。上のバーの Seat のプルダウンは緑で、マスターのスイッチの左に出て、機器名がつきます。
- **Screens**: 小さな絵で行が切れる、狭い窓ではみ出す、を直しました。1 画面の機器（iPad・Pi の箱）を別の Screen へ送れます。
- **HAP の再生**: HAP・HAP Alpha・HAP Q の mov を、絵を圧縮したまま GPU に届けて再生します。
- **iPhone・iPad**: マスターが Bonjour でも名乗り、iPhone・iPad が自分でマスターを見つけます（iOS 版 0.3.0 は TestFlight で配布）。
- **直結のネットワーク**: マスターが、ケーブルで直結した機器にも信号を出します。
- **落ちたら開き直す**（Setup、既定は切）と、言葉・小さな表示の見直し。
- **Raspberry Pi の箱**（SyncBox）は試作で、この版の同梱物ではありません。

**前の版から上げるときの注意**
- 前の版の `SyncPlayer 0.4.0.app`（それより前なら、その版の名前の .app）はごみ箱へ入れてください。
- 全台を 0.4.1 にしてください。古い版とも通信はできますが、新しい機能は新しい版どうしだけです。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.4.1.app`）。署名と Apple の公証を受けています。

---

**English**

v0.4.1: Seat moves and a tidier top bar, HAP playback, automatic connection of iPhones and iPads, and a prototype Raspberry Pi box. Keep all Macs on the same version.

**What changed**
- **Seats:** a follower Mac can also add, duplicate, rename and delete Seats and move a device to another Seat. The Seat pulldown in the top bar is green, sits left of the master switch and shows device names.
- **Screens:** rows no longer clip with small pictures and no longer overflow in a narrow window. A one-screen device (iPad, Pi box) can be sent to another Screen.
- **HAP playback:** HAP, HAP Alpha and HAP Q movies play with the picture kept compressed all the way to the GPU.
- **iPhone and iPad:** the master also announces itself over Bonjour, so iPhones and iPads find it by themselves (iOS 0.3.0 is distributed through TestFlight).
- **Direct cable networks:** the master also sends its signal to machines connected by a direct cable.
- **Reopen after a crash** (Setup, off by default), plus wording and small-hint fixes.
- The **Raspberry Pi box** (SyncBox) is a prototype and is not part of this release.

**Upgrade notes**
- Move the previous `SyncPlayer 0.4.0.app` (or earlier) to the Trash.
- Put all Macs on 0.4.1. Older versions still talk to it, but the new features work only between new versions.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.4.1.app`). Signed and notarized by Apple.
