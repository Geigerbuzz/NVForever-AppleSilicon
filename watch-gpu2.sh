#!/bin/zsh
# watch-gpu2.sh — record live nvforever processes (zombies excluded) with their CPU share,
# so a benchmark can prove whether a second session was rendering at the same time.
#
# The first version of this used pgrep alone and counted a `<defunct>` child, which uses no
# GPU: process existence is not evidence of contention, so this records STAT and %cpu too.
#
#   ./watch-gpu2.sh SECONDS_TO_WATCH [outfile]
# writes: epoch nlive "pid:ppid:stat:pcpu ..."
set -u
secs="${1:-600}"
out="${2:-$PWD/sweep-out/gpu-watch2.log}"
end=$(( $(date +%s) + secs ))
mkdir -p "${out:h}"
: > "$out"
while (( $(date +%s) < end )); do
  live=()
  for p in $(pgrep -f 'nvforever --data' 2>/dev/null); do
    read -r stat pcpu ppid < <(ps -o stat= -o pcpu= -o ppid= -p $p 2>/dev/null)
    [[ -z "${stat:-}" ]] && continue
    [[ "${stat:0:1}" == "Z" ]] && continue       # defunct: not rendering
    live+=("$p:${ppid:-?}:${stat}:${pcpu:-?}")
  done
  print -r -- "$(date +%s) ${#live[@]} ${live[*]}" >> "$out"
  sleep 2
done
