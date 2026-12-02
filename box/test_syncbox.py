"""Tests for syncbox.py without mpv: a simulated player on a virtual clock, and a master and a
follower talking over this machine's UDP. Run: python3 -m unittest box/test_syncbox.py"""

import json
import os
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import statuspage as sp  # noqa: E402
import syncbox as sb  # noqa: E402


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
                 loop_gap=0.0, seek_gap=0.0):
        self.c, self.dur, self.fps, self.drift, self.loop = clock, dur, fps, drift, loop
        self.loop_gap, self.seek_gap = loop_gap, seek_gap   # picture lateness after mpv's own loop / a seek
        self.seek_cost = seek_cost
        self.pos0, self.t0 = 0.0, clock.now()
        self._paused, self.speed = True, 1.0
        self.seeks = 0

    def _raw(self):
        p = self.pos0
        if not self._paused:
            p += (self.c.now() - self.t0) * self.speed * self.drift
        if self.loop:
            if p >= self.dur:            # mpv's own loop: the picture comes back a little late
                self.pos0, self.t0 = p % self.dur - self.loop_gap, self.c.now()
                p = self.pos0
            return p % self.dur
        return min(p, self.dur)

    def _rebase(self):
        self.pos0, self.t0 = self._raw(), self.c.now()

    def position(self):
        p = self._raw()
        return int(p * self.fps) / self.fps

    def paused(self):
        return self._paused

    def set_paused(self, p):
        self._rebase()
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

    def test_seam_leaves_a_clean_loop_alone(self):
        c = Clock()
        tl = make(c, 20.0, sb.Schedule(1, True, c.now(), 0.0))
        pl = SimPlayer(c, 20.0)                                  # mpv loops without a gap
        ctl = sb.Controller(tl, pl, now=c.now, sleep=c.sleep)
        run(ctl, c, 70)
        self.assertEqual(ctl.seam_lead, 0.0)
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


class NetworkTests(unittest.TestCase):
    """A master and a follower on this machine, over real UDP (127.0.0.1)."""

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


class ReportTests(unittest.TestCase):
    """What a box tells the master about itself (so a Mac's Setup list and Seat Map can show it)."""

    def report(self, offset=1.5, alive=True, power=None, seat=None):
        return sb.make_report(name="box-1", file_label="movie.mp4", seat=seat, version="syncbox-0.1.0",
                              stats=lambda: (offset, alive), power=lambda: power)()

    def test_fields(self):
        r = self.report(seat="左")
        self.assertEqual(r, {"name": "box-1", "ver": "syncbox-0.1.0", "os": "linux",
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

    def test_the_master_hears_the_box_over_udp(self):
        reader = sb.Reader()
        reader.start()
        mt, ft = sb.Timeline(), sb.Timeline()
        mt.duration = ft.duration = 20.0
        m = sb.Master(reader, mt, name="master", file_label="a.mp4", broadcast="127.255.255.255",
                      extra_targets=[], since=time.time())
        f = sb.Follower(reader, ft, file_label="a.mp4",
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


if __name__ == "__main__":
    unittest.main()
