#!/bin/zsh
# texture-coverage.sh — which installed mods' textures the engine actually reads.
#
# Runs a handful of scenes with NVF_TRACE_TEXTURES=1 (each .dds read is logged with the
# source that served it), then reports per mod how many of its files were exercised and
# from where. This confirms texture packs independently of whether the difference is
# visible in a single frame: a pack whose files are read is in use; a pack with 0 reads
# means the scene shows none of its content (a scene gap, not a broken mod).
#
# usage: ./texture-coverage.sh [scene-name ...]
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
DATA="${NVF_DATA:-$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data}"
BIN="${NVF_BIN:-$HERE/nvforever}"
SCH="$HERE/schemas"
OUT="$HERE/coverage-out"
mkdir -p "$OUT"

PLUGINS_FILE="${NVF_PLUGINS_FILE:-$HOME/Library/Application Support/NVForever/plugins.txt}"
MODS_DIR="${NVF_MODS_DIR:-$HOME/Library/Application Support/NVForever/mods}"
BASE_MASTERS=(FalloutNV.esm DeadMoney.esm HonestHearts.esm OldWorldBlues.esm LonesomeRoad.esm
              GunRunnersArsenal.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm)
# One walk of the overlay, not one per plugin: a `find` per plugin over ~50 folders and
# 12 GB of textures cost minutes per run (measured: 7 min per shot, 7 s after the fix).
typeset -A PLUGIN_PATH
while IFS= read -r p; do
  b="${p:t}"
  [[ -z "${PLUGIN_PATH[$b]:-}" ]] && PLUGIN_PATH[$b]="$p"
done < <(find "$MODS_DIR" -maxdepth 2 \( -iname '*.esp' -o -iname '*.esm' \) 2>/dev/null)
PLUGINS=()
typeset -A SEEN
for n in $BASE_MASTERS; do
  [[ -f "$DATA/$n" ]] || continue
  SEEN[${n:l}]=1; PLUGINS+=("$DATA/$n")
done
while IFS= read -r n; do
  [[ -z "$n" ]] && continue
  [[ -n "${SEEN[${n:l}]:-}" ]] && continue
  SEEN[${n:l}]=1
  if [[ -f "$DATA/$n" ]]; then PLUGINS+=("$DATA/$n"); continue; fi
  [[ -n "${PLUGIN_PATH[$n]:-}" ]] && PLUGINS+=("${PLUGIN_PATH[$n]}")
done < <(grep '^\*' "$PLUGINS_FILE" 2>/dev/null | sed 's/^\*//')

# name | nvforever scene args
SCENES=(
  "goodsprings|--cell Goodsprings --hour 12"
  "novac|--cell Novac --hour 12"
  "strip|--world TheStripWorldNew --cell 0,0 --hour 12"
  "freeside|--cell -3,27 --pos -11300,110800,4400 --heading 0 --hour 12"
  "redrock|--cell -20,17 --pos -81799,68500,4350 --heading 0 --hour 12"
  "eldorado|--cell 7,2 --pos 30500,9000,4600 --heading 0 --hour 12"
  "tops|--cell TOPSCasino"
  "papakhan|--cell 4BRRCPapasCabin"
  "niptonstation|--cell NiptonTrainStationInterior"
  "hiddenvalley|--cell HiddenValleySim"
  "welcome|--cell -6,19 --pos -20698,78600,4400 --heading 0 --pitch 0 --hour 12"
  "northvegas|--cell -3,28 --pos -9700,114200,4500 --heading 0 --pitch -5 --hour 22"
  "zionsigns|--world NVDLC02ZionCanyon --cell 0,0 --hour 12"
  "lod|--cell -18,0 --pos -71680,2048,8768 --heading 0 --pitch 2 --hour 12"
)

want=("$@")
sel() {
  (( ${#want} == 0 )) && return 0
  local w
  for w in "${want[@]}"; do [[ "$1" == *${w}* ]] && return 0; done
  return 1
}

: > "$OUT/all.log"
for s in "${SCENES[@]}"; do
  IFS='|' read -r name args <<< "$s"
  sel "$name" || continue
  echo "== $name"
  NVF_TRACE_TEXTURES=1 NVF_TEST_RUN_UNFOCUSED=1 "$BIN" --data "$DATA" \
    --esm-schema "$SCH/fnv" --nif-schema "$SCH/nif" --plugins "${PLUGINS[@]}" \
    --no-overlay --no-sound --no-voice --no-music --size 1280x800 \
    ${=args} --time-scale 0 --explore --run-seconds 8 > "$OUT/$name.log" 2>&1
  reads=$(grep -c "texture read" "$OUT/$name.log")
  echo "   $reads textures read"
  cat "$OUT/$name.log" >> "$OUT/all.log"
done

echo
python3 "$HERE/modtexture-report.py" "$OUT/all.log"
