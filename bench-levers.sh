#!/bin/zsh
# bench-levers.sh — one binary, four configurations, the same walking route.
#
#   NVF_BIN=./nvforever.levers ./bench-levers.sh
#
# occlusion off/on × gameplay tick 120/60. Uses bench.sh (one launch per config, 75 s,
# Freeside then Strip, telemetry + position proof). NVF_GPU_TIME=1 turns on the real
# GPU busy probe; its line is grepped from each run log.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="${NVF_BIN:-$HERE/nvforever.levers}"
if [[ ! -x "$BIN" ]]; then
  print -r -- "bench-levers: no binary at $BIN"
  exit 2
fi
if [[ -f "$HERE/DISK-LOW" ]]; then
  print -r -- "bench-levers: DISK-LOW is set; free space first"
  exit 3
fi

for occ in off on; do
  for hz in 120 60; do
    label="levers-occ-${occ}-hz-${hz}"
    print -r -- "=== $label ==="
    args=(--graphics enhanced --msaa 1)
    [[ "$occ" == on ]] && args+=(--occlusion-culling)
    NVF_BIN="$BIN" NVF_GPU_TIME=1 NVF_GAMEPLAY_HZ="$hz" \
      "$HERE/bench.sh" "$label" $args | grep -E "gameplay|GPU|positions|run log"
  done
done

print -r -- ""
print -r -- "=== summary (bench-results.tsv) ==="
grep -E "^levers-" "$HERE/bench-results.tsv" | tail -4 | cut -c1-160
print -r -- ""
print -r -- "=== GPU busy (last line per run) ==="
for f in $(ls -t "$HERE"/bench-logs/levers-*.log 2>/dev/null | head -4); do
  print -r -- "$(basename "$f"): $(grep -o 'profile gpu-busy: [^;]*' "$f" | tail -1)"
done
