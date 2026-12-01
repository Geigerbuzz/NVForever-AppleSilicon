#!/bin/zsh
# measure-fps.sh — what the game actually renders at, on an idle machine, focused.
#
# The earlier "15 fps" was a window left open by a screenshot test while a rustc compile and a
# 170 % python process saturated the CPU. This script refuses to measure under that condition:
# it waits until no cargo/rustc is running, then plays each configuration for a fixed time with
# `--log-frame-times 5` and reports the mean frame time the engine itself logs.
#
#   ./measure-fps.sh [seconds] [WxH]      (default 12 s, 1600x1000)
#
# A focused window is required for a meaningful number (an unfocused one is throttled by the OS);
# `NVF_TEST_RUN_UNFOCUSED` is deliberately NOT set here.
set -u
cd "$(dirname "$0")"
source ./nvf-env.sh
SECS="${1:-12}"
SIZE="${2:-1600x1000}"

waited=0
while pgrep -x cargo >/dev/null || pgrep -x rustc >/dev/null; do
  sleep 15; waited=$((waited + 15))
  if (( waited >= 900 )); then print -r -- "still compiling after 15 min — not measuring"; exit 3; fi
done
sleep 5
print -r -- "idle after ${waited}s; measuring ${SECS}s per configuration at ${SIZE}"

measure() {
  local label="$1"; shift
  local log="/tmp/fps-$label.log"
  print -r -- "== $label"
  "$NVF_BIN" "${NVF_COMMON[@]}" --play --size "$SIZE" --log-frame-times 5 --run-seconds "$SECS" "$@" >"$log" 2>&1
  # The engine logs: "frame time: mean 12.34 ms over 300 frames (…)"
  # the engine logs: "frame time: 21.37 ms mean, 99.3 ms slowest over 234 frames"
  local line=$(grep -E "frame time: [0-9.]+ ms mean" "$log" | tail -1)
  if [[ -z "$line" ]]; then print -r -- "   no frame-time line (see $log)"; return; fi
  local ms=$(print -r -- "$line" | sed -nE 's/.*frame time: ([0-9.]+) ms mean.*/\1/p')
  local frames=$(print -r -- "$line" | sed -nE 's/.*over ([0-9]+) frames.*/\1/p')
  print -r -- "   ${ms} ms/frame  ≈ $(printf '%.0f' $((1000.0 / ms))) fps   (${frames:-?} frames)"
}

measure enhanced --graphics enhanced --sun-shadows=quality
measure vanilla  --graphics vanilla
print -r -- "If the enhanced figure is far below 60 fps, the cost is one of: SSR, AO, bloom, light"
print -r -- "shafts, shadows. Narrow it with --graphics-only ssr / ambient-occlusion / bloom / light-shafts."
