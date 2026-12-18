#!/usr/bin/env python3
"""Writes docs/design/cue-vectors.json: shared test data of the timed cue commands (`k:"cq"`,
docs/protocol.md "Cue commands"). The expectations are worked out here from the written rules
(lead and lateness limits, duplicates, targets, order), never from an implementation.
Run: python3 -I tools/gen-cue-vectors.py"""
import json, os

MAX_LEAD, MAX_LATE, MAX_PENDING, SEEN_KEEP = 30.0, 2.0, 256, 128

class Q:
    def __init__(self): self.seen, self.pending = [], []
    def offer(self, seq, cmd, now, offset, seat):
        if seq in self.seen: return "duplicate"
        tg = cmd.get("tg")
        if tg is not None and seat not in tg: return "not_for_me"
        due = now if "at" not in cmd else cmd["at"] - offset
        lead = due - now
        if lead > MAX_LEAD: return "too_far"
        if lead < -MAX_LATE: return "too_late"
        if len(self.pending) >= MAX_PENDING: return "full"
        self.seen.append(seq); self.seen = self.seen[-SEEN_KEEP:]
        self.pending.append((due, seq, cmd)); return "ok"
    def take(self, now):
        due = sorted([p for p in self.pending if p[0] <= now], key=lambda p: (p[0], p[1]))
        self.pending = [p for p in self.pending if p[0] > now]
        return [{"seq": s, "late_s": max(0.0, now - d)} for d, s, _ in due]

def run(seat, offset, steps):
    q, out = Q(), []
    for st in steps:
        if st["op"] == "offer":
            out.append({**st, "expect": q.offer(st["seq"], st["cmd"], st["now"], offset, seat)})
        elif st["op"] == "take":
            out.append({**st, "expect": q.take(st["now"])})
        else:
            q = Q(); out.append(st)
    return out

def offer(now, seq, cmd): return {"op": "offer", "now": now, "seq": seq, "cmd": cmd}
def take(now): return {"op": "take", "now": now}
start = lambda **k: {"c": "start", "cue": "c1", "clip": "a.mov", **k}

sched = []
def add(name, seat, offset, steps): sched.append({"name": name, "seat": seat, "offset": offset, "steps": run(seat, offset, steps)})

add("a start with a future time runs when its time comes, not before", "A", 100.0,
    [offer(10.0, 1, start(at=111.0)), take(10.5), take(10.999), take(11.0), take(11.5)])
add("the master's time is turned into local time by the offset", "A", -5.0,
    [offer(50.0, 1, start(at=46.0)), take(50.9), take(51.0)])
add("a command without at runs at once", "A", 0.0, [offer(5.0, 1, {"c": "pause"}), take(5.0)])
add("repeats of one seq are dropped", "A", 0.0,
    [offer(1.0, 7, start(at=2.0)), offer(1.1, 7, start(at=2.0)), offer(1.2, 7, start(at=2.0)), take(2.0), offer(2.1, 7, start(at=2.0))])
add("late within the limit runs and says how late", "A", 0.0, [offer(10.0, 1, start(at=9.0)), take(10.0)])
add("exactly at the late limit is still run", "A", 0.0, [offer(10.0, 1, start(at=8.0)), take(10.0)])
add("later than the limit is refused", "A", 0.0, [offer(10.0, 1, start(at=7.5)), take(10.0)])
add("exactly at the lead limit is accepted, past it is refused", "A", 0.0,
    [offer(0.0, 1, start(at=30.0)), offer(0.0, 2, start(at=30.5)), take(30.0)])
add("a command for other seats is not run here", "B", 0.0,
    [offer(0.0, 1, start(at=1.0, tg=["A", "C"])), offer(0.0, 2, start(at=1.0, tg=["B"])), offer(0.0, 3, start(at=1.0)), take(1.0)])
add("a node without a seat takes only commands for everyone", None, 0.0,
    [offer(0.0, 1, start(at=1.0, tg=["A"])), offer(0.0, 2, start(at=1.0)), take(1.0)])
add("due commands come out in order of time, then seq", "A", 0.0,
    [offer(0.0, 5, start(at=3.0)), offer(0.0, 4, {"c": "stop", "cue": "c0", "at": 3.0}), offer(0.0, 6, start(at=2.0)), take(3.0)])
add("a command that came before it was due stays until its time", "A", 0.0,
    [offer(0.0, 1, start(at=5.0)), offer(0.0, 2, {"c": "panic", "pa": "stop", "at": 2.0}), take(2.0), take(4.0), take(5.0)])
add("a command with a c this node does not know is queued like any other", "A", 0.0,
    [offer(0.0, 1, {"c": "zoom", "at": 1.0}), take(1.0)])
add("clear drops what waits and forgets the seqs", "A", 0.0,
    [offer(0.0, 1, start(at=5.0)), {"op": "clear"}, take(5.0), offer(5.0, 1, start(at=6.0)), take(6.0)])
steps = [offer(0.0, i, start(at=10.0)) for i in range(1, 258)] + [take(10.0)]
add("the queue holds 256 commands; the 257th is refused", "A", 0.0, steps)
steps = [offer(0.0, i, start(at=1.0)) for i in range(1, 131)] + [take(1.0), offer(1.0, 1, start(at=2.0)), offer(1.0, 3, start(at=2.0)), offer(1.0, 130, start(at=2.0))]
add("only the last 128 seqs are remembered", "A", 0.0, steps)

codec = [
    {"name": "start with every field", "text": json.dumps({"k": "cq", "mid": "m1", "seq": 3, "cmd": {"c": "start", "at": 120.5, "cue": "c1", "clip": "a.mov", "in": 1.5, "out": 9.0, "sp": 1.0, "tg": ["A", "B"]}})},
    {"name": "start with sound", "text": json.dumps({"k": "cq", "mid": "m1", "seq": 7, "cmd": {"c": "start", "cue": "c1", "clip": "a.mov", "au": True}})},
    {"name": "fade", "text": json.dumps({"k": "cq", "mid": "m1", "seq": 4, "cmd": {"c": "fade", "at": 130.0, "cue": "c1", "to": "c2", "dur": 2.5}})},
    {"name": "opacity", "text": json.dumps({"k": "cq", "mid": "m1", "seq": 5, "cmd": {"c": "opacity", "cue": "c1", "v": 0.5}})},
    {"name": "panic", "text": json.dumps({"k": "cq", "mid": "m1", "seq": 6, "cmd": {"c": "panic", "pa": "black"}})},
    {"name": "beacon with cs", "text": json.dumps({"k": "b", "mid": "m1", "cs": 6})},
    {"name": "a field this version does not know is dropped on write", "text": json.dumps({"k": "cq", "seq": 1, "cmd": {"c": "stop", "cue": "c1", "future": 1}, "x": 2})},
    {"name": "a null field reads as absent", "text": '{"k":"cq","seq":2,"cmd":{"c":"pause","at":null}}'},
    {"name": "integer where a number is expected", "text": '{"k":"cq","seq":2,"cmd":{"c":"start","cue":"c1","at":120,"in":0}}'},
    {"name": "seq of the wrong type makes the message unreadable", "text": '{"k":"cq","seq":"one","cmd":{"c":"pause"}}', "unreadable": True},
    {"name": "cmd without c makes the message unreadable", "text": '{"k":"cq","seq":1,"cmd":{"cue":"c1"}}', "unreadable": True},
]
def norm(v):
    if isinstance(v, dict): return {k: norm(x) for k, x in v.items() if x is not None and k != "future" and k != "x"}
    return v
for c in codec:
    if c.get("unreadable"): c["expect"] = {"ok": False}
    else: c["expect"] = {"ok": True, "json": norm(json.loads(c["text"]))}

doc = {"_doc": "Shared test data of timed cue commands (docs/protocol.md 'Cue commands'). Generated by tools/gen-cue-vectors.py from the written rules. `codec`: decode `text`; expect.ok says whether it is read, expect.json is what writing it back gives (JSON value equality, 1 and 1.0 alike). `sched`: a node with `seat` and clock `offset` (master clock minus local) gets the steps in order: `offer` (arrival at local `now`, expect = ok / duplicate / not_for_me / too_far / too_late / full), `take` (expect = the commands that run at `now`: seq and how late in seconds), `clear`. 時刻つきキュー命令の共通の試験データ。",
       "version": 1, "tolerance": 1e-9, "limits": {"max_lead_s": MAX_LEAD, "max_late_s": MAX_LATE, "max_pending": MAX_PENDING, "seen_keep": SEEN_KEEP},
       "codec": codec, "sched": sched}
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "design", "cue-vectors.json")
with open(out, "w") as f:
    json.dump(doc, f, indent=1, ensure_ascii=False); f.write("\n")
print(len(codec), "codec +", len(sched), "sched ->", os.path.normpath(out))
