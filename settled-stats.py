#!/usr/bin/env python3
"""settled-stats.py — frame statistics from a frame-telemetry capture, skipping the warm-up.

  python3 settled-stats.py <capture.jsonl> <warmup_seconds>

Takes the gameplay frames whose time is at least `warmup_seconds` after the first gameplay
frame (the scene's models, textures and HUD text stream in for a while after the game starts:
measured from the start, a run measures the loading; owner's observation, 2026-11-20) and
prints: frames, seconds covered, p50/p95/p99 and mean frame time, and how many frames sit
within 0.3 ms of a multiple of 8.333 ms (a 120 Hz refresh grid), to show snapping.
"""
import json, sys

path, warmup = sys.argv[1], float(sys.argv[2])
frames = []
for line in open(path, encoding="utf-8", errors="replace"):
    try:
        r = json.loads(line)
    except ValueError:
        continue
    if r.get("type") == "frame" and r.get("phase") == "gameplay" and r.get("duration_ns"):
        frames.append((r["t_ns"] / 1e9, r["duration_ns"] / 1e6))
if not frames:
    print("no gameplay frames"); sys.exit(1)
t0 = frames[0][0]
kept = sorted(d for t, d in frames if t - t0 >= warmup)
if len(kept) < 20:
    print(f"only {len(kept)} frames after {warmup:.0f} s of warm-up"); sys.exit(1)
span = sum(kept) / 1000
if span < 20:
    print(f"VOID: only {span:.1f} settled seconds ({len(kept)} frames) after {warmup:.0f} s of warm-up"); sys.exit(1)
pct = lambda p: kept[min(len(kept) - 1, int(p / 100 * len(kept)))]
grid = sum(1 for d in kept if abs(d / 8.3333 - round(d / 8.3333)) * 8.3333 < 0.3)
print(f"settled: {len(kept)} frames over {span:.1f} s, p50 {pct(50):.2f} ms p95 {pct(95):.2f} p99 {pct(99):.2f} mean {1000 * span / len(kept):.2f}, on the 120 Hz grid {100 * grid / len(kept):.0f}%")
