#!/bin/zsh
# visual-ab.sh — is the picture actually changing? Render a fixed set of scenes and diff them.
#
# The owner's question ("does it look any different?") deserves a number, not an opinion. This
# renders the same scenes, at the same hours and camera, in the enhanced picture, into
# `visual-shots/<label>/`, and compares each frame with `visual-shots/reference/` by pixel
# difference (via BMP, so no image library is needed).
#
#   ./visual-ab.sh reference          # capture the reference set (do this once, before a change)
#   ./visual-ab.sh after-nmc          # capture and diff against the reference
#
# The session must be UNLOCKED: `./display-state.sh` says `awake`. A locked session presents
# nothing, so every frame is the black ghost and the diff would be meaningless (shot.sh rejects
# those anyway, and this script fails rather than comparing them).
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
LABEL="${1:?usage: visual-ab.sh <label>}"
STATE="$("$HERE/display-state.sh" 2>/dev/null | head -1)"
if [[ "$STATE" != awake* ]]; then
  print -r -- "not rendering: $STATE"
  exit 2
fi
export NVF_SHOT_SIZE="${NVF_SHOT_SIZE:-1600x1000}" NVF_SHOT_DELAY="${NVF_SHOT_DELAY:-10}"
OUT="$HERE/visual-shots/$LABEL"
REF="$HERE/visual-shots/reference"
mkdir -p "$OUT"
[[ "$LABEL" == reference ]] && REF="$OUT"

# label|arguments — keep this list short and representative: day, night, a town, the Strip, a vista.
SCENES=(
  "goodsprings-day|--cell Goodsprings --hour 12"
  "goodsprings-night|--cell Goodsprings --hour 22"
  "strip-night|--world TheStripWorldNew --cell 0,0 --hour 21"
  "novac-day|--cell Novac --hour 13 --pos 22800,-34000,7100 --pitch -10"
  "nipton-day|--cell Nipton --hour 15"
  "cemetery-sundown|--cell GSCemetery --hour 18"
)

fail=0
for s in "${SCENES[@]}"; do
  label="${s%%|*}"; args="${s#*|}"
  printf '  %-20s ' "$label"
  if ! "$HERE/shot.sh" "$OUT/$label.png" ${=args} --graphics enhanced --sun-shadows=quality >"$OUT/$label.log" 2>&1; then
    print -r -- "FAILED (no usable frame; see $OUT/$label.log)"
    (( fail++ )); continue
  fi
  print -r -- "ok $(stat -f%z "$OUT/$label.png") bytes"
done

[[ "$LABEL" == reference ]] && { print -r -- "reference set captured in $REF (${fail} failure(s))"; exit $(( fail > 0 )) }

print -r -- "differences against $REF:"
for s in "${SCENES[@]}"; do
  label="${s%%|*}"
  a="$REF/$label.png"; b="$OUT/$label.png"
  [[ -f "$a" && -f "$b" ]] || { print -r -- "  $label: missing frame"; continue; }
  sips -s format bmp "$a" --out /tmp/va.bmp >/dev/null 2>&1
  sips -s format bmp "$b" --out /tmp/vb.bmp >/dev/null 2>&1
  python3 - "$label" <<'PY'
import struct, sys
def pixels(p):
    d = open(p, 'rb').read(); off = struct.unpack_from('<I', d, 10)[0]
    return d[off:]
a, b = pixels('/tmp/va.bmp'), pixels('/tmp/vb.bmp')
n = min(len(a), len(b)); step = max(1, n // 40000)
tot = diff = 0; s = 0
for i in range(0, n, step):
    tot += 1; d = abs(a[i] - b[i]); s += d; diff += (d > 4)
print(f"  {sys.argv[1]:20} mean|diff| {s/tot:6.2f}  pixels changed >4: {100*diff/tot:5.1f}%")
PY
done
print -r -- "frames: $OUT"
