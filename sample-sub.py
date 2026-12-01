#!/usr/bin/env python3
"""sample-sub.py — print the subtree under the first node matching REGEX in a `sample` file.

  python3 sample-sub.py <file.sample> <thread-substring> <node-regex> [--depth N] [--min N]

Names are shortened to their readable identifiers (Rust v0 mangling stripped to the
identifier segments). Children below --min samples are hidden.
"""
import re, sys

args = sys.argv[1:]
depth_lim, minc = 6, 20
if "--depth" in args:
    i = args.index("--depth"); depth_lim = int(args[i + 1]); del args[i:i + 2]
if "--min" in args:
    i = args.index("--min"); minc = int(args[i + 1]); del args[i:i + 2]
path, thread, node_re = args[0], args[1], re.compile(args[2])
line_re = re.compile(r"^(?P<indent>[ +!:|]*)(?P<n>\d+) (?P<sym>.*)$")
seg = re.compile(r"(\d+)([A-Za-z_][A-Za-z0-9_]*)")
NOISE = re.compile(r"^(Cs|Nt|Nv|Ms|Ns|NC|IN|Xs|B\d)")


def idents(sym):
    out, i = [], 0
    while i < len(sym):
        if sym[i].isdigit() and (i == 0 or not sym[i-1].isdigit()):
            j = i
            while j < len(sym) and sym[j].isdigit():
                j += 1
            n = int(sym[i:j])
            if j < len(sym) and sym[j] == "_":
                j += 1
            ident = sym[j:j + n]
            if n >= 2 and len(ident) == n and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", ident):
                hashy = re.search(r"[A-Z]", ident) and re.search(r"[a-z]", ident) and re.search(r"\d", ident) and "_" not in ident
                if not hashy:
                    out.append(ident)
                    i = j + n
                    continue
        i += 1
    return out


SKIP = {"core", "ops", "function", "impls", "FnMut", "FnOnce", "call_mut", "call_once", "bevy_ecs", "system",
        "function_system", "FunctionSystem", "system_param", "change_detection", "params", "option", "Option",
        "Res", "ResMut", "Query", "Local", "std", "alloc", "vec", "Vec", "sync", "Arc", "boxed", "Box"}


def short(sym):
    sym = re.sub(r"\s+\(in [^)]*\).*$", "", sym).strip()
    if not sym.startswith("_R"):
        return sym[:120]
    out = [x for x in idents(sym) if x not in SKIP]
    return "::".join(out[-6:])[:170] or sym[:80]


lines, in_thread = [], False
for raw in open(path, encoding="utf-8", errors="replace"):
    if raw.startswith("Total number in stack"):
        break
    m = line_re.match(raw.rstrip("\n"))
    if not m:
        continue
    d, n, sym = len(m.group("indent")), int(m.group("n")), m.group("sym")
    if d <= 4 and sym.startswith("Thread_"):
        in_thread = thread in sym
        continue
    if in_thread:
        lines.append((d, n, sym))

for i, (d, n, sym) in enumerate(lines):
    if node_re.search(sym):
        print(f"{n:6d}  {short(sym)}")
        base = d
        for d2, n2, s2 in lines[i + 1:]:
            if d2 <= base:
                break
            rel = (d2 - base) // 2
            if rel <= depth_lim and n2 >= minc:
                print(f"{n2:6d}  {'  ' * rel}{short(s2)}")
        break
else:
    print("no node matches", file=sys.stderr)
