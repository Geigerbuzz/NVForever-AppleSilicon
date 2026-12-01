#!/bin/zsh
# gate.sh — does this modlist deserve to be kept?
#
# Run it after every batch of mods, before you wire the batch into anything. It answers the
# questions that were previously answered by hope:
#
#   1. does the load order survive?  (no plugin left out: missing master, duplicate, or a
#      master that loads after its dependent)
#   2. does a scene render?          (a >250 KB frame, with the black-frame ghost rejected)
#   3. what is shadowed?             (mods whose files another mod supplies instead — the
#      alphabetical-order failures: v5 icons behind v4, Clean Tops behind NMC, MUVAT over
#      the 4K clothing packs)
#   4. how big is the list?          (mod folders, plugins, texture files)
#
# Exit 0 = keep it. Exit 1 = do not build on it.
#
#   ./gate.sh              one scene, ~20 s
#   ./gate.sh novac strip  named scenes as well (Goodsprings is always included)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
OUT="$HERE/gate-out"
mkdir -p "$OUT"
# A screenshot needs a live display. `caffeinate -d` holds one that is already awake but
# does not wake one that is asleep — that is how three perfectly good runs were rejected as
# 16 KB black frames.
caffeinate -u -t 2; sleep 1
caffeinate -d -t 300 & nvf_caff=$!
trap 'kill $nvf_caff 2>/dev/null' EXIT

stamp=$(date +%Y%m%d-%H%M%S)
report="$OUT/gate-$stamp.txt"
fail=0
say() { print -r -- "$@" | tee -a "$report"; }

say "== gate $stamp"
say "binary   $NVF_BIN  ($(stat -f%z "$NVF_BIN" 2>/dev/null | numfmt --to=iec 2>/dev/null || echo '?'))"
say "mods     $(ls -1 "$NVF_MODS" | grep -cv '^mods.txt$') folders"
say "plugins  ${#NVF_PLUGIN_PATHS} files, $(grep -c '^\*' "$NVF_PLUGINS_FILE" 2>/dev/null) enabled"

# Every enabled plugin must resolve to a file the tools can hand the engine. nvf-env drops a
# name it cannot find, and a dropped plugin is content the run silently does not load: the
# Strip Cinematic suite sat enabled-but-nested while the list claimed 154.
typeset -a _missing
typeset -A _have
for _p in $NVF_PLUGIN_PATHS; do _have[${_p:t:l}]=1; done
while IFS= read -r _n; do
  [[ -z "$_n" ]] && continue
  [[ -n "${_have[${_n:l}]:-}" ]] || _missing+=("$_n")
done < <(grep '^\*' "$NVF_PLUGINS_FILE" 2>/dev/null | sed 's/^\*//')
if (( ${#_missing} )); then
  say "FAIL     ${#_missing} enabled plugin(s) have no file: ${(j:, :)_missing}"
  fail=1
else
  say "ok       every enabled plugin resolves to a file"
fi
say "order    $( [[ -f "$NVF_MODS/mods.txt" ]] && echo 'mods.txt (explicit)' || echo 'alphabetical (NO mods.txt)')"

# --- 1 + 2: a real run that renders a frame -------------------------------------------
NVF_BIN="$NVF_BIN" NVF_SHOT_ATTEMPTS=3 "$HERE/shot.sh" "$OUT/gate-$stamp.png" \
  --cell Goodsprings --hour 12 --time-scale 0 >> "$report" 2>&1
if (( $? != 0 )); then
  # Distinguish "the list is broken" from "the screen is off": the run log says whether the
  # engine completed a normal run. A black frame with a completed run and no errors is the
  # display, not the modlist — the gate must not fail a good list because the lid is shut.
  if grep -qE "run finished|exited normally" "$OUT/gate-$stamp.log" 2>/dev/null; then
    say "skip     render check: the engine ran to completion but produced no frame — $(./display-state.sh 2>/dev/null | head -1)"
  else
    say "FAIL     no usable frame and no completed run — the list does not render"
    fail=1
  fi
else
  say "ok       frame $(du -h "$OUT/gate-$stamp.png" | cut -f1)"
fi

log="$OUT/gate-$stamp.log"
dropped=$(grep -c 'warning: plugin' "$log" 2>/dev/null); dropped=${dropped:-0}
errors=$(grep -c ' ERROR ' "$log" 2>/dev/null); errors=${errors:-0}
if (( dropped > 0 )); then
  say "FAIL     $dropped plugin(s) left out of the load order:"
  grep 'warning: plugin' "$log" | sed 's/^/         /' | tee -a "$report"
  fail=1
else
  say "ok       every plugin loads (0 left out)"
fi
(( errors > 0 )) && say "WARN     $errors ERROR line(s) in the run log; see $log"
grep -q 'mods.txt names a folder' "$log" && { say "WARN     mods.txt names a folder that is not installed:"; grep 'mods.txt names a folder' "$log" | sed 's/^/         /' | tee -a "$report"; }

# --- 3: who is shadowed ---------------------------------------------------------------
if [[ -x "$HERE/overlap-report.py" || -f "$HERE/overlap-report.py" ]]; then
  shadowed=$(python3 "$HERE/overlap-report.py" 2>/dev/null | grep -c 'contributes nothing')
  say "note     $shadowed mod(s) supply nothing (shadowed by another mod)"
  python3 "$HERE/overlap-report.py" 2>/dev/null | grep 'contributes nothing' | sed 's/^/         /' | tee -a "$report"
fi

# --- 4: how big ------------------------------------------------------------------------
say "sizes    overlay $(du -sh "$NVF_MODS" 2>/dev/null | cut -f1), free $(df -h /System/Volumes/Data | tail -1 | awk '{print $4}')"
say "report   $report"
say "verdict  $( (( fail )) && echo 'FAIL — do not build on this list' || echo 'PASS')"
exit $fail
