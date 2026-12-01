#!/bin/zsh
# gpu-trace.sh — per-pass GPU time per real game frame, from one isolated still-camera Strip run.
#
#   ./gpu-trace.sh <label> [VAR=value ...]      e.g. ./gpu-trace.sh lights-off NVF_DEBUG_LIGHTS=off
#
# Runs strip-native.sh (still camera, native, enhanced + SMAA), attaches a 4 s Metal System
# Trace after the scene has settled, counts the game's own frames in that window from its frame
# telemetry, and prints gpu-passes.py's table normalised to those frames. Output and trace go
# to bench-logs/gpu-<label>.{txt,trace}.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
label="${1:?label}"; shift
OUT="$HERE/bench-logs/gpu-$label"
rm -rf "$OUT.trace"
# The fresh build by default (the installed ./nvforever is an older copy; 2026-11-20 a trace
# measured it by mistake). NVF_BIN=… among the VAR=value arguments overrides.
BIN_DEFAULT="$HERE/src/engine/target/release-quick/nvforever"
( env NVF_BIN="${NVF_BIN:-$BIN_DEFAULT}" NVF_STRIP_MOVE="1.0:0:0" NVF_STRIP_RUN=60 "$@" "$HERE/strip-native.sh" "gpu-$label" > "$OUT.run" 2>&1 ) &
for i in {1..60}; do p=$(pgrep -x nvforever) && break; sleep 1; done
[[ -z "${p:-}" ]] && { print -r -- "gpu-trace.sh: the game did not start"; cat "$OUT.run"; exit 1; }
sleep 30
t0=$(date +%s)
xcrun xctrace record --template 'Metal System Trace' --attach "$p" --time-limit 4s --output "$OUT.trace" > "$OUT.xctrace.log" 2>&1 \
  || { print -r -- "gpu-trace.sh: xctrace record failed:"; tail -5 "$OUT.xctrace.log"; }
# xctrace leaves its kernel-trace scratch (~1 GB a recording) in the temp folder; on
# 2026-11-20 nine of them filled the disk mid-sweep. Remove ours once the recording ends.
find "${TMPDIR:-/tmp}" -maxdepth 1 -name 'instruments*.ktrace' -user "$USER" -mmin -10 -delete 2>/dev/null
while pgrep -x nvforever >/dev/null; do sleep 2; done
tail -1 "$OUT.run"
xcrun xctrace export --input "$OUT.trace" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' > "$OUT.xml" 2>/dev/null
f=$(ls -t "$HOME/Library/Application Support/NVForever/logs"/frame-telemetry-*.jsonl | head -1)
N=$(python3 -I - "$f" "$t0" <<'EOF'
import json, sys, datetime
lines = [json.loads(l) for l in open(sys.argv[1])]
h = lines[0]
st = datetime.datetime.strptime(h["started_at_utc"][:26] + "Z", "%Y-%m-%dT%H:%M:%S.%fZ").replace(tzinfo=datetime.timezone.utc).timestamp()
t0 = int(sys.argv[2])
print(sum(1 for l in lines if l.get("type") == "frame" and t0 <= st + l["t_ns"] / 1e9 <= t0 + 4))
EOF
)
GPU_FRAMES=$N python3 -I "$HERE/gpu-passes.py" "$OUT.xml" | tee "$OUT.txt" | head -25
rm -f "$OUT.xml"
