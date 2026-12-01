#!/bin/zsh
# import-batch.sh — install a batch, gate it, and take out whatever cannot mount.
#
#   ./import-batch.sh "batch 2" "archive.7z|Name" "other.zip|Other" ...
#
# For each mod: `modctl install`. Then `gate.sh`. If the gate says plugins were left out
# (a missing master — the usual cause), the mod whose plugin that is gets removed and the
# gate runs again, so a batch either lands clean or its broken members are dropped with a
# reason. Everything is appended to IMPORT.md.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
LABEL="${1:?usage: import-batch.sh <label> <archive|Name> ...}"; shift
DL="$HERE/downloads-small"
DL2="$HERE/downloads-large"
DL3="$HERE/downloads-visual"
DL4="$HERE/downloads-new"
LOG="$HERE/IMPORT.md"
say() { print -r -- "$@" | tee -a "$LOG"; }

say ""
say "## $LABEL — $(date '+%Y-%m-%d %H:%M')"

installed=()
for pair in "$@"; do
  arc="${pair%%|*}"; name="${pair##*|}"
  f=$(find "$DL" "$DL2" "$DL3" "$DL4" -maxdepth 1 -name "$arc" 2>/dev/null | head -1)
  if [[ -z "$f" ]]; then say "- $name: archive missing ($arc)"; continue; fi
  out=$("$HERE/modctl.sh" install "$f" "$name" 2>&1)
  if print -r -- "$out" | grep -q "INSTALLED"; then
    say "- $name: installed, ships NVSE DLLs (feature inert, content applies)"
  elif print -r -- "$out" | grep -q "installed"; then
    say "- $name: installed"
  else
    say "- $name: NOT installed ($(print -r -- "$out" | head -1))"
    continue
  fi
  installed+=("$name")
done

gate() { "$HERE/gate.sh" 2>&1; }

out=$(gate)
if print -r -- "$out" | grep -q "verdict  PASS"; then
  say "- gate: PASS"
  exit 0
fi

# Take out what cannot mount, one plugin at a time, then gate again.
dropped=$(print -r -- "$out" | grep 'warning: plugin' | sed -nE 's/.*warning: plugin ([^ ]+) left out.*requires master ([^,]+),.*/\1|\2/p')
if [[ -z "$dropped" ]]; then
  say "- gate: FAIL (not a missing master) — see gate-out"
  print -r -- "$out" | grep -E "FAIL|WARN" | sed 's/^/- /' | tee -a "$LOG"
  exit 1
fi
while IFS='|' read -r plugin master; do
  [[ -z "$plugin" ]] && continue
  owner=$(find "$NVF_MODS" -maxdepth 3 -name "$plugin" 2>/dev/null | head -1)
  mod=$(print -r -- "$owner" | sed "s|$NVF_MODS/||; s|/.*||")
  say "- gate: $plugin cannot mount (needs **$master**)"
  if [[ -n "$mod" ]]; then
    "$HERE/modctl.sh" remove "$mod" >/dev/null 2>&1
    say "  removed $mod (needs a master that is not installed)"
  fi
done <<< "$dropped"

out=$(gate)
if print -r -- "$out" | grep -q "verdict  PASS"; then
  say "- gate after removals: PASS"
else
  say "- gate after removals: FAIL — see gate-out"
  exit 1
fi
