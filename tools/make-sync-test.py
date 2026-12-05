#!/usr/bin/env python3
"""Make a clip for measuring sync error between devices.
同期のずれを測るための素材を作る。

Black picture; every INTERVAL seconds one full-white frame and, on the same
frame, a 1 kHz beep of about 20 ms. Play it on all devices at once and film
them together. See docs/sync-measure.md.

  python3 tools/make-sync-test.py --fps 30 --interval 1.0 --seconds 60 --out sync-test.mov

Needs ffmpeg. Standard library only.
"""
import argparse
import shutil
import subprocess
import sys

BEEP_SECONDS = 0.02
BEEP_HZ = 1000
RATE = 48000


def build_command(fps, interval, seconds, size, out, text):
    """Return the ffmpeg argument list (pure; used by the tests)."""
    every = interval * fps
    if abs(every - round(every)) > 1e-6 or round(every) < 1:
        raise ValueError("interval x fps must be a whole number of frames")
    every = int(round(every))
    w, h = size
    vf = f"drawbox=x=0:y=0:w=iw:h=ih:color=white:t=fill:enable='lt(mod(n,{every}),1)'"
    if text:
        vf += (f",drawtext=text='%{{eif\\:n/{every}\\:d}}':x=16:y=16:"
               f"fontsize={max(h // 20, 12)}:fontcolor=gray")
    audio = (f"aevalsrc='sin(2*PI*{BEEP_HZ}*t)*lt(mod(t,{interval}),{BEEP_SECONDS})':"
             f"s={RATE}:d={seconds}")
    acodec = ["-c:a", "aac", "-b:a", "192k"] if out.lower().endswith(".mp4") else ["-c:a", "pcm_s16le"]
    return ["ffmpeg", "-y", "-loglevel", "error",
            "-f", "lavfi", "-i", f"color=c=black:s={w}x{h}:r={fps}:d={seconds}",
            "-f", "lavfi", "-i", audio,
            "-vf", vf, "-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", str(int(fps)),
            "-preset", "fast", "-crf", "18", *acodec, "-shortest", out]


def has_drawtext():
    r = subprocess.run(["ffmpeg", "-hide_banner", "-filters"], capture_output=True, text=True)
    return " drawtext " in r.stdout


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--fps", type=int, default=30, choices=(24, 25, 30, 50, 60))
    p.add_argument("--interval", type=float, default=1.0, help="seconds between pops (x fps must be whole)")
    p.add_argument("--seconds", type=float, default=60)
    p.add_argument("--size", default="1920x1080")
    p.add_argument("--out", default="sync-test.mov", help=".mov = PCM audio, .mp4 = AAC (adds a start delay)")
    p.add_argument("--no-text", action="store_true", help="do not draw the pop count")
    a = p.parse_args(argv)
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg not found / ffmpeg が見つかりません")
    w, h = (int(v) for v in a.size.lower().split("x"))
    text = not a.no_text and has_drawtext()
    if not a.no_text and not text:
        print("drawtext unavailable: no pop count on screen / drawtext が無いので数字は出しません", file=sys.stderr)
    cmd = build_command(a.fps, a.interval, a.seconds, (w, h), a.out, text)
    subprocess.run(cmd, check=True)
    print(a.out)


if __name__ == "__main__":
    main()
