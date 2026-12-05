# win-player (SyncPlayer for Windows)

Opens a `.syncshow`, shows one seat's outputs (its Screens), a window each, and follows a Mac
SyncPlayer master (protocol 1, `docs/protocol.md`). Drawn like the Mac (`src/warp.rs` and the shader in
`src/gpu.rs` port `Warp.swift` and `Renderer.swift`): layers back to front with opacity, position /
scale / rotation, corner pin, curved-surface mesh, crop, feather, mask image, and the Screen's edge
blend; wgpu (Direct3D 12 / Vulkan), presented with vsync. Sound: one clip, in time with the picture.

## Needs
- `ffmpeg.exe` and `ffprobe.exe` (e.g. `winget install Gyan.FFmpeg`): on PATH, next to
  `win-player.exe`, or in the folder named by `SYNCPLAYER_FFMPEG_DIR`.
- Build: `cargo build --release` (Rust; no C libraries).

## Run
```
win-player <show.syncshow> [--seat B] [--size 1920x1080] [--name NAME] [--local]
```
- `--seat`: seat name (default: the first seat). Shows without seats (version 1–2) are seat `A`.
- `--size`: the largest size movies are decoded at, aspect kept (default 1920x1080). Each window is a
  Screen: layers are placed in it as on the Mac's output window.
- `--local`: no master, play from 0 on this PC's clock (to check the picture).
- On the Mac master, add this PC's address with `--to` (unicast), or rely on broadcast.
- Double-click or F: full screen. Esc: back to a window. I: hide/show the status on every Screen.
  As the Mac: windows show it, full screens do not until asked (I, H or Setup); what was chosen is
  kept for this PC.
- Log: `follow-log.csv` in the folder it was started from (started at login, when that is inside
  the Windows folder: in `%APPDATA%\SyncPlayer`), one line per second
  (`wall,host,offset_ms,rtt_ms,err_ms,max_abs_err_ms,resyncs,loops,epoch,playing,seat,clips`, as iOS,
  then `audio_err_ms,audio_delay_ms,audio_jumps`, empty while nothing is heard).
- Only one follower per PC can listen on UDP 47800: close `follow.exe` first.
- First run: Windows Firewall asks to allow the app; press Allow (private networks). This covers
  UDP 47800/47801 and, when this PC is the master, TCP 47802 (show and footage sharing, device list): if
  it is not allowed, followers keep their own shows and see only themselves. If it was
  cancelled, the Block rule is tied to the exe's path; copying the exe to another folder (e.g.
  `dist\`, ignored by git) asks again.
- `SYNCPLAYER_DEBUG=1` (environment) writes why each clip re-started to `win-player-debug.txt`.
- When the master is not seen, the last schedule goes on (as the Mac: "playing, continuing alone")
  until another master is heard. M then takes it over without a jump. Another master is taken when
  it is newer, or after the followed one has been silent for 5 s.

## How it follows
- Each clip has its own ffmpeg child process (`-ss` to the wanted frame, raw RGBA on stdout, no `-re`).
  It decodes ahead into a small queue; every frame carries the timeline time at which it is due, and
  the window shows the newest frame whose time has come.
- Loops are laid out by the decoder: the master's `cycle` if set (a shorter clip holds its last frame
  until the next cycle; holding is not counted as an error), else the clip's own length. The next
  ffmpeg (from frame 0) is started while the current one plays, so the seam costs no start-up time.
- `err` is 0 while the frame on screen is the one due now; otherwise how far it is off. A new start
  (re-seek) happens when the smoothed error passes 4 ms or a single error 40 ms (`docs/protocol.md`),
  on every jump / pause, and when the master's `cycle` changes.
- Not measured by the log: the time from "frame chosen" to light on the screen (window compositor,
  display). Check that with a camera against the Mac.

## Test without a Mac
```
powershell -File test\make-test-movies.ps1
cargo run --release --example fake_master 47810
target\release\win-player.exe test\test.syncshow --seat B --beacon-port 47810
```
`fake_master` sends beacons to 127.0.0.1 and walks through play, jump, pause, play, cycle 6 s, no cycle.

## Control window
S shows / hides it (it opens at start, except with `--fullscreen`, `--exhibit` or `--no-control`);
closing it only hides it. Laid out as the Mac's (`Sources/SyncPlayer/ControlView.swift`), drawn with
egui on the same GPU device; it presents without waiting for the display so the picture is not held up.
- Top bar: seat, status headline, master switch, sound, open show (folder button or Ctrl+O; the
  movies are read on another thread, so playback and the master's beacons go on), save, Collect
  Files; go to start / ±5 s / play-stop, typing the position and the loop length (digits read from
  the right, as the Mac), the slider, Loop Together.
- Lists: the column names sort what is shown only (as Mac v0.3.8; the front and back don't change).
  The chosen layer or movie shows a still, a Size slider (30-100 %) and what the file is.
- Editing: show / hide, add, delete, duplicate and reorder (buttons or drag) layers; double-click renames
  a layer or Screen (Esc keeps the old name); change a layer's
  clip; opacity, X / Y, scale, rotation (drag or type); add, replace and remove clips.
- Corner pin and mesh as the Mac's (E / W keys; drag the points on the Screen window or in the
  preview; Tab; arrows 1 px, shift 10 px; Esc ends; 0 resets; + - size, [ ] turn). Crop, feather, mask
  (choose, remove, invert) and the Screen's edge blend are numbers in Properties.
- Asking first: deleting a layer or Screen, removing footage and quitting ask, each with
  "Don't ask again" (back on in Settings), as the Mac's.
- What the Mac has and this does not: the list at the end ("Mac との差").
- **The open show file is written** half a second after a change (as the Mac), after a copy of it as
  it was has gone to `%APPDATA%\SyncPlayer\backups`; what this player does not know stays in the
  file. Ctrl+S saves under another name, Ctrl+Z / Ctrl+Shift+Z undo / redo. `--no-save`: never write.
  Paths added here are relative (with `/`) inside the show's folder; outside it the Mac looks for the
  same file name next to the show.
- Fonts: Windows' own for Japanese (Yu Gothic / Meiryo); icons are Phosphor (MIT,
  `assets/PHOSPHOR-LICENSE.txt`).
- Look (`src/theme.rs`): after Blender (chosen 2026-12-01), dark and light (Setup). Pictures:
  `docs/ui-mock/win/B-blender-*.png` (`A-ae-dark.png` is the proposal not taken).
  For one start: `--dark --control-size 1920x1080`.

## Screens (more than one)
As the Mac: every Screen of the seat has its own window. Screens (left column): choose, double-click
to rename, + adds one (on the first display no Screen is on), − deletes it (two presses); below them
the display it goes to and Full Screen. Keys, on the chosen Screen (a click or a key in its window
chooses it): F full screen, D to the next display, O choose the next Screen; E / W edit its layers.
The preview, Layers and Properties are the chosen Screen's.
- Display 1 is Windows' main display, then the others left to right. A windowed Screen has its
  display's shape, at the top right; dragged to another display, it takes that display. Where each
  goes and whether it is full screen are kept in the show (`screen`, `fullscreen`, as the Mac).
- One full screen to a display: the one made full or moved there stays, the other becomes a window.
  A Screen whose display is not connected shows on the main one and keeps its setting. Displays
  plugged or unplugged are noticed within a second and the windows are placed again.
- `--fullscreen` / `--exhibit`: every Screen full screen (one to a display) until one is changed by
  hand. Closing any Screen window quits. With several Screens the windows present without waiting
  for each other (Mailbox).
- Tried on NAKA-MOUSE with one display (two and three Screens, add and delete while playing, full
  screen and back). **Not tried with two displays.**

## Preview: zoom, picking, the bar
As the Mac's (`OutputWindow.swift` `AspectBox` :16, `ControlView.swift` `PreviewBar` :1268,
`AppModel.swift` `pickLayer` :1805): the wheel zooms about the pointer (a touchpad's two-finger
scroll moves, a pinch zooms), a drag or a middle drag moves the picture; the menu has Fit,
25-400 % (100 % = the pixels of the Screen's display) and Fit Selected Layer (Shift+Z). A press on
the picture, or on a Screen window, chooses the frontmost layer shown there. Under the preview:
fit, fit layer, grid, outline, names, numbers, info text, corners, mesh, full screen. A zoomed
preview is drawn up to 4096 pixels wide.

## Help marks, connected machines, kept sizes
- A "?" shows at the right of a heading while the pointer is over it (and in its right-click menu)
  and opens that part of the manual (`ControlView.swift` `HelpButton` :1164): Screens, Layers,
  Footage, Seats, the Setup sections and the Guide's four steps.
- Setup → Connected Machines on a master: name, seat (marked when two share one), error, version
  or first problem (`ControlView.swift` :1831).
- Kept for this PC: folded sections, the left column's width, the status' height, the preview
  size, tabs, colours, language and the hidden columns.

## Picking several rows
As the Mac's (`AppModel.swift` `click` :1212, `ControlView.swift` `layerMenu` :749, `clipMenu`
:777): in Layers and Footage, Ctrl-click adds or takes away a row, Shift-click picks a range;
Delete or the menu removes them together (one question, one undo step). A right-click on a row that
is not picked acts on that row alone. The menus: rename, replace clip (also from a file), reveal in
Explorer, loop to its length, show / hide, duplicate, forward / backward; for footage also use in
the chosen layer and play its sound. After a row is pressed, ↑ ↓ move through that list (a press
outside the left column gives the arrows back to the playhead and the points). Screen rows take
neither Delete nor the arrows (as the Mac).

## Seats and tiling
The seat chip (top left) switches this PC's seat (asked first, `AppModel.swift` `switchSeat` :613);
"Seats…" in it opens the list (`ControlView.swift` `SeatsPanel` :549): add, duplicate, rename
(double-click), delete (asked), who is in each. A show with several seats opened for the first time
asks which seat this PC is (`chooseSeat` :576; not with `--seat`, `--master`, `--follower`; "Later"
uses the first and asks again next time). The grid button under Layers tiles them (`arrangeGrid`).

## Guide, pre-show check, practice show
- Guide tab: the Mac's steps with a ✓ for what this PC has been seen to do (`ControlView.swift`
  `stepsSection` :1762, `AppModel.swift` `learned` :856), links to the manual and the samples page.
- Setup → Pre-show Check (`runExhibitCheck` :2441), with Windows' items: automatic sign-in is read
  from the registry; power-on after a power cut and Windows Update cannot be told from the app.
  Versions are compared between Windows players only (Mac and iPad number theirs apart).
- Practice show: four numbered movies and a round mask made with ffmpeg in
  `%APPDATA%\SyncPlayer\practice` (as `Practice.swift`; MP4, drawn with Arial).
- While playing or with a full-screen Screen, Windows is asked not to sleep or turn the display
  off (`AppModel.swift` :2291). No Windows power setting is changed.

## Keys
Every key: Ctrl+/ (a window) or H (on the Screens); the list is `src/keys.rs`, after the Mac's
(`AppModel.swift` `keyGroups` :159) with Ctrl for ⌘. N shows this PC's name, display number and
Screen name large on every Screen (on the master, on every machine: `ident` in the beacon, as the
Mac's); T the layers' names (also on the preview); B the chosen layer's outline on the preview;
G the check grid (kept in the show); L the next layer; Delete the rows picked in the left
lists (asked).

## Setup, Settings and exhibitions on this PC
- Setup tab: This PC (name, version, role, switches, show); **Exhibition Setup**: Open at Login,
  Start Without the Control Window, Make This PC the Exhibition Master; checks (info text, restart
  all from the top). Opening the last show needs no switch: started without a show, it opens that.
- Exhibition master (`AppModel.swift` :320-340, :1637-1651): starts as master and plays 3 s after
  opening (checked on NAKA-MOUSE: playing from 3.07 s). `--master` / `--follower` give the role for
  one start and nothing plays by itself. If another master takes over, the status says so.
- Open at Login writes `SyncPlayer win-player` in the user's registry Run key (also in Task
  Manager's startup apps), with this exe's path: turn it on again after moving the exe. **The
  switch itself has not been tried on a real sign-in** (the registry calls are tested on a key of
  the test's own).
- Settings (Ctrl+,): colours, language, when the window rests while playing, and the questions.
- Q, Ctrl+Q and a Screen window's close button quit, asking first (`--no-ask`: tests).

## Collect Files (素材をまとめる)
The box button or Ctrl+Shift+E, as the Mac's (`Show.swift` `Collect`, `SeatsView.swift` `CollectView`):
a window lists every movie and mask the show uses, the seats using each and its size; a missing one
can be located. Folder or zip; every seat or this PC's only. Inside: `<name>.syncshow` (paths
relative to the folder), `movies/`, `masks/`, `report.txt`. A folder that exists is not written
into; a failure leaves nothing behind; the zip stores the files without compressing them (UTF-8
names). Differences: the offered name ends in "-まとめ" (beside the show), "Show in Explorer".
**A zip or folder made here has not been opened on a Mac yet.**

## Show sharing (docs/protocol.md; added 2026-12-01)
As the master this PC serves its open show (the movies apart: next section but one) on TCP 47802; a follower fetches it when
it changes, so a seat added on the master appears on the followers. The copy is kept in
`%APPDATA%\SyncPlayer\received`, movies and masks are looked up by file name in the folder of this
PC's own show, the own show file is never written, and the next start opens the own show again.
The seat stays when the show is the same one. Checked on real machines 2026-12-02: two Windows
PCs, and NAKA-MOUSE ↔ Pro (Mac 0.3.8-dev, 1c1dcc3) both ways, iPad 0.2.2 receiving too. A connection
is closed 3 s after it opens, however slowly the other side reads or writes.

## Footage sharing, follower side (docs/protocol.md "Footage sharing"; added 2026-12-02)
While this PC follows a master whose show it has received, it asks the master (TCP 47802) for the
list of movies and masks and fetches what it lacks or has another copy of (`getfootage.rs`; the
list and the download are in `cross/proto/src/footage.rs`, which Mac, iOS and the Pi box may copy).
- Fetched files are kept in `%APPDATA%\SyncPlayer\footage` and looked for first, then next to this
  PC's own show. A file already there (same size and SHA-256) is never fetched again.
- A file comes to `<name>.part` (a break is continued with `Range`), is checked for size and
  SHA-256, and only then becomes `<name>.new`. Nothing is half written under the real name.
- A movie this PC lacks is put in place at once and the show is read again. A newer copy of a movie
  that is playing is fetched at no more than 8 MB/s and swapped at the next loop point (the movie's
  player stops, the file is renamed, the show is read again; about a second of stall on that movie
  only, the other clips go on). A file that Windows still holds is tried again at the next loop point.
- The ping's status says `素材が壊れている: name` (hash mismatch) or `容量不足: name` (size + 1 GB
  must fit); a name the master does not offer shows as `素材がない` as before. The status text shows
  the progress. Nothing is deleted because the master does not list it.
- Not yet checked against a Mac master with footage, or between two PCs.

## Footage sharing, master side (added 2026-12-04)
As the master this PC lists the movies and masks of its open show (`GET /footage`) and sends each
(`GET /footage/<name>`, `HEAD`, one `Range`), on the same TCP 47802 (`cross/proto/src/serve_footage.rs`).
- Only those files, by file name; no paths and no folder listing. Of two files with one name, the
  first. A file that is not there yet is looked for next to the show and listed once it arrives.
- SHA-256 is computed in the background, with a pause after each megabyte; until then the row has no
  hash and the follower waits. A file changed on disk is hashed again.
- At most 4 file downloads at once (one more: 503, `Retry-After: 5`); the list, the show and the
  device list still answer. A transfer with no progress for 10 s is closed; no limit on the total.
- Checked on NAKA-MOUSE (2026-12-04) with a master and a follower on the one PC. Not yet checked with
  a Mac follower or two PCs.

**No key (read before an exhibition).** Anyone on the same network can send a beacon that names
another show, and every follower will switch to it (it cannot reach files outside the footage
folder, but it can blank screens or change seats). Run exhibitions on a closed network of their own
(a wired switch or a router only for the show), never on a shared or visitor Wi‑Fi.

## Device list (docs/protocol.md; added 2026-12-01)
As the master this PC also answers `GET /devices` on 47802 (beacon `dv`): itself first, then every
follower heard in the last 3 s. As a follower, while the Seat Map or the control window is open, it
asks every 2 s and shows every machine (its own row from its own measurement), so a follower sees
the whole picture as the master does. Same port, no key (see above). Checked 2026-12-02 with the
Pro as master (NAKA-MOUSE's Seat Map showed the Pro with the crown and the iPad).

## Seat Map
Setup → Connected Machines → Seat Map, or Ctrl+Shift+M: its own window, as the Mac's
(`SeatMapView.swift`), read only. Every seat with its Screens and the machine in it (kind, offset,
version, first problem), cards or a list, and at the top Seats / Online / Max error / how many need
a look (over 1 ms, a problem, two in one seat, another Windows version, no such seat). The master
shows every follower heard; a follower shows itself only. Under the numbers are two tabs, **Seat Map**
and **Debug** (the control window's status per clip), as the Mac's; the tab is kept for this PC.
It never covers a full screen: it goes to
a display without one, with none it does not open, and it closes when its display gets one.
This player's pings now carry its first problem (`warn`, as the Mac's). Checked with a real MacBook
Pro (0.3.7, 0.3.8) and iPad following (2026-12-01, test show, a few minutes; before the Debug tab).

## Sound
As the Mac: this PC plays the sound of one clip. A (or the speaker button) turns it on and off;
"音声 / Audio" next to it chooses the clip (also: right-click a movie in Footage). Both are kept for
the seat in the show (`audioOn`, `audioClip`). At start: `--audio` / `--mute`, else the seat's
setting, else on only with `--master`. The clip chosen first is the first one the seat uses.
- Output: the Windows default device (WASAPI shared mode, `cpal`). Another default device is taken
  up by itself. A silent PC does not open the device.
- The clip's whole sound is read once with ffmpeg into memory (about 11 MB a minute): no seam at the
  loop, no seek at a jump. It is silent until read (a few seconds for a long movie).
- It follows the pictures' schedule at the time each block will be heard (the delay Windows reports
  is allowed for). The sound card's clock differs from the schedule's: small errors are taken out by
  playing at most 0.4 % faster or slower, errors above 60 ms (smoothed 25 ms) by jumping.
- Measured on NAKA-MOUSE (2026-12-01, silent test movie, 45 s, 4 loops): error within 0.02 ms, no
  jumps, reported delay 31-32 ms. This is the software's own error.

### Measuring sound against picture (what is seen and heard)
The delay of the display, the amplifier or a Bluetooth speaker is not in the log. To measure it:
1. `powershell -ExecutionPolicy Bypass -File make-av-test.ps1` makes `av-test\av-test.syncshow`:
   once a second a white flash and a 1 kHz beep at the same moment.
2. Open it (`--master --audio`), press space, and film the screen with the speaker audible in slow
   motion (iPhone 240 fps, one frame = 4.2 ms).
3. In the video, count the frames from the first white frame to the start of the beep (QuickTime
   or any editor that shows the waveform). Sound later than the flash = positive.
4. Film the Mac playing the same show the same way to compare. A phone also has its own offset
   between picture and sound, so compare the two machines, or the same setup before and after.
There is no setting to shift the sound yet (the Mac has none).

## Master (this PC leads)
```
win-player <show.syncshow> --master [--to 192.168.1.20,100.64.0.5]
```
or press M in the window (M again steps down). As on the Mac (`Roles.swift` Master): beacon every
0.2 s to each wired / wireless adapter's subnet broadcast address (VPN and virtual adapters left
out; looked up again every 5 s; `--broadcast ADDR` sends to that address instead, as the Mac's),
this PC and each `--to`; clock pings answered on their own
thread; the newest master wins (a newer one makes this PC step down and follow it, without stopping
the picture); the common loop is the show's `loopLength`, else the longest clip any follower reports
(when `loopTogether`). Keys: space play/stop, ← → one frame (shift: 1 s), ↑ or R to the start.
The followers heard are listed in Status, Setup and the Seat Map.
`--no-broadcast` (tests) sends the beacon only to this PC and `--to`, leaving other masters alone.

## Exhibitions (switch on, and it plays)
- Started without a show, it opens the show opened last time, with the seat chosen last time for
  that show (kept in `%APPDATA%\SyncPlayer\win-player.json`). It follows a master as usual.
- `--exhibit`: full screen, no status, no mouse pointer (I shows the status). `--fullscreen` alone
  only starts full screen.
- To start it when Windows starts, use Setup → "Open SyncPlayer at Login" (the exhibition
  switches). It opens the last show as it was saved: Screens set full screen come up full screen,
  with no status text on them. Another way, to force every Screen full screen with no mouse
  pointer: a shortcut in the Startup folder (`shell:startup`) to `win-player.exe --exhibit`. Use
  one of the two, not both (two players would start). ffmpeg must be on PATH or beside the exe.


## Mac との差
2026-12-01 の時点。Mac 版 v0.3.8 の画面と機能に対して。

### 同じになった所
- 同期（プロトコル 1）: フォロワーとマスター、1 台分の Seat。
- 映像の描き方: レイヤー、不透明度、位置・大きさ・回転、四隅、曲面メッシュ、切り取り、ぼかし、マスク、エッジブレンド、格子。
- 操作の窓の並び: 上の帯、Screens・Layers・Footage、プレビュー（拡大・移動・クリックで選ぶ・下のボタン列）、Status、Properties・Setup・Guide。
- 編集: ショーの自動保存と控え、別名で保存、取り消し・やり直し、レイヤーと映像の追加・削除・並べ替え・名前、格子に並べる、一覧の複数選択と右クリックのメニュー。
- 複数の Screen（ディスプレイと全画面）、Seat（追加・複製・名前・削除・切り替え・どの Seat かの窓）。
- 音、素材をまとめる、Seat Map、接続中の機器の表、展示の設定、点検、練習用のショー、Guide、設定の窓、確かめの窓、キーとキー一覧、各見出しの「?」。

### 違う所
- ⌘ は Ctrl。終了は Q・Ctrl+Q・Screen の窓の ×（確かめてから）。メニューバーはありません。
- 見た目は Blender 寄り（Mac も同じ見た目にする作業が別の枝で進んでいます）。
- 映像の読み込みは ffmpeg（`ffmpeg.exe`・`ffprobe.exe` が要ります）。
- ログインで開くは、レジストリの Run キー（exe の場所を覚える）。
- 音の出力は Windows の既定のデバイス。画面と音のずれを合わせる設定は、どちらにもありません。
- 素材をまとめるの zip は圧縮しません。点検の項目の一部と練習用の映像の作り方は Windows 用です。
- 左右の欄のうち幅を変えられるのは左だけで、一覧は高さを区切らず全部の行を出します（一覧の高さの設定はありません）。
- 全画面の Screen があるとき、Collect・設定・キー一覧の窓はその手前に開きます。Seat Map は重ねません。
- Delete と ↑ ↓ は Layers と Footage の行だけに効きます（Mac と同じで、Screen の行には効きません）。

### Windows にないもの
- ほかのソフト（Claude・Max・TouchDesigner）からの命令の受け口。API とプラグインは卒制の後の予定です。
- 映像を一覧からレイヤーの行へドラッグすること（Footage と Layers は別のタブです。「選んだレイヤーに出す」か「映像を替える」で替えます）。
- ローカルネットワークの許可の案内（Windows にはこの許可がありません。ファイアウォールは点検の項目に書いてあります）。


**まだ実機で確かめていないもの**
- 実際のマウスでの操作、音を出しての確認と画面と音のずれ、ディスプレイ 2 枚、
  Windows で直した・まとめたショーを Mac で開くこと、ログインで開く（サインインし直して）、本番の長さの連続再生。
- 確かめたもの（2026-12-01、テスト用のショー、数分ずつ）: Mac（Pro 0.3.7・0.3.8）と iPad が Windows のマスターに追従し、
  Windows が Mac（Pro 0.3.8）のマスターに追従する。