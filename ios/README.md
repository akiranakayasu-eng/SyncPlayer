# SyncFollower (iOS, stage 1)

An iPhone/iPad follower for a Mac SyncPlayer master (protocol 1, `docs/protocol.md`). Plays the bundled `test.mp4` (13 s, counter) in step with the master; shows offset / rtt / error on screen (triple-tap hides it).

- `Shared/` are copies of the Mac files that define the protocol. `./check-shared.sh` must say "shared files match".
- Build: `brew install xcodegen && cd ios && xcodegen && open SyncFollower.xcodeproj`; set a Team (a free Apple ID works, the app expires after 7 days), run on the device.
- Use (0.3.0): start the app on the same network as the master and allow Local Network when asked; it finds the master by Bonjour and follows it (no `--to` needed on the same network; across networks such as Tailscale, still start the Mac master with `--to <ip shown on the iPad>`).
- Master (0.3.0): press **Master** in the info panel and this device is the master (play/pause, back to start, ±5 s). Other iPhones and iPads on the network follow it (Macs and Windows PCs cannot yet: they wait for a broadcast, which iOS may not send), and it hands out its show and footage like a Mac master. Keep the master's screen on (iOS stops apps in the background).
- Sync (0.4.0): protocol 2 with a passphrase, as Mac v0.5.0+ and Windows 0.4.0+ (Sync Settings: enter, create or show it; kept in the Keychain). It does not connect to Mac v0.4.x / Windows 0.3.x or earlier.
- Stage 1 limits: one clip, no warp/seats, simple loop (a hiccup at the loop point), movie is the bundled test only.
- N on the master (0.2.1): the iPad/iPhone shows a big name card (device name, IP, seat) while the master has N on, like the Mac followers. follow-log.csv has an `ident` column (1 while shown).
- Show from the master (0.2.2): when the master names its show in the beacon (docs/protocol.md "Show sharing"), the app fetches it, keeps it in Application Support/received, and opens it; seats added on the master appear here. Movies are looked up by name in the folder of the show opened here (else Documents), so the footage must still be on the device. Opening a show by hand keeps it until the master's show changes again. Movie and mask paths of the received show are cut to file names. There is no key: use it only on the exhibition's own closed network.
- Every machine (0.2.2): when the master gives its device list (beacon `dv`, docs/protocol.md "Device list"), the info panel lists every machine (♛ master, ▶ this iPad with its own offset), asked every 2 s while the panel is shown.
- Slices (0.3.0): a layer with a Slice (docs/protocol.md "Slices") shows only that part of the movie, fitted like a movie of the Slice's aspect and cut by the union of its closed paths (invert swaps inside and outside). Older files that keep Slices on the movie (cutID) work too. No crop, feather or warp yet.
- Footage from the master (0.3.0): with a show received from the master, movies this device does not have are fetched into Documents/footage (continuing after a break, checked by SHA-256); a different movie is replaced when paused or at the loop start. The status shows "Fetching footage: … %".

## iOS だけで使う / Use iOS without a Mac

[日本語](#ios-だけで使うmac-なし) | [English](#use-ios-without-a-mac)

<!-- 機能が入ったら確かめる -->

### iOS だけで使う（Mac なし）

- **1台:** SyncFollower を開き、情報パネルで「Master」をタップして再生ボタン（▶）を押します。同梱の13秒のカウンター映像が流れます。
- **2台:** 同じ Wi-Fi に接続し、ローカルネットワークの許可を求められたら許可します。1台目で上の操作を行い、2台目でアプリを開くと、自動でマスターに追従します。
- マスターのアプリは前面に表示し、画面を点灯したままにします。バックグラウンドでは停止します。

### Use iOS without a Mac

- **One device:** Open SyncFollower, tap **Master** in the information panel, then tap Play (▶) to play the bundled 13-second counter video.
- **Two devices:** Connect both to the same Wi-Fi network and allow Local Network access if prompted. Start playback on the first device, then open SyncFollower on the second. It follows the master automatically.
- Keep the master app in the foreground and its screen awake. It stops in the background.
