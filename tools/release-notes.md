v0.5.0: 同期に「合言葉」が付いた版です。**旧版（v0.4.3 以前）とは同期できません**（同期の約束がプロトコル 2 に変わったため）。同期でつなぐ Mac と Windows は全台を同じ版にそろえてください。

**変わったこと**
- **合言葉（10 文字）**: 同じ部屋の機器だけが同期します。メニューバーの「Sync ▸ Sync 設定…」で「新しい部屋を作る」を選ぶと合言葉が出るので、同じ部屋の全台に入れてください。部屋の外の機器からの操作や、ほかの教室の同期の混信を防ぎます。
- **合言葉がないと、Sync を選んでも No-Sync です。** 合言葉を変えたときは、アプリを開き直すと効きます。
- **Seat の色**（マスターは橙、フォロワーは Seat の色）、Windows 版のメニューバー・保存場所の指定、そのほかの変更は CHANGELOG を見てください。

**前の版から上げるときの注意（必ず読む）**
- v0.4.3 以前の Mac、Windows 0.3.3 以前、**iOS（0.3.0）と Raspberry Pi の箱（SyncBox 0.2.0）とはつながりません。** iOS と Pi は合言葉に対応した版が出るまで旧版のままで、この版の Mac・Windows には同期しません。
- 展示は、全台を v0.5.0（Windows は 0.4.0）にし、各機に同じ合言葉を入れてから同期してください。
- 前の版の `SyncPlayer 0.4.3.app` はごみ箱へ入れてください。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.5.0.app`）。署名と Apple の公証を受けています。

---

**English**

v0.5.0: sync now has a **passphrase**. **It does not sync with older versions (v0.4.3 and earlier)** because the sync protocol is now protocol 2. Keep all synced Macs and Windows PCs on the same version.

**What changed**
- **Passphrase (10 characters):** only machines in the same room sync. In the menu bar choose "Sync ▸ Sync Settings…", press "Create a new room" to get a passphrase, and enter it on every machine of the room. This stops control from outside the room and crosstalk with other classes' syncs.
- **Without a passphrase, choosing Sync still means No-Sync.** A changed passphrase takes effect after you reopen the app.
- **Seat colours** (the master is orange, followers take their Seat's colour), the Windows menu bar and storage-location setting, and other changes are in the CHANGELOG.

**Upgrade notes (please read)**
- It does not connect to Mac v0.4.3 and earlier, Windows 0.3.3 and earlier, **iOS (0.3.0) or the Raspberry Pi box (SyncBox 0.2.0).** iOS and Pi stay on the old versions until passphrase-ready versions are released, and will not sync with this Mac or Windows version.
- For an exhibition, put every machine on v0.5.0 (Windows 0.4.0) and enter the same passphrase on each before syncing.
- Move the previous `SyncPlayer 0.4.3.app` to the Trash.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.5.0.app`). Signed and notarized by Apple.
