#!/usr/bin/env python3
"""gpu-passes.py — GPU time per render pass from a frame-telemetry capture taken with
NVF_PLAY_TEST_FRAME_TELEMETRY_GPU=1, after a warm-up (the scene streams in for a while).

  python3 gpu-passes.py <capture.jsonl> [warmup_seconds=45]

GPU timestamps are not snapped to the display's refresh steps the way frame times are
(at 120 Hz a frame shows after 25.0 or 33.3 ms, so a saving that stays inside a step is
invisible in frame time); this is the number to compare when optimising the GPU side.
Prints, per diagnostic path, the median and mean over the settled observations, sorted by
mean, plus the sum of the top-level passes.
"""
import json, sys, statistics as st

path = sys.argv[1]
warmup = float(sys.argv[2]) if len(sys.argv) > 2 else 45.0
t0 = None
obs = {}
for line in open(path, encoding="utf-8", errors="replace"):
    try:
        r = json.loads(line)
    except ValueError:
        continue
    if r.get("type") == "frame" and r.get("phase") == "gameplay" and t0 is None:
        t0 = r["t_ns"]
    if r.get("type") != "diagnostic" or r.get("kind") != "gpu_elapsed" or r.get("value") is None:
        continue
    t = r.get("observation_t_ns", r.get("t_ns", 0))
    if t0 is None or (t - t0) / 1e9 < warmup:
        continue
    obs.setdefault(r["path"], []).append(r["value"])
if not obs:
    print("no settled GPU observations (was NVF_PLAY_TEST_FRAME_TELEMETRY_GPU=1 set?)")
    sys.exit(1)
rows = sorted(((st.mean(v), st.median(v), len(v), p) for p, v in obs.items()), reverse=True)
print(f"{'mean ms':>8} {'p50 ms':>8} {'n':>6}  pass")
for m, md, n, p in rows:
    print(f"{m:8.2f} {md:8.2f} {n:6d}  {p}")
