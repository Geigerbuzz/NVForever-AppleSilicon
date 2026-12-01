#!/usr/bin/env python3
"""wishlist-fetch.py — cache Nexus metadata + file lists for every mod in a plan TSV.

One JSON per mod in --cache-dir, so a run is resumable and polite: an existing cache entry
that already holds both the mod record and the file list is never re-fetched. 429/5xx are
retried with exponential backoff; 404 is recorded as a permanent error.

Then it prints one row per mod on stdout (TSV): the newest MAIN file with its size and the
SHA-256 that Nexus embeds in the VirusTotal URL.

  ./wishlist-fetch.py wishlist-plan.tsv --cache-dir wishlist-cache --out wishlist-modmeta.tsv
"""
import argparse
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

KEYFILE = os.path.expanduser("~/.config/nvf/nexus-api-key")
GAME = "newvegas"
BASE = "https://api.nexusmods.com/v1"
UA = "NVForever-tooling/1.0"
SLEEP = 0.3


def key():
    try:
        return open(KEYFILE).read().strip()
    except OSError:
        sys.exit(f"no API key at {KEYFILE}")


def api(path, tries=4):
    url = f"{BASE}/{path}"
    delay = 1.5
    for attempt in range(tries):
        req = urllib.request.Request(url, headers={"apikey": key(), "User-Agent": UA,
                                                   "Accept": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=40) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code == 404:
                raise
            # 403 is usually Nexus rate-limiting the key (it clears on retry); it is also what
            # an adult-gated mod returns for good, so it is retried and then recorded.
            if e.code in (403, 429, 500, 502, 503, 504) and attempt < tries - 1:
                time.sleep(delay)
                delay *= 2
                continue
            raise
        except (urllib.error.URLError, TimeoutError, OSError):
            if attempt < tries - 1:
                time.sleep(delay)
                delay *= 2
                continue
            raise
    raise RuntimeError("unreachable")


def sha256_of(f):
    m = re.search(r"/file/([0-9a-f]{64})", f.get("external_virus_scan_url") or "")
    return m.group(1) if m else ""


def newest_main(files):
    """Newest file in category MAIN; fall back to is_primary, then to everything.

    Must agree with `newest` in nexus-queue.py: when Nexus publishes a MAIN build without a
    size (continuous-release uploads), the newest MAIN *with* a size wins, because a row with
    no size cannot be verified by watch-inbox.sh.
    """
    mains = [f for f in files if (f.get("category_name") or "").upper() == "MAIN"]
    if mains:
        withsize = [f for f in mains if f.get("size_in_bytes")]
        pool = withsize or mains
    else:
        pool = [f for f in files if f.get("is_primary")] or files
    return max(pool, key=lambda f: f.get("uploaded_timestamp") or 0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("plan")
    ap.add_argument("--cache-dir", default="wishlist-cache")
    ap.add_argument("--out", default="wishlist-modmeta.tsv")
    a = ap.parse_args()

    os.makedirs(a.cache_dir, exist_ok=True)
    plan = []
    for line in open(a.plan):
        line = line.rstrip("\n")
        if not line or line.startswith("name\t"):
            continue
        parts = line.split("\t")
        if len(parts) < 4 or not parts[1].strip().isdigit():
            continue
        plan.append({"label": parts[0], "id": int(parts[1]), "source": parts[2], "class": parts[3]})

    # one fetch per unique id, first label wins for the report
    by_id, order = {}, []
    for p in plan:
        if p["id"] not in by_id:
            by_id[p["id"]] = p
            order.append(p["id"])

    rows, failed = [], []
    for i, mid in enumerate(order, 1):
        path = os.path.join(a.cache_dir, f"{mid}.json")
        rec = None
        if os.path.exists(path):
            try:
                rec = json.load(open(path))
            except (OSError, ValueError):
                rec = None
            if rec and (rec.get("error") or ("mod" in rec and ("files" in rec or "files_error" in rec))):
                pass  # cache hit, complete
            else:
                rec = None

        if rec is None:
            rec = {"mod_id": mid}
            try:
                rec["mod"] = api(f"games/{GAME}/mods/{mid}.json")
                time.sleep(SLEEP)
            except urllib.error.HTTPError as e:
                rec["error"] = f"mods.json: HTTP {e.code}"
            except Exception as e:  # noqa: BLE001 - record, never abort the run
                rec["error"] = f"mods.json: {type(e).__name__}: {e}"
            if "error" not in rec:
                try:
                    rec["files"] = api(f"games/{GAME}/mods/{mid}/files.json")
                    time.sleep(SLEEP)
                except urllib.error.HTTPError as e:
                    # 403 "Mod not available" is what an adult-flagged mod returns through a
                    # free key: the metadata is readable, the file list is not.
                    rec["files_error"] = f"HTTP {e.code}"
                except Exception as e:  # noqa: BLE001
                    rec["files_error"] = f"{type(e).__name__}: {e}"
            if "error" in rec or "files_error" in rec:
                print(f"  {i}/{len(order)} {mid}: {rec.get('error') or rec.get('files_error')}",
                      file=sys.stderr)
            rec["fetched"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            tmp = path + ".tmp"
            with open(tmp, "w") as fh:
                json.dump(rec, fh, indent=1, sort_keys=True)
            os.replace(tmp, path)
            print(f"  {i}/{len(order)} fetched {mid}", file=sys.stderr)

        if rec.get("error") or not rec.get("mod"):
            failed.append((mid, rec.get("error", "no mod record"), by_id[mid]["label"]))
            continue

        info = rec["mod"]
        files = (rec.get("files") or {}).get("files") or []
        row = {
            "mod_id": mid,
            "label": by_id[mid]["label"],
            "plan_class": by_id[mid]["class"],
            "source": by_id[mid]["source"],
            "name": (info.get("name") or "").replace("\t", " ").strip(),
            "author": (info.get("author") or "").replace("\t", " ").strip(),
            "version": info.get("version") or "",
            "adult": "1" if info.get("contains_adult_content") else "",
            "category": info.get("category_name") or "",
            "updated": (info.get("updated_time") or "")[:10],
            "n_files": len(files),
            "files_error": rec.get("files_error", ""),
        }
        if files:
            f = newest_main(files)
            row.update({
                "file_id": f.get("file_id") or "",
                "file": f.get("file_name") or "",
                "size": f.get("size_in_bytes") or (int(f["size_kb"]) * 1024 if f.get("size_kb") else 0),
                "sha256": sha256_of(f),
                "file_version": f.get("mod_version") or f.get("version") or "",
                "file_category": f.get("category_name") or "",
                "file_uploaded": f.get("uploaded_time") or "",
            })
        else:
            row.update({"file_id": "", "file": "", "size": 0, "sha256": "",
                        "file_version": "", "file_category": "", "file_uploaded": ""})
        rows.append(row)

    cols = ["mod_id", "label", "name", "author", "version", "adult", "category", "updated",
            "n_files", "file_id", "file", "size", "sha256", "file_version", "file_category",
            "file_uploaded", "files_error", "plan_class", "source"]
    with open(a.out, "w") as fh:
        fh.write("\t".join(cols) + "\n")
        for r in rows:
            fh.write("\t".join(str(r.get(c, "")) for c in cols) + "\n")

    print(f"\n{len(rows)} mods resolved, {len(failed)} failed -> {a.out}", file=sys.stderr)
    for mid, err, label in failed:
        print(f"  FAILED {mid}  {label}  ({err})", file=sys.stderr)


if __name__ == "__main__":
    main()
