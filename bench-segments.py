#!/usr/bin/env python3
"""Split one bench run's gameplay frames into its route segments and report each.

    segments.py TELEMETRY.jsonl RUN.log

Route segments come from the run log's own `test aid: movement keys` lines (the four MOVE
entries: Freeside start/stop, Strip start/stop), whose UTC timestamps and the telemetry
header's `started_at_utc` put both on one clock. Frame records carry `t_ns` from the same
epoch as the header, so a frame belongs to the segment its wall-clock time falls in.
"""
import json
import re
import sys
from datetime import datetime

TS = re.compile(r"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+)Z")
MOVE = re.compile(r"test aid: movement keys forward (\d) right (\d)")


def epoch(iso):
    return datetime.fromisoformat(iso.replace("Z", "+00:00")).timestamp()


def main():
    tel, log = sys.argv[1], sys.argv[2]
    header = None
    frames = []
    for line in open(tel, errors="replace"):
        line = line.strip()
        if not line:
            continue
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            continue
        if r.get("type") == "header":
            header = r
        elif r.get("type") == "frame" and r.get("phase") == "gameplay" and r.get("duration_ns"):
            frames.append((r["t_ns"] / 1e9, r["duration_ns"] / 1e6))
    if not header or not frames:
        sys.exit("no header or gameplay frames")

    start = epoch(header["started_at_utc"])
    moves = []
    for line in open(log, errors="replace"):
        line = re.sub(r"\x1b\[[0-9;]*m", "", line)
        m = TS.search(line)
        if not m:
            continue
        if MOVE.search(line) and "test aid" in line:
            moves.append((epoch(m.group(1) + "Z"), line.strip()))
    # 0 start, 25 stop, 34 start, 50 stop, in the order the aids fire
    rel = [(t - start, txt) for t, txt in moves]
    print(f"# capture start {header['started_at_utc']}, {len(frames)} gameplay frames,"
          f" {len(moves)} movement events")
    for t, txt in rel:
        print(f"#   {t:7.2f}s  {txt[:70]}")

    def stats(sel):
        d = sorted(x[1] for x in sel)
        if not d:
            return None
        n = len(d)
        def rank(p):
            return d[max(0, (p * n + 99) // 100 - 1)]
        return n, sum(d) / n, rank(50), rank(95), rank(99)

    segs = [("freeside", rel[0][0], rel[1][0]), ("strip", rel[2][0], rel[3][0])] if len(rel) >= 4 else []
    for name, a, b in segs:
        sel = [x for x in frames if a <= x[0] <= b]
        s = stats(sel)
        if s:
            n, mean, p50, p95, p99 = s
            print(f"{name:9s} {n:5d} frames  mean {mean:6.2f}  p50 {p50:6.2f} ({1000/p50:3.0f} fps)"
                  f"  p95 {p95:6.2f}  p99 {p99:6.2f}   [{a:.1f}-{b:.1f}s]")
    s = stats(frames)
    if s:
        n, mean, p50, p95, p99 = s
        print(f"{'gameplay':9s} {n:5d} frames  mean {mean:6.2f}  p50 {p50:6.2f} ({1000/p50:3.0f} fps)"
              f"  p95 {p95:6.2f}  p99 {p99:6.2f}")


if __name__ == "__main__":
    main()
