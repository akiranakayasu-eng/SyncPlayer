#!/usr/bin/env python3
"""Writes docs/design/slice-vectors.json: shared test data of what a Slice shows (the mask),
docs/core/core-spec.md section 2.1. The expected values are computed here from the written rules,
not by any implementation under test (Swift, Rust must each reproduce them):
  - only a closed path cuts (3+ points, not "open"); shape is paths[0], the rest are paths[1...];
  - the visible area is the UNION of the closed paths, each filled separately with nonzero winding;
  - invert is the complement inside the Slice picture (the unit square); with no closed path the
    whole picture shows and invert has no effect; a point outside the unit square is never shown;
  - a point with a Bezier handle on either end of a side makes that side a cubic curve.
Agreement is checked on test points kept away from every outline (margin below), never on pixels.
Run: python3 -I tools/gen-slice-vectors.py"""
import json, math, os

MARGIN = 0.012     # test points are at least this far from every outline
SEGS = 256         # the reference flattening; also run at 4x to prove the choice does not matter

def pt(x, y, o=None, i=None):
    d = {"x": x, "y": y}
    if o: d["ox"], d["oy"] = o
    if i: d["ix"], d["iy"] = i
    return d

def flatten(points, segs):
    out = []
    n = len(points)
    for k in range(n):
        a, b = points[k], points[(k + 1) % n]
        c1 = (a["ox"], a["oy"]) if "ox" in a else (a["x"], a["y"])
        c2 = (b["ix"], b["iy"]) if "ix" in b else (b["x"], b["y"])
        straight = "ox" not in a and "ix" not in b
        steps = 1 if straight else segs
        for s in range(steps):
            t = s / steps
            u = 1 - t
            out.append((u**3 * a["x"] + 3*u*u*t * c1[0] + 3*u*t*t * c2[0] + t**3 * b["x"],
                        u**3 * a["y"] + 3*u*u*t * c1[1] + 3*u*t*t * c2[1] + t**3 * b["y"]))
    return out

def winding(poly, p):
    w = 0
    n = len(poly)
    for k in range(n):
        (x1, y1), (x2, y2) = poly[k], poly[(k + 1) % n]
        if y1 <= p[1]:
            if y2 > p[1] and (x2 - x1) * (p[1] - y1) - (p[0] - x1) * (y2 - y1) > 0:
                w += 1
        elif y2 <= p[1] and (x2 - x1) * (p[1] - y1) - (p[0] - x1) * (y2 - y1) < 0:
            w -= 1
    return w

def dist_to_outline(poly, p):
    best = 9.0
    n = len(poly)
    for k in range(n):
        (x1, y1), (x2, y2) = poly[k], poly[(k + 1) % n]
        dx, dy = x2 - x1, y2 - y1
        L = dx*dx + dy*dy
        t = 0 if L == 0 else max(0, min(1, ((p[0]-x1)*dx + (p[1]-y1)*dy) / L))
        best = min(best, math.hypot(p[0] - (x1 + t*dx), p[1] - (y1 + t*dy)))
    return best

def closed(path):
    return len(path["points"]) >= 3 and not path.get("open", False)

def shown(paths, invert, p, segs):
    if not (0 <= p[0] <= 1 and 0 <= p[1] <= 1):
        return False
    polys = [flatten(q["points"], segs) for q in paths if closed(q)]
    if not polys:
        return True
    inside = any(winding(poly, p) != 0 for poly in polys)
    return inside != invert

def near_boundary(paths, p):
    for q in paths:
        if len(q["points"]) >= 2:                      # even an ignored path: keep clear, to be safe
            pts = q["points"] if closed(q) else q["points"]
            if dist_to_outline(flatten(pts, SEGS), p) < MARGIN:
                return True
    return abs(p[0]) < MARGIN or abs(p[0] - 1) < MARGIN or abs(p[1]) < MARGIN or abs(p[1] - 1) < MARGIN

def make(name, paths, invert=False, note=None, extra_points=()):
    pts = []
    for gx in range(13):
        for gy in range(13):
            p = (round(0.037 + gx * 0.0765, 6), round(0.041 + gy * 0.0763, 6))   # an off-grid lattice
            pts.append(p)
    pts += list(extra_points)
    pts = [p for p in pts if p[0] < -MARGIN or p[0] > 1 + MARGIN or p[1] < -MARGIN or p[1] > 1 + MARGIN
           or not near_boundary(paths, p)]
    exp = [shown(paths, invert, p, SEGS) for p in pts]
    assert exp == [shown(paths, invert, p, SEGS * 4) for p in pts], name   # flattening choice is irrelevant
    c = {"name": name, "shape": paths[0] if paths else {"points": [], "open": False},
         "paths": paths[1:], "invert": invert,
         "points": [list(p) for p in pts], "expect": exp}
    if note:
        c["note"] = note
    return c

sq = lambda a, b, c, d: {"points": [pt(a, b), pt(c, b), pt(c, d), pt(a, d)], "open": False}       # clockwise on screen
sq_rev = lambda a, b, c, d: {"points": [pt(a, b), pt(a, d), pt(c, d), pt(c, b)], "open": False}   # the other way round
tri = {"points": [pt(0.5, 0.1), pt(0.9, 0.85), pt(0.1, 0.85)], "open": False}
L = {"points": [pt(.1, .1), pt(.5, .1), pt(.5, .5), pt(.9, .5), pt(.9, .9), pt(.1, .9)], "open": False}
star = {"points": [pt(.5 + .42*math.cos(math.radians(-90 + k*72)), .5 + .42*math.sin(math.radians(-90 + k*72)))
                   for k in (0, 2, 4, 1, 3)], "open": False}   # a pentagram: the middle has winding 2 (nonzero shows it)
k = 0.5523
circle = {"points": [pt(.5, .1, o=(.5 + .4*k, .1), i=(.5 - .4*k, .1)),
                     pt(.9, .5, o=(.9, .5 + .4*k), i=(.9, .5 - .4*k)),
                     pt(.5, .9, o=(.5 - .4*k, .9), i=(.5 + .4*k, .9)),
                     pt(.1, .5, o=(.1, .5 - .4*k), i=(.1, .5 + .4*k))], "open": False}
half_curved = {"points": [pt(.1, .1), pt(.9, .1, o=(.9, .3)), pt(.9, .9, i=(.7, .9)), pt(.1, .9)], "open": False}

cases = [
    make("a square", [sq(.2, .2, .8, .7)]),
    make("a triangle", [tri]),
    make("a concave L", [L]),
    make("a pentagram: the middle (winding 2) is shown", [star]),
    make("a circle made of four Bezier curves", [circle]),
    make("curved on one end of a side only", [half_curved], note="a handle on either end makes the side a curve"),
    make("invert a square", [sq(.2, .2, .8, .7)], True),
    make("invert a circle", [circle], True),
    make("two separate closed paths (shape and paths[0])", [sq(.1, .1, .4, .4), sq(.6, .6, .9, .9)]),
    make("overlapping paths of the same direction are a union", [sq(.1, .1, .6, .6), sq(.4, .4, .9, .9)]),
    make("overlapping paths of opposite direction are still a union (no hole)", [sq(.1, .1, .6, .6), sq_rev(.4, .4, .9, .9)],
         note="merging the two into one path would cut a hole in the overlap"),
    make("a path inside a path (opposite direction) is not a hole", [sq(.1, .1, .9, .9), sq_rev(.3, .3, .7, .7)]),
    make("invert two overlapping paths", [sq(.1, .1, .6, .6), sq(.4, .4, .9, .9)], True),
    make("an open path does not cut: the whole picture shows",
         [{"points": [pt(.2, .2), pt(.8, .2), pt(.8, .8), pt(.2, .8)], "open": True}]),
    make("an open path with invert still shows everything (invert needs a closed path)",
         [{"points": [pt(.2, .2), pt(.8, .2), pt(.8, .8), pt(.2, .8)], "open": True}], True),
    make("two points are not a closed path", [{"points": [pt(.2, .2), pt(.8, .8)], "open": False}]),
    make("an empty Slice shows everything", [], False),
    make("an empty Slice with invert shows everything", [], True),
    make("an open path next to a closed one: only the closed one cuts",
         [{"points": [pt(.0, .0), pt(1, 0), pt(1, 1)], "open": True}, sq(.3, .3, .7, .7)]),
    make("a closed path from paths[0] when shape is open", [{"points": [pt(.1, .1), pt(.2, .2), pt(.3, .1)], "open": True}, tri]),
    make("a path reaching to the edges of the picture", [sq(0, 0, 1, 1)], note="points outside the picture are never shown"),
    make("points outside the picture are never shown (inverted)", [sq(.3, .3, .7, .7)], True,
         extra_points=[(-0.2, .5), (1.2, .5), (.5, -0.2), (.5, 1.3), (-0.5, -0.5)]),
]
for c in cases:
    assert len(c["points"]) >= 40, c["name"]
    assert True in c["expect"] and (False in c["expect"] or "everything" in c["name"] or "open" in c["name"]
                                     or "two points" in c["name"] or c["name"].startswith("an empty")
                                     or "reaching" in c["name"]), c["name"]

doc = {"_doc": "Shared test data of what a Slice shows (docs/core/core-spec.md 2.1). Generated by tools/gen-slice-vectors.py. "
               "A case gives a Slice mask (`shape` = paths[0], `paths` = the rest, `invert`; points are fractions of the "
               "Slice picture, (0,0) top left, handles ox/oy/ix/iy absolute) and `points` to test; `expect[i]` is true when "
               "points[i] is shown. Test points keep 0.012 away from every outline, so only inside/outside is compared, never pixels. "
               "Slice の見える範囲の共通の試験データ。",
       "version": 1, "margin": MARGIN, "cases": cases}
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "design", "slice-vectors.json")
with open(out, "w") as f:
    json.dump(doc, f, ensure_ascii=False, indent=1)
    f.write("\n")
print(f"{len(cases)} cases, {sum(len(c['points']) for c in cases)} points -> {os.path.normpath(out)}")
