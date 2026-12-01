#!/usr/bin/env python3
"""Does every mod archive in Downloads have its payload installed in the mods overlay?

Compares at asset-root level, so wrapper folders and FOMOD variant folders do not matter:
an archive's `.../Textures/dungeons/x.dds` and an installed `mod/whatever/textures/dungeons/x.dds`
are the same key (`textures/dungeons/x.dds`). A file counts as present when the overlay has a
file with that key — which is exactly what the engine would serve.

usage: installed-from-downloads.py [--downloads DIR] [--mods DIR] [--min N]
"""
import collections
import os
import subprocess
import sys
import zipfile

HOME = os.path.expanduser("~")
DL = os.path.join(HOME, "Downloads")
MODS = os.path.join(HOME, "Library/Application Support/NVForever/mods")
ASSET_ROOTS = ("textures/", "meshes/", "sound/", "music/", "menus/", "shaders/", "misc/", "vis/")

def key_of(path):
    p = path.replace("\\", "/").lower().lstrip("/")
    for r in ASSET_ROOTS:
        i = p.find(r)
        if i >= 0:
            return p[i:]
    return None

def installed_keys():
    keys = set()
    for root, _, files in os.walk(MODS):
        for f in files:
            rel = os.path.relpath(os.path.join(root, f), MODS)
            k = key_of(rel)
            if k:
                keys.add(k)
    return keys

def archive_entries(path):
    low = path.lower()
    if low.endswith(".zip"):
        try:
            return zipfile.ZipFile(path).namelist()
        except Exception:
            return []
    tool = "7z" if low.endswith(".7z") else "unar"
    if tool == "7z":
        # `-slt` is the technical listing: one `Path = …` per entry, so names with spaces
        # survive (the plain listing's columns mangle them, which made installed packs look
        # missing).
        out = subprocess.run(["7z", "l", "-slt", path], capture_output=True, text=True).stdout
        return [ln[7:] for ln in out.splitlines() if ln.startswith("Path = ")]
    out = subprocess.run(["lsar", "-j", path], capture_output=True, text=True).stdout
    import json
    try:
        d = json.loads(out)
        return [e.get("XADFileName", "") for e in d.get("lsarContents", [])]
    except Exception:
        return []

def main(argv):
    global DL, MODS
    minimum = 0.60
    i = 0
    while i < len(argv):
        if argv[i] == "--downloads": DL = os.path.expanduser(argv[i + 1]); i += 2; continue
        if argv[i] == "--mods": MODS = os.path.expanduser(argv[i + 1]); i += 2; continue
        if argv[i] == "--min": minimum = float(argv[i + 1]); i += 2; continue
        i += 1

    print("indexing the overlay…", file=sys.stderr)
    have = installed_keys()
    print(f"  {len(have)} asset files installed\n", file=sys.stderr)

    rows = []
    for name in sorted(os.listdir(DL)):
        p = os.path.join(DL, name)
        if not os.path.isfile(p) or not name.lower().endswith((".7z", ".zip", ".rar")):
            continue
        ents = archive_entries(p)
        keys = {k for k in (key_of(e) for e in ents) if k}
        if not keys:
            rows.append((name, os.path.getsize(p), None, 0, 0))
            continue
        found = sum(1 for k in keys if k in have)
        rows.append((name, os.path.getsize(p), found / len(keys), found, len(keys)))

    print(f"{'archive':62s} {'size':>7s} {'have':>6s} {'verdict'}")
    print("-" * 92)
    for name, size, frac, found, total in rows:
        mb = f"{size/1e6:.0f} MB"
        if frac is None:
            print(f"{name[:62]:62s} {mb:>7s} {'':>6s}  not a mod (no assets)")
            continue
        if frac >= minimum:
            verdict = "installed"
        elif frac >= 0.15:
            verdict = "PARTIAL"
        else:
            verdict = "NOT INSTALLED"
        print(f"{name[:62]:62s} {mb:>7s} {100*frac:5.0f}%  {verdict}  ({found}/{total} paths)")
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
