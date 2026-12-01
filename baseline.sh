#!/bin/zsh
# baseline.sh — the native-resolution performance baseline that future batches are judged against.
#
# Runs perf.sh (which rejects throttled runs and takes N samples) over the scenes that matter,
# at the Mac's own resolution, with the real load order, at two anti-aliasing settings. Writes
# baseline.tsv: scene, variant, best/median ms and fps, and whether mods were loaded.
#
#   ./baseline.sh             the full baseline (~15 min)
#   ./baseline.sh quick       one scene, 2 runs, mode "quick" (smoke)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
OUT="$HERE/baseline.tsv"
SIZE="${NVF_BASELINE_SIZE:-3024x1964}"     # the laptop's own panel
RUNS="${NVF_BASELINE_RUNS:-3}"
MODE="${1:-full}"

plugin_args() { print -rl -- "${NVF_PLUGIN_PATHS[@]}" }

run_one() { # label scene-args... -- extra perf args
  local label="$1"; shift
  local perf_args=()
  echo "== $label"
  # perf.sh takes one label, then nvforever args; --plugins and --size are ours to add.
  local out
  out=$("$HERE/perf.sh" "$label" --runs "$RUNS" --size "$SIZE" \
        --plugins "${NVF_PLUGIN_PATHS[@]}" "$@" 2>&1)
  print -r -- "$out" | tail -4
  local summary; summary=$(print -r -- "$out" | grep '=> ')
  local best med
  best=$(print -r -- "$summary" | sed -nE 's/.*best ([0-9.]+) ms \(([0-9]+) fps\).*/\1 \2/p')
  med=$(print -r -- "$summary" | sed -nE 's/.*median ([0-9.]+) ms \(([0-9]+) fps\).*/\1 \2/p')
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$label" "${best% *}" "${best#* }" "${med% *}" "${med#* }" "mods+${EXTRA:-}" >> "$OUT"
}

: > "$OUT"
print "label\tbest_ms\tbest_fps\tmedian_ms\tmedian_fps\tload" >> "$OUT"

if [[ "$MODE" == "quick" ]]; then
  RUNS=2
  run_one "gs-day-msaa4" --cell Goodsprings --hour 12
  exit 0
fi

# The four scenes that matter, at the panel's resolution.
for v in "msaa4|" "msaa1|--msaa 1"; do
  name="${v%%|*}"; extra="${v#*|}"
  EXTRA="$name"
  run_one "goodsprings-day-$name"  --cell Goodsprings --hour 12 ${=extra}
  run_one "novac-day-$name"        --cell Novac --hour 12 ${=extra}
  run_one "strip-day-$name"        --world TheStripWorldNew --cell 0,0 --hour 12 ${=extra}
  run_one "goodsprings-night-$name" --cell Goodsprings --hour 22 ${=extra}
done

# The same scenes without the mods, to put a number on what the modlist itself costs.
EXTRA="base"
run_one "goodsprings-day-base" --cell Goodsprings --hour 12 --plugins "$NVF_DATA/FalloutNV.esm"
run_one "novac-day-base"       --cell Novac --hour 12 --plugins "$NVF_DATA/FalloutNV.esm"

echo
echo "baseline written to $OUT:"
column -t -s $'\t' "$OUT"
