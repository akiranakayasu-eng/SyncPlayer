"""Tests for footage.py: the store, the server and the fetcher, over real TCP on this machine.
Run: python3 -m unittest box/test_footage.py"""

import hashlib
import http.client
import json
import os
import sys
import tempfile
import threading
import time
import unittest
import urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import footage as fo  # noqa: E402


def write(path, data, age=10.0):
    with open(path, "wb") as f:
        f.write(data)
    t = time.time() - age
    os.utime(path, (t, t))


def read(path):
    with open(path, "rb") as f:
        return f.read()


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Rig:
    """A master folder with a store and a server, and an empty follower folder."""

    def __init__(self, files=None):
        self.tmp = tempfile.TemporaryDirectory()
        self.src = os.path.join(self.tmp.name, "share")
        self.dst = os.path.join(self.tmp.name, "box")
        os.makedirs(self.src)
        os.makedirs(self.dst)
        for name, data in (files or {}).items():
            write(os.path.join(self.src, name), data)
        self.store = fo.Store(self.src, interval=0.2)
        self.server = fo.Server(self.store, port=0)
        self.port = self.server.port

    def fetcher(self, wanted=("movie.mp4",), **kw):
        kw.setdefault("reserve", 0)
        return fo.Fetcher(self.dst, lambda: list(wanted), **kw)

    def refresh(self):
        self.store.refresh()

    def close(self):
        self.server.stop()
        self.store.stop()
        self.tmp.cleanup()


def get(port, path, headers=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        c.request("GET", path, headers=headers or {})
        r = c.getresponse()
        return r.status, dict(r.getheaders()), r.read()
    finally:
        c.close()


class SourceTests(unittest.TestCase):
    def test_parse_source(self):
        self.assertEqual(fo.parse_source("192.168.2.1"), ("192.168.2.1", 47802))
        self.assertEqual(fo.parse_source("mac.local:5000"), ("mac.local", 5000))
        self.assertEqual(fo.parse_source("[fe80::1]:6000"), ("fe80::1", 6000))
        self.assertEqual(fo.parse_source("[::1]"), ("::1", 47802))
        self.assertEqual(fo.parse_source(" 10.0.0.5 "), ("10.0.0.5", 47802))


class NameTests(unittest.TestCase):
    def test_valid_names(self):
        for ok in ("movie.mp4", "映像 1.mov", "a b-c_d.mkv", "x" * 200):
            self.assertTrue(fo.valid_name(ok), ok)
        for bad in ("", ".", "..", ".hidden", "a/b", "a\\b", "../x", "x.part", "x.part.json", "a\x00b",
                    "a\nb", "x" * 201, None, 5):
            self.assertFalse(fo.valid_name(bad), repr(bad))


class StoreTests(unittest.TestCase):
    def test_manifest(self):
        r = Rig({"movie.mp4": b"A" * 1000, "b.mov": b"B" * 10})
        try:
            os.makedirs(os.path.join(r.src, "sub"))
            write(os.path.join(r.src, "sub", "inner.mp4"), b"x")
            write(os.path.join(r.src, ".hidden"), b"x")
            write(os.path.join(r.src, "half.mp4.part"), b"x")
            write(os.path.join(r.src, "fresh.mp4"), b"x", age=0.0)           # still being written
            r.refresh()
            files = json.loads(r.store.manifest_bytes())["files"]
            self.assertEqual([f["name"] for f in files], ["b.mov", "movie.mp4"])
            self.assertEqual(files[1], {"name": "movie.mp4", "size": 1000, "sha256": sha(b"A" * 1000)})
            rev = r.store.rev()
            self.assertEqual(len(rev), 16)
            self.assertEqual(r.store.fs(r.port), {"rev": rev, "n": 2, "port": r.port})
            write(os.path.join(r.src, "movie.mp4"), b"C" * 1000)
            r.refresh()
            self.assertNotEqual(r.store.rev(), rev)                          # a new hash: a new rev
            os.unlink(os.path.join(r.src, "b.mov"))
            r.refresh()
            self.assertEqual(r.store.count(), 1)
        finally:
            r.close()


class ServerTests(unittest.TestCase):
    def test_manifest_file_range_and_refusals(self):
        data = os.urandom(300_000)
        r = Rig({"movie.mp4": data, "映像 1.mov": b"hello"})
        try:
            code, h, body = get(r.port, "/footage")
            self.assertEqual((code, h["Content-Type"]), (200, "application/json"))
            self.assertEqual(body, r.store.manifest_bytes())
            code, h, body = get(r.port, "/footage/movie.mp4")
            self.assertEqual((code, body, h["Content-Length"]), (200, data, str(len(data))))
            code, h, body = get(r.port, "/footage/movie.mp4", {"Range": "bytes=100000-"})
            self.assertEqual((code, body), (206, data[100000:]))
            self.assertEqual(h["Content-Range"], f"bytes 100000-{len(data) - 1}/{len(data)}")
            code, _, body = get(r.port, "/footage/" + urllib.parse.quote("映像 1.mov"))
            self.assertEqual((code, body), (200, b"hello"))
            self.assertEqual(get(r.port, "/footage/movie.mp4", {"Range": f"bytes={len(data)}-"})[0], 416)
            self.assertEqual(get(r.port, "/footage/movie.mp4", {"Range": "bytes=0-5"})[0], 416)  # only "from-"
            for bad in ("/footage/nothing.mp4", "/footage/..%2F..%2Fetc%2Fpasswd", "/footage/%2e%2e",
                        "/footage/", "/other", "/footage/movie.mp4.part", "/footage/sub%2Fx"):
                self.assertEqual(get(r.port, bad)[0], 404, bad)
            c = http.client.HTTPConnection("127.0.0.1", r.port, timeout=5)
            c.request("POST", "/footage", body=b"x")
            self.assertEqual(c.getresponse().status, 501)                    # nothing can be written
            c.close()
            self.assertEqual(sorted(os.listdir(r.src)), ["movie.mp4", "映像 1.mov"])
        finally:
            r.close()

    def test_file_transfers_are_limited_to_four(self):
        r = Rig({"movie.mp4": b"A" * 10})
        try:
            for _ in range(fo.FILE_TRANSFERS):
                self.assertTrue(r.server.file_slots.acquire(blocking=False))
            self.assertEqual(get(r.port, "/footage/movie.mp4")[0], 503)
            self.assertEqual(get(r.port, "/footage")[0], 200)                # the manifest is not blocked
            r.server.file_slots.release()
            self.assertEqual(get(r.port, "/footage/movie.mp4")[0], 200)
        finally:
            r.close()


class FetcherTests(unittest.TestCase):
    def test_takes_a_missing_file_and_does_not_take_it_again(self):
        data = os.urandom(1_200_000)
        r = Rig({"movie.mp4": data})
        try:
            f = r.fetcher()
            replaced = []
            f.on_replaced = replaced.append
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            with open(os.path.join(r.dst, "movie.mp4"), "rb") as fh:
                self.assertEqual(fh.read(), data)
            self.assertEqual(f.snapshot()["movie.mp4"]["state"], "ok")
            self.assertEqual(replaced, ["movie.mp4"])
            self.assertEqual(sorted(os.listdir(r.dst)), ["movie.mp4"])       # no .part or .json left
            sent = r.server.sent
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(r.server.sent, sent)                            # same file: nothing sent
            self.assertEqual(replaced, ["movie.mp4"])
            self.assertIsNone(f.warn())
        finally:
            r.close()

    def test_a_different_copy_is_replaced_and_swapped_in_atomically(self):
        old, new = b"O" * 500_000, b"N" * 700_000
        r = Rig({"movie.mp4": new})
        try:
            write(os.path.join(r.dst, "movie.mp4"), old)
            f = r.fetcher()
            seen = []
            f.on_replaced = lambda name: seen.append(read(os.path.join(r.dst, name)))
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(seen, [new])
        finally:
            r.close()

    def test_a_movie_on_screen_is_taken_gently(self):
        data = os.urandom(1_000_000)
        r = Rig({"movie.mp4": data})
        try:
            write(os.path.join(r.dst, "movie.mp4"), b"old")
            f = r.fetcher(limit_mbps=2.0, playing=lambda name: True)
            t = time.monotonic()
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            slow = time.monotonic() - t
            write(os.path.join(r.dst, "movie.mp4"), b"old")
            f2 = r.fetcher(limit_mbps=2.0, playing=lambda name: False)
            t = time.monotonic()
            self.assertTrue(f2.run("127.0.0.1", r.port, r.store.rev()))
            fast = time.monotonic() - t
            self.assertGreater(slow, 0.35)                                   # 1 MB at 2 MB/s
            self.assertLess(fast, slow)
        finally:
            r.close()

    def test_a_missing_movie_is_taken_at_full_speed_even_if_it_is_the_one_to_play(self):
        data = os.urandom(1_000_000)
        r = Rig({"movie.mp4": data})
        try:
            f = r.fetcher(limit_mbps=0.5, playing=lambda name: True)          # nothing on screen yet
            t = time.monotonic()
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertLess(time.monotonic() - t, 1.0)
        finally:
            r.close()

    def test_an_interrupted_transfer_continues(self):
        data = os.urandom(800_000)
        r = Rig({"movie.mp4": data})
        try:
            part = os.path.join(r.dst, "movie.mp4.part")
            write(part, data[:300_000])
            with open(part + ".json", "w") as m:
                json.dump({"sha256": sha(data), "size": len(data)}, m)
            f = r.fetcher()
            sent = r.server.sent
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(r.server.sent - sent, len(data) - 300_000)       # only the rest
            self.assertEqual(read(os.path.join(r.dst, "movie.mp4")), data)
        finally:
            r.close()

    def test_a_part_of_another_version_is_not_continued(self):
        data = os.urandom(500_000)
        r = Rig({"movie.mp4": data})
        try:
            part = os.path.join(r.dst, "movie.mp4.part")
            write(part, b"Z" * 200_000)
            with open(part + ".json", "w") as m:
                json.dump({"sha256": "0" * 64, "size": len(data)}, m)
            f = r.fetcher()
            sent = r.server.sent
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(r.server.sent - sent, len(data))                 # from the start
            self.assertEqual(read(os.path.join(r.dst, "movie.mp4")), data)
        finally:
            r.close()

    def test_a_file_that_does_not_match_its_hash_is_dropped(self):
        data = os.urandom(200_000)
        r = Rig({"movie.mp4": data})
        try:
            f = r.fetcher()
            real = f._get_manifest
            lie = lambda host, port: {**real(host, port), "files": [
                {"name": "movie.mp4", "size": len(data), "sha256": "f" * 64}]}
            f._get_manifest = lie
            self.assertFalse(f.run("127.0.0.1", r.port, "x"))
            self.assertEqual(f.snapshot()["movie.mp4"]["state"], "corrupt")
            self.assertEqual(f.warn(), "素材が壊れている: movie.mp4")
            self.assertEqual(os.listdir(r.dst), [])                          # nothing kept, nothing swapped in
        finally:
            r.close()

    def test_a_file_the_master_does_not_list_is_reported_not_deleted(self):
        r = Rig({"other.mp4": b"x" * 10})
        try:
            keep = os.path.join(r.dst, "movie.mp4")
            write(keep, b"mine")
            f = r.fetcher()
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(f.warn(), "素材がない: movie.mp4")
            self.assertEqual(read(keep), b"mine")               # never deleted
        finally:
            r.close()

    def test_not_enough_room(self):
        r = Rig({"movie.mp4": os.urandom(100_000)})
        try:
            f = r.fetcher(reserve=1 << 62)
            self.assertFalse(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(f.warn(), "容量不足: movie.mp4")
            self.assertEqual(os.listdir(r.dst), [])                          # nothing written
        finally:
            r.close()

    def test_unsafe_names_in_a_manifest_are_ignored(self):
        r = Rig({"movie.mp4": b"x" * 10})
        try:
            f = r.fetcher(fetch_all=True)
            f._get_manifest = lambda host, port: {"v": 1, "files": [
                {"name": "../evil", "size": 1, "sha256": "0" * 64},
                {"name": "a/b", "size": 1, "sha256": "0" * 64},
                {"name": ".hidden", "size": 1, "sha256": "0" * 64}]}
            self.assertTrue(f.run("127.0.0.1", r.port, "x"))
            self.assertEqual(os.listdir(r.dst), [])
            self.assertFalse(os.path.exists(os.path.join(r.tmp.name, "evil")))
        finally:
            r.close()

    def test_fetch_all_mirrors_the_list(self):
        r = Rig({"a.mp4": b"a" * 1000, "b.mp4": b"b" * 2000})
        try:
            f = r.fetcher(wanted=(), fetch_all=True)
            self.assertTrue(f.run("127.0.0.1", r.port, r.store.rev()))
            self.assertEqual(sorted(os.listdir(r.dst)), ["a.mp4", "b.mp4"])
        finally:
            r.close()

    def test_poll_follows_the_masters_rev(self):
        r = Rig({"movie.mp4": b"1" * 50_000})
        try:
            f = r.fetcher()
            ref = {"v": ("127.0.0.1", r.port, r.store.rev())}
            t = threading.Thread(target=f.poll, args=(lambda: ref["v"], 0.1), daemon=True)
            t.start()
            dest = os.path.join(r.dst, "movie.mp4")
            deadline = time.time() + 5
            while time.time() < deadline and not os.path.exists(dest):
                time.sleep(0.05)
            self.assertEqual(read(dest), b"1" * 50_000)
            write(os.path.join(r.src, "movie.mp4"), b"2" * 60_000)            # the master changes the file
            r.refresh()
            ref["v"] = ("127.0.0.1", r.port, r.store.rev())
            deadline = time.time() + 5
            while time.time() < deadline and read(dest) != b"2" * 60_000:
                time.sleep(0.05)
            self.assertEqual(read(dest), b"2" * 60_000)
            f.stop()
        finally:
            r.close()

    def test_a_fixed_source_is_watched_without_a_beacon(self):
        r = Rig({"movie.mp4": b"1" * 30_000})
        try:
            f = r.fetcher()
            t = threading.Thread(target=f.poll, args=(lambda: ("127.0.0.1", r.port, None), 0.1), daemon=True)
            t.start()
            dest = os.path.join(r.dst, "movie.mp4")
            deadline = time.time() + 5
            while time.time() < deadline and not os.path.exists(dest):
                time.sleep(0.05)
            self.assertEqual(read(dest), b"1" * 30_000)
            write(os.path.join(r.src, "movie.mp4"), b"2" * 40_000)            # the server's file changes
            r.refresh()
            deadline = time.time() + 12                                        # looked at every ~5 s
            while time.time() < deadline and read(dest) != b"2" * 40_000:
                time.sleep(0.1)
            self.assertEqual(read(dest), b"2" * 40_000)
            f.stop()
        finally:
            r.close()

    def test_a_file_the_master_has_not_hashed_yet_is_waited_for(self):
        data = os.urandom(50_000)
        r = Rig({"movie.mp4": data})
        try:
            f = r.fetcher()
            real = f._get_manifest
            f._get_manifest = lambda host, port: {**real(host, port), "files": [{"name": "movie.mp4", "size": len(data)}]}
            self.assertFalse(f.run("127.0.0.1", r.port, ""))          # the Mac master leaves `sha256` out until it is done
            self.assertEqual(f.snapshot()["movie.mp4"]["state"], "waiting")
            self.assertIsNone(f.warn())                                # waiting is not a problem to report
            self.assertEqual(os.listdir(r.dst), [])
            f._get_manifest = real                                     # the hash is there now
            self.assertTrue(f.run("127.0.0.1", r.port, ""))
            self.assertEqual(read(os.path.join(r.dst, "movie.mp4")), data)
        finally:
            r.close()

    def test_command_line_fetch(self):
        r = Rig({"a.mp4": b"a" * 5000, "b.mp4": b"b" * 7000})
        try:
            self.assertEqual(fo.main(["fetch", f"127.0.0.1:{r.port}", r.dst, "--reserve-mb", "0"]), 0)
            self.assertEqual(sorted(os.listdir(r.dst)), ["a.mp4", "b.mp4"])
            self.assertEqual(fo.main(["fetch", f"127.0.0.1:{r.port}", r.dst, "nothing.mp4", "--reserve-mb", "0"]), 1)
        finally:
            r.close()

    def test_a_master_that_is_gone_is_a_retry_not_an_error(self):
        r = Rig({"movie.mp4": b"x"})
        port = r.port
        r.close()
        with tempfile.TemporaryDirectory() as d:
            f = fo.Fetcher(d, lambda: ["movie.mp4"], reserve=0)
            self.assertFalse(f.run("127.0.0.1", port, "x"))
            self.assertEqual(os.listdir(d), [])


if __name__ == "__main__":
    unittest.main()
