#!/usr/bin/env python3
"""sample-systems.py — CPU samples per Bevy system, from a macOS `sample` file.

  python3 sample-systems.py <file.sample> [--threads SUBSTR[,SUBSTR…]] [--top N] [--busy]

Each sample is attributed to the OUTERMOST Bevy system on its stack (a frame of the form
`<system fn> as FnMut…::call…` / `function::impls`), named by its crate path. Waits (the
leaf is a park / cond-wait / kernel wait) are counted apart as "(waiting)" with the system
they happened under, so a system that blocks shows up as such. Threads: substrings of the
thread header, comma-separated (default: the main thread and the compute pool).
"""
import re, sys, collections

args = sys.argv[1:]
top, threads, busy_only = 40, "main-thread,Compute Task Pool", False
if "--top" in args:
    i = args.index("--top"); top = int(args[i + 1]); del args[i:i + 2]
if "--threads" in args:
    i = args.index("--threads"); threads = args[i + 1]; del args[i:i + 2]
if "--busy" in args:
    args.remove("--busy"); busy_only = True
want = threads.split(",")
line_re = re.compile(r"^(?P<ind>[ +!:|]*)(?P<n>\d+) (?P<sym>.*)$")
wait_re = re.compile(r"psynch_cvwait|ulock_wait|semwait|mach_msg|kevent|workq_kernreturn|sema4_timedwait|nanosleep|__select")
# A system frame: Rust v0 mangling of `<F as FnMut<…>>::call…` around the system's own path,
# which carries `function5impls` (core::ops::function::impls) and the system's crate/module/fn.
sys_re = re.compile(r"function5impls")
# Fallback when the system was inlined into the executor: the outermost frame from the game's
# own crates (or a Bevy crate doing frame work), named by its last identifiers.
game_re = re.compile(r"\d(nvforever|nvf_[a-z_]+|fnv_[a-z_]+|bevy_(render|pbr|core_pipeline|transform|camera|light|mesh|ui|text|sprite|animation|asset|picking|gizmos|winit|window|time|input|audio)|rapier3d|parry3d)(?=\d|[A-Z])")

def ident_path(sym):
    """The crate::module::fn names inside a v0 mangled symbol, in order."""
    # v0 identifiers are <decimal length><bytes>; scan every run of digits not preceded by a
    # digit and take exactly that many bytes after it (a greedy regex would swallow the next one).
    out = []
    for m in re.finditer(r"(?<!\d)\d+", sym):
        n = int(m.group(0)); s = sym[m.end():m.end() + n]
        if n > 2 and len(s) == n and re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", s) and not re.fullmatch(r"Cs\w+", s):
            out.append(s)
    return out

def system_name(sym):
    p = ident_path(sym)
    # drop the core::ops::function::impls prefix: what follows is the system path
    for i, s in enumerate(p):
        if s == "impls":
            p = p[i + 1:]
            break
    keep = [s for s in p if s not in ("FnMut", "FnOnce", "Fn", "call_mut", "call", "call_once")]
    return "::".join(keep[:4]) or sym[:60]

lines = open(args[0], encoding="utf-8", errors="replace").read().split("Total number in stack")[0].splitlines()
P = [(len(m.group("ind")), int(m.group("n")), m.group("sym")) for l in lines for m in [line_re.match(l)] if m]

busy = collections.Counter(); waiting = collections.Counter(); total = 0
cur, stack = False, []
for i, (d, n, s) in enumerate(P):
    if d <= 4 and s.startswith("Thread_"):
        cur = any(w in s for w in want); stack = []
        if cur: total += n
        continue
    if not cur:
        continue
    while stack and stack[-1][0] >= d:
        stack.pop()
    stack.append((d, s))
    nd = P[i + 1][0] if i + 1 < len(P) else -1
    if nd > d:
        continue  # not a leaf
    sysf = next((x for _, x in stack if sys_re.search(x)), None)
    if sysf:
        name = system_name(sysf)
    else:
        # below the deepest scheduler frame (bevy_ecs executor / system run), the first game frame
        last = max((k for k, (_, x) in enumerate(stack) if re.search(r"8bevy_ecs.*(8executor|6system|8schedule|5world)", x)), default=-1)
        g = next((x for _, x in stack[last + 1:] if game_re.search(x)), None)
        name = ("~" + "::".join(ident_path(g)[-3:])) if g else "(outside any system)"
    if wait_re.search(s):
        waiting[name] += n
    else:
        busy[name] += n

print(f"threads {want}: {total} samples; busy {sum(busy.values())}, waiting {sum(waiting.values())}")
print(f"{'busy':>6} {'wait':>6}  system")
for name, n in busy.most_common(top):
    print(f"{n:6d} {waiting.get(name, 0):6d}  {name[:150]}")
if not busy_only:
    print("-- waiting under:")
    for name, n in waiting.most_common(8):
        print(f"       {n:6d}  {name[:150]}")
