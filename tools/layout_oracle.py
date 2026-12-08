#!/usr/bin/env python3
"""Reference model of the UI layout tree (docs/design/layout-schema.md), independent of the Swift
(Sources/SyncPlayer/LayoutTree.swift) and Rust (cross/proto/src/layout.rs) versions.
  python3 tools/layout_oracle.py --write   regenerate docs/design/layout-vectors.json
  python3 tools/layout_oracle.py --check   the file is current, and the model keeps its rules over
                                           many random operation sequences (property + fuzz test)
Swift and Rust replay the same file, so all three must agree on every case."""
import copy, json, os, random, sys

KINDS = ["preview", "layers", "screens", "footage", "properties", "slice", "seatMap", "audio", "debug", "setup", "guide"]
MIN_R, MAX_R = 0.05, 0.95
VECTORS = os.path.join(os.path.dirname(__file__), "..", "docs", "design", "layout-vectors.json")

def area(kinds, active=0, collapsed=False): return {"type": "area", "tabs": list(kinds), "active": active, "collapsed": collapsed}
def split(axis, ratio, a, b): return {"type": "split", "axis": axis, "ratio": ratio, "a": a, "b": b}

def default_layout():
    mid = split("v", 0.7, area(["preview"]), area(["screens", "seatMap", "audio", "debug"]))
    rest = split("h", 0.75, mid, area(["properties", "setup", "guide"]))
    return {"version": 1, "root": split("h", 0.2, area(["layers", "footage"]), rest)}

def node_at(n, path):
    for i in path:
        if n["type"] != "split" or i not in (0, 1): return None
        n = n["a"] if i == 0 else n["b"]
    return n
def kinds_of(n): return n["tabs"] if n["type"] == "area" else kinds_of(n["a"]) + kinds_of(n["b"])
def paths(n, want, p=()):
    out = [list(p)] if n["type"] == want else []
    if n["type"] == "split": out += paths(n["a"], want, p + (0,)) + paths(n["b"], want, p + (1,))
    return out

def validate(l):
    e = []
    if l.get("version") != 1: e.append("version")
    def go(n):
        if n["type"] == "split":
            r = n["ratio"]
            if not (MIN_R <= r <= MAX_R): e.append("ratio")
            go(n["a"]); go(n["b"])
        else:
            if not n["tabs"]: e.append("empty")
            elif not (0 <= n["active"] < len(n["tabs"])): e.append("active")
    go(l["root"])
    k = kinds_of(l["root"])
    if len(set(k)) != len(k): e.append("dup")
    if k.count("preview") != 1: e.append("preview")
    return e

def load(text):
    """Broken input -> default layout; active out of range is clamped."""
    try:
        l = json.loads(text)
        def fix(n):
            if n["type"] == "split":
                if n["axis"] not in ("h", "v") or not isinstance(n["ratio"], (int, float)) or isinstance(n["ratio"], bool): raise ValueError
                fix(n["a"]); fix(n["b"])
            elif n["type"] == "area":
                if not all(t in KINDS for t in n["tabs"]) or not isinstance(n["active"], int) or isinstance(n["active"], bool) or not isinstance(n["collapsed"], bool): raise ValueError
                if n["tabs"] and n["active"] >= len(n["tabs"]): n["active"] = len(n["tabs"]) - 1
                if n["active"] < 0: raise ValueError
            else: raise ValueError
        fix(l["root"])
        return l if not validate(l) else default_layout()
    except Exception:
        return default_layout()

def _remove(root, path):
    if not path: return False
    parent = node_at(root, path[:-1])
    if parent is None or parent["type"] != "split": return False
    sib = copy.deepcopy(parent["b"] if path[-1] == 0 else parent["a"])
    parent.clear(); parent.update(sib); return True

def _clamp(r): return min(MAX_R, max(MIN_R, r))

def apply(l, op):
    """tree + operation -> new tree, or None when the operation is refused."""
    t = copy.deepcopy(l); root = t["root"]; k = op["op"]
    def A(p):
        n = node_at(root, p); return n if n is not None and n["type"] == "area" else None
    if k == "split":
        n = A(op["path"])
        if n is None or op["kind"] in kinds_of(root) or op["axis"] not in ("h", "v"): return None
        old = copy.deepcopy(n); n.clear(); n.update(split(op["axis"], _clamp(op["ratio"]), old, area([op["kind"]])))
    elif k == "join":
        kp, rp = op["keep"], op["remove"]
        if not kp or len(kp) != len(rp) or kp[:-1] != rp[:-1] or kp == rp: return None
        a, b = A(kp), A(rp)
        if a is None or b is None: return None
        merged = area(a["tabs"] + b["tabs"], a["active"], a["collapsed"])
        parent = node_at(root, kp[:-1]); parent.clear(); parent.update(merged)
    elif k == "swap":
        if op["a"] == op["b"]: return None
        a, b = A(op["a"]), A(op["b"])
        if a is None or b is None: return None
        ca, cb = copy.deepcopy(a), copy.deepcopy(b); a.clear(); a.update(cb); b.clear(); b.update(ca)
    elif k == "moveTab":
        src, dst = A(op["from"]), A(op["to"])
        if src is None or dst is None or not (0 <= op["tab"] < len(src["tabs"])): return None
        kind = src["tabs"][op["tab"]]
        if src is dst:
            src["tabs"].pop(op["tab"]); i = min(op["index"], len(src["tabs"])); src["tabs"].insert(i, kind); src["active"] = i
        else:
            i = min(op["index"], len(dst["tabs"])); dst["tabs"].insert(i, kind); dst["active"] = i
            src["tabs"].pop(op["tab"])
            if not src["tabs"]:
                if not _remove(root, op["from"]): return None
            elif src["active"] >= len(src["tabs"]): src["active"] = len(src["tabs"]) - 1
    elif k == "resize":
        n = node_at(root, op["path"])
        if n is None or n["type"] != "split": return None
        n["ratio"] = _clamp(op["ratio"])
    elif k == "setCollapsed":
        n = A(op["path"])
        if n is None: return None
        n["collapsed"] = op["collapsed"]
    elif k == "close":
        n = A(op["path"])
        if n is None or "preview" in n["tabs"] or not op["path"]: return None
        _remove(root, op["path"])
    else: return None
    return t

def rects(l, w, h):
    out = []
    def go(n, x, y, w, h, p):
        if n["type"] == "area": out.append((p, (x, y, w, h))); return
        r = n["ratio"]
        if n["axis"] == "h": go(n["a"], x, y, w * r, h, p + [0]); go(n["b"], x + w * r, y, w * (1 - r), h, p + [1])
        else: go(n["a"], x, y, w, h * r, p + [0]); go(n["b"], x, y + h * r, w, h * (1 - r), p + [1])
    go(l["root"], 0.0, 0.0, w, h, []); return out

def random_op(rng, l):
    ap, sp = paths(l["root"], "area"), paths(l["root"], "split")
    junk = lambda: rng.choice([[], [0], [1], [0, 1, 1], [2], [0, 0, 0, 0, 0]])   # also bad paths
    pick = lambda xs: rng.choice(xs) if xs and rng.random() < 0.93 else junk()
    kind = rng.choice(["split", "join", "swap", "moveTab", "resize", "setCollapsed", "close"])
    ratio = rng.choice([0.5, 0.25, 0.75, 0.01, 0.99, 0.3333333333333333, rng.random()])
    if kind == "split": return {"op": "split", "path": pick(ap), "axis": rng.choice("hv"), "ratio": ratio, "kind": rng.choice(KINDS)}
    if kind == "join":
        a = pick(ap)
        sib = a[:-1] + [1 - a[-1]] if a and rng.random() < 0.8 else pick(ap)
        return {"op": "join", "keep": a, "remove": sib}
    if kind == "swap": return {"op": "swap", "a": pick(ap), "b": pick(ap)}
    if kind == "moveTab":
        f = pick(ap); n = node_at(l["root"], f); nt = len(n["tabs"]) if n and n["type"] == "area" else 0
        return {"op": "moveTab", "from": f, "tab": rng.randrange(nt + 1), "to": pick(ap), "index": rng.randrange(6)}
    if kind == "resize": return {"op": "resize", "path": pick(sp), "ratio": ratio}
    if kind == "setCollapsed": return {"op": "setCollapsed", "path": pick(ap), "collapsed": rng.random() < 0.5}
    return {"op": "close", "path": pick(ap)}

def sequences(seed, n_seq, n_ops):
    """Random operation sequences. Yields (tree before, op, tree after or None) for every step."""
    rng = random.Random(seed)
    for _ in range(n_seq):
        l = default_layout()
        for _ in range(n_ops):
            op = random_op(rng, l); r = apply(l, op)
            yield l, op, r
            if r is not None: l = r

def build_vectors():
    cases = []
    def op_case(name, l, op): cases.append({"name": name, "input": l, "op": op, "expected": apply(l, op)})
    d = default_layout(); root = d["root"]
    op_case("split Preview area, new kind slice", d, {"op": "split", "path": [1, 0, 0], "axis": "h", "ratio": 0.5, "kind": "slice"})
    op_case("split refuses a second preview", d, {"op": "split", "path": [0], "axis": "v", "ratio": 0.5, "kind": "preview"})
    op_case("split refuses a kind already in the tree", d, {"op": "split", "path": [0], "axis": "v", "ratio": 0.5, "kind": "layers"})
    op_case("split ratio is clamped", d, {"op": "split", "path": [0], "axis": "v", "ratio": 2.0, "kind": "slice"})
    op_case("split refuses a split node path", d, {"op": "split", "path": [], "axis": "v", "ratio": 0.5, "kind": "slice"})
    op_case("join siblings", d, {"op": "join", "keep": [1, 0, 0], "remove": [1, 0, 1]})
    op_case("join refuses non-siblings", d, {"op": "join", "keep": [0], "remove": [1, 0, 1]})
    op_case("join refuses the same area", d, {"op": "join", "keep": [0], "remove": [0]})
    op_case("swap two areas", d, {"op": "swap", "a": [0], "b": [1, 1]})
    op_case("swap refuses the same area", d, {"op": "swap", "a": [0], "b": [0]})
    op_case("moveTab to another area", d, {"op": "moveTab", "from": [0], "tab": 1, "to": [1, 1], "index": 0})
    op_case("moveTab reorders inside one area", d, {"op": "moveTab", "from": [1, 0, 1], "tab": 0, "to": [1, 0, 1], "index": 3})
    op_case("moveTab empties an area and the tree collapses", d, {"op": "moveTab", "from": [1, 0, 0], "tab": 0, "to": [0], "index": 0})
    op_case("moveTab refuses a bad tab index", d, {"op": "moveTab", "from": [0], "tab": 9, "to": [1, 1], "index": 0})
    op_case("resize a split", d, {"op": "resize", "path": [], "ratio": 0.3})
    op_case("resize clamps low", d, {"op": "resize", "path": [], "ratio": 0.0})
    op_case("resize refuses an area path", d, {"op": "resize", "path": [0], "ratio": 0.3})
    op_case("setCollapsed", d, {"op": "setCollapsed", "path": [1, 1], "collapsed": True})
    op_case("close an area", d, {"op": "close", "path": [1, 1]})
    op_case("close refuses the area with preview", d, {"op": "close", "path": [1, 0, 0]})
    op_case("close refuses the root", {"version": 1, "root": area(["preview", "layers"])}, {"op": "close", "path": []})
    op_case("bad path is refused", d, {"op": "setCollapsed", "path": [0, 1], "collapsed": True})
    for i, (l, op, r) in enumerate(sequences(20261208, 12, 40)):         # a replay of random steps, refusals included
        if i % 8 == 0: cases.append({"name": f"random step {i}", "input": l, "op": op, "expected": r})
    loads = [("not json", "{{{"), ("wrong version", json.dumps({**d, "version": 2})),
             ("unknown kind", json.dumps({"version": 1, "root": area(["preview", "nope"])})),
             ("ratio out of range", json.dumps({"version": 1, "root": split("h", 1.5, area(["preview"]), area(["layers"]))})),
             ("empty area", json.dumps({"version": 1, "root": split("h", 0.5, area(["preview"]), area([]))})),
             ("kind twice", json.dumps({"version": 1, "root": split("h", 0.5, area(["preview", "layers"]), area(["layers"]))})),
             ("no preview", json.dumps({"version": 1, "root": area(["layers"])})),
             ("two previews", json.dumps({"version": 1, "root": split("h", 0.5, area(["preview"]), area(["preview"]))})),
             ("active clamped", json.dumps({"version": 1, "root": area(["preview", "layers"], 7)})),
             ("active negative", json.dumps({"version": 1, "root": area(["preview", "layers"], -1)})),
             ("valid custom", json.dumps({"version": 1, "root": split("v", 0.4, area(["preview"]), area(["audio", "debug"], 1, True))})),
             ("missing root", json.dumps({"version": 1}))]
    for name, text in loads: cases.append({"name": "load: " + name, "load": text, "expected": load(text)})
    return {"note": "Generated by tools/layout_oracle.py --write. Swift and Rust replay every case; do not edit by hand.",
            "default": default_layout(), "cases": cases}

def check():
    errs = []
    want = json.dumps(build_vectors(), indent=1, sort_keys=True) + "\n"
    have = open(VECTORS).read() if os.path.exists(VECTORS) else ""
    if want != have: errs.append("docs/design/layout-vectors.json is not current (run tools/layout_oracle.py --write)")
    steps = refused = 0
    for l, op, r in sequences(1, 400, 60):
        steps += 1
        if validate(l): errs.append(f"invalid tree reached: {validate(l)} {l}"); break
        if r is None: refused += 1; continue
        if validate(r): errs.append(f"{op} made an invalid tree: {validate(r)}"); break
        if json.loads(json.dumps(r)) != r or load(json.dumps(r)) != r: errs.append("JSON round trip differs"); break
        kb, ka = sorted(kinds_of(l["root"])), sorted(kinds_of(r["root"]))
        grow = {"split": 1, "close": -1}.get(op["op"], 0)
        if op["op"] == "close": ok = set(ka) <= set(kb) and len(ka) < len(kb)
        elif op["op"] == "split": ok = len(ka) == len(kb) + 1 and set(kb) <= set(ka)
        else: ok = ka == kb
        if not ok: errs.append(f"{op['op']} changed the set of tabs wrongly"); break
        tot = sum(w * h for _, (_, _, w, h) in rects(r, 1000.0, 700.0))
        if abs(tot - 700000.0) > 1e-6: errs.append("areas do not tile the window"); break
    print(f"layout model: {steps} random steps ({refused} refused) kept every rule" if not errs else "")
    return errs

if __name__ == "__main__":
    if "--write" in sys.argv:
        open(VECTORS, "w").write(json.dumps(build_vectors(), indent=1, sort_keys=True) + "\n"); print("written", VECTORS)
    else:
        e = check()
        for x in e: print("FAIL", x)
        sys.exit(1 if e else 0)
