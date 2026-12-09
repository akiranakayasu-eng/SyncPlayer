#!/usr/bin/env python3
"""SyncBox: the Linux (Raspberry Pi) player for SyncPlayer shows.

Plays one movie full screen with mpv and keeps it on the same timeline as the SyncPlayer Macs on
the LAN. It speaks the same UDP messages as the Mac app (Sources/SyncPlayer/Protocol.swift and
Roles.swift), so boxes and Macs can be mixed in one show: a box can follow a Mac master, a Mac
can follow a box master, and boxes alone work too.

Only the Python standard library is used. mpv is driven over its JSON IPC socket.

Stage 1: one movie, full screen, loop, follower or master, autostart (systemd).
"""

from __future__ import annotations

import argparse
import glob
import hashlib
import json
import math
import os
import re
import selectors
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from dataclasses import dataclass, field
from typing import Callable, Optional

import footage
import setupmode
import sp2
import statuspage

VERSION = "0.2.0"

BEACON_PORT = 47800   # master beacons and follower presence (broadcast)
CLOCK_PORT = 47801    # follower <-> master (unicast)
DEFAULT_BROADCAST = "255.255.255.255"
MIN_LOOP = 0.5        # Show.minLoop on the Mac
WEB_PORT = 8047       # read-only status page (statuspage.py)


def host_now() -> float:
    """Seconds on this box's monotonic clock (the Mac uses its host clock; only offsets cross)."""
    return time.monotonic()


def log(*parts) -> None:
    print(time.strftime("%H:%M:%S"), *parts, flush=True)


# ---------------------------------------------------------------- messages (Protocol.swift)

@dataclass
class Schedule:
    epoch: int
    playing: bool
    anchorHost: float
    anchorMedia: float
    cycle: Optional[float] = None

    def to_json(self) -> dict:
        d = {"epoch": int(self.epoch), "playing": bool(self.playing),
             "anchorHost": float(self.anchorHost), "anchorMedia": float(self.anchorMedia)}
        if self.cycle is not None:
            d["cycle"] = float(self.cycle)
        return d

    @staticmethod
    def from_json(d: dict) -> Optional["Schedule"]:
        try:
            c = d.get("cycle")
            return Schedule(int(d["epoch"]), bool(d["playing"]), float(d["anchorHost"]),
                            float(d["anchorMedia"]), float(c) if c is not None else None)
        except (KeyError, TypeError, ValueError):
            return None


def encode(msg: dict) -> bytes:
    """Like Swift's JSONEncoder for an optional-field struct: nil fields are left out."""
    return json.dumps({k: v for k, v in msg.items() if v is not None},
                      separators=(",", ":")).encode()


def decode(data: bytes) -> Optional[dict]:
    try:
        m = json.loads(data.decode())
    except (UnicodeDecodeError, ValueError):
        return None
    if not isinstance(m, dict) or not isinstance(m.get("k"), str):
        return None
    return m


def finite(x) -> bool:
    return isinstance(x, (int, float)) and not isinstance(x, bool) and math.isfinite(x)


# ---------------------------------------------------------------- clock (ClockSync.swift)

class ClockSync:
    """NTP-style estimate of offset = master clock - local clock.

    Keeps about a minute of samples and averages the offsets of the 5 shortest round trips.
    """

    def __init__(self) -> None:
        self.samples: list[tuple[float, float]] = []   # (rtt, offset)
        self.offset = 0.0
        self.rtt = 0.0

    @property
    def count(self) -> int:
        return len(self.samples)

    @property
    def ready(self) -> bool:
        return len(self.samples) >= 8

    def reset(self) -> None:
        self.samples.clear()
        self.offset = 0.0
        self.rtt = 0.0

    def add(self, t1: float, t2: float, t3: float, t4: float) -> None:
        rtt = (t4 - t1) - (t3 - t2)
        off = ((t2 - t1) + (t3 - t4)) / 2
        if not (0 <= rtt < 0.5):
            return
        self.samples.append((rtt, off))
        if len(self.samples) > 120:
            del self.samples[: len(self.samples) - 120]
        best = sorted(self.samples, key=lambda s: s[0])[:5]  # equal rtt: earlier arrival first (docs/core G-1)
        self.offset = sum(o for _, o in best) / len(best)
        self.rtt = best[0][0]


# ---------------------------------------------------------------- UDP

def udp_socket(port: int, reuse: bool = False, broadcast: bool = False) -> socket.socket:
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
    if reuse:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        if hasattr(socket, "SO_REUSEPORT"):
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
    if broadcast:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    s.bind(("0.0.0.0", port))
    s.setblocking(False)
    return s


_SENDERS: dict = {}     # socket number -> sp2.Sender (protocol 2: one sender id and counter per socket)


def send(sock: socket.socket, data: bytes, addr) -> None:
    """Never blocks: a datagram that cannot go out at once is dropped (as on the Mac)."""
    try:
        if sp2.SESSION is not None:             # protocol 2: sign every datagram with the room's key
            sender = _SENDERS.setdefault(sock.fileno(), sp2.Sender())
            data = sp2.seal(sp2.SESSION, sender.id, sender.next(), data)
        sock.sendto(data, addr)
    except OSError:
        pass


class Reader(threading.Thread):
    """Reads several UDP sockets and calls each one's handler with (data, addr, receive time)."""

    def __init__(self) -> None:
        super().__init__(daemon=True, name="udp-reader")
        self.sel = selectors.DefaultSelector()
        self.lock = threading.Lock()
        self.running = True

    def add(self, sock: socket.socket, handler: Callable[[bytes, tuple, float], None]) -> None:
        with self.lock:
            self.sel.register(sock, selectors.EVENT_READ, handler)

    def remove(self, sock: socket.socket) -> None:
        with self.lock:
            try:
                self.sel.unregister(sock)
            except (KeyError, ValueError):
                pass

    def run(self) -> None:
        while self.running:
            with self.lock:
                if not self.sel.get_map():
                    events = []
                else:
                    events = None
            if events is not None:
                time.sleep(0.05)
                continue
            for key, _ in self.sel.select(timeout=0.1):
                sock = key.fileobj
                while True:
                    try:
                        data, addr = sock.recvfrom(4096)
                    except (BlockingIOError, InterruptedError):
                        break
                    except OSError:
                        break
                    if sp2.RECEIVER is not None:    # protocol 2: only datagrams signed with this room's key get through
                        data = sp2.RECEIVER.unwrap(data)
                        if data is None:
                            continue
                    t = host_now()
                    try:
                        key.data(data, addr, t)
                    except Exception as e:   # one bad datagram never stops the reader
                        log("handler error:", e)


# ---------------------------------------------------------------- timeline (Transport / SyncNode)

class Timeline:
    """The schedule plus the clock offset, and what the movie should show at a local time."""

    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.schedule: Optional[Schedule] = None
        self.offset: Optional[float] = None    # master clock - local clock
        self.duration = 0.0                    # this box's movie length

    def set(self, schedule: Optional[Schedule], offset: Optional[float]) -> None:
        with self.lock:
            self.schedule = schedule
            self.offset = offset

    def snapshot(self):
        with self.lock:
            return self.schedule, self.offset, self.duration

    def period(self, s: Optional[Schedule], duration: float) -> float:
        if s is not None and s.cycle is not None and s.cycle > 0:
            return s.cycle
        return duration

    def timeline_at(self, h: float) -> Optional[float]:
        """Timeline position (not wrapped) at local time h."""
        s, off, _ = self.snapshot()
        if s is None or off is None:
            return None
        if not s.playing:
            return s.anchorMedia
        return s.anchorMedia + max(0.0, h + off - s.anchorHost)

    def loop_position(self, h: float) -> Optional[float]:
        """Position in the current loop at local time h (may be past the movie's end: holding)."""
        s, off, dur = self.snapshot()
        if s is None or off is None:
            return None
        t = s.anchorMedia if not s.playing else s.anchorMedia + max(0.0, h + off - s.anchorHost)
        p = self.period(s, dur)
        if p <= 0:
            return t
        r = math.fmod(t, p)
        return r + p if r < 0 else r


# ---------------------------------------------------------------- who we are (ping fields)

KIND = "linux"   # the machine kind a SyncPlayer Mac shows in its Seat Map ("mac", "win", "ios", "linux")


def peer_info(m: dict, address: str, at: float) -> dict:
    """What a follower's ping says about it (the same limits as the Mac: name 40, version 30,
    note 60 and seat 40 characters). A ping without a name is listed by its address."""
    def text(key: str, limit: int) -> Optional[str]:
        v = m.get(key)
        return v[:limit] if isinstance(v, str) and v else None
    err = m.get("err")
    return {"name": text("name", 40) or address, "ver": text("ver", 30) or "?",
            "os": text("os", 8), "err": float(err) if finite(err) else None,
            "warn": text("warn", 60), "file": text("file", 80), "seat": text("seat", 40), "at": at}


# ---------------------------------------------------------------- the box's seat (docs/protocol.md `sa`, "Show sharing")

SHOW_LIMIT = 1 << 20

# What the box plays for a screen with nothing on it. A hidden name, so no footage can be called this.
BLACK = ".syncbox-black.y4m"


def seat_movie(show: dict, seat: str, screen: Optional[str] = None) -> Optional[str]:
    """The movie the box plays for a seat. The box is a one-screen device: it takes one screen of the
    seat, the one with the id `screen` (the beacon's `ss`), else the first; on it, the frontmost visible
    layer (layers are drawn in array order, the last in front). BLACK when that screen shows nothing
    (no other screen's movie is borrowed). None when the show has no such seat or cannot be read."""
    try:
        clips = {c["id"]: c["path"] for c in show["clips"]}
        for st in show["seats"]:
            if st.get("name") != seat:
                continue
            outputs = st.get("outputs", [])
            if not outputs:
                return BLACK
            out = next((o for o in outputs if screen and o.get("id") == screen), outputs[0])
            for layer in reversed(out.get("layers", [])):
                if layer.get("visible", True) and layer.get("opacity", 1) > 0 and layer.get("clipID") in clips:
                    name = os.path.basename(str(clips[layer["clipID"]]))
                    return name if footage.valid_name(name) else None
            return BLACK
    except (KeyError, TypeError, AttributeError):
        return None
    return None


def write_black(path: str, width: int = 64, height: int = 36, fps: int = 30) -> None:
    """One second of black as an uncompressed movie (YUV4MPEG2), which mpv plays like any other."""
    frame = b"FRAME\n" + bytes([16]) * (width * height) + bytes([128]) * (width * height // 2)
    with open(path + ".tmp", "wb") as f:
        f.write(f"YUV4MPEG2 W{width} H{height} F{fps}:1 Ip A1:1 C420jpeg\n".encode() + frame * fps)
    os.replace(path + ".tmp", path)


def fetch_show(ref: tuple, timeout: float = 5.0) -> Optional[dict]:
    """The master's show from `GET /show`, checked against the beacon's `sh`; None when it fails.
    ref: (host, port, rev, size)."""
    host, port, rev, size = ref
    try:
        with socket.create_connection((host, port), timeout=timeout) as raw:
            s = sp2.client_wrap(raw)            # protocol 2: handshake + encryption (the socket itself without a room)
            if s is None:
                return None
            s.settimeout(timeout)
            s.sendall(b"GET /show HTTP/1.0\r\n\r\n")
            data = b""
            while len(data) <= SHOW_LIMIT + 4096:
                chunk = s.recv(65536)
                if not chunk:
                    break
                data += chunk
        head, _, body = data.partition(b"\r\n\r\n")
        if b" 200 " not in head.split(b"\r\n", 1)[0] + b" " or len(body) != size:
            return None
        if hashlib.sha256(body).hexdigest()[:16] != rev:
            return None
        show = json.loads(body)
        return show if isinstance(show, dict) else None
    except (OSError, ValueError):
        return None


class SeatKeeper:
    """Which seat this box has (from the settings, or given by the master) and so which movie it plays.
    Kept in a small file, so the box comes back to the same seat after a restart."""

    def __init__(self, path: str, directory: str, config_seat: Optional[str], *, fixed_movie: bool = False,
                 fetch: Callable[[tuple], Optional[dict]] = fetch_show,
                 readable: Callable[[str], bool] = lambda p: True) -> None:
        self.path, self.directory, self.config_seat = path, directory, config_seat
        self.fixed_movie = fixed_movie          # a sequence: the seat is reported, the movies stay
        self.fetch, self.readable = fetch, readable
        saved: dict = {}
        try:
            with open(path) as f:
                saved = json.load(f)
            if not isinstance(saved, dict) or saved.get("configSeat") != config_seat:
                saved = {}                      # the settings were changed since: they win
        except (OSError, ValueError):
            saved = {}
        self.seat: Optional[str] = saved.get("seat") or config_seat
        movie = saved.get("movie")
        self.movie: Optional[str] = movie if isinstance(movie, str) and (movie == BLACK or
                                                                        footage.valid_name(movie)) else None
        self.pending: Optional[str] = None      # the seat's movie, not here yet (to be fetched)
        self.rev: Optional[str] = None
        self.show: Optional[dict] = None
        self.refused: Optional[str] = None

    def save(self) -> None:
        try:
            with open(self.path + ".tmp", "w") as f:
                json.dump({"seat": self.seat, "movie": self.movie, "configSeat": self.config_seat}, f)
            os.replace(self.path + ".tmp", self.path)
        except OSError as e:
            log("could not keep the seat:", e)

    def step(self, playing: str, assigned: Optional[str], ref: Optional[tuple],
             screen: Optional[str] = None) -> Optional[str]:
        """Take in what the master says; the file name of the movie to change to, when there is one and it
        is here (BLACK: the screen has nothing on it)."""
        if assigned and assigned != self.seat:
            self.seat = assigned
            log(f"seat: {assigned} (given by the master)")
            self.save()
        if ref is not None and ref[2] != self.rev:
            show = self.fetch(ref)
            if show is not None:
                self.rev, self.show = ref[2], show
        want = (seat_movie(self.show, self.seat, screen)
                if self.show and self.seat and not self.fixed_movie else None)
        if want is None or want == playing:
            self.pending = None
            return None
        if want == BLACK:                       # no file to wait for
            self.pending = None
            self.movie = want
            self.save()
            log(f"seat {self.seat}: the screen has nothing on it: black")
            return want
        path = os.path.join(self.directory, want)
        if not os.path.isfile(path):
            if self.pending != want:
                log(f"seat {self.seat} shows {want}, which is not here yet")
            self.pending = want
            return None
        self.pending = None
        if not self.readable(path):
            if self.refused != want:
                self.refused = want
                log(f"seat {self.seat} shows {want}, which cannot be read: keeping {playing}")
            return None
        self.movie = want
        self.save()
        log(f"seat {self.seat} shows {want}: starting again with it")
        return want


def make_report(*, name: str, file_label: str, seat, version: str,
                stats: Callable[[], tuple], power: Callable[[], Optional[list]],
                extra_warn: Callable[[], Optional[str]] = lambda: None,
                black: bool = False) -> Callable[[], dict]:
    """The fields a follower adds to its ping, so the master's Setup list and Seat Map can show it.
    stats() -> (offset in ms or None, mpv alive). power() -> flags from the box, or None."""
    state = {"at": -1e9, "power": None}

    def report() -> dict:
        offset, alive = stats()
        now = host_now()
        if now - state["at"] >= 5.0:      # the power flags are read now and then, not at every ping
            state["at"] = now
            try:
                state["power"] = power()
            except Exception:
                state["power"] = None
        warn = None
        if not alive:
            warn = "mpv が止まっている"
        else:
            now_flags = [t for t in (state["power"] or []) if "いま" in t]
            if now_flags:
                warn = now_flags[0].replace("（いま）", "")
        if warn is None:
            try:
                warn = extra_warn()
            except Exception:
                warn = None
        msg = {"name": name, "ver": version, "os": KIND, "file": file_label, "screens": 1}
        if black:
            msg["dur"] = None          # the black picture's length must not count for the common loop
        if offset is not None:
            msg["err"] = round(offset, 3)
        if warn:
            msg["warn"] = warn
        current = seat() if callable(seat) else seat
        if current:
            msg["seat"] = current
        elif callable(seat):
            msg["sc"] = False          # no seat chosen yet: the master may give one
        return msg

    return report


# ---------------------------------------------------------------- roles (Roles.swift)

class Standalone:
    """No-Sync (docs/design/sync-onoff-passphrase.md): no socket, no beacon, no master. The movie plays from 0 on this
    box's own clock; nothing is opened, sent or heard on the network."""

    def __init__(self, timeline: Timeline) -> None:
        timeline.set(Schedule(int(time.time()), True, host_now(), 0.0), 0.0)

    def stop(self) -> None:
        pass


class Master:
    """Owns the schedule, answers clock pings, announces the schedule every 0.2 s."""

    FORGET_AFTER = 300.0

    def __init__(self, reader: Reader, timeline: Timeline, *, name: str, file_label: str,
                 broadcast: str, extra_targets: list[str], since: float,
                 together: bool = True, fixed_loop: float = 0.0,
                 initial: Optional[Schedule] = None,
                 on_demote: Optional[Callable[[], None]] = None,
                 footage_fs: Optional[Callable[[], Optional[dict]]] = None) -> None:
        self.reader = reader
        self.timeline = timeline
        self.footage_fs = footage_fs      # the beacon's `fs` (footage sharing), None: not sharing
        self.id = str(uuid.uuid4()).upper()
        self.name = name
        self.file_label = file_label
        self.since = since
        self.together = together
        self.fixed_loop = fixed_loop
        self.on_demote = on_demote
        self.lock = threading.Lock()
        self.reported: dict[str, tuple[float, float]] = {}   # follower -> (longest clip, heard at)
        self.peers: dict[str, dict] = {}    # follower -> what it told about itself (name, os, err, ...)
        self.inherited: Optional[tuple[float, float]] = None
        self.sock = udp_socket(CLOCK_PORT, broadcast=True)
        try:
            self.listen = udp_socket(BEACON_PORT, reuse=True)
        except OSError:
            self.sock.close()
            raise
        self.targets = [(broadcast, BEACON_PORT), ("127.0.0.1", BEACON_PORT)]
        self.targets += [(t, BEACON_PORT) for t in extra_targets]
        if initial is not None:
            self.schedule = initial
            if initial.cycle:
                self.inherited = (initial.cycle, host_now() + self.FORGET_AFTER)
        else:
            self.schedule = Schedule(int(time.time()), False, host_now(), 0.0)
        timeline.set(self.schedule, 0.0)
        reader.add(self.sock, self._on_clock)
        reader.add(self.listen, self._on_beacon)
        self.running = True
        self.thread = threading.Thread(target=self._loop, daemon=True, name="master")
        self.thread.start()

    def stop(self) -> None:
        self.running = False
        self.reader.remove(self.sock)
        self.reader.remove(self.listen)
        self.sock.close()
        self.listen.close()

    def _on_clock(self, data: bytes, addr, t2: float) -> None:
        m = decode(data)
        if m is None or m.get("k") != "p":
            return
        d = m.get("dur")
        if finite(d) and 0 < d < 86_400:
            with self.lock:
                self.reported[f"{addr[0]}:{addr[1]}"] = (float(d), t2)
        with self.lock:
            self.peers[f"{addr[0]}:{addr[1]}"] = peer_info(m, addr[0], t2)
        reply = {"k": "q", "id": m.get("id"), "t1": m.get("t1"), "t2": t2, "t3": host_now()}
        send(self.sock, encode(reply), addr)

    def _on_beacon(self, data: bytes, addr, _t: float) -> None:
        m = decode(data)
        if m is None or m.get("k") != "b":
            return
        mid, since = m.get("mid"), m.get("since")
        if not isinstance(mid, str) or mid == self.id or not finite(since):
            return
        if since > self.since or (since == self.since and mid > self.id):
            log("a newer master is on the network:", m.get("name") or addr[0])
            if self.on_demote:
                self.on_demote()

    def _loop(self) -> None:
        while self.running:
            self._update_cycle()
            self.announce()
            time.sleep(0.2)

    def announce(self) -> None:
        with self.lock:
            s = self.schedule
        msg = {"k": "b", "s": s.to_json(), "mid": self.id, "since": self.since,
               "file": self.file_label, "name": self.name or None}
        if self.footage_fs is not None:
            try:
                fs = self.footage_fs()
            except Exception:
                fs = None
            if fs:
                msg["fs"] = fs
        data = encode(msg)
        for t in self.targets:
            send(self.sock, data, t)

    def _set(self, s: Schedule) -> None:
        with self.lock:
            self.schedule = s
        self.timeline.set(s, 0.0)
        self.announce()

    def _update_cycle(self) -> None:
        want: Optional[float] = None
        _, _, own = self.timeline.snapshot()
        if self.together:
            if self.fixed_loop > 0:
                want = max(self.fixed_loop, MIN_LOOP)
            else:
                now = host_now()
                with self.lock:
                    self.reported = {k: v for k, v in self.reported.items()
                                     if now - v[1] < self.FORGET_AFTER}
                    self.peers = {k: v for k, v in self.peers.items()
                                  if now - v["at"] < self.FORGET_AFTER}
                    longest = max([v[0] for v in self.reported.values()], default=0.0)
                longest = max(longest, own)
                if self.inherited is not None:
                    if now < self.inherited[1]:
                        longest = max(longest, self.inherited[0])
                    else:
                        self.inherited = None
                want = longest if longest > 0 else None
        with self.lock:
            cur = self.schedule
        if abs((cur.cycle or 0) - (want or 0)) <= 0.0005:
            return
        at = host_now() + (0.3 if cur.playing else 0.0)
        t = self.timeline.timeline_at(at) or 0.0
        old = cur.cycle if cur.cycle else own
        if old > 0:
            t = math.fmod(t, old)
        if want:
            t = math.fmod(t, want)
        self._set(Schedule(cur.epoch + 1, cur.playing, at, max(0.0, t), want))

    def position(self) -> float:
        return self.timeline.timeline_at(host_now()) or 0.0

    def play(self) -> None:
        with self.lock:
            cur = self.schedule
        if cur.playing:
            return
        self._set(Schedule(cur.epoch + 1, True, host_now() + 0.3, self.position(), cur.cycle))

    def pause(self) -> None:
        with self.lock:
            cur = self.schedule
        if not cur.playing:
            return
        self._set(Schedule(cur.epoch + 1, False, host_now(), self.position(), cur.cycle))

    def toggle(self) -> None:
        with self.lock:
            playing = self.schedule.playing
        self.pause() if playing else self.play()

    def jump(self, media: float) -> None:
        with self.lock:
            cur = self.schedule
        _, _, own = self.timeline.snapshot()
        d = cur.cycle if cur.cycle else own
        t = max(0.0, media)
        if d > 0:
            t = math.fmod(t, d)
        self._set(Schedule(cur.epoch + 1, cur.playing, host_now() + 0.3, t, cur.cycle))


class Follower:
    """Listens for the master's beacon, measures the clock, takes on the schedule."""

    PRESENCE_EVERY = 2.0
    # How long the followed master may be silent before an older one is taken: 5 s like the Mac app
    # (docs/protocol.md; 1 s let a slow relayed link flip followers to a stopped master nearby).
    SWITCH_SILENCE = 5.0

    def __init__(self, reader: Reader, timeline: Timeline, *, file_label: str,
                 provisional_offset: Optional[float] = None,
                 report: Optional[Callable[[], dict]] = None, name: Optional[str] = None,
                 broadcast: str = DEFAULT_BROADCAST) -> None:
        self.name = name          # this box's name, to find its seat in the beacon's `sa`
        self.assigned: Optional[str] = None
        self.screen: Optional[str] = None         # the id of the screen to play, from the beacon's `ss`
        self.show: Optional[tuple] = None         # (master address, port, rev, size) from `sh`
        self.reader = reader
        self.report = report      # what to tell the master about this box (see make_report)
        self.timeline = timeline
        self.file_label = file_label
        self.clock = ClockSync()
        self.lock = threading.Lock()
        self.master_addr: Optional[tuple] = None
        self.master_id: Optional[str] = None
        self.master_since = 0.0
        self.master_name: Optional[str] = None
        self.master_file: Optional[str] = None
        self.highest_since = 0.0
        self.last_beacon = 0.0
        self.ping_id = 0
        self.generation_start = 0
        self.adopted = False
        self.provisional = provisional_offset
        self.pending: Optional[Schedule] = None
        self.warned_file: Optional[str] = None
        self.footage: Optional[tuple] = None      # (master address, port, rev) from the beacon's `fs`
        self.beacon_sock = udp_socket(BEACON_PORT, reuse=True)
        self.clock_sock = udp_socket(0, broadcast=True)
        self.presence_targets = [(broadcast, BEACON_PORT)]
        if broadcast != "127.0.0.1":
            self.presence_targets.append(("127.0.0.1", BEACON_PORT))
        reader.add(self.beacon_sock, self._on_beacon)
        reader.add(self.clock_sock, self._on_pong)
        self.running = True
        self.thread = threading.Thread(target=self._loop, daemon=True, name="follower")
        self.thread.start()

    def stop(self) -> None:
        self.running = False
        self.reader.remove(self.beacon_sock)
        self.reader.remove(self.clock_sock)
        self.beacon_sock.close()
        self.clock_sock.close()

    def offset(self) -> Optional[float]:
        with self.lock:
            if not self.adopted:
                return self.provisional
            return self.clock.offset if self.clock.ready else None

    def _on_beacon(self, data: bytes, addr, now: float) -> None:
        m = decode(data)
        if m is None or m.get("k") != "b" or not isinstance(m.get("s"), dict):
            return
        s = Schedule.from_json(m["s"])
        if s is None:
            return
        mid = m.get("mid") if isinstance(m.get("mid"), str) else addr[0]
        since = float(m["since"]) if finite(m.get("since")) else 0.0
        with self.lock:
            self.highest_since = max(self.highest_since, since)
            if mid != self.master_id:
                newer = since > self.master_since
                silent = now - self.last_beacon > self.SWITCH_SILENCE
                if not (self.master_id is None or newer or silent):
                    return
                cur_s, cur_off, _ = self.timeline.snapshot()
                self.provisional = cur_off if cur_s is not None else None
                self.adopted = False
                self.master_id = mid
                self.master_since = since
                self.clock.reset()
                self.generation_start = self.ping_id
                log("following master", m.get("name") or addr[0])
            self.last_beacon = now
            sa = m.get("sa")
            seat = sa.get(self.name) if isinstance(sa, dict) and self.name else None
            self.assigned = seat[:40] if isinstance(seat, str) and seat else None
            ss = m.get("ss")
            screen = ss.get(self.name) if isinstance(ss, dict) and self.name else None
            self.screen = screen if isinstance(screen, str) and screen else None
            sh = m.get("sh")
            if isinstance(sh, dict) and isinstance(sh.get("rev"), str) and isinstance(sh.get("port"), int) \
                    and 0 < sh["port"] < 65536 and isinstance(sh.get("size"), int) and 0 < sh["size"] <= SHOW_LIMIT:
                self.show = (addr[0], sh["port"], sh["rev"], sh["size"])
            else:
                self.show = None
            self.master_addr = (addr[0], CLOCK_PORT)
            self.master_name = m.get("name") if isinstance(m.get("name"), str) else None
            self.master_file = m.get("file") if isinstance(m.get("file"), str) else None
            fs = m.get("fs")
            if isinstance(fs, dict) and isinstance(fs.get("rev"), str) and isinstance(fs.get("port"), int) \
                    and 0 < fs["port"] < 65536:
                self.footage = (addr[0], fs["port"], fs["rev"])
            else:
                # No `fs` (a SyncPlayer on Mac): its footage is on the same TCP port as the show (`dv`, else
                # `sh.port`). No list-version is announced, so the follower looks every few seconds.
                sh = m.get("sh")
                port = m.get("dv") if isinstance(m.get("dv"), int) else (sh.get("port") if isinstance(sh, dict) else None)
                if isinstance(port, int) and not isinstance(port, bool) and 0 < port < 65536:
                    self.footage = (addr[0], port, None)
                else:
                    self.footage = None
            if not self.adopted and self.clock.ready:
                self.adopted = True
                self.provisional = None
            offset = self.clock.offset if self.adopted else self.provisional
            adopted = self.adopted
        if adopted:
            self.timeline.set(s, offset)
        if self.master_file and self.file_label and self.master_file != self.file_label \
                and self.warned_file != self.master_file:
            self.warned_file = self.master_file
            log(f"note: the master plays '{self.master_file}', this box plays '{self.file_label}'")

    def _on_pong(self, data: bytes, _addr, t4: float) -> None:
        m = decode(data)
        if m is None or m.get("k") != "q":
            return
        pid, t1, t2, t3 = m.get("id"), m.get("t1"), m.get("t2"), m.get("t3")
        if not (isinstance(pid, int) and finite(t1) and finite(t2) and finite(t3)):
            return
        with self.lock:
            if pid <= self.generation_start:   # a late answer from the previous master
                return
            self.clock.add(t1, t2, t3, t4)
            if self.adopted:
                s, _, _ = self.timeline.snapshot()
                self.timeline.set(s, self.clock.offset)

    def _announce_presence(self) -> None:
        if self.report is None:
            return
        try:
            report = self.report()
            fields = ("name", "ver", "os", "screens", "seat", "sc", "err", "warn")
            data = encode({"k": "h", **{key: report[key] for key in fields if key in report}})
        except Exception:        # a failing report must not stop clock sync
            return
        for addr in self.presence_targets:
            send(self.clock_sock, data, addr)

    def _loop(self) -> None:
        tick = 0
        next_presence = host_now()
        while self.running:
            time.sleep(0.1)
            if not self.running:
                break
            now = host_now()
            if now >= next_presence:
                next_presence = now + self.PRESENCE_EVERY
                self._announce_presence()
            tick += 1
            with self.lock:
                addr = self.master_addr
                if addr is None:
                    continue
                if self.clock.count >= 40 and tick % 5 != 0:
                    continue
                self.ping_id += 1
                pid = self.ping_id
            _, _, dur = self.timeline.snapshot()
            msg = {"k": "p", "id": pid, "dur": dur if dur > 0 else None}
            if self.report is not None:
                try:
                    msg.update(self.report())
                except Exception:        # a failing report never stops the clock
                    pass
            msg["t1"] = host_now()
            send(self.clock_sock, encode(msg), addr)

    def footage_ref(self) -> Optional[tuple]:
        """Where the master's footage is, while the master is heard: (address, port, rev)."""
        with self.lock:
            return self.footage if self.master_id is not None and host_now() - self.last_beacon < 3.0 else None

    @property
    def master_alive(self) -> bool:
        with self.lock:
            return self.master_id is not None and host_now() - self.last_beacon < 1.0

    def local_schedule(self) -> Optional[Schedule]:
        """The master's schedule in this box's clock (to take over as master)."""
        s, off, _ = self.timeline.snapshot()
        if s is None or off is None:
            return None
        return Schedule(s.epoch, s.playing, s.anchorHost - off, s.anchorMedia, s.cycle)

    def stats(self):
        with self.lock:
            return self.clock.offset, self.clock.rtt, self.clock.ready


# ---------------------------------------------------------------- mpv

def channel_filter(vol_l: float, vol_r: Optional[float]) -> list:
    """mpv args that give the left and right channels their own volume (Mac Audio L / R, #483), or [] when the
    two are equal (then `--volume` alone does it). `--volume` carries the louder channel; the quieter one is scaled."""
    l = max(0.0, min(1.0, vol_l))
    r = l if vol_r is None else max(0.0, min(1.0, vol_r))
    if abs(l - r) < 0.0005:
        return []
    top = max(l, r)
    gl, gr = (l / top, r / top) if top > 0 else (1.0, 1.0)
    return [f"--af=lavfi=[pan=stereo|c0={gl:.4f}*c0|c1={gr:.4f}*c1]"]


class Mpv:
    """mpv driven over its JSON IPC socket."""

    def __init__(self, movie: str, *, mpv_args: list[str], audio: bool, loop_file: bool,
                 binary: str = "mpv", playlist: Optional[list] = None,
                 volume: float = 1.0, audio_device: Optional[str] = None,
                 volume_r: Optional[float] = None) -> None:
        self.dir = tempfile.mkdtemp(prefix="syncbox-")
        self.path = os.path.join(self.dir, "mpv.sock")
        # A playlist (a sequence of movies): mpv goes on to the next one by itself, having opened it
        # beforehand (`prefetch-playlist`), and round to the first after the last. `keep-open=always`
        # would stop it at the end of every movie, so the last one is kept open by the loop instead.
        args = [binary, "--idle=no", "--pause", "--keep-open=" + ("yes" if playlist else "always"),
                f"--loop-file={'inf' if loop_file and not playlist else 'no'}",
                "--fullscreen", "--no-osc", "--osd-level=0", "--no-input-default-bindings",
                "--input-vo-keyboard=no", "--cursor-autohide=always",
                "--msg-level=all=error",              # errors only, into the service's log
                "--hr-seek=yes", "--cache=yes", "--demuxer-max-bytes=512MiB",
                f"--input-ipc-server={self.path}"]
        if not audio:
            args.append("--no-audio")
        else:
            top = volume if volume_r is None else max(volume, volume_r)
            args.append(f"--volume={max(0.0, min(1.0, top)) * 100:.0f}")
            args += channel_filter(volume, volume_r)
            if audio_device:
                args.append(f"--audio-device={audio_device}")
        if playlist:
            args += ["--loop-playlist=inf", "--prefetch-playlist=yes"]
        args += mpv_args
        args += list(playlist) if playlist else [movie]
        self.movie = movie
        self.proc = subprocess.Popen(args)
        self.sock = self._connect()
        self.lock = threading.Lock()
        self.send_lock = threading.Lock()
        self.next_id = 0
        self.waiting: dict[int, list] = {}
        self.buf = b""
        self.alive = True
        # (host time, time-pos) of the last time mpv said the picture moved on; see observe_time()
        self.time_pos: Optional[tuple] = None
        threading.Thread(target=self._read, daemon=True, name="mpv-ipc").start()

    def _connect(self) -> socket.socket:
        deadline = time.monotonic() + 15
        while True:
            if self.proc.poll() is not None:
                raise RuntimeError(f"mpv exited with {self.proc.returncode}")
            try:
                s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                s.connect(self.path)
                return s
            except OSError:
                if time.monotonic() > deadline:
                    raise RuntimeError("mpv did not open its IPC socket")
                time.sleep(0.05)

    def _read(self) -> None:
        while True:
            try:
                chunk = self.sock.recv(65536)
            except OSError:
                chunk = b""
            if not chunk:
                self.alive = False
                with self.lock:
                    for w in self.waiting.values():
                        w[1] = {"error": "closed"}
                        w[0].set()
                return
            at = host_now()
            self.buf += chunk
            while b"\n" in self.buf:
                line, self.buf = self.buf.split(b"\n", 1)
                try:
                    m = json.loads(line)
                except ValueError:
                    continue
                rid = m.get("request_id")
                if rid is None:
                    if m.get("event") == "property-change" and m.get("name") == "time-pos" and finite(m.get("data")):
                        self.time_pos = (at, float(m["data"]))
                    continue
                with self.lock:
                    w = self.waiting.pop(rid, None)
                if w:
                    w[1] = m
                    w[0].set()

    def command(self, *cmd, timeout: float = 2.0):
        m = self.request(list(cmd), timeout=timeout)
        return m.get("data") if m is not None and m.get("error") == "success" else None

    def request(self, cmd: list, *, timeout: float = 2.0, run_async: bool = False) -> Optional[dict]:
        """mpv's whole answer, or None. run_async: mpv does not make other commands wait."""
        with self.lock:
            self.next_id += 1
            rid = self.next_id
            w = [threading.Event(), None]
            self.waiting[rid] = w
        body = {"command": cmd, "request_id": rid}
        if run_async:
            body["async"] = True
        data = json.dumps(body).encode() + b"\n"
        try:
            with self.send_lock:
                self.sock.sendall(data)
        except OSError:
            with self.lock:
                self.waiting.pop(rid, None)
            return None
        if not w[0].wait(timeout):
            with self.lock:
                self.waiting.pop(rid, None)
            return None
        return w[1] or {}

    def observe_time(self) -> None:
        """Have mpv say every time time-pos changes (each new picture): `time_pos` is then kept."""
        self.command("observe_property", 1, "time-pos")

    def get(self, prop: str):
        return self.command("get_property", prop)

    def set(self, prop: str, value) -> None:
        self.command("set_property", prop, value)

    def close(self) -> None:
        try:
            self.command("quit", timeout=1.0)
        except Exception:
            pass
        try:
            self.proc.wait(3)
        except subprocess.TimeoutExpired:
            self.proc.kill()
        try:
            self.sock.close()
        except OSError:
            pass


class PlayerAPI:
    """What the controller needs from a player (mpv, or a simulated one in the tests)."""

    # Added to position() unless --pos-bias is given; None: half a frame (mpv's time-pos, asked for).
    default_bias: Optional[float] = None
    # The movie goes round without a loop point of the player's own (nothing to correct there).
    gapless = False

    def position(self) -> Optional[float]: ...
    def paused(self) -> bool: ...
    def set_paused(self, p: bool) -> None: ...
    def seek(self, t: float) -> None: ...
    def set_speed(self, s: float) -> None: ...
    def duration(self) -> float: ...
    def frame_interval(self) -> float: ...

    def reload(self) -> Optional[float]:
        """Open the movie file again (it was replaced on disk); the new length, or None."""
        return None

    def boundaries(self) -> list:
        """Where one movie goes over into the next (a sequence): the times on the whole length, the
        last one being the end (the way round to the first). Empty for a single movie."""
        return []

    def advance(self, index: int) -> None:
        """Go on to the movie with this index now (sent a little before the boundary)."""


class MpvPlayer(PlayerAPI):
    def __init__(self, mpv: Mpv) -> None:
        self.mpv = mpv
        self._paused = True
        self._speed = 1.0
        self._fi = 0.0

    def position(self):
        v = self.mpv.get("time-pos")
        return float(v) if finite(v) else None

    def paused(self) -> bool:
        return self._paused

    def set_paused(self, p: bool) -> None:
        self.mpv.set("pause", bool(p))
        self._paused = bool(p)

    def seek(self, t: float) -> None:
        self.mpv.command("seek", max(0.0, t), "absolute+exact")

    def set_speed(self, s: float) -> None:
        if abs(s - self._speed) > 1e-6:
            self.mpv.set("speed", s)
            self._speed = s

    def duration(self) -> float:
        v = self.mpv.get("duration")
        return float(v) if finite(v) else 0.0

    def frame_interval(self) -> float:
        if self._fi <= 0:
            v = self.mpv.get("container-fps")
            self._fi = 1.0 / float(v) if finite(v) and v > 0 else 0.0
        return self._fi

    def reload(self) -> Optional[float]:
        path = self.mpv.movie
        try:
            size = os.path.getsize(path)
        except OSError:
            return None
        self.mpv.set("pause", True)
        self._paused = True
        self.mpv.command("loadfile", path, "replace", timeout=10.0)
        self._fi = 0.0
        time.sleep(0.3)
        for _ in range(300):                       # up to 15 s for the new file to be open
            if self.mpv.get("file-size") == size and self.duration() > 0:
                return self.duration()
            time.sleep(0.05)
        return None



def probe_video_end(path: str) -> Optional[float]:
    """Length of the picture alone (the sound may go on a little longer), or None."""
    try:
        r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                            "stream=duration", "-of", "json", path], capture_output=True, text=True, timeout=15)
        d = float(json.loads(r.stdout)["streams"][0]["duration"])
        return d if d > 0 else None
    except (OSError, ValueError, KeyError, IndexError, subprocess.SubprocessError):
        return None


def probe_duration(path: str) -> Optional[float]:
    """Length of a movie in seconds (ffprobe), or None."""
    try:
        r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration",
                            "-of", "json", path], capture_output=True, text=True, timeout=15)
        d = float(json.loads(r.stdout)["format"]["duration"])
        return d if d > 0 else None
    except (OSError, ValueError, KeyError, subprocess.SubprocessError):
        return None


GAPLESS_SPAN = 86400.0     # how long the repeated list should last (s) ...
GAPLESS_REPEATS = 10000    # ... but never more entries than this (about 11 hours of a 4 s movie)


def write_repeats(listing: str, movie: str, length: float) -> int:
    """A list (ffmpeg's `ffconcat`) that is the movie over and over, each entry `length` seconds long;
    the number of entries. mpv reads it as one long movie, so there is no loop point to stop at."""
    path = os.path.abspath(movie)
    if "\n" in path or "\r" in path:
        raise ValueError("a file name with a line break cannot be listed")
    repeats = max(2, min(GAPLESS_REPEATS, math.ceil(GAPLESS_SPAN / length)))
    quoted = "'" + path.replace("'", "'\\''") + "'"
    with open(listing, "w", encoding="utf-8") as f:
        f.write("ffconcat version 1.0\n" + f"file {quoted}\nduration {length:.6f}\n" * repeats)
    return repeats


class GaplessPlayer(MpvPlayer):
    """One movie, repeated in a list that mpv plays as one long movie (see write_repeats), shown to
    the controller as the movie itself. mpv's own loop (loop-file) held about one frame too long at
    every loop point; here there is none until the list itself ends, and then loop-file starts it
    again. The position is taken from the moment mpv says a new picture is there, not asked for:
    asked for, it is the time of the picture shown, which is up to a frame old."""

    default_bias = 0.0
    gapless = True
    STALE = 0.2     # a report older than this (or 2.5 pictures) is not carried forward
    STALL = 1.0     # ... and after this long without one the picture counts as standing still

    def __init__(self, mpv: Mpv, movie: str, listing: str, length: float, repeats: int,
                 now: Callable[[], float] = host_now, video_end: Optional[float] = None) -> None:
        super().__init__(mpv)
        self.video_end = video_end
        self.movie = movie
        self.listing = listing
        self.length = float(length)
        self.repeats = repeats
        self.now = now
        self._since = now()       # reports from before this say nothing about where it is now
        self._reloads = 0

    def position(self):
        report = self.mpv.time_pos
        if report is None:
            return None
        at, pos = report
        now = self.now()
        if at > self._since:
            if self._paused:
                return pos % self.length
            age = now - at
            if age <= max(self.STALE, 2.5 * self.frame_interval()):
                return (pos + age * self._speed) % self.length
        if not self._paused and now - self._since > self.STALL:
            return pos % self.length          # no new picture: let the controller see it fall behind
        return None

    def set_paused(self, p: bool) -> None:
        self._since = self.now()
        super().set_paused(p)

    def _last_picture(self) -> float:
        """The latest time a seek can ask for and still get this repeat's last picture: mpv shows the
        first picture at or after the time asked for, which past the last one is the next repeat's."""
        end = min(self.video_end or self.length, self.length)
        return max(0.0, end - 1.5 * (self.frame_interval() or 1.0 / 30))

    def seek(self, t: float) -> None:
        """To `t` in the movie: in the repeat that is nearest to where the picture is now."""
        t = max(0.0, min(t, self._last_picture()))
        report = self.mpv.time_pos
        k = 0 if report is None else round((report[1] - t) / self.length)
        if k < 0 or k > self.repeats - 3:     # near the end of the list: back to its start
            k = 0
        self._since = self.now()
        super().seek(k * self.length + t)

    def duration(self) -> float:
        return self.length if finite(self.mpv.get("duration")) else 0.0

    def reload(self) -> Optional[float]:
        """The movie file was replaced: list it again with its new length and open the list."""
        length = probe_duration(self.movie)
        if not length or length < MIN_LOOP:
            return None
        self.video_end = probe_video_end(self.movie)
        self._reloads += 1
        listing = f"{self.listing.split('.ffconcat')[0]}.ffconcat.{self._reloads}"
        try:
            repeats = write_repeats(listing, self.movie, length)
        except (OSError, ValueError) as e:
            log("could not list the replaced movie:", e)
            return None
        self.mpv.set("pause", True)
        self._paused = True
        self.mpv.command("loadfile", listing, "replace", timeout=10.0)
        self.length, self.repeats, self._fi = float(length), repeats, 0.0
        self.mpv.time_pos = None
        self._since = self.now()
        for _ in range(300):                       # up to 15 s for the new list to be open
            if self.mpv.get("path") == listing and finite(self.mpv.get("time-pos")):
                return self.length
            time.sleep(0.05)
        return None


class SequencePlayer(MpvPlayer):
    """Several movies, one after the other, shown to the controller as one movie as long as all of
    them (the timeline runs through them; the loop is the sum). mpv's playlist does the changing from
    one to the next without a stop, because it has opened the next movie already; only a seek into
    another movie (a restart) has to load it."""

    def __init__(self, mpv: Mpv, movies: list, durations: list) -> None:
        super().__init__(mpv)
        self.movies = list(movies)
        self._layout(durations)

    def _layout(self, durations: list) -> None:
        self.durs = [float(d) for d in durations]
        self.starts, t = [], 0.0
        for d in self.durs:
            self.starts.append(t)
            t += d
        self.total = t

    def _index(self) -> Optional[int]:
        v = self.mpv.get("playlist-pos")
        return int(v) if finite(v) and 0 <= v < len(self.movies) else None

    def locate(self, t: float) -> tuple:
        """(index of the movie, position in it) for a position on the whole length."""
        t = max(0.0, min(t, self.total - 0.001))
        for i in range(len(self.starts) - 1, -1, -1):
            if t >= self.starts[i]:
                return i, min(t - self.starts[i], max(0.0, self.durs[i] - 0.001))
        return 0, 0.0

    def position(self):
        i = self._index()
        v = self.mpv.get("time-pos")
        if i is None or not finite(v) or self._index() != i:      # between two movies: no reading
            return None
        return self.starts[i] + float(v)

    def duration(self) -> float:
        return self.total

    def boundaries(self) -> list:
        return self.starts[1:] + [self.total]

    def advance(self, index: int) -> None:
        self.mpv.command("playlist-play-index", int(index) % len(self.movies), timeout=2.0)

    def seek(self, t: float) -> None:
        i, local = self.locate(t)
        if self._index() != i:
            self.mpv.command("playlist-play-index", i, timeout=10.0)
            for _ in range(200):                                   # up to 5 s for it to be open
                if self._index() == i and finite(self.mpv.get("time-pos")):
                    break
                time.sleep(0.025)
            self._fi = 0.0
        self.mpv.command("seek", local, "absolute+exact")

    def reload(self) -> Optional[float]:
        """A movie file was replaced: open the whole sequence again (lengths may have changed)."""
        durs = [probe_duration(p) for p in self.movies]
        if not all(durs):
            return None
        self._layout(durs)
        self.mpv.set("pause", True)
        self._paused = True
        self.mpv.command("loadfile", self.movies[0], "replace", timeout=10.0)
        for p in self.movies[1:]:
            self.mpv.command("loadfile", p, "append", timeout=10.0)
        self._fi = 0.0
        time.sleep(0.3)
        for _ in range(300):
            if self.mpv.get("playlist-count") == len(self.movies) and finite(self.mpv.get("time-pos")) \
                    and self._index() == 0:
                return self.total
            time.sleep(0.05)
        return None

# ---------------------------------------------------------------- controller

@dataclass
class ControlStats:
    error: float = 0.0    # last reading (jumps by up to a frame: mpv reports whole frames)
    mean: float = 0.0     # smoothed error, what the speed is corrected by
    speed: float = 1.0
    restarts: int = 0
    holding: bool = False


class Controller:
    """Keeps the player on the timeline.

    mpv has no 'start at host time' call like AVPlayer, so: a restart seeks a little ahead,
    waits, and unpauses at the moment the timeline reaches that point. Small errors are taken
    out by nudging the speed (mpv changes speed without a stall); large ones restart.
    """

    TICK = 0.05
    LEAD = 0.5            # restart: seek this far ahead of now
    SOFT = 0.004          # mean error above this: correct with speed
    HARD = 0.25           # one error above this: restart
    MAX_NUDGE = 0.05      # speed 0.95 .. 1.05
    GAIN = 0.5            # speed = 1 + error / 2 s
    ARM = 0.2             # holding: show frame 0 this long before the loop point
    SEAM_MAX = 0.15       # the loop seek is sent at most this long before the loop point
    SEAM_MIN = 0.004      # below this the seek is not worth sending (mpv's own loop is used)
    SEAM_SKIP = 0.10      # after a loop point: from here ...
    SEAM_SPAN = 1.00      # ... for this long the lateness of the picture is measured
    SEAM_DEAD = 0.005     # a measured lateness below this is left alone (frames are read whole)
    SEAM_GAIN = 0.5
    SEAM_SHORT = 10.0     # a loop shorter than this is corrected on the mean of several loops ...
    SEAM_BATCH = 4        # ... this many; also the number of loops with the early seek judged together
    SEAM_BAD = 0.020      # those loops have not settled when their mean is further out than this ...
    SEAM_SPREAD = 0.025   # ... or they spread more than this;
    SEAM_STRIKES = 2      # this many times in a row switches the correction off
    LAG_DEAD = 0.03       # after a start, a lateness below this is left to the speed control
    LAG_GAIN = 0.9
    LAG_MAX = 1.0
    HOLD_DEAD = 0.008     # after a held last frame: a smaller error is left alone
    HOLD_GAIN = 0.5
    HOLD_MAX = 0.1

    def __init__(self, timeline: Timeline, player: PlayerAPI, *, pos_bias: Optional[float] = None,
                 now: Callable[[], float] = host_now,
                 sleep: Callable[[float], None] = time.sleep, seam: bool = True) -> None:
        self.timeline = timeline
        # The loop seam. mpv's own loop (loop-file) restarts the picture about a frame late, and the
        # speed control then takes a second or two to take that lateness out. So the controller
        # measures how late the picture is after each loop point and, from the next loop on, sends
        # the seek to frame 0 that much *before* the loop point (`seam_lead`), so that the first
        # frame comes on time. Used only when the loop is the movie's own length.
        self.seam = seam
        self.seam_lead = 0.0
        self.seam_sent = False
        self.last_want: Optional[float] = None
        self.measure_from = 0.0
        self.measure_until = 0.0
        self.measured: list[float] = []
        # The two kinds of loop are learned apart, because they do not come out alike: on a Raspberry
        # Pi 4 mpv's own loop was about 30 ms late, and a loop made by the seek was about as early as
        # the seek was sent. Mpv's own loops only decide whether the seek is wanted at all; how much
        # earlier it is sent is learned from the loops made by the seek, and never falls to nothing
        # (that would be the other kind of loop again, and the two would be taken in turn). If the
        # loops made by the seek do not settle, the correction is switched off (mpv's own loop) until
        # the movie is replaced.
        self.seek_loop = False            # the loop being measured was made by the early seek
        self.own_means: list[float] = []
        self.seek_means: list[float] = []
        self.judged: list[float] = []
        self.strikes = 0
        self.seam_off = False
        # The start lag. With a real display (vo=gpu on the Raspberry Pi) the first picture comes
        # a good fraction of a second after the unpause, so a restart that unpauses on time is
        # that late, and the late start looks like a big error that causes another restart. The
        # lateness seen at the first reading after a start is learned, and the next restart seeks
        # that much further ahead.
        self.start_lag = 0.0
        self.lag_pending = False
        # Gapless player, held last frame: the picture is already open, so it moves on sooner than the
        # unpause asks; the unpause is sent this much after the loop point (learned, may be negative).
        self.hold_lag = 0.0
        self.hold_pending = False
        self.reload_pending = False       # the movie file was replaced: open it at the next loop point
        # A sequence of movies: mpv goes over from one movie to the next about 0.1 s late (it opens the
        # next one at the end of the last). The lateness is measured after every boundary and the
        # change is sent that much earlier from the next time on (the last picture of the old movie is
        # cut short instead of the new one coming late). One lead for each boundary.
        self.bound_lead: dict = {}
        self.bound_sent: dict = {}
        self.measure_k: Optional[int] = None
        self.player = player
        self.pos_bias = pos_bias
        self.now = now
        self.sleep = sleep
        self.stats = ControlStats()
        self.epoch: Optional[int] = None
        self.ema = 0.0
        self.correcting = False
        self.settle_until = 0.0

    def _holds(self, s: Schedule, dur: float) -> bool:
        """The common loop is longer than this movie: its last frame is held until the loop
        point. (When the loop is the movie's own length, mpv loops by itself.)"""
        return self.timeline.period(s, dur) > dur + 0.02

    def _holding(self, pos: float, dur: float) -> bool:
        return dur > 0 and pos >= dur - 0.05

    def _bias(self) -> float:
        # mpv's time-pos is the shown frame's time; on average the timeline is half a frame on.
        if self.pos_bias is not None:
            return self.pos_bias
        if self.player.default_bias is not None:
            return self.player.default_bias
        return self.player.frame_interval() / 2

    def tick(self) -> None:
        s, off, dur = self.timeline.snapshot()
        if s is None or off is None or dur <= 0:
            return
        new_epoch = s.epoch != self.epoch
        self.epoch = s.epoch
        now = self.now()
        want = self.timeline.loop_position(now)
        if want is None:
            return
        holds = self._holds(s, dur)
        period = self.timeline.period(s, dur)
        bounds = self.player.boundaries() if self.seam else []
        if bounds and holds:
            bounds = bounds[:-1]              # the way round is the common loop's, not the player's
        if new_epoch:
            self.measured = []
            self.own_means, self.seek_means, self.judged = [], [], []
            self.measure_until = 0.0
            self.seam_sent = False
            self.bound_sent = {}
            self.measure_k = None
        elif bounds and self.last_want is not None and any(self.last_want < b <= want for b in bounds[:-1]):
            k = next(i for i, b in enumerate(bounds[:-1]) if self.last_want < b <= want)
            self.bound_sent[k] = False
            self.measure_k = k
            self.measured = []
            self.measure_from = now + self.SEAM_SKIP
            self.measure_until = now + self.SEAM_SKIP + self.SEAM_SPAN
        elif self.last_want is not None and period > 0 and want < self.last_want - period / 2:
            # The timeline went round the loop point.
            if self.reload_pending:
                self._reload()
                return
            self.seek_loop = self.seam_sent
            self.seam_sent = False
            self.measured = []
            self.measure_from = now + self.SEAM_SKIP
            self.measure_until = now + self.SEAM_SKIP + self.SEAM_SPAN
            if bounds:
                self.bound_sent[len(bounds) - 1] = False
                self.measure_k = len(bounds) - 1 if len(bounds) == len(self.player.boundaries()) else None
        self.last_want = want

        if not s.playing:
            if self.reload_pending:
                self._reload()
                return
            self.player.set_speed(1.0)
            if not self.player.paused():
                self.player.set_paused(True)
            if new_epoch:
                self.player.seek(min(want, max(0.0, dur - 0.001)))
            return

        if holds and self._holding(want, dur) and not new_epoch:
            self.stats.holding = True
            self.stats.error = 0.0
            if not self.player.paused():
                self.player.set_paused(True)
                self.player.seek(max(0.0, dur - 0.001))
            # Close to the loop point: show frame 0 (paused) and start exactly on it.
            to_loop = self.timeline.period(s, dur) - want
            if to_loop <= self.ARM:
                self.player.seek(0.0)
                self.sleep(max(0.0, to_loop + self.hold_lag - (self.now() - now)))
                self.player.set_paused(False)
                self.hold_pending = self.player.gapless
                self.settle_until = self.now() + 0.3
                self.stats.holding = False
            return
        self.stats.holding = False

        if new_epoch or self.player.paused():
            self.restart()
            return
        if now < self.settle_until:
            return

        if bounds and period > 0:
            n_movies = len(self.player.boundaries())
            for k, b in enumerate(bounds):
                lead = self.bound_lead.get(k, self.seam_lead)
                if lead < self.SEAM_MIN or self.bound_sent.get(k):
                    continue
                to_b = (period if k == n_movies - 1 else b) - want
                if 0 < to_b - lead <= self.TICK + 0.005 or 0 < to_b <= lead:
                    wait = to_b - lead - (self.now() - now)
                    if wait > 0:
                        self.sleep(wait)
                    self.player.advance((k + 1) % n_movies)
                    self.bound_sent[k] = True
                    self.settle_until = self.now() + lead + self.SEAM_SKIP
                    return

        if self.seam and not self.seam_off and not holds and not bounds and period > 0 and not self.seam_sent and self.seam_lead >= self.SEAM_MIN:
            to_loop = period - want
            if 0 < to_loop - self.seam_lead <= self.TICK + 0.005 or 0 < to_loop <= self.seam_lead:
                wait = to_loop - self.seam_lead - (self.now() - now)
                if wait > 0:
                    self.sleep(wait)
                self.player.seek(0.0)          # playing: the picture goes back to frame 0 by itself
                self.seam_sent = True
                self.settle_until = self.now() + self.SEAM_SKIP
                return

        t0 = self.now()
        pos = self.player.position()
        t1 = self.now()
        if pos is None:
            return
        want = self.timeline.loop_position((t0 + t1) / 2)
        if want is None or (holds and self._holding(want, dur)):
            return
        err = pos + self._bias() - want
        period = self.timeline.period(s, dur)
        if period > 0:   # shortest way around the loop point
            if err > period / 2:
                err -= period
            if err < -period / 2:
                err += period
        self.stats.error = err
        if self.hold_pending:
            self.hold_pending = False
            if self.HOLD_DEAD < abs(err) <= self.HARD:
                self.hold_lag = max(-self.HOLD_MAX, min(self.HOLD_MAX, self.hold_lag + self.HOLD_GAIN * err))
        if self.lag_pending:
            self.lag_pending = False
            if abs(err) > self.LAG_DEAD:
                self.start_lag = max(-0.5, min(self.LAG_MAX, self.start_lag - self.LAG_GAIN * err))
        self.ema = self.ema * 0.8 + err * 0.2
        self.stats.mean = self.ema
        if self.seam and (bounds or (not holds and not self.seam_off)):
            if self.measure_from <= now <= self.measure_until:
                self.measured.append(err)
            if self.measured and now > self.measure_until:
                self._learn_seam(period)
            if self.measure_from <= now <= self.measure_until:
                # Not now: the speed would change the lateness that is being measured.
                self.player.set_speed(1.0)
                self.stats.speed = 1.0
                return
        if abs(err) > self.HARD:
            self.restart()
            return
        # Start correcting above SOFT, keep on until the mean error is nearly gone (hysteresis,
        # so the speed does not flip on and off at the threshold).
        if abs(self.ema) > self.SOFT:
            self.correcting = True
        elif abs(self.ema) < self.SOFT / 4:
            self.correcting = False
        speed = 1.0
        if self.correcting:
            speed += max(-self.MAX_NUDGE, min(self.MAX_NUDGE, -self.ema * self.GAIN))
        self.player.set_speed(speed)
        self.stats.speed = speed

    def _reload(self) -> None:
        """Open the replaced movie file; the next tick starts it on the timeline again."""
        self.reload_pending = False
        d = self.player.reload()
        if d and d > 0:
            with self.timeline.lock:
                self.timeline.duration = d
        self.epoch = None
        self.last_want = None
        self.ema = 0.0
        self.correcting = False
        self.measured = []
        self.seam_sent = False
        self.seam_lead = 0.0              # another movie: learn its seam from the start
        self.seam_off = False
        self.seek_loop = False
        self.own_means, self.seek_means, self.judged = [], [], []
        self.strikes = 0
        self.bound_lead = {}
        self.lag_pending = False
        self.hold_lag = 0.0
        self.hold_pending = False

    def _learn_seam(self, period: float) -> None:
        """How late was the picture after the loop point? Send the next loop seek that much earlier
        (or later, if it was early). Small errors are left alone: mpv reports whole frames, so the
        mean of a few readings is only good to about a third of a frame."""
        errs, self.measured = self.measured, []
        if len(errs) < 3:
            return
        mean = sum(errs) / len(errs)
        if self.measure_k is None:        # one movie looping
            self._learn_loop(mean, self.SEAM_BATCH if period < self.SEAM_SHORT else 1)
            return
        if abs(mean) < self.SEAM_DEAD:    # a change of movie in a sequence
            return
        k = self.measure_k
        cur = self.bound_lead.get(k, self.seam_lead)
        self.bound_lead[k] = min(self.SEAM_MAX, max(0.0, cur - self.SEAM_GAIN * mean))
        self.seam_lead = self.bound_lead[k]       # a start for the boundaries not measured yet

    def _learn_loop(self, mean: float, batch: int) -> None:
        """One loop's lateness. `seam_lead` 0 means mpv's own loop."""
        def lead(x: float) -> float:
            return min(self.SEAM_MAX, max(self.SEAM_MIN, x))
        if not self.seek_loop:
            if self.seam_lead > 0:        # the seek was wanted but not sent: says nothing about it
                return
            self.own_means.append(mean)
            if len(self.own_means) >= batch:
                own = sum(self.own_means) / len(self.own_means)
                self.own_means = []
                if own < -self.SEAM_DEAD:         # mpv's own loop is late: try the early seek
                    self.seam_lead = lead(-self.SEAM_GAIN * own)
            return
        self.judged.append(mean)
        if len(self.judged) >= self.SEAM_BATCH:
            self._judge_seam()
            if self.seam_off:
                return
        self.seek_means.append(mean)
        if len(self.seek_means) >= batch:
            m = sum(self.seek_means) / len(self.seek_means)
            self.seek_means = []
            if abs(m) >= self.SEAM_DEAD:
                self.seam_lead = lead(self.seam_lead - self.SEAM_GAIN * m)

    def _judge_seam(self) -> None:
        means, self.judged = self.judged, []
        mean = sum(means) / len(means)
        spread = math.sqrt(sum((m - mean) ** 2 for m in means) / len(means))
        if abs(mean) <= self.SEAM_BAD and spread <= self.SEAM_SPREAD:
            self.strikes = 0
            return
        self.strikes += 1
        if self.strikes >= self.SEAM_STRIKES:
            self.seam_off = True
            self.seam_lead = 0.0
            log("loop seam correction off: it did not settle (mean %+.0f ms, spread %.0f ms); "
                "mpv's own loop is used" % (mean * 1000, spread * 1000))

    def restart(self) -> None:
        """Seek ahead, wait, unpause exactly when the timeline reaches that point."""
        s, off, dur = self.timeline.snapshot()
        if s is None or off is None or dur <= 0:
            return
        start_local = self.now() + self.LEAD
        start_local = max(start_local, s.anchorHost - off)   # a play announced ahead: start then
        pos = self.timeline.loop_position(start_local)
        if pos is None:
            return
        self.ema = 0.0
        self.correcting = False
        self.player.set_speed(1.0)
        self.stats.speed = 1.0
        if not self.player.paused():
            self.player.set_paused(True)
        if self._holds(s, dur) and self._holding(pos, dur):
            self.player.seek(max(0.0, dur - 0.001))
            return
        self.stats.restarts += 1
        target = pos + self.start_lag
        period = self.timeline.period(s, dur)
        if period > 0:
            target = math.fmod(target, period)
        self.player.seek(max(0.0, min(target, dur - 0.001)))
        wait = start_local - self.now()
        if wait < 0:      # the seek took longer than the lead: try again next tick
            return
        self.sleep(wait)
        self.player.set_paused(False)
        self.settle_until = self.now() + 0.3
        self.lag_pending = True

    def run(self, stop: threading.Event) -> None:
        while not stop.is_set():
            try:
                self.tick()
            except Exception as e:
                log("control error:", e)
            stop.wait(self.TICK)


# ---------------------------------------------------------------- footage

def footage_source(o: dict, from_beacon: Callable[[], Optional[tuple]]) -> Callable[[], Optional[tuple]]:
    """Where the footage is: the address in the settings (`footageFrom`, any master), else what the
    master's beacon says."""
    if o.get("footageFrom"):
        host, port = footage.parse_source(str(o["footageFrom"]))
        return lambda: (host, port, None)
    return from_beacon


def screen_connected(sysfs: str = "/sys/class/drm") -> bool:
    """Is a screen plugged in, as far as the kernel knows? True when it cannot be told (no connectors
    listed, as off Linux). A "Writeback" connector is not a screen and always says "unknown"."""
    states = []
    for path in glob.glob(os.path.join(sysfs, "card*-*", "status")):
        if "Writeback" in os.path.basename(os.path.dirname(path)):
            continue
        try:
            with open(path) as f:
                states.append(f.read().strip())
        except OSError:
            continue
    return not states or any(x != "disconnected" for x in states)


def draws_to_screen(o: dict) -> bool:
    """mpv draws straight to the screen (DRM)."""
    return any(a in ("--gpu-context=drm", "--vo=drm") for a in o["mpvArgs"])


def connected_screens(sysfs: str = "/sys/class/drm") -> dict:
    """The screens plugged in now: connector name -> a digest of what the screen says about itself (EDID)."""
    found = {}
    for path in glob.glob(os.path.join(sysfs, "card*-*", "status")):
        folder = os.path.dirname(path)
        try:
            with open(path) as f:
                if f.read().strip() != "connected":
                    continue
        except OSError:
            continue
        try:
            with open(os.path.join(folder, "edid"), "rb") as f:
                edid = f.read()
        except OSError:
            edid = b""
        found[os.path.basename(folder)] = hashlib.sha256(edid).hexdigest()
    return found


class ScreenWatch:
    """Tells when the screen was changed or plugged in again, so the picture has to be opened again: mpv
    keeps the display mode of the screen it started with. A change counts when it has stayed the same for
    a few looks (`settle`, one a second); while nothing is plugged in, the box just goes on."""

    def __init__(self, start: dict, settle: int = 3, gone: int = 2) -> None:
        self.start, self.settle, self.gone = start, settle, gone
        self.empty = self.same = 0
        self.unplugged = False
        self.last: Optional[dict] = None

    def step(self, now: dict) -> bool:
        if not now:
            self.empty += 1
            self.same = 0
            self.unplugged = self.unplugged or self.empty >= self.gone
            return False
        self.empty = 0
        if now == self.start and not self.unplugged:
            self.same = 0
            return False
        self.same = self.same + 1 if now == self.last else 1
        self.last = now
        return self.same >= self.settle


def wait_for_screen(o: dict, stop: threading.Event, sysfs: str = "/sys/class/drm",
                    poll: float = 2.0, settle: float = 2.0) -> bool:
    """mpv drawing straight to the screen (DRM) cannot start without one, and ending here would only
    have systemd start us again and again: stay, and look every few seconds. True when the box can go
    on, False when stopped first."""
    if not draws_to_screen(o):
        return not stop.is_set()
    if screen_connected(sysfs):
        return not stop.is_set()
    log("no screen found (nothing connected on HDMI): waiting for one")
    while not stop.is_set():
        if screen_connected(sysfs):
            stop.wait(settle)                 # the screen's list of modes comes a moment later
            if screen_connected(sysfs):
                log("screen found")
                return not stop.is_set()
        stop.wait(poll)
    return False


def wait_for_footage(o: dict, movie: str, reader: "Reader", stop: threading.Event,
                     poll: float = 1.0) -> bool:
    """The movie file is not here: be a follower that only listens for the master's footage and takes the
    movie when the master offers it. True when the file is there, False when stopped first."""
    directory = os.path.dirname(os.path.abspath(movie))
    label = os.path.basename(movie)
    fetcher = footage.Fetcher(directory, lambda: [label], fetch_all=o["fetchAll"], limit_mbps=float(o["fetchMBps"]),
                              reserve=int(o["fetchReserveMB"]) * 1024 * 1024, log=log)
    report = make_report(name=o["name"], file_label=label, seat=o["seat"], version=f"syncbox-{VERSION}",
                         stats=lambda: (None, True), power=lambda: None, extra_warn=fetcher.warn)
    follower = Follower(reader, Timeline(), file_label=label, report=report,
                        broadcast=o["broadcast"])
    ref = footage_source(o, follower.footage_ref)
    threading.Thread(target=fetcher.poll, args=(ref, 0.5), daemon=True, name="footage-first").start()
    log(f"{label} is not here yet: waiting for the master to hand it over")
    last = ""
    try:
        while not stop.is_set():
            if os.path.isfile(movie):
                return True
            st = fetcher.snapshot().get(label)
            line = "no master with footage yet" if not st else \
                f"{st['state']} {st.get('done', 0) * 100 // max(1, st.get('total', 1))}%"
            if line != last and (st is None or st["state"] != "fetching" or int(time.time()) % 5 == 0):
                log("footage:", line)
                last = line
            stop.wait(poll)
        return False
    finally:
        fetcher.stop()
        follower.stop()


# ---------------------------------------------------------------- display mode (auto)

@dataclass
class DisplayMode:
    index: int
    width: int
    height: int
    refresh: float
    interlaced: bool = False

    def label(self) -> str:
        return f"{self.width}x{self.height}{'i' if self.interlaced else ''}@{self.refresh:.2f}"


def parse_drm_modes(text: str) -> list[DisplayMode]:
    """The modes of the connected screen, from `mpv --drm-mode=help`:
    '  Mode 3: 1920x1080 (1920x1080@60.00Hz)' (an interlaced one reads '1920x1080i (...)')."""
    out = []
    for m in re.finditer(r"Mode\s+(\d+):\s+(\d+)x(\d+)(i?)\s+\((\d+)x(\d+)@([\d.]+)Hz\)", text):
        out.append(DisplayMode(int(m.group(1)), int(m.group(2)), int(m.group(3)),
                               float(m.group(7)), m.group(4) == "i"))
    return out


def choose_display_mode(modes: list[DisplayMode], fps: Optional[float],
                        vw: Optional[int], vh: Optional[int]) -> Optional[DisplayMode]:
    """The mode that shows this movie evenly on this screen, or None (then the screen's own
    preferred mode is used).

    - A refresh rate that is a whole multiple of the movie's frame rate (30 fps on 60 Hz, 25 on 50,
      24 on 48/72): every frame is shown equally long. A mismatch (30 fps on 50 Hz) is what looks
      like stutter. At least 48 Hz is preferred; a slower one only when nothing else fits.
    - Progressive modes only (unless there are none).
    - The shape of the screen: the modes with the screen's own picture shape (its first, preferred
      mode: 21:9 for a wide monitor, 4:3 for an old projector) come first. A 16:9 mode on a 21:9
      monitor would be stretched wide by the monitor; with a 21:9 mode mpv puts black bars at the sides
      of the 16:9 movie instead, so nothing is distorted.
    - The smallest picture that is at least as big as the movie (less to draw), else the biggest.
    """
    if not modes:
        return None
    pool = [m for m in modes if not m.interlaced] or list(modes)

    def multiple(m: DisplayMode) -> bool:
        if not fps or fps <= 0:
            return False
        k = round(m.refresh / fps)
        return k >= 1 and abs(m.refresh - k * fps) / m.refresh < 0.0015

    fits = [m for m in pool if multiple(m)]
    if fps and fps > 0 and not fits:
        return None          # nothing evens out: leave it to the screen's preferred mode
    if not fps:
        fits = [m for m in pool if m.refresh >= 59.0] or pool
    fast = [m for m in fits if m.refresh >= 48.0]
    fits = fast or fits
    native = next((m for m in modes if not m.interlaced), modes[0])      # the screen's preferred mode
    shape = native.width / native.height
    same_shape = [m for m in fits if abs(m.width / m.height - shape) / shape < 0.025]
    fits = same_shape or fits              # (none with the screen's shape that evens out: the others)
    area = (vw or 0) * (vh or 0)

    def off(m: DisplayMode) -> float:     # how far from an exact multiple (29.97 fps: 59.94 Hz)
        return abs(m.refresh - round(m.refresh / fps) * fps) if fps and fps > 0 else abs(m.refresh - 60.0)

    big = [m for m in fits if m.width * m.height >= area]
    if big:
        return min(big, key=lambda m: (m.width * m.height, off(m), m.index))
    return max(fits, key=lambda m: (m.width * m.height, -off(m), -m.index))


def probe_movie(path: str) -> tuple[Optional[float], Optional[int], Optional[int]]:
    """Frame rate and size of the first video stream (ffprobe), or Nones."""
    try:
        r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                            "stream=r_frame_rate,width,height", "-of", "json", path],
                           capture_output=True, text=True, timeout=15)
        st = json.loads(r.stdout)["streams"][0]
        num, _, den = str(st.get("r_frame_rate", "0/1")).partition("/")
        fps = float(num) / float(den or 1) if float(den or 1) else None
        return (fps if fps and fps > 0 else None), int(st["width"]), int(st["height"])
    except (OSError, ValueError, KeyError, IndexError, subprocess.SubprocessError):
        return None, None, None


def list_drm_modes(binary: str = "mpv") -> list[DisplayMode]:
    """Ask mpv which modes the connected screen has (mpv opens the screen for a moment)."""
    try:
        r = subprocess.run([binary, "--no-config", "--vo=gpu", "--gpu-context=drm", "--drm-mode=help",
                            "--idle=once", "--really-quiet", "--msg-level=all=info"],
                           capture_output=True, text=True, timeout=20)
        modes = parse_drm_modes(r.stdout + r.stderr)
        if not modes:
            log_mpv_output(f"mpv gave no list of modes (it ended with {r.returncode})", r.stdout + r.stderr)
        return modes
    except (OSError, subprocess.SubprocessError) as e:
        log("mpv gave no list of modes:", e)
        return []


def log_mpv_output(why: str, text: str, lines: int = 12) -> None:
    """Put what mpv said into the log, the last lines of it."""
    said = [x.strip() for x in text.splitlines() if x.strip()]
    log(why + (": it said nothing" if not said else ", and said:"))
    for line in said[-lines:]:
        log("  mpv:", line[:300])


def apply_display_mode(o: dict, movie: str) -> None:
    """Add --drm-mode to mpv's options when the movie goes to a screen through DRM and the
    settings do not already name a mode. o["displayMode"]: "auto" (default), "preferred" (leave
    the screen's own mode), or a mode such as "1920x1080@60"."""
    args = o["mpvArgs"]
    if not any(a.startswith("--gpu-context=drm") for a in args) or any(a.startswith("--drm-mode") for a in args):
        return
    want = str(o.get("displayMode", "auto"))
    if want in ("preferred", "off", ""):
        return
    if want != "auto":
        args.append(f"--drm-mode={want}")
        log(f"display mode: {want} (from the settings)")
        return
    modes = list_drm_modes(o["mpv"])
    if not modes:
        log("display mode: the screen's modes could not be read; its own mode is used")
        return
    fps, vw, vh = probe_movie(movie)
    pick = choose_display_mode(modes, fps, vw, vh)
    if pick is None:
        log(f"display mode: nothing fits {fps} fps evenly; the screen's own mode is used")
        return
    args.append(f"--drm-mode={pick.index}")
    log(f"display mode: {pick.label()} (movie {vw}x{vh} at {fps} fps; screen has {len(modes)} modes)")


# ---------------------------------------------------------------- Bonjour (machines that cannot broadcast)

BONJOUR_TYPE = "_syncplayer-here._udp"    # docs/protocol.md "Presence over Bonjour"
BONJOUR_EVERY = 5.0                        # seconds between two looks
BONJOUR_TIMEOUT = 8.0


def _unescape(text: str) -> str:
    """avahi-browse -p writes a byte it escapes as \\DDD (decimal) and a backslash or quote with a backslash."""
    out, i = bytearray(), 0
    raw = text.encode("utf-8", "replace")
    while i < len(raw):
        c = raw[i]
        if c == 0x5C and i + 1 < len(raw):
            if raw[i + 1:i + 4].isdigit() and len(raw[i + 1:i + 4]) == 3:
                out.append(min(255, int(raw[i + 1:i + 4])))
                i += 4
                continue
            out.append(raw[i + 1])
            i += 2
            continue
        out.append(c)
        i += 1
    return out.decode("utf-8", "replace")


def _txt_fields(text: str) -> dict:
    """The "key=value" strings of a resolved line's TXT part (each in double quotes)."""
    fields, i = {}, 0
    while i < len(text):
        if text[i] != '"':
            i += 1
            continue
        j, item = i + 1, []
        while j < len(text) and text[j] != '"':
            if text[j] == "\\" and j + 1 < len(text):
                item.append(text[j:j + 2])
                j += 2
            else:
                item.append(text[j])
                j += 1
        i = j + 1
        key, eq, value = _unescape("".join(item)).partition("=")
        if eq and key and key not in fields:
            fields[key] = value
    return fields


def parse_avahi(output: str) -> list:
    """The machines in the output of `avahi-browse -rpt _syncplayer-here._udp`, one entry for each
    service name (a machine on several interfaces, or as IPv4 and IPv6, is one). Lines that start
    with `=` are resolved services; `-` lines (a service that went away) take it out again; the rest
    is left alone. Each entry: name, os, ver, seat, sc (bool or None), screens (int or None), address."""
    found: dict = {}
    for line in output.splitlines():
        parts = line.split(";", 9)
        if line.startswith("-;") and len(parts) >= 5:
            found.pop(_unescape(parts[3]), None)
            continue
        if not line.startswith("=;") or len(parts) < 9 or parts[4] != BONJOUR_TYPE:
            continue
        service = _unescape(parts[3])
        txt = _txt_fields(parts[9]) if len(parts) > 9 else {}
        address = parts[7]
        e = found.setdefault(service, {"name": None, "os": None, "ver": None, "seat": None, "sc": None,
                                       "screens": None, "address": None, "_v4": False})
        e["name"] = txt.get("n") or e["name"] or service
        for key in ("os", "ver", "seat"):
            if txt.get(key):
                e[key] = txt[key]
        if txt.get("sc") in ("0", "1"):
            e["sc"] = txt["sc"] == "1"
        if txt.get("screens", "").isdigit():
            e["screens"] = int(txt["screens"])
        v4 = parts[2] == "IPv4"
        if address and (e["address"] is None or (v4 and not e["_v4"])):
            e["address"], e["_v4"] = address, v4
    machines = []
    for e in found.values():
        e.pop("_v4")
        machines.append(e)
    return sorted(machines, key=lambda m: (m["name"] or "").lower())


class BonjourWatch:
    """Looks for the iPhones and iPads that say they are here over Bonjour (they cannot broadcast `h`),
    every few seconds, with avahi-browse. Listening only. Without avahi-browse, or when it fails,
    the list is empty and `available` is False; playing goes on whatever happens here."""

    def __init__(self, run: Optional[Callable[[], str]] = None) -> None:
        self.run = run or self._avahi
        self.lock = threading.Lock()
        self.available = False
        self.machines: list = []
        self.reason = "not looked yet"

    @staticmethod
    def _avahi() -> str:
        r = subprocess.run(["avahi-browse", "-rpt", BONJOUR_TYPE], capture_output=True, text=True,
                           timeout=BONJOUR_TIMEOUT)
        if r.returncode != 0:
            raise RuntimeError(f"avahi-browse ended with {r.returncode}")
        return r.stdout

    def look(self) -> None:
        try:
            machines = parse_avahi(self.run())
            ok, reason = True, ""
        except FileNotFoundError:
            machines, ok, reason = [], False, "avahi-browse is not installed"
        except (OSError, RuntimeError, subprocess.SubprocessError, ValueError) as e:
            machines, ok, reason = [], False, str(e)[:100]
        with self.lock:
            self.machines, self.available, self.reason = machines, ok, reason

    def snapshot(self) -> dict:
        with self.lock:
            return {"available": self.available, "reason": self.reason,
                    "machines": [dict(m) for m in self.machines]}

    def loop(self, stop: threading.Event) -> None:
        while not stop.is_set():
            try:
                self.look()
            except Exception as e:      # whatever it is, it must not reach the player
                with self.lock:
                    self.machines, self.available, self.reason = [], False, str(e)[:100]
            stop.wait(BONJOUR_EVERY)


# ---------------------------------------------------------------- status page (data)

def box_status(*, name: str, label: str, node, timeline: Timeline, stats: ControlStats, mpv,
               system, footage_info: Callable[[], Optional[dict]] = lambda: None,
               bonjour: Optional[BonjourWatch] = None) -> dict:
    """What the status page shows. Only reads; the player is not touched."""
    s, _, dur = timeline.snapshot()
    pos = timeline.loop_position(host_now())
    d = {"name": name, "version": VERSION, "movie": label,
         "role": "follower" if isinstance(node, Follower) else "standalone" if isinstance(node, Standalone) else "master",
         "sync": not isinstance(node, Standalone),
         "playing": bool(s is not None and s.playing),
         "position": pos, "loop": timeline.period(s, dur) if dur > 0 else None,
         "meanMs": stats.mean * 1000, "errorMs": stats.error * 1000, "speed": stats.speed,
         "restarts": stats.restarts, "holding": stats.holding, "mpvAlive": bool(mpv.alive)}
    if isinstance(node, Follower):
        _, rtt, ready = node.stats()
        with node.lock:
            addr = node.master_addr
            d["masterName"] = node.master_name or (addr[0] if addr else None)
            d["masterAddress"] = addr[0] if addr else None
            d["masterFile"] = node.master_file
        d["masterAlive"] = node.master_alive
        d["clockReady"] = bool(ready)
        d["rttMs"] = rtt * 1000 if ready else None
    for key, prop in (("hwdec", "hwdec-current"), ("videoOutput", "current-vo"),
                      ("dropped", "frame-drop-count"), ("decoderDropped", "decoder-frame-drop-count")):
        d[key] = mpv.command("get_property", prop, timeout=0.5) if mpv.alive else None
    d.update(system.read())
    try:
        d["footage"] = footage_info()
    except Exception:
        d["footage"] = None
    try:
        d["bonjour"] = bonjour.snapshot() if bonjour is not None else None
    except Exception:
        d["bonjour"] = None
    return d


def open_gapless(o: dict, movie: str, directory: str) -> Optional[tuple]:
    """mpv on the movie repeated without a stop, and its player; None when that cannot be done (the
    movie is then looped by mpv itself, as before)."""
    length = probe_duration(movie)
    if not length or length < MIN_LOOP:
        log("loop: no length of the movie from ffprobe; it is looped by mpv itself")
        return None
    listing = os.path.join(directory, "repeat.ffconcat")
    mpv = None
    try:
        repeats = write_repeats(listing, movie, length)
        # safe=0: the list names the movie by its whole path
        # The list is hours long and mpv would read ahead into it as far as its cache allows
        # (hundreds of MB for a movie of a few seconds), so the cache is kept small.
        mpv = Mpv(listing, mpv_args=["--demuxer-lavf-o-append=safe=0", "--demuxer-max-bytes=64MiB",
                                     "--demuxer-max-back-bytes=32MiB"] + o["mpvArgs"], audio=o["audio"],
                  loop_file=True, binary=o["mpv"], volume=o["volume"], audio_device=o["audioDevice"], volume_r=o["volumeR"])
        player = GaplessPlayer(mpv, movie, listing, length, repeats, video_end=probe_video_end(movie))
        for _ in range(100):
            if player.duration() > 0:
                mpv.observe_time()
                return mpv, player
            if not mpv.alive:
                break
            time.sleep(0.05)
        log("mpv did not open the repeated list; the movie is looped by mpv itself")
    except (OSError, ValueError, RuntimeError) as e:
        log("could not play the movie as a repeated list; it is looped by mpv itself:", e)
    if mpv is not None:
        mpv.close()
    return None


def grab_frame(mpv, path: str) -> bool:
    """The movie's current frame as a JPEG. Asked for asynchronously so that the sync control's
    commands do not wait behind the JPEG encoder."""
    m = mpv.request(["screenshot-to-file", path, "video"], timeout=3.0, run_async=True)
    return m is not None and m.get("error") == "success"


def sync_sample(node, timeline: Timeline, stats: ControlStats) -> Optional[float]:
    """One point of the graph (ms); None while there is nothing to compare with."""
    s, off, _ = timeline.snapshot()
    if s is None or off is None or not s.playing:
        return None
    if isinstance(node, Follower) and not node.master_alive:
        return None
    return stats.mean * 1000


# ---------------------------------------------------------------- app

def load_config(path: Optional[str]) -> dict:
    if not path:
        return {}
    with open(path, encoding="utf-8") as f:
        c = json.load(f)
    if not isinstance(c, dict):
        raise SystemExit(f"{path}: the settings must be a JSON object")
    base = os.path.dirname(os.path.abspath(path))
    if isinstance(c.get("movie"), str) and not os.path.isabs(c["movie"]):
        c["movie"] = os.path.join(base, c["movie"])
    if isinstance(c.get("sequence"), list):
        c["sequence"] = [x if os.path.isabs(x) else os.path.join(base, x) for x in c["sequence"] if isinstance(x, str)]
    return c


def parse_args(argv=None):
    p = argparse.ArgumentParser(description="SyncBox: play a movie in sync with SyncPlayer Macs.")
    p.add_argument("movie", nargs="?", help="movie file (or set 'movie' in the settings file)")
    p.add_argument("--config", help="settings file (JSON); command-line options win")
    role = p.add_mutually_exclusive_group()
    role.add_argument("--master", action="store_true", help="be the master (plays on start)")
    role.add_argument("--follower", action="store_true", help="follow a master (default)")
    p.add_argument("--name", help="name shown on the Macs (default: host name)")
    p.add_argument("--broadcast", help=f"address for beacons and follower presence (default {DEFAULT_BROADCAST})")
    p.add_argument("--to", action="append", default=None, help="extra address the master sends to")
    p.add_argument("--loop", type=float, default=None, help="master: fixed common loop length (s)")
    p.add_argument("--own-loop", action="store_true", help="master: each movie loops by its own length")
    p.add_argument("--no-autoplay", action="store_true", help="master: do not start playing")
    p.add_argument("--sequence", metavar="A.mp4,B.mp4", help="play these movies one after the other along the timeline, "
                   "without a stop between them (the common loop is the sum of their lengths)")
    p.add_argument("--audio", action="store_true", help="play the movie's sound")
    p.add_argument("--volume", type=float, default=None, help="sound volume 0..1 (default 1)")
    p.add_argument("--volume-r", type=float, default=None, help="right channel volume 0..1 (default: the same as --volume)")
    p.add_argument("--audio-device", default=None,
                   help="mpv audio device, e.g. alsa/plughw:CARD=vc4hdmi0 or bluez/... (see: mpv --audio-device=help)")
    p.add_argument("--log", action="store_true", help="print error, speed and clock once a second")
    p.add_argument("--mpv", default=None, help="mpv binary")
    p.add_argument("--mpv-arg", action="append", default=None, help="extra mpv option (repeatable)")
    p.add_argument("--pos-bias", type=float, default=None, help="seconds added to mpv's time-pos")
    p.add_argument("--no-seam", action="store_true", help="do not send the loop seek early (mpv's own loop only)")
    p.add_argument("--no-gapless", action="store_true", help="loop one movie with mpv's own loop, not as a repeated list")
    p.add_argument("--share", metavar="DIR", help="master: hand the files of this folder to the followers (footage sharing)")
    p.add_argument("--footage-port", type=int, default=None, help="TCP port of footage sharing (default 47802)")
    p.add_argument("--footage-from", metavar="HOST[:PORT]", help="follower: take the footage from this address (any master)")
    p.add_argument("--no-fetch", action="store_true", help="follower: do not take the movie from the master")
    p.add_argument("--fetch-all", action="store_true", help="follower: take every file the master lists")
    p.add_argument("--mode", help="screen mode: auto (default), preferred, or a mode such as 1920x1080@60")
    p.add_argument("--seat", help="the seat this box is, when the show has several (shown on the Macs)")
    p.add_argument("--sync", dest="sync", action="store_true", default=None,
                   help="Sync: take part in sync (the default)")
    p.add_argument("--no-sync", dest="sync", action="store_false",
                   help="No-Sync: open no sync port, send and hear nothing, play the movie alone")
    p.add_argument("--passphrase", default=None, help="the room's passphrase, XXXX-XXXX-XX (or `passphrase` in the settings file); "
                   "Sync needs it, without it the box plays alone")
    p.add_argument("--web", type=int, default=None, help="status page port (default 8047; 0: off)")
    p.add_argument("--no-web-frame", action="store_true", help="no picture on the status page")
    p.add_argument("--version", action="version", version=VERSION)
    return p.parse_args(argv)


def merged(args, cfg: dict) -> dict:
    def pick(key, val, default=None):
        return val if val not in (None, False, []) else cfg.get(key, default)
    role = "master" if args.master else "follower" if args.follower else cfg.get("role", "follower")
    return {
        "movie": pick("movie", args.movie),
        "sequence": [x for x in (args.sequence.split(",") if args.sequence else cfg.get("sequence", [])) if x],
        "role": role,
        "sync": (args.sync if args.sync is not None else cfg.get("sync", False) is True)
                and bool(args.passphrase or cfg.get("passphrase")),     # Sync needs the room's passphrase (protocol 2)
        "syncWanted": args.sync if args.sync is not None else cfg.get("sync", False) is True,
        "passphrase": args.passphrase or cfg.get("passphrase") or None,
        "name": pick("name", args.name, socket.gethostname()),
        "broadcast": pick("broadcast", args.broadcast, DEFAULT_BROADCAST),
        "to": pick("to", args.to, []),
        "loop": pick("loop", args.loop, 0.0),
        "together": not (args.own_loop or cfg.get("ownLoop", False)),
        "autoplay": not (args.no_autoplay or cfg.get("autoplay", True) is False),
        "audio": bool(args.audio or cfg.get("audio", False)),
        "volume": max(0.0, min(1.0, float(args.volume if args.volume is not None else cfg.get("volume", 1.0)))),
        "audioDevice": args.audio_device or cfg.get("audioDevice") or None,
        "volumeR": (lambda v: None if v is None else max(0.0, min(1.0, float(v))))(args.volume_r if args.volume_r is not None else cfg.get("volumeR")),
        "log": bool(args.log or cfg.get("log", False)),
        "mpv": pick("mpv", args.mpv, "mpv"),
        "mpvArgs": pick("mpvArgs", args.mpv_arg, []),
        "posBias": pick("posBias", args.pos_bias, None),
        "seat": pick("seat", args.seat),
        "displayMode": pick("displayMode", args.mode, "auto"),
        "seam": not (args.no_seam or cfg.get("seam", True) is False),
        "gapless": not (args.no_gapless or cfg.get("gapless", True) is False),
        "shareDir": pick("shareDir", args.share, None),
        "footagePort": args.footage_port if args.footage_port is not None else cfg.get("footagePort", footage.PORT),
        "footageFrom": pick("footageFrom", args.footage_from, None),
        "fetch": not (args.no_fetch or cfg.get("fetch", True) is False),
        "fetchAll": bool(args.fetch_all or cfg.get("fetchAll", False)),
        "fetchMBps": cfg.get("fetchMBps", 8),
        "fetchReserveMB": cfg.get("fetchReserveMB", 1024),
        "web": args.web if args.web is not None else cfg.get("web", WEB_PORT),
        "webFrame": not (args.no_web_frame or cfg.get("webFrame", True) is False),
    }


def main(argv=None) -> int:
    args = parse_args(argv)
    o = merged(args, load_config(args.config))
    seq = [os.path.abspath(os.path.expanduser(x)) for x in o["sequence"]]
    if len(seq) == 1:
        seq = []                     # one movie is no sequence
    if seq and len({os.path.basename(x) for x in seq}) != len(seq):
        print("the movies of a sequence must have different names", file=sys.stderr)
        return 2
    if seq and len({os.path.dirname(x) for x in seq}) != 1:
        print("the movies of a sequence must be in one folder", file=sys.stderr)
        return 2
    movie = o["movie"] or (seq[0] if seq else None)
    if not movie:
        print("no movie given", file=sys.stderr)
        return 2
    if seq:
        movie = seq[0]
    # The seat: kept next to the settings (else next to the movie). A seat the box had chosen a movie
    # for before brings that movie back.
    movie_dir = os.path.dirname(os.path.abspath(os.path.expanduser(movie)))
    state_dir = os.path.dirname(os.path.abspath(os.path.expanduser(args.config))) if args.config else movie_dir
    keeper = SeatKeeper(os.path.join(state_dir, "seat-state.json"), movie_dir, o["seat"],
                        fixed_movie=bool(seq), readable=lambda p: bool(probe_duration(p)))
    black = not seq and keeper.movie == BLACK
    if black:
        movie = os.path.join(state_dir, BLACK)
        try:
            write_black(movie)
        except OSError as e:
            print(f"could not write the black picture: {e}", file=sys.stderr)
            return 2
    elif not seq and keeper.movie and os.path.isfile(os.path.join(movie_dir, keeper.movie)):
        movie = os.path.join(movie_dir, keeper.movie)
    names = [os.path.basename(x) for x in seq] if seq else [os.path.basename(movie)]
    wanted = [] if black else names          # the movies to take from the master
    stop = threading.Event()
    signal.signal(signal.SIGTERM, lambda *_: stop.set())
    signal.signal(signal.SIGINT, lambda *_: stop.set())
    label = "black" if black else "+".join(names)

    timeline = Timeline()
    reader = Reader()
    reader.start()
    for path in (seq or [movie]):
        if not os.path.isfile(path):
            if o["role"] == "follower" and o["fetch"]:
                if not wait_for_footage(o, path, reader, stop):
                    reader.running = False
                    return 0
            else:
                print(f"movie not found: {path}", file=sys.stderr)
                return 2
    # Loop inside mpv unless the common loop may be longer than this movie (decided once the
    # length is known; a longer common loop holds the last frame, which needs keep-open).
    o["mpvArgs"] = list(o["mpvArgs"])
    if not wait_for_screen(o, stop):
        reader.running = False
        return 0
    # What is plugged in as the picture is opened: a later difference means opening it again.
    screens = ScreenWatch(connected_screens()) if draws_to_screen(o) else None
    if not black:                             # black stays in the screen's own mode
        apply_display_mode(o, movie)
    # One movie is played as a list of itself over and over (no stop at the loop point).
    lists = tempfile.mkdtemp(prefix="syncbox-list-") if o["gapless"] and not seq and not black else None
    opened = open_gapless(o, movie, lists) if lists else None
    if opened:
        mpv, player = opened
    else:
        mpv = Mpv(movie, mpv_args=o["mpvArgs"], audio=o["audio"],
                  loop_file=True, binary=o["mpv"], playlist=seq or None,
                  volume=o["volume"], audio_device=o["audioDevice"], volume_r=o["volumeR"])
        if seq:
            durs = [probe_duration(x) for x in seq]
            if not all(durs):
                log("could not read the length of every movie of the sequence")
                mpv.close()
                return 3
            player = SequencePlayer(mpv, seq, durs)
        else:
            player = MpvPlayer(mpv)
    for _ in range(100):
        d = player.duration()
        if d > 0:
            break
        time.sleep(0.05)
    if d <= 0:
        code = mpv.proc.poll()
        log("could not read the movie's length:",
            "mpv is running but gives none" if code is None else f"mpv had ended with {code}")
        mpv.close()
        return 3
    with timeline.lock:
        timeline.duration = d
    log(f"SyncBox {VERSION}: {label} ({d:.3f} s) as {o['role']}, name '{o['name']}'")
    if player.gapless:
        log(f"loop: the movie {player.repeats} times in a row, without a stop")

    role: dict = {"node": None}
    system = statuspage.SystemInfo(movie_dir)
    ctl_holder: dict = {}

    def current_error() -> tuple:
        ctl = ctl_holder.get("ctl")
        s, off, _ = timeline.snapshot()
        playing = bool(s is not None and off is not None and s.playing)
        return ((ctl.stats.mean * 1000 if ctl is not None and playing else None), bool(mpv.alive))

    # Protocol 2: the room's passphrase decides who this box talks to (before any socket opens).
    if o["sync"]:
        sp2.set_session(o["passphrase"])
    elif o["syncWanted"]:
        log("Sync is set but there is no passphrase: the box plays alone (set `passphrase` in the settings file)")

    # Setup mode: for 10 minutes after power-up the box shows a 6-digit number and waits for a Mac's "Box setup"
    # (Sync Settings) to send Sync / No-Sync and the passphrase. Outside those 10 minutes port 47803 is closed.
    if args.config:
        def show_code(code: str) -> None:
            for cmd in (("set_property", "osd-font-size", 90),
                        ("show-text", f"SyncPlayer box setup\n{code}", 600000)):
                try:
                    mpv.command(*cmd)
                except Exception:
                    pass

        def apply_setup(cfg: dict) -> None:
            pw = sp2.normalize(str(cfg.get("passphrase", "")))
            new = {}
            if isinstance(cfg.get("sync"), bool):
                new["sync"] = cfg["sync"]
            if len(pw) == 10 and pw.isalnum():
                new["passphrase"] = f"{pw[:4]}-{pw[4:8]}-{pw[8:]}"
            if not new:
                return
            path = os.path.abspath(os.path.expanduser(args.config))
            with open(path, encoding="utf-8") as f:
                cur = json.load(f)
            cur.update(new)
            tmp = path + ".tmp"
            with open(tmp, "w", encoding="utf-8") as f:
                json.dump(cur, f, indent=2, ensure_ascii=False)
                f.write("\n")
            os.replace(tmp, path)
            log("setup mode: settings written; restarting")
            stop.set()                      # the service restarts the box with the new settings

        try:
            setupmode.SetupMode(o["name"], o["broadcast"], apply_setup, show_code, log=log).start()
        except OSError as e:
            log("setup mode could not open its port:", e)

    # No-Sync: nothing is shared or fetched, no Bonjour question is asked, no socket is opened.
    if not o["sync"]:
        o["shareDir"], o["fetch"] = None, False
        log("No-Sync: nothing is opened, sent or heard on the network; the movie plays alone")

    # Footage sharing: a master hands out the files of its share folder; a follower takes its movie.
    store = fsrv = fetcher = None
    if o["shareDir"]:
        try:
            store = footage.Store(o["shareDir"])
            fsrv = footage.Server(store, int(o["footagePort"]))
            log(f"footage sharing: {store.dir} ({store.count()} files) on port {fsrv.port}")
        except (OSError, ValueError, OverflowError) as e:
            log("footage sharing did not start:", e)
            store = fsrv = None
    if o["fetch"]:
        def playing(name: str) -> bool:
            s, off, _ = timeline.snapshot()
            return name in names and bool(mpv.alive) and bool(s is not None and s.playing)

        def replaced(name: str) -> None:
            ctl = ctl_holder.get("ctl")
            if name in names and ctl is not None:
                ctl.reload_pending = True
                log(f"{name} was replaced: it is opened again at the next loop point")

        fetcher = footage.Fetcher(movie_dir,
                                  lambda: list(wanted) + ([keeper.pending] if keeper.pending else []),
                                  fetch_all=o["fetchAll"], limit_mbps=float(o["fetchMBps"]),
                                  reserve=int(o["fetchReserveMB"]) * 1024 * 1024,
                                  playing=playing, on_replaced=replaced, log=log)
        threading.Thread(target=fetcher.poll, daemon=True, name="footage-fetch",
                         args=(footage_source(o, lambda: role["node"].footage_ref()
                                              if isinstance(role["node"], Follower) else None), 1.0)).start()

    def footage_info() -> Optional[dict]:
        out: dict = {}
        if store is not None and fsrv is not None:
            out["sharing"] = {"n": store.count(), "rev": store.rev(), "port": fsrv.port,
                              "sentMB": round(fsrv.sent / 1e6, 1), "dir": store.dir}
        if fetcher is not None and fetcher.snapshot():
            out["files"] = fetcher.snapshot()
        return out or None

    report = make_report(name=o["name"], file_label=label, seat=lambda: keeper.seat,
                         version=f"syncbox-{VERSION}", stats=current_error,
                         power=lambda: system.read().get("power"),
                         extra_warn=fetcher.warn if fetcher is not None else (lambda: None), black=black)

    def start_master(initial=None):
        since = max(time.time(), (role["node"].highest_since + 0.001)
                    if isinstance(role["node"], Follower) else 0)
        m = Master(reader, timeline, name=o["name"], file_label=label, broadcast=o["broadcast"],
                   extra_targets=list(o["to"]), since=since, together=o["together"],
                   fixed_loop=float(o["loop"] or 0), initial=initial,
                   on_demote=lambda: threading.Thread(target=demote, daemon=True).start(),
                   footage_fs=(lambda: store.fs(fsrv.port)) if store is not None and fsrv is not None else None)
        return m

    def demote():
        node = role["node"]
        if not isinstance(node, Master):
            return
        node.stop()
        role["node"] = Follower(reader, timeline, file_label=label, provisional_offset=0.0,
                                report=report, name=o["name"], broadcast=o["broadcast"])
        log("now a follower")

    if not o["sync"]:
        role["node"] = Standalone(timeline)
    elif o["role"] == "master":
        role["node"] = start_master()
        if o["autoplay"]:
            time.sleep(0.3)
            role["node"].play()
    else:
        role["node"] = Follower(reader, timeline, file_label=label, report=report, name=o["name"],
                                broadcast=o["broadcast"])

    # The common loop can be longer than this movie: then mpv must not loop by itself.
    def watch_loop_mode():
        # The playlist loops by itself, and the repeated list never reaches the end of the movie; in
        # both a longer common loop holds the last frame by the controller's pause.
        if seq or player.gapless:
            return
        looping = True
        while not stop.is_set():
            s, _, dur = timeline.snapshot()
            want = not (s is not None and s.cycle and s.cycle > dur + 0.02)
            if want != looping:
                mpv.set("loop-file", "inf" if want else "no")
                looping = want
            stop.wait(0.5)

    threading.Thread(target=watch_loop_mode, daemon=True, name="loop-mode").start()

    start_again = threading.Event()

    def watch_seat():
        while not stop.wait(1.0):
            node = role["node"]
            if not isinstance(node, Follower) or not node.master_alive:
                continue
            with node.lock:
                assigned, ref, screen = node.assigned, node.show, node.screen
            if keeper.step(os.path.basename(movie), assigned, ref, screen):
                start_again.set()
                stop.set()

    threading.Thread(target=watch_seat, daemon=True, name="seat").start()

    def watch_screen():
        while not stop.wait(1.0):
            if screens.step(connected_screens()):
                log("the screen was changed or plugged in again: starting again")
                start_again.set()
                stop.set()

    if screens is not None:
        threading.Thread(target=watch_screen, daemon=True, name="screen").start()

    ctl = Controller(timeline, player, pos_bias=o["posBias"], seam=o["seam"] and not player.gapless)
    ctl_holder["ctl"] = ctl
    threading.Thread(target=ctl.run, args=(stop,), daemon=True, name="control").start()

    # The status page is an extra: if it cannot start, the movie plays all the same.
    web = None
    watch_bonjour = None
    if o["web"]:
        if o["sync"]:
            watch_bonjour = BonjourWatch()
            threading.Thread(target=watch_bonjour.loop, args=(stop,), daemon=True, name="bonjour").start()
        try:
            frames = (statuspage.Frames(lambda path: grab_frame(mpv, path), mpv.dir)
                      if o["webFrame"] else None)
            web = statuspage.StatusServer(
                int(o["web"]),
                lambda: box_status(name=o["name"], label=label, node=role["node"], timeline=timeline,
                                   stats=ctl.stats, mpv=mpv, system=system, footage_info=footage_info,
                                   bonjour=watch_bonjour),
                frames, sample=lambda: sync_sample(role["node"], timeline, ctl.stats))
            log(f"status page: http://{socket.gethostname()}.local:{web.port}/")
        except (OSError, ValueError, OverflowError) as e:
            log("the status page did not start:", e)

    last = 0.0
    while not stop.is_set():
        if not mpv.alive or mpv.proc.poll() is not None:
            log("mpv stopped")
            stop.set()
            break
        if o["log"] and host_now() - last >= 1.0:
            last = host_now()
            node = role["node"]
            st = ctl.stats
            if isinstance(node, Follower):
                off, rtt, ready = node.stats()
                log(f"follower mean={st.mean*1000:+.2f}ms err={st.error*1000:+.2f}ms speed={st.speed:.4f} "
                    f"restarts={st.restarts} hold={st.holding} rtt={rtt*1000:.2f}ms ready={ready}")
            else:
                log(f"master mean={st.mean*1000:+.2f}ms err={st.error*1000:+.2f}ms speed={st.speed:.4f} "
                    f"restarts={st.restarts} hold={st.holding}")
        stop.wait(0.2)

    node = role["node"]
    if node:
        node.stop()
    reader.running = False
    if fetcher is not None:
        fetcher.stop()
    if fsrv is not None:
        fsrv.stop()
    if store is not None:
        store.stop()
    if web is not None:
        web.stop()
    mpv.close()
    if lists:
        shutil.rmtree(lists, ignore_errors=True)
    if start_again.is_set() and argv is None:        # a new movie or screen: the same box, started afresh
        sys.stdout.flush()
        os.execv(sys.executable, [sys.executable] + sys.argv)
    return 0


if __name__ == "__main__":
    sys.exit(main())
