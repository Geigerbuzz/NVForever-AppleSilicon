#!/bin/zsh
# conflicts.sh — the load order's record collisions, from the plugins themselves.
#   ./conflicts.sh            writes conflicts.tsv and prints a summary
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
: > "$HERE/conflicts.tsv"
python3 "$HERE/conflicts.py" "$NVF_DATA" "${NVF_PLUGIN_PATHS[@]}" --out "$HERE/conflicts.tsv"
