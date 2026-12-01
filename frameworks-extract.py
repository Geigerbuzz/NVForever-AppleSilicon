#!/usr/bin/env python3
"""Extract the extender functions NVForever implements, from the dispatch source.

Method: name-literal scan over the files that dispatch extender calls by name (the same
method as docs/handoff/modlist-function-counts.json's "built" flag, narrowed to the
dispatch files and intersected with the catalogue's family=="extender" rows):

  * the VM's own extender functions: crates/fnv-script/src/vm.rs and vm/*.rs
  * the game-side dispatchers chained from `fnv_game::nvse::call`: every
    crates/fnv-game/src/nvse*.rs plus the named call() modules it chains.

A quoted identifier equal to a catalogue extender name or alias is a match arm or
comparison in those files, i.e. the name reaches a handler. Occurrences on a line that
carries `=>`, `==` or `matches!` are preferred (arm-shaped); others are kept but flagged.
Prefix/derived dispatchers are expanded over the catalogue explicitly:
  - jip.rs:374   seton*eventhandler       - jip.rs:890   auxiliaryvariable*/refmaparray*
  - vm.rs:3147   ar_* / typeof            - jip.rs:723   auxstringmaparray*
  - nvse.rs:436  Set<X> paired with an implemented Get<X>
  - compile/*    the syntax keywords (let, while, foreach, loop, break, continue)

Output TSV: function, origin, source, how, confidence
"""
import json, re, sys, pathlib, os

nvf = pathlib.Path(os.environ.get("NVF_SRC", "/Users/dora/Games/NVForever-native/src"))
cat = json.load(open(nvf / "schemas/script/functions.json"))
ext = [f for f in cat["functions"] if f.get("family") == "extender"]

lookup = {}
for f in ext:
    lookup[f["name"].lower()] = f["name"]
    for a in f.get("aliases") or []:
        lookup[a.lower()] = f["name"]
by_name = {f["name"]: f for f in ext}

lit_re = re.compile(r'"([A-Za-z_][A-Za-z0-9_]*)"')

files = [nvf / "crates/fnv-script/src/vm.rs"] + sorted((nvf / "crates/fnv-script/src/vm").glob("*.rs"))
files += sorted((nvf / "crates/fnv-game/src").glob("nvse*.rs"))
for extra in ["delayed", "script_input", "ui_projection", "ui_functions", "ui_more",
              "mod_files", "nif_blocks", "script_runner", "anims"]:
    p = nvf / f"crates/fnv-game/src/{extra}.rs"
    if p.exists():
        files.append(p)


def code_lines(path):
    """Lines with #[cfg(test)] modules removed (tests are not handlers)."""
    lines = path.read_text(errors="replace").splitlines()
    out, cut, depth = [], None, 0
    for i, line in enumerate(lines, 1):
        if cut is None and line.strip() == "#[cfg(test)]":
            cut, depth = i, 0
            continue
        if cut is not None:
            depth += line.count("{") - line.count("}")
            if depth <= 0 and "}" in line:
                cut = None
            continue
        out.append((i, line))
    return out


def arm_shaped(line):
    return "=>" in line or "==" in line or "matches!" in line


found = {}   # canonical -> (origin, where, how, confidence)
occ = {}     # canonical -> list of (arm_shape, where, lit)
all_lits = set()  # every identifier-shaped literal in the dispatch files
for p in files:
    rel = str(p.relative_to(nvf))
    for i, line in code_lines(p):
        for lit in lit_re.findall(line):
            all_lits.add(lit.lower())
            key = lit.lower()
            if key not in lookup:
                continue
            name = lookup[key]
            occ.setdefault(name, []).append((arm_shaped(line), f"{rel}:{i}", lit))

for name, places in occ.items():
    arms = [x for x in places if x[0]]
    if arms:
        _, where, lit = arms[0]
        conf = "arm"
    else:
        _, where, lit = places[0]
        conf = "literal-only"
    how = "literal" if lit == name else f"alias {lit}"
    found[name] = (by_name[name].get("origin") or "", where, how, conf)

prefix_rules = [
    (lambda n: n.startswith("seton") and n.endswith("eventhandler") and len(n) > 17,
     "crates/fnv-script/src/vm/jip.rs:374", "prefix seton*eventhandler"),
    (lambda n: n.startswith("auxiliaryvariable"), "crates/fnv-script/src/vm/jip.rs:890", "prefix auxiliaryvariable*"),
    (lambda n: n.startswith("refmaparray"), "crates/fnv-script/src/vm/jip.rs:890", "prefix refmaparray*"),
    (lambda n: n.startswith("auxstringmaparray"), "crates/fnv-script/src/vm/jip.rs:723", "prefix auxstringmaparray*"),
    (lambda n: n.startswith("ar_") or n == "typeof", "crates/fnv-script/src/vm.rs:3147", "prefix ar_*"),
]
for rule, where, how in prefix_rules:
    for f in ext:
        if rule(f["name"].lower()):
            # A prefix rule is the authoritative source for its family, even when the name
            # also appears in a diagnostic string elsewhere.
            found[f["name"]] = (f.get("origin") or "", where, how, "rule")

# Set<X> derived from a getter name the dispatchers read (nvse.rs:436 sets the field the
# Get<X> getter reads). The getter need not be a catalogue row of its own.
seen_lits = all_lits
for f in ext:
    n = f["name"]
    if n in found:
        continue
    if n.startswith("Set") and ("Get" + n[3:]).lower() in seen_lits:
        found[n] = (f.get("origin") or "", "crates/fnv-game/src/nvse.rs:436",
                   f"setter of get{n[3:].lower()}", "rule")

# Ex forms of the quaternion/vector functions: quat.rs strips the "ex" suffix and runs
# the base (crates/fnv-script/src/vm/quat.rs:40).
QUAT_BASES = {"qfromeuler", "qmultquatquat", "qnormalize", "qinterpolate", "qfromaxisangle",
              "qtoeuler", "qmultquatvector3", "v3normalize", "v3crossproduct"}
for f in ext:
    n = f["name"]
    if n.lower().endswith("ex") and n[:-2].lower() in QUAT_BASES:
        found[n] = (f.get("origin") or "", "crates/fnv-script/src/vm/quat.rs:41",
                    "suffix Ex (quaternion/vector)", "rule")

# ShowOff's `_OLD` names answer as the current command (nvse_unlisted2.rs current_of).
for f in ext:
    n = f["name"]
    if n.lower().endswith("_old") and n[:-4].lower() in {k.lower() for k in found}:
        found[n] = (f.get("origin") or "", "crates/fnv-game/src/nvse_unlisted2.rs:44",
                    "suffix _OLD (answers as current)", "rule")

# Syntax keywords: implemented by the compiler, not by a name handler.
syntax = {
    "let": "crates/fnv-script/src/compile/parse.rs:96",
    "while": "crates/fnv-script/src/compile/parse.rs:96",
    "foreach": "crates/fnv-script/src/compile/parse.rs:96",
    "loop": "crates/fnv-script/src/compile/parse.rs:97",
    "break": "crates/fnv-script/src/compile/parse.rs:98",
    "continue": "crates/fnv-script/src/compile/parse.rs:101",
    "goto": "crates/fnv-script/src/compile/parse.rs:100",
    "label": "crates/fnv-script/src/compile/parse.rs:99",
    "eval": "crates/fnv-script/src/compile/gen.rs:161",
}
by_lower = {f["name"].lower(): f for f in ext}
for name, where in syntax.items():
    f = by_lower.get(name)
    if f and f["name"] not in found:
        found[f["name"]] = (f.get("origin") or "", where, "compiler keyword", "rule")

order = {"arm": 0, "rule": 1, "literal-only": 2}
rows = sorted(found.items(), key=lambda kv: kv[0].lower())
out = pathlib.Path(sys.argv[1])
with open(out, "w") as fh:
    fh.write("function\torigin\tsource\thow\tconfidence\n")
    for name, (origin, where, how, conf) in rows:
        fh.write(f"{name}\t{origin}\t{where}\t{how}\t{conf}\n")

from collections import Counter
c = Counter(v[3] for v in found.values())
print(f"implemented: {len(rows)} of {len(ext)} catalogue extender functions")
print("confidence:", dict(c))
print(out)
