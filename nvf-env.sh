#!/bin/zsh
# nvf-env.sh — one place that answers "what is the load order?" for every script here.
#
# Sourced, not run:
#   source nvf-env.sh
#   print -l $NVF_PLUGIN_PATHS      # one absolute path per plugin, masters first
#
# Why this exists: the same lookup was copied into shot.sh, texture-coverage.sh and
# verify-mods.sh, and the copies drifted — one walked the 12 GB overlay once per plugin
# (7 minutes a run instead of 7 seconds), another passed the Courier's Stash masters twice
# (four "duplicate in load order" warnings that looked like broken mods). One walk, one
# dedupe, one truth.
set -u
NVF_HERE="$(cd "$(dirname "${(%):-%N}")" && pwd)"
NVF_BIN="${NVF_BIN:-$NVF_HERE/src/engine/target/release-quick/nvforever}"  # the fresh build (2026-11-20: the installed copy is old)
NVF_DATA="${NVF_DATA:-$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data}"
NVF_SCH="$NVF_HERE/schemas"
NVF_HOME_DIR="${NVF_HOME_DIR:-$HOME/Library/Application Support/NVForever}"
NVF_MODS="${NVF_MODS_DIR:-$NVF_HOME_DIR/mods}"
NVF_PLUGINS_FILE="${NVF_PLUGINS_FILE:-$NVF_HOME_DIR/plugins.txt}"
NVF_BASE_MASTERS=(FalloutNV.esm DeadMoney.esm HonestHearts.esm OldWorldBlues.esm LonesomeRoad.esm
                  GunRunnersArsenal.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm)

# Plugin file name -> absolute path, resolved in the SAME precedence the engine uses
# (fnv_install::mods): files directly in mods/ are the lowest root, then unnamed folders in
# name order, then the folders mods.txt names, read bottom line first so the TOP LINE WINS.
# Later assignment overwrites earlier, so the highest-precedence copy is the one kept. This
# matters: two different mods can ship the same plugin name (IMPACTCompat/IMPACTMain both
# have IMPACT.esp), and a plain `find` order would pick either.
typeset -ga _NVF_NAMED
if [[ -f "$NVF_MODS/mods.txt" ]]; then
  while IFS= read -r l; do
    l="${l#"${l%%[![:space:]]*}"}"; l="${l%"${l##*[![:space:]]}"}"
    [[ -z "$l" || "$l" == \#* ]] && continue
    l="${l##[\*\!\+ ]}"; l="${l#"${l%%[![:space:]]*}"}"
    [[ -n "$l" ]] && _NVF_NAMED+=("$l")
  done < "$NVF_MODS/mods.txt"
fi
typeset -ga _NVF_ORDER
_NVF_ORDER=("$NVF_MODS")
for d in "$NVF_MODS"/*(N/on); do
  (( ${_NVF_NAMED[(Ie)${d:t}]} )) && continue
  _NVF_ORDER+=("$d")
done
for (( i = ${#_NVF_NAMED[@]}; i >= 1; i-- )); do
  for d in "$NVF_MODS"/*(N/on); do
    [[ "${d:t}" == "${_NVF_NAMED[i]}" ]] && { _NVF_ORDER+=("$d"); break }
  done
done
typeset -gA NVF_PLUGIN_PATH
for d in "${_NVF_ORDER[@]}"; do
  while IFS= read -r p; do
    # zsh does not expand a quoted subscript in an assignment; a name with a space still has
    # to survive, so bind it to a variable first.
    b="${p:t}"
    NVF_PLUGIN_PATH[$b]="$p"
  done < <(find "$d" -maxdepth 1 -type f \( -iname '*.esp' -o -iname '*.esm' \) 2>/dev/null)
done

# Base masters that exist, then every enabled plugin, de-duplicated by name (a master can
# be both in the base list and in plugins.txt, which is not an error).
typeset -ga NVF_PLUGIN_PATHS
typeset -gA NVF_SEEN
for n in $NVF_BASE_MASTERS; do
  [[ -f "$NVF_DATA/$n" ]] || continue
  NVF_SEEN[${n:l}]=1
  NVF_PLUGIN_PATHS+=("$NVF_DATA/$n")
done
while IFS= read -r n; do
  [[ -z "$n" ]] && continue
  [[ -n "${NVF_SEEN[${n:l}]:-}" ]] && continue
  NVF_SEEN[${n:l}]=1
  if [[ -f "$NVF_DATA/$n" ]]; then
    NVF_PLUGIN_PATHS+=("$NVF_DATA/$n")
  elif [[ -n "${NVF_PLUGIN_PATH[$n]:-}" ]]; then
    NVF_PLUGIN_PATHS+=("${NVF_PLUGIN_PATH[$n]}")
  fi
done < <(grep '^\*' "$NVF_PLUGINS_FILE" 2>/dev/null | sed 's/^\*//')

# The scene runner's arguments before --screenshot: data, schemas, plugins, quiet.
# Harness runs are never allowed to take the owner's Space, keyboard or mouse: the engine
# creates the window unfocused (it is never the key window) and places it out of the working
# area. Verified 2026-11-17: the frontmost application is unchanged throughout a run.
export NVF_TEST_RUN_UNFOCUSED=1
NVF_COMMON=(--data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif"
            --plugins "${NVF_PLUGIN_PATHS[@]}" --no-overlay --window-at "${NVF_QUIET_AT:-1600,900}"
            --no-sound --no-voice --no-music)
