v0.4.3: 同期を「Sync」と「No-Sync」の 2 状態にした版です。標準は No-Sync（この Mac だけで再生し、ネットワークに何も出さず、何も聞きません）。同期でつなぐ Mac は全台を同じ版にそろえてください。

**変わったこと**
- **Sync / No-Sync**: メニューバーの「Sync ▸ Sync 設定…」で切り替えます（変えるたびに確認が出ます）。No-Sync のときはポートを開かず、Bonjour も出さず、何も送らず何も聞きません。画面には今の状態が出ます。起動のオプションは `--sync on|off`。`--master` / `--follower` を付けた起動は Sync として動きます。
- Windows 版 0.3.3 も同じ Sync / No-Sync です（Setup の「Sync 設定…」）。

**前の版から上げるときの注意（展示の Mac は必ず読む）**
- **標準が No-Sync になりました。** 同期で展示している Mac は、全台で 1 回だけ「Sync ▸ Sync 設定…」を Sync にしてください（`--master` / `--follower` を付けた起動は、そのままで Sync です）。やらないと、その Mac は単独で再生します。
- 前の版の `SyncPlayer 0.4.2.app` はごみ箱へ入れてください。全台を 0.4.3 にしてください。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.4.3.app`）。署名と Apple の公証を受けています。

---

**English**

v0.4.3: sync now has two states, "Sync" and "No-Sync". The default is No-Sync (this Mac plays alone, sends nothing to the network and listens to nothing). Keep all synced Macs on the same version.

**What changed**
- **Sync / No-Sync:** change it in the menu bar under "Sync ▸ Sync Settings…" (a confirmation appears on every change). In No-Sync no port is opened, no Bonjour is announced, nothing is sent and nothing is heard. The screens show the current state. Launch option: `--sync on|off`. A launch with `--master` or `--follower` runs as Sync.
- Windows 0.3.3 has the same Sync / No-Sync (Setup ▸ "Sync Settings…").

**Upgrade notes (read this for exhibition Macs)**
- **The default is now No-Sync.** On every Mac of a synced exhibition, set "Sync ▸ Sync Settings…" to Sync once (a launch with `--master` / `--follower` already runs as Sync). Otherwise that Mac plays alone.
- Move the previous `SyncPlayer 0.4.2.app` to the Trash. Put all Macs on 0.4.3.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.4.3.app`). Signed and notarized by Apple.
