#!/usr/bin/env python3
"""Aggregate the two measured call datasets into one ranked needs table.

Dataset A (current, primary): `fnvtool ext scan` over the CURRENT NVForever load order
(31 plugins: 10 base masters + 21 overlay plugins), ext-scan.json.
Dataset B (breadth, secondary): docs/handoff/modlist-function-counts.json — the same tool
over the owner's two MO2 profiles, Talon (TTW, 128 plugins) and VNV (42 plugins),
2026-10-26, commit adcfff3e. Its own `built` flags are stale and ignored; implementation
is re-tested against today's code.

Output: framework-needs.tsv
  function, mods, calls, mo2_plugins, mo2_calls, origin, kind, implemented, source,
  mods_using_it
sorted by installed-mods desc, then MO2 plugins desc.
"""
import json, csv, pathlib, os
from collections import defaultdict

base = {"FalloutNV.esm", "DeadMoney.esm", "HonestHearts.esm", "OldWorldBlues.esm",
        "LonesomeRoad.esm", "GunRunnersArsenal.esm", "ClassicPack.esm", "MercenaryPack.esm",
        "TribalPack.esm", "CaravanPack.esm"}
here = pathlib.Path(__file__).resolve().parent
nvf = pathlib.Path(os.environ.get("NVF_SRC", "/Users/dora/Games/NVForever-native/src"))
scan = json.load(open(here / "frameworks-ext-scan.json"))
impl = {}
for line in open(here / "frameworks-implemented.tsv").read().splitlines()[1:]:
    p = line.split("\t")
    impl[p[0].lower()] = p
cat = json.load(open(nvf / "schemas/script/functions.json"))
by_name = {f["name"]: f for f in cat["functions"] if f.get("family") == "extender"}
by_lower = {f["name"].lower(): f for f in cat["functions"] if f.get("family") == "extender"}
SYNTAX = {"let", "while", "foreach", "loop", "break", "continue"}

use = defaultdict(lambda: defaultdict(int))
for p in scan["per_plugin"]:
    if p["plugin"] in base:
        continue
    for name, calls in p.get("functions", {}).items():
        use[name][p["plugin"]] += calls

old = {f["name"]: f for f in json.load(open(nvf / "docs/handoff/modlist-function-counts.json"))["functions"]}

rows = []
for name in set(use) | set(old):
    per_mod = use.get(name) or {}
    o = old.get(name) or {}
    f = by_name.get(name) or by_lower.get(name.lower()) or {}
    im = impl.get(name.lower())
    rows.append((
        name, len(per_mod), sum(per_mod.values()), o.get("plugins", 0), o.get("calls", 0),
        f.get("origin") or o.get("origin") or "",
        "syntax" if name.lower() in SYNTAX else "function",
        "yes" if im else "no",
        im[2] if im else "",
        "; ".join(f"{m} ({c})" for m, c in sorted(per_mod.items(), key=lambda kv: -kv[1])),
    ))
rows.sort(key=lambda r: (-r[1], -r[3], -r[2], -r[4], r[0].lower()))

out = str(here / "framework-needs.tsv")
with open(out, "w") as fh:
    w = csv.writer(fh, delimiter="\t", lineterminator="\n")
    w.writerow(["function", "mods", "calls", "mo2_plugins", "mo2_calls", "origin", "kind",
                "implemented", "source", "mods_using_it"])
    w.writerows(rows)

print(f"rows: {len(rows)}; used by installed mods: {len(use)} "
      f"({sum(1 for n in use if n.lower() not in SYNTAX)} functions + "
      f"{sum(1 for n in use if n.lower() in SYNTAX)} syntax)")
print("missing among installed:", [r[0] for r in rows if r[1] and r[7] == "no"])
print("missing among MO2 scan:", [(r[0], r[3]) for r in rows if r[3] and r[7] == "no"])
print("missing, never measured:", len([r for r in rows if r[7] == "no"]))
print(out)
