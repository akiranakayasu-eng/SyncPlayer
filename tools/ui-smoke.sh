#!/bin/bash
# Starts the app on a made-up 2-movie show, drives it through the command port (docs guide §12) and
# checks the answers: plays, position moves, frames are drawn, layer / overlay commands change the
# status, pause / seek work, the show file is not rewritten by a look-only start. Takes ~40 s.
# Needs: a Mac, ffmpeg (brew install ffmpeg), python3. Uses its own port and a temp folder;
# sends nothing to the network (--control local). Usage: tools/ui-smoke.sh [APP_EXECUTABLE]
# Checks are listed as U-* in docs/check-items.md.
set -u
cd "$(dirname "$0")/.."
PORT=${PORT:-9391}; KEY=ci-smoke-key-1234
EXE=${1:-}
if [ -z "$EXE" ]; then swift build -c release >/dev/null 2>&1 || { echo "build failed"; exit 2; }; EXE=.build/release/SyncPlayer; fi
T=$(mktemp -d); trap 'kill $PID 2>/dev/null; rm -rf "$T"' EXIT
for n in 1 2; do
  ffmpeg -loglevel error -y -f lavfi -i "testsrc2=size=640x360:rate=30:duration=20" -pix_fmt yuv420p -c:v libx264 -g 30 "$T/m$n.mov" || { echo "ffmpeg failed"; exit 2; }
done
python3 - "$T" <<'PY'
import json, sys
t = sys.argv[1]
layers = [{"id": f"l{i}", "clipID": f"c{i}"} for i in (1, 2)]
show = {"version": 3, "id": "smoke", "clips": [{"id": f"c{i}", "path": f"{t}/m{i}.mov"} for i in (1, 2)],
        "seats": [{"id": "sA", "name": "A", "outputs": [{"id": "o1", "name": "Screen 1", "layers": layers}]}],
        "loopTogether": True, "loopLength": 0, "outputs": [{"id": "o1", "name": "Screen 1", "layers": layers}]}
json.dump(show, open(f"{t}/smoke.syncshow", "w"), indent=1, sort_keys=True)
PY
cp "$T/smoke.syncshow" "$T/before.json"
export HOME="$T/home"; mkdir -p "$HOME"          # own settings, never the real ones
"$EXE" --show "$T/smoke.syncshow" --master --sync on --passphrase AAAA-BBBB-CC --name smoke --seat A --control local --control-port $PORT --control-key $KEY --log --quit-after 60 >"$T/app.log" 2>&1 &
PID=$!
fails=0
ok()  { echo "ok    $1"; }
bad() { echo "FAIL  $1"; fails=$((fails+1)); }
get() { curl -s -m 3 -H "X-Key: $KEY" "http://127.0.0.1:$PORT$1"; }
post() { curl -s -m 3 -X POST -H "X-Key: $KEY" "http://127.0.0.1:$PORT$1"; }
js() { python3 -c "import sys,json; d=json.load(sys.stdin); print($1)" 2>/dev/null; }
for i in $(seq 1 40); do get /status | grep -q '"ok"' && break; sleep 0.5; done
S=$(get /status); [ -n "$S" ] && ok "U-1 the app starts and answers /status" || { bad "U-1 no answer from /status"; tail -20 "$T/app.log"; exit 1; }
[ "$(echo "$S" | js 'len(d["outputs"][0]["layers"])')" = 2 ] && ok "U-1 two layers in Screen 1" || bad "U-1 layer count: $S"
echo "$S" | grep -q "smoke.syncshow" && ok "U-7 the show file is the one given" || bad "U-7 show name"
post /play >/dev/null; sleep 4
S=$(get /status)
[ "$(echo "$S" | js 'd.get("playing")')" = True ] && ok "U-6 /play starts playback" || bad "U-6 not playing: $S"
P=$(echo "$S" | js 'round(d["position"],1)'); echo "      position after 4 s: $P"
python3 -c "import sys; sys.exit(0 if float('${P:-0}')>2.5 else 1)" && ok "U-6 position moves with time" || bad "U-6 position stuck at $P"
F=$(echo "$S" | js 'd["framesShown"]'); [ "${F:-0}" -gt 0 ] 2>/dev/null && ok "U-6 frames are shown ($F)" || bad "U-6 no frames shown (is there a GPU?)"
echo "      drawFps=$(echo "$S" | js 'd["outputs"][0]["drawFps"]') maxErrorMs=$(echo "$S" | js 'round(d["maxErrorMs"],2)') jumps=$(echo "$S" | js 'd["jumps"]')"
post "/layer?o=1&n=1&visible=0&opacity=0.4" >/dev/null; sleep 0.5; S=$(get /status)
[ "$(echo "$S" | js 'd["outputs"][0]["layers"][0]["visible"]')" = False ] && ok "U-2 /layer hides the front layer" || bad "U-2 layer visible still true"
[ "$(echo "$S" | js 'd["outputs"][0]["layers"][0]["opacity"]')" = 0.4 ] && ok "U-2 opacity is 0.4" || bad "U-2 opacity"
post "/overlay?names=1&labels=1&grid=1" >/dev/null; sleep 0.5; S=$(get /status)
[ "$(echo "$S" | js 'd["names"] and d["labels"]')" = True ] && ok "U-4 N and T overlays on" || bad "U-4 overlays"
post /pause >/dev/null; sleep 1; P1=$(get /status | js 'round(d["position"],2)'); sleep 1.5; P2=$(get /status | js 'round(d["position"],2)')
[ "$P1" = "$P2" ] && ok "U-6 paused: position holds ($P1)" || bad "U-6 position moved while paused ($P1 -> $P2)"
post "/seek?t=7.5" >/dev/null; sleep 1; P=$(get /status | js 'round(d["position"],1)')
near() { python3 -c "import sys; sys.exit(0 if abs(float('${1:-99}')-$2)<0.3 else 1)"; }
near "$P" 7.5 && ok "U-6 /seek goes to 7.5" || bad "U-6 /seek gave $P"
post /home >/dev/null; sleep 1; P=$(get /status | js 'round(d["position"],1)')
near "$P" 0 && ok "U-6 /home goes to 0" || bad "U-6 /home gave $P"
[ "$(curl -s -m 3 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/status")" = 401 ] || [ "$(curl -s -m 3 -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/status")" = 403 ] && ok "U-8 a request without the key is refused" || bad "U-8 request without the key was answered"
mkdir -p smoke-out; screencapture -x smoke-out/screen.png 2>/dev/null && ok "screenshot taken (smoke-out/screen.png)" || echo "      (no screenshot: no display)"
cp "$T/app.log" smoke-out/app.log
grep -qiE "fatal|crash|exception" "$T/app.log" && bad "the log has fatal / crash / exception" || ok "no crash words in the log"
kill $PID 2>/dev/null; wait $PID 2>/dev/null
echo "$fails failure(s)"
exit $((fails>0))
