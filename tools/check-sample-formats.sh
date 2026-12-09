#!/bin/sh
# Every sample movie must be H.264 (or HEVC) in 4:2:0 8-bit: older Intel Macs (hardware decoder),
# the Pi box and Windows cannot play 4:4:4 / 10-bit (runway06-10 were 4:4:4 until 2026-12-09).
# サンプル映像はすべて 4:2:0・8 ビットの H.264 にする（古い Intel Mac などは 4:4:4 を再生できない）。
cd "$(dirname "$0")/../samples" || exit 1
bad=0
for f in *.mp4 *.mov; do
  [ -e "$f" ] || continue
  v=$(ffprobe -v error -select_streams v:0 -show_entries stream=codec_name,pix_fmt -of csv=p=0 "$f")
  case "$v" in
    h264,yuv420p|hevc,yuv420p) ;;
    *) echo "NG: samples/$f is '$v' (want h264,yuv420p)"; bad=1 ;;
  esac
done
[ $bad = 0 ] && echo "all sample movies are 4:2:0 8-bit"
exit $bad
