v0.4.2: Seat ごとに複数の音、Screens の操作の改善、最近開いたショー、iPhone・iPad の GPU 描画に合わせた版です。同期でつなぐ Mac は全台を同じ版にそろえてください。

**変わったこと**
- **Seat ごとに複数の音**: 上のバーの「Audio」で、音の行ごとに映像・音量・出力先・ミュートを決められます（例: 音 A は 80% でスピーカー 1、音 B は 50% でスピーカー 2）。Seat のレイヤーに載っている映像だけが鳴ります。1 行目は古い版のために古い形でも保存します。
- **Screens**: 一覧の下の線をドラッグして高さを変えられます。「ディスプレイへ送る」「全部集める」のあと、動かした Screen の窓が前に出ます。4 行目以降が切れる不具合を直しました。
- **ファイル ▸ 最近開いたショー**: 日時つきで新しい順に並び、自動の控えも出ます。
- **Properties**: Layer と Screen のタブに分かれました（Mac ごとに覚えます）。
- **ショーに映像がなくてもよい**: 同じ映像は Footage に 1 つだけ。映像を読み込んでも Layer は増えません。
- **選択行の文字**: 選択した行・入力欄の文字の色のコントラストを直しました。
- **iPhone・iPad（iOS 0.3.0）**: Mac と同じ見た目で GPU 描画します（表示のみ）。TestFlight で配布。

**前の版から上げるときの注意**
- 前の版の `SyncPlayer 0.4.1.app`（それより前なら、その版の名前の .app）はごみ箱へ入れてください。
- 全台を 0.4.2 にしてください。古い版とも通信はできますが、新しい機能は新しい版どうしだけです。

macOS 13 以降、Apple シリコンと Intel の両方で動く SyncPlayer です（展開すると `SyncPlayer 0.4.2.app`）。署名と Apple の公証を受けています。

---

**English**

v0.4.2: several sounds per Seat, better Screens handling, recent shows, and GPU drawing on iPhone and iPad. Keep all Macs on the same version.

**What changed**
- **Several sounds per Seat:** the top bar's "Audio" lists sound rows; each row sets its own movie, volume, output device and mute (e.g. sound A at 80% to speaker 1, sound B at 50% to speaker 2). Only movies on the Seat's layers play. The first row is also saved in the old form for older versions.
- **Screens:** drag the line under the list to resize it; after "Send to Display" or "Gather All Screens", the moved Screens' windows come to the front; rows from the 4th on no longer clip.
- **File > Open Recent Show:** rows with date and time, newest first, automatic backups included.
- **Properties:** split into Layer and Screen tabs (remembered per Mac).
- **A show may have no movie;** one Footage entry per movie; reading in a movie no longer adds a Layer.
- **Selected rows:** better text contrast in selected rows and fields.
- **iPhone and iPad (iOS 0.3.0):** drawn on the GPU with the Mac's look (view only), distributed through TestFlight.

**Upgrade notes**
- Move the previous `SyncPlayer 0.4.1.app` (or earlier) to the Trash.
- Put all Macs on 0.4.2. Older versions still talk to it, but the new features work only between new versions.

SyncPlayer for macOS 13 or later, Apple silicon and Intel (unzips to `SyncPlayer 0.4.2.app`). Signed and notarized by Apple.
