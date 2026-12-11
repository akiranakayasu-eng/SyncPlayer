"""Tests for syncbox.py without mpv: a simulated player on a virtual clock, and a master and a
follower talking over this machine's UDP. Run: python3 -m unittest box/test_syncbox.py"""

import hashlib
import json
import os
import shutil
import socket
import sys
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.request
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import footage  # noqa: E402
import statuspage as sp  # noqa: E402
import syncbox as sb  # noqa: E402


def isolated_ports(testcase):
    """Own UDP ports for the test, so a SyncBox service or a SyncPlayer on this machine neither hears the
    test's masters nor answers them."""
    saved = sb.BEACON_PORT, sb.CLOCK_PORT
    sb.BEACON_PORT, sb.CLOCK_PORT = 47890, 47891
    testcase.addCleanup(lambda: setattr(sb, "BEACON_PORT", saved[0]) or setattr(sb, "CLOCK_PORT", saved[1]))


# macOS gives a datagram sent to 127.0.0.1 to only one of two sockets that share a port, and has no
# loopback broadcast, so a master and a follower in one process cannot hear each other there.
# They work on Linux (the Raspberry Pi), where these tests are run.
needs_linux_loopback = unittest.skipIf(sys.platform == "darwin", "master and follower in one process: Linux only")


class Clock:
    def __init__(self):
        self.t = 1000.0

    def now(self):
        return self.t

    def sleep(self, d):
        self.t += max(0.0, d)


class SimPlayer(sb.PlayerAPI):
    """A player whose picture advances at speed * drift. Reports positions quantized to frames
    (like mpv's time-pos), loops by itself when `loop` is on, else stops on the last frame."""

    def __init__(self, clock, dur, fps=30.0, drift=1.0, loop=True, seek_cost=0.08,
                 loop_gap=0.0, seek_gap=0.0, start_delay=0.0):
        self.c, self.dur, self.fps, self.drift, self.loop = clock, dur, fps, drift, loop
        self.loop_gap, self.seek_gap = loop_gap, seek_gap   # picture lateness after mpv's own loop / a seek
        self.start_delay = start_delay   # a display: the picture moves this long after an unpause
        self.run_from = 0.0
        self.reloads = 0
        self.next_dur = None             # the length of the file that replaced this one
        self.seek_cost = seek_cost
        self.pos0, self.t0 = 0.0, clock.now()
        self._paused, self.speed = True, 1.0
        self.seeks = 0

    def _raw(self):
        p = self.pos0
        if not self._paused:
            p += max(0.0, self.c.now() - self.t0) * self.speed * self.drift
        if self.loop:
            if p >= self.dur:            # mpv's own loop: the picture comes back a little late
                self.pos0, self.t0 = p % self.dur - self.loop_gap, self.c.now()
                p = self.pos0
            return p % self.dur
        return min(p, self.dur)

    def _rebase(self):
        self.pos0, self.t0 = self._raw(), max(self.c.now(), self.t0)

    def position(self):
        p = self._raw()
        return int(p * self.fps) / self.fps

    def paused(self):
        return self._paused

    def set_paused(self, p):
        self._rebase()
        if self._paused and not p:
            self.t0 = self.c.now() + self.start_delay      # the first picture is late
        self._paused = p

    def seek(self, t):
        self.c.sleep(self.seek_cost * 0.1)   # the command returns quickly
        self.pos0, self.t0 = min(max(0.0, t), self.dur) - self.seek_gap, self.c.now()
        self.seeks += 1

    def set_speed(self, s):
        self._rebase()
        self.speed = s

    def duration(self):
        return self.dur

    def frame_interval(self):
        return 1.0 / self.fps

    def reload(self):
        self.reloads += 1
        if self.next_dur:
            self.dur = self.next_dur
        self.pos0, self.t0, self._paused, self.speed = 0.0, self.c.now(), True, 1.0
        return self.dur


class UnevenSeekPlayer(SimPlayer):
    """The picture is late by a different amount after one seek and after the next."""

    gaps = [0.0]

    def seek(self, t):
        self.seek_gap = self.gaps[self.seeks % len(self.gaps)]
        super().seek(t)


def make(clock, dur, schedule, offset=0.0):
    tl = sb.Timeline()
    tl.duration = dur
    tl.set(schedule, offset)
    return tl


def run(ctl, clock, seconds, errs=None):
    end = clock.t + seconds
    while clock.t < end:
        ctl.tick()
        if errs is not None:
            errs.append(ctl.stats.error)
        clock.sleep(sb.Controller.TICK)


def true_error(tl, player, clock):
    """Continuous picture position minus where the timeline says it should be."""
    want = tl.loop_position(clock.now())
    err = player._raw() - want
    p = tl.period(tl.schedule, tl.duration)
    if err > p / 2:
        err -= p
    if err < -p / 2:
        err += p
    return err


class ControllerTests(unittest.TestCase):
    def lateness_after_loops(self, seam, loops=7, dur=20.0):
        """The picture's true error 0.15 s after each loop point (what a viewer sees as lateness)."""
        c = Clock()
        s = sb.Schedule(1, True, c.now(), 0.0)
        tl = make(c, dur, s)
        pl = SimPlayer(c, dur, loop_gap=0.030, seek_gap=0.030)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep, seam=seam)
        run(ctl, c, 6)                                           # the first start
        out = []
        for k in range(loops):
            target = c.t - (c.t - 1000.0) % dur + dur + 0.15      # next loop point + 0.15 s
            while c.t < target:
                run(ctl, c, sb.Controller.TICK)
            out.append(true_error(tl, pl, c))
        return out, ctl

    def test_seam_without_the_early_seek_is_a_frame_late(self):
        out, _ = self.lateness_after_loops(seam=False)
        self.assertTrue(all(e < -0.015 for e in out), out)

    def test_seam_early_seek_is_learned(self):
        out, ctl = self.lateness_after_loops(seam=True)
        self.assertLess(abs(out[-1]), 0.012, out)           # was about 30 ms
        self.assertLess(abs(out[-2]), 0.012, out)
        self.assertGreater(ctl.seam_lead, 0.02)
        self.assertLess(ctl.seam_lead, 0.04)
        self.assertEqual(ctl.stats.restarts, 1)                  # no restart on the way

    def uneven_loops(self, seek_gaps, loops=40, dur=4.0, loop_gap=0.030):
        """mpv's own loop is late by `loop_gap`; a loop made by the seek takes `seek_gaps` in turn
        (negative: early)."""
        c = Clock()
        tl = make(c, dur, sb.Schedule(1, True, c.now(), 0.0))
        pl = UnevenSeekPlayer(c, dur, loop_gap=loop_gap)
        pl.gaps = seek_gaps
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        leads = []
        for _ in range(loops):
            run(ctl, c, dur)
            leads.append(ctl.seam_lead)
        return ctl, tl, pl, c, leads

    def quietly(self, *args, **kwargs):
        said = []
        old, sb.log = sb.log, lambda *a: said.append(" ".join(str(x) for x in a))
        try:
            out = self.uneven_loops(*args, **kwargs)
        finally:
            sb.log = old
        return out + ([x for x in said if "seam correction off" in x],)

    def test_a_short_loop_is_corrected_on_the_mean_of_several_loops(self):
        ctl, tl, pl, c, leads = self.uneven_loops([0.022, 0.038], loops=24)
        self.assertFalse(ctl.seam_off)
        self.assertGreater(ctl.seam_lead, 0.015)
        self.assertLess(ctl.seam_lead, 0.045)
        changes = sum(a != b for a, b in zip(leads, leads[1:]))
        self.assertLessEqual(changes, 24 // sb.Controller.SEAM_BATCH)   # not after every loop
        self.assertEqual(ctl.stats.restarts, 1)

    def test_the_two_kinds_of_loop_are_learned_apart(self):
        # As measured on a Pi 4: mpv's own loop 32 ms late, the seek on time or a little early.
        for dur in (4.0, 20.0):
            ctl, tl, pl, c, leads, said = self.quietly([-0.005], loops=30, dur=dur, loop_gap=0.032)
            first = next(i for i, x in enumerate(leads) if x > 0)
            self.assertTrue(all(x > 0 for x in leads[first:]), (dur, leads))   # never back and forth
            self.assertAlmostEqual(ctl.seam_lead, sb.Controller.SEAM_MIN)
            self.assertFalse(ctl.seam_off, said)
            self.assertEqual(ctl.stats.restarts, 1)

    def test_a_correction_that_does_not_settle_is_switched_off(self):
        for dur, gaps in ((4.0, [-0.040, 0.040]), (20.0, [-0.040, 0.040]), (4.0, [-0.045]), (20.0, [-0.045])):
            ctl, tl, pl, c, leads, said = self.quietly(gaps, loops=30, dur=dur)
            self.assertTrue(ctl.seam_off, (dur, gaps, leads))
            self.assertEqual(ctl.seam_lead, 0.0)
            self.assertEqual(len(said), 1, said)
            seeks = pl.seeks
            run(ctl, c, 3 * dur)
            self.assertEqual(pl.seeks, seeks)                     # mpv loops by itself from here on
            self.assertEqual(ctl.stats.restarts, 1)
            ctl._reload()
            self.assertFalse(ctl.seam_off)                        # another movie: tried again

    def start_run(self, delay, gain=None, seconds=40):
        c = Clock()
        tl = make(c, 60.0, sb.Schedule(1, True, c.now(), 0.0))
        pl = SimPlayer(c, 60.0, start_delay=delay)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        if gain is not None:
            ctl.LAG_GAIN = gain
        run(ctl, c, seconds)
        return ctl, tl, pl, c

    def test_a_slow_first_picture_is_learned(self):
        ctl, tl, pl, c = self.start_run(0.30)
        self.assertLessEqual(ctl.stats.restarts, 3)               # not one a second
        self.assertGreater(ctl.start_lag, 0.2)
        self.assertLess(abs(true_error(tl, pl, c)), 0.02)

    def test_without_learning_a_slow_first_picture_restarts_forever(self):
        ctl, *_ = self.start_run(0.30, gain=0.0)
        self.assertGreater(ctl.stats.restarts, 15)

    def test_a_prompt_player_learns_no_lag(self):
        ctl, tl, pl, c = self.start_run(0.0)
        self.assertEqual(ctl.start_lag, 0.0)
        self.assertEqual(ctl.stats.restarts, 1)

    def test_the_lag_is_taken_off_again(self):
        c = Clock()
        tl = make(c, 60.0, sb.Schedule(1, True, c.now(), 0.0))
        pl = SimPlayer(c, 60.0, start_delay=0.0)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        ctl.start_lag = 0.40                                      # learned from a slower display
        run(ctl, c, 30)
        self.assertLess(abs(ctl.start_lag), 0.12)
        self.assertLess(abs(true_error(tl, pl, c)), 0.02)

    def test_seam_leaves_a_clean_loop_alone(self):
        c = Clock()
        tl = make(c, 20.0, sb.Schedule(1, True, c.now(), 0.0))
        pl = SimPlayer(c, 20.0)                                  # mpv loops without a gap
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 70)
        self.assertLess(ctl.seam_lead, 0.012)                    # one frame of reading noise, no more
        self.assertLess(abs(true_error(tl, pl, c)), 0.006)

    def test_starts_on_schedule(self):
        c = Clock()
        s = sb.Schedule(1, True, c.now() - 3.0, 0.0)          # started 3 s ago
        tl = make(c, 20.0, s, offset=0.0)
        pl = SimPlayer(c, 20.0)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 10)
        self.assertLess(abs(true_error(tl, pl, c)), 0.003)
        self.assertEqual(ctl.stats.restarts, 1)

    def test_follows_master_clock_offset(self):
        c = Clock()
        off = 12345.678                                         # master clock - local clock
        s = sb.Schedule(1, True, c.now() + off - 1.0, 5.0)
        tl = make(c, 30.0, s, offset=off)
        pl = SimPlayer(c, 30.0)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 8)
        self.assertLess(abs(true_error(tl, pl, c)), 0.003)

    def test_drift_is_taken_out_by_speed(self):
        c = Clock()
        s = sb.Schedule(1, True, c.now(), 0.0)
        tl = make(c, 60.0, s)
        pl = SimPlayer(c, 60.0, drift=1.002)                    # 2 ms per second fast
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 20)
        worst = 0.0
        for _ in range(400):                                    # the next 20 s
            run(ctl, c, sb.Controller.TICK)
            worst = max(worst, abs(true_error(tl, pl, c)))
        self.assertLess(worst, 0.005)
        self.assertEqual(ctl.stats.restarts, 1)                 # only the first start

    def test_loops_by_itself_without_restart(self):
        c = Clock()
        s = sb.Schedule(1, True, c.now(), 0.0, cycle=10.0)      # common loop = this movie
        tl = make(c, 10.0, s)
        pl = SimPlayer(c, 10.0, loop=True)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 35)                                         # three loop points
        self.assertEqual(ctl.stats.restarts, 1)
        self.assertLess(abs(true_error(tl, pl, c)), 0.003)

    def test_holds_last_frame_then_restarts_at_loop_point(self):
        c = Clock()
        s = sb.Schedule(1, True, c.now(), 0.0, cycle=13.0)      # longer than this 10 s movie
        tl = make(c, 10.0, s)
        pl = SimPlayer(c, 10.0, loop=False)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 11.5)
        self.assertTrue(pl.paused())
        self.assertGreater(pl._raw(), 9.9)                      # on the last frame
        run(ctl, c, 1.6)                                        # past the loop point (13 s)
        self.assertFalse(pl.paused())
        self.assertLess(abs(true_error(tl, pl, c)), 0.01)
        run(ctl, c, 5)
        self.assertLess(abs(true_error(tl, pl, c)), 0.003)
        self.assertEqual(ctl.stats.restarts, 1)                 # the hold is not a restart

    def test_pause_and_jump(self):
        c = Clock()
        s = sb.Schedule(1, True, c.now(), 0.0)
        tl = make(c, 30.0, s)
        pl = SimPlayer(c, 30.0)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 3)
        tl.set(sb.Schedule(2, False, c.now(), 7.5), 0.0)
        run(ctl, c, 1)
        self.assertTrue(pl.paused())
        self.assertAlmostEqual(pl._raw(), 7.5, places=3)
        tl.set(sb.Schedule(3, True, c.now() + 0.3, 7.5), 0.0)
        run(ctl, c, 4)
        self.assertLess(abs(true_error(tl, pl, c)), 0.003)


class SyncSettingTests(unittest.TestCase):
    """Sync / No-Sync (docs/design/sync-onoff-passphrase.md): the `sync` setting, and what No-Sync does."""

    PW = {"passphrase": "K7QM-4XNP-R2"}

    def test_no_sync_is_the_default(self):
        self.assertFalse(sb.merged(sb.parse_args([]), dict(self.PW))["sync"])
        self.assertFalse(sb.merged(sb.parse_args([]), {})["syncWanted"])

    def test_sync_with_a_passphrase(self):
        self.assertTrue(sb.merged(sb.parse_args([]), {"sync": True, **self.PW})["sync"])

    def test_sync_needs_a_passphrase(self):
        o = sb.merged(sb.parse_args([]), {"sync": True})
        self.assertFalse(o["sync"])
        self.assertTrue(o["syncWanted"])
        self.assertTrue(sb.merged(sb.parse_args(["--passphrase", "K7QM-4XNP-R2"]), {"sync": True})["sync"])

    def test_config_file_can_say_no_sync(self):
        self.assertFalse(sb.merged(sb.parse_args([]), {"sync": False})["sync"])

    def test_the_argument_wins_over_the_config_file(self):
        self.assertFalse(sb.merged(sb.parse_args(["--no-sync"]), {"sync": True, **self.PW})["sync"])
        self.assertTrue(sb.merged(sb.parse_args(["--sync"]), {"sync": False, **self.PW})["sync"])

    def test_no_sync_plays_alone_and_opens_no_socket(self):
        import socket as _socket
        made = []
        real = _socket.socket

        class Spy(real):
            def __init__(self, *a, **k):
                made.append(a)
                super().__init__(*a, **k)

        tl = sb.Timeline()
        _socket.socket = Spy
        try:
            node = sb.Standalone(tl)
            node.stop()
        finally:
            _socket.socket = real
        self.assertEqual(made, [], "No-Sync must not create any socket")
        s, off, _ = tl.snapshot()
        self.assertTrue(s is not None and s.playing and off == 0.0, "the movie plays on this box's own clock")

    def test_status_page_says_standalone(self):
        class Mpv:
            alive = False
        class Sys:
            def read(self): return {}
        d = sb.box_status(name="b", label="m", node=sb.Standalone(sb.Timeline()), timeline=sb.Timeline(),
                          stats=sb.ControlStats(), mpv=Mpv(), system=Sys())
        self.assertEqual(d["role"], "standalone")
        self.assertFalse(d["sync"])
        self.assertEqual(d["version"], sb.VERSION)      # the page shows it at the top (#350)
        self.assertIn('id="ver"', sp.PAGE)
        self.assertIn("s.version", sp.PAGE)


class FakeSeqMpv:
    """The part of Mpv that SequencePlayer uses, for a playlist of movies of the given lengths that plays
    on a fake clock round and round (as mpv with loop-playlist and a prefetched next movie does)."""

    def __init__(self, clock, durs, gap=0.0):
        self.c, self.durs, self.gap = clock, list(durs), gap
        self.total = sum(durs)
        self.v0, self.t0, self.paused, self.speed = 0.0, clock.now(), True, 1.0
        self.loaded = len(durs)
        self.commands = []

    def _v(self):
        v = self.v0 + (0.0 if self.paused else (self.c.now() - self.t0) * self.speed)
        return v % self.total

    def _split(self):
        v = self._v()
        start = 0.0
        for i, d in enumerate(self.durs):
            if v < start + d or i == len(self.durs) - 1:
                return i, v - start
            start += d

    def _rebase(self, v=None):
        self.v0, self.t0 = (self._v() if v is None else v), self.c.now()

    def get(self, prop):
        i, local = self._split()
        return {"playlist-pos": i, "time-pos": local, "playlist-count": self.loaded,
                "duration": self.durs[i]}.get(prop)

    def set(self, prop, val):
        self._rebase()
        if prop == "pause":
            self.paused = bool(val)
        elif prop == "speed":
            self.speed = float(val)

    def command(self, *cmd, timeout=2.0):
        self.commands.append(cmd)
        if cmd[0] == "playlist-play-index":
            self._rebase(sum(self.durs[:cmd[1]]))
        elif cmd[0] == "seek":
            i, _ = self._split()
            self._rebase(sum(self.durs[:i]) + float(cmd[1]))
        elif cmd[0] == "loadfile" and cmd[2] == "replace":
            self._rebase(0.0)


class LateSeqMpv:
    """A playlist that goes over to the next movie `gap` seconds late when it does it by itself (the last
    picture stays, then the new movie starts from its first frame), and `load` seconds late when it is told to."""

    def __init__(self, clock, durs, gap=0.10, load=0.03):
        self.c, self.durs, self.gap, self.load = clock, list(durs), gap, load
        self.starts = [sum(durs[:i]) for i in range(len(durs))]
        self.total = sum(durs)
        self.v0, self.t0, self.paused, self.speed = 0.0, clock.now(), True, 1.0
        self.hold = (0, 0.0)
        self.loaded = len(durs)
        self.commands = []

    def _seg(self, v):
        for i in range(len(self.durs) - 1, -1, -1):
            if v >= self.starts[i] - 1e-9:
                return i
        return 0

    def _sync(self):
        now = self.c.now()
        while not self.paused and now >= self.t0:
            i = self._seg(self.v0)
            end = self.starts[i] + self.durs[i]
            if self.v0 + (now - self.t0) * self.speed < end:
                break
            tc = self.t0 + (end - self.v0) / self.speed         # the moment it went over by itself
            self.hold = (i, self.durs[i] - 0.001)
            self.v0 = 0.0 if i == len(self.durs) - 1 else end
            self.t0 = tc + self.gap

    def _read(self):
        self._sync()
        now = self.c.now()
        if not self.paused and now < self.t0:
            return self.hold
        v = self.v0 if self.paused else self.v0 + (now - self.t0) * self.speed
        i = self._seg(v)
        return i, v - self.starts[i]

    def _rebase(self):
        i, local = self._read()
        if self.c.now() >= self.t0 or self.paused:
            self.v0, self.t0 = self.starts[i] + local, self.c.now()

    def get(self, prop):
        i, local = self._read()
        return {"playlist-pos": i, "time-pos": local, "playlist-count": self.loaded,
                "duration": self.durs[i]}.get(prop)

    def set(self, prop, val):
        self._rebase()
        if prop == "pause":
            self.paused = bool(val)
        elif prop == "speed":
            self.speed = float(val)

    def command(self, *cmd, timeout=2.0):
        self.commands.append(cmd)
        if cmd[0] == "playlist-play-index":
            self.hold = self._read()
            self.v0, self.t0 = self.starts[cmd[1]], self.c.now() + self.load
        elif cmd[0] == "seek":
            i, _ = self._read()
            self.v0, self.t0 = self.starts[i] + float(cmd[1]), self.c.now()


class SequenceTests(unittest.TestCase):
    def player(self, durs=(2.0, 3.0, 2.0)):
        c = Clock()
        m = FakeSeqMpv(c, durs)
        return c, m, sb.SequencePlayer(m, [f"/x/m{i}.mp4" for i in range(len(durs))], durs)

    def test_the_movies_are_one_movie_as_long_as_all_of_them(self):
        c, m, p = self.player()
        self.assertAlmostEqual(p.duration(), 7.0)
        self.assertEqual(p.starts, [0.0, 2.0, 5.0])
        self.assertEqual(p.locate(0.5), (0, 0.5))
        self.assertEqual(p.locate(2.0), (1, 0.0))
        self.assertEqual(p.locate(6.5), (2, 1.5))
        i, local = p.locate(7.0)                       # past the end: the end of the last movie
        self.assertEqual(i, 2)
        self.assertLess(local, 2.0)

    def test_a_seek_into_another_movie_loads_it_first(self):
        c, m, p = self.player()
        p.seek(3.25)
        self.assertEqual(m.commands[0][:2], ("playlist-play-index", 1))
        self.assertAlmostEqual(p.position(), 3.25, places=3)
        m.commands.clear()
        p.seek(4.0)                                    # the same movie: only a seek
        self.assertEqual([c[0] for c in m.commands], ["seek"])
        self.assertAlmostEqual(p.position(), 4.0, places=3)

    def test_the_position_runs_on_through_the_boundaries_and_round_the_loop(self):
        c, m, p = self.player()
        p.seek(0.0)
        p.set_paused(False)
        seen = []
        for _ in range(160):
            c.sleep(0.05)
            seen.append(p.position())
        self.assertTrue(all(v is not None for v in seen))
        steps = [b - a for a, b in zip(seen, seen[1:])]
        wraps = 0
        for k, st in enumerate(steps):                 # 8 s: through all three movies and past the wrap
            if st < 0:                                 # the wrap from the end to the start
                wraps += 1
                self.assertGreater(seen[k], 6.9)
            else:
                self.assertAlmostEqual(st, 0.05, places=2)
        self.assertEqual(wraps, 1)
        self.assertEqual([x for x in m.commands if x[0] == "playlist-play-index"], [])   # mpv went on by itself

    def test_between_two_movies_there_is_no_reading(self):
        c, m, p = self.player()
        m.get = lambda prop: None
        self.assertIsNone(p.position())

    def test_reload_opens_the_whole_sequence_again(self):
        c, m, p = self.player()
        old = sb.probe_duration
        sb.probe_duration = lambda path: 3.0
        try:
            d = p.reload()
        finally:
            sb.probe_duration = old
        self.assertAlmostEqual(d, 9.0)
        self.assertEqual([x[:3] for x in m.commands if x[0] == "loadfile"],
                         [("loadfile", "/x/m0.mp4", "replace"), ("loadfile", "/x/m1.mp4", "append"),
                          ("loadfile", "/x/m2.mp4", "append")])

    def test_the_controller_keeps_a_sequence_on_the_timeline_through_the_changes(self):
        c, m, p = self.player()
        tl = make(c, 7.0, sb.Schedule(1, True, c.now(), 0.0))
        ctl = sb.Controller(tl, p, now=c.now, sleep=c.sleep, pos_bias=0.0, seam=False)
        errs = []
        run(ctl, c, 2.5)                                # the first start
        run(ctl, c, 16.0, errs)                         # two and a bit loops: 4 movie changes, 2 wraps
        self.assertEqual(ctl.stats.restarts, 1)         # no restart on the way
        self.assertLess(max(abs(e) for e in errs), 0.02, max(errs))
        self.assertEqual([x for x in m.commands if x[0] == "playlist-play-index"][1:], [])   # one load at the start

    def lateness_after_boundaries(self, seam, seconds=70.0):
        c = Clock()
        m = LateSeqMpv(c, (2.0, 3.0, 2.0))
        p = sb.SequencePlayer(m, ["/x/a.mp4", "/x/b.mp4", "/x/c.mp4"], (2.0, 3.0, 2.0))
        tl = make(c, 7.0, sb.Schedule(1, True, c.now(), 0.0))
        ctl = sb.Controller(tl, p, now=c.now, sleep=c.sleep, pos_bias=0.0, seam=seam)
        run(ctl, c, 2.5)
        bounds = [2.0, 5.0, 7.0]
        out = []
        end = c.t + seconds
        while c.t < end:
            run(ctl, c, sb.Controller.TICK)
            want = tl.loop_position(c.now())
            for b in bounds:
                b = b % 7.0
                if abs(((want - b) % 7.0) - 0.30) < sb.Controller.TICK / 2:     # 0.3 s after a boundary
                    pos = p.position()
                    if pos is not None:
                        out.append(pos - want)
        return out, ctl

    def test_a_late_change_of_movie_is_learned_and_sent_early(self):
        out, ctl = self.lateness_after_boundaries(seam=True)
        self.assertGreater(len(out), 20)
        self.assertLess(max(abs(e) for e in out[-9:]), 0.025, out[-9:])      # was about 0.10 s
        self.assertEqual(ctl.stats.restarts, 1)
        self.assertEqual(sorted(ctl.bound_lead), [0, 1, 2])
        for lead in ctl.bound_lead.values():
            self.assertGreater(lead, 0.02)          # about the time it takes to open the next movie when told to
            self.assertLess(lead, 0.13)

    def test_without_the_early_change_the_new_movie_is_always_late(self):
        out, _ = self.lateness_after_boundaries(seam=False)
        self.assertTrue(all(e < -0.03 for e in out[-9:]), out[-9:])

    def test_the_names_and_the_options(self):
        a = sb.parse_args(["--sequence", "a.mp4,b.mp4"])
        self.assertEqual(sb.merged(a, {})["sequence"], ["a.mp4", "b.mp4"])
        self.assertEqual(sb.merged(sb.parse_args([]), {"sequence": ["x.mp4", "y.mp4"]})["sequence"], ["x.mp4", "y.mp4"])
        self.assertEqual(sb.merged(sb.parse_args([]), {})["sequence"], [])

    def test_mpv_is_given_the_playlist_and_loops_it(self):
        seen = {}
        real_popen, real_connect = sb.subprocess.Popen, sb.Mpv._connect
        sb.subprocess.Popen = lambda args, **kw: seen.setdefault("args", args)
        def closed(self):
            a, b = socket.socketpair()
            b.close()                                  # the reader thread ends at once
            return a
        sb.Mpv._connect = closed
        try:
            for playlist in (["/x/a.mp4", "/x/b.mp4"], None):
                seen.clear()
                try:
                    sb.Mpv("/x/a.mp4", mpv_args=[], audio=False, loop_file=True, playlist=playlist)
                except Exception:
                    pass
                a = seen["args"]
                if playlist:
                    self.assertIn("--loop-playlist=inf", a)
                    self.assertIn("--prefetch-playlist=yes", a)
                    self.assertIn("--keep-open=yes", a)
                    self.assertIn("--loop-file=no", a)
                    self.assertEqual(a[-2:], playlist)
                else:
                    self.assertIn("--keep-open=always", a)
                    self.assertIn("--loop-file=inf", a)
                    self.assertNotIn("--loop-playlist=inf", a)
        finally:
            sb.subprocess.Popen, sb.Mpv._connect = real_popen, real_connect


class ListMpv:
    """The part of Mpv that GaplessPlayer uses: a list of one movie over and over, playing on a fake
    clock. `time_pos` is the last new picture and the moment it came, as mpv's property events give."""

    def __init__(self, clock, length, fps=24.0, drift=1.0):
        self.c, self.length, self.fps, self.drift = clock, length, fps, drift
        self.v0, self.t0, self.paused, self.speed = 0.0, clock.now(), True, 1.0
        self.moved = clock.now()          # when the picture last changed while standing
        self.jump = 0.0                   # the picture is this far on as soon as it is unpaused
        self.path, self.alive, self.commands = "/x/repeat.ffconcat", True, []
        self.frozen = None
        self.told = None

    def raw(self):
        return self.v0 + (0.0 if self.paused else (self.c.now() - self.t0) * self.speed * self.drift)

    @property
    def time_pos(self):
        if self.told == "none":
            return None
        if self.frozen is not None:
            return self.frozen
        v = self.raw()
        pts = int(v * self.fps + 1e-6) / self.fps
        at = self.moved if self.paused else self.c.now() - max(0.0, v - pts) / (self.speed * self.drift)
        return (max(at, self.moved), pts)

    @time_pos.setter
    def time_pos(self, value):
        pass

    def get(self, prop):
        return {"time-pos": self.raw(), "duration": self.length * 100, "container-fps": self.fps,
                "path": self.path}.get(prop)

    def set(self, prop, val):
        self.v0, self.t0 = self.raw(), self.c.now()
        if prop == "pause":
            if self.paused and not val:
                self.v0 += self.jump
            self.paused, self.moved = bool(val), self.c.now()
        elif prop == "speed":
            self.speed = float(val)

    def command(self, *cmd, timeout=2.0):
        self.commands.append(cmd)
        if cmd[0] == "seek":
            self.v0, self.t0, self.moved = float(cmd[1]), self.c.now(), self.c.now() + 1e-6
        elif cmd[0] == "loadfile":
            self.path, self.v0, self.t0 = cmd[1], 0.0, self.c.now()


class GaplessTests(unittest.TestCase):
    def player(self, length=4.05, **kw):
        c = Clock()
        m = ListMpv(c, length, **kw)
        return c, m, sb.GaplessPlayer(m, "/x/a.mp4", "/x/repeat.ffconcat", length, 100, now=c.now)

    def test_the_list_is_the_movie_over_and_over_with_its_length(self):
        with tempfile.TemporaryDirectory() as d:
            listing = os.path.join(d, "r.ffconcat")
            n = sb.write_repeats(listing, "/x/it's a movie.mp4", 4.05)
            with open(listing, encoding="utf-8") as f:
                lines = f.read().splitlines()
            self.assertEqual(n, 10000)
            self.assertEqual(lines[0], "ffconcat version 1.0")
            self.assertEqual(lines[1:3], ["file '/x/it'\\''s a movie.mp4'", "duration 4.050000"])
            self.assertEqual(len(lines), 1 + 2 * n)
            self.assertEqual(sb.write_repeats(listing, "/x/a.mp4", 600.0), 144)     # a day of a long one
            self.assertEqual(sb.write_repeats(listing, "/x/a.mp4", 100000.0), 2)
            with self.assertRaises(ValueError):
                sb.write_repeats(listing, "/x/a\nb.mp4", 4.0)

    def test_the_position_comes_from_the_moment_of_a_new_picture(self):
        c, m, p = self.player()
        c.sleep(1)
        p.set_paused(False)
        c.sleep(1.01)                                   # 10 ms after... the picture at 1.0 s
        self.assertAlmostEqual(p.position(), 1.01, places=3)    # not the whole picture (1.0)
        c.sleep(4.05)                                   # in the second repeat
        self.assertAlmostEqual(p.position(), 1.01, places=3)

    def test_a_report_from_before_a_seek_is_not_used(self):
        c, m, p = self.player()
        p.set_paused(False)
        c.sleep(1)
        m.frozen = m.time_pos
        p.seek(2.0)
        c.sleep(0.5)
        self.assertIsNone(p.position())
        c.sleep(1.0)                                    # still nothing new: it counts as standing still
        self.assertAlmostEqual(p.position(), m.frozen[1])

    def test_a_picture_that_stands_still_falls_behind(self):
        c, m, p = self.player()
        p.set_paused(False)
        c.sleep(2)
        m.frozen = m.time_pos
        c.sleep(0.1)
        self.assertAlmostEqual(p.position(), m.frozen[1] + 0.1, places=3)    # carried forward
        c.sleep(2)
        self.assertAlmostEqual(p.position(), m.frozen[1])

    def test_a_seek_goes_to_the_nearest_repeat(self):
        c, m, p = self.player()
        p.set_paused(True)
        p.seek(1.0)
        self.assertAlmostEqual(m.commands[-1][1], 1.0)
        p.seek(10 * 4.05 + 0.01)                        # (beyond the length: as asked)
        m.v0 = 10 * 4.05 + 0.01                         # just gone over into the eleventh repeat
        p.seek(4.049)                                   # hold the last frame: the repeat before,
        last = 4.05 - 1.5 / 24                          # and not past its last picture (4.0 s)
        self.assertAlmostEqual(m.commands[-1][1], 9 * 4.05 + last)
        m.v0 = 9 * 4.05 + 4.049
        p.seek(0.0)                                     # and on to the next one's start
        self.assertAlmostEqual(m.commands[-1][1], 10 * 4.05)
        m.v0 = 98 * 4.05 + 1.0                          # near the end of the list: from its start
        p.seek(1.0)
        self.assertAlmostEqual(m.commands[-1][1], 1.0)
        p.video_end = 3.0                               # the sound goes on after the picture
        p.seek(4.049)
        self.assertAlmostEqual(m.commands[-1][1] % 4.05, 3.0 - 1.5 / 24)

    def test_the_start_after_a_held_frame_is_learned(self):
        c, m, p = self.player()
        m.jump = 0.040
        tl = make(c, 4.05, sb.Schedule(1, True, c.now(), 0.0, cycle=6.0))
        ctl = sb.Controller(tl, p, now=c.now, sleep=c.sleep, seam=False)
        errs = []
        for loop in range(1, 8):
            run(ctl, c, 1000.0 + 6.0 * loop + 1.0 - c.now())
            errs.append(m.raw() % 4.05 - tl.loop_position(c.now()))
        self.assertGreater(errs[0], 0.02)
        self.assertLess(abs(errs[-1]), 0.012)

    def test_the_controller_goes_round_without_a_restart(self):
        c, m, p = self.player(drift=1.0003)
        tl = make(c, 4.05, sb.Schedule(1, True, c.now(), 0.0))
        ctl = sb.Controller(tl, p, now=c.now, sleep=c.sleep, seam=False)
        run(ctl, c, 3)
        errs = []
        for _ in range(800):                            # 40 s: about ten loops
            ctl.tick()
            c.sleep(sb.Controller.TICK)
            e = (m.raw() - tl.loop_position(c.now()) + 4.05 / 2) % 4.05 - 4.05 / 2
            errs.append(abs(e))
        self.assertEqual(ctl.stats.restarts, 1)
        self.assertLess(max(errs), 0.008)
        self.assertEqual(sum(1 for x in m.commands if x[0] == "seek"), 1)

    def test_a_longer_common_loop_holds_the_last_frame(self):
        c, m, p = self.player()
        tl = make(c, 4.05, sb.Schedule(1, True, c.now(), 0.0, cycle=6.0))
        ctl = sb.Controller(tl, p, now=c.now, sleep=c.sleep, seam=False)
        for loop in range(3):
            run(ctl, c, 1000.0 + 6.0 * loop + 5.0 - c.now())
            self.assertTrue(p.paused())
            self.assertGreater(m.raw() % 4.05, 3.9)
            run(ctl, c, 1000.0 + 6.0 * loop + 7.0 - c.now())
            self.assertFalse(p.paused())
            self.assertAlmostEqual(m.raw() % 4.05, tl.loop_position(c.now()), delta=0.01)

    def test_a_replaced_movie_is_listed_again(self):
        with tempfile.TemporaryDirectory() as d:
            movie = os.path.join(d, "a.mp4")
            m = ListMpv(Clock(), 4.0)
            p = sb.GaplessPlayer(m, movie, os.path.join(d, "repeat.ffconcat"), 4.0, 100)
            real = sb.probe_duration
            sb.probe_duration = lambda path: 5.0
            try:
                self.assertEqual(p.reload(), 5.0)
                self.assertEqual(p.reload(), 5.0)
            finally:
                sb.probe_duration = real
            self.assertEqual((p.length, p.duration()), (5.0, 5.0))
            self.assertTrue(m.path.endswith("repeat.ffconcat.2"), m.path)
            with open(m.path, encoding="utf-8") as f:
                self.assertIn("duration 5.000000", f.read())

    def test_without_a_length_the_movie_is_looped_by_mpv_itself(self):
        real = sb.probe_duration
        sb.probe_duration = lambda path: None
        try:
            self.assertIsNone(sb.open_gapless({}, "/x/a.mp4", "/x"))
        finally:
            sb.probe_duration = real

    def test_mpvs_reports_of_new_pictures_are_kept(self):
        ours, theirs = socket.socketpair()
        real_popen, real_connect = sb.subprocess.Popen, sb.Mpv._connect
        sb.subprocess.Popen = lambda args, **kw: None
        sb.Mpv._connect = lambda self: ours
        try:
            m = sb.Mpv("/x/a.mp4", mpv_args=[], audio=False, loop_file=True)
        finally:
            sb.subprocess.Popen, sb.Mpv._connect = real_popen, real_connect
        before = sb.host_now()
        theirs.sendall(b'{"event":"property-change","id":1,"name":"time-pos","data":1.25}\n'
                       b'{"event":"property-change","id":1,"name":"time-pos"}\n')
        for _ in range(200):
            if m.time_pos:
                break
            time.sleep(0.01)
        self.assertEqual(m.time_pos[1], 1.25)
        self.assertGreaterEqual(m.time_pos[0], before)
        theirs.close()
        ours.close()

    def test_the_options(self):
        self.assertTrue(sb.merged(sb.parse_args([]), {})["gapless"])
        self.assertFalse(sb.merged(sb.parse_args(["--no-gapless"]), {})["gapless"])
        self.assertFalse(sb.merged(sb.parse_args([]), {"gapless": False})["gapless"])


class MessageTests(unittest.TestCase):
    def test_schedule_without_cycle_leaves_it_out(self):
        d = sb.Schedule(3, True, 1.5, 2.0).to_json()
        self.assertNotIn("cycle", d)
        self.assertIsInstance(d["epoch"], int)

    def test_reads_a_mac_beacon(self):
        raw = json.dumps({"k": "b", "s": {"epoch": 1764000000, "playing": True,
                          "anchorHost": 123456.25, "anchorMedia": 0, "cycle": 20.5},
                          "mid": "A1", "since": 1764000000.5, "file": "a.mov",
                          "name": "nakaAir2022"}).encode()
        m = sb.decode(raw)
        s = sb.Schedule.from_json(m["s"])
        self.assertEqual(s.cycle, 20.5)
        self.assertTrue(s.playing)

    def test_ignores_garbage(self):
        self.assertIsNone(sb.decode(b"\xff\xfe"))
        self.assertIsNone(sb.decode(b"[1,2]"))
        self.assertIsNone(sb.Schedule.from_json({"epoch": 1}))

    def test_clock_sync_uses_short_round_trips(self):
        cs = sb.ClockSync()
        for i in range(20):
            rtt = 0.002 if i % 4 == 0 else 0.030
            # master is 5 s ahead; long round trips are lopsided (all delay on the way back)
            t1 = 100.0 + i
            t2 = t1 + 5.0 + (rtt / 2 if rtt < 0.01 else 0.001)
            t3 = t2 + 0.0001
            t4 = t3 - 5.0 + (rtt / 2 if rtt < 0.01 else rtt - 0.001)
            cs.add(t1, t2, t3, t4)
        self.assertTrue(cs.ready)
        self.assertAlmostEqual(cs.offset, 5.0, delta=0.0005)


@needs_linux_loopback
class NetworkTests(unittest.TestCase):
    """A master and a follower on this machine, over real UDP (127.0.0.1)."""

    def setUp(self):
        isolated_ports(self)

    def test_follower_learns_clock_and_schedule(self):
        reader = sb.Reader()
        reader.start()
        mt, ft = sb.Timeline(), sb.Timeline()
        mt.duration, ft.duration = 20.0, 26.0
        m = sb.Master(reader, mt, name="box-a", file_label="a.mp4", broadcast="127.255.255.255",
                      extra_targets=[], since=time.time())
        f = sb.Follower(reader, ft, file_label="a.mp4")
        try:
            m.play()
            deadline = time.time() + 6
            while time.time() < deadline:
                s, off, _ = ft.snapshot()
                ms, _, _ = mt.snapshot()
                if s is not None and off is not None and s.cycle == 26.0 and s == ms:
                    break
                time.sleep(0.1)
            s, off, _ = ft.snapshot()
            self.assertIsNotNone(s)
            self.assertTrue(s.playing)
            self.assertLess(abs(off), 0.002)                    # same clock on one machine
            self.assertEqual(s.cycle, 26.0)                     # the follower's longer movie
            a = mt.loop_position(sb.host_now())
            b = ft.loop_position(sb.host_now())
            self.assertLess(abs(a - b), 0.005)
        finally:
            f.stop()
            m.stop()
            reader.running = False


class FollowerSilenceTests(unittest.TestCase):
    """An older master is taken only after the followed one was silent for more than 5 s (docs/core G-12)."""

    def setUp(self):
        isolated_ports(self)

    def beacon(self, mid, since):
        return sb.encode({"k": "b", "mid": mid, "since": since,
                          "s": {"epoch": 1, "playing": False, "anchorHost": 0.0, "anchorMedia": 0.0}})

    def test_silence_limit_is_five_seconds(self):
        f = sb.Follower(sb.Reader(), sb.Timeline(), file_label="a.mp4", broadcast="127.0.0.1")
        try:
            f._on_beacon(self.beacon("m1", 10.0), ("10.0.0.1", 47800), 100.0)
            self.assertEqual(f.master_id, "m1")
            f._on_beacon(self.beacon("m2", 5.0), ("10.0.0.2", 47800), 104.9)   # 4.9 s of silence: stay
            self.assertEqual(f.master_id, "m1")
            f._on_beacon(self.beacon("m2", 5.0), ("10.0.0.2", 47800), 105.0)   # exactly 5 s: stay
            self.assertEqual(f.master_id, "m1")
            f._on_beacon(self.beacon("m2", 5.0), ("10.0.0.2", 47800), 105.1)   # 5.1 s: take the older master
            self.assertEqual(f.master_id, "m2")
        finally:
            f.stop()


class ReportTests(unittest.TestCase):
    """What a box tells the master about itself (so a Mac's Setup list and Seat Map can show it)."""

    def report(self, offset=1.5, alive=True, power=None, seat=None):
        return sb.make_report(name="box-1", file_label="movie.mp4", seat=seat, version="syncbox-0.1.0",
                              stats=lambda: (offset, alive), power=lambda: power)()

    def test_fields(self):
        r = self.report(seat="左")
        self.assertEqual(r, {"name": "box-1", "ver": "syncbox-0.1.0", "os": "linux", "screens": 1,
                             "file": "movie.mp4", "err": 1.5, "seat": "左"})
        self.assertNotIn("err", self.report(offset=None))     # not playing: nothing to compare
        self.assertNotIn("seat", self.report())

    def test_warnings(self):
        self.assertEqual(self.report(alive=False)["warn"], "mpv が止まっている")
        self.assertEqual(self.report(power=["電圧不足（いま）"])["warn"], "電圧不足")
        self.assertNotIn("warn", self.report(power=["電圧不足があった"]))   # past events are not a warning
        self.assertNotIn("warn", self.report(power=[]))

    def test_peer_info_limits(self):
        p = sb.peer_info({"name": "x" * 99, "ver": "v" * 99, "os": "linux", "err": -2.5,
                          "warn": "w" * 99}, "192.168.2.2", 5.0)
        self.assertEqual((len(p["name"]), len(p["ver"]), len(p["warn"]), p["err"], p["os"]),
                         (40, 30, 60, -2.5, "linux"))
        old = sb.peer_info({"k": "p", "dur": 20.0}, "10.0.0.7", 5.0)     # a follower with no name
        self.assertEqual((old["name"], old["ver"], old["os"], old["err"]), ("10.0.0.7", "?", None, None))
        self.assertIsNone(sb.peer_info({"err": float("nan")}, "a", 0)["err"])

    @needs_linux_loopback
    def test_the_master_hears_the_box_over_udp(self):
        isolated_ports(self)
        reader = sb.Reader()
        reader.start()
        mt, ft = sb.Timeline(), sb.Timeline()
        mt.duration = ft.duration = 20.0
        m = sb.Master(reader, mt, name="master", file_label="a.mp4", broadcast="127.255.255.255",
                      extra_targets=[], since=time.time())
        f = sb.Follower(reader, ft, file_label="a.mp4", broadcast="127.0.0.1",
                        report=lambda: {"name": "box-1", "ver": "syncbox-0.1.0", "os": "linux",
                                        "err": 0.8, "seat": "左", "file": "a.mp4"})
        try:
            deadline = time.time() + 6
            while time.time() < deadline and not m.peers:
                time.sleep(0.1)
            self.assertEqual(len(m.peers), 1)
            p = next(iter(m.peers.values()))
            self.assertEqual((p["name"], p["os"], p["err"], p["seat"], p["ver"]),
                             ("box-1", "linux", 0.8, "左", "syncbox-0.1.0"))
        finally:
            f.stop()
            m.stop()
            reader.running = False


class PresenceTests(unittest.TestCase):
    def setUp(self):
        isolated_ports(self)

    def follower(self, report, broadcast="127.0.0.1"):
        with mock.patch.object(sb, "udp_socket") as udp_socket, mock.patch.object(sb.threading, "Thread"):
            f = sb.Follower(mock.Mock(), sb.Timeline(), file_label="movie.mp4",
                            report=report, broadcast=broadcast)
        udp_socket.assert_any_call(0, broadcast=True)
        self.addCleanup(f.stop)
        return f

    def test_presence_uses_ping_report_without_movie_fields(self):
        seat = None
        report = sb.make_report(name="box-1", file_label="movie.mp4", seat=lambda: seat,
                                version="syncbox-0.1.0", stats=lambda: (1.5, True),
                                power=lambda: None, extra_warn=lambda: "footage pending", black=True)
        f = self.follower(report)
        f._announce_presence()
        packet, addr = f.clock_sock.sendto.call_args.args
        self.assertEqual(addr, ("127.0.0.1", sb.BEACON_PORT))
        self.assertEqual(json.loads(packet), {"k": "h", "name": "box-1", "ver": "syncbox-0.1.0",
                                              "os": "linux", "screens": 1, "sc": False,
                                              "err": 1.5, "warn": "footage pending"})
        seat = "B"
        f._announce_presence()
        packet, _ = f.clock_sock.sendto.call_args.args
        self.assertEqual(json.loads(packet)["seat"], "B")
        self.assertNotIn("sc", json.loads(packet))

    def test_follower_ignores_presence_even_if_it_has_a_schedule(self):
        f = self.follower(lambda: {})
        packet = sb.encode({"k": "h", "name": "box-2", "mid": "other", "since": 1,
                            "s": sb.Schedule(1, True, 0.0, 0.0).to_json()})
        f._on_beacon(packet, ("127.0.0.1", sb.BEACON_PORT), 1000.0)
        self.assertIsNone(f.master_addr)
        self.assertIsNone(f.master_id)
        self.assertIsNone(f.timeline.snapshot()[0])
        f.clock_sock.sendto.assert_not_called()

    def test_presence_runs_every_two_seconds_without_a_master_and_stops(self):
        f = self.follower(lambda: {"name": "box-1", "ver": "v", "os": "linux", "screens": 1},
                          broadcast="255.255.255.255")
        ticks = iter((1000.0, 1000.1, 1002.0, 1002.1, 1004.0, 1004.1, 1006.0))
        now = 999.9
        sent = []

        def sleep(_seconds):
            nonlocal now
            now = next(ticks)
            if now == 1006.0:
                f.stop()

        f.clock_sock.sendto.side_effect = lambda data, addr: sent.append((now, json.loads(data)["k"], addr))
        with mock.patch.object(sb, "host_now", side_effect=lambda: now), mock.patch.object(sb.time, "sleep", sleep):
            f._loop()
        self.assertEqual(sent, [(t, "h", (host, sb.BEACON_PORT))
                                for t in (1000.0, 1002.0, 1004.0)
                                for host in ("255.255.255.255", "127.0.0.1")])


class FootageWiringTests(unittest.TestCase):
    def reload_run(self, playing=True, next_dur=30.0):
        c = Clock()
        tl = make(c, 20.0, sb.Schedule(1, playing, c.now(), 0.0))
        pl = SimPlayer(c, 20.0)
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        if playing:
            run(ctl, c, 5)
        pl.next_dur = next_dur
        ctl.reload_pending = True
        return c, tl, pl, ctl

    def test_a_replaced_movie_is_opened_at_the_next_loop_point(self):
        c, tl, pl, ctl = self.reload_run()
        t0 = c.t
        run(ctl, c, 10)                                          # to t = 15 s: not yet
        self.assertEqual(pl.reloads, 0)
        run(ctl, c, 8)                                           # past the loop point at 20 s
        self.assertEqual(pl.reloads, 1)
        self.assertFalse(ctl.reload_pending)
        self.assertEqual(tl.duration, 30.0)                      # the new length is taken
        run(ctl, c, 8)
        self.assertLess(abs(true_error(tl, pl, c)), 0.02)        # and it plays on the timeline again

    def test_a_replaced_movie_is_opened_at_once_when_nothing_plays(self):
        c, tl, pl, ctl = self.reload_run(playing=False)
        run(ctl, c, 1)
        self.assertEqual(pl.reloads, 1)
        self.assertEqual(tl.duration, 30.0)

    def test_the_footage_source(self):
        beacon = lambda: ("10.0.0.1", 47802, "rev")
        self.assertIs(sb.footage_source({}, beacon), beacon)
        self.assertIs(sb.footage_source({"footageFrom": None}, beacon), beacon)
        self.assertEqual(sb.footage_source({"footageFrom": "192.168.1.9"}, beacon)(), ("192.168.1.9", 47802, None))
        self.assertEqual(sb.footage_source({"footageFrom": "mac.local:5000"}, beacon)(), ("mac.local", 5000, None))

    @needs_linux_loopback
    def test_the_masters_footage_reaches_the_follower_in_the_beacon(self):
        isolated_ports(self)
        reader = sb.Reader()
        reader.start()
        mt, ft = sb.Timeline(), sb.Timeline()
        mt.duration = ft.duration = 20.0
        m = sb.Master(reader, mt, name="master", file_label="a.mp4", broadcast="127.255.255.255",
                      extra_targets=[], since=time.time(),
                      footage_fs=lambda: {"rev": "abcdef0123456789", "n": 2, "port": 47999})
        f = sb.Follower(reader, ft, file_label="a.mp4")
        try:
            deadline = time.time() + 6
            while time.time() < deadline and f.footage_ref() is None:
                time.sleep(0.1)
            host, port, rev = f.footage_ref()
            self.assertEqual((host, port, rev), ("127.0.0.1", 47999, "abcdef0123456789"))
        finally:
            f.stop()
            m.stop()
            reader.running = False

    def test_a_mac_masters_footage_is_found_by_the_show_port(self):
        """SyncPlayer on Mac has no `fs`; its footage answers on the show's TCP port (`dv`, else `sh.port`)."""
        isolated_ports(self)
        for beacon, expect in (({"dv": 47802}, 47802), ({"sh": {"port": 47810, "rev": "x"}}, 47810),
                               ({"dv": 47802, "sh": {"port": 47810}}, 47802), ({}, None), ({"dv": 0}, None),
                               ({"dv": True}, None)):
            f = sb.Follower(sb.Reader(), sb.Timeline(), file_label="a.mp4")
            try:
                msg = {"k": "b", "s": sb.Schedule(1, True, 0.0, 0.0, 20.0).to_json(),
                       "mid": "m", "since": 1.0, **beacon}
                f._on_beacon(sb.encode(msg), ("127.0.0.1", sb.BEACON_PORT), sb.host_now())
                got = f.footage_ref()
                self.assertEqual(got, ("127.0.0.1", expect, None) if expect else None, beacon)
            finally:
                f.stop()

    def test_problems_with_footage_go_in_the_warning(self):
        r = sb.make_report(name="box-1", file_label="m.mp4", seat=None, version="v",
                           stats=lambda: (1.0, True), power=lambda: [],
                           extra_warn=lambda: "素材がない: m.mp4")()
        self.assertEqual(r["warn"], "素材がない: m.mp4")
        r = sb.make_report(name="box-1", file_label="m.mp4", seat=None, version="v",
                           stats=lambda: (1.0, False), power=lambda: [],
                           extra_warn=lambda: "素材がない: m.mp4")()
        self.assertEqual(r["warn"], "mpv が止まっている")        # a stopped player comes first

    @needs_linux_loopback
    def test_a_box_without_its_movie_takes_it_from_the_master(self):
        isolated_ports(self)
        data = os.urandom(400_000)
        with tempfile.TemporaryDirectory() as tmp:
            src, dst = os.path.join(tmp, "share"), os.path.join(tmp, "box")
            os.makedirs(src)
            os.makedirs(dst)
            path = os.path.join(src, "movie.mp4")
            with open(path, "wb") as fh:
                fh.write(data)
            os.utime(path, (time.time() - 10, time.time() - 10))
            store = footage.Store(src, interval=0.2)
            server = footage.Server(store, port=0)
            reader = sb.Reader()
            reader.start()
            mt = sb.Timeline()
            mt.duration = 20.0
            m = sb.Master(reader, mt, name="master", file_label="movie.mp4", broadcast="127.255.255.255",
                          extra_targets=[], since=time.time(),
                          footage_fs=lambda: store.fs(server.port))
            stop = threading.Event()
            o = {"name": "box-9", "seat": None, "fetchAll": False, "fetchMBps": 8, "fetchReserveMB": 0,
                 "broadcast": "127.0.0.1"}
            result = {}
            t = threading.Thread(target=lambda: result.update(ok=sb.wait_for_footage(o, os.path.join(dst, "movie.mp4"), reader, stop, poll=0.1)),
                                 daemon=True)
            t.start()
            try:
                t.join(15)
                self.assertTrue(result.get("ok"))
                with open(os.path.join(dst, "movie.mp4"), "rb") as fh:
                    self.assertEqual(fh.read(), data)
                self.assertEqual(sorted(os.listdir(dst)), ["movie.mp4"])
            finally:
                stop.set()
                m.stop()
                server.stop()
                store.stop()
                reader.running = False

    def test_waiting_for_footage_ends_when_stopped(self):
        isolated_ports(self)
        with tempfile.TemporaryDirectory() as tmp:
            reader = sb.Reader()
            reader.start()
            stop = threading.Event()
            o = {"name": "box-9", "seat": None, "fetchAll": False, "fetchMBps": 8, "fetchReserveMB": 0,
                 "broadcast": "127.0.0.1"}
            threading.Timer(0.5, stop.set).start()
            try:
                self.assertFalse(sb.wait_for_footage(o, os.path.join(tmp, "movie.mp4"), reader, stop, poll=0.1))
            finally:
                reader.running = False


class DisplayModeTests(unittest.TestCase):
    LG = """Available modes for drm-connector=0.HDMI-A-2
  Mode 0: 3440x1440 (3440x1440@49.99Hz)
  Mode 1: 3440x1440 (3440x1440@29.99Hz)
  Mode 2: 2560x1080 (2560x1080@60.00Hz)
  Mode 3: 1920x1080 (1920x1080@60.00Hz)
  Mode 4: 1920x1080 (1920x1080@60.00Hz)
  Mode 5: 1920x1080 (1920x1080@59.94Hz)
  Mode 6: 1920x1080i (1920x1080@60.00Hz)
  Mode 7: 1920x1080i (1920x1080@59.94Hz)
  Mode 8: 1920x1080 (1920x1080@50.00Hz)
  Mode 9: 1920x1080i (1920x1080@50.00Hz)
  Mode 10: 1920x1080 (1920x1080@30.00Hz)
  Mode 11: 1920x1080 (1920x1080@29.97Hz)
  Mode 12: 1680x1050 (1680x1050@59.88Hz)
  Mode 17: 1280x720 (1280x720@60.00Hz)
"""

    def modes(self, *items):
        return [sb.DisplayMode(i, w, h, r, il) for i, (w, h, r, il) in enumerate(items)]

    def test_parse(self):
        ms = sb.parse_drm_modes(self.LG)
        self.assertEqual(len(ms), 14)
        self.assertEqual((ms[0].index, ms[0].width, ms[0].height, ms[0].refresh), (0, 3440, 1440, 49.99))
        self.assertTrue(ms[6].interlaced)
        self.assertEqual(ms[-1].index, 17)
        self.assertEqual(sb.parse_drm_modes("no screen found"), [])

    def test_a_wide_screen_at_50_hz_is_not_used_for_30_fps(self):
        # The screen's own first mode is 3440x1440 at 49.99 Hz: 30 fps would judder on it. The 60 Hz
        # mode with the same wide shape is taken (2560x1080), so the monitor does not stretch a 16:9 picture.
        m = sb.choose_display_mode(sb.parse_drm_modes(self.LG), 30.0, 1920, 1080)
        self.assertEqual((m.width, m.height, round(m.refresh)), (2560, 1080, 60))
        self.assertFalse(m.interlaced)

    def test_a_16_9_screen_gets_a_16_9_mode(self):
        ms = self.modes((1920, 1080, 60.0, False), (3840, 2160, 60.0, False), (1280, 720, 60.0, False),
                        (1024, 768, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 1920, 1080)
        self.assertEqual((m.width, m.height), (1920, 1080))

    def test_a_4_3_projector_is_not_given_a_16_9_mode(self):
        # Its own mode is 1024x768; a 1920x1080 signal would be squeezed into it by the projector.
        ms = self.modes((1024, 768, 60.0, False), (1920, 1080, 60.0, False), (800, 600, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 1920, 1080)
        self.assertEqual((m.width, m.height), (1024, 768))

    def test_the_screens_shape_gives_way_when_only_other_shapes_even_out(self):
        # The wide screen has only its 50 Hz mode in its own shape; 30 fps on 50 Hz would judder.
        ms = self.modes((3440, 1440, 50.0, False), (1920, 1080, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 1920, 1080)
        self.assertEqual((m.width, m.height, m.refresh), (1920, 1080, 60.0))

    def test_a_small_movie_takes_the_smallest_mode_of_the_screens_shape(self):
        ms = self.modes((1920, 1080, 60.0, False), (1280, 720, 60.0, False), (1024, 768, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 640, 360)
        self.assertEqual((m.width, m.height), (1280, 720))              # 16:9 like the screen, not 4:3

    def test_29_97_fps_takes_59_94_hz(self):
        ms = self.modes((1920, 1080, 60.0, False), (1920, 1080, 59.94, False), (1280, 720, 60.0, False))
        m = sb.choose_display_mode(ms, 29.97, 1920, 1080)
        self.assertEqual((m.width, m.height, m.refresh), (1920, 1080, 59.94))          # an exact multiple

    def test_29_97_fps_on_the_wide_monitor_keeps_the_screens_shape(self):
        # Only 1920x1080 has 59.94 Hz here; 2560x1080 at 60.00 Hz is 0.1 % off (a frame in 17 minutes) and
        # has the monitor's own shape, so it is taken.
        m = sb.choose_display_mode(sb.parse_drm_modes(self.LG), 29.97, 1920, 1080)
        self.assertEqual((m.width, m.height, m.refresh), (2560, 1080, 60.0))

    def test_25_fps_takes_50_hz(self):
        ms = self.modes((1920, 1080, 60.0, False), (1920, 1080, 50.0, False), (1280, 720, 60.0, False))
        m = sb.choose_display_mode(ms, 25.0, 1920, 1080)
        self.assertEqual((m.width, m.height, m.refresh), (1920, 1080, 50.0))

    def test_25_fps_on_the_wide_monitor_takes_its_own_50_hz_mode(self):
        m = sb.choose_display_mode(sb.parse_drm_modes(self.LG), 25.0, 1920, 1080)
        self.assertEqual((m.width, m.height, m.refresh), (3440, 1440, 49.99))

    def test_nothing_fits_leaves_the_screen_alone(self):
        ms = self.modes((1920, 1080, 60.0, False), (1920, 1080, 50.0, False))
        self.assertIsNone(sb.choose_display_mode(ms, 24.0, 1920, 1080))       # 24 fps: no 48/72/24 Hz
        self.assertIsNone(sb.choose_display_mode([], 30.0, 1920, 1080))

    def test_24_fps_takes_72_or_48_when_there_is_one(self):
        ms = self.modes((1920, 1080, 60.0, False), (1920, 1080, 48.0, False))
        self.assertEqual(sb.choose_display_mode(ms, 24.0, 1920, 1080).refresh, 48.0)

    def test_an_old_projector(self):
        ms = self.modes((1024, 768, 60.0, False), (800, 600, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 1920, 1080)
        self.assertEqual((m.width, m.height), (1024, 768))                    # the biggest it has

    def test_a_4k_screen_does_not_draw_in_4k(self):
        ms = self.modes((3840, 2160, 60.0, False), (1920, 1080, 60.0, False), (1280, 720, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 1920, 1080)
        self.assertEqual((m.width, m.height), (1920, 1080))

    def test_a_small_movie_takes_the_smallest_screen_that_holds_it(self):
        ms = self.modes((1920, 1080, 60.0, False), (1280, 720, 60.0, False), (1024, 768, 60.0, False))
        m = sb.choose_display_mode(ms, 30.0, 640, 360)
        self.assertEqual((m.width, m.height), (1280, 720))              # (the screen is 16:9)

    def test_only_interlaced_modes_are_used_when_there_is_nothing_else(self):
        ms = self.modes((1920, 1080, 60.0, True))
        self.assertTrue(sb.choose_display_mode(ms, 30.0, 1920, 1080).interlaced)

    def test_unknown_frame_rate_prefers_60_hz(self):
        m = sb.choose_display_mode(sb.parse_drm_modes(self.LG), None, 1920, 1080)
        self.assertEqual((m.width, m.height, round(m.refresh)), (2560, 1080, 60))

    def apply(self, args, mode="auto", modes=None, fps=30.0):
        keep = sb.list_drm_modes, sb.probe_movie
        sb.list_drm_modes = lambda binary="mpv": modes if modes is not None else sb.parse_drm_modes(self.LG)
        sb.probe_movie = lambda path: (fps, 1920, 1080)
        try:
            o = {"mpvArgs": list(args), "mpv": "mpv", "displayMode": mode}
            sb.apply_display_mode(o, "movie.mp4")
            return o["mpvArgs"]
        finally:
            sb.list_drm_modes, sb.probe_movie = keep

    def test_apply(self):
        drm = ["--vo=gpu", "--gpu-context=drm", "--hwdec=auto"]
        self.assertEqual(self.apply(drm)[-1], "--drm-mode=2")           # 2560x1080@60: the LG's own shape
        self.assertEqual(self.apply(drm, mode="1280x720@60")[-1], "--drm-mode=1280x720@60")
        self.assertEqual(self.apply(drm, mode="preferred"), drm)
        self.assertEqual(self.apply(drm, modes=[]), drm)                       # unreadable: leave it
        self.assertEqual(self.apply(["--vo=null"]), ["--vo=null"])              # no screen output
        named = drm + ["--drm-mode=1920x1080@50"]
        self.assertEqual(self.apply(named), named)                              # the settings win


class BonjourTests(unittest.TestCase):
    """The iPhones and iPads that say they are here over Bonjour (avahi-browse's output, parsed)."""

    T = "_syncplayer-here._udp"
    SAMPLE = (
        "+;eth0;IPv4;iPad\\032mini;" + T + ";local\n"
        "+;eth0;IPv6;iPad\\032mini;" + T + ";local\n"
        "=;eth0;IPv6;iPad\\032mini;" + T + ";local;iPad-mini.local;fe80::1c2:3;47801;"
        '"n=iPad mini" "os=ios" "ver=0.4.0" "seat=A" "sc=1" "screens=2"\n'
        "=;eth0;IPv4;iPad\\032mini;" + T + ";local;iPad-mini.local;192.168.2.40;47801;"
        '"n=iPad mini" "os=ios" "ver=0.4.0" "seat=A" "sc=1" "screens=2"\n'
        "=;eth0;IPv4;iPhone;" + T + ";local;iPhone.local;192.168.2.41;47801;"
        '"os=ios" "sc=0" "screens=x"\n'
        "=;eth0;IPv4;other;_http._tcp;local;other.local;192.168.2.9;80;\n"
        "garbage\n"
    )

    def test_a_resolved_line_becomes_a_machine(self):
        ms = sb.parse_avahi(self.SAMPLE)
        self.assertEqual([m["name"] for m in ms], ["iPad mini", "iPhone"])
        pad, phone = ms
        self.assertEqual((pad["os"], pad["ver"], pad["seat"], pad["sc"], pad["screens"]),
                         ("ios", "0.4.0", "A", True, 2))
        self.assertEqual(pad["address"], "192.168.2.40")        # IPv4 and IPv6 are one machine; IPv4 wins
        self.assertEqual((phone["name"], phone["seat"], phone["sc"], phone["screens"], phone["address"]),
                         ("iPhone", None, False, None, "192.168.2.41"))   # no n= : the service's name

    def test_only_the_ipv6_address_is_used_when_there_is_no_other(self):
        line = "=;eth0;IPv6;pad;" + self.T + ';local;pad.local;fe80::1;47801;"n=pad"\n'
        self.assertEqual(sb.parse_avahi(line)[0]["address"], "fe80::1")

    def test_a_service_that_went_away_is_taken_out(self):
        gone = "-;eth0;IPv4;iPhone;" + self.T + ";local\n"
        self.assertEqual([m["name"] for m in sb.parse_avahi(self.SAMPLE + gone)], ["iPad mini"])
        self.assertEqual(sb.parse_avahi(""), [])
        self.assertEqual(sb.parse_avahi("+;eth0;IPv4;x;" + self.T + ";local\n"), [])     # not resolved yet

    def test_escapes_and_quotes_in_the_text_part(self):
        line = ("=;eth0;IPv4;a\\032\\092b;" + self.T + ";local;h.local;10.0.0.5;47801;"
                '"n=say \\"hi\\" \\195\\169" "seat=B;1"\n')
        m = sb.parse_avahi(line)[0]
        self.assertEqual((m["name"], m["seat"]), ('say "hi" é', "B;1"))

    def test_a_missing_avahi_browse_gives_an_empty_list_and_a_reason(self):
        def missing():
            raise FileNotFoundError("avahi-browse")
        watch = sb.BonjourWatch(run=missing)
        watch.look()
        d = watch.snapshot()
        self.assertEqual((d["available"], d["machines"]), (False, []))
        self.assertIn("not installed", d["reason"])

    def test_a_failing_avahi_browse_empties_the_list_and_it_recovers(self):
        outputs = [self.SAMPLE, RuntimeError("avahi-browse ended with 1"), self.SAMPLE]

        def run():
            x = outputs.pop(0)
            if isinstance(x, Exception):
                raise x
            return x
        watch = sb.BonjourWatch(run=run)
        watch.look()
        self.assertEqual((watch.snapshot()["available"], len(watch.snapshot()["machines"])), (True, 2))
        watch.look()
        self.assertEqual((watch.snapshot()["available"], watch.snapshot()["machines"]), (False, []))
        watch.look()
        self.assertEqual(len(watch.snapshot()["machines"]), 2)

    def test_the_machines_are_in_the_status_and_the_page_has_a_table_for_them(self):
        watch = sb.BonjourWatch(run=lambda: self.SAMPLE)
        watch.look()
        mpv = mock.Mock(alive=False)
        tl = sb.Timeline()
        d = sb.box_status(name="box-1", label="a.mp4", node=object(), timeline=tl, stats=sb.ControlStats(),
                          mpv=mpv, system=sp.SystemInfo("/"), bonjour=watch)
        self.assertEqual([m["name"] for m in d["bonjour"]["machines"]], ["iPad mini", "iPhone"])
        web = sp.StatusServer(0, lambda: d)
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{web.port}/status.json", timeout=3) as r:
                self.assertIn("iPad mini", r.read().decode())
            with urllib.request.urlopen(f"http://127.0.0.1:{web.port}/", timeout=3) as r:
                page = r.read().decode()
        finally:
            web.stop()
        self.assertIn("同じ LAN の機器（Bonjour）", page)
        self.assertIn("Bonjour 未対応", page)
        self.assertNotIn("innerHTML", page)
        self.assertIsNone(sb.box_status(name="b", label="a", node=object(), timeline=tl, stats=sb.ControlStats(),
                                        mpv=mpv, system=sp.SystemInfo("/"))["bonjour"])


class StatusPageTests(unittest.TestCase):
    """The read-only status page, over real HTTP on this machine."""

    def get(self, web, path, method="GET"):
        req = urllib.request.Request(f"http://127.0.0.1:{web.port}{path}", method=method,
                                     data=b"x" if method == "POST" else None)
        try:
            with urllib.request.urlopen(req, timeout=3) as r:
                return r.status, r.headers.get("Content-Type"), r.read()
        except urllib.error.HTTPError as e:
            return e.code, e.headers.get("Content-Type"), e.read()

    def test_page_status_and_no_writing(self):
        web = sp.StatusServer(0, lambda: {"name": "box-1", "meanMs": 1.5}, sample=lambda: 1.234)
        try:
            code, kind, body = self.get(web, "/")
            self.assertEqual((code, kind), (200, "text/html; charset=utf-8"))
            self.assertNotIn(b"innerHTML", body)               # names come from the network
            time.sleep(1.2)
            code, _, body = self.get(web, "/status.json")
            d = json.loads(body)
            self.assertEqual((code, d["name"], d["frames"]), (200, "box-1", False))
            self.assertEqual(d["history"][-1], 1.23)
            self.assertEqual(self.get(web, "/frame.jpg")[0], 404)
            self.assertEqual(self.get(web, "/../syncbox.py")[0], 404)
            self.assertEqual(self.get(web, "/status.json", method="POST")[0], 501)
        finally:
            web.stop()

    def test_frames_are_rate_limited_and_may_fail(self):
        calls = []

        def grab(path):
            calls.append(path)
            with open(path, "wb") as f:
                f.write(b"jpeg%d" % len(calls))
            return True

        with tempfile.TemporaryDirectory() as d:
            web = sp.StatusServer(0, dict, sp.Frames(grab, d, interval=30))
            try:
                self.assertEqual(self.get(web, "/frame.jpg"), (200, "image/jpeg", b"jpeg1"))
                self.assertEqual(self.get(web, "/frame.jpg?t=2")[2], b"jpeg1")
                self.assertEqual(len(calls), 1)
            finally:
                web.stop()

            def broken(_path):
                raise OSError("no picture")

            web = sp.StatusServer(0, dict, sp.Frames(broken, d, interval=0))
            try:
                self.assertEqual(self.get(web, "/frame.jpg")[0], 503)
                self.assertEqual(self.get(web, "/status.json")[0], 200)
            finally:
                web.stop()

    def test_a_failing_status_does_not_stop_the_page(self):
        web = sp.StatusServer(0, lambda: 1 / 0)
        try:
            self.assertEqual(self.get(web, "/status.json")[0], 500)
            self.assertEqual(self.get(web, "/")[0], 200)
        finally:
            web.stop()

    def test_power_flags(self):
        self.assertEqual(sp.throttle_notes(0), [])
        self.assertEqual(sp.throttle_notes(0x50000), ["電圧不足があった", "速度低下があった"])


class ScreenWaitTests(unittest.TestCase):
    def sysfs(self, **states):
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        for name, state in states.items():
            os.makedirs(os.path.join(d, name.replace("_", "-")))
            self.set(d, name, state)
        return d

    def set(self, d, name, state):
        with open(os.path.join(d, name.replace("_", "-"), "status"), "w") as f:
            f.write(state + "\n")

    def test_the_writeback_connector_is_not_a_screen(self):
        d = self.sysfs(card1_HDMI_A_1="disconnected", card1_HDMI_A_2="disconnected", card1_Writeback_1="unknown")
        self.assertFalse(sb.screen_connected(d))
        self.set(d, "card1_HDMI_A_2", "connected")
        self.assertTrue(sb.screen_connected(d))

    def test_no_connectors_listed_does_not_block(self):
        self.assertTrue(sb.screen_connected(self.sysfs()))

    def test_waits_until_a_screen_is_plugged_in(self):
        d = self.sysfs(card1_HDMI_A_1="disconnected")
        plug = threading.Timer(0.1, self.set, (d, "card1_HDMI_A_1", "connected"))
        plug.start()
        self.addCleanup(plug.cancel)
        t0 = time.monotonic()
        self.assertTrue(sb.wait_for_screen({"mpvArgs": ["--gpu-context=drm"]}, threading.Event(), d, 0.02, 0.0))
        self.assertGreaterEqual(time.monotonic() - t0, 0.08)

    def test_stopping_ends_the_wait(self):
        d = self.sysfs(card1_HDMI_A_1="disconnected")
        stop = threading.Event()
        threading.Timer(0.05, stop.set).start()
        self.assertFalse(sb.wait_for_screen({"mpvArgs": ["--vo=drm"]}, stop, d, 0.02, 0.0))

    def test_no_wait_without_drm_output(self):
        d = self.sysfs(card1_HDMI_A_1="disconnected")
        self.assertTrue(sb.wait_for_screen({"mpvArgs": ["--vo=null"]}, threading.Event(), d))


class ScreenWatchTests(unittest.TestCase):
    OLD, NEW = {"card1-HDMI-A-2": "old"}, {"card1-HDMI-A-2": "new"}

    def looks(self, watch, *states):
        return [watch.step(s) for s in states]

    def test_the_same_screen_changes_nothing(self):
        self.assertEqual(self.looks(sb.ScreenWatch(self.OLD), self.OLD, self.OLD, self.OLD, self.OLD), [False] * 4)

    def test_another_screen_counts_once_it_has_settled(self):
        self.assertEqual(self.looks(sb.ScreenWatch(self.OLD), self.NEW, self.NEW, self.NEW), [False, False, True])

    def test_nothing_plugged_in_is_waited_out_and_plugging_in_again_counts(self):
        w = sb.ScreenWatch(self.OLD)
        self.assertEqual(self.looks(w, {}, {}, {}, {}), [False] * 4)
        self.assertEqual(self.looks(w, self.OLD, self.OLD, self.OLD), [False, False, True])

    def test_a_blink_of_the_contact_is_passed_over(self):
        self.assertEqual(self.looks(sb.ScreenWatch(self.OLD), {}, self.OLD, self.OLD, self.OLD, self.OLD), [False] * 5)
        self.assertEqual(self.looks(sb.ScreenWatch(self.OLD), self.NEW, self.OLD, self.NEW, self.OLD), [False] * 4)

    def test_the_screens_are_read_with_what_they_say_about_themselves(self):
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        for name, status, edid in (("card1-HDMI-A-1", "disconnected", b""), ("card1-HDMI-A-2", "connected", b"abc"),
                                   ("card1-Writeback-1", "unknown", b"")):
            os.makedirs(os.path.join(d, name))
            with open(os.path.join(d, name, "status"), "w") as f:
                f.write(status + "\n")
            with open(os.path.join(d, name, "edid"), "wb") as f:
                f.write(edid)
        self.assertEqual(sb.connected_screens(d), {"card1-HDMI-A-2": hashlib.sha256(b"abc").hexdigest()})


class MpvOutputTests(unittest.TestCase):
    def test_a_failed_query_of_the_modes_logs_what_mpv_said(self):
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        fake = os.path.join(d, "mpv")
        with open(fake, "w") as f:
            f.write("#!/bin/sh\necho 'Failed to open the screen' >&2\nexit 2\n")
        os.chmod(fake, 0o755)
        said = []
        real, sb.log = sb.log, lambda *a: said.append(" ".join(str(x) for x in a))
        self.addCleanup(setattr, sb, "log", real)
        self.assertEqual(sb.list_drm_modes(fake), [])
        self.assertIn("ended with 2", said[0])
        self.assertEqual(said[1], "  mpv: Failed to open the screen")


def a_show(**seats):
    """seats: name -> list of screens, each a list of (movie, visible) from back to front."""
    names = sorted({m for screens in seats.values() for sc in screens for m, _ in sc})
    return {"clips": [{"id": "c" + str(i), "path": n} for i, n in enumerate(names)],
            "seats": [{"name": s, "outputs": [{"id": s + str(i + 1),
                                               "layers": [{"clipID": "c" + str(names.index(m)), "visible": v}
                                                          for m, v in sc]} for i, sc in enumerate(screens)]}
                      for s, screens in seats.items()]}


class SeatTests(unittest.TestCase):
    def folder(self, *files):
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        for n in files:
            with open(os.path.join(d, n), "w") as f:
                f.write("x")
        return d

    def keeper(self, d, show, seat=None, **kw):
        return sb.SeatKeeper(os.path.join(d, "seat-state.json"), d, seat, fetch=lambda ref: show, **kw)

    def test_the_front_visible_layer_of_the_picked_screen(self):
        show = a_show(A=[[("back.mp4", True), ("front.mp4", True), ("hidden.mp4", False)]],
                      B=[[("hidden.mp4", False)], [("second.mp4", True)]], C=[])
        self.assertEqual(sb.seat_movie(show, "A"), "front.mp4")
        self.assertEqual(sb.seat_movie(show, "B"), sb.BLACK)               # screen 1 is empty: not screen 2's
        self.assertEqual(sb.seat_movie(show, "B", "B2"), "second.mp4")
        self.assertEqual(sb.seat_movie(show, "B", "A1"), sb.BLACK)         # not this seat's: the first screen
        self.assertEqual(sb.seat_movie(show, "C"), sb.BLACK)               # no screens at all
        self.assertIsNone(sb.seat_movie(show, "nope"))
        self.assertIsNone(sb.seat_movie({"seats": 3}, "A"))

    def test_an_assigned_seat_changes_the_movie_and_is_remembered(self):
        d = self.folder("a.mp4", "b.mp4")
        show = a_show(A=[[("a.mp4", True)]], B=[[("b.mp4", True)]])
        ref = ("h", 1, "r1", 10)
        k = self.keeper(d, show)
        self.assertIsNone(k.step("a.mp4", None, ref))          # no seat: the movie stays
        self.assertEqual(k.step("a.mp4", "B", ref), "b.mp4")
        again = self.keeper(d, show)
        self.assertEqual((again.seat, again.movie), ("B", "b.mp4"))
        self.assertIsNone(again.step("b.mp4", None, ref))

    def test_a_movie_not_here_yet_is_asked_for_first(self):
        d = self.folder("a.mp4")
        k = self.keeper(d, a_show(B=[[("b.mp4", True)]]))
        self.assertIsNone(k.step("a.mp4", "B", ("h", 1, "r1", 10)))
        self.assertEqual(k.pending, "b.mp4")
        with open(os.path.join(d, "b.mp4"), "w") as f:
            f.write("x")
        self.assertEqual(k.step("a.mp4", "B", ("h", 1, "r1", 10)), "b.mp4")
        self.assertIsNone(k.pending)

    def test_an_unreadable_movie_is_not_changed_to(self):
        d = self.folder("a.mp4", "b.mp4")
        k = self.keeper(d, a_show(B=[[("b.mp4", True)]]), readable=lambda p: False)
        self.assertIsNone(k.step("a.mp4", "B", ("h", 1, "r1", 10)))
        self.assertIsNone(k.movie)

    def test_changed_settings_win_over_what_was_kept(self):
        d = self.folder()
        k = self.keeper(d, {}, seat="A")
        k.step("a.mp4", "B", None)
        self.assertEqual(self.keeper(d, {}, seat="A").seat, "B")
        self.assertEqual(self.keeper(d, {}, seat="C").seat, "C")

    def test_an_empty_screen_is_black_and_nothing_is_asked_for(self):
        d = self.folder("a.mp4", "b.mp4")
        show = a_show(B=[[], [("b.mp4", True)]])
        ref = ("h", 1, "r1", 10)
        k = self.keeper(d, show)
        self.assertEqual(k.step("a.mp4", "B", ref), sb.BLACK)
        self.assertIsNone(k.pending)
        again = self.keeper(d, show)
        self.assertEqual(again.movie, sb.BLACK)                            # comes back black after a restart
        self.assertIsNone(again.step(sb.BLACK, None, ref))
        self.assertEqual(again.step(sb.BLACK, None, ref, "B2"), "b.mp4")   # the master picks screen 2

    def test_the_black_picture_is_a_movie_that_no_footage_can_replace(self):
        d = self.folder()
        path = os.path.join(d, sb.BLACK)
        sb.write_black(path)
        with open(path, "rb") as f:
            data = f.read()
        self.assertTrue(data.startswith(b"YUV4MPEG2 W64 H36 F30:1 "))
        self.assertEqual(data.count(b"FRAME\n"), 30)
        self.assertFalse(footage.valid_name(sb.BLACK))

    def test_the_ping_says_it_is_a_one_screen_device(self):
        def report(**kw):
            return sb.make_report(name="box-1", file_label="a.mp4", seat=None, version="v",
                                  stats=lambda: (None, True), power=lambda: None, **kw)()
        self.assertEqual(report()["screens"], 1)
        self.assertNotIn("dur", report())
        self.assertIsNone(report(black=True)["dur"])

    def test_the_ping_says_the_seat_or_that_none_is_chosen(self):
        seat = [None]
        r = sb.make_report(name="box-1", file_label="a.mp4", seat=lambda: seat[0], version="v",
                           stats=lambda: (None, True), power=lambda: None)
        self.assertEqual((r().get("seat"), r().get("sc")), (None, False))
        seat[0] = "B"
        self.assertEqual((r().get("seat"), r().get("sc")), ("B", None))

    def test_the_show_is_fetched_and_checked(self):
        body = json.dumps(a_show(A=[[("a.mp4", True)]])).encode()
        srv = socket.socket()
        srv.bind(("127.0.0.1", 0))
        srv.listen()
        self.addCleanup(srv.close)

        def serve():
            for _ in range(2):
                c, _a = srv.accept()
                with c:
                    c.recv(1000)
                    c.sendall(b"HTTP/1.0 200 OK\r\nContent-Length: %d\r\n\r\n" % len(body) + body)
        threading.Thread(target=serve, daemon=True).start()
        port = srv.getsockname()[1]
        rev = hashlib.sha256(body).hexdigest()[:16]
        self.assertEqual(sb.seat_movie(sb.fetch_show(("127.0.0.1", port, rev, len(body))), "A"), "a.mp4")
        self.assertIsNone(sb.fetch_show(("127.0.0.1", port, "0" * 16, len(body))))

    def test_the_follower_reads_its_seat_and_the_show_from_the_beacon(self):
        isolated_ports(self)
        reader = sb.Reader()
        f = sb.Follower(reader, sb.Timeline(), file_label="a.mp4", name="box-1")
        self.addCleanup(f.stop)
        beacon = {"k": "b", "mid": "m", "since": 1.0, "s": sb.Schedule(1, False, 0.0, 0.0, 20.0).to_json(),
                  "sa": {"box-1": "B", "other": "A"}, "ss": {"box-1": "B2", "other": "A1"}, "sh": {"id": "x", "rev": "r1", "size": 10, "port": 47802}}
        f._on_beacon(sb.encode(beacon), ("127.0.0.1", sb.BEACON_PORT), sb.host_now())
        self.assertEqual(f.assigned, "B")
        self.assertEqual(f.screen, "B2")
        del beacon["ss"]
        f._on_beacon(sb.encode(beacon), ("127.0.0.1", sb.BEACON_PORT), sb.host_now())
        self.assertIsNone(f.screen)                                        # not named: the first screen
        self.assertEqual(f.show, ("127.0.0.1", 47802, "r1", 10))



class ChannelFilterTest(unittest.TestCase):
    """Mac Audio's separate L / R volumes (#483) for the box's mpv."""

    def test_equal_or_missing_right_volume_adds_nothing(self):
        self.assertEqual(sb.channel_filter(0.7, None), [])
        self.assertEqual(sb.channel_filter(0.7, 0.7), [])

    def test_the_quieter_channel_is_scaled_against_the_louder(self):
        self.assertEqual(sb.channel_filter(0.5, 1.0), ["--af=lavfi=[pan=stereo|c0=0.5000*c0|c1=1.0000*c1]"])
        self.assertEqual(sb.channel_filter(0.2, 0.1), ["--af=lavfi=[pan=stereo|c0=1.0000*c0|c1=0.5000*c1]"])
        self.assertEqual(sb.channel_filter(0.0, 1.0), ["--af=lavfi=[pan=stereo|c0=0.0000*c0|c1=1.0000*c1]"])

    def test_values_are_held_inside_zero_to_one(self):
        self.assertEqual(sb.channel_filter(2.0, 0.5), ["--af=lavfi=[pan=stereo|c0=1.0000*c0|c1=0.5000*c1]"])


if __name__ == "__main__":
    unittest.main()
