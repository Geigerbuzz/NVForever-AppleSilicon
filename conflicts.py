#!/usr/bin/env python3
"""conflicts.py — which records are defined by more than one plugin, and who wins.

The engine resolves a FormID to one record per load order: the last plugin that defines it.
That is fine and normal (mods override the base game), but two *mods* defining one record is
where "why is this NPC wearing the wrong armour" investigations begin. This builds the map
from the plugins themselves, not from documentation.

FormIDs are file-local, so each plugin's own master list is used to remap its local ids into
the load order's numbering — a record in a mod whose master is FalloutNV.esm at index 0 means
the same thing as the base game's record, which is what makes overrides visible.

usage: conflicts.py <data_dir> <plugin path>... [--out conflicts.tsv] [--schema DIR]
  (the plugins must be in load order; masters first)
"""
import json
import os
import subprocess
import sys
from collections import Counter, defaultdict

FNVTOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fnvtool")
BASE_PLUGINS = {"falloutnv.esm", "deadmoney.esm", "honesthearts.esm", "oldworldblues.esm",
                "lonesomeroad.esm", "gunrunnersarsenal.esm", "classicpack.esm",
                "mercenarypack.esm", "tribalpack.esm", "caravanpack.esm"}


def is_base(name: str) -> bool:
    return name.lower() in BASE_PLUGINS


def inventory(path):
    out = subprocess.run([FNVTOOL, "esm", "inventory", path], capture_output=True, text=True)
    if out.returncode != 0:
        raise RuntimeError(f"{path}: {out.stderr.strip()[:200]}")
    return json.loads(out.stdout)


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    data = argv[0]
    args = argv[1:]
    out_path = "conflicts.tsv"
    if "--out" in args:
        i = args.index("--out")
        out_path = args[i + 1]
        del args[i:i + 2]

    names = [os.path.basename(p) for p in args]
    index_of = {n.lower(): i for i, n in enumerate(names)}

    owners = defaultdict(list)   # global form id -> [(plugin index, type, edid)]
    meta = {}
    skipped = []
    for i, path in enumerate(args):
        try:
            inv = inventory(path)
        except Exception as e:
            skipped.append(str(e))
            continue
        masters = [str(m).lower() for m in (inv.get("header", {}).get("masters") or [])]
        # local high byte -> load order index
        remap = {}
        ok = True
        for local, m in enumerate(masters):
            if m in index_of:
                remap[local] = index_of[m]
            else:
                ok = False
        remap[len(masters)] = i          # the plugin's own records
        if not ok:
            skipped.append(f"{names[i]}: a master is not in the load order; its records skipped")
            continue
        for r in inv.get("records") or []:
            fid = int(r["formid"], 16)
            local = fid >> 24
            if local not in remap:
                continue
            glob = (remap[local] << 24) | (fid & 0xFFFFFF)
            owners[glob].append((i, r.get("type") or "?", r.get("edid") or ""))
            meta[glob] = r.get("type") or "?"

    # a record defined by more than one plugin, winner = last in the load order
    rows = []
    classes = Counter()
    per_plugin = Counter()
    pair = Counter()
    for glob, defs in owners.items():
        uniq = {d[0]: d for d in defs}          # one entry per plugin
        if len(uniq) < 2:
            continue
        idxs = sorted(uniq)
        winner = idxs[-1]
        mods = [i for i in idxs if not is_base(names[i])]
        cls = "mod-vs-mod" if len(mods) >= 2 else ("mod-vs-vanilla" if mods else "base-only")
        classes[cls] += 1
        if cls == "mod-vs-mod":
            per_plugin[names[winner]] += 1
            for a in mods:
                for b in mods:
                    if a < b:
                        pair[(names[a], names[b])] += 1
        rows.append((glob, meta[glob], uniq[winner][2] or uniq[min(idxs)][2], cls,
                     ",".join(names[i] for i in idxs), names[winner]))

    rows.sort(key=lambda r: (r[3] != "mod-vs-mod", r[1], r[0]))
    with open(out_path, "w") as fh:
        fh.write("formid\ttype\tedid\tclass\towners\twinner\n")
        for r in rows:
            fh.write(f"0x{r[0]:08X}\t{r[1]}\t{r[2]}\t{r[3]}\t{r[4]}\t{r[5]}\n")

    print(f"{len(rows)} records are defined by more than one plugin")
    for c, n in classes.most_common():
        print(f"  {c:16s} {n}")
    print(f"\ntop records won by a mod over another mod:")
    shown = 0
    for r in rows:
        if r[3] == "mod-vs-mod" and shown < 15:
            print(f"  0x{r[0]:08X} {r[1]:5s} {r[2][:28]:28s} winner {r[5]} (over {len(r[4].split(','))-1})")
            shown += 1
    if pair:
        print("\nmod pairs that collide (winner's side):")
        for (a, b), n in pair.most_common(10):
            print(f"  {n:5d}  {a}  <->  {b}")
    if skipped:
        print("\nskipped:")
        for s in skipped[:6]:
            print("  " + s)
    print(f"\nwritten: {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
