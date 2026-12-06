SyncBox 0.2.0: Raspberry Pi を SyncPlayer のショーに加える再生の箱の、最初の公開版です。Mac v0.4.2 と組みます。

**できること**
- Mac のマスターに合わせて、Seat の Screen 1 つぶんの映像を全画面でループ再生（箱がマスターにもなれる）。
- マスターが配る映像を自動で受け取る（SHA-256 で確認）。Seat の切り替え、Mac の一覧への表示、状態ページ（電圧、Bonjour の iPhone・iPad も表示）。
- 実機の確認は **Raspberry Pi 4**（Raspberry Pi OS Lite、mpv 0.40）。Pi 5 は未確認。

**入れ方**: `syncbox-0.2.0.tar.gz` を展開し、箱に写して `sudo sh box/install.sh`。手順と注意（電源は公式の容量のもの、電源を抜く前に shutdown）は同梱の `box/README.md` を見てください。

**注意**: 認証も暗号もありません。展示専用の閉じた LAN で使ってください。

---

**English**

SyncBox 0.2.0: the first public version of the playback box that adds a Raspberry Pi to a SyncPlayer show. It works with Mac v0.4.2.

**What it does**
- Follows the Mac master and plays, full screen and looped, the movie of one Screen of its Seat (the box can also be the master).
- Fetches the movies the master shares (checked by SHA-256). Seat switching, appears in the Mac's lists, and a status page (voltage, Bonjour iPhones and iPads).
- Checked on a real **Raspberry Pi 4** (Raspberry Pi OS Lite, mpv 0.40). Not yet checked on a Pi 5.

**Install:** unpack `syncbox-0.2.0.tar.gz`, copy it to the box and run `sudo sh box/install.sh`. See the bundled `box/README.md` for the steps and cautions (use the official-rated power supply; shut down before unplugging).

**Warning:** there is no authentication or encryption. Use it only on a closed, dedicated LAN.
