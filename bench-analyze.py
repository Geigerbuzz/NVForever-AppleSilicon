#!/usr/bin/env python3
"""Read one run's frame telemetry and say what the picture actually cost.

    bench-analyze.py TELEMETRY.jsonl RUN.log LABEL CONFIG [--tsv results.tsv]

Reports the **gameplay phase** (the engine's own phase, so loading is not in the
numbers): frames, mean, p50, p95, p99 and the slowest 1 % mean, as ms and fps. Reads the
GPU observations (available, or the engine's stated reason), the adapter and display
sync from the header, and proves from the run log's `player.getpos` replies that the
player really moved — a run that stood still is marked FAILED and its row is flagged.

Exit 0 when the run is usable, 1 when it stood still or the telemetry is missing.
"""
import argparse
import json
import os
import re
import sys


def ms(v):
    return "     -" if v is None else f"{v:6.2f}"


def fps(v):
    return "     -" if not v else f"{1000.0 / v:5.0f}"


def read_telemetry(path):
    header = trailer = None
    phases = {}
    gpu = {"available": 0, "reasons": set()}
    for line in open(path, errors="replace"):
        line = line.strip()
        if not line:
            continue
        try:
            rec = json.loads(line)
        except json.JSONDecodeError:
            continue
        t = rec.get("type")
        if t == "header":
            header = rec
        elif t == "trailer":
            trailer = rec
        elif t == "frame":
            p = rec.get("phase")
            phases[p] = phases.get(p, 0) + 1
        elif t == "diagnostic":
            if rec.get("kind") == "gpu_elapsed":
                if rec.get("value") is not None:
                    gpu["available"] += 1
                elif rec.get("reason"):
                    gpu["reasons"].add(rec["reason"])
    return header, trailer, phases, gpu


GETPOS = re.compile(r"console: GetPos on player >> (-?\d+(?:\.\d+)?)\s*$")


def positions(log_path):
    """The `player.getpos x|y|z` replies, grouped in threes, in run order."""
    nums = []
    for line in open(log_path, errors="replace"):
        line = re.sub(r"\x1b\[[0-9;]*m", "", line)
        m = GETPOS.search(line.rstrip())
        if m:
            nums.append(float(m.group(1)))
    return [tuple(nums[i:i + 3]) for i in range(0, len(nums) - 2, 3)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("telemetry")
    ap.add_argument("log")
    ap.add_argument("label")
    ap.add_argument("config")
    ap.add_argument("--tsv", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "bench-results.tsv"))
    a = ap.parse_args()

    header, trailer, phases, gpu = read_telemetry(a.telemetry)
    if not trailer:
        print(f"{a.label}: NO TRAILER — the capture did not finish (see {a.telemetry})")
        return 1
    g = trailer["phases"]["gameplay"]
    frames = g.get("frames_written", 0)
    walked = positions(a.log)
    moved = 0.0
    if len(walked) >= 2:
        import math
        moved = max(math.dist(p[:2], q[:2]) for p in walked for q in walked)
    ok = frames > 0 and moved > 500.0

    refresh = (header or {}).get("refresh_millihz")
    print(f"{a.label}  [{a.config}]")
    print(f"   gameplay {frames} frames | mean {ms(g.get('mean_ms'))} ms ({fps(g.get('mean_ms'))} fps)"
          f" | p50 {ms(g.get('p50_ms'))} ({fps(g.get('p50_ms'))})"
          f" | p95 {ms(g.get('p95_ms'))} ({fps(g.get('p95_ms'))})"
          f" | p99 {ms(g.get('p99_ms'))} ({fps(g.get('p99_ms'))})"
          f" | slowest 1% {ms(g.get('slowest_1pct_mean_ms'))} ({fps(g.get('slowest_1pct_mean_ms'))})")
    print(f"   loading {trailer['phases']['loading'].get('frames_written')} frames,"
          f" startup {trailer['phases']['startup'].get('frames_written')}; capture {trailer.get('status')}"
          f" ({trailer.get('stop_reason')}); dropped {trailer.get('dropped_frames')}")
    gpu_txt = (f"{gpu['available']} readings" if gpu["available"]
               else "none (" + ", ".join(sorted(gpu["reasons"]) or ["not requested"]) + ")")
    print(f"   GPU clock {gpu_txt}; adapter {(header or {}).get('adapter')};"
          f" {(header or {}).get('backend')}; refresh {refresh and round(refresh / 1000)} Hz;"
          f" sync {(header or {}).get('display_sync')}; present {(header or {}).get('window_present_mode')}")
    print(f"   positions {len(walked)} samples, moved {moved:.0f} units: {walked[:1]} .. {walked[-1:]}"
          f"  {'OK' if ok else 'FAILED: the player did not move'}")

    row = [a.label, a.config, str(frames), f"{g.get('mean_ms') or 0:.2f}", f"{g.get('p50_ms') or 0:.2f}",
           f"{g.get('p95_ms') or 0:.2f}", f"{g.get('p99_ms') or 0:.2f}",
           f"{g.get('slowest_1pct_mean_ms') or 0:.2f}", f"{moved:.0f}", "ok" if ok else "STOOD_STILL"]
    new = not os.path.exists(a.tsv)
    with open(a.tsv, "a") as f:
        if new:
            f.write("label\tconfig\tframes\tmean_ms\tp50_ms\tp95_ms\tp99_ms\tslowest1pct_ms\tmoved_units\tstatus\n")
        f.write("\t".join(row) + "\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
