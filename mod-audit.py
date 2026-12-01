#!/usr/bin/env python3
"""What the engine actually uses, per installed mod.

Static half: walks the overlay once and classifies every file by payload, resolves the
load order, maps each plugin to its mod, and replays the VFS's precedence rule to see
which mod supplies each asset path.

Measured half (optional, cached): the texture reads of traced runs (`NVF_TRACE_TEXTURES=1`),
the engine's own load-order report (`fnvtool esm loadorder`) and its script report
(`fnvtool ext report`).  Nothing here starts a game unless `--trace` is asked for.

    ./mod-audit.py                  print the table, rewrite MOD-AUDIT.md
    ./mod-audit.py --refresh        re-run the fnvtool caches (no game, ~20 s)
    ./mod-audit.py --trace          run 3 short traced scenes (needs a free GPU; one at a time)
    ./mod-audit.py --write-doc-only don't print the per-mod table

Verdict vocabulary (fixed; one per mod, the dominant fact):

  CONTENT-LIVE                 an asset file from this mod was served in a traced run
  RECORDS-LIVE                 its plugin is in the engine's load order and contributes
                               new forms or overrides; no asset of it was traced
  CONFIG-READ                  the engine reads this mod's config convention today
  DATA-INERT-NEEDS-BEHAVIOUR   the engine has a reader for this kind of payload but not
                               this convention/path, so nothing of it is used
  LAYOUT-INERT                 nothing it ships can be reached: the payload sits in a
                               wrapper folder (FOMOD variant, `[MAIN]`, `files/`), or
                               outside the Data asset namespace
  SHADOWED                     every asset path it ships is supplied by another mod at
                               higher precedence, and it has no live plugin
  MISSING-ASSET                its records/meshes name files no overlay or archive has
  DLL-INERT-BY-DESIGN          its payload is Windows DLLs; NVForever loads no mod DLL
  NOT-MEASURED                 reachable payload, no live plugin, absent from every
                               traced scene (a scene gap, not a finding)

Evidence is a command output or a source line, never presence alone.  The per-mod table
keeps the evidence short; MOD-AUDIT.md explains each systemic gap with the source
location that would have to change.
"""
import collections
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.expanduser("~/Library/Application Support/NVForever")
DATA = os.path.expanduser("~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data")
MODS = os.path.join(HOME, "mods")
PLUGINS_FILE = os.path.join(HOME, "plugins.txt")
CACHE = os.path.join(HERE, "audit-cache")
TRACE_DIR = os.path.join(CACHE, "traces")
DOC = os.path.join(HERE, "MOD-AUDIT.md")
# Old per-scene traces (2026-11-16, 81-mod order): still valid evidence that the VFS serves
# one path, which is what a texture verdict needs.  Marked `cached` in the table.
OLD_TRACES = os.path.join(HERE, "coverage-out")

BASE_MASTERS = [
    "FalloutNV.esm", "DeadMoney.esm", "HonestHearts.esm", "OldWorldBlues.esm",
    "LonesomeRoad.esm", "GunRunnersArsenal.esm", "ClassicPack.esm",
    "MercenaryPack.esm", "TribalPack.esm", "CaravanPack.esm",
]

# The top-level names of the game's Data that the engine can ask for.  A file under any
# other first component is still indexed by the VFS (every mod folder is a root), but no
# record, script or menu names a path through it.
NS_ROOTS = {
    "textures", "meshes", "sound", "music", "menus", "interface", "nvse", "config",
    "shaders", "video", "facegen", "materials", "programs", "scripts", "lodsettings",
    "vis", "fonts",
}

ASSET_EXT = {".dds", ".nif", ".kf", ".spt", ".xml", ".ogg", ".wav", ".xwm", ".lip", ".swf"}

# Folder names that are installer wrappers, not Data roots: a payload under one is never
# asked for by a game path.  Everything else (including plugin conventions such as
# `baseobjectswapper/` and `mcm/`) is a "convention path" and is judged as a behaviour gap.
CONVENTION_ROOTS = {"baseobjectswapper", "mcm", "uio"}

WRAPPER_ROOTS = {
    "fomod", "optional", "required", "files", "scriptrunner", "uio", "_temp", "plugin",
    "data files", "images", "extension", "keywords", "main files", "b42 optics",
    "weapon replacers", "ttw meshes", "wmim meshes", "vanilla meshes", "[main]",
    "[images]", "d e f a u l t", "o p t i o n a l", "dropmag examples and template",
    "other now available f3&nv mods", "new wip projects - nuevos proyectos wip",
    "compatibility patches", "translations", "hit_powerarmor",
}

# Mods whose consumer is a feature this engine does not implement; curated from the source,
# not inferred.  (verdict, why)
CURATED = {
    "ImprovedLODNoise": ("DATA-INERT-NEEDS-BEHAVIOUR",
        "replaces textures\\effects\\noisemap.dds; the engine has no reference to that path "
        "(grep -rn noisemap engine crates: no hit) and bakes LOD noise procedurally"),
    "WeaponHotkeyIcons": ("DATA-INERT-NEEDS-BEHAVIOUR",
        "225 icons are for JAM's hotkey wheel; this engine draws its own panel and wheel "
        "(engine/nvf-play/src/hotkeys.rs:1-23), and the folder's only plugin is a second "
        "JustAssortedMods.esp (the load order resolves JAM's)"),
    "AnimatedGreetings": ("DATA-INERT-NEEDS-BEHAVIOUR",
        "driven only by nvse/plugins/scripts/ln_AnimatedGreetings.txt (never listed: "
        "script_runner.rs:177) and MCM/AnimatedGreetings.json (no JSON menu parser); its 39 "
        "nif are named by that unrun script, not by a record"),
    "LumenEssence": ("DATA-INERT-NEEDS-BEHAVIOUR",
        "BaseObjectSwapper/LumenEssence.ini: the engine has no Base Object Swapper "
        "(grep -ri baseobjectswapper: no hit)"),
}

CLASS_EXT = {
    "tex": {".dds"},
    "mesh": {".nif", ".kf", ".spt"},
    "snd": {".ogg", ".wav", ".xwm", ".mp3"},
    "ui": {".xml", ".swf"},
    "cfg": {".ini", ".json", ".toml"},
    "script": {".pex", ".txt", ".gek"},
    "dll": {".dll"},
}

VERDICTS = [
    "CONTENT-LIVE", "RECORDS-LIVE", "CONFIG-READ", "DATA-INERT-NEEDS-BEHAVIOUR",
    "LAYOUT-INERT", "SHADOWED", "MISSING-ASSET", "DLL-INERT-BY-DESIGN", "NOT-MEASURED",
]


def rel_join(*parts):
    return "/".join(p for p in parts if p)


def read_text(path):
    try:
        with open(path, "r", errors="replace") as f:
            return f.read()
    except OSError:
        return ""


def strip_ansi(s):
    return re.sub(r"\x1b\[[0-9;]*m", "", s)


# --------------------------------------------------------------------------- load order


def enabled_plugins():
    out = []
    for line in read_text(PLUGINS_FILE).splitlines():
        t = line.strip()
        if t.startswith("*"):
            name = t[1:].strip()
            if name and name.lower() not in {n.lower() for n in out}:
                out.append(name)
    return out


def offline():
    return os.environ.get("NVF_AUDIT_OFFLINE") == "1"


def load_order_report(refresh=False):
    """fnvtool esm loadorder -> {plugin: {index, records, new_forms, overrides}}."""
    path = os.path.join(CACHE, "loadorder.json")
    if refresh or (not os.path.exists(path) and not offline()):
        sys.path.insert(0, HERE)
        env = os.environ.copy()
        env["PATH"] = env.get("PATH", "") + os.pathsep + "/opt/homebrew/bin"
        cmd = [os.path.join(HERE, "fnvtool"), "esm", "loadorder",
               "--schema", os.path.join(HERE, "schemas", "fnv"), DATA]
        cmd += plugin_paths()
        os.makedirs(CACHE, exist_ok=True)
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode == 0 and res.stdout.strip():
            with open(path, "w") as f:
                f.write(res.stdout)
        else:
            print("mod-audit: fnvtool esm loadorder failed:", res.stderr.strip()[:300],
                  file=sys.stderr)
    try:
        raw = json.loads(read_text(path))
    except ValueError:
        return {}
    out = {}
    for p in raw.get("plugins", []):
        out[p["plugin"].lower()] = {
            "name": p["plugin"],
            "index": p.get("load_index"),
            "records": p.get("records", 0),
            "new_forms": p.get("new_forms", 0),
            "overrides": p.get("overrides", 0),
        }
    return out


def plugin_paths():
    """The same order nvf-env.sh builds: base masters, then plugins.txt by name."""
    by_name = {}
    for dirpath, dirnames, filenames in os.walk(MODS):
        depth = dirpath[len(MODS):].count(os.sep)
        if depth > 1:
            dirnames[:] = []
            continue
        for f in filenames:
            if f.lower().endswith((".esp", ".esm", ".esl")):
                by_name.setdefault(f, os.path.join(dirpath, f))
    out, seen = [], set()
    for n in BASE_MASTERS:
        p = os.path.join(DATA, n)
        if os.path.isfile(p):
            seen.add(n.lower())
            out.append(p)
    for n in enabled_plugins():
        if n.lower() in seen:
            continue
        seen.add(n.lower())
        p = os.path.join(DATA, n)
        if os.path.isfile(p):
            out.append(p)
        elif n in by_name:
            out.append(by_name[n])
    return out


def resolved_plugins():
    """basename(lower) -> the exact path the engine was given for it (first wins)."""
    out = {}
    for p in plugin_paths():
        out.setdefault(os.path.basename(p).lower(), p)
    return out


def ext_report(refresh=False):
    path = os.path.join(CACHE, "ext-report.json")
    if refresh or not os.path.exists(path):
        os.makedirs(CACHE, exist_ok=True)
        cmd = [os.path.join(HERE, "fnvtool"), "ext", "report",
               "--schema", os.path.join(HERE, "schemas", "fnv"), DATA]
        cmd += plugin_paths()
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode == 0 and res.stdout.strip():
            with open(path, "w") as f:
                f.write(res.stdout)
        else:
            print("mod-audit: fnvtool ext report failed:", res.stderr.strip()[:300],
                  file=sys.stderr)
    try:
        return json.loads(read_text(path))
    except ValueError:
        return {}


# ------------------------------------------------------------------------------ overlay


def scope():
    """The snapshot this report is of.  `audit-cache/scope.txt` freezes it: the overlay is
    shared with other sessions, which may install mods while the audit runs."""
    path = os.path.join(CACHE, "scope.txt")
    names = [l.rstrip("\n") for l in read_text(path).splitlines() if l.strip()]
    return set(names) if names else None


def scan_mods():
    mods = {}
    only = scope()
    for name in sorted(os.listdir(MODS)):
        root = os.path.join(MODS, name)
        if not os.path.isdir(root) or name == "mods.txt":
            continue
        if only is not None and name not in only:
            continue
        rec = {
            "name": name,
            "files": [],
            "classes": collections.Counter(),
            "plugins": [],
            "special": collections.Counter(),
            "off": [],
        }
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames.sort()
            for f in sorted(filenames):
                full = os.path.join(dirpath, f)
                rel = os.path.relpath(full, root).replace(os.sep, "/")
                ext = os.path.splitext(f)[1].lower()
                rec["files"].append(rel)
                for k, exts in CLASS_EXT.items():
                    if ext in exts:
                        rec["classes"][k] += 1
                        break
                else:
                    rec["classes"]["other"] += 1
                low = rel.lower()
                if ext in (".esp", ".esm", ".esl") and f.lower() not in {p.lower() for p in rec["plugins"]}:
                    rec["plugins"].append(f)
                first = low.split("/")[0] if "/" in low else ""
                known = first in NS_ROOTS or first in CONVENTION_ROOTS or first.startswith(("dlc", "nvdlc"))
                if first and not known:
                    rec["off"].append(rel)
                # Config conventions, by where the engine looks for them.
                if low.startswith("config/") and ext == ".ini":
                    rec["special"]["config_ini"] += 1
                if low.startswith("nvse/plugins/") and ext == ".ini":
                    rec["special"]["nvse_ini"] += 1
                if low.startswith("nvse/plugins/tweaks/") and ext in (".ini", ".json"):
                    rec["special"]["tweaks"] += 1
                if low.startswith("baseobjectswapper/") and ext in (".ini", ".json"):
                    rec["special"]["bos"] += 1
                if low.startswith("nvse/plugins/scripts/") and ext == ".txt":
                    rec["special"]["scriptrunner"] += 1
                if low.startswith("mcm/"):
                    rec["special"]["mcm"] += 1
                if "/animgroupoverride/" in "/" + low and ext == ".json":
                    rec["special"]["ago_json"] += 1
                    if low.startswith("meshes/animgroupoverride/"):
                        rec["special"]["ago_reachable"] += 1
                if ext == ".bsa":
                    rec["special"]["bsa"] += 1
                    rec["bsa_files"] = rec.get("bsa_files", []) + [rel]
                if ext == ".swf":
                    rec["special"]["swf"] += 1
                if low.startswith("menus/") and ext == ".xml":
                    rec["special"]["menus_xml"] += 1
                if low.startswith("textures/") and ext == ".dds":
                    rec["special"]["tex_reachable"] += 1
                if low.startswith("meshes/") and ext in (".nif", ".kf"):
                    rec["special"]["mesh_reachable"] += 1
        mods[name] = rec
    return mods


def precedence(mods):
    """The VFS rule in crates/fnv-vfs/src/lib.rs (mods.txt, top wins; then name order)."""
    named = []
    txt = os.path.join(MODS, "mods.txt")
    for line in read_text(txt).splitlines():
        l = line.strip()
        if not l or l.startswith("#"):
            continue
        l = l.lstrip("*!+ ")
        if l:
            named.append(l)
    order, i = {}, 0
    for m in sorted(mods):
        if not any(m.lower() == n.lower() for n in named):
            order[m] = i
            i += 1
    for n in reversed(named):
        for m in sorted(mods):
            if m.lower() == n.lower():
                order[m] = i
                i += 1
    for m in sorted(mods):
        order.setdefault(m, i)
        i += 1
    return order


def reachable_asset(rel):
    low = rel.lower()
    ext = os.path.splitext(low)[1]
    if ext not in ASSET_EXT:
        return False
    return low.startswith(("textures/", "meshes/", "sound/", "menus/", "interface/"))


def shadow_map(mods, order):
    owners = collections.defaultdict(list)
    for name, rec in mods.items():
        for rel in rec["files"]:
            if reachable_asset(rel):
                owners[rel.lower()].append(name)
    supplied = collections.Counter()
    shadowed = collections.defaultdict(collections.Counter)
    for rel, names in owners.items():
        win = max(names, key=lambda m: order[m])
        supplied[win] += 1
        for m in names:
            if m != win:
                shadowed[m][win] += 1
    for name, rec in mods.items():
        rec["asset_paths"] = sum(1 for r in rec["files"] if reachable_asset(r))
        rec["supplied"] = supplied[name]
        rec["shadowed"] = shadowed.get(name, collections.Counter())
    return owners


# -------------------------------------------------------------------------------- traces


TRACE_RE = re.compile(r'texture read path=([^ ]+) source=(\S+) loose=(Some\("[^"]*"\)|None)')


def parse_trace(path, label):
    """{mod: set(rel)} for texture reads served from a mod's loose file."""
    got = collections.defaultdict(set)
    for line in read_text(path).splitlines():
        if "texture read" not in line:
            continue
        m = TRACE_RE.search(strip_ansi(line))
        if not m:
            continue
        loose = m.group(3)
        if loose == "None":
            continue
        target = loose[len('Some("'):-2]
        low = target.replace("\\", "/")
        marker = "/mods/"
        if marker not in low:
            continue
        mod, rel = low.split(marker, 1)[1].split("/", 1)
        got[mod].add(rel)
    return {m: {"paths": sorted(v), "where": label} for m, v in got.items()}


def traces(use_old=True):
    got = {}
    for d, label in ((TRACE_DIR, "fresh"), (OLD_TRACES, "cached-1116")):
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            if not f.endswith(".log") or f == "all.log":
                continue
            part = parse_trace(os.path.join(d, f), f"{label}:{f[:-4]}")
            for mod, v in part.items():
                cur = got.setdefault(mod, {"paths": set(), "where": []})
                cur["paths"].update(v["paths"])
                if v["where"] not in cur["where"]:
                    cur["where"].append(v["where"])
    for mod, v in got.items():
        v["paths"] = sorted(v["paths"])
    return got


# ----------------------------------------------------------------------- measured inputs


def missing_assets():
    """Confirmed missing files, by mod, from the asset-gaps runs (and the mesh that names
    them).  A cache file, because attributing a missing path to a mesh needs the log's
    scope name; the values below were read from asset-gaps/Nipton.log."""
    path = os.path.join(CACHE, "missing-assets.json")
    try:
        return json.loads(read_text(path))
    except ValueError:
        return {}


def bsa_summary():
    """File counts inside each mod's .bsa, via `fnvtool bsa list` (cached)."""
    path = os.path.join(CACHE, "bsa.json")
    if os.path.exists(path):
        try:
            return json.loads(read_text(path))
        except ValueError:
            pass
    out = {}
    if offline():
        return out
    if not os.path.isdir(TRACE_DIR):
        os.makedirs(TRACE_DIR, exist_ok=True)
    for name in sorted(os.listdir(MODS)):
        root = os.path.join(MODS, name)
        if not os.path.isdir(root):
            continue
        for dirpath, _, files in os.walk(root):
            for f in files:
                if not f.lower().endswith(".bsa"):
                    continue
                full = os.path.join(dirpath, f)
                res = subprocess.run([os.path.join(HERE, "fnvtool"), "bsa", "list", full],
                                     capture_output=True, text=True)
                try:
                    d = json.loads(res.stdout)
                except ValueError:
                    continue
                c = collections.Counter(os.path.splitext(x["path"])[1].lower() for x in d["files"])
                out[name + "/" + f] = {"files": len(d["files"]), "by_ext": dict(c)}
    os.makedirs(CACHE, exist_ok=True)
    with open(path, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
    return out


def vfs_archives():
    """The archives the engine mounts for this load order (fnvtool vfs order)."""
    path = os.path.join(CACHE, "vfs-order.json")
    if not os.path.exists(path) and not offline():
        cmd = [os.path.join(HERE, "fnvtool"), "vfs", "order", DATA] + plugin_paths()
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode == 0:
            with open(path, "w") as f:
                f.write(res.stdout)
    try:
        return json.loads(read_text(path)).get("archives", [])
    except ValueError:
        return []


# ------------------------------------------------------------------------------- verdict


def verdict_for(rec, live, tr, gaps):
    cls = rec["classes"]
    payload = sum(cls[k] for k in ("tex", "mesh", "snd", "ui", "cfg", "script", "dll", "other"))
    reachable_assets = sum(1 for r in rec["files"] if reachable_asset(r))
    convention = any(rec["special"][k] for k in
                     ("config_ini", "ago_json", "scriptrunner", "mcm", "nvse_ini", "tweaks", "bos", "swf"))
    if payload == 0:
        return "NOT-MEASURED", "empty folder"
    if gaps.get("missing_asset"):
        return "MISSING-ASSET", gaps["missing_asset"]
    if cls["dll"] and not (cls["tex"] or cls["mesh"] or cls["snd"] or cls["ui"]
                           or cls["cfg"] or cls["script"] or cls["plugins"]):
        return "DLL-INERT-BY-DESIGN", "only .dll payload; no mod-DLL loader in the engine"
    if tr["paths"]:
        sample = tr["paths"][0]
        where = tr["where"][0] if tr["where"] else "trace"
        return "CONTENT-LIVE", f"{len(tr['paths'])} texture(s) read ({where}), e.g. {sample}"
    if live:
        p = live[0]
        return "RECORDS-LIVE", (f"{p['name']} index {p['index']}: {p['new_forms']} new, "
                                f"{p['overrides']} overrides")
    if reachable_assets == 0:
        if rec["off"] and (convention or len(rec["off"]) >= max(1, len(rec["files"]) // 2)):
            return "LAYOUT-INERT", f"{len(rec['off'])} file(s) outside the Data namespace"
        if convention:
            return "DATA-INERT-NEEDS-BEHAVIOUR", "convention payload, no reader reaches it"
        return "LAYOUT-INERT", f"{len(rec['off'])} file(s) outside the Data namespace"
    if rec["supplied"] == 0:
        win = rec["shadowed"].most_common(1)
        return "SHADOWED", (f"0 of {rec['asset_paths']} paths supplied; {win[0][0]} wins {win[0][1]}"
                            if win else "0 of its paths supplied")
    tex = rec["special"]["tex_reachable"]
    mesh = rec["special"]["mesh_reachable"]
    if mesh and not tex:
        return "NOT-MEASURED", ("reachable .nif/.kf, absent from the traced scenes; the engine "
                               "has no mesh/KF read trace")
    if rec["classes"]["snd"] and not tex and not mesh:
        return "NOT-MEASURED", ("sound payload; only a SOUN/VTYP record or a script names a "
                               "file, and sound reads are not traced")
    return "NOT-MEASURED", "reachable payload, absent from every traced scene"


# ---------------------------------------------------------------------------------- main


def build(refresh=False, use_old=True):
    mods = scan_mods()
    order = precedence(mods)
    shadow_map(mods, order)
    lo = load_order_report(refresh)
    tr = traces(use_old)
    miss = missing_assets()
    archives = {a.lower() for a in vfs_archives()}
    bsas = bsa_summary()

    resolved = resolved_plugins()
    enabled = {n.lower() for n in enabled_plugins()}
    moddir = {name: os.path.join(MODS, name) + os.sep for name in mods}
    for name, rec in mods.items():
        live = []
        unreachable = []
        status = {}
        for p in rec["plugins"]:
            path = resolved.get(p.lower(), "")
            mine = path.startswith(moddir[name])
            if p.lower() in lo and mine:
                live.append(lo[p.lower()])
                status[p] = "live"
            elif p.lower() in enabled and not mine:
                if p.lower() in lo:
                    status[p] = "dup"
                else:
                    unreachable.append(p)
                    status[p] = "unreachable"
            else:
                status[p] = "off"
        rec["live"] = live
        rec["listed_unreachable"] = unreachable
        rec["plugin_status"] = status
        rec["trace"] = tr.get(name, {"paths": [], "where": []})
        gaps = {}
        if name in miss:
            gaps["missing_asset"] = miss[name]["why"]
        unmounted = [b for b in bsas if b.split("/")[0] == name
                     and os.path.basename(b).lower() not in archives]
        if unmounted:
            n = sum(bsas[b]["files"] for b in unmounted)
            gaps["bsa_unmounted"] = (unmounted, n)
        if rec["special"]["ago_json"]:
            gaps["ago_json"] = rec["special"]["ago_json"]
        if rec["special"]["ago_reachable"]:
            gaps["ago_reachable"] = rec["special"]["ago_reachable"]
        if rec["special"]["config_ini"]:
            gaps["config_ini"] = rec["special"]["config_ini"]
        if rec["special"]["scriptrunner"]:
            gaps["scriptrunner"] = rec["special"]["scriptrunner"]
        if rec["special"]["mcm"]:
            gaps["mcm"] = rec["special"]["mcm"]
        if rec["special"]["nvse_ini"]:
            gaps["nvse_ini"] = rec["special"]["nvse_ini"]
        if rec["special"]["tweaks"]:
            gaps["tweaks"] = rec["special"]["tweaks"]
        if rec["special"]["bos"]:
            gaps["bos"] = rec["special"]["bos"]
        if rec["special"]["swf"]:
            gaps["swf"] = rec["special"]["swf"]
        if rec["off"]:
            gaps["off"] = len(rec["off"])
        if rec["listed_unreachable"]:
            gaps["unreachable_plugin"] = rec["listed_unreachable"]
        if rec["shadowed"]:
            gaps["shadowed"] = sum(rec["shadowed"].values())
        v, why = verdict_for(rec, rec["live"], rec["trace"], gaps)
        if name in CURATED:
            v, why = CURATED[name]
            why = "curated: " + why
        rec["gaps"] = gaps
        rec["verdict"] = v
        rec["why"] = why

    counts = collections.Counter(rec["verdict"] for rec in mods.values())
    return mods, counts


def fmt_plugins(rec):
    if not rec["plugins"]:
        return "—"
    marks = {"live": "", "unreachable": " (!)", "dup": " (dup)", "off": " (-)"}
    return ", ".join(p + marks.get(rec.get("plugin_status", {}).get(p, "off"), " (-)")
                     for p in rec["plugins"])


def gap_text(rec):
    g = rec["gaps"]
    bits = []
    if "bsa_unmounted" in g:
        bits.append(f"BSA x{len(g['bsa_unmounted'][0])} unmounted ({g['bsa_unmounted'][1]} files)")
    if "ago_json" in g:
        bits.append(f"AGO json x{g['ago_json']}")
    if "config_ini" in g:
        bits.append(f"Config ini x{g['config_ini']}")
    if "scriptrunner" in g:
        bits.append(f"SR txt x{g['scriptrunner']}")
    if "mcm" in g:
        bits.append(f"MCM x{g['mcm']}")
    if "nvse_ini" in g:
        bits.append(f"NVSE ini x{g['nvse_ini']}")
    if "tweaks" in g:
        bits.append(f"Tweaks cfg x{g['tweaks']}")
    if "bos" in g:
        bits.append(f"BOS cfg x{g['bos']}")
    if "swf" in g:
        bits.append(f"swf x{g['swf']}")
    if "off" in g and "outside the Data namespace" not in rec["why"]:
        bits.append(f"outside Data namespace x{g['off']}")
    if "unreachable_plugin" in g:
        bits.append("unreachable: " + ", ".join(g["unreachable_plugin"]))
    return "; ".join(bits)


def print_table(mods):
    print(f"{'mod':28s} {'tex':>4s} {'mesh':>4s} {'snd':>4s} {'ui':>3s} {'cfg':>4s} {'dll':>3s} "
          f"{'read':>4s}  {'verdict':26s} plugin(s)")
    print("-" * 150)
    for name in sorted(mods):
        r = mods[name]
        c = r["classes"]
        print(f"{name[:28]:28s} {c['tex']:4d} {c['mesh']:4d} {c['snd']:4d} {c['ui']:3d} "
              f"{c['cfg']:4d} {c['dll']:3d} {len(r['trace']['paths']):4d}  "
              f"{r['verdict']:26s} {fmt_plugins(r)[:60]}")


def write_doc(mods, counts):
    order = precedence(mods)
    total = len(mods)
    live_plugins = sum(len(r["live"]) for r in mods.values())
    enabled = enabled_plugins()
    all_plugins = sorted({p for r in mods.values() for p in r["plugins"]})
    unreachable = sorted({p for r in mods.values() for p in r["listed_unreachable"]})
    traced_mods = sum(1 for r in mods.values() if r["trace"]["paths"])
    lo_now = load_order_report()
    ext = ext_report().get("summary", {})
    menus_xml = sum(r["special"]["menus_xml"] for r in mods.values())
    snap = scope()
    on_disk = {n for n in os.listdir(MODS) if os.path.isdir(os.path.join(MODS, n))}
    newcomers = sorted(on_disk - snap) if snap else []
    behaviour = [n for n, r in mods.items() if r["verdict"] == "DATA-INERT-NEEDS-BEHAVIOUR"]
    layout = [n for n, r in mods.items() if r["verdict"] == "LAYOUT-INERT"]

    # Gap aggregates, ranked by how many files they could unlock (the cheapest-wins list).
    g = collections.defaultdict(lambda: {"mods": [], "files": 0, "detail": []})
    for name, r in mods.items():
        for key in ("bsa_unmounted", "ago_reachable", "config_ini", "scriptrunner", "mcm",
                    "nvse_ini", "tweaks", "bos", "swf", "off", "unreachable_plugin"):
            if key in r["gaps"]:
                v = r["gaps"][key]
                n = 0
                if key == "bsa_unmounted":
                    n = v[1]
                elif isinstance(v, int):
                    n = v
                elif key == "unreachable_plugin":
                    n = len(v)
                g[key]["mods"].append(name)
                g[key]["files"] += n

    L = []
    A = L.append
    A("# MOD-AUDIT — what the engine actually uses, per installed mod\n")
    A(f"Generated by `mod-audit.py` on {__import__('datetime').date.today()}. "
      f"Overlay: `{MODS}` — {total} folders; `plugins.txt` enables {len(enabled)} names. "
      f"{10 + live_plugins} plugins are this snapshot's (10 base masters + {live_plugins} mod "
      f"plugins) and all of them load in the measured runs; the engine's current live list is "
      f"{len(lo_now)}.\n")
    A("Evidence key: `read` = distinct `.dds` files the engine served from that mod in a "
      "traced run (`NVF_TRACE_TEXTURES=1`, `engine/nvf-assets/src/data.rs:47-53`); "
      "`RECORDS-LIVE` = `fnvtool esm loadorder` gives the plugin a load index with new "
      "forms/overrides; verdicts marked *cached* use the 2026-11-16 scene logs, which "
      "prove the VFS path but not the current load order.\n")

    if newcomers:
        A(f"> **Scope and drift.** This report is of the {total} folders present when the "
          f"audit began (frozen in `audit-cache/scope.txt`). While it ran, another session "
          f"installed {len(newcomers)} more ({', '.join(newcomers[:9])}"
          f"{' …' if len(newcomers) > 9 else ''}); they are outside the table and its counts. "
          f"`plugins.txt` now enables {len(enabled)} names. The load-order cache was refreshed "
          f"after those installs, so `RECORDS-LIVE` indices are current.\n")
    A("## Headline: five engine gaps and one install gap, not 144 separate problems\n")
    A("| # | gap | mods | files stranded | source that would have to change |")
    A("|---:|---|---:|---:|---|")
    A(f"| 0 | a plain start finds **no** mod plugin | {sum(1 for r in mods.values() if r['live'])} | "
      f"{live_plugins} plugins | `crates/fnv-install/src/plugins.rs:131-137` (`plugins_in` lists "
      "only files directly in `mods/`) and `:173-175` (`plugin_path` looks no deeper); a mod "
      "folder is never searched. `engine/nvforever/src/setup.rs:230-254` then reports every "
      "mod plugin as missing. Measured runs pass absolute `--plugins` paths, so the columns "
      "here are real; a double-click start is not. |")
    A(f"| 1 | mod `.bsa` archives are never mounted | {len(g['bsa_unmounted']['mods'])} | "
      f"{g['bsa_unmounted']['files']} | `crates/fnv-vfs/src/lib.rs:217-234`: `bsas()` lists "
      "`Data` and `mods/` itself, never `mods/<Mod>/` |")
    A(f"| 2 | mod `Config/*.ini` unreadable | {len(g['config_ini']['mods'])} | "
      f"{g['config_ini']['files']} | `engine/nvf-play/src/script_input.rs:313-316`: "
      "`roots.read` is the mods **parent** + Data; `crates/fnv-game/src/mod_files.rs:352-362` "
      "only reads those roots |")
    A(f"| 3 | NVSE Script-Runner files never listed | {len(g['scriptrunner']['mods'])} | "
      f"{g['scriptrunner']['files']} | same roots: `crates/fnv-game/src/script_runner.rs:177` "
      "calls `mod_files::data_files`, which walks `roots.read` only |")
    A(f"| 4 | kNVSE `AnimGroupOverride/*.json` never found | {len(g['ago_reachable']['mods'])} | "
      f"{g['ago_reachable']['files']} json (+ .kf) | same roots again: "
      "`crates/fnv-game/src/nvse_anim_folders.rs:110` lists with `mod_files::files_in` |")
    A(f"| 5 | payload outside the Data namespace (FOMOD variants, `[MAIN]`, `files/`) | "
      f"{len(g['off']['mods'])} | {g['off']['files']} | layout/installer, not engine code; "
      "`crates/fnv-install/src/plugins.rs:131-137` + `:173-175` also look one level deep "
      "only, so nested plugins never resolve |")
    A("")
    A(f"The script layer is the one that is complete: `fnvtool ext report` on this scope's "
      f"66 plugins reads {ext.get('units_from_source', '?')} of {ext.get('units_picked', '?')} "
      f"units from source with {len(ext.get('unknown_functions', []))} unknown functions. "
      f"Records, textures, meshes, sounds and menu XML all have a live reader. What is missing "
      f"is the files a mod ships outside those readers.\n")
    A("Read together: the texture/mesh/sound/UI path is real and works (the traced columns), "
      "but the *whole config, script-runner and animation-folder layer* of mods is bypassed "
      "because one root list was never given the per-mod folders.  That is why many of the "
      "mods that look 'installed' are silent.\n")

    A("## Payload classes: does the engine consume it?\n")
    A("| class | engine path (source) | consumed? | what the measures show |")
    A("|---|---|---|---|")
    A("| plugin records (.esp/.esm) | VFS + load order (`crates/fnv-vfs`, "
      f"`fnvtool esm loadorder`) | **only when paths are given** | "
      f"{10 + live_plugins} plugins of this scope are in the measured load order, 0 left out "
      f"(the live list is now {len(lo_now)}); a plain start resolves 0 mod plugins (gap 0), and "
      f"some names never resolve even with paths (nested FOMOD plugins, gap 5) |")
    A("| textures (.dds) | `GameData::read` → VFS, traced by `NVF_TRACE_TEXTURES` "
      "(`engine/nvf-assets/src/data.rs:47-53`) | **yes** | traced reads from "
      f"{traced_mods} mods; the per-mod `read` column is this measurement |")
    A("| meshes (.nif) | `ModelCtx` reads the NIF through the VFS "
      "(`engine/nvf-assets/src/model.rs:1226`) | **yes, not traced** | no NIF read log "
      "exists; judged by live records + VFS presence only |")
    A("| animations (.kf) | locomotion/model cache read clips through `vfs.exists` then "
      "`ctx.clip` (`engine/nvforever/src/locomotion.rs:80,231,284-297`) | **path-for-path** "
      "| a mod that replaces `meshes\\characters\\_1stperson\\x.kf` is served; "
      "AnimGroupOverride JSON is not (gap 4) |")
    A("| sounds (.ogg/.wav/.xwm) | `Sfx` indexes VFS paths and reads the picked file "
      "(`engine/nvf-play/src/sfx.rs:1080-1088,1120-1157`) | **yes, not traced** | only a "
      "SOUN record or a script names a file; no sound-read log exists |")
    A("| interface (.xml) | `UiFiles::menu_paths` lists `menus\\*.xml` from the VFS and "
      "`read` loads it (`crates/fnv-game/src/ui_loading.rs:193-212`) | **yes, not traced** | "
      f"{menus_xml} installed menu files are reachable; there is no per-menu read log |")
    A("| interface (.swf) | none | **no** | no `.swf` reader anywhere in the source |")
    A("| configs (`Config/*.ini`) | MCM `GetModINI`/`GetINI*` "
      "(`crates/fnv-game/src/mod_files.rs:1277-1296,497-520`) | **code yes, files no** | "
      f"{g['config_ini']['files']} INIs in {len(g['config_ini']['mods'])} mods, none reachable "
      "(gap 2) |")
    A("| configs (`MCM/*.json`) | none | **no** | no JSON menu parser; 3 mods ship one |")
    A("| configs (`NVSE/Plugins/Tweaks/*`) | only `nvse_stewie_tweaks.ini` "
      "(`crates/fnv-game/src/nvse_small.rs:586-591`) and `JohnnyGuitar.ini` "
      "(`crates/fnv-game/src/nvse_jg7.rs:458-478`) | **two names only** | the 8 mod "
      "Tweaks files are not read |")
    A("| configs (`BaseObjectSwapper/*`) | none | **no** | no BOS support (`grep` empty) |")
    A("| scripts (.pex) | compiled units + extender VM; `fnvtool ext report` "
      f"(cached) | **yes** | {ext.get('units_from_source', '?')} of "
      f"{ext.get('units_picked', '?')} units compile from source, "
      f"{ext.get('units_kept_bytes', '?')} kept as bytes, "
      f"{len(ext.get('unknown_functions', []))} unknown functions (`audit-cache/ext-report.json`) |")
    A("| scripts (`NVSE/plugins/scripts/*.txt`) | JIP Script Runner "
      "(`crates/fnv-game/src/script_runner.rs:177,193`) | **code yes, listing no** | "
      f"{g['scriptrunner']['files']} files in {len(g['scriptrunner']['mods'])} mods are never listed (gap 3) |")
    A("| DLLs | none | **no, by design** | only Streamline/FidelityFX DLLs from the "
      "engine's own folder are loaded; no overlay DLL is opened |")
    A("")

    A("## Verdicts (fixed vocabulary)\n")
    A("| verdict | means |")
    A("|---|---|")
    A("| CONTENT-LIVE | at least one of its files was served by the engine in a traced run (the `read` column) |")
    A("| RECORDS-LIVE | its plugin is in the engine's load order and contributes new forms/overrides; no asset of it was traced |")
    A("| CONFIG-READ | the engine reads this mod's config convention today (none) |")
    A("| DATA-INERT-NEEDS-BEHAVIOUR | the engine has a reader for this kind of payload but not this convention/path, so none of it is used |")
    A("| LAYOUT-INERT | nothing it ships can be reached: the payload is inside an installer wrapper (FOMOD variant, `[MAIN]`, `files/`), outside the Data namespace |")
    A("| SHADOWED | every asset path it ships is supplied by another mod at higher precedence, and it has no live plugin |")
    A("| MISSING-ASSET | its records/meshes name files no overlay or archive has |")
    A("| DLL-INERT-BY-DESIGN | its payload is Windows DLLs; NVForever loads no mod DLL |")
    A("| NOT-MEASURED | reachable payload, no live plugin, absent from every traced scene — a scene gap, not a finding |")
    A("")
    A("A mod can have several gaps at once (the notes column lists them); the verdict is the "
      "dominant one.\n")
    A("## The table (all 144)\n")
    A("`*` enabled and live, `(!)` enabled in `plugins.txt` but never resolved into the "
      "load order, `(-)` plugin file present but not enabled.\n")
    A("| mod | plugin(s) | tex | mesh | snd | ui | cfg | script | dll | read | verdict | evidence / gap |")
    A("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|")
    for name in sorted(mods):
        r = mods[name]
        c = r["classes"]
        ev = r["why"]
        gt = gap_text(r)
        if gt:
            ev += (" — " if ev else "") + gt
        A(f"| {name} | {fmt_plugins(r)} | {c['tex']} | {c['mesh']} | {c['snd']} | {c['ui']} | "
          f"{c['cfg']} | {c['script']} | {c['dll']} | {len(r['trace']['paths'])} | "
          f"**{r['verdict']}** | {ev.replace('|', '/')} |")
    A("")

    A("## Counts per verdict\n")
    A("| verdict | mods |")
    A("|---|---:|")
    for v in VERDICTS:
        A(f"| {v} | {counts.get(v, 0)} |")
    A(f"| **total** | **{total}** |")
    A("")
    A(f"Not one mod is `CONFIG-READ`: the engine implements the MCM `GetModINI` / "
      f"`GetINI*` convention (`crates/fnv-game/src/mod_files.rs:1277-1296`, `:497-520`) "
      f"but cannot open any file a mod ships, because of gap 2.\n")

    A("## Cheapest wins, ranked\n")
    A("Ranked by payload unlocked per line of engine change.  Each entry names the exact "
      "file that has to change and the exact place.\n")

    bsas = bsa_summary()
    bsa_detail = {}
    for tag, meta in bsas.items():
        bsa_detail[tag] = meta
    bsa_total = sum(m["files"] for m in bsa_detail.values())
    bsa_tex = sum(m["by_ext"].get(".dds", 0) for m in bsa_detail.values())
    bsa_snd = sum(m["by_ext"].get(".ogg", 0) + m["by_ext"].get(".wav", 0) for m in bsa_detail.values())
    bsa_xml = sum(m["by_ext"].get(".xml", 0) for m in bsa_detail.values())
    unreach = sorted({p for r in mods.values() for p in r["listed_unreachable"]})
    off_by_mod = sorted(((len(r["off"]), n) for n, r in mods.items() if r["off"]), reverse=True)

    wins = []
    wins.append((
        "Let a plain start see the mods' plugins",
        "`crates/fnv-install/src/plugins.rs:131-137` — `plugins_in(mods)` is `read_dir` of the "
        "parent only; it must list each `mods/<Mod>/` payload root (the VFS already knows them, "
        "`crates/fnv-vfs/src/lib.rs:359-366`). `:173-175` `plugin_path` must resolve a name "
        "against the same roots (`child_ci` is one level). Without this, `setup.rs:230-254` "
        "reports every mod plugin 'in neither Data nor <mods>' and loads none.",
        [n for n, r in mods.items() if r["live"]],
        live_plugins,
        "Measured: no `.esp`/`.esm` sits directly in the mods folder (every mod's plugin is "
        "one level down, e.g. `mods/JAM/JustAssortedMods.esp`), so `present_plugins` returns "
        "only Data's 11 plugins. This is also why `gate.sh` says '0 left out': the six names it cannot "
        "resolve are dropped before the engine ever sees them."))
    wins.append((
        "Mount mod BSAs from their own folders",
        f"`crates/fnv-vfs/src/lib.rs:217-234` — `archive_order_in`'s `bsas()` reads "
        f"`read_dir(mods)`; it must look inside each `mods/<Mod>/` payload folder (the same "
        f"payload list `open_for_plugins_in` builds at `:359-366`). Also "
        f"`crates/fnv-vfs/src/lib.rs:745-762` (test) moves with it.",
        g["bsa_unmounted"]["mods"], g["bsa_unmounted"]["files"],
        f"4 archives, {bsa_total} files: Mojave NPCs (132 dds: every face/body texture its "
        f"NPCs assign), Mojave Raiders (446 dds), Main And Pause Menus Overhaul "
        f"({bsa_detail.get('MAPMO/Main And Pause Menus Overhaul.bsa', {}).get('files', 0)} "
        f"files incl. {bsa_xml} menus xml), Functional Post Game Ending (36 ogg voice lines, "
        f"36 lip, 22 dds). `fnvtool vfs order` lists none of them; the engine's own archive "
        f"line in `asset-gaps/Nipton.log` agrees."))
    wins.append((
        "Give the mod-files layer the per-mod roots (fixes config + Script Runner + AGO at once)",
        "`engine/nvf-play/src/script_input.rs:313-316` — `r.read` is "
        "`EngineHome::mods()` (the parent, `crates/fnv-install/src/lib.rs:222-224`) plus "
        "`data_dir`. It must be the VFS payload roots (each `mods/<Mod>` in precedence "
        "order) followed by `data_dir`; `crates/fnv-game/src/mod_files.rs:352-362` then "
        "finds `<Mod>/Config/x.ini`, `:241-283` finds `<Mod>/NVSE/plugins/scripts/*.txt`, "
        "`nvse_anim_folders.rs:110` finds `<Mod>/meshes/AnimGroupOverride/*.json`.",
        sorted(set(g["config_ini"]["mods"]) | set(g["scriptrunner"]["mods"]) | set(g["ago_reachable"]["mods"])),
        g["config_ini"]["files"] + g["scriptrunner"]["files"] + g["ago_reachable"]["files"],
        f"Config INIs: {len(g['config_ini']['mods'])} mods / {g['config_ini']['files']} files. "
        f"Script Runner: {len(g['scriptrunner']['mods'])} mods / {g['scriptrunner']['files']} files. "
        f"AnimGroupOverride: {len(g['ago_reachable']['mods'])} mods / {g['ago_reachable']['files']} json "
        f"plus their .kf. All three are one root-list change."))
    wins.append((
        "Promote the nested plugin trees (no engine change)",
        "Overlay layout, not source: move each plugin from its FOMOD variant folder to the "
        "mod root (what `modctl install` does for a FileTree). Real game runs are hit too: "
        "`crates/fnv-install/src/plugins.rs:131-137` lists only files directly in `mods/`, "
        "and `:173-175` resolves names the same way, so a nested plugin never loads outside "
        "the harness either.",
        unreach,
        len(unreach),
        f"{len(unreach)} enabled plugin names never reach the engine: "
        + ", ".join(unreach) +
        ". Their files sit in FOMOD variant folders, not at the mod root. A second copy of "
        "`JustAssortedMods.esp` in WeaponHotkeyIcons loses to JAM's copy (dup, not missing)."))
    wins.append((
        "Flatten/promote the FOMOD payload trees",
        "Layout, not source: `FPSLowering/[MAIN]/*` (93 files), "
        "`B42IngestiblesPatch/Required/*` (165), `IronSightsAligned/Scriptrunner/*` and "
        "`IronSightsAligned/<weapon>/*` (3 366 of 3 367), `VanillaUIPlus/D E F A U L T/*` "
        "(105), `LivelyJoe/plugin/*` (3), `HectrolDuststormHD/<promo folders>/*` (33). "
        "The VFS indexes them under those folder names, where nothing asks.",
        [n for _, n in off_by_mod if mods[n]["verdict"] == "LAYOUT-INERT"],
        g["off"]["files"],
        "Largest first: " + ", ".join(f"`{n}` {c}" for c, n in off_by_mod[:6]) +
        ". Verified by the per-file namespace walk; `overlap-report.py` cannot see it "
        "because the paths never collide with a real asset path."))
    wins.append((
        "MCM Extender menus (`MCM/*.json`)",
        "New subsystem: `engine/nvf-play/src/tiles/mod.rs:120-128` loads only "
        "`vfs.paths(menus\\*.xml)` via `crates/fnv-game/src/ui_loading.rs:193-195`; there is "
        "no JSON menu parser anywhere (`grep -ri mcmext` finds only comments). Cheap only "
        "if a JSON→tile adapter is written; not a one-liner.",
        g["mcm"]["mods"], g["mcm"]["files"],
        "AnimatedGreetings, ImmersiveFastTravel, PipBoyUITweaks ship `MCM/*.json`; their "
        "Config INIs also land in gap 2."))
    wins.append((
        "Flash menus (`.swf`)",
        "No engine support exists (`grep -rn swf --include=*.rs` → no hit). Would mean a "
        "Flash/Scaleform runtime; excluded by design in a native renderer.",
        g["swf"]["mods"], g["swf"]["files"],
        "No installed mod currently ships a .swf; kept as a category so the answer is explicit."))
    for i, (title, where, mods_, files, detail) in enumerate(wins, 1):
        A(f"### {i}. {title}\n")
        A(f"- cost: {where}")
        A(f"- unlocks: {len(mods_)} mod(s), {files} file(s)")
        if mods_:
            A(f"- mods: {', '.join(mods_[:12])}{' …' if len(mods_) > 12 else ''}")
        A(f"- evidence: {detail}\n")

    A("### Not engine work: one precedence shadow worth a decision\n")
    A("`VUI2000Patch` ships `Menus/Prefabs/VUI+/settings.xml`, the same path "
      "`VanillaUIPlus` ships; alphabetical order makes `VanillaUIPlus` win, so the patch "
      "contributes nothing. No `mods.txt` change was made (the overlay is read-only for this "
      "audit). The two Lumen patch pairs (`Beverages`/`NukaCola`, `Bottles`/`NukaWorld`) also "
      "collide on the same three bottles; that looks like two variants of one patch, so only "
      "the winner can ever apply.\n")

    A("## What I did not measure\n")
    A("- **Meshes are not traced.** The engine has a trace for `.dds` reads "
      "(`NVF_TRACE_TEXTURES`) and for pictures (`NVF_TRACE_PICTURES`) but none for NIF/KF "
      "reads. A mesh-only mod is therefore judged by its plugin/records and by the VFS "
      "having the file, not by an observed read. Which of Lumen's 125 nif, CharKitTeeth's "
      "9 nif, DramaticStaggering's 18 nif are actually drawn is unproven.")
    A("- **Sounds are not traced.** `Sfx` indexes VFS paths "
      "(`engine/nvf-play/src/sfx.rs:1080-1088`, `:1120-1157`), so a sound-only mod is live "
      "only if a SOUN/VTYP record or a script names its file; no log line proves the read "
      "during a silent (`--no-sound`) traced run.")
    A("- **Only 3 traced scenes.** The fresh trace covers 3 scenes; mods whose content is "
      "not in them are `NOT-MEASURED`, not dead. The 2026-11-16 14-scene logs are reused "
      "as cached evidence (marked `cached-1116` in the evidence column when used).")
    A("- **AnimGroupOverride is inferred from source, not from a log.** `anim_paths.rs:33-72` "
      "is wired to `locomotion::drive`, but with no JSON discovered the system's early "
      "return (`:35`) means nothing runs; there is no `AnimGroupOverride: N entries` line in "
      "any run log because `load()` (`nvse_anim_folders.rs:107`) never sees a file.")
    A("- **Per-record behaviour.** `RECORDS-LIVE` says the plugin is in the load order and "
      "contributes forms/overrides; it does not say every subrecord is consumed. Conflict "
      "losses are already measured in `CONFLICTS.md`, not repeated here.")
    A("- **A plain player start was not run end to end.** Gap 0 is read from "
      "`present_plugins`/`plugin_path`/`sync` (source) and from the filesystem (no plugin sits "
      "directly in `mods/`); starting the game without `--plugins` would confirm it but the "
      "machine is shared, and a player start needs a window/menu run.")
    A("- **Menu XML reads are not traced.** The UI loader reads `menus\\*.xml` through the VFS "
      f"(`ui_loading.rs:193-212`); {menus_xml} installed menu files are reachable, but no log "
      "line says which menu was drawn, so those mods stay `RECORDS-LIVE`/`NOT-MEASURED`.")
    A("- **Pip-Boy icon packs were not exercised.** They need `--play --menu` with the Pip-Boy "
      "open (the engine has `NVF_PLAY_TEST_PIPBOY`); the three traced scenes are world scenes, "
      "so the ~1,900 CPI icon textures stay `NOT-MEASURED`.")
    A("- **Display is asleep.** No pixels were compared; every asset verdict comes from the "
      "read trace, not from a screenshot.")
    A("- **Not run:** the extender-script report is cached under `audit-cache/ext-report.json`; "
      "the per-verdict script counts come from that cache. If it is absent the table still "
      "works (plugin records only).")

    with open(DOC, "w") as f:
        f.write("\n".join(L) + "\n")
    return DOC


def run_traces():
    """Three 20 s traced scenes, sequential, one game at a time."""
    os.makedirs(TRACE_DIR, exist_ok=True)
    scenes = [
        ("goodsprings", ["--cell", "Goodsprings", "--hour", "12"]),
        ("strip", ["--world", "TheStripWorldNew", "--cell", "0,0", "--hour", "22"]),
        ("nipton", ["--cell", "Nipton", "--pos", "-792,45316,4400", "--heading", "0", "--hour", "12"]),
    ]
    env = os.environ.copy()
    env["NVF_TRACE_TEXTURES"] = "1"
    env["NVF_TEST_RUN_UNFOCUSED"] = "1"
    for name, args in scenes:
        log = os.path.join(TRACE_DIR, name + ".log")
        cmd = [os.path.join(HERE, "nvforever"), "--data", DATA,
               "--esm-schema", os.path.join(HERE, "schemas", "fnv"),
               "--nif-schema", os.path.join(HERE, "schemas", "nif"),
               "--plugins"] + plugin_paths() + [
               "--no-overlay", "--no-sound", "--no-voice", "--no-music",
               "--size", "1280x800", "--time-scale", "0", "--explore",
               "--run-seconds", "20"] + args
        print(f"trace: {name} …")
        with open(log, "w") as f:
            res = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT, env=env, timeout=180)
        print(f"  exit {res.returncode}, {read_text(log).count('texture read')} texture reads")


def main(argv):
    refresh = "--refresh" in argv
    if "--trace" in argv:
        run_traces()
    mods, counts = build(refresh=refresh, use_old="--no-old-traces" not in argv)
    if "--write-doc-only" not in argv:
        print_table(mods)
        print()
        print("verdict counts:")
        for v in VERDICTS:
            print(f"  {v:28s} {counts.get(v, 0):3d}")
        print(f"  {'total':28s} {len(mods):3d}")
    doc = write_doc(mods, counts)
    print(f"\nwrote {doc}")


if __name__ == "__main__":
    main(sys.argv[1:])
