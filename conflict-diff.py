#!/usr/bin/env python3
"""conflict-diff.py — is a mod-vs-mod record collision REAL, or just a re-declaration?

`conflicts.tsv` says which records more than one plugin defines and who wins (last plugin in
the load order). That is not the same as "one mod's work is being thrown away". Many overrides
are records a mod re-saves identically to its master (xEdit calls them "identical to master",
ITM); the winner's copy says exactly what vanilla says, so nothing is lost. Others are real: the
loser changes a subrecord the winner leaves at the vanilla value, so that change is silently
discarded by the engine.

This tool answers the question from the data: for every mod-vs-mod row, decode the record from
vanilla and from every mod that defines it, then compare the `subrecords` arrays per signature
(`sig` -> canonical JSON value):

  BENIGN     the loser's record equals vanilla, or carries no subrecords
  REAL       the loser differs from vanilla in a subrecord the winner leaves as vanilla
             (that change is lost)
  AMBIGUOUS  both differ from vanilla in the same subrecords (a merge decision is needed; if
             their values are identical nothing is actually lost — reported as "same-change")
  UNKNOWN    decode failure, no vanilla record to compare against, or a plugin that could not
             be found on disk

FormIDs are file-local. Each plugin's own master list (`fnvtool esm header`) maps the load
order's numbering into that plugin's numbering: a record whose load-order high byte names
master M is `(index_of_M_in_this_plugin << 24) | low24` inside this plugin, and the plugin's
own records use `len(masters)`.

usage: conflict-diff.py [conflicts.tsv] [--data DIR] [--mods DIR] [--plugins-file FILE]
                        [--schema DIR] [--out conflict-diff.tsv] [--jobs N] [--verbose]
                        [--explain FORMID]

Changed-sig notation — the markers on each sig the loser changes:
  (none)  a change only the loser makes: the winner's copy is vanilla, so this data is LOST
  *       the winner changes this sig too (contested; the loser's value still loses)
  =       the winner changes it to exactly the loser's value (nothing lost)
  ~       the difference is list order only (same values, different order: XCLR reuse)
  ?       the subrecord did not decode on one side and was compared as raw bytes

FormID values inside subrecords are normalised to load-order numbering before comparison,
otherwise two plugins that name the same record through different master lists would look
different (a cell's XCLR region list, an INFO's TCLT, an emittance's LTMP...).
"""
import json
import os
import subprocess
import sys
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
FNVTOOL = os.path.join(HERE, "fnvtool")

BASE_MASTERS = ["FalloutNV.esm", "DeadMoney.esm", "HonestHearts.esm", "OldWorldBlues.esm",
                "LonesomeRoad.esm", "GunRunnersArsenal.esm", "ClassicPack.esm",
                "MercenaryPack.esm", "TribalPack.esm", "CaravanPack.esm"]
BASE = {n.lower() for n in BASE_MASTERS}


def run_json(argv):
    out = subprocess.run(argv, capture_output=True, text=True)
    if out.returncode != 0:
        return None, (out.stderr or out.stdout).strip()[:300]
    try:
        return json.loads(out.stdout), None
    except json.JSONDecodeError as e:
        return None, f"bad json: {e}"


class LoadOrder:
    """The same order nvf-env.sh builds: base masters present in Data, then plugins.txt."""

    def __init__(self, data, mods, plugins_file):
        self.paths = {}          # lower name -> absolute path
        self.order = []          # lower names, masters first
        for n in BASE_MASTERS:
            p = os.path.join(data, n)
            if os.path.exists(p):
                self.order.append(n.lower())
                self.paths[n.lower()] = p
        if os.path.isdir(mods):
            found = []
            for root, dirs, files in os.walk(mods):
                depth = root[len(mods):].count(os.sep)
                if depth >= 2:
                    dirs[:] = []
                    continue
                for f in files:
                    if f.lower().endswith((".esp", ".esm")):
                        found.append(os.path.join(root, f))
            for p in sorted(found):
                self.paths.setdefault(os.path.basename(p).lower(), p)
        if os.path.exists(plugins_file):
            for line in open(plugins_file, encoding="utf-8", errors="replace"):
                line = line.strip()
                if not line.startswith("*"):
                    continue
                n = line[1:].strip().lower()
                if not n or n in self.order:
                    continue
                if os.path.exists(os.path.join(data, n)) or n in self.paths:
                    self.order.append(n)
        self.index = {n: i for i, n in enumerate(self.order)}

    def path(self, name):
        return self.paths.get(name.lower())

    def name_at(self, idx):
        return self.order[idx] if 0 <= idx < len(self.order) else None

    def is_base(self, name):
        return name.lower() in BASE


class Decoder:
    def __init__(self, schema, jobs):
        self.schema = schema
        self.jobs = jobs
        self.cache = {}
        self.headers = {}
        self.failures = Counter()
        self.bad_status = Counter()

    def header(self, path):
        if path not in self.headers:
            js, err = run_json([FNVTOOL, "esm", "header", path])
            self.headers[path] = (js, err)
        return self.headers[path]

    def masters(self, path):
        js, err = self.header(path)
        if js is None:
            raise RuntimeError(err or "header failed")
        return [str(m) for m in (js.get("masters") or [])]

    def record(self, path, formid):
        key = (path, formid)
        if key in self.cache:
            return self.cache[key]
        js, err = run_json([FNVTOOL, "esm", "decode", "--schema", self.schema,
                            "--formid", f"0x{formid:08X}", path])
        if js is None:
            self.cache[key] = (None, err)
            self.failures[os.path.basename(path)] += 1
            return self.cache[key]
        recs = js.get("records") or []
        if not recs:
            self.cache[key] = (None, "no such record")
            return self.cache[key]
        rec = recs[0]
        for s in rec.get("subrecords") or []:
            if s.get("status") != "ok":
                self.bad_status[f"{s.get('sig')}:{s.get('status')}"] += 1
        self.cache[key] = (rec, None)
        return self.cache[key]

    def prefetch(self, requests):
        need = sorted({r for r in requests if r not in self.cache})
        if not need:
            return
        with ThreadPoolExecutor(max_workers=self.jobs) as pool:
            list(pool.map(lambda r: self.record(*r), need))


def remap_formids(val, table):
    """Rewrite file-local FormID strings into load-order numbering (table: local high -> global)."""
    if isinstance(val, str):
        if len(val) == 10 and val[:2].lower() == "0x":
            try:
                v = int(val, 16)
            except ValueError:
                return val
            hi = v >> 24
            if hi in table:
                return f"0x{((table[hi] << 24) | (v & 0xFFFFFF)):08X}"
        return val
    if isinstance(val, list):
        return [remap_formids(v, table) for v in val]
    if isinstance(val, dict):
        return {k: remap_formids(v, table) for k, v in val.items()}
    return val


def canon(rec, table):
    """sig -> list of canonical JSON strings, order preserved; plus the set of undecoded sigs."""
    d = defaultdict(list)
    failed = set()
    for s in rec.get("subrecords") or []:
        sig = s.get("sig") or "????"
        if s.get("status") != "ok":
            failed.add(sig)
            val = {"__status__": s.get("status"), "__raw__": s.get("raw")}
        else:
            val = remap_formids(s.get("value"), table)
        d[sig].append(json.dumps(val, sort_keys=True, separators=(",", ":")))
    return dict(d), failed


def diff_sigs(a, b):
    return {sig for sig in set(a) | set(b) if a.get(sig) != b.get(sig)}


def order_only(lv, vv):
    """True when the two canonical value lists hold the same data in a different order."""
    if lv is None or vv is None or lv == vv:
        return False
    if sorted(lv) == sorted(vv):
        return True                          # several subrecords of one sig, reordered
    if len(lv) == 1 and len(vv) == 1:        # one subrecord holding a list (XCLR, TCLT, ...)
        try:
            a, b = json.loads(lv[0]), json.loads(vv[0])
        except (ValueError, TypeError):
            return False
        if isinstance(a, list) and isinstance(b, list):
            key = lambda v: json.dumps(v, sort_keys=True)
            return sorted(map(key, a)) == sorted(map(key, b))
    return False


def marks_for(sig, lmap, wmap, vmap, failed, W):
    lv, wv, vv = lmap.get(sig), wmap.get(sig), vmap.get(sig)
    out = ""
    if lv is not None and lv == wv and sig in W:
        out += "="                           # both made the same change
    elif sig in W:
        out += "*"                           # both changed it, differently
    if order_only(lv, vv):
        out += "~"
    if sig in failed:
        out += "?"
    return out


def classify(loser, winner, vanilla, failed, tables):
    lmap, _ = canon(loser, tables["loser"])
    wmap, _ = canon(winner, tables["winner"])
    vmap, _ = canon(vanilla, tables["vanilla"])
    if not lmap:
        return "BENIGN", "", []
    L = diff_sigs(lmap, vmap)
    W = diff_sigs(wmap, vmap)
    if not L:
        return "BENIGN", "", []
    cls = "REAL" if (L - W) else ("AMBIGUOUS" if W else "REAL")
    sigs = []
    lost = []
    for sig in sorted(L):
        mk = marks_for(sig, lmap, wmap, vmap, failed, W)
        if sig in L - W:
            lost.append((sig, mk))
        sigs.append(sig + mk)
    return cls, ",".join(sigs), lost


def main(argv):
    tsv = os.path.join(HERE, "conflicts.tsv")
    data = os.environ.get("NVF_DATA") or os.path.expanduser(
        "~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data")
    home = os.path.expanduser("~/Library/Application Support/NVForever")
    mods = os.environ.get("NVF_MODS_DIR") or os.path.join(home, "mods")
    plugins_file = os.environ.get("NVF_PLUGINS_FILE") or os.path.join(home, "plugins.txt")
    out_path = os.path.join(HERE, "conflict-diff.tsv")
    schema = os.path.join(HERE, "schemas", "fnv")
    jobs = 8
    verbose = False
    explain = None

    args = list(argv)
    i = 0
    while i < len(args):
        a = args[i]
        if a in ("--data", "--mods", "--plugins-file", "--schema", "--out", "--jobs", "--explain"):
            if i + 1 >= len(args):
                print(f"{a} needs a value", file=sys.stderr)
                return 2
            v = args[i + 1]
            if a == "--data":
                data = v
            elif a == "--mods":
                mods = v
            elif a == "--plugins-file":
                plugins_file = v
            elif a == "--schema":
                schema = v
            elif a == "--out":
                out_path = v
            elif a == "--explain":
                explain = v
            else:
                jobs = int(v)
            i += 2
        elif a == "--verbose":
            verbose = True
            i += 1
        elif a in ("-h", "--help"):
            print(__doc__)
            return 0
        elif a.startswith("-"):
            print(f"unknown option {a}", file=sys.stderr)
            return 2
        else:
            tsv = a
            i += 1

    lo = LoadOrder(data, mods, plugins_file)
    dec = Decoder(schema, jobs)

    rows = []
    with open(tsv) as fh:
        header = fh.readline().rstrip("\n").split("\t")
        for line in fh:
            p = line.rstrip("\n").split("\t")
            if len(p) >= 6 and p[3] == "mod-vs-mod":
                rows.append(dict(zip(header, p)))

    unresolved = set()
    orders = {}                       # lower name -> master list, or None

    def masters_of(name):
        n = name.lower()
        if n in orders:
            return orders[n]
        p = lo.path(n)
        if p is None:
            orders[n] = None
            unresolved.add(name)
            return None
        try:
            orders[n] = dec.masters(p)
        except RuntimeError:
            orders[n] = None
            unresolved.add(name)
        return orders[n]

    def local_id(name, high, low):
        """The FormID of a global record inside `name`'s own numbering, or None."""
        ms = masters_of(name)
        if ms is None:
            return None
        if lo.index.get(name.lower()) == high:
            return (len(ms) << 24) | low          # the plugin's own records
        hname = lo.name_at(high)
        if hname is None:
            return None
        lows = [m.lower() for m in ms]
        if hname in lows:
            return (lows.index(hname) << 24) | low
        return None

    remaps = {}

    def remap_table(name):
        n = name.lower()
        if n in remaps:
            return remaps[n]
        ms = masters_of(name)
        if ms is None:
            remaps[n] = None
            return None
        t = {}
        for j, m in enumerate(ms):
            gi = lo.index.get(m.lower())
            if gi is not None:
                t[j] = gi
        own = lo.index.get(n)
        if own is not None:
            t[len(ms)] = own            # the plugin's own records
        remaps[n] = t
        return t

    # ---- plan every decode -------------------------------------------------
    plan = []      # dicts: row, loser, fid, lfid, wfid, tag
    work = []
    vanilla_fid = {}
    for r in rows:
        fid = int(r["formid"], 16)
        high, low = fid >> 24, fid & 0xFFFFFF
        owners = r["owners"].split(",")
        winner = r["winner"]
        home = lo.name_at(high)
        wid = local_id(winner, high, low)
        wp = lo.path(winner)
        if wid is not None:
            work.append((wp, wid))
        if home and lo.is_base(home):
            bp = lo.path(home)
            bm = masters_of(home)
            if bm is not None:
                vid = (len(bm) << 24) | low
                vanilla_fid[r["formid"]] = (bp, vid)
                work.append((bp, vid))
            else:
                vanilla_fid[r["formid"]] = None
        else:
            vanilla_fid[r["formid"]] = None
        for name in owners:
            if name.lower() == winner.lower() or lo.is_base(name):
                continue                    # vanilla is the baseline, not a loser
            lid = local_id(name, high, low)
            lp = lo.path(name)
            if lid is None or lp is None or wid is None or wp is None:
                tag = "plugin-not-found" if (lp is None or wp is None) else "no-local-id"
                plan.append(dict(row=r, loser=name, lfid=None, wfid=None, tag=tag))
                continue
            work.append((lp, lid))
            plan.append(dict(row=r, loser=name, lfid=lid, wfid=wid, lp=lp, tag=None))

    dec.prefetch(work)

    if explain:
        for p in plan:
            r = p["row"]
            if r["formid"].lower() != explain.lower() or p["tag"]:
                continue
            v = vanilla_fid.get(r["formid"])
            print(f"\n== {r['formid']} {r['type']} {r.get('edid') or ''}")
            print(f"   winner: {r['winner']}   loser: {p['loser']}")
            tables = {"loser": remap_table(p["loser"]),
                      "winner": remap_table(r["winner"]),
                      "vanilla": remap_table(os.path.basename(v[0])) if v else {}}
            vrec = dec.record(*v)[0] if v else None
            lrec = dec.record(p["lp"], p["lfid"])[0]
            wrec = dec.record(lo.path(r["winner"]), p["wfid"])[0]
            maps = {}
            for k, rec in (("vanilla", vrec), ("loser", lrec), ("winner", wrec)):
                maps[k] = canon(rec, tables.get(k) or {})[0] if rec else {}
            for sig in sorted(set().union(*[set(m) for m in maps.values()])):
                vals = [f"{k}={json.dumps(maps[k].get(sig))[:90]}" for k in maps]
                same = len({json.dumps(maps[k].get(sig)) for k in maps}) == 1
                print(f"   {sig:4s} {'same ' if same else 'DIFF '} " + "  ".join(vals))
        return 0

    # ---- classify ----------------------------------------------------------
    out = []
    reasons = Counter()
    for p in plan:
        r, loser = p["row"], p["loser"]
        if p["tag"]:
            out.append((r, loser, "UNKNOWN", p["tag"], []))
            reasons[p["tag"]] += 1
            continue
        v = vanilla_fid.get(r["formid"])
        if v is None:
            note = "no-vanilla"
            fid = int(r["formid"], 16)
            high, low = fid >> 24, fid & 0xFFFFFF
            owners = r["owners"].split(",")
            owners.sort(key=lambda o: lo.index.get(o.lower(), 1 << 30))
            origin = owners[0]
            oid = local_id(origin, high, low)
            orec = dec.record(lo.path(origin), oid)[0] if (lo.path(origin) and oid is not None) else None
            lrec2 = dec.record(p["lp"], p["lfid"])[0]
            if orec is not None and lrec2 is not None:
                omap = canon(orec, remap_table(origin) or {})[0]
                ldiff = diff_sigs(canon(lrec2, remap_table(loser) or {})[0], omap)
                wrec2 = dec.record(lo.path(r["winner"]), p["wfid"])[0]
                wdiff = diff_sigs(canon(wrec2, remap_table(r["winner"]) or {})[0], omap) if wrec2 else None
                def d(x):
                    return "identical" if x == set() else ",".join(sorted(x)) if x is not None else "?"
                note = (f"no-vanilla; origin={origin}; "
                        f"loser-vs-origin={'same' if loser == origin else d(ldiff)}; "
                        f"winner-vs-origin={'same' if r['winner'] == origin else d(wdiff)}")
            out.append((r, loser, "UNKNOWN", note, []))
            reasons["no-vanilla"] += 1
            continue
        vrec, verr = dec.record(*v)
        if vrec is None:
            out.append((r, loser, "UNKNOWN", "vanilla-decode-failed", []))
            reasons["vanilla-decode-failed"] += 1
            continue
        lrec, lerr = dec.record(p["lp"], p["lfid"])
        if lrec is None:
            out.append((r, loser, "UNKNOWN", "loser-decode-failed", []))
            reasons["loser-decode-failed"] += 1
            continue
        wpath = lo.path(r["winner"])
        wrec, werr = dec.record(wpath, p["wfid"])
        if wrec is None:
            out.append((r, loser, "UNKNOWN", "winner-decode-failed", []))
            reasons["winner-decode-failed"] += 1
            continue
        failed = canon(lrec, {})[1] | canon(wrec, {})[1]
        tables = {"loser": remap_table(loser), "winner": remap_table(r["winner"]),
                  "vanilla": remap_table(os.path.basename(v[0]))}
        if None in tables.values():
            out.append((r, loser, "UNKNOWN", "no-remap-table", []))
            reasons["no-remap-table"] += 1
            continue
        cls, sigs, lost = classify(lrec, wrec, vrec, failed, tables)
        out.append((r, loser, cls, sigs, lost))

    rank = {"REAL": 0, "AMBIGUOUS": 1, "UNKNOWN": 2, "BENIGN": 3}
    out.sort(key=lambda o: (rank.get(o[2], 9), o[0]["type"], int(o[0]["formid"], 16),
                            o[1].lower()))

    with open(out_path, "w") as fh:
        fh.write("formid\ttype\tedid\twinner\tloser\tclass\tchanged_sigs\n")
        for (r, loser, cls, sigs, lost) in out:
            fh.write("\t".join([r["formid"], r["type"], r.get("edid") or "",
                                r["winner"], loser, cls, sigs]) + "\n")

    # ---- summary -----------------------------------------------------------
    by_class = Counter(o[2] for o in out)
    rec_class = {}
    for (r, loser, cls, sigs, lost) in out:
        prev = rec_class.get(r["formid"])
        rec_class[r["formid"]] = cls if prev is None or rank[cls] < rank[prev] else prev

    def bucket(o):
        """REAL / AMBIGUOUS split by what is actually lost, as in CONFLICTS.md."""
        cls, sigs = o[2], o[3]
        base = {"BENIGN": "benign", "UNKNOWN": "unknown"}.get(cls)
        if base:
            return base
        hard = [p for p in sigs.split(",")
                if p and "~" not in p[4:] and "=" not in p[4:]]
        if not hard:
            return "order-only" if cls == "REAL" else "same-change"
        if {p[:4] for p in hard} == {"OFST"}:
            return "ofst"
        return "real-substantive" if cls == "REAL" else "ambiguous-substantive"

    def records_of(name):
        return {o[0]["formid"] for o in out if bucket(o) == name}

    per_loser = defaultdict(Counter)
    for o in out:
        per_loser[o[1]][bucket(o)] += 1

    print(f"{len(rows)} mod-vs-mod records -> {len(out)} mod winner/loser pairs")
    print(f"records by class: {dict(Counter(rec_class.values()).most_common())}")
    print(f"pairs by class:   {dict(by_class.most_common())}")
    if reasons:
        print(f"unknown reasons:  {dict(reasons.most_common())}")
    if dec.bad_status:
        print(f"subrecords that failed to decode: {dict(dec.bad_status.most_common(8))}")
    print("\nwhat is actually lost:")
    for b in ("benign", "order-only", "same-change", "ofst", "real-substantive",
              "ambiguous-substantive", "unknown"):
        n = sum(1 for o in out if bucket(o) == b)
        print(f"  {b:22s} {n:4d} pairs  {len(records_of(b)):4d} records")

    print("\nmods that lose the most (pairs: real / order+same / OFST / unclassified):")
    for name, c in sorted(per_loser.items(),
                          key=lambda kv: (-kv[1]["real-substantive"] - kv[1]["ambiguous-substantive"],
                                          -kv[1]["ofst"], -sum(kv[1].values()))):
        ordersame = c["order-only"] + c["same-change"]
        print(f"  {name:42s} {c['real-substantive'] + c['ambiguous-substantive']:3d} / "
              f"{ordersame:3d} / {c['ofst']:3d} / {c['unknown']:3d}")

    print("\ntop REAL conflicts:")
    for (r, loser, cls, sigs, lost) in out:
        if cls == "REAL":
            print(f"  {r['formid']} {r['type']:5s} {(r.get('edid') or '-')[:30]:30s} "
                  f"{loser} -> {r['winner']}: {sigs}")
    if verbose:
        print("\nall pairs:")
        for (r, loser, cls, sigs, lost) in out:
            print(f"  {r['formid']} {r['type']:5s} {cls:9s} {(r.get('edid') or '-')[:24]:24s} "
                  f"{loser} -> {r['winner']}: {sigs}")
    if unresolved:
        print(f"\nplugins named in the tsv but not found on disk: "
              f"{', '.join(sorted(unresolved))}")
    print(f"\nwritten: {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
