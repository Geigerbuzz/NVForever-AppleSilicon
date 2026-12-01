#!/bin/zsh
# measure-res.sh — frame cost at a real resolution, with the present cap factored out.
#
# Wall time alone cannot be trusted on macOS: a frame that misses 60 Hz lands on the next
# display rung (20.8 ms / 48 Hz, 25 ms / 40 Hz), which looks like "the engine is slow" when it
# is the screen. So this reports both:
#
#   wall ms/frame   the engine's own log (what a player feels)
#   CPU ms/frame    the process's user+sys CPU ÷ frames (what the engine actually does)
#
#   ./measure-res.sh 1920x1080 [seconds]        both pictures
#   ./measure-res.sh 3024x1964 [seconds]
set -u
cd "$(dirname "$0")"
source ./nvf-env.sh
SIZE="${1:?usage: measure-res.sh WxH [seconds]}"
SECS="${2:-10}"

# The panel's own refresh, read from the system (ProMotion is adaptive; this is the mode's rate).
# Without it a 16.67 ms frame looks like "60 Hz, fine" when the panel may be 120 (8.33 ms).
REFRESH=$(swift -e 'import CoreGraphics; if let m = CGDisplayCopyDisplayMode(CGMainDisplayID()) { print(Int(m.refreshRate.rounded())) }' 2>/dev/null | head -1)
REFRESH=${REFRESH:-0}
if (( REFRESH > 0 )); then
  print -r -- "display mode: ${REFRESH} Hz (frame slot $(awk -v r="$REFRESH" 'BEGIN{printf "%.2f", 1000/r}') ms)"
fi

# Do not measure under a compile: it starves the process and inflates both figures.
waited=0
while pgrep -x cargo >/dev/null || pgrep -x rustc >/dev/null; do
  sleep 15; waited=$((waited + 15))
  (( waited >= 600 )) && { print -r -- "still compiling — not measuring"; exit 3; }
done
sleep 3
print -r -- "at ${SIZE}, ${SECS}s per picture (waited ${waited}s for the machine)"

run() {
  local label="$1"; shift
  local log="/tmp/res-$label-$SIZE.log"
  local tlog="/tmp/res-$label-$SIZE.time"
  # quiet-run keeps the owner's Space and input alone (verified: frontmost unchanged)
  /usr/bin/time -l ./quiet-run.sh "$SIZE" --play --log-frame-times 5 --run-seconds "$SECS" "$@" >"$log" 2>"$tlog"
  # the engine writes its log to stderr, which is the same file /usr/bin/time wrote to
  local line=$(cat "$log" "$tlog" 2>/dev/null | grep -E "frame time: [0-9.]+ ms mean" | tail -1)
  local ms=$(print -r -- "$line" | sed -nE 's/.*frame time: ([0-9.]+) ms mean.*/\1/p')
  local frames=$(print -r -- "$line" | sed -nE 's/.*over ([0-9]+) frames.*/\1/p')
  # /usr/bin/time -l prints one line: "0.12 real  0.34 user  0.56 sys"
  # fields: "<real> real <user> user <sys> sys"
  local user=$(awk '/ real /{print $3}' "$tlog" | head -1)
  local sys=$(awk '/ real /{print $5}' "$tlog" | head -1)
  local cpu="?"
  if [[ -n "${user:-}" && -n "${sys:-}" && -n "${frames:-}" ]] && (( frames > 0 )); then
    cpu=$(awk -v u="$user" -v s="$sys" -v n="$frames" 'BEGIN{printf "%.2f", (u+s)*1000/n}')
  fi
  print -r -- "  ${label}: wall ${ms:-?} ms/frame ($(printf '%.0f' $((1000.0 / ${ms:-1}))) fps)   CPU ${cpu} ms/frame   ${frames:-?} frames"
}

run enhanced --graphics enhanced --sun-shadows=quality
run vanilla  --graphics vanilla
if (( REFRESH > 0 )); then
  print -r -- "Rungs at ${REFRESH} Hz: $(awk -v r="$REFRESH" 'BEGIN{printf "%.2f / %.2f / %.2f ms = the panel, half, and two-thirds rate", 1000/r, 2000/r, 3000/r}')"
  print -r -- "A wall figure on a rung measured the screen for that frame, not the engine — read CPU ms/frame then."
fi
print -r -- "CPU ms/frame is the engine's own cost; compare that between pictures and sizes."
