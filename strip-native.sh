#!/bin/zsh
# strip-native.sh — the rescue session's one gate: an ISOLATED run on the Strip at native
# 3024x1964, all plugins from plugins.txt, enhanced picture, no vsync, frame telemetry.
#
#   ./strip-native.sh <label> [extra engine args...]
#
# Prints the telemetry trailer (gameplay p50/p95/p99) and keeps the run log in
# bench-logs/strip-native-<label>.log. Unfocused, windowed, never grabs input
# (background-run.sh + NVF_FOCUS_GUARD=2). One instance at a time.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
label="${1:?label}"; shift
LOG="$HERE/bench-logs/strip-native-$label.log"
mkdir -p "$HERE/bench-logs"
if pgrep -x nvforever >/dev/null 2>&1; then
  print -r -- "strip-native.sh: another NVForever is running; one instance at a time" >&2; exit 3
fi
export NVF_GAMEPLAY_HZ="${NVF_GAMEPLAY_HZ:-60}"
# Warm-up: the scene's models, textures and HUD text stream in for a while after the game
# starts (longer with the big Strip overhauls and a cold file cache; owner's observation
# 2026-11-20: runs measured the loading). Telemetry records warm-up + measure seconds, and
# the trailer's "settled" line is computed from the frames after the warm-up only.
# The capture runs from launch, so it holds the loading too (with the overhauls ~35 s,
# 2026-11-20): it covers the whole run, and the numbers are the frames from WARMUP seconds
# after the first gameplay frame on (about MEASURE seconds of them).
# Halved 2026-11-20 (owner): frame times are flat from ~10 s after the first gameplay frame,
# and near the end of a long run the idle third-person camera starts, a different picture.
# The game is in gameplay within ~10 s of launch on a warm file cache.
WARMUP="${NVF_STRIP_WARMUP:-15}"
MEASURE="${NVF_STRIP_SECONDS:-35}"
RUN="${NVF_STRIP_RUN:-$(( 20 + WARMUP + MEASURE ))}"
export NVF_PLAY_TEST_FRAME_TELEMETRY="$(( RUN - 5 ))"
export NVF_PLAY_TEST_FRAME_TELEMETRY_GPU="${NVF_STRIP_GPU:-0}"
export NVF_PLAY_TEST_MOVE="${NVF_STRIP_MOVE:-1.0:0:0}"  # still by default (facing south a walk ends in the gate)
export NVF_FOCUS_GUARD=2 NVF_RUN_LOG="$LOG" NVF_FPS_LOG="${NVF_FPS_LOG:-10}"  # the on-screen counter, logged as shown
# Flags only some builds have (the old `features` branch's Hi-Z occlusion): passed when the
# binary lists them, so one script measures both trees.
# The fresh build by default: the installed ./nvforever is an older copy, and on 2026-11-20
# two sweeps measured it by mistake. NVF_BIN overrides (and is passed on to the game launch).
BIN_USED="${NVF_BIN:-$HERE/src/engine/target/release-quick/nvforever}"
export NVF_BIN="$BIN_USED"
# Refuse a stale binary: one older than the source tree's last commit or any uncommitted
# source change measures old code (a killed build left one in place on 2026-11-19 and a run
# "measured" a change that was not in it). NVF_STRIP_ANY_BINARY=1 skips the check (A/B runs
# of an older binary on purpose).
SRC="$HERE/src"
if [[ "${NVF_STRIP_ANY_BINARY:-0}" != 1 && -d "$SRC/.git" && "$BIN_USED" == "$SRC"/* ]]; then
  bin_t=$(stat -f %m "$BIN_USED")
  # The newest modification time among the shader and Rust files the last commit touched and
  # any uncommitted ones (a commit made after the build, with no edit, is not newer code).
  src_t=0
  for f in $(git -C "$SRC" diff --name-only HEAD~1 HEAD -- '*.rs' '*.wesl' '*.wgsl' 2>/dev/null) $(git -C "$SRC" diff --name-only HEAD -- '*.rs' '*.wesl' '*.wgsl' 2>/dev/null); do
    t=$(stat -f %m "$SRC/$f" 2>/dev/null || echo 0); (( t > src_t )) && src_t=$t
  done
  if (( bin_t < src_t )); then
    print -r -- "strip-native.sh: $BIN_USED is older than the source ($(date -r $bin_t '+%H:%M') < $(date -r $src_t '+%H:%M')): build it first" >&2
    exit 4
  fi
fi
# Refuse to measure with the screen locked: macOS then stops compositing the window, and the
# game draws black frames that look fast (2026-11-19: 12.8 ms "frames", black screenshots).
# NVF_STRIP_ATTRIBUTION=1 runs anyway, for CPU attribution only (a `sample` of the main thread's
# systems): their relative costs hold, frame times do not, and the run says so.
if ioreg -l -d1 2>/dev/null | grep -q '"CGSSessionScreenIsLocked"=Yes'; then
  if [[ "${NVF_STRIP_ATTRIBUTION:-0}" != 1 ]]; then
    print -r -- "strip-native.sh: the screen is locked: frames are not drawn; unlock it to measure" >&2
    exit 6
  fi
  print -r -- "WARNING: screen locked: CPU attribution only, frame times are void"
fi
# Refuse to measure on battery: macOS caps the M2 Pro's power as the charge falls (on
# 2026-11-19 the same binary ran 30 ms at ~60% and 80-200 ms at 16%, startup included).
# NVF_STRIP_ON_BATTERY=1 measures anyway (and says so).
if pmset -g batt | grep -q "Battery Power"; then
  if [[ "${NVF_STRIP_ON_BATTERY:-0}" != 1 && "${NVF_STRIP_ATTRIBUTION:-0}" != 1 ]]; then
    print -r -- "strip-native.sh: on battery ($(pmset -g batt | grep -oE '[0-9]+%')): plug in the charger; numbers on battery are not comparable" >&2
    exit 5
  fi
  print -r -- "WARNING: measuring on battery ($(pmset -g batt | grep -oE '[0-9]+%'))"
fi
print -r -- "binary: $BIN_USED ($(date -r $(stat -f %m "$BIN_USED") '+%Y-%m-%d %H:%M')), source $(git -C "$SRC" rev-parse --short HEAD 2>/dev/null)"
# The picture: enhanced + SMAA (the owner requires AA; SMAA measured free at native, MSAA 2x
# cost ~15 ms, 2026-11-19) unless NVF_STRIP_PICTURE says otherwise, e.g.
#   NVF_STRIP_PICTURE="--graphics enhanced --msaa 4"
#   NVF_STRIP_PICTURE="--graphics-only ambient-occlusion,fine-shadows,bloom,sharpen,anisotropic,light-shafts,water-reflections,smaa"
# (the second is enhanced's seven switches plus SMAA; screen AA is not part of `enhanced`).
PICTURE="${NVF_STRIP_PICTURE:---graphics-only ambient-occlusion,fine-shadows,bloom,sharpen,anisotropic,light-shafts,water-reflections,smaa,shadow-filter-hardware}"
# Vsync off by default (headroom); NVF_STRIP_VSYNC=1 measures with it, as the owner plays.
VSYNC="--no-vsync --log-frame-times 5"
# --log-frame-times turns vsync off by itself (frame_pace), so a vsync run leaves it out;
# frame telemetry still records every frame.
[[ "${NVF_STRIP_VSYNC:-0}" == 1 ]] && VSYNC=""
OPT=()
# Where the run starts: the Strip spot unless NVF_STRIP_WHERE says otherwise (e.g. an
# interior: NVF_STRIP_WHERE="--cell QASmoke").
WHERE="${NVF_STRIP_WHERE:---world TheStripWorldNew --cell StripTops --hour 21 --pos=-160,3600,1150 --heading 180 --pitch 0}"
# Occlusion culling only when asked (NVF_STRIP_OCCLUSION=1) and the binary has the flag: an
# unmeasured option must not ride along in every run.
[[ "${NVF_STRIP_OCCLUSION:-0}" == 1 ]] && "$BIN_USED" --help 2>/dev/null | grep -q -- '--occlusion-culling' && OPT+=(--occlusion-culling)
# The lock is watched for the whole run, not only at launch: on 2026-11-20 the screen locked
# a minute into a run, and its black frames (12.8 ms) were reported as "80 fps".
LOCKED_FLAG="$(mktemp -t nvf-locked)"; rm -f "$LOCKED_FLAG"
( while sleep 3; do
    ioreg -l -d1 2>/dev/null | grep -q '"CGSSessionScreenIsLocked"=Yes' && { : > "$LOCKED_FLAG"; break; }
  done ) &
LOCK_WATCH=$!
"$HERE/background-run.sh" \
  --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
  --plugins "${NVF_PLUGIN_PATHS[@]}" --no-overlay \
  --play ${=WHERE} \
  ${=PICTURE} "${OPT[@]}" ${=VSYNC} \
  --no-sound --no-voice --no-music --no-messages \
  --fps --run-seconds "$RUN" "$@"
rc=$?
kill $LOCK_WATCH 2>/dev/null
print -r -- "== $label (exit $rc)"
if [[ -e "$LOCKED_FLAG" && "${NVF_STRIP_ATTRIBUTION:-0}" != 1 ]]; then
  rm -f "$LOCKED_FLAG"
  print -r -- "VOID: the screen locked during the run: frames were not drawn; its numbers do not count"
  exit 7
fi
grep -E 'left out:.*plugin|plugin .* left out' "$LOG" | head -5
grep -E 'frame telemetry: .*complete|stress frame percentiles' "$LOG" | sed -E 's/^.*(gameplay p50|stress frame)/\1/'
# Numbers count only from settled frames: on 2026-11-19 a stalled run's "p50 25.7 ms" (478
# frames in 40 s) cost a day, and on 2026-11-20 runs measured the scene still loading.
tele=$(grep -E 'frame telemetry: .*complete' "$LOG" | sed -E 's/\x1b\[[0-9;]*m//g' | tail -1)
# The settled numbers: frames after the warm-up only (settled-stats.py).
cap=$(print -r -- "$tele" | grep -oE 'frame-telemetry-[^ ]*\.jsonl' | head -1)
cap="$HOME/Library/Application Support/NVForever/logs/$cap"
if [[ -n "$cap" && -f "$cap" ]]; then
  python3 -I "$HERE/settled-stats.py" "$cap" "$WARMUP" || print -r -- "VOID: no settled frames; its numbers do not count"
else
  print -r -- "VOID: no telemetry capture"
fi

