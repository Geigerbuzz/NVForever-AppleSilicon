#!/usr/bin/env python3
"""check-list-ids.py — find entries whose Nexus id does not point at the mod the list names.

A list assembled by hand (or by an assistant) often carries the wrong id: the URL resolves, so it
looks fine, but it opens a different mod. This compares the name the list gives with the name the
API returns for that id and prints the mismatches, worst first, so they can be corrected before
anything is downloaded.
"""
import csv, os, re, sys

HERE = os.path.expanduser("~/Games/NVForever-native")
wish = {}
for line in open(os.path.join(HERE, "wishlist-v3.txt")):
    line = line.rstrip("\n")
    if not line.strip():
        continue
    name, url = (line.split("\t") + [""])[:2]
    m = re.search(r"/mods/(\d+)", url)
    if m:
        wish[int(m.group(1))] = name

STOP = {"the", "and", "for", "new", "vegas", "mod", "nvse", "hd", "pack", "texture", "textures",
        "edition", "redux", "remake", "project", "expanded", "improved", "vanilla", "a", "of", "in",
        "with", "plus", "retexture", "overhaul", "update", "remastered", "upscaled", "full"}

def toks(s):
    return {t for t in re.split(r"[^a-z0-9]+", s.lower()) if len(t) > 2 and t not in STOP}

rows = list(csv.DictReader(open(os.path.join(HERE, "MODLIST-V3.tsv")), delimiter="\t"))
bad = []
for r in rows:
    try:
        mid = int(r["mod_id"])
    except Exception:
        continue
    if mid not in wish:
        continue
    asked, got = wish[mid], r["name"]
    overlap = toks(asked) & toks(got)
    if not overlap:
        bad.append((mid, asked, got, r["status"]))

print(f"{len(bad)} id(s) that do not match the name in the list:\n")
print(f"  {'id':>7}  {'the list says':38} {'the API says':38}")
for mid, asked, got, status in sorted(bad):
    print(f"  {mid:>7}  {asked[:38]:38} {got[:38]:38}")
print()
print("These need the real id looked up by name on nexusmods.com before downloading; the URL in the")
print("list opens a different mod, so fetching it would install the wrong thing.")
