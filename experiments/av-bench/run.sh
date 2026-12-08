#!/bin/bash
# Decode / startup / seam benchmark: AVFoundation vs ffmpeg(+VideoToolbox) on pipes. Needs macOS, ffmpeg, swift, cargo.
# 復号・起動・継ぎ目の測定: AVFoundation と ffmpeg(+VideoToolbox)のパイプ受けを比べる。
# usage: run.sh [outdir] [W H FPS SECONDS]
set -u
cd "$(dirname "$0")"
OUT=${1:-results}; W=${2:-3840}; H=${3:-2160}; FPS=${4:-60}; SEC=${5:-5}
mkdir -p "$OUT/clips"; : > "$OUT/results.jsonl"
SRC="testsrc2=size=${W}x${H}:rate=${FPS}:duration=${SEC},noise=alls=20:allf=t"
mk() { n=$1; shift; [ -f "$OUT/clips/$n" ] || ffmpeg -v error -y -f lavfi -i "$SRC" -pix_fmt yuv420p "$@" "$OUT/clips/$n" || echo "make failed: $n" >&2; }
mk h264.mov -c:v libx264 -preset ultrafast -b:v 40M -maxrate 40M -bufsize 40M
mk hevc.mov -c:v libx265 -preset ultrafast -b:v 30M -tag:v hvc1 -x265-params log-level=error
mk prores.mov -c:v prores_ks -profile:v 2 -pix_fmt yuv422p10le
(swift build -c release --package-path swift 2>&1 | tail -3) || true
(cargo build --release --manifest-path rust/Cargo.toml 2>&1 | tail -3) || true
AVF=swift/.build/release/avf-bench; FFB=rust/target/release/ff-bench
for c in h264 hevc prores; do
  f="$OUT/clips/$c.mov"; [ -f "$f" ] || continue
  echo "== $c"
  { /usr/bin/time -l "$AVF" "$f" 2>"$OUT/$c.avf.time"; } | tee -a "$OUT/results.jsonl"
  for hw in videotoolbox none; do for pix in nv12 rgba; do
    { /usr/bin/time -l "$FFB" "$f" "$W" "$H" --hw $hw --pix $pix 2>"$OUT/$c.ff-$hw-$pix.time"; } | tee -a "$OUT/results.jsonl"
  done; done
done
ffmpeg -hwaccels 2>&1 | tee "$OUT/hwaccels.txt"; sysctl -n machdep.cpu.brand_string hw.model 2>&1 | tee "$OUT/machine.txt"
