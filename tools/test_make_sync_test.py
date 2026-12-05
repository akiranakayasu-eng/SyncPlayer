import importlib.util
import os
import shutil
import struct
import subprocess
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("mk", os.path.join(os.path.dirname(__file__), "make-sync-test.py"))
mk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mk)

HAVE = shutil.which("ffmpeg") and shutil.which("ffprobe")


def white_frames(path, w, h):
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", path, "-vf", f"scale={w}:{h},format=gray",
                          "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    n = w * h
    return [i for i in range(len(raw) // n) if sum(raw[i * n:(i + 1) * n]) / n > 200]


def beep_onsets(path, rate=48000):
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", path, "-vn", "-ac", "1", "-ar", str(rate),
                          "-f", "s16le", "-"], capture_output=True, check=True).stdout
    s = struct.unpack("<%dh" % (len(raw) // 2), raw)
    out, quiet_until = [], 0
    for i, v in enumerate(s):
        if i >= quiet_until and abs(v) > 3000:
            out.append(i / rate)
            quiet_until = i + rate // 4
    return out


class Command(unittest.TestCase):
    def test_whole_frames_only(self):
        with self.assertRaises(ValueError):
            mk.build_command(30, 0.05, 4, (320, 180), "x.mov", False)

    def test_mov_is_pcm_mp4_is_aac(self):
        self.assertIn("pcm_s16le", mk.build_command(30, 1, 4, (320, 180), "x.mov", False))
        self.assertIn("aac", mk.build_command(30, 1, 4, (320, 180), "x.mp4", False))


@unittest.skipUnless(HAVE, "ffmpeg not installed")
class Clip(unittest.TestCase):
    def check(self, fps, interval, seconds=4):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "t.mov")
            mk.main(["--fps", str(fps), "--interval", str(interval), "--seconds", str(seconds),
                     "--size", "320x180", "--out", out, "--no-text"])
            dur = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration",
                                        "-of", "csv=p=0", out], capture_output=True, text=True).stdout)
            self.assertAlmostEqual(dur, seconds, delta=1.5 / fps + 0.05)
            frames = white_frames(out, 32, 18)
            beeps = beep_onsets(out)
            n = int(round(seconds / interval))
            self.assertEqual(len(frames), n)
            self.assertEqual(len(beeps), n)
            for k, (f, b) in enumerate(zip(frames, beeps)):
                self.assertEqual(f, round(k * interval * fps))
                self.assertLessEqual(abs(f / fps - b), 1.0 / fps)

    def test_30(self):
        self.check(30, 1.0)

    def test_25_fast(self):
        self.check(25, 0.4, 4)

    def test_60(self):
        self.check(60, 1.0, 3)


if __name__ == "__main__":
    unittest.main()
