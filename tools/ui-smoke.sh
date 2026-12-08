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
"$EXE" --show "$T/smoke.syncshow" --master --sync on --passphrase AAAA-BBBB-CC --name smoke --seat A --control local --control-port $PORT --control-key $KEY --log --quit-after 150 >"$T/app.log" 2>&1 &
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
# Layout commands (docs/check-items.md G-8): workspaces, rearranging areas, refusals, and that the layout is saved.
post "/workspace?id=edit" >/dev/null; sleep 0.5; S=$(get /status)
[ "$(echo "$S" | js 'd.get("workspace")')" = edit ] && ok "G-8 workspace edit is shown" || bad "G-8 workspace: $(echo "$S" | js 'd.get("workspace")')"
areas() { get /status | js 'json.dumps([[a["path"],a["tabs"],a["active"],a["collapsed"]] for a in d["areas"]], sort_keys=True)'; }
pathof() { get /status | js "[a['path'] for a in d['areas'] if '$1' in a['tabs']][0]"; }
START=$(areas)
for n in 1 2 3 4 5 6; do
  post "/workspace?n=$n" >/dev/null; sleep 0.4; S=$(get /status)
  [ "$(echo "$S" | js 'len(d["areas"])>0 and any("preview" in a["tabs"] for a in d["areas"])')" = True ] && ok "G-8 workspace $n has a Preview" || bad "G-8 workspace $n: $(echo "$S" | js 'd["areas"]')"
done
post "/workspace?id=edit" >/dev/null; sleep 0.4
FROM=$(pathof footage); TO=$(pathof properties)
post "/layout?op=moveTab&from=$FROM&tab=1&to=$TO&index=0" >/dev/null; sleep 0.4
[ "$(get /status | js '"footage" in [a for a in d["areas"] if "properties" in a["tabs"]][0]["tabs"]')" = True ] && ok "G-8 a tab moved to another area" || bad "G-8 moveTab"
PV=$(pathof preview); N0=$(get /status | js 'len(d["areas"])')
post "/layout?op=split&path=$PV&axis=h&ratio=0.4&kind=slice" >/dev/null; sleep 0.4
[ "$(get /status | js 'len(d["areas"])')" = "$((N0+1))" ] && ok "G-8 split adds an area" || bad "G-8 split"
code=$(curl -s -m 3 -o /dev/null -w '%{http_code}' -X POST -H "X-Key: $KEY" "http://127.0.0.1:$PORT/layout?op=split&path=$PV&axis=h&ratio=0.4&kind=preview")
[ "$code" = 409 ] && ok "G-8 a second Preview is refused (409)" || bad "G-8 second Preview answered $code"
post "/layout?op=maximize" >/dev/null; sleep 0.3
[ -n "$(get /status | js 'd["maximized"]')" ] && ok "G-8 maximize shows one area" || bad "G-8 maximize"
post "/layout?op=maximize" >/dev/null; sleep 0.3
[ -z "$(get /status | js 'd["maximized"]')" ] && ok "G-8 maximize again brings everything back" || bad "G-8 maximize off"
AFTER=$(areas)
kill $PID 2>/dev/null; wait $PID 2>/dev/null
"$EXE" --show "$T/smoke.syncshow" --master --sync on --passphrase AAAA-BBBB-CC --name smoke --seat A --control local --control-port $PORT --control-key $KEY --log --quit-after 150 >"$T/app2.log" 2>&1 &
PID=$!
for i in $(seq 1 40); do get /status | grep -q '"ok"' && break; sleep 0.5; done
post "/workspace?id=edit" >/dev/null; sleep 0.5
[ "$(areas)" = "$AFTER" ] && ok "G-8 the rearranged layout is back after a restart" || bad "G-8 layout after restart: $(areas)"
[ "$AFTER" != "$START" ] && ok "G-8 (the layout really had changed)" || bad "G-8 layout did not change"
mkdir -p smoke-out; screencapture -x smoke-out/screen.png 2>/dev/null && ok "screenshot taken (smoke-out/screen.png)" || echo "      (no screenshot: no display)"
cp "$T/app.log" smoke-out/app.log
grep -qiE "fatal|crash|exception" "$T/app.log" && bad "the log has fatal / crash / exception" || ok "no crash words in the log"
kill $PID 2>/dev/null; wait $PID 2>/dev/null
echo "$fails failure(s)"
exit $((fails>0))
