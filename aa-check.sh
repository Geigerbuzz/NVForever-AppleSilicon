#!/bin/zsh
# aa-check.sh — the anti-aliasing choice, at the panel's resolution, on the real modlist.
#   ./aa-check.sh        frames in aa-out/ for msaa 4, 2 and 1
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
OUT="$HERE/aa-out"; mkdir -p "$OUT"
SIZE="${NVF_AA_SIZE:-3024x1964}"
for m in 4 2 1; do
  echo "== msaa $m"
  NVF_BIN="$NVF_BIN" NVF_SHOT_SIZE="$SIZE" NVF_SHOT_ATTEMPTS=3 \
    "$HERE/shot.sh" "$OUT/msaa$m.png" --cell Goodsprings --hour 12 --msaa $m --time-scale 0
done
ls -lh "$OUT"/*.png | awk '{print "  ", $9, $5}'
