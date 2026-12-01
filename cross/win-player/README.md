# win-player (SyncPlayer for Windows: picture)

Opens a `.syncshow`, shows one seat's first output (its Screen) in one window, and follows a Mac
SyncPlayer master (protocol 1, `docs/protocol.md`). Drawn like the Mac (`src/warp.rs` and the shader in
`src/gpu.rs` port `Warp.swift` and `Renderer.swift`): layers back to front with opacity, position /
scale / rotation, corner pin, curved-surface mesh, crop, feather, mask image, and the Screen's edge
blend; wgpu (Direct3D 12 / Vulkan), presented with vsync. No sound yet.

## Needs
- `ffmpeg.exe` and `ffprobe.exe` (e.g. `winget install Gyan.FFmpeg`): on PATH, next to
  `win-player.exe`, or in the folder named by `SYNCPLAYER_FFMPEG_DIR`.
- Build: `cargo build --release` (Rust; no C libraries).

## Run
```
win-player <show.syncshow> [--seat B] [--size 1920x1080] [--name NAME] [--local]
```
- `--seat`: seat name (default: the first seat). Shows without seats (version 1–2) are seat `A`.
- `--size`: the largest size movies are decoded at, aspect kept (default 1920x1080). The window is the
  Screen: layers are placed in it as on the Mac's output window.
- `--local`: no master, play from 0 on this PC's clock (to check the picture).
- On the Mac master, add this PC's address with `--to` (unicast), or rely on broadcast.
- Double-click: full screen. Esc: back to a window. I: hide/show the status.
- Log: `follow-log.csv` in the folder it was started from, one line per second
  (`wall,host,offset_ms,rtt_ms,err_ms,max_abs_err_ms,resyncs,loops,epoch,playing,seat,clips`, as iOS).
- Only one follower per PC can listen on UDP 47800: close `follow.exe` first.
- First run: Windows Firewall asks to allow the app; press Allow (private networks). If it was
  cancelled, the Block rule is tied to the exe's path; copying the exe to another folder (e.g.
  `dist\`, ignored by git) asks again.
- `SYNCPLAYER_DEBUG=1` (environment) writes why each clip re-started to `win-player-debug.txt`.
- Without beacons the last schedule is followed for 5 s (beacons can pause over a VPN), then it waits.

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

## Control window (stage 1)
S shows / hides it (it opens at start, except with `--fullscreen`, `--exhibit` or `--no-control`);
closing it only hides it. Laid out as the Mac's (`Sources/SyncPlayer/ControlView.swift`), drawn with
egui on the same GPU device; it presents without waiting for the display so the picture is not held up.
- Works: seat menu, status headline, master switch, open show (folder button or Ctrl+O; the movies are
  read on another thread, so playback and the master's beacons go on), go to start / ±5 s / play-stop,
  typing the position and the loop length (as the Mac: digits read from the right), the slider,
  Loop Together, Screens / Layers / Footage lists (view only), Status, hiding the columns,
  light / dark and Japanese / English (Setup tab), the preview.
- Lists: the column names sort what is shown only (as Mac v0.3.8; the front and back don't change).
  The chosen layer or movie shows a still, a Size slider (30-100 %) and what the file is.
- Editing: show / hide, add, delete, duplicate and reorder (buttons or drag) layers; double-click renames
  a layer or Screen (Esc keeps the old name); change a layer's
  clip; opacity, X / Y, scale, rotation (drag or type); add, replace and remove (two presses) clips.
- Corner pin and mesh as the Mac's (E / W keys; drag the points on the Screen window or in the
  preview; Tab; arrows 1 px, shift 10 px; Esc ends; 0 resets; + - size, [ ] turn). Crop, feather, mask
  (choose, remove, invert) and the Screen's edge blend are numbers in Properties.
- Not yet: sound, collect files, Guide, more than one Screen, tiling, picking
  several rows, seats (add, delete, rename), asking before
  a layer is deleted (undo instead).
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

## Master (this PC leads)
```
win-player <show.syncshow> --master [--to 192.168.1.20,100.64.0.5]
```
or press M in the window (M again steps down). As on the Mac (`Roles.swift` Master): beacon every
0.2 s to the subnet (255.255.255.255), this PC and each `--to`; clock pings answered on their own
thread; the newest master wins (a newer one makes this PC step down and follow it, without stopping
the picture); the common loop is the show's `loopLength`, else the longest clip any follower reports
(when `loopTogether`). Keys: space play/stop, ← → one frame (shift: 1 s), ↑ or R to the start.
The window lists the followers heard (name, seat, error). Shows are still edited on the Mac.
`--no-broadcast` (tests) sends the beacon only to this PC and `--to`, leaving other masters alone.

## Exhibitions (switch on, and it plays)
- Started without a show, it opens the show opened last time, with the seat chosen last time for
  that show (kept in `%APPDATA%\SyncPlayer\win-player.json`). It follows a master as usual.
- `--exhibit`: full screen, no status, no mouse pointer (I shows the status). `--fullscreen` alone
  only starts full screen.
- To start it when Windows starts, put a shortcut in the Startup folder (`shell:startup`) whose
  target is `win-player.exe --exhibit` (ffmpeg on PATH or next to the exe).
