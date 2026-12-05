# 同期の測定用素材 / Sync measurement clip

[日本語](#日本語) | [English](#english)

## 日本語

全機器のずれを、目と耳で測るための素材です。黒い画面で、一定の間隔（既定 1 秒）で全面が白の 1 コマが出て、同じコマに 1 kHz・約 20 ms の「ポン」が鳴ります。素材そのものはリポジトリに入れず、スクリプトで作ります。

### 作り方
ffmpeg が要ります。

```
python3 tools/make-sync-test.py --fps 30 --interval 1.0 --seconds 60 --out sync-test.mov
```

- `--fps` は 24 / 25 / 30 / 50 / 60。展示の映像と同じ値にします。`--interval` × fps は整数のコマ数にします。
- `.mov` は音が PCM（遅れなし）。`.mp4` は AAC で、先頭に約 20 ms の遅れが付きます（音のずれを測るときは `.mov`）。
- 画面の左上に何回目かの数字が出ます（`drawtext` が無い ffmpeg では出ません。`--no-text` でも消せます）。

### 使い方
1. 全機器（Mac・Windows・箱・iPad）で同じ素材を、同じ Show で再生する。
2. 全部の画面が 1 つのカメラに入るように並べ、スマホのスローモーション（120 fps 以上）で撮る。
3. 白くなる瞬間のコマを機器ごとに数え、いちばん早い機器との差をコマ数で読む。ずれ（ms）= コマ数 ×（1000 ÷ 撮影の fps）。
4. 音のずれは、動画の音の波形（編集ソフトの表示）で「ポン」の頭の位置を比べる。耳だけで比べるときは、スピーカーの距離で約 3 ms/m の遅れが出るので、距離をそろえる。

### 注意
- 表示機器の遅れ（モニターの内部処理）も測定に入る。機器のずれだけを見たいときは同じモニターで比べる。
- 白いコマは 1 コマだけ。再生の飛びがあると「白が出ない」ことで分かる。

## English

A clip for measuring the offset between devices by eye and ear. A black picture; every interval (default 1 s) one full-white frame appears, and a 1 kHz, ~20 ms beep sounds on that same frame. The clip itself is not in the repository; the script makes it.

### Making it
Needs ffmpeg.

```
python3 tools/make-sync-test.py --fps 30 --interval 1.0 --seconds 60 --out sync-test.mov
```

- `--fps` is 24 / 25 / 30 / 50 / 60; use the same value as your show. `--interval` × fps must be a whole number of frames.
- `.mov` has PCM audio (no delay). `.mp4` has AAC, which adds about 20 ms of priming delay (use `.mov` to measure sound).
- The pop count is drawn at the top left (not when ffmpeg lacks `drawtext`; `--no-text` also hides it).

### Using it
1. Play the same clip in the same Show on every device (Mac, Windows, box, iPad).
2. Put all screens in one camera view and film in phone slow-motion (120 fps or more).
3. Count the frames at the white flash for each device and read the gap to the earliest one. Offset (ms) = frames × (1000 ÷ filming fps).
4. For sound, compare where each beep starts in the audio waveform of the video. By ear alone, keep every speaker the same distance away: sound adds about 3 ms per metre.

### Caveats
- A display's own processing delay is included. Compare on the same model of monitor to see only the playback offset.
- Only one frame is white, so a skipped frame shows up as a missing flash.
