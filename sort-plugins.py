#!/usr/bin/env python3
"""sort-plugins.py — put plugins.txt in a masters-first order the tools and the engine agree on.

    ./sort-plugins.py [--check]        (default: rewrite in place, keeping a .bak)

The engine re-sorts a load order at startup so every master precedes its dependents, and
says so ("N of M plugins take a different place"). `fnvtool` does not: it refuses a list
where a master loads after its dependent, which is how the FOMOD-flattened Strip Cinematic
plugins were caught. A list that only works because the game silently fixes it is a list
whose measurements and analyses can disagree about what loaded.

Reads the masters from each plugin's TES4 header (MAST subrecords), keeps the existing
relative order wherever the masters allow, and moves only what must move. Disabled lines
(`#...`) are kept, after the enabled ones, in their original order.
"""
import os
import struct
import sys

PLUGINS = os.path.expanduser("~/Library/Application Support/NVForever/plugins.txt")


def masters_of(path):
    """The MAST names of a TES4/ESP/ESM, or [] when it cannot be read."""
    try:
        with open(path, "rb") as f:
            head = f.read(24)
            if len(head) < 24 or head[:4] != b"TES4":
                return []
            size = struct.unpack_from("<I", head, 4)[0]
            body = f.read(size)
    except OSError:
        return []
    out = []
    at = 0
    while at + 6 <= len(body):
        kind = body[at:at + 4]
        n = struct.unpack_from("<H", body, at + 4)[0]
        data = body[at + 6:at + 6 + n]
        if kind == b"MAST":
            out.append(data.split(b"\0", 1)[0].decode("cp1252", "replace"))
        at += 6 + n
    return out


def main():
    check = "--check" in sys.argv
    lines = [l.rstrip("\n") for l in open(PLUGINS) if l.strip()]
    enabled = [l.lstrip("*").strip() for l in lines if l.startswith("*")]
    disabled = [l for l in lines if not l.startswith("*")]

    # Path by name, the same resolution order nvf-env uses: Data first, then the mods roots.
    home = os.path.expanduser("~/Library/Application Support/NVForever")
    data = os.path.expanduser("~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data")
    roots = [data]
    mods = os.path.join(home, "mods")
    if os.path.isdir(mods):
        roots.append(mods)
        for d in sorted(os.listdir(mods)):
            p = os.path.join(mods, d)
            if os.path.isdir(p):
                roots.append(p)
    path_of = {}
    for name in enabled:
        for root in roots:
            cand = os.path.join(root, name)
            if os.path.isfile(cand):
                path_of[name.lower()] = cand
                break

    masters = {n.lower(): masters_of(path_of[n.lower()]) if n.lower() in path_of else [] for n in enabled}

    # Stable topological sort: among the plugins whose masters are all placed, the one that
    # came first in the file goes first.
    placed, order = set(), []
    pending = list(enabled)
    while pending:
        progressed = False
        for name in list(pending):
            need = [m.lower() for m in masters[name.lower()]]
            if all(m in placed or m not in {n.lower() for n in enabled} for m in need):
                order.append(name)
                placed.add(name.lower())
                pending.remove(name)
                progressed = True
                break
        if not progressed:
            # A cycle or a missing master: keep the rest as written and say so.
            print("warning: cannot order (cycle or missing master):", ", ".join(pending[:6]))
            order.extend(pending)
            break

    moved = [n for i, n in enumerate(order) if n != enabled[i]]
    print(f"enabled {len(enabled)}, moved {len(moved)}")
    for n in moved:
        print(f"  {n} -> after its masters")
    if check:
        return 1 if moved else 0
    if moved:
        with open(PLUGINS + ".bak", "w") as f:
            f.write("\n".join(lines) + "\n")
        with open(PLUGINS, "w") as f:
            f.write("\n".join("*" + n for n in order) + "\n" + "\n".join(disabled) + "\n")
        print("rewrote", PLUGINS, "(backup .bak)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
