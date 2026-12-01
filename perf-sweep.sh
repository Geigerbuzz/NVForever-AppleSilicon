#!/bin/zsh
# perf-sweep.sh — the native-resolution sweep for the stability/perf evidence run.
#
# Same measurement rules as baseline.sh (everything goes through perf.sh, which rejects
# throttled runs), but it writes perf-sweep.tsv instead of overwriting baseline.tsv, so a
# partial or failed sweep cannot invalidate the recorded baseline, and it keeps every raw
# perf.sh transcript in sweep-out/ for audit.
#
#   ./perf-sweep.sh modded     four scenes x MSAA 4 / MSAA 1, full load order, 3 runs each
#   ./perf-sweep.sh base       Goodsprings + Novac, base game only (reference)
#
# Env: NVF_SWEEP_SIZE (3024x1964), NVF_SWEEP_RUNS (3).
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
OUT="${NVF_SWEEP_OUT:-$HERE/perf-sweep.tsv}"
RAW="${NVF_SWEEP_RAW:-$HERE/sweep-out}"; mkdir -p "$RAW"
SIZE="${NVF_SWEEP_SIZE:-3024x1964}"     # the laptop's own panel: below the 60 Hz cap, so real
RUNS="${NVF_SWEEP_RUNS:-3}"
MODE="${1:-modded}"

run_one() { # label load-tag -- nvforever args...
  local label="$1"; local tag="$2"; shift 2
  local out log
  log="$RAW/${MODE}-${label}-$(date +%H%M%S).log"
  echo "== $label ($(date +%T))"
  out=$("$HERE/perf.sh" "$label" --runs "$RUNS" --size "$SIZE" "$@" 2>&1)
  print -r -- "$out" > "$log"
  print -r -- "$out" | tail -4
  local summary; summary=$(print -r -- "$out" | grep '=> ')
  local best med
  best=$(print -r -- "$summary" | sed -nE 's/.*best ([0-9.]+) ms \(([0-9]+) fps\).*/\1 \2/p')
  med=$(print -r -- "$summary" | sed -nE 's/.*median ([0-9.]+) ms \(([0-9]+) fps\).*/\1 \2/p')
  if [[ -z "$best" || -z "$med" ]]; then
    printf '%s\tINVALID\t\t\t\t%s\n' "$label" "$tag" >> "$OUT"
    return 1
  fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$label" "${best% *}" "${best#* }" "${med% *}" "${med#* }" "$tag" >> "$OUT"
}

[[ -f "$OUT" ]] || print "label\tbest_ms\tbest_fps\tmedian_ms\tmedian_fps\tload" >> "$OUT"

if [[ "$MODE" == "base" ]]; then
  for s in "goodsprings-day|--cell Goodsprings --hour 12" \
           "novac-day|--cell Novac --hour 12"; do
    name="${s%%|*}"; extra="${s#*|}"
    run_one "${name}-base" "base" --plugins "$NVF_DATA/FalloutNV.esm" ${=extra}
  done
  exit 0
fi

for v in "msaa4|" "msaa1|--msaa 1"; do
  name="${v%%|*}"; extra="${v#*|}"
  for s in "goodsprings-day|--cell Goodsprings --hour 12" \
           "novac-day|--cell Novac --hour 12" \
           "strip-day|--world TheStripWorldNew --cell 0,0 --hour 12" \
           "goodsprings-night|--cell Goodsprings --hour 22"; do
    scene="${s%%|*}"; scene_args="${s#*|}"
    run_one "${scene}-${name}" "mods+${name}" \
      --plugins "${NVF_PLUGIN_PATHS[@]}" ${=extra} ${=scene_args}
  done
done

echo
echo "sweep written to $OUT:"
column -t -s $'\t' "$OUT"
