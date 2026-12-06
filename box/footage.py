"""SyncBox footage sharing (see FOOTAGE-SHARING.md): a master hands its movie files to the followers.

Master side: Store (what is in the footage folder, with SHA-256) and Server (read-only HTTP/1.0 on TCP).
Follower side: Fetcher (takes the wanted files that are missing or different, checks them, swaps them in).

Only the Python standard library is used. Nothing here may stop the picture: every failure is kept in
the state of the file it belongs to, and tried again later.
"""

from __future__ import annotations

import argparse
import hashlib
import http.client

import sp2
import json
import os
import re
import shutil
import socket
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Callable, Optional

PORT = 47802                       # the same TCP port as Show sharing
MAX_FILES = 500
MAX_MANIFEST = 64 * 1024
MAX_FILE = 64 * 1024 ** 3
SETTLE = 2.0                       # a file changed in the last 2 s may still be written: left out
MANIFEST_CONNECTIONS = 4
FILE_TRANSFERS = 4
IDLE = 10.0                        # seconds without a byte
CHUNK = 256 * 1024


def valid_name(name) -> bool:
    """A plain file name: no path, nothing hidden, no control characters, not one of ours (.part)."""
    if not isinstance(name, str) or not name or len(name.encode("utf-8", "surrogatepass")) > 200:
        return False
    if name in (".", "..") or name.startswith(".") or name.endswith(".part") or name.endswith(".part.json"):
        return False
    return not re.search(r"[/\\\x00-\x1f\x7f]", name)


def sha256_file(path: str, stop: Optional[threading.Event] = None) -> Optional[str]:
    h = hashlib.sha256()
    try:
        with open(path, "rb") as f:
            while True:
                if stop is not None and stop.is_set():
                    return None
                b = f.read(1 << 20)
                if not b:
                    break
                h.update(b)
    except OSError:
        return None
    return h.hexdigest()


# ---------------------------------------------------------------- master: what is shared

class _RoomConnection(http.client.HTTPConnection):
    """HTTPConnection that speaks protocol 2 (handshake + encryption) when the box is in a room."""

    def connect(self):
        super().connect()
        wrapped = sp2.client_wrap(self.sock)
        if wrapped is None:
            raise OSError("not in this room")
        self.sock = wrapped


class Store:
    """The files of the footage folder. A thread keeps a snapshot: new files are hashed there, never in
    a request, so a manifest is always quick."""

    def __init__(self, directory: str, interval: float = 2.0) -> None:
        self.dir = os.path.abspath(os.path.expanduser(directory))
        self.interval = interval
        self.lock = threading.Lock()
        self.cache: dict[str, tuple[int, int, str]] = {}      # name -> (size, mtime_ns, sha256)
        self._bytes = self._encode([])
        self.stop_event = threading.Event()
        self.refresh()
        self.thread = threading.Thread(target=self._loop, daemon=True, name="footage-store")
        self.thread.start()

    @staticmethod
    def _encode(files: list) -> bytes:
        return json.dumps({"v": 1, "files": files}, ensure_ascii=False, separators=(",", ":")).encode()

    def refresh(self) -> None:
        files, seen = [], set()
        try:
            entries = sorted(os.scandir(self.dir), key=lambda e: e.name)
        except OSError:
            entries = []
        now = time.time()
        for e in entries:
            if len(files) >= MAX_FILES:
                break
            try:
                if not valid_name(e.name) or not e.is_file():
                    continue
                st = e.stat()
            except OSError:
                continue
            if st.st_size > MAX_FILE or now - st.st_mtime < SETTLE:
                continue
            seen.add(e.name)
            cached = self.cache.get(e.name)
            if cached and cached[0] == st.st_size and cached[1] == st.st_mtime_ns:
                sha = cached[2]
            else:
                sha = sha256_file(e.path, self.stop_event)
                if sha is None:
                    continue
                self.cache[e.name] = (st.st_size, st.st_mtime_ns, sha)
            files.append({"name": e.name, "size": st.st_size, "sha256": sha})
        for gone in set(self.cache) - seen:
            self.cache.pop(gone, None)
        data = self._encode(files)
        with self.lock:
            self._bytes = data

    def _loop(self) -> None:
        while not self.stop_event.wait(self.interval):
            try:
                self.refresh()
            except Exception:
                pass

    def manifest_bytes(self) -> bytes:
        with self.lock:
            return self._bytes

    def rev(self) -> str:
        return hashlib.sha256(self.manifest_bytes()).hexdigest()[:16]

    def count(self) -> int:
        return len(json.loads(self.manifest_bytes())["files"])

    def fs(self, port: int) -> dict:
        """The beacon field `fs`."""
        return {"rev": self.rev(), "n": self.count(), "port": port}

    def listed(self, name: str) -> Optional[dict]:
        for f in json.loads(self.manifest_bytes())["files"]:
            if f["name"] == name:
                return f
        return None

    def stop(self) -> None:
        self.stop_event.set()


class _Server(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def handle_error(self, request, client_address) -> None:
        pass

    # Protocol 2: the handshake and decryption happen in the request's own thread; the handler then
    # talks plain bytes to the tunnel. The relay keeps its own copy of the connection, so closing is all that is done here.
    def finish_request(self, request, client_address) -> None:
        if sp2.SESSION is not None:
            request = sp2.server_wrap(request)
            if request is None:
                return
        super().finish_request(request, client_address)

    def shutdown_request(self, request) -> None:
        if sp2.SESSION is not None:
            try:
                request.close()
            except OSError:
                pass
        else:
            super().shutdown_request(request)


class _DualStack(_Server):
    address_family = socket.AF_INET6

    def server_bind(self) -> None:
        try:
            self.socket.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 0)
        except OSError:
            pass
        super().server_bind()


class Server:
    """GET /footage (the manifest) and GET /footage/<name> (the bytes, with Range). Read only."""

    def __init__(self, store: Store, port: int = PORT) -> None:
        self.store = store
        self.manifest_slots = threading.BoundedSemaphore(MANIFEST_CONNECTIONS)
        self.file_slots = threading.BoundedSemaphore(FILE_TRANSFERS)
        handler = self._handler()
        try:
            self.httpd = _DualStack(("::", port), handler)
        except OSError as first:
            try:
                self.httpd = _Server(("0.0.0.0", port), handler)
            except OSError:
                raise first
        self.port = self.httpd.server_address[1]
        self.sent = 0                       # bytes of files handed out (for the status page)
        threading.Thread(target=self.httpd.serve_forever, daemon=True, name="footage-server").start()

    def stop(self) -> None:
        self.httpd.shutdown()
        self.httpd.server_close()

    def _handler(server):
        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.0"
            timeout = IDLE
            server_version = "SyncBox"
            sys_version = ""

            def log_message(self, *args) -> None:
                pass

            def _plain(self, code: int, text: str = "") -> None:
                body = text.encode()
                self.send_response(code)
                self.send_header("Content-Type", "text/plain; charset=utf-8")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                if self.command != "HEAD":
                    self.wfile.write(body)

            def do_GET(self) -> None:
                path = urllib.parse.urlsplit(self.path).path
                if path == "/footage":
                    self._manifest()
                elif path.startswith("/footage/"):
                    self._file(urllib.parse.unquote(path[len("/footage/"):]))
                else:
                    self._plain(404, "not found")

            def _manifest(self) -> None:
                if not server.manifest_slots.acquire(blocking=False):
                    return self._plain(503, "busy")
                try:
                    body = server.store.manifest_bytes()
                    if len(body) > MAX_MANIFEST:
                        return self._plain(500, "too big")
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                finally:
                    server.manifest_slots.release()

            def _file(self, name: str) -> None:
                if not valid_name(name) or server.store.listed(name) is None:
                    return self._plain(404, "not found")
                if not server.file_slots.acquire(blocking=False):
                    return self._plain(503, "busy")
                try:
                    path = os.path.join(server.store.dir, name)
                    try:
                        f = open(path, "rb")
                    except OSError:
                        return self._plain(404, "not found")
                    with f:
                        size = os.fstat(f.fileno()).st_size
                        start = 0
                        rng = self.headers.get("Range")
                        if rng:
                            m = re.fullmatch(r"bytes=(\d+)-", rng.strip())
                            if not m or int(m.group(1)) >= size:
                                self.send_response(416)
                                self.send_header("Content-Range", f"bytes */{size}")
                                self.send_header("Content-Length", "0")
                                self.end_headers()
                                return
                            start = int(m.group(1))
                        self.send_response(206 if start else 200)
                        self.send_header("Content-Type", "application/octet-stream")
                        self.send_header("Content-Length", str(size - start))
                        if start:
                            self.send_header("Content-Range", f"bytes {start}-{size - 1}/{size}")
                        self.end_headers()
                        f.seek(start)
                        left = size - start
                        while left > 0:
                            b = f.read(min(CHUNK, left))
                            if not b:
                                break
                            self.wfile.write(b)
                            server.sent += len(b)
                            left -= len(b)
                finally:
                    server.file_slots.release()

        return Handler


# ---------------------------------------------------------------- follower: what is taken

def free_bytes(path: str) -> int:
    try:
        return shutil.disk_usage(path).free
    except OSError:
        return 0


class Fetcher:
    """Takes the wanted files that the master lists and this machine lacks or has different, one
    at a time. The state of each file is in `state` (for the status page and the ping's warn)."""

    OK, FETCHING, WAITING, MISSING, NOSPACE, CORRUPT, FAILED = (
        "ok", "fetching", "waiting", "missing", "nospace", "corrupt", "failed")

    def __init__(self, directory: str, wanted: Callable[[], list], *, fetch_all: bool = False,
                 limit_mbps: float = 8.0, reserve: int = 1 << 30,
                 playing: Callable[[str], bool] = lambda name: False,
                 on_replaced: Callable[[str], None] = lambda name: None,
                 log: Callable[..., None] = lambda *a: None) -> None:
        self.dir = os.path.abspath(os.path.expanduser(directory))
        self.wanted = wanted
        self.fetch_all = fetch_all
        self.limit = limit_mbps * 1e6
        self.reserve = reserve
        self.playing = playing
        self.on_replaced = on_replaced
        self.log = log
        self.state: dict[str, dict] = {}
        self.lock = threading.Lock()
        self.hash_cache: dict[str, tuple[int, int, str]] = {}
        self.stop_event = threading.Event()
        self.rev_done: Optional[str] = None       # the manifest rev that was handled completely
        self.retry_at = 0.0

    # --- state
    def _set(self, name: str, state: str, **kw) -> None:
        with self.lock:
            d = self.state.setdefault(name, {})
            d.update(state=state, **kw)
            d["at"] = time.time()

    def snapshot(self) -> dict:
        with self.lock:
            return {k: dict(v) for k, v in self.state.items()}

    def warn(self) -> Optional[str]:
        """The first problem, in the words the master's list shows."""
        with self.lock:
            for name, d in self.state.items():
                if d["state"] == self.MISSING:
                    return f"素材がない: {name}"
                if d["state"] == self.NOSPACE:
                    return f"容量不足: {name}"
                if d["state"] == self.CORRUPT:
                    return f"素材が壊れている: {name}"
        return None

    # --- local files
    def local_sha(self, name: str) -> Optional[str]:
        path = os.path.join(self.dir, name)
        try:
            st = os.stat(path)
        except OSError:
            return None
        c = self.hash_cache.get(name)
        if c and c[0] == st.st_size and c[1] == st.st_mtime_ns:
            return c[2]
        sha = sha256_file(path, self.stop_event)
        if sha is not None:
            self.hash_cache[name] = (st.st_size, st.st_mtime_ns, sha)
        return sha

    # --- one round
    def run(self, host: str, port: int, rev: str) -> bool:
        """Handle the master's manifest `rev`. True when every wanted file is as the master lists it
        (or cannot be, which is in `state`); False when it should be tried again."""
        manifest = self._get_manifest(host, port)
        if manifest is None:
            return False
        listed = {f["name"]: f for f in manifest.get("files", []) if valid_name(f.get("name"))}
        names = list(listed) if self.fetch_all else [n for n in self.wanted() if valid_name(n)]
        done = True
        for name in names:
            if self.stop_event.is_set():
                return False
            f = listed.get(name)
            if f is None:
                self._set(name, self.MISSING)
                continue
            sha = f.get("sha256")
            if not (isinstance(sha, str) and len(sha) == 64) or not isinstance(f.get("size"), int):
                # The master has not hashed this file yet (a Mac master computes it in the background):
                # nothing can be checked, so ask again shortly.
                self._set(name, self.WAITING)
                done = False
                continue
            if not self._have(name, f):
                if not self._take(host, port, name, f):
                    done = False
        for name in list(self.state):                 # a file that is listed again is not missing
            if name in listed and self.state[name]["state"] == self.MISSING:
                self._set(name, self.OK)
        return done

    def _have(self, name: str, f: dict) -> bool:
        path = os.path.join(self.dir, name)
        try:
            if os.path.getsize(path) != f["size"]:
                return False
        except OSError:
            return False
        if self.local_sha(name) == f["sha256"]:
            self._set(name, self.OK, done=f["size"], total=f["size"])
            return True
        return False

    def _get_manifest(self, host: str, port: int) -> Optional[dict]:
        try:
            c = _RoomConnection(host, port, timeout=5)
            try:
                c.request("GET", "/footage")
                r = c.getresponse()
                if r.status != 200:
                    return None
                body = r.read(MAX_MANIFEST + 1)
            finally:
                c.close()
            if len(body) > MAX_MANIFEST:
                return None
            d = json.loads(body)
            return d if isinstance(d, dict) and d.get("v") == 1 else None
        except (OSError, ValueError, http.client.HTTPException):
            return None

    def _take(self, host: str, port: int, name: str, f: dict) -> bool:
        total, sha = int(f["size"]), f["sha256"]
        final = os.path.join(self.dir, name)
        part, meta = final + ".part", final + ".part.json"
        os.makedirs(self.dir, exist_ok=True)
        # Resume only a part that belongs to this very entry.
        have = 0
        try:
            with open(meta, encoding="utf-8") as mf:
                m = json.load(mf)
            if m.get("sha256") == sha and m.get("size") == total and os.path.getsize(part) <= total:
                have = os.path.getsize(part)
        except (OSError, ValueError):
            pass
        if have == 0:
            for p in (part, meta):
                try:
                    os.unlink(p)
                except OSError:
                    pass
        if free_bytes(self.dir) < (total - have) + self.reserve:
            self._set(name, self.NOSPACE, total=total)
            return False                               # tried again later: room may have been made
        with open(meta, "w", encoding="utf-8") as mf:
            json.dump({"sha256": sha, "size": total}, mf)
        h = hashlib.sha256()
        if have:
            with open(part, "rb") as pf:
                while True:
                    b = pf.read(1 << 20)
                    if not b:
                        break
                    h.update(b)
        slow = os.path.exists(final) and self.playing(name)      # a movie that is on screen: gently
        self._set(name, self.FETCHING, done=have, total=total)
        t0, got0 = time.monotonic(), have
        try:
            c = _RoomConnection(host, port, timeout=IDLE)
            try:
                c.request("GET", "/footage/" + urllib.parse.quote(name),
                          headers={"Range": f"bytes={have}-"} if have else {})
                r = c.getresponse()
                if r.status not in (200, 206) or (have and r.status != 206):
                    if r.status == 416 or (have and r.status == 200):
                        for p in (part, meta):
                            try:
                                os.unlink(p)
                            except OSError:
                                pass
                    self._set(name, self.FAILED, done=have, total=total)
                    return False
                with open(part, "ab") as pf:
                    got = have
                    while got < total:
                        if self.stop_event.is_set():
                            return False
                        b = r.read(min(CHUNK, total - got))
                        if not b:
                            break
                        pf.write(b)
                        h.update(b)
                        got += len(b)
                        self._set(name, self.FETCHING, done=got, total=total,
                                  speed=(got - got0) / max(0.001, time.monotonic() - t0))
                        if slow and self.limit > 0:
                            ahead = (got - got0) / self.limit - (time.monotonic() - t0)
                            if ahead > 0:
                                self.stop_event.wait(min(ahead, 1.0))
                    pf.flush()
                    os.fsync(pf.fileno())
            finally:
                c.close()
        except (OSError, http.client.HTTPException):
            self._set(name, self.FAILED, done=os.path.getsize(part) if os.path.exists(part) else 0, total=total)
            return False
        if os.path.getsize(part) != total:
            self._set(name, self.FAILED, done=os.path.getsize(part), total=total)
            return False
        if h.hexdigest() != sha:
            for p in (part, meta):
                try:
                    os.unlink(p)
                except OSError:
                    pass
            self._set(name, self.CORRUPT, total=total)
            self.log(f"footage: {name} did not match its hash; dropped")
            return False
        os.replace(part, final)
        try:
            os.unlink(meta)
        except OSError:
            pass
        st = os.stat(final)
        self.hash_cache[name] = (st.st_size, st.st_mtime_ns, sha)
        self._set(name, self.OK, done=total, total=total)
        self.log(f"footage: {name} taken ({total} bytes)")
        self.on_replaced(name)
        return True

    # --- thread
    def poll(self, ref: Callable[[], Optional[tuple]], every: float = 1.0) -> None:
        """Watch the follower's latest (host, port, rev) and bring the files in line with it."""
        while not self.stop_event.wait(every):
            try:
                cur = ref()
                if not cur or time.monotonic() < self.retry_at:
                    continue
                host, port, rev = cur
                if rev is None:
                    # A fixed source (no beacon tells when its list changes): look every few seconds.
                    ok = self.run(host, port, "")
                    self.retry_at = time.monotonic() + (5.0 if ok else 3.0)
                    continue
                if rev == self.rev_done:
                    # The master's list is unchanged, but a wanted file may have been added later
                    # (a missing one): look again now and then.
                    if not any(d["state"] == self.MISSING for d in self.snapshot().values()):
                        continue
                    self.retry_at = time.monotonic() + 5.0
                ok = self.run(host, port, rev)
                if ok:
                    self.rev_done = rev
                else:
                    self.retry_at = time.monotonic() + 3.0
            except Exception as e:
                self.log("footage: fetch error:", e)
                self.retry_at = time.monotonic() + 5.0

    def stop(self) -> None:
        self.stop_event.set()


# ---------------------------------------------------------------- command line

def parse_source(text: str, default_port: int = PORT) -> tuple:
    """'host', 'host:port' or '[v6]:port' -> (host, port)."""
    text = text.strip()
    if text.startswith("["):
        host, _, rest = text[1:].partition("]")
        return host, int(rest[1:]) if rest.startswith(":") and rest[1:] else default_port
    if text.count(":") == 1:
        host, _, port = text.partition(":")
        return host, int(port)
    return text, default_port


def main(argv=None) -> int:
    import signal
    p = argparse.ArgumentParser(description="SyncBox footage sharing without a SyncBox: serve a folder, or take files once.")
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("serve", help="hand the files of a folder to the SyncBox followers (any machine with Python)")
    s.add_argument("dir")
    s.add_argument("--port", type=int, default=PORT)
    f = sub.add_parser("fetch", help="take files from a server once")
    f.add_argument("source", help="host or host:port")
    f.add_argument("dir")
    f.add_argument("names", nargs="*", help="file names (none: all)")
    f.add_argument("--reserve-mb", type=int, default=1024)
    a = p.parse_args(argv)
    if a.cmd == "serve":
        store = Store(a.dir)
        server = Server(store, a.port)
        stop = threading.Event()
        signal.signal(signal.SIGINT, lambda *_: stop.set())
        signal.signal(signal.SIGTERM, lambda *_: stop.set())
        last = None
        print(f"serving {store.dir} on port {server.port} (Ctrl+C to stop)", flush=True)
        while not stop.wait(2.0):
            cur = (store.count(), store.rev())
            if cur != last:
                last = cur
                print(f"{time.strftime('%H:%M:%S')} {cur[0]} files, list {cur[1]}, sent {server.sent / 1e6:.1f} MB", flush=True)
        server.stop()
        store.stop()
        return 0
    host, port = parse_source(a.source)
    fetcher = Fetcher(a.dir, lambda: list(a.names), fetch_all=not a.names, limit_mbps=0,
                      reserve=a.reserve_mb * 1024 * 1024, log=lambda *x: print(*x, flush=True))
    ok = fetcher.run(host, port, "")
    for name, st in sorted(fetcher.snapshot().items()):
        print(f"{name}: {st['state']}")
    return 0 if ok and all(st["state"] == Fetcher.OK for st in fetcher.snapshot().values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
