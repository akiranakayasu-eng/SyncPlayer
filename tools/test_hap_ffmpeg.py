"""HAP movies through the exact ffmpeg command the Windows player uses (cross/win-player/src/decoder.rs `spawn`).
Skips without ffmpeg. Windows play itself (window, dropped frames) is a real-PC check (P list)."""
import os
import shutil
import subprocess
import tempfile
import unittest

HAVE = shutil.which("ffmpeg") and shutil.which("ffprobe")


@unittest.skipUnless(HAVE, "ffmpeg not installed")
class HapDecode(unittest.TestCase):
    def test_three_kinds(self):
        w, h, fps = 256, 144, 30
        with tempfile.TemporaryDirectory() as d:
            for kind in ("hap", "hap_alpha", "hap_q"):
                path = os.path.join(d, kind + ".mov")
                subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i",
                                f"testsrc2=size={w}x{h}:rate={fps}", "-t", "2", "-c:v", "hap", "-format", kind, path], check=True)
                probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                                        "stream=codec_name,width,height,avg_frame_rate", "-of", "csv=p=0", path],
                                       capture_output=True, text=True, check=True).stdout.strip()
                self.assertEqual(probe, f"hap,{w},{h},{fps}/1", kind)
                for first in (0, 30, 59):  # start, middle, last frame (the player seeks half a frame before)
                    cmd = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin"]
                    if first > 0:
                        cmd += ["-ss", f"{(first - 0.5) / fps:.6f}"]
                    cmd += ["-i", path, "-an", "-sn", "-vf", f"scale={w}:{h}:flags=bilinear:in_color_matrix=bt709,format=rgba",
                            "-fps_mode", "passthrough", "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"]
                    raw = subprocess.run(cmd, capture_output=True, check=True).stdout
                    self.assertEqual(len(raw), w * h * 4, f"{kind} frame {first}")
                    self.assertGreater(max(raw), 50, f"{kind} frame {first} is black")


if __name__ == "__main__":
    unittest.main()
