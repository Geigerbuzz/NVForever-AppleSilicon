#!/bin/zsh
# snapshot.sh — freeze the modlist and the engine, so "go back to the working state" is one
# command instead of a rebuild from memory.
#
#   ./snapshot.sh                 write snapshots/<timestamp>/
#   ./snapshot.sh list            what snapshots exist
#   ./snapshot.sh show <id>       print its manifest
#   ./snapshot.sh diff <id>       what changed since that snapshot (order, plugins, mods)
#   ./snapshot.sh restore <id>    put back plugins.txt + mods.txt (the list and its order)
#
# What a snapshot contains: the load order, the overlay precedence, a per-mod manifest
# (folder, file count, size, plugins it registers), the engine's git revision and binary
# hash. It does NOT copy mod files: the overlay is 15 GB and the archives are deleted after
# install, so a snapshot restores the *list and order*, not the content. Treat the mods
# folder as the thing you never delete.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
SNAPS="$HERE/snapshots"
mkdir -p "$SNAPS"

manifest() { # $1 = output file
  {
    print "# NVForever modlist manifest, $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    print "# engine: $(git -C /Users/dora/Games/NVForever-native/src rev-parse --short HEAD 2>/dev/null || echo unknown)"
    print "# binary: $(shasum -a 256 "$NVF_BIN" 2>/dev/null | cut -d' ' -f1)"
    print "# format: folder<TAB>files<TAB>bytes<TAB>plugins"
    for d in "$NVF_MODS"/*(N/); do
      local n="${d:t}" files bytes plugs
      files=$(find "$d" -type f | wc -l | tr -d ' ')
      bytes=$(du -sk "$d" | cut -f1)
      plugs=$(tr '\n' ',' 2>/dev/null < "$d/.modctl-plugins"); plugs=${plugs%,}
      print -r -- "$n\t$files\t$bytes\t$plugs"
    done
  } > "$1"
}

case "${1:-write}" in
  write|"")
    id=$(date +%Y%m%d-%H%M%S); dir="$SNAPS/$id"; mkdir -p "$dir"
    cp "$NVF_PLUGINS_FILE" "$dir/plugins.txt" 2>/dev/null
    cp "$NVF_MODS/mods.txt" "$dir/mods.txt" 2>/dev/null
    manifest "$dir/manifest.tsv"
    du -sh "$NVF_MODS" 2>/dev/null | awk '{print $1}' > "$dir/overlay-size"
    df -h /System/Volumes/Data | tail -1 | awk '{print $4}' > "$dir/free-space"
    print "snapshot $id"
    print "  $(wc -l < "$NVF_PLUGINS_FILE" 2>/dev/null) plugins, $(grep -c '' "$dir/manifest.tsv") manifest lines, overlay $(cat "$dir/overlay-size" 2>/dev/null)"
    print "  $dir"
    ;;
  list)
    for d in "$SNAPS"/*(N/); do
      printf "%-18s %4s plugins  overlay %-6s %s\n" "${d:t}" \
        "$(wc -l < "$d/plugins.txt" 2>/dev/null | tr -d ' ')" \
        "$(cat "$d/overlay-size" 2>/dev/null)" \
        "$(sed -n '2p' "$d/manifest.tsv" 2>/dev/null | cut -c3-)"
    done
    ;;
  show)
    cat "$SNAPS/${2:?usage: snapshot.sh show <id>}/manifest.tsv" ;;
  diff)
    id="${2:?usage: snapshot.sh diff <id>}"; dir="$SNAPS/$id"
    print "== plugins"
    diff "$dir/plugins.txt" "$NVF_PLUGINS_FILE" 2>/dev/null | sed 's/^/  /'
    print "== precedence"
    diff "$dir/mods.txt" "$NVF_MODS/mods.txt" 2>/dev/null | sed 's/^/  /'
    print "== mods"
    manifest /tmp/nvf-manifest-now.tsv
    diff <(cut -f1,2 "$dir/manifest.tsv") <(cut -f1,2 /tmp/nvf-manifest-now.tsv) 2>/dev/null | sed 's/^/  /'
    ;;
  restore)
    id="${2:?usage: snapshot.sh restore <id>}"; dir="$SNAPS/$id"
    cp "$dir/plugins.txt" "$NVF_PLUGINS_FILE" && print "restored plugins.txt"
    [[ -f "$dir/mods.txt" ]] && cp "$dir/mods.txt" "$NVF_MODS/mods.txt" && print "restored mods.txt"
    print "note: mod content is not touched; run ./gate.sh to check the result"
    ;;
  *) print "usage: snapshot.sh [write|list|show <id>|diff <id>|restore <id>]" ;;
esac
