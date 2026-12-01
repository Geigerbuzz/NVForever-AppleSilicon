#!/bin/zsh
# CPU-cost benchmark: separates "how much work a frame costs" from "how long the display
# held it". Wall frame time includes present blocking (and macOS quantises presentation to
# its refresh grid), so it is not a measure of engine cost. This reports:
#
#   wall ms/frame  - what the engine logged (includes presentation)
#   cpu  ms/frame  - cumulative CPU seconds / frames drawn (the work itself)
#   cores          - CPU seconds / wall seconds
#
# usage: ./bench2.sh <label> [extra nvforever args...]
set -u
BIN="${NVF_BIN:-$HOME/Games/NVForever-native/nvforever}"
DATA="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
SCHEMAS="$HOME/Games/NVForever-native/schemas"

label="${1:-run}"; shift || true
args=("$@")
has_size=0; has_cell=0
for a in "${args[@]:-}"; do
  [[ "$a" == "--size" ]] && has_size=1
  [[ "$a" == "--cell" ]] && has_cell=1
done
(( has_cell == 0 )) && args+=(--cell Goodsprings)
(( has_size == 0 )) && args+=(--size 1280x800)

out=$(mktemp -t nvfbench2)
export NVF_TEST_RUN_UNFOCUSED=1
"$BIN" --data "$DATA" --esm-schema "$SCHEMAS/fnv" --nif-schema "$SCHEMAS/nif" \
  --explore --no-sound --no-voice --no-music --run-seconds 20 --log-frame-times 5 \
  "${args[@]}" > "$out" 2>&1 &
pid=$!

sleep 5
t1=$(ps -o time= -p $pid 2>/dev/null | tr -d ' '); w1=$(date +%s)
sleep 12
t2=$(ps -o time= -p $pid 2>/dev/null | tr -d ' '); w2=$(date +%s)
wait $pid

python3 - "$label" "$t1" "$t2" "$((w2-w1))" "$out" <<'EOF'
import sys, re
label, t1, t2, wall, out = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5]
def secs(t):
    if not t: return 0.0
    p = t.split(':')
    return float(p[0])*60 + float(p[1]) if len(p) == 2 else float(t)
text = open(out, errors='replace').read()
lines = re.findall(r'([0-9.]+) ms mean.*?over (\d+) frames', text)
if not lines:
    print(f"{label:<30} NO DATA"); sys.exit(1)
# only the intervals inside the sampling window: use every other one (5 s each), take the
# second half of the run to skip first-load streaming
tail = lines[len(lines)//2:]
wall_ms = sum(float(m) for m, _ in tail) / len(tail)
frames = sum(int(n) for _, n in tail)
cpu = secs(t2) - secs(t1)
cpu_ms = cpu * 1000 / frames if frames else 0
print(f"{label:<30} wall {wall_ms:5.2f} ms | cpu {cpu_ms:5.2f} ms/frame | {cpu/wall:4.2f} cores | {frames} frames")
EOF
rm -f "$out"
