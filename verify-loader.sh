#!/bin/zsh
# verify-loader.sh — does a PLAIN start (no --plugins) find the mods' plugins?
#
# This is the acceptance test for the discovery path that every harness bypasses. It runs
# nvforever the way a double-click would: only --data and the schemas, no --plugins, so the engine
# reads `~/Library/Application Support/NVForever/plugins.txt` and has to resolve each name from
# `Data` or from `mods/<Mod>/`.
#
# A pass is: "setup: plugins: <FalloutNV.esm>, …" names every enabled plugin, and there is no
# "plugins turned on in … but in neither Data nor … skipped:" line naming them.
#
#   ./verify-loader.sh [seconds]
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
SECS="${1:-8}"
LOG="$HERE/gate-out/plain-start-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$HERE/gate-out"

enabled=$(grep -c '^\*' "$NVF_PLUGINS_FILE" 2>/dev/null)
print -r -- "enabled in plugins.txt: $enabled"
"$NVF_BIN" --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
  --cell Goodsprings --run-seconds "$SECS" --no-sound --no-voice --no-music --no-overlay \
  --size 640x400 > "$LOG" 2>&1
code=$?

skipped=$(sed -n 's/^setup: plugins turned on in .* skipped: //p' "$LOG")
loaded=$(sed -n 's/^setup: plugins: //p' "$LOG" | tail -1)
n_loaded=$(print -r -- "$loaded" | tr ',' '\n' | grep -c . )
print -r -- "exit $code   log $LOG"
print -r -- "loaded:  ${n_loaded} plugin(s)"
if [[ -n "$skipped" ]]; then
  n_skip=$(print -r -- "$skipped" | tr ',' '\n' | grep -c .)
  print -r -- "SKIPPED: ${n_skip} — ${skipped:0:200}"
  print -r -- "verdict  FAIL — a plain start cannot resolve $n_skip enabled plugin(s)"
  exit 1
fi
if (( n_loaded >= enabled )); then
  print -r -- "verdict  PASS — every enabled plugin resolved without --plugins"
  exit 0
fi
print -r -- "verdict  FAIL — only $n_loaded of $enabled enabled plugins loaded"
exit 1
