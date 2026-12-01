#!/usr/bin/env python3
"""check-wishlist.py — resolve every wishlisted link through the Nexus API and say what is wrong.

For each Nexus mod URL it reports the real mod name, author, updated date, adult flag, and
the mods it declares as requirements (NVSE / JIP / other plugins show up there). It also
flags: not found (404), duplicate ids, a label that does not match the API's name, and
non-Nexus links with their HTTP status.

usage: check-wishlist.py wishlist.tsv [--out wishlist-report.tsv]
"""
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

KEY = open(os.path.expanduser("~/.config/nvf/nexus-api-key")).read().strip()
BASE = "https://api.nexusmods.com/v1"
GAME = "newvegas"


def get(url, timeout=30):
    req = urllib.request.Request(url, headers={
        "apikey": KEY, "User-Agent": "NVForever-tooling/1.0", "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.load(r)


def http_status(url):
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (Macintosh)"})
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status
    except urllib.error.HTTPError as e:
        return e.code
    except Exception as e:
        return f"ERR {type(e).__name__}"


def norm(s):
    return re.sub(r"[^a-z0-9]+", "", (s or "").lower())


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else "wishlist.tsv"
    out = sys.argv[3] if len(sys.argv) > 3 and sys.argv[2] == "--out" else "wishlist-report.tsv"
    rows = []
    for line in open(src):
        line = line.rstrip("\n")
        if not line or line.startswith("label\t"):
            continue
        label, url = line.split("\t", 1)
        rows.append((label.strip(), url.strip()))

    seen = {}
    results = []
    for i, (label, url) in enumerate(rows, 1):
        m = re.search(r"nexusmods\.com/newvegas/mods/(\d+)", url)
        rec = {"label": label, "url": url, "id": m.group(1) if m else "",
               "name": "", "author": "", "updated": "", "adult": "", "reqs": "",
               "verdict": "", "note": ""}
        if m:
            mid = int(m.group(1))
            try:
                d = get(f"{BASE}/games/{GAME}/mods/{mid}.json")
                rec["name"] = d.get("name") or ""
                rec["author"] = d.get("author") or ""
                rec["updated"] = (d.get("updated_time") or "")[:10]
                rec["adult"] = "adult" if d.get("contains_adult_content") else ""
                try:
                    req = get(f"{BASE}/games/{GAME}/mods/{mid}/requirements.json")
                    names = []
                    for group in ("nexus_requirements", "dlc_requirements"):
                        for r in req.get(group) or []:
                            names.append(r.get("mod_name") or r.get("name") or "?")
                    rec["reqs"] = ", ".join(names[:4])
                except Exception:
                    pass
                if mid in seen:
                    rec["verdict"] = "DUPLICATE"
                    rec["note"] = f"same id as #{seen[mid]}"
                elif norm(label)[:10] not in norm(rec["name"]) and norm(rec["name"])[:10] not in norm(label):
                    rec["verdict"] = "NAME MISMATCH"
                    rec["note"] = rec["name"]
                else:
                    rec["verdict"] = "ok"
            except urllib.error.HTTPError as e:
                rec["verdict"] = "NOT FOUND" if e.code == 404 else f"HTTP {e.code}"
            except Exception as e:
                rec["verdict"] = f"ERR {type(e).__name__}"
            seen.setdefault(mid, i)
        else:
            st = http_status(url)
            rec["verdict"] = "non-Nexus"
            rec["note"] = f"HTTP {st}"
        results.append(rec)
        print(f"  {i:3d}/{len(rows)} {rec['verdict']:14s} {label[:40]}", file=sys.stderr)
        time.sleep(0.25)

    with open(out, "w") as fh:
        cols = ["label", "id", "name", "author", "updated", "adult", "reqs", "verdict", "note", "url"]
        fh.write("\t".join(cols) + "\n")
        for r in results:
            fh.write("\t".join(str(r[c]).replace("\t", " ") for c in cols) + "\n")

    print(f"\n{len(results)} links -> {out}")
    from collections import Counter
    for verdict, n in Counter(r["verdict"] for r in results).most_common():
        print(f"  {verdict:16s} {n}")


if __name__ == "__main__":
    main()
