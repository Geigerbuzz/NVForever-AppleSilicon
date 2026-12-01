#!/bin/zsh
# cost-sweep.sh — what each part of the picture costs, as frame time at the still native
# Strip view (GPU-bound there, so frame time is GPU time). Variants interleaved, `reps` rounds,
# each a strip-native.sh run; prints a table of p50 per variant and its delta from base.
#
#   ./cost-sweep.sh <tag> <reps> variant…     variant: base | no-<feature> | env:VAR=val | pic:<switch>
#
# Nothing else may run meanwhile (no builds, no tests): on 2026-11-20 a test build during a
# GPU sweep gave the first four variants ~20% fewer frames and slower GPU clocks.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
tag="${1:?tag}"; reps="${2:?reps}"; shift 2
FEATURES=(ambient-occlusion fine-shadows bloom sharpen anisotropic light-shafts water-reflections smaa shadow-filter-hardware)
# GPU busy share from Metal's command-buffer clocks (gpu_busy.rs): not snapped to the display's
# 8.3 ms steps the way frame times are; GPU ms a frame = share x settled mean frame time.
export NVF_METAL_GPU_TIME=5
typeset -A sum n gsum
for r in $(seq 1 $reps); do
  for v in "$@"; do
    feats=($FEATURES); envs=(); extra=()
    case $v in
      no-*) feats=(${feats:#${v#no-}}) ;;
      env:*) envs=(${=v#env:}) ;;  # several VAR=val, space-separated
      pic:*) feats+=(${v#pic:}) ;;
      arg:*) extra=(${=v#arg:}) ;;  # game command-line switches
    esac
    name=${${v//[:=]/_}//NVF_/}
    out=$(env NVF_STRIP_MOVE="1.0:0:0" NVF_STRIP_PICTURE="--graphics-only ${(j:,:)feats}" $envs "$HERE/strip-native.sh" "cs-$tag-$name-$r" "${extra[@]}" 2>&1)
    p50=$(print -r -- "$out" | grep -oE 'settled: .* mean [0-9.]+' | grep -oE '[0-9.]+$')
    log="$HERE/bench-logs/strip-native-cs-$tag-$name-$r.log"
    busy=$(grep -a 'metal gpu busy' "$log" 2>/dev/null | tail -6 | grep -oE 'busy: [0-9.]+' | grep -oE '[0-9.]+' | awk '{s+=$1;n++} END {if(n) printf "%.1f", s/n}')
    void=$(print -r -- "$out" | grep -c '^VOID')
    if [[ -n $p50 && $void == 0 ]]; then
      print -r -- "$name round $r: mean $p50 ms, GPU busy ${busy:-?}%, GPU $(( p50 * ${busy:-0} / 100.0 )) ms a frame"
      gsum[$name]=$(( ${gsum[$name]:-0} + p50 * ${busy:-0} / 100.0 ))
      sum[$name]=$(( ${sum[$name]:-0} + p50 )); n[$name]=$(( ${n[$name]:-0} + 1 ))
    else
      print -r -- "$name round $r: VOID or failed"; print -r -- "$out" | grep -E 'VOID|refus|older|locked|battery' | head -2
    fi
  done
done
print -r -- ""
base=$(( ${sum[base]:-0} / ${n[base]:-1} ))
gbase=$(( ${gsum[base]:-0} / ${n[base]:-1} ))
printf '%-34s %8s %8s %8s %8s\n' variant "mean ms" "vs base" "GPU ms" "vs base"
for v in "$@"; do
  name=${${v//[:=]/_}//NVF_/}
  (( ${n[$name]:-0} )) || { printf '%-34s %8s\n' $name "-"; continue; }
  m=$(( ${sum[$name]} / ${n[$name]} ))
  g=$(( ${gsum[$name]} / ${n[$name]} ))
  printf '%-34s %8.2f %+8.2f %8.2f %+8.2f\n' $name $m $(( m - base )) $g $(( g - gbase ))
done
