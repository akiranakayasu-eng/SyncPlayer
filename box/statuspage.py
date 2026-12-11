"""SyncBox status page: a read-only web page about the running box, for a browser on the LAN.

    http://box-1.local:8047/

GET only; nothing on it changes the player. There is no password, so anyone on the same network
can see the status and (unless turned off) the picture. Use it on a closed show network.

A problem here must never stop playback: every reading is allowed to fail on its own.
"""

from __future__ import annotations

import collections
import json
import os
import shutil
import socket
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Callable, Optional

HISTORY = 180          # seconds of offset history kept for the graph
FRAME_INTERVAL = 3.0   # at most one new picture in this many seconds
SYSTEM_INTERVAL = 5.0  # temperature, power and disk are read this often at most

THROTTLE_BITS = {      # vcgencmd get_throttled
    0: "電圧不足（いま）", 1: "周波数を制限中（いま）", 2: "速度を落としている（いま）", 3: "温度の制限（いま）",
    16: "電圧不足があった", 17: "周波数の制限があった", 18: "速度低下があった", 19: "温度の制限があった",
}


def throttle_notes(value: int) -> list[str]:
    return [text for bit, text in THROTTLE_BITS.items() if value & (1 << bit)]


class SystemInfo:
    """Temperature, power flags, free space and uptime of the box (None where unreadable)."""

    def __init__(self, path: str = "/") -> None:
        self.path = path
        self.lock = threading.Lock()
        self.at = -1e9
        self.value: dict = {}

    def read(self) -> dict:
        with self.lock:
            if time.monotonic() - self.at >= SYSTEM_INTERVAL:
                self.value = {"temp": self._temp(), "power": self._power(),
                              "diskFreeGB": self._disk(), "uptime": self._uptime()}
                self.at = time.monotonic()
            return dict(self.value)

    @staticmethod
    def _temp() -> Optional[float]:
        try:
            with open("/sys/class/thermal/thermal_zone0/temp") as f:
                return int(f.read()) / 1000.0
        except (OSError, ValueError):
            return None

    @staticmethod
    def _power() -> Optional[list]:
        try:
            out = subprocess.run(["vcgencmd", "get_throttled"], capture_output=True, text=True,
                                 timeout=2).stdout
            return throttle_notes(int(out.strip().split("=")[1], 16))
        except (OSError, ValueError, IndexError, subprocess.SubprocessError):
            return None

    def _disk(self) -> Optional[float]:
        try:
            return shutil.disk_usage(self.path).free / 1e9
        except OSError:
            return None

    @staticmethod
    def _uptime() -> Optional[float]:
        try:
            with open("/proc/uptime") as f:
                return float(f.read().split()[0])
        except (OSError, ValueError, IndexError):
            return None


class Frames:
    """The newest picture of the movie. `grab(path)` writes a JPEG and returns True; it is called
    only while somebody is looking, and not more often than FRAME_INTERVAL."""

    def __init__(self, grab: Callable[[str], bool], directory: str,
                 interval: float = FRAME_INTERVAL) -> None:
        self.grab = grab
        self.path = os.path.join(directory, "frame.jpg")
        self.interval = interval
        self.lock = threading.Lock()
        self.at = -1e9
        self.data: Optional[bytes] = None

    def get(self) -> Optional[bytes]:
        with self.lock:
            if time.monotonic() - self.at >= self.interval:
                self.at = time.monotonic()
                self.data = None
                try:
                    if self.grab(self.path):
                        with open(self.path, "rb") as f:
                            self.data = f.read()
                except Exception:
                    self.data = None
            return self.data


class _Server(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def handle_error(self, request, client_address) -> None:
        pass   # a browser that went away is not worth a line in the box's log


class _DualStack(_Server):
    """IPv6 and IPv4 on one socket: a box cabled straight to a Mac may only have IPv6."""

    address_family = socket.AF_INET6

    def server_bind(self) -> None:
        try:
            self.socket.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 0)
        except OSError:
            pass
        super().server_bind()


class StatusServer:
    def __init__(self, port: int, status: Callable[[], dict], frames: Optional[Frames] = None,
                 sample: Optional[Callable[[], Optional[float]]] = None) -> None:
        self.status = status
        self.frames = frames
        self.sample = sample
        self.history: collections.deque = collections.deque(maxlen=HISTORY)
        self.stopping = threading.Event()
        handler = self._handler()
        try:
            self.httpd = _DualStack(("::", port), handler)
        except OSError as first:
            try:
                self.httpd = _Server(("0.0.0.0", port), handler)
            except OSError:
                raise first
        self.port = self.httpd.server_address[1]
        threading.Thread(target=self.httpd.serve_forever, daemon=True, name="status-web").start()
        if sample is not None:
            threading.Thread(target=self._sample_loop, daemon=True, name="status-history").start()

    def _sample_loop(self) -> None:
        while not self.stopping.wait(1.0):
            try:
                v = self.sample()
            except Exception:
                v = None
            self.history.append(None if v is None else round(v, 2))

    def stop(self) -> None:
        self.stopping.set()
        self.httpd.shutdown()
        self.httpd.server_close()

    def _handler(server):
        class Handler(BaseHTTPRequestHandler):
            timeout = 10
            server_version = "SyncBox"
            sys_version = ""

            def log_message(self, *args) -> None:
                pass

            def _send(self, code: int, kind: str, body: bytes) -> None:
                self.send_response(code)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.send_header("X-Content-Type-Options", "nosniff")
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self) -> None:
                path = self.path.split("?", 1)[0]
                if path == "/":
                    self._send(200, "text/html; charset=utf-8", PAGE.encode())
                elif path == "/status.json":
                    try:
                        d = server.status()
                        d["history"] = list(server.history)
                        d["frames"] = server.frames is not None
                        body = json.dumps(d, ensure_ascii=False).encode()
                    except Exception as e:
                        self._send(500, "text/plain; charset=utf-8", str(e).encode())
                        return
                    self._send(200, "application/json; charset=utf-8", body)
                elif path == "/frame.jpg" and server.frames is not None:
                    data = server.frames.get()
                    if data:
                        self._send(200, "image/jpeg", data)
                    else:
                        self._send(503, "text/plain; charset=utf-8", "no picture".encode())
                else:
                    self._send(404, "text/plain; charset=utf-8", b"not found")

        return Handler


# Everything is in this one page (a show network has no internet). Names and file names come from
# the network, so they are only ever put in with textContent.
PAGE = """<!doctype html>
<html lang="ja"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>SyncBox の状態</title>
<style>
:root{color-scheme:light dark;--bg:#f4f5f7;--card:#fff;--fg:#17202a;--sub:#5c6773;--line:#dde1e6}
@media (prefers-color-scheme:dark){:root{--bg:#111418;--card:#1b2026;--fg:#e8ecf0;--sub:#9aa5b1;--line:#2c333b}}
body{margin:0;padding:16px;background:var(--bg);color:var(--fg);font:15px/1.5 -apple-system,system-ui,sans-serif}
main{max-width:860px;margin:auto;display:grid;gap:12px}
.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:14px}
h1{font-size:18px;margin:0}h2{font-size:13px;margin:0 0 8px;color:var(--sub)}
#state{display:inline-block;padding:4px 12px;border-radius:99px;color:#fff;font-weight:600;background:#6b7280}
#state.ok{background:#16794a}#state.warn{background:#b45309}#state.bad{background:#b91c1c}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px}
.k{font-size:12px;color:var(--sub)}.v{font-size:19px;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
canvas{width:100%;height:150px;display:block}
img{max-width:100%;border-radius:6px;background:#000;display:block}
.note{font-size:12px;color:var(--sub);margin:8px 0 0}
table{width:100%;border-collapse:collapse}th{font-size:12px;font-weight:400;color:var(--sub);text-align:left}
td,th{padding:4px 8px 4px 0;border-bottom:1px solid var(--line);overflow-wrap:anywhere}
</style></head><body><main>
<div class="card"><h1 id="name">SyncBox</h1><p id="ver" style="margin:4px 0 0;font-size:12px;color:#888"></p><p style="margin:8px 0 0"><span id="state">読み込み中</span></p></div>
<div class="card"><h2>同期</h2><div class="grid" id="sync"></div></div>
<div class="card"><h2>ずれ（ならした値、ms）の直近 3 分</h2><canvas id="graph" width="1600" height="300"></canvas>
<p class="note">緑の帯は ±4 ms（SyncBox が速さで直し始める幅）。数字は SyncBox が測った値で、画面に出た時刻そのものではありません。</p></div>
<div class="card" id="picture" hidden><h2>映像のコマ</h2>
<label><input type="checkbox" id="show"> 数秒ごとに表示する</label>
<img id="frame" alt="再生中のコマ" hidden>
<p class="note" id="framenote">Pi が解いたコマです。HDMI に出ている画面そのものではありません。表示中は Pi の仕事が少し増えます。</p></div>
<div class="card" id="footagecard" hidden><h2>素材</h2><div class="grid" id="footage"></div></div>
<div class="card"><h2>再生と本体</h2><div class="grid" id="box"></div></div>
<div class="card" id="lancard" hidden><h2>同じ LAN の機器（Bonjour）</h2>
<table id="lan"><thead><tr><th>名前</th><th>OS</th><th>版</th><th>Seat</th><th>Screen 数</th><th>番地</th></tr></thead><tbody></tbody></table>
<p class="note" id="lannote"></p></div>
</main><script>
const $ = id => document.getElementById(id);
function fill(el, rows){
  el.replaceChildren(...rows.map(([k, v]) => {
    const d = document.createElement('div'), a = document.createElement('div'), b = document.createElement('div');
    a.className = 'k'; a.textContent = k; b.className = 'v'; b.textContent = v; d.append(a, b); return d;
  }));
}
const num = (v, n, unit) => (v === null || v === undefined) ? '—' : v.toFixed(n) + unit;
const text = v => (v === null || v === undefined || v === '') ? '—' : String(v);
function state(s){
  if (!s.mpvAlive) return ['bad', 'mpv が止まっています'];
  if (s.role === 'follower' && !s.masterAlive) return ['warn', s.masterName ? 'マスターの知らせが止まっています' : 'マスターを待っています'];
  if (s.role === 'follower' && !s.clockReady) return ['warn', '時計を合わせています'];
  if (!s.playing) return ['', '停止中'];
  if (s.holding) return ['ok', '最後のコマで待っています'];
  if (Math.abs(s.meanMs) > 20) return ['warn', '再生中（ずれが大きい）'];
  return ['ok', '再生中'];
}
function graph(h){
  const c = $('graph'), g = c.getContext('2d'), W = c.width, H = c.height;
  const top = Math.max(20, ...h.filter(v => v !== null).map(Math.abs));
  const y = v => H / 2 - v / top * (H / 2 - 24);
  const sub = getComputedStyle(document.body).getPropertyValue('--sub');
  g.clearRect(0, 0, W, H);
  g.fillStyle = 'rgba(22,121,74,.18)'; g.fillRect(0, y(4), W, y(-4) - y(4));
  g.fillStyle = sub; g.fillRect(0, H / 2, W, 1);
  g.font = '22px system-ui'; g.fillText('+' + top.toFixed(0), 6, 22); g.fillText('-' + top.toFixed(0), 6, H - 6);
  g.strokeStyle = '#2563eb'; g.lineWidth = 3; g.beginPath();
  let pen = false;
  h.forEach((v, i) => {
    if (v === null) { pen = false; return; }
    const x = W - (h.length - 1 - i) * (W / 179);
    pen ? g.lineTo(x, y(v)) : g.moveTo(x, y(v)); pen = true;
  });
  g.stroke();
}
function lan(b){
  const machines = (b && b.machines) || [];
  $('lancard').hidden = !b || (machines.length === 0 && b.available);
  $('lan').hidden = machines.length === 0;
  $('lannote').textContent = b && !b.available ? 'Bonjour 未対応（' + text(b.reason) + '）。iPhone・iPad は一覧に出ません。' : '';
  $('lan').tBodies[0].replaceChildren(...machines.map(m => {
    const tr = document.createElement('tr');
    for (const v of [m.name, m.os, m.ver, m.seat, m.screens, m.address]) {
      const td = document.createElement('td'); td.textContent = text(v); tr.append(td);
    }
    return tr;
  }));
}
async function update(){
  try {
    const r = await fetch('status.json', {signal: AbortSignal.timeout(4000)});
    if (!r.ok) throw new Error(r.status);
    const s = await r.json();
    $('name').textContent = 'SyncBox ' + s.name; $('ver').textContent = s.version ? 'v' + s.version : ''; document.title = s.name + ' の状態';
    const [cls, label] = state(s); $('state').className = cls; $('state').textContent = label;
    const follower = s.role === 'follower';
    fill($('sync'), [
      ['役', follower ? 'フォロワー' : 'マスター'],
      ...(follower ? [['マスター', text(s.masterName)], ['マスターの番地', text(s.masterAddress)]] : []),
      ['ずれ（ならした値）', num(s.meanMs, 1, ' ms')], ['ずれ（いまの値）', num(s.errorMs, 1, ' ms')],
      ['速さの直し', num(s.speed, 4, ' 倍')], ['頭出しのやり直し', text(s.restarts)],
      ...(follower ? [['通信の往復', num(s.rttMs, 2, ' ms')]] : []),
    ]);
    fill($('box'), [
      ['映像', text(s.movie)],
      ...(follower && s.masterFile ? [['マスターの映像', s.masterFile]] : []),
      ['再生位置', num(s.position, 1, ' 秒') + ' / ' + num(s.loop, 1, ' 秒')],
      ['映像の解き方', text(s.hwdec)], ['映像の出力', text(s.videoOutput)],
      ['コマ落ち（出力）', text(s.dropped)], ['コマ落ち（解く側）', text(s.decoderDropped)],
      ['温度', num(s.temp, 1, ' ℃')],
      ['電源と温度の注意', s.power === null ? '—' : (s.power.length ? s.power.join('、') : 'なし')],
      ['空き容量', num(s.diskFreeGB, 1, ' GB')],
      ['起動してから', s.uptime === null ? '—' : Math.floor(s.uptime / 3600) + ' 時間 ' + Math.floor(s.uptime % 3600 / 60) + ' 分'],
    ]);
    const fc = s.footage;
    $('footagecard').hidden = !fc;
    if (fc) {
      const rows = [];
      if (fc.sharing) rows.push(['配っている素材', fc.sharing.n + ' 個（番号 ' + fc.sharing.port + '）'], ['送った量', fc.sharing.sentMB + ' MB']);
      const words = {ok: '最新', fetching: '取得中', waiting: '待機', missing: '親機の一覧にない', nospace: '容量不足', corrupt: '壊れていた（やり直す）', failed: '取得できなかった（やり直す）'};
      for (const [name, f] of Object.entries(fc.files || {})) {
        const pct = f.total ? Math.floor(100 * (f.done || 0) / f.total) : 0;
        rows.push([name, (words[f.state] || f.state) + (f.state === 'fetching' ? ' ' + pct + '%' + (f.speed ? '（' + (f.speed / 1e6).toFixed(1) + ' MB/s）' : '') : '')]);
      }
      fill($('footage'), rows);
    }
    lan(s.bonjour);
    graph(s.history || []);
    $('picture').hidden = !s.frames;
  } catch (e) {
    $('state').className = 'bad'; $('state').textContent = '箱につながりません';
  }
  setTimeout(update, 1000);
}
let loading = false;
function nextFrame(){
  const on = $('show').checked && !document.hidden;
  if (!$('show').checked) $('frame').hidden = true;
  if (!on || loading) return;
  loading = true;
  const img = new Image();
  img.onload = () => { $('frame').src = img.src; $('frame').hidden = false; loading = false;
    $('framenote').textContent = 'Pi が解いたコマです（' + new Date().toLocaleTimeString() + ' に取得）。HDMI に出ている画面そのものではありません。'; };
  img.onerror = () => { loading = false; $('frame').hidden = true; $('framenote').textContent = 'コマを取得できませんでした。'; };
  img.src = 'frame.jpg?t=' + Date.now();
}
$('show').addEventListener('change', nextFrame);
setInterval(nextFrame, 5000);
update();
</script></body></html>
"""
