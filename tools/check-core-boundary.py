#!/usr/bin/env python3
"""核（cross/ の core クレート）の境界検査 / Boundary check for the shared Rust core.

核にアプリ名・アプリ固有の処理が入らないことを確かめる。
Fails when a core crate (a) depends on an app crate or a path outside the core,
(b) mentions an app name or an app-only framework in its sources.
The word list lives in tools/core-boundary-words.txt (one per line, case-insensitive).
Never evade this check or delete words to get green.
"""
import re, sys, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
CROSS = ROOT / "cross"
APPS = {"win-player"}                      # app crates under cross/ (not core)
words = [w.strip().lower() for w in
         (ROOT / "tools/core-boundary-words.txt").read_text(encoding="utf-8").splitlines()
         if w.strip() and not w.startswith("#")]
bad = []
for crate in sorted(p for p in CROSS.iterdir() if p.is_dir() and p.name not in APPS):
    toml = crate / "Cargo.toml"
    if not toml.exists():
        continue
    for n, line in enumerate(toml.read_text(encoding="utf-8").splitlines(), 1):
        m = re.search(r'path\s*=\s*"([^"]+)"', line)
        if m:
            target = (crate / m[1]).resolve()
            if target.parent != CROSS.resolve() or target.name in APPS:
                bad.append(f"{toml.relative_to(ROOT)}:{n}: path dependency leaves the core: {m[1]}")
        if any(a in line for a in APPS) and not line.lstrip().startswith(("#", "name", "description")):
            bad.append(f"{toml.relative_to(ROOT)}:{n}: depends on an app crate")
    for f in sorted(crate.rglob("*.rs")):
        for n, line in enumerate(f.read_text(encoding="utf-8", errors="replace").splitlines(), 1):
            low = line.lower()
            for w in words:
                if w in low:
                    bad.append(f"{f.relative_to(ROOT)}:{n}: app-specific word '{w}'")
for b in bad:
    print(b)
print(f"core boundary: {len(bad)} finding(s), words={len(words)}")
sys.exit(1 if bad else 0)
