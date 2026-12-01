#!/bin/zsh
# capture-my-view.sh — the owner frames the shot; the engine saves it.
#
# Opens the game focused at the Strip (or any cell you pass), with the developer overlay on (it
# shows the position and heading), and takes screenshots at the times below, then quits. Walk or
# fly to the view you want; each timed shot saves itself. No coordinates to type.
#
#   ./capture-my-view.sh                     # the Strip at 21:00, shots at 30/60/90 s
#   ./capture-my-view.sh Novac 13            # any cell, any hour
#
# Output: /tmp/shots/my-view-30.png, -60.png, -90.png
set -u
cd "$(dirname "$0")"
source ./nvf-env.sh
CELL="${1:-}"
HOUR="${2:-21}"
# The owner is going to play this window: it MUST take focus (nvf-env.sh exports the quiet
# setting for harness runs, and an unfocused window receives no mouse input — that is exactly
# what broke the first attempt).
export NVF_TEST_RUN_UNFOCUSED=
mkdir -p /tmp/shots
export NVF_PLAY_TEST_SHOTS="30:/tmp/shots/my-view-30.png,60:/tmp/shots/my-view-60.png,90:/tmp/shots/my-view-90.png"

print -r -- "opening the game focused: ${CELL:-The Strip}, ${HOUR}:00"
print -r -- "walk/fly to the view you want — pictures save at 30 s, 60 s and 90 s, then it quits."
print -r -- "the developer overlay (top left) shows your position and heading."
print -r -- "starts on the Strip street (800,-4000) looking north; if the mouse does not respond,"
print -r -- "click once inside the window to grab it."

if [[ -n "$CELL" ]]; then
  exec "$NVF_BIN" --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
    --plugins "${NVF_PLUGIN_PATHS[@]}" --overlay --no-sound --no-voice --no-music \
    --play --cell "$CELL" --hour "$HOUR" --size 1600x1000 \
    --graphics enhanced --sun-shadows=quality
else
  exec "$NVF_BIN" --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
    --plugins "${NVF_PLUGIN_PATHS[@]}" --overlay --no-sound --no-voice --no-music \
    --play --world TheStripWorldNew --cell 0,0 --hour "$HOUR" --size 1600x1000 \
    --pos "${NVF_START_POS:-800,-4000,1150}" --heading "${NVF_START_HEADING:-0}" --pitch 2 \
    --graphics enhanced --sun-shadows=quality
fi
