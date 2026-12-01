#!/bin/zsh
# walk.sh — the measured Strip spot (StripTops, facing south, 21:00, native 3024x1964, the
# measured picture), playable: the window takes focus and input, no time limit. Logs, into
# bench-logs/walk-<label>.log: the drawn/culled triangle counts every 0.5 s (also shown top
# left, tri_count.rs), the on-screen FPS counter every 2 s, the GPU's busy share every 2 s
# (Metal command-buffer clocks), and a frame-telemetry capture (up to 10 minutes).
#
#   ./walk.sh [label] [extra game switches]
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
unset NVF_TEST_RUN_UNFOCUSED
label="${1:-walk}"; shift 2>/dev/null
BIN="${NVF_BIN:-$HERE/src/engine/target/release-quick/nvforever}"
LOG="$HERE/bench-logs/walk-$label.log"
export NVF_TRI_COUNT=0.5 NVF_FPS_LOG=2 NVF_METAL_GPU_TIME=2 NVF_GAMEPLAY_HZ=60  # no NVF_PLAY_TEST_* here: any of them marks the run unattended and the mouse is not captured
print -r -- "log: $LOG"
"$BIN" --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
  --plugins "${NVF_PLUGIN_PATHS[@]}" --no-overlay \
  --size 3024x1964 --window windowed \
  --play --world TheStripWorldNew --cell StripTops --hour 21 \
  --pos=-160,3600,1150 --heading 180 --pitch 0 \
  --graphics-only ambient-occlusion,fine-shadows,bloom,sharpen,anisotropic,light-shafts,water-reflections,smaa,shadow-filter-hardware \
  --no-vsync --fps "$@" > "$LOG" 2>&1
print -r -- "game exited ($?)"
