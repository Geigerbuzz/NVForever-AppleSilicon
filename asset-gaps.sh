#!/bin/zsh
# asset-gaps.sh — which installed mods reference files that are not there.
#
# The engine warns "texture not loaded: <path>: not in any archive" and logs model failures when
# a record points at a mesh the overlays do not have. One scene therefore names the gaps that a
# records-only check cannot see (this is how the Lumen chemistry-set mesh was caught).
#
#   ./asset-gaps.sh [cell] [seconds]      (default Goodsprings, 20 s)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
CELL="${1:-Goodsprings}"
SECS="${2:-20}"
OUT="$HERE/asset-gaps"; mkdir -p "$OUT"
LOG="$OUT/$CELL.log"

"$NVF_BIN" "${NVF_COMMON[@]}" --size 1280x800 --cell "$CELL" --hour 12 \
  --time-scale 0 --explore --run-seconds "$SECS" > "$LOG" 2>&1

python3 - "$LOG" <<'EOF'
import re, sys, collections, os
log = sys.argv[1]
text = open(log, errors="replace").read()
# the warning line names the path and says whether no archive or no override had it
miss = re.findall(r"texture not loaded: ([^:]+): ([^\n]+)", text)
models = re.findall(r"model not loaded: ([^:\n]+)", text)
print(f"{len(miss)} missing textures, {len(models)} missing models in {os.path.basename(log)}")
by = collections.Counter()
for path, why in miss:
    p = path.strip().lower()
    # a path's second component is usually the author/pack folder ("bale", "dlc03", ...)
    parts = p.split("\\")
    key = "\\".join(parts[:2]) if len(parts) > 1 else p
    by[key] += 1
for k, n in by.most_common(15):
    print(f"  {n:4d}  {k}")
if models:
    print("  models:")
    for m in collections.Counter(models).most_common(10):
        print(f"    {m[1]:3d}  {m[0][:90]}")
EOF
