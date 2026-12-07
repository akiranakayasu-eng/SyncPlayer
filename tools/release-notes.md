v0.5.2: 色とプルダウン、ヘッダーの版の表示を整えた版です。プロトコルは v0.5.0 と同じ（プロトコル 2）なので、v0.5.0・v0.5.1 と同期できます。旧版（v0.4.3 以前）とは同期できません。同期でつなぐ Mac と Windows は全台を同じ版にそろえてください。

**変わったこと**
- **色の反転**: マスターは緑、フォロワーは Seat の色（既定は橙）です。Windows 0.4.1 も同じ見た目です。
- **マスター／フォロワーのプルダウン**: 上のバーの役の切り替えは「マスター⌄」「フォロワー⌄」のプルダウンになり、今の役の色で出ます。No-Sync のときは出ません。
- **ヘッダーに版**: 上のバーに「v<版> (コミット)」が常に出ます。
- **Seat Map**: 選択した行の帯と機器の点が役の色に合います。No-Sync のときは王冠と「Master」を出さず、役は「No-Sync」と出ます。

**前の版から上げるときの注意**
- v0.5.0・v0.5.1 から上げる場合、合言葉はそのまま使えます。前の版の `.app` はごみ箱へ入れてください。
- iOS（0.3.0）と Raspberry Pi の箱（SyncBox 0.2.0）は、合言葉に対応した版が出るまで、この版の Mac・Windows とは同期しません。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.5.2.app`）。署名と Apple の公証を受けています。

---

**English**

v0.5.2: tidier colours and pulldown, and the version shown in the header. The protocol is the same as v0.5.0 (protocol 2), so it syncs with v0.5.0 and v0.5.1. It does not sync with older versions (v0.4.3 and earlier). Keep all synced Macs and Windows PCs on the same version.

**What changed**
- **Colours swapped:** the master is green; a follower takes its Seat's colour (orange by default). Windows 0.4.1 looks the same.
- **Master / Follower pulldown:** the role switch in the top bar is a pulldown ("Master ⌄" / "Follower ⌄") in the current role's colour. It is not shown in No-Sync.
- **Version in the header:** the top bar always shows "v<version> (commit)".
- **Seat Map:** the selection band and device dots follow the role colour. In No-Sync no crown or "Master" is shown and the role reads No-Sync.

**Upgrade notes**
- Coming from v0.5.0 or v0.5.1, the passphrase keeps working. Move the previous `.app` to the Trash.
- iOS (0.3.0) and the Raspberry Pi box (SyncBox 0.2.0) do not sync with this Mac or Windows version until passphrase-ready versions are released.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.5.2.app`). Signed and notarized by Apple.
