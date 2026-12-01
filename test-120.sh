#!/bin/zsh
# test-120.sh — the owner's scripted playtest: one command, a fully-equipped Courier at
# Freeside's outside gate, exploring Freeside and the Strip.
#
#   ./test-120.sh                     FreesideExtNorthGate, level 15, Desert Ranger gear
#   ./test-120.sh FreesideExtEastGate the other gate
#   ./test-120.sh TheStripWorldNew    start on the Strip (a worldspace: cell 0,0)
#
# What it does: launches NVForever in play mode at 1600x1000, focused, with the enhanced
# picture through FSR quality (see PLAYTEST-120.md for the measurements), and
# runs one console line a few seconds after the loading screen is down. The items come from
# the engine's own aids (NVF_PLAY_TEST_GIVE / _EQUIP); the console only sets level 15 and
# the seven S.P.E.C.I.A.L. to 5, then closes. The game exits when the owner quits.
#
# Knobs (env, all optional): NVF_TEST120_SIZE=1280x800 changes the window;
# NVF_TEST120_SOUND=1 turns sound on; NVF_TEST120_RUN_SECONDS=45 makes it quit by itself and
# log frame times (for measurements).
#
# Nothing here is a Windows API or a DLL: this is NVForever's own console and script
# functions (SetLevel, SetActorValue from schemas/script/functions.json).
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"

CELL_ARG="${1:-FreesideExtNorthGate}"
SIZE="${NVF_TEST120_SIZE:-1600x1000}"

# The brief's window: 1600x1000 windowed, and it must take focus for the renderer to run at
# its real pace (nvf-env.sh exports NVF_TEST_RUN_UNFOCUSED=1 for harness runs; a play test
# is not one).
unset NVF_TEST_RUN_UNFOCUSED

# A worldspace given as the cell (TheStripWorldNew, WastelandNV): start in its origin cell.
# The Strip is one cell at 0,0 in its own worldspace (PERF.md, the Strip in play mode).
typeset -g WORLD="" CELL="$CELL_ARG"
case "$CELL_ARG" in
  *World|*WorldNew|WastelandNV|NVDLC*)
    WORLD="$CELL_ARG"; CELL="0,0" ;;
esac

# The items, through the engine's own aids (nvf_play::test_aid): GIVE adds to the
# inventory at the start, EQUIP gives one unless carried and equips it. They are more
# direct than console syntax and are applied before the first frame. Verified item FormIDs
# (runtime, masters-first load order):
#   Desert Ranger Combat Armor 0x02010C71 (HonestHearts)
#   Desert Ranger Helmet       0x0201124D (HonestHearts)
#   Anti-Materiel Rifle        0x0008F21C
#   .50 MG Explosive           0x0500085B (GunRunnersArsenal)
#   Stimpak                    0x00015169
#   Caps                       0x0000000F
# The measured-fast profile: gameplay logic at 60 Hz (the original tick), physics and
# animation at the render rate, Hi-Z occlusion on the camera. See PERF.md, 18:20.
# The loadout aids mark a run unattended (no mouse grab); this play test is attended.
export NVF_PLAY_ATTENDED=1
export NVF_GAMEPLAY_HZ=60
export NVF_PLAY_TEST_GIVE="0x0500085B:13,0x00015169:10,0x0000000F:5000"
export NVF_PLAY_TEST_EQUIP="0x02010C71,0x0201124D,0x0008F21C"

# Level and S.P.E.C.I.A.L. have no GIVE/EQUIP aid, so one console line does them, with
# queries that print the result into the run log (the proof: `GetLevel on player >> 15.00`,
# `GetActorValue on player >> 5.00` ×7, `GetItemCount … >> 5000.00`,
# `GetEquipped … >> 1.00`). `;` separates statements inside one line; `close` at the end
# gives the world back the same frame.
LOADOUT=(
  "player.setlevel 15"
  "player.setactorvalue strength 5"
  "player.setactorvalue perception 5"
  "player.setactorvalue endurance 5"
  "player.setactorvalue charisma 5"
  "player.setactorvalue intelligence 5"
  "player.setactorvalue agility 5"
  "player.setactorvalue luck 5"
  "player.getlevel"
  "player.getactorvalue strength"
  "player.getactorvalue perception"
  "player.getactorvalue endurance"
  "player.getactorvalue charisma"
  "player.getactorvalue intelligence"
  "player.getactorvalue agility"
  "player.getactorvalue luck"
  "player.getitemcount 0x0500085B"
  "player.getitemcount 0x00015169"
  "player.getitemcount 0x0000000F"
  "player.getequipped 0x02010C71"
  "player.getequipped 0x0201124D"
  "player.getequipped 0x0008F21C"
  "close"
)
# 4 s after the loading screen comes down: the player and the scripts exist by then, and
# the console opens on the next frame no menu is open.
export NVF_PLAY_TEST_CONSOLE="4:${(j:;:)LOADOUT}"

# The picture, from the measured profile (PERF.md, "PERF PROFILE"): the enhanced effects at
# native resolution, MSAA 1. FSR is deliberately absent: at this window it renders 50-66 %
# of the pixels for the same 20 ms frame, because the frame is CPU-bound (2.6-2.7 cores,
# ~60 ms of processor time per frame), so it only softens the picture. Measured walking:
# 18.0 ms p50 / 25.2 p95 at 1600x1000 (55 fps). Sun shadows cost ~1 ms; keep them.
# This is the ONE place to change the picture. (Saved settings on the settings page win
# over command-line switches, as everywhere in play; there is no NVForever.ini yet, so
# these apply.)
# >>> PERF PROFILE >>>
PICTURE=(--graphics enhanced --msaa 1)
# <<< PERF PROFILE <<<

# Sound is off as in play.sh (the harness's convention); NVF_TEST120_SOUND=1 turns it on.
SOUND=()
[[ "${NVF_TEST120_SOUND:-0}" != 1 ]] && SOUND=(--no-sound --no-voice --no-music)
args=(
  --data "$NVF_DATA"
  --esm-schema "$NVF_SCH/fnv"
  --nif-schema "$NVF_SCH/nif"
  --plugins "${NVF_PLUGIN_PATHS[@]}"
  --no-overlay
  --play
  --cell "$CELL"
  --size "$SIZE"
  "${PICTURE[@]}"
  --occlusion-culling
  "${SOUND[@]}"
  --fps
)
[[ -n "$WORLD" ]] && args+=(--world "$WORLD")
# Uncap presentation. At ~18 ms the frame misses the 16.7 ms slot on this 120 Hz panel and
# vsync shows it every 25 ms — 40 fps — while the engine renders ~55. Off, the frame rate is
# the engine's own; the cost is uneven pacing. NVF_TEST120_VSYNC=1 restores the locked 40.
[[ "${NVF_TEST120_VSYNC:-0}" == 1 ]] || args+=(--no-vsync)
# Face into Freeside: the north gate is on its north edge, so the way in is south.
[[ "$CELL_ARG" == Freeside* ]] && args+=(--heading 180)
# For measuring only: quit by itself and log frame times (never used by the plain command).
if [[ -n "${NVF_TEST120_RUN_SECONDS:-}" ]]; then
  args+=(--run-seconds "$NVF_TEST120_RUN_SECONDS" --log-frame-times 5)
fi

LOG="$HERE/test-120.log"
# One instance keeps the numbers honest: two nvforever processes fight for the GPU and the
# frame rate stops meaning anything (measured 2026-11-18: a second instance doubled frames).
if pgrep -x nvforever >/dev/null 2>&1; then
  print -r -- "Another NVForever is already running. Quit it first: one instance at a time."
  exit 3
fi
print -r -- "NVForever playtest — ${CELL_ARG}${WORLD:+ (world $WORLD, cell $CELL)} — level 15 Courier"
print -r -- "  ${SIZE} windowed, focused; picture: ${(j: :)PICTURE}."
print -r -- "  Measured: Strip 15.2 ms p50 / 66 fps, Freeside 14.5 / 69, 157 plugins, native 1600x1000 — 120 is not reached;"
print -r -- "  main-thread bound; the GPU is ~6 ms and vsync is off so the engine's rate reaches the screen."
print -r -- "  Desert Ranger Combat Armor + Helmet, Anti-Materiel Rifle, 13x .50 MG Explosive, 10 Stimpaks, 5000 caps."
print -r -- "  Quit in the game when done. Run log: $LOG"
print -r -- ""

"$NVF_BIN" "${args[@]}" >"$LOG" 2>&1
code=$?
if (( code == 0 )); then
  print -r -- "Run ended normally."
else
  print -r -- "The run ended with status $code; the log is $LOG"
fi
exit $code
