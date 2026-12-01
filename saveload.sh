#!/bin/zsh
# saveload.sh — can a save made before this modlist still load, and can we save under it?
#
# The classic corruption vector: plugins added since the save was written. This loads the
# existing save with the current load order, then makes a new save through the pause menu
# and loads *that*, and reports what the engine said each time.
#
#   ./saveload.sh [save-name]      (default: the newest save in NVForever's saves folder)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
OUT="$HERE/saveload-out"; mkdir -p "$OUT"
SAVES="$NVF_HOME_DIR/saves"
if [[ $# -ge 1 ]]; then NAME="$1"; else
  newest="$(ls -t "$SAVES"/*.nvfsave(N) 2>/dev/null | head -1)"   # N: no error when empty
  NAME="${${newest:t}:r}"                                          # basename without .nvfsave
fi
[[ -z "$NAME" ]] && { echo "no save found in $SAVES"; exit 1; }
echo "== loading '$NAME' with ${#NVF_PLUGIN_PATHS} plugins"

"$NVF_BIN" "${NVF_COMMON[@]}" --size 1280x800 --play --load "$NAME" \
  --run-seconds 20 > "$OUT/load.log" 2>&1
rc=$?
echo "  exit $rc"
grep -iE "loaded|load:|save file|position|player at|error" "$OUT/load.log" \
  | grep -viE "loading (screen|cell)s? kept|preload" | head -6 | sed 's/^/   /'

echo "== new game, save through the pause menu"
before=$(ls -t "$SAVES"/*.nvfsave 2>/dev/null | head -1)
# Let the game reach gameplay, open the pause menu (Esc), save, then quit. The aids are
# environment read by the engine, so they belong on the engine's own command line.
NVF_TEST_RUN_UNFOCUSED=1 NVF_PLAY_TEST_KEYS="12:esc" NVF_PLAY_TEST_PAUSE_MENU="14:save" \
  "$NVF_BIN" "${NVF_COMMON[@]}" --size 1280x800 --play --new-game \
  --run-seconds 25 > "$OUT/newsave.log" 2>&1
rc=$?
after=$(ls -t "$SAVES"/*.nvfsave 2>/dev/null | head -1)
echo "  exit $rc"
grep -iE "saved|save" "$OUT/newsave.log" | tail -4 | sed 's/^/   /'
if [[ "$before" != "$after" ]]; then
  echo "  a new save appeared: $(basename "$after")"
  echo "== loading the save we just made"
  "$NVF_BIN" "${NVF_COMMON[@]}" --size 1280x800 --play --load "$(basename "$after" .nvfsave)" \
    --run-seconds 15 > "$OUT/reload.log" 2>&1
  echo "  exit $?"
  grep -iE "loaded|position|error" "$OUT/reload.log" | head -3 | sed 's/^/   /'
else
  echo "  no new save appeared (the pause-menu save needs the menu open first; see the log)"
fi
