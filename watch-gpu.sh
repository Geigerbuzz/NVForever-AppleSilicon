#!/bin/zsh
# watch-gpu.sh — record every nvforever process seen, so a benchmark run can prove whether
# another session was sharing the GPU. Two processes at once make every wall number a
# contention number, and this is the only evidence that survives the run.
#
#   ./watch-gpu.sh START_EPOCH   (loop until that many seconds have passed)
# writes sweep-out/gpu-watch.log lines: epoch npids "pid:ppid pid:ppid ..."
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/sweep-out/gpu-watch.log"
until_epoch="${1:-0}"
: > "$OUT"
while (( $(date +%s) < until_epoch )); do
  pids=()
  for p in $(pgrep -f 'nvforever --data' 2>/dev/null); do
    ppid=$(ps -o ppid= -p $p 2>/dev/null | tr -d ' ')
    pids+=("$p:${ppid:-?}")
  done
  print -r -- "$(date +%s) ${#pids[@]} ${pids[*]}" >> "$OUT"
  sleep 2
done
