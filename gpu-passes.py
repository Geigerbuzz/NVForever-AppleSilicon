#!/usr/bin/env python3
"""gpu-passes.py — per-pass GPU time from a Metal System Trace.

  xcrun xctrace export --input X.trace \
     --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' > gpu.xml
  python3 gpu-passes.py gpu.xml

Sums each labelled interval's duration per GPU channel (Vertex / Fragment / Compute) and
divides by the number of frames seen, giving ms per frame per pass label. Vertex and
fragment work of one encoder overlap on the GPU, so a pass's cost is about the larger of
its two channels, not their sum; the GPU-busy line merges every interval on the timeline.
"""
import os, sys, collections
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
ids = {e.attrib['id']: e for e in root.iter() if 'id' in e.attrib}


def val(el):
    if el is None:
        return None
    if "ref" in el.attrib:
        return ids.get(el.attrib["ref"])
    return el


def text(el):
    el = val(el)
    if el is None:
        return ""
    return el.attrib.get("fmt") or (el.text or "")


rows = root.iter("row")
per = collections.defaultdict(float)
frames = set()
spans = []
cols = None
for r in rows:
    ch = list(r)
    if len(ch) < 8:
        continue
    start = int((val(ch[0]).text or "0"))
    dur = int((val(ch[1]).text or "0"))
    channel = text(ch[2])
    frame = text(ch[3])
    depth = text(ch[5])
    label = text(ch[6]).replace("  ", " ").strip()
    frames.add(frame)
    spans.append((start, start + dur))
    per[(label.split(" (")[0][:70], channel, depth)] += dur

# GPU_FRAMES (gpu-trace.sh): the game's own frames in the window, from its telemetry; the
# trace's frame column counts Metal's, which differ.
n = max(1, int(os.environ.get("GPU_FRAMES") or len(frames)))
# merged busy time
spans.sort()
busy, cur = 0, None
for s, e in spans:
    if cur is None or s > cur[1]:
        if cur:
            busy += cur[1] - cur[0]
        cur = [s, e]
    else:
        cur[1] = max(cur[1], e)
if cur:
    busy += cur[1] - cur[0]
print(f"frames {n}, GPU busy (merged) {busy / n / 1e6:.2f} ms/frame")
for (label, channel, depth), d in sorted(per.items(), key=lambda kv: -kv[1])[:45]:
    print(f"  {d / n / 1e6:7.3f} ms  {channel:9s} d{depth}  {label}")
