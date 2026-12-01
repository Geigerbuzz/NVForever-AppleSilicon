#!/usr/bin/env python3
"""Extract per-label statistics from perf.sh transcripts saved by perf-sweep.sh.

perf.sh prints one line per run:
  run 1:   5.43 ms  cpu  19.67 ms/frame   2.74 cores  (~184 fps)
and one summary line per label.  Wall ms is the engine's own frame-time line, which on this
machine is held to the display's refresh grid when the compositor throttles the window; the
CPU ms/frame column is process CPU divided by frames and is therefore independent of that.
Reporting both is the point of this tool.

usage: sweep-stats.py DIR [DIR...]
"""
import glob, os, re, statistics, sys

RUN = re.compile(r"run (\d+):\s+([0-9.]+) ms\s+cpu\s+([0-9.]+) ms/frame\s+([0-9.]+) cores")
REJ = re.compile(r"run (\d+): rejected")

def label_of(path):
    b = os.path.basename(path)[:-4]
    return re.sub(r"-\d{6}$", "", b)

rows = []
for d in sys.argv[1:]:
    for f in sorted(glob.glob(os.path.join(d, "*.log"))):
        walls, cpus, cores, rejected = [], [], [], 0
        for line in open(f, errors="replace"):
            m = RUN.search(line)
            if m:
                walls.append(float(m.group(2)))
                cpus.append(float(m.group(3)))
                cores.append(float(m.group(4)))
            elif REJ.search(line):
                rejected += 1
        if not walls:
            continue
        rows.append(dict(label=label_of(f), n=len(walls), rejected=rejected,
                         best=min(walls), med=statistics.median(walls),
                         cpu=statistics.median(cpus),
                         cores=statistics.median(cores),
                         wall=(min(walls), statistics.median(walls), max(walls))))

print(f"{'label':28s} {'n':>2s} {'wall best':>9s} {'wall med':>8s} {'fps med':>7s} "
      f"{'cpu ms/f':>8s} {'cpu fps':>7s} {'cores':>5s}")
for r in sorted(rows, key=lambda r: r["label"]):
    print(f"{r['label']:28s} {r['n']:2d} {r['best']:9.2f} {r['med']:8.2f} "
          f"{1000/r['med']:7.0f} {r['cpu']:8.2f} {1000/r['cpu'] if r['cpu'] else 0:7.0f} "
          f"{r['cores']:5.2f}")
