#!/usr/bin/env python3
"""list-v3.py — resolve every entry of the owner's list through the Nexus API and classify it.

For each unique mod id: the real name, whether it is adult, its status, and the newest MAIN
file's size and name. Cached under `list-cache/` so re-runs cost nothing. Writes
`MODLIST-V3.tsv` (id, name, status, adult, MB, file, installed?) and prints a summary.

Metadata only: no download links are requested, nothing is fetched but JSON.
"""
import csv, json, os, re, sys, time, urllib.request

KEY = open(os.path.expanduser("~/.config/nvf/nexus-api-key")).read().strip()
CACHE = os.path.expanduser("~/Games/NVForever-native/list-cache")
os.makedirs(CACHE, exist_ok=True)
BASE = "https://api.nexusmods.com/v1/games/newvegas"

def get(path):
    fn = os.path.join(CACHE, re.sub(r"[^a-z0-9]+", "_", path.lower())[:120] + ".json")
    if os.path.exists(fn):
        try:
            return json.load(open(fn))
        except Exception:
            pass
    req = urllib.request.Request(BASE + path, headers={"apikey": KEY, "User-Agent": "NVForever-tooling/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            data = json.load(r)
        json.dump(data, open(fn, "w"))
        return data
    except Exception as e:
        return {"error": str(e)}

rows = []
for line in open(os.path.expanduser("~/Games/NVForever-native/wishlist-v3.txt")):
    line = line.rstrip("\n")
    if not line.strip():
        continue
    name, url = (line.split("\t") + [""])[:2]
    m = re.search(r"/mods/(\d+)", url)
    rows.append((name, int(m.group(1)) if m else None, url))

MODS = os.path.expanduser("~/Library/Application Support/NVForever/mods")
folders = [f.lower() for f in os.listdir(MODS) if os.path.isdir(os.path.join(MODS, f))]
PLUG = os.path.expanduser("~/Library/Application Support/NVForever/plugins.txt")
plugins = [l.strip().lstrip("*").lower() for l in open(PLUG) if l.strip() and not l.startswith("#")]

STOP = {"textures", "texture", "pack", "plugin", "nvse", "vanilla", "new", "vegas", "mod", "the", "and",
        "for", "hd", "patch", "remastered", "upscaled", "edition", "full", "improved", "with", "redux",
        "expanded", "remake", "project", "pack", "update"}

def toks(n):
    return [t for t in re.split(r"[^a-z0-9]+", n.lower()) if len(t) > 3 and t not in STOP]

out = []
seen = set()
for name, mid, url in rows:
    if mid is None:
        out.append(("", name, "no-nexus-id", "", "", url, ""))
        continue
    if mid in seen:
        continue
    seen.add(mid)
    info = get(f"/mods/{mid}.json")
    if "error" in info or not info.get("name"):
        out.append((mid, name, "unavailable", "", "", url, ""))
        time.sleep(0.1)
        continue
    real = info.get("name") or name
    files = get(f"/mods/{mid}/files.json")
    fl = files.get("files") if isinstance(files, dict) else None
    size = 0; fname = ""
    if fl:
        main = [f for f in fl if f.get("category_name") == "MAIN" and (f.get("size_in_bytes") or 0) > 0]
        pick = max(main or [f for f in fl if (f.get("size_in_bytes") or 0) > 0] or [{"size_in_bytes": 0}],
                   key=lambda x: x.get("uploaded_timestamp") or 0)
        size = (pick.get("size_in_bytes") or 0) / 1e6
        fname = pick.get("file_name", "")
    ts = toks(real) or toks(name)
    hit = any(t in f for t in ts for f in folders) or any(t in p for t in ts for p in plugins)
    out.append((mid, real, "ok", "adult" if info.get("adult_content") else "", f"{size:.1f}", fname, "installed" if hit else ""))
    time.sleep(0.1)

with open(os.path.expanduser("~/Games/NVForever-native/MODLIST-V3.tsv"), "w", newline="") as fh:
    w = csv.writer(fh, delimiter="\t")
    w.writerow(["mod_id", "name", "status", "adult", "mb", "file", "installed"])
    w.writerows(out)

inst = [r for r in out if r[6] == "installed"]
miss = [r for r in out if r[2] == "ok" and r[6] != "installed"]
bad = [r for r in out if r[2] not in ("ok", "installed")]
print(f"{len(out)} entries: {len(inst)} installed, {len(miss)} missing, {len(bad)} special/unavailable")
print(f"missing size total: {sum(float(r[4] or 0) for r in miss)/1000:.2f} GB")
print("\nMISSING:")
for r in sorted(miss, key=lambda x: -float(x[4] or 0)):
    print(f"  {r[0]:>7}  {float(r[4] or 0):8.1f} MB  {r[1][:50]}")
print("\nSPECIAL:")
for r in bad:
    print(f"  {r[1][:50]:50} {r[2]}")
