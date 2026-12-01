#!/usr/bin/env python3
"""sample-tree.py — inclusive time per function, per thread, from a macOS `sample` file.

  python3 sample-tree.py <file.sample> [thread-substring ...] [--top N] [--match REGEX]

For every thread whose header contains one of the substrings (default: main-thread and
Render thread), sums each node's sample count into each symbol on its path once (recursion
is not double counted) and prints the top symbols as % of that thread's samples, skipping
pure wait frames. Symbols are shortened from Rust v0 mangling to their last path segments.
"""
import re, sys, collections

args = sys.argv[1:]
top, match = 40, None
if "--top" in args:
    i = args.index("--top"); top = int(args[i + 1]); del args[i:i + 2]
if "--match" in args:
    i = args.index("--match"); match = re.compile(args[i + 1]); del args[i:i + 2]
path, wanted = args[0], args[1:] or ["main-thread", "Render thread"]

line_re = re.compile(r"^(?P<indent>[ +!:|]*)(?P<n>\d+) (?P<sym>.*)$")
seg_re = re.compile(r"(\d+)([A-Za-z_][A-Za-z0-9_]*)")


def short(sym):
    sym = re.sub(r"\s+\(in [^)]*\).*$", "", sym).strip()
    if sym.startswith("_R"):
        segs = [s for s in (m.group(2)[: int(m.group(1))] for m in seg_re.finditer(sym)) if len(s) > 1]
        segs = [s for s in segs if not re.fullmatch(r"Cs[0-9A-Za-z_]+|s\d*_?|B\d+_?", s)]
        return "::".join(segs[-3:]) if segs else sym
    return sym


WAIT = re.compile(r"psynch|semaphore|__semwait|mach_msg|kevent|cvwait|__ulock|park|wait_until|swtch_pri|thread_start|_pthread_start|start_wqthread")

threads, cur = {}, None
for raw in open(path, encoding="utf-8", errors="replace"):
    if raw.startswith("Total number in stack") or raw.startswith("Sort by top"):
        break
    m = line_re.match(raw.rstrip("\n"))
    if not m:
        continue
    depth = len(m.group("indent"))
    n, sym = int(m.group("n")), m.group("sym")
    if depth <= 4 and sym.startswith("Thread_"):
        cur = sym if any(w in sym for w in wanted) else None
        if cur:
            threads[cur] = {"total": n, "stack": [], "incl": collections.Counter()}
        continue
    if not cur:
        continue
    t = threads[cur]
    st = t["stack"]
    while st and st[-1][0] >= depth:
        st.pop()
    name = short(sym)
    st.append((depth, name, n))
    # count a node once per symbol on its path: only at the shallowest occurrence
    if name not in [s[1] for s in st[:-1]]:
        t["incl"][name] += n

for name, t in threads.items():
    print(f"== {name[:90]}  ({t['total']} samples)")
    shown = 0
    for sym, c in t["incl"].most_common():
        if WAIT.search(sym) or (match and not match.search(sym)):
            continue
        print(f"  {100.0 * c / t['total']:5.1f}%  {sym[:140]}")
        shown += 1
        if shown >= top:
            break
