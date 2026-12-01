#!/usr/bin/env python3
"""nexus-queue.py — turn Nexus mod ids into a download queue a free account can click through.

A Premium key can fetch download links; a free key cannot (the API answers 403). What a free
key *does* give is everything needed to make the clicking cheap and safe: for each mod and
file, the exact file name, byte size, version, and a SHA-256 (the file record exposes it in
its VirusTotal URL). So this writes

  queue.tsv   machine-readable: mod, file, size, sha256
  queue.html  a page of links, one row per file, newest/primary release per mod

and `watch-inbox.sh` verifies each downloaded archive against queue.tsv before installing it.

The TSV has seven columns — `mod_id mod version file_id file size sha256` — plus a trailing
`note` column (adult flag, "size unknown", "needs engine work"). `watch-inbox.sh` reads the
note into an ignored variable, so the seven checked columns keep their positions.

usage:
  ./nexus-queue.py --mods 77683,79612,79147
  ./nexus-queue.py --mods-file ids.txt
  ./nexus-queue.py --collection <url>      (reads the collection's mod ids, see below)
  ./nexus-queue.py --from-tsv wishlist-small.tsv --out-name queue-small
        (no API calls: rows already carry mod/file/size/sha256, e.g. from wishlist-plan.py)
  ./nexus-queue.py --mods-file ids.txt --cache-dir wishlist-cache
        (reuse cached metadata; only uncached ids are fetched, so a rebuild is free)
"""
import argparse
import html
import json
import os
import re
import sys
import time
import urllib.request

KEYFILE = os.path.expanduser("~/.config/nvf/nexus-api-key")
GAME = "newvegas"
BASE = "https://api.nexusmods.com/v1"
MOD_URL = "https://www.nexusmods.com/newvegas/mods/{}?tab=files&file_id={}"


def key():
    try:
        return open(KEYFILE).read().strip()
    except OSError:
        sys.exit(f"no API key at {KEYFILE} — run save-nexus-key.sh first")


def api(path):
    req = urllib.request.Request(f"{BASE}/{path}", headers={"apikey": key(), "User-Agent": "NVForever-tooling/1.0"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def sha256_of(f):
    m = re.search(r"/file/([0-9a-f]{64})", f.get("external_virus_scan_url") or "")
    return m.group(1) if m else ""


def newest(files):
    """Newest MAIN-category file. `newest_main` in wishlist-fetch.py must agree with this."""
    mains = [f for f in files if (f.get("category_name") or "").upper() == "MAIN"]
    if mains:
        withsize = [f for f in mains if f.get("size_in_bytes")]
        pool = withsize or mains
    else:
        pool = [f for f in files if f.get("is_primary")] or files
    return max(pool, key=lambda f: f.get("uploaded_timestamp") or 0)


def size_of(f):
    """Nexus omits size_in_bytes on continuous-release uploads; size_kb is the fallback."""
    if f.get("size_in_bytes"):
        return int(f["size_in_bytes"])
    if f.get("size_kb"):
        return int(f["size_kb"]) * 1024
    return 0


def note_for(info, f, size):
    notes = []
    if info.get("contains_adult_content"):
        notes.append("adult")
    if not size:
        notes.append("size-unknown")
    return ";".join(notes)


def cached(cache_dir, mid):
    """Metadata for one mod from the cache, fetching and storing it only when missing."""
    path = os.path.join(cache_dir, f"{mid}.json")
    if os.path.exists(path):
        try:
            rec = json.load(open(path))
            if rec.get("mod") and ("files" in rec or "files_error" in rec or "error" in rec):
                return rec
        except (OSError, ValueError):
            pass
    rec = {"mod_id": mid}
    try:
        rec["mod"] = api(f"games/{GAME}/mods/{mid}.json")
    except Exception as e:  # noqa: BLE001
        rec["error"] = str(e)
    try:
        rec["files"] = api(f"games/{GAME}/mods/{mid}/files.json")
    except Exception as e:  # noqa: BLE001
        rec["files_error"] = str(e)
    os.makedirs(cache_dir, exist_ok=True)
    with open(path + ".tmp", "w") as fh:
        json.dump(rec, fh, indent=1, sort_keys=True)
    os.replace(path + ".tmp", path)
    time.sleep(0.3)
    return rec


def rows_from_tsv(path):
    rows = []
    with open(path) as fh:
        header = fh.readline().rstrip("\n").split("\t")
        for line in fh:
            vals = line.rstrip("\n").split("\t")
            if len(vals) < 7:
                continue
            r = dict(zip(header, vals))
            rows.append({
                "mod_id": int(r["mod_id"]),
                "mod": r.get("mod") or r["mod_id"],
                "version": r.get("version", ""),
                "file_id": r.get("file_id", ""),
                "file": r.get("file", ""),
                "size": int(r.get("size") or 0),
                "sha256": r.get("sha256", ""),
                "note": r.get("note", ""),
            })
    return rows


def write_queue(outdir, basename, rows, heading):
    os.makedirs(outdir, exist_ok=True)
    tsv = os.path.join(outdir, f"{basename}.tsv")
    with open(tsv, "w") as fh:
        fh.write("mod_id\tmod\tversion\tfile_id\tfile\tsize\tsha256\tnote\n")
        for r in rows:
            fh.write(f"{r['mod_id']}\t{r['mod']}\t{r['version']}\t{r['file_id']}\t{r['file']}\t"
                     f"{r['size']}\t{r['sha256']}\t{r.get('note', '')}\n")

    page = os.path.join(outdir, f"{basename}.html")
    total = sum(r["size"] for r in rows)
    with open(page, "w") as fh:
        fh.write("<!doctype html><meta charset=utf-8><title>NVForever download queue</title>\n")
        fh.write("<style>body{font:14px -apple-system,sans-serif;margin:2em;max-width:1100px}"
                 "tr:nth-child(even){background:#f6f6f6}td,th{padding:4px 8px;text-align:left}"
                 "td.s{text-align:right}a{color:#0645ad}.warn{color:#a33}</style>\n")
        fh.write(f"<h2>{len(rows)} files, {total/1e6:.1f} MB — {html.escape(heading)}</h2>\n")
        fh.write("<p>Open each link, press Manual Download, save into <code>~/Downloads/nvmods</code>. "
                 "Only files saved there are installed (and deleted) by <code>watch-inbox.sh</code>.</p>\n")
        fh.write("<table><tr><th>#</th><th>mod</th><th>version</th><th>file</th><th>size</th>"
                 "<th>note</th><th>open</th></tr>\n")
        for i, r in enumerate(rows, 1):
            mb = f"{r['size']/1e6:.1f} MB" if r["size"] else "?"
            note = html.escape(r.get("note", ""))
            if "adult" in note:
                note = f"<span class=warn>{note}</span>"
            fh.write(f"<tr><td>{i}</td><td>{html.escape(r['mod'])}</td>"
                     f"<td>{html.escape(str(r['version']))}</td>"
                     f"<td>{html.escape(r['file'])}</td><td class=s>{mb}</td><td>{note}</td>"
                     f"<td><a href='{MOD_URL.format(r['mod_id'], r['file_id'])}'>download</a></td></tr>\n")
        fh.write("</table>\n")
    return tsv, page, total


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--mods", help="comma-separated mod ids")
    ap.add_argument("--mods-file", help="one mod id per line")
    ap.add_argument("--collection", help="collection URL (mod ids are read from the page)")
    ap.add_argument("--out", default=".", help="where queue.tsv / queue.html go")
    ap.add_argument("--out-name", default="queue", help="basename for the .tsv/.html pair")
    ap.add_argument("--from-tsv", help="build the queue from an existing row TSV (no API calls)")
    ap.add_argument("--cache-dir", help="cache mod metadata here and reuse it on later runs")
    ap.add_argument("--min-size", type=int, default=0, help="drop rows smaller than this")
    ap.add_argument("--max-size", type=int, default=0, help="drop rows larger than this")
    ap.add_argument("--heading", default="open each link, press Manual Download")
    a = ap.parse_args()

    if a.from_tsv:
        rows = rows_from_tsv(a.from_tsv)
    else:
        ids = []
        if a.mods:
            ids += [int(x) for x in a.mods.replace(" ", "").split(",") if x]
        if a.mods_file:
            ids += [int(l.strip()) for l in open(a.mods_file) if l.strip().isdigit()]
        if a.collection:
            # A collection page embeds its revision JSON; the mod ids are `modId` fields in it.
            page = urllib.request.urlopen(urllib.request.Request(a.collection, headers={"User-Agent": "Mozilla/5.0"}), timeout=30).read().decode("utf-8", "replace")
            found = re.findall(r'"modId"\s*:\s*(\d+)', page) or re.findall(r'"mod_id"\s*:\s*(\d+)', page)
            ids += [int(x) for x in dict.fromkeys(found)]
            if not ids:
                sys.exit("no mod ids found in that collection page (is it public?)")
        ids = list(dict.fromkeys(ids))
        if not ids:
            ap.error("give --mods, --mods-file, --collection or --from-tsv")

        rows = []
        for i, mid in enumerate(ids, 1):
            rec = cached(a.cache_dir, mid) if a.cache_dir else None
            if rec is None:
                try:
                    rec = {"mod": api(f"games/{GAME}/mods/{mid}.json")}
                    time.sleep(0.2)  # be polite to the API
                    rec["files"] = api(f"games/{GAME}/mods/{mid}/files.json")
                    time.sleep(0.2)
                except Exception as e:  # noqa: BLE001
                    print(f"  {mid}: {e}", file=sys.stderr)
                    continue
            if rec.get("error") or not rec.get("mod"):
                print(f"  {mid}: {rec.get('error') or 'no mod record'}", file=sys.stderr)
                continue
            info = rec["mod"]
            files = (rec.get("files") or {}).get("files") or []
            if not files:
                print(f"  {mid}: no files ({rec.get('files_error', 'empty list')})", file=sys.stderr)
                continue
            f = newest(files)
            size = size_of(f)
            rows.append({
                "mod_id": mid,
                "mod": info.get("name") or f.get("name") or str(mid),
                "version": f.get("mod_version") or f.get("version") or "",
                "file_id": f.get("file_id"),
                "file": f.get("file_name") or "",
                "size": size,
                "sha256": sha256_of(f),
                "note": note_for(info, f, size),
            })
            print(f"  {i}/{len(ids)} {mid} {rows[-1]['mod'][:44]}", file=sys.stderr)

    if a.min_size:
        rows = [r for r in rows if r["size"] >= a.min_size]
    if a.max_size:
        rows = [r for r in rows if r["size"] <= a.max_size]
    rows.sort(key=lambda r: -r["size"])

    tsv, page, total = write_queue(a.out, a.out_name, rows, a.heading)
    print(f"\n{len(rows)} files, {total/1e6:.1f} MB -> {page} and {tsv}")
    missing = [r for r in rows if not r["sha256"]]
    if missing:
        print(f"note: {len(missing)} file(s) carry no SHA-256; they are verified by size only", file=sys.stderr)


if __name__ == "__main__":
    main()
