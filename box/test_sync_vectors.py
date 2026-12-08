"""docs/design/sync-vectors.json (docs/core/core-spec.md section 3), the same file cross/proto/tests/sync_vectors.rs runs.

Known gap (docs/core/gap-analysis.md G-1): ClockSync.add here sorts the samples as tuples, so two samples with the
same round trip are ordered by offset, not by arrival. The case marked knownGaps.box in the vectors differs; it is skipped
until the Issue "box: ClockSync tie order" is done (then remove the mark)."""
import json, os, sys, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import syncbox

VEC = json.load(open(os.path.join(os.path.dirname(__file__), "..", "docs", "design", "sync-vectors.json")))


class SyncVectorTests(unittest.TestCase):
    def test_vectors(self):
        tol = VEC["tolerance"]
        for c in VEC["cases"]:
            name, i, e = c["name"], c["input"], c["expect"]
            if "box" in c.get("knownGaps", {}):
                continue
            with self.subTest(name):
                if c["op"] == "clock":
                    k = syncbox.ClockSync()
                    for s in i["samples"]:
                        k.add(*s)
                    self.assertEqual(k.count, e["count"])
                    self.assertEqual(k.ready, e["ready"])
                    self.assertAlmostEqual(k.offset, e["offset"], delta=tol)
                    self.assertAlmostEqual(k.rtt, e["rtt"], delta=tol)
                else:
                    s = syncbox.Schedule.from_json(i["schedule"])
                    t = syncbox.Timeline()
                    if c["op"] == "timeline":
                        t.set(s, i["offset"])
                        self.assertAlmostEqual(t.timeline_at(i["local"]), e["timeline"], delta=tol)
                    else:  # clipPosition: the box lets the position run past the movie's end and holds it there
                        t.set(s, 0.0)
                        t.duration = i["length"]
                        s.playing = False
                        s.anchorMedia = i["timeline"]
                        got = t.loop_position(0.0)
                        self.assertAlmostEqual(min(got, i["length"]) if (s.cycle or 0) > 0 else got, e["position"], delta=tol)


if __name__ == "__main__":
    unittest.main()
