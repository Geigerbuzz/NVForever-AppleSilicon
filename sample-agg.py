#!/usr/bin/env python3
"""sample-agg.py — a function's call subtree merged over every thread of a `sample` file.

  python3 sample-agg.py <file.sample> <node-regex> [--depth N] [--min N] [--threads SUBSTR]

Finds every node whose symbol matches (on the threads whose header contains SUBSTR, all by
default), and sums the samples of its descendants by their path of shortened names below it,
so work split across the compute pool's threads reads as one tree.
"""
import re, sys, collections

args = sys.argv[1:]
depth_lim, minc, thr = 5, 10, ""
for flag in ("--depth", "--min", "--threads"):
    if flag in args:
        i = args.index(flag); v = args[i + 1]; del args[i:i + 2]
        if flag == "--depth": depth_lim = int(v)
        elif flag == "--min": minc = int(v)
        else: thr = v
path, node_re = args[0], re.compile(args[1])
src = open(__file__.replace("sample-agg.py", "sample-sub.py")).read()
g = {"re": re}
exec(src[src.index("def idents"):src.index("lines, in_thread")], g)
short = g["short"]
line_re = re.compile(r"^(?P<indent>[ +!:|]*)(?P<n>\d+) (?P<sym>.*)$")

tree = collections.Counter()
top = 0
in_thread, base, stack = False, None, []
for raw in open(path, encoding="utf-8", errors="replace"):
    if raw.startswith("Total number in stack"):
        break
    m = line_re.match(raw.rstrip("\n"))
    if not m:
        continue
    d, n, sym = len(m.group("indent")), int(m.group("n")), m.group("sym")
    if d <= 4 and sym.startswith("Thread_"):
        in_thread, base, stack = thr in sym, None, []
        continue
    if not in_thread:
        continue
    if base is not None and d <= base:
        base, stack = None, []
    if base is None:
        if node_re.search(sym):
            base, stack = d, []
            top += n
        continue
    while stack and stack[-1][0] >= d:
        stack.pop()
    stack.append((d, short(sym)))
    if len(stack) <= depth_lim:
        tree[tuple(s for _, s in stack)] += n

print(f"{top:6d}  (all matches)")
for key in sorted(tree, key=lambda k: (k[:-1], -tree[k])):
    if tree[key] >= minc:
        print(f"{tree[key]:6d}  {'  ' * len(key)}{key[-1][:120]}")
