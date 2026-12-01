#!/bin/zsh
# shot.sh — take one screenshot, rejecting the known instrument failures.
#
# The renderer is deterministic: the same scene twice gives the same pixels.
# The *environment* is not, and it has produced a black ~16-20 KB frame several
# times (display asleep, window unfocused, machine throttled) with a clean exit
# and no ERROR in the log. Comparing against such a frame manufactures a
# "CONFIRMED" verdict out of nothing.
#
# So: a shot is accepted only when it is a real frame (default >250 KB at
# 1280x800; the ghost is ~16 KB, a real frame 1.6-1.9 MB). A rejected frame is
# deleted and retried — never left on disk for a later comparison to pick up.
#
#   ./shot.sh OUT.png --cell Goodsprings --hour 22        free camera
#   NVF_SHOT_PLAY_AT=10 ./shot.sh OUT.png --play --cell Goodsprings
#       play mode: the window is saved at 10 s by NVF_PLAY_TEST_SHOTS (no
#       --screenshot), so a menu or the Pip-Boy can be the subject.
#
# Env: NVF_BIN, NVF_DATA, NVF_SHOT_SIZE (1280x800), NVF_SHOT_ATTEMPTS (8),
#      NVF_SHOT_MIN_BYTES (250000), NVF_SHOT_DELAY (4 s settle), NVF_SHOT_PLAY_AT.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="${NVF_BIN:-$HERE/nvforever}"
DATA="${NVF_DATA:-$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data}"
SCH="$HERE/schemas"
SIZE="${NVF_SHOT_SIZE:-1280x800}"
ATTEMPTS="${NVF_SHOT_ATTEMPTS:-8}"
MIN_BYTES="${NVF_SHOT_MIN_BYTES:-250000}"
DELAY="${NVF_SHOT_DELAY:-8}"
PLAY_AT="${NVF_SHOT_PLAY_AT:-}"

# Isolated testing: screenshots must never take focus, grab the pointer, switch Space or
# change the display mode. The window is created unfocused; exclusive/borderless full
# screen is refused because it can change the owner's display scaling.
case " $* " in
  *" --window fullscreen "*|*" --window=fullscreen "*|*" --window borderless "*|*" --window=borderless "*)
    print -r -- "shot.sh: refusing to change the display mode; use --size WxH in a window" >&2
    exit 2;;
esac


# The load order is passed explicitly. A `--data` run (a smoke run) loads the base game
# and the DLC masters ONLY — NVForever's plugins.txt is read for a player's start, when
# there is no --data — so a run without --plugins compares vanilla with vanilla, which is
# what the first A/B matrix did: every mod measured at ~0.01% because no mod was loaded.
PLUGINS_FILE="${NVF_PLUGINS_FILE:-$HOME/Library/Application Support/NVForever/plugins.txt}"
MODS_DIR="${NVF_MODS_DIR:-$HOME/Library/Application Support/NVForever/mods}"
BASE_MASTERS=(FalloutNV.esm DeadMoney.esm HonestHearts.esm OldWorldBlues.esm LonesomeRoad.esm
              GunRunnersArsenal.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm)
# Plugin name -> path, from the SAME resolver the engine and the other harness scripts use
# (`nvf-env.sh`: mods/mods.txt precedence, top wins). This script used to walk the overlay with
# `find` and keep the first hit, which is filesystem order — two mods can ship the same plugin
# name (IMPACTCompat/IMPACTMain both have IMPACT.esp), so a shot could render a different plugin
# than a player's start. One walk, not one per plugin: a `find` per plugin over ~50 folders and
# 12 GB of textures cost minutes per run (measured: 7 min per shot, 7 s after the fix).
typeset -A PLUGIN_PATH
if [[ -f "$HERE/nvf-env.sh" ]]; then
  source "$HERE/nvf-env.sh"
# Harness/screenshot runs present on the render thread: the deferred present thread does
# not complete the screenshot copy (measured: shot.sh hangs; 1.7 MB PNG with this off).
export NVF_PRESENT_THREAD=0
  for k in ${(k)NVF_PLUGIN_PATH}; do PLUGIN_PATH[$k]="${NVF_PLUGIN_PATH[$k]}"; done
else
  while IFS= read -r p; do
    b="${p:t}"
    [[ -z "${PLUGIN_PATH[$b]:-}" ]] && PLUGIN_PATH[$b]="$p"
  done < <(find "$MODS_DIR" -maxdepth 2 \( -iname '*.esp' -o -iname '*.esm' \) 2>/dev/null)
fi
load_order() {
  local out=() n
  typeset -A seen
  for n in $BASE_MASTERS; do
    [[ -f "$DATA/$n" ]] || continue
    seen[${n:l}]=1; out+=("$DATA/$n")
  done
  while IFS= read -r n; do
    [[ -z "$n" ]] && continue
    [[ -n "${seen[${n:l}]:-}" ]] && continue      # a master both base and listed
    seen[${n:l}]=1
    if [[ -f "$DATA/$n" ]]; then out+=("$DATA/$n"); continue; fi
    [[ -n "${PLUGIN_PATH[$n]:-}" ]] && out+=("${PLUGIN_PATH[$n]}")
  done < <(grep '^\*' "$PLUGINS_FILE" 2>/dev/null | sed 's/^\*//')
  print -rl -- "${out[@]}"
}
PLUGINS=(${(f)"$(load_order)"})
export NVF_LOAD_ORDER_COUNT=${#PLUGINS}

if (( $# < 2 )); then
  echo "usage: shot.sh OUT.png [nvforever args...]" >&2; exit 2
fi
out="$1"; shift
SHOT_ARGS=("$@" --window-unfocused)
log="${out%.png}.log"
mkdir -p "$(dirname "$out")"

i=1
while (( i <= ATTEMPTS )); do
  rm -f "$out"   # a stale frame must never be read as this run's result
  if [[ -n "$PLAY_AT" ]]; then
    NVF_PLAY_TEST_SHOTS="$PLAY_AT:$out" \
    NVF_TEST_RUN_UNFOCUSED=1 "$BIN" --data "$DATA" --esm-schema "$SCH/fnv" --nif-schema "$SCH/nif" \
      --plugins "${PLUGINS[@]}" --no-overlay \
      --no-sound --no-voice --no-music --size "$SIZE" "${SHOT_ARGS[@]}" --run-seconds $(( ${PLAY_AT%.*} + 4 )) > "$log" 2>&1
  else
    NVF_TEST_RUN_UNFOCUSED=1 "$BIN" --data "$DATA" --esm-schema "$SCH/fnv" --nif-schema "$SCH/nif" \
      --plugins "${PLUGINS[@]}" --no-overlay \
      --no-sound --no-voice --no-music --size "$SIZE" --screenshot-delay "$DELAY" \
      "${SHOT_ARGS[@]}" --screenshot "$out" > "$log" 2>&1
  fi
  rc=$?
  sz=$(stat -f%z "$out" 2>/dev/null || echo 0)
  if (( rc == 0 )) && (( sz >= MIN_BYTES )); then
    printf '    %-46s ok   %s (attempt %d)\n' "$(basename "$out")" "$(du -h "$out" | cut -f1)" "$i"
    # A load order that silently lost plugins makes every comparison meaningless, so say so.
    left=$(grep -c 'warning: plugin' "$log" 2>/dev/null); left=${left:-0}
    (( left > 0 )) && printf '      WARNING: %s plugin(s) left out of the load order; see %s\n' "$left" "$(basename "$log")"
    exit 0
  fi
  printf '    %-46s BAD  %s bytes rc=%d (attempt %d, rejected)\n' \
    "$(basename "$out")" "$sz" "$rc" "$i" >&2
  rm -f "$out"
  (( i++ ))
  sleep 2
done

echo "    FAILED: no usable frame for $(basename "$out") after $ATTEMPTS attempts; see $log" >&2
exit 1
