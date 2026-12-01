#!/bin/zsh
# The definitive frame-cost harness. Supersedes bench.sh / bench2.sh / bench3.sh, which were
# each fooled in a different way (documented in HANDOFF.md): an unfocused window, a fixed
# clock that overrode Time<Real>, duplicate arguments, and single-sample variance.
#
# Rules it enforces:
#   1. No NVF_FIXED_FRAME_TIME_MS. That aid overrides Time<Real>, so the engine's own frame-time
#      line echoes the fixed value and measures nothing.
#   2. N runs, not one. A single sample of this engine on a shared machine is not a measurement.
#   3. Throttled runs are REJECTED, not averaged: fewer than 0.5 cores of CPU across a 10 s
#      window means the process was waiting on the compositor, so its wall time is the display's.
#   4. Reports the MINIMUM valid wall (capability: what the engine can do) and the median
#      (typical), plus CPU ms/frame for the valid runs.
#
# usage: ./perf.sh "<label>" [--runs N] [nvforever args...]
set -u
BIN="${NVF_BIN:-$HOME/Games/NVForever-native/nvforever}"
DATA="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
SCHEMAS="$HOME/Games/NVForever-native/schemas"

label="${1:-run}"; shift || true
runs=3
args=()
while (( $# )); do
  case "$1" in
    --runs) runs="$2"; shift 2 ;;
    *) args+=("$1"); shift ;;
  esac
done

has_cell=0; has_size=0
for a in "${args[@]:-}"; do
  [[ "$a" == "--cell" || "$a" == "--world" ]] && has_cell=1
  [[ "$a" == "--size" ]] && has_size=1
done
(( has_cell == 0 )) && args+=(--cell Goodsprings)
(( has_size == 0 )) && args+=(--size 1280x800)

walls=(); cpus=(); used=(); rejected=0
for r in $(seq 1 "$runs"); do
  out=$(mktemp -t nvfperf)
  NVF_TEST_RUN_UNFOCUSED=1 "$BIN" --data "$DATA" \
    --esm-schema "$SCHEMAS/fnv" --nif-schema "$SCHEMAS/nif" \
    --explore --no-sound --no-voice --no-music --run-seconds 20 \
    --log-frame-times 5 "${args[@]}" > "$out" 2>&1 &
  pid=$!
  sleep 5; t1=$(ps -o time= -p $pid 2>/dev/null | tr -d ' '); w1=$(date +%s)
  sleep 12; t2=$(ps -o time= -p $pid 2>/dev/null | tr -d ' '); w2=$(date +%s)
  wait $pid 2>/dev/null

  wall=$(grep -oE '[0-9.]+ ms mean' "$out" | tail -1 | awk '{print $1}')
  read -r cpu cores <<< "$(python3 - "$t1" "$t2" "$((w2-w1))" "$out" <<'EOF'
import sys, re
def secs(t):
    if not t: return 0.0
    p = t.split(':')
    return float(p[0])*60 + float(p[1]) if len(p) == 2 else float(t)
t1, t2, wall_secs, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
text = open(out, errors='replace').read()
lines = re.findall(r'([0-9.]+) ms mean.*?over (\d+) frames', text)
tail = lines[len(lines)//2:]
frames = sum(int(n) for _, n in tail)
cpu = secs(t2) - secs(t1)
print(f"{cpu*1000/frames if frames else 0:.2f} {cpu/wall_secs if wall_secs else 0:.2f}")
EOF
)"
  rm -f "$out"

  if [[ -z "${wall:-}" ]] || (( $(echo "${cores:-0} < 0.5" | bc -l) )); then
    printf "  run %d: rejected (throttled: cores=%s wall=%s)\n" "$r" "${cores:-?}" "${wall:-?}"
    rejected=$((rejected+1))
  else
    printf "  run %d: %6s ms  cpu %6s ms/frame  %5s cores  (~%d fps)\n" \
      "$r" "$wall" "${cpu:-?}" "${cores:-?}" "$(python3 -c "print(round(1000/$wall))")"
    walls+=("$wall"); cpus+=("${cpu:-0}")
  fi
done

if (( ${#walls[@]} == 0 )); then
  echo "  => $label: NO VALID RUN ($rejected rejected)"; exit 1
fi
python3 - "$label" "$rejected" "${walls[@]}" <<'EOF'
import sys, statistics
label, rejected = sys.argv[1], int(sys.argv[2])
w = sorted(float(x) for x in sys.argv[3:])
med = statistics.median(w)
print(f"  => {label}: best {w[0]:.2f} ms ({1000/w[0]:.0f} fps) | median {med:.2f} ms "
      f"({1000/med:.0f} fps) | {len(w)} valid, {rejected} rejected")
# macOS presents at the display's refresh and does not read present modes, so an uncapped
# run is still held to ~16.67 ms (60 Hz) at any window size — measured at 320x200. A result
# sitting on that number measured the screen, not the engine: raise the resolution (or the
# load) until it drops below, or read CPU ms/frame instead.
if all(abs(x - 16.67) < 0.15 for x in w):
    print("     CAUTION: sitting on 16.67 ms = the display's 60 Hz, not a capability figure")
EOF
