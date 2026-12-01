#!/bin/zsh
# Honest frame-time benchmark. Replaces bench.sh and bench2.sh, which between them were
# fooled four times (see HANDOFF.md): an unfocused window, a fixed clock that overrode
# Time<Real>, duplicate --size arguments, and vsync slots.
#
# What it does NOT do: set NVF_FIXED_FRAME_TIME_MS. That aid overrides Time<Real>, so the
# engine's own frame-time line prints the fixed value back and measures nothing.
#
# What it reports, per run:
#   wall mean / slowest   the engine's real "frame time: X ms mean, Y ms slowest" line
#   1% low               from the engine's --fps counter (NVF_FPS_LOG=1)
#   frames               how many frames that window really drew
# Flags:  SLOT if the mean sits on a 120 Hz display slot (8.33/16.67/20.83/25.0 ms),
#         LOAD if the machine was contended, NOISY if the two runs disagree by >10%.
#
# usage: ./bench3.sh "<label>" [--repeats N] [nvforever args...]
set -u
BIN="${NVF_BIN:-$HOME/Games/NVForever-native/nvforever}"
DATA="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
SCHEMAS="$HOME/Games/NVForever-native/schemas"

label="${1:-run}"; shift || true
repeats=2
args=()
while (( $# )); do
  case "$1" in
    --repeats) repeats="$2"; shift 2 ;;
    *) args+=("$1"); shift ;;
  esac
done

has_size=0; has_cell=0
for a in "${args[@]:-}"; do
  [[ "$a" == "--size" ]] && has_size=1
  [[ "$a" == "--cell" || "$a" == "--world" ]] && has_cell=1
done
(( has_cell == 0 )) && args+=(--cell Goodsprings)
(( has_size == 0 )) && args+=(--size 1280x800)

load1=$(sysctl -n vm.loadavg 2>/dev/null | tr -d '{}' | awk '{print $1}')
(( $(echo "$load1 > 4.0" | bc -l 2>/dev/null || echo 0) )) && echo "  warning: load average $load1 — numbers are contended"

means=()
for r in $(seq 1 "$repeats"); do
  out=$(mktemp -t nvfbench3)
  NVF_TEST_RUN_UNFOCUSED=1 NVF_FPS_LOG=1 "$BIN" --data "$DATA" \
    --esm-schema "$SCHEMAS/fnv" --nif-schema "$SCHEMAS/nif" \
    --explore --no-sound --no-voice --no-music --run-seconds 20 \
    --log-frame-times 5 --fps "${args[@]}" > "$out" 2>&1

  # last frame-time window: real wall time, no fixed clock
  line=$(grep -oE '[0-9.]+ ms mean, [0-9.]+ ms slowest over [0-9]+ frames' "$out" | tail -1)
  mean=$(echo "$line" | awk '{print $1}')
  slow=$(echo "$line" | awk '{print $4}')
  frames=$(echo "$line" | awk '{print $7}')
  low=$(grep -oE '1% low *[0-9.]+' "$out" | tail -1 | awk '{print $3}')
  errs=$(grep -c "ERROR" "$out")

  flag=""
  for slot in 8.33 16.67 20.83 25.00 33.33; do
    (( $(echo "($mean - $slot) < 0.35 && ($slot - $mean) < 0.35" | bc -l 2>/dev/null || echo 0) )) && flag="SLOT"
  done
  (( errs > 0 )) && flag="$flag ERRORS=$errs"

  printf "  run %d: mean %6s ms  slowest %6s ms  1%% low %5s ms  frames %5s  %s\n" \
    "$r" "${mean:---}" "${slow:---}" "${low:---}" "${frames:---}" "$flag"
  means+=("$mean")
  rm -f "$out"
done

if (( ${#means[@]} >= 2 )); then
  a=${means[1]}; b=${means[2]}
  python3 - "$label" "$a" "$b" <<'EOF'
import sys
label, a, b = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
lo, hi = min(a,b), max(a,b)
verdict = "NOISY" if (hi-lo)/lo > 0.10 else "stable"
print(f"  => {label}: {a:.2f}/{b:.2f} ms  ({1000/min(a,b):.0f}-{1000/max(a,b):.0f} fps)  [{verdict}]")
EOF
fi
