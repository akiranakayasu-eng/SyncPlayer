#!/usr/bin/env python3
"""Spec drift check: the guide, README, protocol notes and the code must say the same thing.
No Mac needed. Run: python3 tools/check-docs.py   (CI: .github/workflows/test.yml, job "docs")
Each finding prints "D-n <what>"; known gaps are listed in KNOWN and do not fail the run
(remove a line there when the gap is fixed). See docs/check-items.md section D.
"""
import re, sys, pathlib

root = pathlib.Path(__file__).resolve().parent.parent
def read(p): return (root / p).read_text(encoding="utf-8")

# Gaps already known and accepted (id -> why). New findings fail the run.
KNOWN = {
    "D-10": "the guide has no section about Cut yet (docs/map.md, finding F-1)",
}

guide = read("docs/sync-player-guide.md")
readme = read("README.md")
changelog = read("CHANGELOG.md")
protocol = read("docs/protocol.md")
model = read("Sources/SyncPlayer/AppModel.swift")
keys_src = read("Sources/SyncPlayer/AppModel+Keys.swift")
main = read("Sources/SyncPlayer/main.swift")
cmds = read("Sources/SyncPlayer/ControlCommands.swift")
proto_swift = read("Sources/SyncPlayer/Protocol.swift")

found = []
def bad(id_, msg): found.append((id_, msg))

def section(text, title_re, level="## "):
    m = re.search(r"^" + re.escape(level) + title_re + r".*$", text, re.M)
    if not m: return ""
    rest = text[m.end():]
    n = re.search(r"^" + re.escape(level), rest, re.M)
    return rest[: n.start()] if n else rest

# D-1 The guide says which version it is for: the newest released version in the CHANGELOG.
rel = re.findall(r"^## v(\d+\.\d+\.\d+)（", changelog, re.M)
gv = re.search(r"対象の版: v(\d+\.\d+\.\d+)", guide)
if not rel: bad("D-1", "CHANGELOG has no released version heading")
elif not gv: bad("D-1", "guide has no 「対象の版」 line")
elif gv.group(1) != rel[0]: bad("D-1", f"guide is for v{gv.group(1)} but the newest release in CHANGELOG is v{rel[0]}")

# D-1b The CHANGELOG's newest release heading is the newest release tag (so test builds say the right "-dev" version).
import subprocess
try:
    tags = subprocess.run(["git", "tag", "-l", "v[0-9]*.[0-9]*.[0-9]*"], cwd=root, capture_output=True, text=True, check=True).stdout.split()
except Exception:
    tags = []
if tags and rel:
    newest = max((tuple(int(x) for x in t[1:].split(".")) for t in tags if re.fullmatch(r"v\d+\.\d+\.\d+", t)), default=None)
    if newest and newest > tuple(int(x) for x in rel[0].split(".")):
        bad("D-1b", "release tag v%d.%d.%d exists but CHANGELOG's newest release heading is v%s: add the heading, the guide's 対象の版, and bump" % (*newest, rel[0]))

# D-2 Every key the code handles is in the guide's key table (section 9).
keys_sec = section(guide, r"9\. キー")
table = "\n".join(l for l in keys_sec.splitlines() if l.startswith("|"))
body = keys_src[keys_src.index("func key(_ e: NSEvent)"):]
plain = body[body.rindex("guard let c = e.charactersIgnoringModifiers"):]
code_keys = set()
for m in re.finditer(r'case ((?:"[^"]+"(?:, )?)+)', plain):
    for k in re.findall(r'"([^"]+)"', m.group(1)): code_keys.add(k)
cmd_part = body[: body.index("switch e.keyCode")]
cmd_keys = set(re.findall(r'case "(.)"', cmd_part))
doc_cells = []
for l in table.splitlines()[2:]:
    cells = l.split("|")
    if len(cells) > 2: doc_cells.append(cells[1])
doc_text = " ".join(doc_cells)
tokens = set(t for c in doc_cells for t in re.split(r"[\s/・（）()、,]+", re.sub("[⇧⌘⌥]", "", c).replace("−", "-")) if t)
def documented(k):
    k2 = {"=": "+", "_": "-", "?": "H", "[": "[", "]": "]"}.get(k, k).upper()
    return k2 in {t.upper() for t in tokens}
for k in sorted(code_keys):
    if not documented(k): bad("D-2", f"key '{k}' is handled in code but not in the guide's key table")
for k in sorted(cmd_keys):
    if f"⌘{k.upper()}" not in doc_text.upper() and k not in ("0",):
        bad("D-2", f"⌘{k.upper()} is handled in code but not in the guide's key table")

# D-3 No row of the key table is written twice.
firsts = [c.strip() for c in doc_cells]
for c in sorted(set(firsts)):
    if firsts.count(c) > 1: bad("D-3", f"key table row '{c}' appears {firsts.count(c)} times")

# D-4 Every command-line option is in the guide (section 12), except those marked test-only below.
TEST_ONLY = {"--bgra", "--frames", "--multi", "--preset", "--hide-control", "--help", "-h"}
opts = set(re.findall(r'case ((?:"-[^"]+"(?:, )?)+):', main[main.index("init(_ args"):]))
flags = set()
for grp in opts:
    flags.update(re.findall(r'"(-[^"]+)"', grp))
sec12 = section(guide, r"12\. 起動のオプション")
for f in sorted(flags - TEST_ONLY):
    if f not in sec12: bad("D-4", f"option {f} is in main.swift but not in the guide (section 12)")

# D-5 Every control-port route is in the guide.
routes = set(re.findall(r'"(/[a-z-]+)"', cmds))
for r in sorted(routes):
    if r != "/" and r not in guide: bad("D-5", f"control route {r} is in code but not in the guide")

# D-6 Ports: Protocol.swift = docs/protocol.md = the Windows README.
pb = re.search(r"beacon: UInt16 = (\d+)", proto_swift).group(1)
pc = re.search(r"clock: UInt16 = (\d+)", proto_swift).group(1)
for name, text in (("docs/protocol.md", protocol), ("README.md", readme), ("guide", guide)):
    if pb not in text or pc not in text: bad("D-6", f"{name} does not mention ports {pb} and {pc}")

# D-7 Public documents are bilingual (Akira 2026-12-04): README has an English section and the switch links.
if "[English](#english)" not in readme or not re.search(r"^## English", readme, re.M):
    bad("D-7", "README.md is not bilingual (needs [English](#english) and a '## English' section)")

# D-8 Links inside the repo point to files that exist.
for name, text in (("README.md", readme), ("guide", guide)):
    for m in re.finditer(r"\]\((?!https?:|#|mailto:)([^)\s#]+)", text):
        p = m.group(1)
        base = root if name == "README.md" else root / "docs"
        if not (base / p).exists() and not (root / p).exists():
            bad("D-8", f"{name} links to {p}, which is not in the repo")

# D-9 Edit modes in code that no key or button can reach (dead branches).
edit_src = read("Sources/SyncPlayer/EditOverlay.swift")
if re.search(r"enum EditMode \{[^}]*\bmesh\b", edit_src):
    if not re.search(r"toggleEdit\(\.mesh\)", "".join(p.read_text(encoding="utf-8") for p in (root / "Sources/SyncPlayer").glob("*.swift"))):
        bad("D-9", "EditMode.mesh is never started (W and B both start .bezier); its branches are dead code")

# D-10 The headline features are described in the guide (a new feature needs a line in the guide).
for term in ("Cut", "Seat Map", "Mesh", "Edge Blend", "素材をまとめる"):
    if not re.search(r"^#+ .*" + re.escape(term), guide, re.M) and guide.count(term) < 3:
        bad("D-10", f"the guide has no section (heading) about '{term}'")

# D-11 The current Slice ownership and compatibility rows cite live regression tests.
slice_tests = read("Tests/SyncPlayerTests/CutTests.swift")
slice_items = read("docs/check-items.md")
for item in ("C-6", "C-7", "C-8", "C-9"):
    row = re.search(r"^\| " + item + r" \|.*$", slice_items, re.M)
    names = re.findall(r"`(test\w+)`", row[0]) if row else []
    if not names:
        bad("D-11", f"{item} does not cite a Slice regression test")
    for name in names:
        if not re.search(r"\bfunc " + name + r"\(", slice_tests):
            bad("D-11", f"{item} cites {name}, which is missing from CutTests.swift")

# (kept for later) Release notes exist for the newest released version.
if rel and f"v{rel[0]}" not in read("tools/release-notes.md") and rel[0] not in read("tools/release-notes.md"):
    pass  # release-notes.md is a template for the next release; no check

fails = [(i, m) for i, m in found if i not in KNOWN]
for i, m in found:
    print(("KNOWN " if i in KNOWN else "FAIL  ") + f"{i} {m}")
print(f"{len(found)} finding(s), {len(fails)} not known")
sys.exit(1 if fails else 0)
