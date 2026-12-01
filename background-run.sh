#!/bin/zsh
# background-run.sh — run NVForever for a measurement without touching the owner's session.
#
# What it does:
#   * creates the window unfocused and never calls focus (keyboard/mouse stay with you);
#   * no cursor grab while the window is unfocused (the grab path requires window.focused);
#   * no exclusive/borderless full screen, so the display mode and scaling never change;
#   * the window stays on the Space it was created on; macOS is not asked to switch to it.
# macOS still makes a window key if it is clicked or activated. `--window-unfocused` is a
# creation hint, not a lock: a measurement in which `focused=true` appears is invalid and
# must be discarded. Launch from the dedicated measurement Space, never the active one.
#
# Launch this from the dedicated measurement Space, not from the Space you are using.
# It does not move the window to another Space; macOS has no public API for that, and
# moving it would be another intrusive action. From the dedicated Space it stays there,
# even when you switch back.
#
# Default render size is the native 3024x1964. Override with NVF_TEST_SIZE or an explicit
# --size. --window fullscreen / --window borderless / --fullscreen-size are refused.
#
#   ./background-run.sh --play --world TheStripWorldNew --cell StripTops --hour 21 ...
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="${NVF_BIN:-$HERE/src/engine/target/release-quick/nvforever}"

args=("$@")
for ((i = 1; i <= ${#args}; i++)); do
  case "${args[i]}" in
    --window)
      case "${args[i+1]:-}" in
        fullscreen|borderless)
          print -r -- "background-run.sh: refusing --window ${args[i+1]} (it can change the display mode)" >&2
          exit 2;;
      esac;;
    --window=fullscreen|--window=borderless|--fullscreen-size|--fullscreen-size=*)
      print -r -- "background-run.sh: refusing ${args[i]} (it can change the display mode)" >&2
      exit 2;;
  esac
done

has_window=0 has_size=0 has_unfocused=0
for a in "${args[@]}"; do
  case "$a" in
    --window|--window=*) has_window=1;;
    --size|--size=*) has_size=1;;
    --window-unfocused) has_unfocused=1;;
  esac
done

size="${NVF_TEST_SIZE:-3024x1964}"
(( has_window )) || args=(--window windowed "${args[@]}")
(( has_size )) || args=(--size "$size" "${args[@]}")
(( has_unfocused )) || args+=(--window-unfocused)

export NVF_TEST_RUN_UNFOCUSED=1
print -r -- "isolated run: unfocused window, ${size}, no display-mode change (Space stays put)" >&2

# Optional hard guard for measurements: if the window ever becomes key, kill the run and
# return 86. A run that gains focus is invalid even if the frame times look usable.
# 1: stop on any focus gain (strict; for screenshots and input work).
# 2: stop only when input is actually captured (grab=Some); focus alone is logged.
#    The game's own menu/popup path can gain window focus without grabbing input,
#    and a focused window does not change render cost.
if [[ "${NVF_FOCUS_GUARD:-0}" != 0 ]]; then
  log="${NVF_RUN_LOG:-/tmp/nvf-focus-guard.log}"
  "$BIN" "${args[@]}" >"$log" 2>&1 &
  pid=$!
  while kill -0 $pid 2>/dev/null; do
    if [[ "${NVF_FOCUS_GUARD}" == 2 ]]; then
      if grep -q 'grab=Some' "$log" 2>/dev/null; then
        print -r -- "background-run.sh: input captured (grab=Some); stopping the run" >&2
        kill $pid 2>/dev/null; wait $pid 2>/dev/null; exit 86
      fi
    elif grep -q 'focused=true' "$log" 2>/dev/null; then
      print -r -- "background-run.sh: isolation lost (focused=true); stopping the run" >&2
      kill $pid 2>/dev/null
      wait $pid 2>/dev/null
      exit 86
    fi
    sleep 1
  done
  wait $pid
  exit $?
fi
exec "$BIN" "${args[@]}"
