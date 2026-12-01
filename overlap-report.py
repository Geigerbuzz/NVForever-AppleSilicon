#!/usr/bin/env python3
"""Which installed mods actually contribute, and which are shadowed by another mod.

The overlay indexes one folder per mod in name order, later folders winning, so two mods
that ship the same path do not both appear: the later one supplies every copy. This
reports, per mod, how many of its files are unique to it and how many are also shipped by
another mod (and by whom, under name order). A mod with 0 unique files contributes
nothing to the picture — not a bug, a redundant pack.

usage: overlap-report.py [--mods DIR] [--top N]
"""
import collections
import os
import sys

MODS = os.path.expanduser("~/Library/Application Support/NVForever/mods")

def main(argv):
    global MODS
    top = 6
    i = 0
    while i < len(argv):
        if argv[i] == "--mods":
            MODS = os.path.expanduser(argv[i + 1]); i += 2; continue
        if argv[i] == "--top":
            top = int(argv[i + 1]); i += 2; continue
        i += 1

    owners = collections.defaultdict(list)   # normalised asset path -> [mods shipping it]
    counts = collections.Counter()
    for mod in sorted(os.listdir(MODS)):
        d = os.path.join(MODS, mod)
        if not os.path.isdir(d):
            continue
        for root, _, files in os.walk(d):
            for f in files:
                if not f.lower().endswith((".dds", ".nif", ".kf", ".spt")):
                    continue
                rel = os.path.relpath(os.path.join(root, f), d).replace("\\", "/").lower()
                owners[rel].append(mod)
                counts[mod] += 1

    # Precedence as the engine applies it: `mods.txt` (top wins) over alphabetical.
    # Named folders are indexed last-to-first, so the FIRST line of the file has the highest
    # order; unnamed folders sit below every named one, in name order.
    named = []
    txt = os.path.join(MODS, "mods.txt")
    if os.path.exists(txt):
        for line in open(txt, errors="replace"):
            l = line.strip()
            if not l or l.startswith("#"):
                continue
            l = l.lstrip("*!+ ")
            if l:
                named.append(l)
    order = {}
    i = 0
    for m in sorted(counts):
        if not any(m.lower() == n.lower() for n in named):
            order[m] = i; i += 1
    for n in reversed(named):
        for m in sorted(counts):
            if m.lower() == n.lower():
                order[m] = i; i += 1
    for m in sorted(counts):
        order.setdefault(m, i); i += 1
    wins = collections.Counter()          # paths this mod supplies to the engine
    shadowed = collections.defaultdict(list)
    for rel, mods in owners.items():
        winner = max(mods, key=lambda m: order[m])
        wins[winner] += 1
        for m in mods:
            if m != winner:
                shadowed[m].append(winner)

    print(f"{'mod':30s} {'files':>6s} {'supplies':>8s} {'shadowed':>9s}  shadowed by (name order wins)")
    print("-" * 92)
    for mod, n in sorted(counts.items(), key=lambda kv: (wins[kv[0]], kv[1])):
        by = collections.Counter(shadowed.get(mod, ()))
        detail = ", ".join(f"{m}({c})" for m, c in by.most_common(top))
        flag = "   <-- contributes nothing" if wins[mod] == 0 else ""
        print(f"{mod:30s} {n:6d} {wins[mod]:8d} {n - wins[mod]:9d}  {detail}{flag}")
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
