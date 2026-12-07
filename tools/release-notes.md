v0.5.3: 合言葉の読み込みを直し、プレビューの操作を足した版です。プロトコルは v0.5.0 と同じ（プロトコル 2）なので、v0.5.0〜v0.5.2 と同期できます。旧版（v0.4.3 以前）とは同期できません。同期でつなぐ Mac と Windows は全台を同じ版にそろえてください。

**変わったこと**
- **合言葉が読めないとき**: キーチェーンから合言葉を読めないとき、黙って No-Sync に落とさず、理由を Sync 設定の画面とログに出します。保存のしかたも変え、版が変わるたびの許可の確認が出ないようにしました。
- **Footage をプレビューへドラッグ**: Footage の映像をプレビューの絵にドラッグすると、新しいレイヤーとして足されます。
- **Delete でレイヤー削除**: プレビューで選んだレイヤーを Delete キーで消せます（確認つき）。
- **見た目**: Duration 列を右そろえにし、再生ボタン列の図をボタンの真ん中に合わせました（測定つき）。

**前の版から上げるときの注意**
- **各 Mac で 1 回だけ、合言葉を入れ直してください**: 「Sync 設定 ▸ 合言葉を入れる…」で同じ合言葉をもう一度入れます。以降は、版を上げても許可の確認が出ません。合言葉は「合言葉を見る…」で確かめられます（わからなくなったら、1 台で「新しい部屋を作る…」をやり直し、全台に入れ直してください）。
- 前の版の `.app` はごみ箱へ入れてください。
- iOS（0.3.0）と Raspberry Pi の箱（SyncBox 0.2.0）は、合言葉に対応した版が出るまで、この版の Mac・Windows とは同期しません。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.5.3.app`）。署名と Apple の公証を受けています。

---

**English**

v0.5.3: fixes how the passphrase is read and adds preview actions. The protocol is the same as v0.5.0 (protocol 2), so it syncs with v0.5.0 to v0.5.2. It does not sync with older versions (v0.4.3 and earlier). Keep all synced Macs and Windows PCs on the same version.

**What changed**
- **Passphrase unreadable:** when the Keychain will not return the passphrase, the app no longer drops to No-Sync silently; Sync Settings and the log say why. The passphrase is also saved in a new way so the permission prompt no longer appears on every new version.
- **Drag Footage onto the preview:** dropping a Footage movie on the preview's picture adds it as a new Layer.
- **Delete removes a Layer:** the Layer chosen in the preview is deleted with the Delete key (with a confirmation).
- **Look:** the Duration column is right-aligned and the play-row icons are centred in their buttons (measured).

**Upgrade notes**
- **Each Mac must re-enter the passphrase once:** in Sync Settings ▸ "Enter a passphrase…", type the same passphrase again. After that, upgrading no longer raises permission prompts. "Show passphrase…" shows it (if lost, create a new room on one machine and enter it everywhere).
- Move the previous `.app` to the Trash.
- iOS (0.3.0) and the Raspberry Pi box (SyncBox 0.2.0) do not sync with this Mac or Windows version until passphrase-ready versions are released.

macOS 13 or later, Apple silicon and Intel (unpacks to `SyncPlayer 0.5.3.app`). Signed and notarized by Apple.
