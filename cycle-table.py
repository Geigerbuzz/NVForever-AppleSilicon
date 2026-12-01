#!/usr/bin/env python3
"""cycle-table.py — one row per --graphics-cycle period from a run log.

  python3 cycle-table.py bench-logs/strip-native-<label>.log

Each row: the period's mean frame time, the engine's GPU time over the top-level passes, the
main opaque pass's share, whether sun shadows were on, and the graphics switches. Then the mean
of each distinct setting over its periods (the first period, warm-up, left out).
"""
import re, sys, collections

text = re.sub(r"\x1b\[[0-9;]*m", "", open(sys.argv[1], encoding="utf-8", errors="replace").read())
rows, cur = [], None
for l in text.splitlines():
    m = re.search(r"frame time: ([0-9.]+) ms mean.*?graphics: (.*?); sun shadows (\S+)", l)
    if m:
        cur = {"ft": float(m.group(1)), "g": m.group(2), "sh": m.group(3).rstrip(";")}
        rows.append(cur)
        continue
    m = re.search(r"gpu time: ([0-9.]+) ms in all top-level passes; (.*)", l)
    if m and cur is not None:
        cur["gpu"] = float(m.group(1))
        op = re.search(r"main_opaque_pass_3d ([0-9.]+)", m.group(2))
        cur["op"] = float(op.group(1)) if op else 0.0
for r in rows:
    print(f"{r['ft']:6.2f} ms | gpu {r.get('gpu', 0):6.2f} | opaque {r.get('op', 0):6.2f} | shadows {r['sh']:4s} | {r['g'][:70]}")
groups = collections.OrderedDict()
for r in rows[1:]:
    groups.setdefault((r["g"], r["sh"]), []).append(r)
print("\nmean per setting (frame / gpu / opaque):")
for (g, sh), rs in groups.items():
    f = lambda k: sum(x.get(k, 0) for x in rs) / len(rs)
    print(f"  {f('ft'):6.2f} / {f('gpu'):6.2f} / {f('op'):6.2f}  x{len(rs)}  shadows {sh:4s} {g[:80]}")
