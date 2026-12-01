#!/usr/bin/env python3
"""wishlist-plan.py — classify every wishlisted Nexus mod and write the two download queues.

Reads the metadata cache filled by wishlist-fetch.py, matches each mod against the installed
overlay (`~/Library/Application Support/NVForever/mods` + plugins.txt), and puts each one in
exactly one bucket:

  downloadable now   newest MAIN file < 5 MiB   -> queue-small.tsv / .html
  needs Premium      newest MAIN file >= 5 MiB  -> queue-large.tsv / .html
  already installed  an overlay folder (or its plugin) matches this mod
  not applicable     a Windows tool / DLL framework the native engine cannot load
  unavailable        removed from Nexus (metadata readable, file list 403 "Mod not available")

`size unknown` is not invented: Nexus omits size_in_bytes on continuous-release uploads. Those
rows stay in the small queue (they are plugin-sized downloads) and are flagged.

Queue TSVs are written by nexus-queue.py --from-tsv, so there is one implementation of the
column layout.  usage: ./wishlist-plan.py [--cache-dir wishlist-cache]
"""
import argparse
import collections
import importlib.util
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PLAN = os.path.join(HERE, "wishlist-plan.tsv")
MODS_DIR = os.path.expanduser("~/Library/Application Support/NVForever/mods")
PLUGINS_TXT = os.path.expanduser("~/Library/Application Support/NVForever/plugins.txt")
SMALL_LIMIT = 5 * 1024 * 1024

# Windows-only payloads: nothing in them can be loaded by a native macOS engine. Listed by id
# so the doc can name them rather than hand-wave "some DLLs".
NOT_APPLICABLE = {
    62552: "FNV 4GB Patcher — patches the 32-bit Windows EXE's header; our engine never loads it",
    67883: "NVSE (xNVSE) — a Windows DLL extender; its opcodes are implemented natively here",
    42507: "MCM — an NVSE plugin reading XML menus through the extender; no plugin host exists",
    57174: "UIO — an NVSE plugin that rewrites the menu list at runtime",
    53635: "NVAC — an in-process memory guard for the Windows binary",
    66537: "NVTF — a tick/timer fix inside the Windows process (see STABILITY.md)",
    65094: "DSOAL — an OpenAL32.dll replacement for Windows audio",
    71973: "Combat Lag Fix — an NVSE plugin (plan class: tool / DLL framework)",
}

# Overlay folder -> mod id, for the folders whose name does not contain the id. Each entry was
# checked against the folder's own contents (plugin name / texture paths), not guessed.
ALIASES = {
    65046: "A ConsistentPipBoyIcons v4",
    83736: "AfterglowNeon",
    83248: "CPIIconsApparel",
    83629: "CPIIconsDLC",
    83639: "CPIIconsExtension",
    82074: "CPIIconsItems",
    83840: "CPIIconsReputation",
    82740: "CPIIconsWeapons",
    82146: "CharKitTeeth",
    76586: "CowboyVictor",
    75099: "CreaturesHD75099",
    82849: "CreaturesHD82849",
    75086: "ElegantSunSunglare",
    81131: "GlowingGhosts",
    44820: "HallOfFace",
    44025: "HectrolDuststormHD",
    46451: "ImprovedLODNoise",
    70160: "ImprovedMaleBody",
    83425: "LandscapeTextureImprovements",
    69226: "LittleMoreLamplight",
    81060: "Lumen20",
    74365: "MAPMO",
    84282: "MUVAT2K",
    83575: "MapMarkerIcons",
    44381: "MojaveNights",
    76516: "PopUpMessageIcons",
    84468: "SimpleFreesideOverhaul",
    73324: "StripLightingOverhaul",
    78176: "VanillaBloodRemastered",
    83476: "WeaponHotkeyIcons",
    67247: "WindowsOfTheMojave",
    79906: "WindowsToTheSoul",
    # resolves the Vault-suit pair: ThirdVersion ships NeoClassicVaultSuit.esp (the armoured
    # variant), Vault13Jumpsuit holds only textures/nvdlcpre1/... = the Classic Pack suit.
    84231: "ThirdVersion",
    80891: "Vault13Jumpsuit",
}

# Plan rows whose "already installed" label the overlay contradicts. Kept as data so the doc
# can say which claim failed and why, instead of silently re-bucketing.
INSTALL_CLAIM_REJECTED = {
    85461: "no patch folder: the overlay has VanillaUIPlus itself (a different mod), not the "
           "Pip-Boy 2000 patch",
    73596: "no folder matches: StripLightingOverhaul is Edmond's overhaul (73324), a different mod",
}


def load_queue_module():
    spec = importlib.util.spec_from_file_location("nexus_queue", os.path.join(HERE, "nexus-queue.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def norm(s):
    return re.sub(r"[^a-z0-9]+", "", (s or "").lower())


def tokens(s):
    return {t for t in re.split(r"[^a-z0-9]+", (s or "").lower()) if len(t) >= 4}


def read_plan(path):
    rows = []
    for line in open(path):
        line = line.rstrip("\n")
        if not line or line.startswith("name\t"):
            continue
        p = line.split("\t")
        if len(p) < 4 or not p[1].strip().isdigit():
            continue
        rows.append({"label": p[0], "id": int(p[1]), "source": p[2], "plan_class": p[3]})
    return rows


def overlay_index():
    """Folder names, plus every plugin basename and the folder that ships it."""
    folders = sorted(n for n in os.listdir(MODS_DIR)
                     if os.path.isdir(os.path.join(MODS_DIR, n)) and n != "mods.txt")
    plugins = {}
    for f in folders:
        p = os.path.join(MODS_DIR, f, ".modctl-plugins")
        if os.path.exists(p):
            for line in open(p):
                b = line.strip()
                if b:
                    plugins.setdefault(norm(os.path.splitext(b)[0]), f)
    listed = []
    if os.path.exists(PLUGINS_TXT):
        for line in open(PLUGINS_TXT):
            b = line.strip().lstrip("*").strip()
            if b:
                listed.append(b)
    return folders, plugins, listed


def match_installed(mid, names, folders, plugins):
    """(folder, evidence) or (None, None)."""
    if mid in ALIASES:
        return ALIASES[mid], "curated"
    for f in folders:  # cheapest and strongest: the id is part of the folder name
        if str(mid) in f:
            return f, "id-in-folder"
    keys = {norm(n) for n in names if n}
    for f in folders:
        if norm(f) in keys:
            return f, "folder-name"
    for k in keys:  # the plugin the folder ships carries the mod's name
        for pk, f in plugins.items():
            if not (k and (k == pk or (len(pk) >= 10 and (pk in k or k in pk)))):
                continue
            # A folder that merely *ships a compatibility patch* for another mod is not that
            # mod (Weapon Hotkey Icons ships JustAssortedMods.esp). Require the folder to share
            # a real token with the mod name, or to be named after its own plugin.
            if tokens(f) & tokens(names[0]) or tokens(f) & tokens(names[1] if len(names) > 1 else "") \
                    or norm(f) == pk:
                return f, "plugin-name"
    return None, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache-dir", default=os.path.join(HERE, "wishlist-cache"))
    a = ap.parse_args()
    nq = load_queue_module()

    plan = read_plan(PLAN)
    folders, plugins, plugin_list = overlay_index()
    seen_labels = collections.Counter(p["label"] for p in plan)

    mods, problems = [], []
    for p in plan:
        mid = p["id"]
        path = os.path.join(a.cache_dir, f"{mid}.json")
        rec = json.load(open(path)) if os.path.exists(path) else {}
        info = rec.get("mod") or {}
        files = (rec.get("files") or {}).get("files") or []
        api_name = (info.get("name") or "").strip()
        f = nq.newest(files) if files else {}
        size = nq.size_of(f) if f else 0
        row = {
            "mod_id": mid,
            "label": p["label"],
            "name": api_name,
            "plan_class": p["plan_class"],
            "author": info.get("author") or "",
            "version": f.get("mod_version") or info.get("version") or "",
            "adult": bool(info.get("contains_adult_content")),
            "file_id": f.get("file_id") or "",
            "file": f.get("file_name") or "",
            "size": size,
            "sha256": nq.sha256_of(f) if f else "",
            "uploaded": (f.get("uploaded_time") or "")[:10],
            "n_files": len(files),
            "status": info.get("status") or "",
            "files_error": rec.get("files_error", ""),
            "notes": [],
        }

        # ---- bucket -------------------------------------------------------
        installed, evidence = match_installed(mid, [p["label"], api_name], folders, plugins)
        row["folder"] = installed or ""
        row["evidence"] = evidence or ""

        if mid in NOT_APPLICABLE:
            row["bucket"] = "not applicable"
            row["reason"] = NOT_APPLICABLE[mid]
        elif not api_name or row["status"] == "removed" or (
                not files and "403" in (rec.get("files_error") or "")):
            row["bucket"] = "unavailable"
            row["reason"] = ("removed from Nexus: the API returns status=removed with no name "
                             "and 403 'Mod not available' on files.json")
        elif mid in INSTALL_CLAIM_REJECTED and p["plan_class"] == "already installed":
            # checked before the generic match: the overlay has a *similar* mod, not this one
            row["bucket"] = "downloadable now" if (size and size < SMALL_LIMIT) else (
                "needs Premium" if size else "downloadable now")
            row["reason"] = INSTALL_CLAIM_REJECTED[mid]
            row["notes"].append("plan-said-installed")
        elif installed:
            row["bucket"] = "already installed"
            row["reason"] = f"overlay folder {installed} ({evidence})"
        elif p["plan_class"] == "already installed":
            # claimed by the plan, corroborated by nothing — treat as a claim, not a fact
            row["bucket"] = "downloadable now" if 0 < size < SMALL_LIMIT else "needs Premium"
            row["reason"] = "plan says installed; no overlay folder or plugin matches"
            row["notes"].append("unverified-install-claim")
        elif size and size >= SMALL_LIMIT:
            row["bucket"] = "needs Premium"
            row["reason"] = f"{size/1e6:.1f} MB — over the ~5 MiB browser ceiling"
        elif size:
            row["bucket"] = "downloadable now"
            row["reason"] = f"{size/1e6:.1f} MB"
        else:
            row["bucket"] = "downloadable now"
            row["reason"] = "size not published by Nexus (continuous release)"
            row["notes"].append("size-unknown")

        # ---- flags --------------------------------------------------------
        if row["adult"]:
            row["notes"].append("adult")
        if p["plan_class"].startswith("needs an engine rebuild"):
            row["notes"].append("needs-engine-work")
        if row["status"] == "removed" and row["bucket"] != "unavailable":
            row["notes"].append("removed")
        # wrong id / duplicate label / mismatched name
        if seen_labels[p["label"]] > 1:
            row["notes"].append("duplicate-label")
            problems.append(("duplicate label", mid, p["label"],
                             f"appears {seen_labels[p['label']]}x in the plan"))
        if api_name and not api_name_is_plausible(p["label"], api_name):
            problems.append(("name mismatch", mid, p["label"], api_name))
            row["notes"].append("name-mismatch")
        if not api_name:
            problems.append(("unresolved", mid, p["label"], rec.get("files_error") or "no name"))
        row["note"] = ";".join(row["notes"])
        mods.append(row)

    # ---- write tables -----------------------------------------------------
    cols = ["mod_id", "label", "name", "bucket", "size", "adult", "file_id", "file", "version",
            "sha256", "n_files", "uploaded", "folder", "evidence", "note", "reason", "plan_class"]
    with open(os.path.join(HERE, "wishlist-mods.tsv"), "w") as fh:
        fh.write("\t".join(cols) + "\n")
        for r in mods:
            fh.write("\t".join(str(r.get(c, "")).replace("\t", " ") for c in cols) + "\n")

    small = sorted([r for r in mods if r["bucket"] == "downloadable now"], key=lambda r: -r["size"])
    large = sorted([r for r in mods if r["bucket"] == "needs Premium"], key=lambda r: -r["size"])

    def write_queue_rows(path, rows):
        with open(path, "w") as fh:
            fh.write("mod_id\tmod\tversion\tfile_id\tfile\tsize\tsha256\tnote\n")
            for r in rows:
                name = r["name"] or r["label"]
                fh.write(f"{r['mod_id']}\t{name}\t{r['version']}\t{r['file_id']}\t{r['file']}\t"
                         f"{r['size']}\t{r['sha256']}\t{r['note']}\n")

    write_queue_rows(os.path.join(HERE, "wishlist-small.tsv"), small)
    write_queue_rows(os.path.join(HERE, "wishlist-large.tsv"), large)

    # ---- summary ----------------------------------------------------------
    counts = collections.Counter(r["bucket"] for r in mods)
    print(f"{len(mods)} mods in the plan " + ", ".join(f"{k}: {v}" for k, v in sorted(counts.items())))
    print(f"downloadable now: {len(small)}, {sum(r['size'] for r in small)/1e6:.1f} MB")
    print(f"needs Premium:    {len(large)}, {sum(r['size'] for r in large)/1e9:.2f} GB")
    print(f"adult-flagged:    {sum(1 for r in mods if r['adult'])}")
    print(f"notes written:    wishlist-mods.tsv, wishlist-small.tsv, wishlist-large.tsv")
    for kind, mid, label, detail in problems:
        print(f"  {kind:16s} {mid}  {label}  -> {detail}")
    return 0


def api_name_is_plausible(label, api_name):
    """A label and the API's name should share a real token; 'Cook-Cook' vs 'Ragdolls' does not."""
    a, b = tokens(label), tokens(api_name)
    if a & b:
        return True
    na, nb = norm(label), norm(api_name)
    if na and nb and (na in nb or nb in na):
        return True
    # labels are often the mod's subtitle ("KEYWORDS", "EXE", "LARP"); accept a short label
    # when it is a prefix of the name, which the containment test above already covers.
    return len(na) < 6


if __name__ == "__main__":
    sys.exit(main())
