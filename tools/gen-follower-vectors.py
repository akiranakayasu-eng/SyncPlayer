#!/usr/bin/env python3
"""Writes docs/design/follower-vectors.json: shared test data of "which master to follow"
(docs/core/core-spec.md section 3.5). Expected values come from the model below, which is written from
the rules in the spec, not from any implementation. Run: python3 -I tools/gen-follower-vectors.py"""
import json, os

SWITCH_SILENCE = 5.0

class Model:
    def __init__(self):
        self.samples = []            # (rtt, offset, arrival)
        self.arrivals = 0
        self.master = None; self.master_since = 0.0; self.last_beacon = float("-inf")
        self.adopted = False; self.schedule = None; self.pending = None
        self.ping_id = 0; self.gen_start = 0; self.provisional = None; self.tick = 0

    def clock_offset(self):
        best = sorted(self.samples, key=lambda s: (s[0], s[2]))[:5]
        return sum(s[1] for s in best) / len(best)
    def ready(self): return len(self.samples) >= 8
    def offset(self):
        if not self.adopted: return self.provisional
        return self.clock_offset() if self.ready() else None

    def beacon(self, m, frm, now):
        s = m.get("s")
        if s is None or m.get("k") != "b": return
        mid = m.get("mid", frm); since = m.get("since", 0.0)
        if self.master != mid:
            newer = since > self.master_since
            silent = now - self.last_beacon > SWITCH_SILENCE
            if not (self.master is None or newer or silent): return
            self.provisional = self.offset() if self.schedule is not None else None
            self.adopted = False; self.master = mid; self.master_since = since
            self.samples = []; self.arrivals = 0; self.gen_start = self.ping_id
        self.last_beacon = now
        if not self.adopted and self.ready():
            self.adopted = True; self.provisional = None
        if self.adopted: self.schedule = s
        else: self.pending = s

    def pong(self, m, t4):
        if m.get("k") != "q": return
        pid, t1, t2, t3 = m.get("id"), m.get("t1"), m.get("t2"), m.get("t3")
        if None in (pid, t1, t2, t3) or pid <= self.gen_start: return
        rtt = (t4 - t1) - (t3 - t2); off = ((t2 - t1) + (t3 - t4)) / 2
        if not (0 <= rtt < 0.5): return
        self.samples.append((rtt, off, self.arrivals)); self.arrivals += 1
        self.samples = self.samples[-120:]
        if not self.adopted and self.ready():
            self.adopted = True; self.provisional = None
            if self.pending is not None: self.schedule = self.pending; self.pending = None

    def ping(self, now):
        if self.master is None: return None
        self.tick += 1
        if len(self.samples) >= 40 and self.tick % 5 != 0: return None
        self.ping_id += 1
        return self.ping_id

    def timeline(self, local):
        off = self.offset()
        if off is None or self.schedule is None: return None
        s = self.schedule
        if not s["playing"]: return s["anchorMedia"]
        return s["anchorMedia"] + max(0.0, local + off - s["anchorHost"])

def sched(epoch, host=100.0, media=0.0, playing=True):
    return {"epoch": epoch, "playing": playing, "anchorHost": host, "anchorMedia": media}
def bmsg(mid, since, s): 
    m = {"k": "b", "since": since}
    if mid is not None: m["mid"] = mid
    if s is not None: m["s"] = s
    return m

class Case:
    def __init__(self, name, note=""):
        self.name, self.note, self.ev, self.m = name, note, [], Model()
    def beacon(self, now, msg, frm="10.0.0.1"):
        self.ev.append({"ev": "beacon", "now": now, "from": frm, "msg": msg}); self.m.beacon(msg, frm, now)
    def ping(self):
        pass
    def exchange(self, now, offset, delay=0.001):
        """One ping answered at once by a master whose clock is `offset` ahead."""
        pid = self.m.ping(now)
        self.ev.append({"ev": "ping", "now": now, "expect": {"id": pid}})
        if pid is None: return
        t2 = now + offset + delay
        msg = {"k": "q", "id": pid, "t1": now, "t2": t2, "t3": t2}
        t4 = now + 2 * delay
        self.ev.append({"ev": "pong", "t4": t4, "msg": msg}); self.m.pong(msg, t4)
    def late_pong(self, pid, now, offset):
        t2 = now + offset + 0.001
        msg = {"k": "q", "id": pid, "t1": now, "t2": t2, "t3": t2}; t4 = now + 0.002
        self.ev.append({"ev": "pong", "t4": t4, "msg": msg}); self.m.pong(msg, t4)
    def check(self, local=None):
        m = self.m; e = {"master": m.master, "adopted": m.adopted,
                         "epoch": m.schedule["epoch"] if m.schedule else None, "offset": m.offset()}
        if local is not None: e["timeline"] = {"local": local, "value": m.timeline(local)}
        self.ev.append({"ev": "check", "expect": e})
    def out(self):
        return {"name": self.name, "op": "follower", "note": self.note, "input": {"events": self.ev}}

cases = []

c = Case("adopts the schedule only after eight clock samples")
c.beacon(1.0, bmsg("m1", 10.0, sched(1)))
c.check()
for i in range(7): c.exchange(1.1 + i * 0.1, 5.0)
c.check()
c.exchange(1.8, 5.0); c.check(local=96.0)
cases.append(c.out())

def adopted(name, note=""):
    c = Case(name, note)
    c.beacon(1.0, bmsg("m1", 10.0, sched(1)))
    for i in range(8): c.exchange(1.1 + i * 0.1, 5.0)
    return c

c = adopted("an older master is ignored while the current one is alive")
c.beacon(2.0, bmsg("m2", 5.0, sched(9)), frm="10.0.0.2"); c.check()
cases.append(c.out())

c = adopted("a master with the same since is not followed (the follower never breaks ties by mid)")
c.beacon(2.0, bmsg("m2", 10.0, sched(9)), frm="10.0.0.2"); c.check()
cases.append(c.out())

c = adopted("a newer master is taken; the old schedule plays on with the old offset while the new clock is learned")
c.beacon(2.0, bmsg("m2", 20.0, sched(7, host=300.0)), frm="10.0.0.2"); c.check(local=99.0)
for i in range(7): c.exchange(2.1 + i * 0.1, 9.0)
c.check(local=99.0)
c.exchange(2.9, 9.0); c.check(local=299.0)
cases.append(c.out())

c = adopted("a pong that answers a ping of the previous master is dropped")
c.beacon(2.0, bmsg("m2", 20.0, sched(7, host=300.0)), frm="10.0.0.2")
c.late_pong(8, 2.05, 50.0); c.check()
for i in range(8): c.exchange(2.1 + i * 0.1, 9.0)
c.check()
cases.append(c.out())

c = adopted("an older master is taken after the followed one was silent for more than 5 s")
c.beacon(6.5, bmsg("m2", 5.0, sched(9)), frm="10.0.0.2"); c.check()
cases.append(c.out())

c = adopted("an older master is not taken after exactly 5 s of silence")
c.beacon(6.0, bmsg("m2", 5.0, sched(9)), frm="10.0.0.2"); c.check()
cases.append(c.out())

c = Case("a beacon without a schedule is ignored")
c.beacon(1.0, bmsg("m1", 10.0, None)); c.check()
cases.append(c.out())

c = Case("a beacon without mid uses the sender address")
c.beacon(1.0, bmsg(None, 10.0, sched(1)), frm="10.0.0.9"); c.check()
cases.append(c.out())

c = Case("no ping before a master is known")
c.exchange(0.5, 5.0); c.check()
cases.append(c.out())

c = Case("pings slow down to every fifth call after 40 samples")
c.beacon(1.0, bmsg("m1", 10.0, sched(1)))
for i in range(40): c.exchange(1.1 + i * 0.1, 5.0)
for i in range(10): c.exchange(6.0 + i * 0.1, 5.0)
c.check()
cases.append(c.out())

doc = {"_doc": "Shared test data of which master a follower follows (docs/core/core-spec.md 3.5). Generated by tools/gen-follower-vectors.py. A follower case feeds `events` in order to a fresh follower: `beacon` (now, from, msg), `pong` (t4, msg), `ping` (now; the follower's next ping id or null in expect.id), `check` (compare master, adopted, epoch of the adopted schedule, offset and, if given, timeline at a local time). Numbers: absolute tolerance. 追従するマスターの選び方の共通の試験データ。",
       "version": 1, "tolerance": 1e-9, "cases": cases}
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "design", "follower-vectors.json")
with open(out, "w") as f:
    json.dump(doc, f, indent=1, ensure_ascii=False); f.write("\n")
print(len(cases), "cases ->", os.path.normpath(out))
