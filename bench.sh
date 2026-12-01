#!/bin/zsh
# bench.sh — the one-launch roaming benchmark: Freeside at the gate, then the Strip.
#
#   ./bench.sh <label> <config-args...>
#   ./bench.sh enhanced-msaa1 --graphics enhanced --msaa 1   (bench adds --play itself)
#
# One launch, ~75 s: the player walks a navmesh route inside FreesideWorld (25 s at the
# player's own run speed, steered by LOOK along the path), then the console's `cow` takes
# them to TheStripWorldNew and `setpos` puts them at (800, -8000, 1150) on the boulevard,
# and they walk 16 s north. No static shots, no repeats.
#
# Instruments, all inside that launch:
#   NVF_PLAY_TEST_FRAME_TELEMETRY=60  per-frame records with the engine's own phase
#                                     (startup/loading/gameplay) and the trailer's
#                                     p50/p95/p99/slowest-1% per phase (frame_telemetry)
#   ..._GPU=1                         render and GPU observations (says so when the
#                                     adapter has no timestamps)
#   --log-frame-times 5               the engine's own window means, in the run log
#   player.getpos x|y|z               position proof at intervals
#   NVF_PLAY_TEST_SHOTS               a checkpoint picture mid-walk in each area
# The window is activated: Bevy's unfocused mode paces at 60 Hz (bevy_winit game()),
# which would hide everything under 16.7 ms.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="${NVF_BIN:-$HERE/nvforever}"
DATA="$HERE/../../Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
DATA="${NVF_DATA:-$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data}"
SCH="$HERE/schemas"
SHOTS="${NVF_BENCH_SHOTS:-/tmp/bench-shots}"
mkdir -p "$SHOTS" "$HERE/bench-logs"

label="${1:?label}"; shift
config="$*"

# The two routes: Freeside from the navmesh path, the Strip straight up the boulevard
# from where `setpos` puts the player (the navmesh there zigzags over a plaza).
eval "$(python3 "$HERE/bench-route.py" "$HERE/bench-routes/freeside.json" --duration 25 --start 0 --pitch 0 --stop 2>/dev/null | grep -E '^(LOOK|MOVE|SECONDS)=' | sed -E 's/^(LOOK|MOVE|SECONDS)=(.*)$/\1="\2"/')"
FS_LOOK="$LOOK"; FS_MOVE="$MOVE"; FS_SECS="${SECONDS%.*}"
ST_START=$(( FS_SECS + 9 ))          # after `cow` and `setpos`
ST_STOP=$(( ST_START + 16 ))
LOOK="$FS_LOOK,$ST_START.0:0:2,${ST_STOP}.0:0:2"
MOVE="$FS_MOVE,${ST_START}.0:1:0,${ST_STOP}.0:0:0"
export NVF_PLAY_TEST_LOOK="$LOOK"
export NVF_PLAY_TEST_MOVE="$MOVE"
export NVF_PLAY_AIDS_FROM_SCRIPTS=1
export NVF_PLAY_TEST_FRAME_TELEMETRY=60
export NVF_PLAY_TEST_FRAME_TELEMETRY_GPU=1
export NVF_PLAY_TEST_SHOTS="12:$SHOTS/$label-freeside.png,$(( ST_START + 8 )):$SHOTS/$label-strip.png"
# Position proof: three samples in Freeside, one on arrival at the Strip, two while walking
# it. Each line ends with `close` (an open console pauses the world).
gp() { print -r -- "player.getpos x;player.getpos y;player.getpos z;close"; }
FS_START=(-1831 3814 1040)   # the Freeside navmesh path's first point (bench-routes/freeside.json)
export NVF_PLAY_TEST_CONSOLE="1:player.setpos x ${FS_START[1]};player.setpos y ${FS_START[2]};player.setpos z ${FS_START[3]};close;2:$(gp);10:$(gp);20:$(gp);$(( FS_SECS + 3 )):cow TheStripWorldNew 0 -2;close;$(( ST_START - 2 )):player.setpos x 800;player.setpos y -8000;player.setpos z 1150;close;$(( ST_START + 2 )):$(gp);$(( ST_START + 10 )):$(gp);$(( ST_STOP + 3 )):$(gp)"
export NVF_TEST_RUN_UNFOCUSED=1

source "$HERE/nvf-env.sh"
export NVF_TEST_RUN_UNFOCUSED=1

waited=0
while :; do
  if mkdir /tmp/nvf-game.lock 2>/dev/null; then
    if ! pgrep -x nvforever >/dev/null 2>&1; then break; fi
    rmdir /tmp/nvf-game.lock 2>/dev/null
  fi
  sleep 10; waited=$((waited + 10))
  if (( waited >= 1200 )); then print -r -- "$label: machine busy after ${waited}s"; exit 3; fi
done
trap 'rmdir /tmp/nvf-game.lock 2>/dev/null' EXIT INT TERM

stamp=$(date +%Y%m%d-%H%M%S)
log="$HERE/bench-logs/${label//[^A-Za-z0-9._-]/_}-$stamp.log"
tel_before=$(ls -t "$HOME/Library/Application Support/NVForever/logs"/frame-telemetry-*.jsonl 2>/dev/null | head -1)
{
  print -r -- "label: $label  config: $config  waited ${waited}s"
  print -r -- "LOOK=$NVF_PLAY_TEST_LOOK"
  print -r -- "MOVE=$NVF_PLAY_TEST_MOVE"
} > "$log"

/usr/bin/time -l "$BIN" --data "$DATA" --esm-schema "$SCH/fnv" --nif-schema "$SCH/nif" \
  --plugins "${NVF_PLUGIN_PATHS[@]}" --no-overlay --no-sound --no-voice --no-music \
  --play --window windowed --window-unfocused --world FreesideWorld --cell=0,0 --heading 215 --size "${NVF_BENCH_SIZE:-1600x1000}" \
  --log-frame-times 5 --run-seconds 75 $=config >>"$log" 2>&1 &
timepid=$!
sleep 5
gpid=$(pgrep -P $timepid -x nvforever || true)
[[ -z "${gpid:-}" ]] && gpid=$(pgrep -x nvforever | head -1)
wait $timepid; rc=$?
rmdir /tmp/nvf-game.lock 2>/dev/null; trap - EXIT
print -r -- "isolated: unfocused window, no cursor grab, no display-mode change" >> "$log"

tel=$(ls -t "$HOME/Library/Application Support/NVForever/logs"/frame-telemetry-*.jsonl 2>/dev/null | head -1)
print -r -- "telemetry: $tel"
if grep -q "^error:" "$log"; then
  print -r -- "  FAILED: the run did not start (the log says: $(grep -m1 '^error:' "$log"))"
  exit 4
fi
if [[ -z "$tel" || "$tel" == "${tel_before:-}" ]]; then
  print -r -- "  FAILED: no telemetry from this run; refusing to analyse an older file"
  exit 4
fi
python3 "$HERE/bench-analyze.py" "${tel:-/dev/null}" "$log" "$label" "$config"
code=$?
print -r -- "  run log: $log"
exit $code
