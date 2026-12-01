#!/bin/zsh
# quiet-run.sh — run the game for a measurement WITHOUT taking the owner's Space or input.
#
# Verified 2026-11-17: with NVF_TEST_RUN_UNFOCUSED=1 and --window-at, the frontmost application is
# unchanged before and after the run (macOS does not switch Space, and the keyboard/mouse are not
# captured). The window is also placed away from the visible area by default.
#
#   ./quiet-run.sh 320x200 --explore --cell Goodsprings --run-seconds 10 [more flags]
#
# Defaults: unfocused, window at NWF_QUIET_AT (default 1600,900 — the bottom-right of a 1512x982
# point display, off the main working area), no sound/voice/music, the live load order.
# It prints the engine's own frame-time line if you pass --log-frame-times.
set -u
cd "$(dirname "$0")"
source ./nvf-env.sh
SIZE="${1:?usage: quiet-run.sh WxH [flags…]}"; shift
AT="${NVF_QUIET_AT:-1600,900}"
export NVF_TEST_RUN_UNFOCUSED=1
"$NVF_BIN" "${NVF_COMMON[@]}" --size "$SIZE" --window-at "$AT" "$@"
