v0.5.1: 合言葉まわりの小さな改善の版です。プロトコルは v0.5.0 と同じ（プロトコル 2）なので、v0.5.0 と同期できます。旧版（v0.4.3 以前）とは同期できません。同期でつなぐ Mac と Windows は全台を同じ版にそろえてください。

**変わったこと**
- **合言葉はすぐ効く**: Sync 設定で合言葉を変えても、アプリを開き直さずに効きます。
- **No-Sync の表示**: No-Sync のとき、上のバーの（切り替えられない）マスタースイッチの代わりに「No-Sync」と出ます。
- Windows 版は 0.4.1 です（Windows 自身のメニュー、フォロワーの色、No-Sync の表示）。

**前の版から上げるときの注意**
- v0.5.0 から上げる場合、合言葉はそのまま使えます。`SyncPlayer 0.5.0.app` はごみ箱へ入れてください。
- iOS（0.3.0）と Raspberry Pi の箱（SyncBox 0.2.0）は、合言葉に対応した版が出るまで、この版の Mac・Windows とは同期しません。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.5.1.app`）。署名と Apple の公証を受けています。

---

**English**

v0.5.1: small improvements around the passphrase. The protocol is the same as v0.5.0 (protocol 2), so it syncs with v0.5.0. It does not sync with older versions (v0.4.3 and earlier). Keep all synced Macs and Windows PCs on the same version.

**What changed**
- **A new passphrase takes effect at once:** changing it in Sync Settings no longer needs the app to be reopened.
- **No-Sync display:** in No-Sync the top bar shows the word "No-Sync" instead of a master switch that cannot be turned on.
- Windows is 0.4.1 (Windows' own menu, follower colour, No-Sync display).

**Upgrade notes**
- Coming from v0.5.0, the passphrase keeps working. Move `SyncPlayer 0.5.0.app` to the Trash.
- iOS (0.3.0) and the Raspberry Pi box (SyncBox 0.2.0) do not sync with this Mac or Windows version until passphrase-ready versions are released.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.5.1.app`). Signed and notarized by Apple.
