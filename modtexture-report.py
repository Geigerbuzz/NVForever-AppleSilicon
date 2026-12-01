#!/usr/bin/env python3
"""Which installed mods' textures the engine actually read, from a NVF_TRACE_TEXTURES log.

A texture pack is confirmed by its files being served *loose* (from the mods overlay) and
read, which does not depend on spotting a sleeve in a screenshot. Reads the log lines

    texture read path=textures\\... source=loose loose=Some("/…/mods/<Mod>/textures/...")

and prints, per mod: files read, distinct textures, and the share of the mod's own .dds
files that were exercised. Files the pack ships but the scene never asks for are reported
too, so "0 of 209" means the scene shows none of that mod, not that the mod is broken.

usage: modtexture-report.py LOG [LOG...] [--mods DIR]
"""
import collections
import os
import re
import sys

MODS = os.path.expanduser("~/Library/Application Support/NVForever/mods")
LOOSE = re.compile(r'loose=Some\("([^"]+)"\)')
READ = re.compile(r"texture read ")
ANSI = re.compile(r"\x1b\[[0-9;]*m")

def main(argv):
    global MODS
    logs = []
    i = 0
    while i < len(argv):
        if argv[i] == "--mods":
            MODS = os.path.expanduser(argv[i + 1]); i += 2; continue
        logs.append(argv[i]); i += 1
    if not logs:
        print(__doc__); return 2

    read = collections.Counter()          # mod -> reads
    files = collections.defaultdict(set)  # mod -> files read
    for log in logs:
        with open(log, errors="replace") as f:
            for line in f:
                line = ANSI.sub("", line)
                if not READ.search(line):
                    continue
                m = LOOSE.search(line)
                if not m:
                    continue
                p = m.group(1)
                rest = p.split("/mods/", 1)
                if len(rest) != 2:
                    continue
                mod, _, sub = rest[1].partition("/")
                if not sub.lower().endswith(".dds"):
                    continue
                read[mod] += 1
                files[mod].add(sub.lower())

    installed = {}
    for name in sorted(os.listdir(MODS)):
        d = os.path.join(MODS, name)
        if not os.path.isdir(d):
            continue
        n = 0
        for root, _, fs in os.walk(d):
            n += sum(1 for f in fs if f.lower().endswith(".dds"))
        if n:
            installed[name] = n

    print(f"{'mod':30s} {'reads':>7s} {'files':>6s} {'of':>5s}  share")
    print("-" * 66)
    for mod, total in sorted(installed.items(), key=lambda kv: -read.get(kv[0], 0)):
        used = len(files.get(mod, ()))
        share = 100.0 * used / total if total else 0.0
        flag = "" if used else "   <-- scene shows none of it"
        print(f"{mod:30s} {read.get(mod, 0):7d} {used:6d} {total:5d}  {share:5.1f}%{flag}")
    unknown = sorted(set(read) - set(installed))
    if unknown:
        print("\nreads under folders with no .dds of their own:", ", ".join(unknown[:8]))
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
