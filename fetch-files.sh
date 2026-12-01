#!/bin/zsh
# fetch-files.sh — download exact Nexus files by mod and file id (Premium API).
#
#   ./fetch-files.sh 77093:1000147924 91312:1000147920 …
#
# fetch-by-id.sh takes each mod's newest MAIN file, which is the wrong one when a mod has two
# MAIN files (LightBright's 331 MB main and its 0.2 MB "Simple Open" variant were uploaded two
# minutes apart) or when the wanted file is OPTIONAL. This one takes the ids as given, saves
# into downloads-new/ and checks the byte size the API states. The key is read from
# ~/.config/nvf/nexus-api-key and never printed.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
KEY=$(cat "$HOME/.config/nvf/nexus-api-key" 2>/dev/null) || { print -r -- "no API key"; exit 1 }
OUT="$HERE/downloads-new"; mkdir -p "$OUT"
api() { curl -s -m 30 -H "apikey: $KEY" -H "User-Agent: NVForever-tooling/1.0" "https://api.nexusmods.com/v1/games/newvegas/mods/$1"; }
bad=0
for pair in "$@"; do
  mid=${pair%%:*}; fid=${pair#*:}
  info=$(api "$mid/files/$fid.json" | python3 -c "
import json,sys
f=json.load(sys.stdin)
print(f\"{f.get('size_in_bytes') or 0}\t{f['file_name']}\")" 2>/dev/null)
  if [[ -z "$info" ]]; then print -r -- "  $pair: no such file"; (( bad++ )); continue; fi
  size=${info%%$'\t'*}; name=${info#*$'\t'}; dest="$OUT/$name"
  if [[ -f "$dest" ]] && (( size > 0 && $(stat -f%z "$dest") == size )); then print -r -- "  have  $name"; continue; fi
  uri=$(api "$mid/files/$fid/download_link.json" | python3 "$HERE/nexus-uri.py" 2>/dev/null)
  if [[ -z "$uri" ]]; then print -r -- "  $pair: no download link"; (( bad++ )); continue; fi
  code=$(curl -sS -L --retry 3 --retry-delay 2 -A 'NVForever-tooling/1.0' -o "$dest" -w '%{http_code}' "$uri" 2>/dev/null)
  got=$(stat -f%z "$dest" 2>/dev/null || echo 0)
  # The API's size is rounded for some old files: accept within 1%.
  if [[ "$code" == 200 ]] && (( size == 0 || (got * 100 / size >= 99 && got * 100 / size <= 101) )); then
    print -r -- "  ok    $name ($(( got / 1048576 )) MiB)"
  else
    print -r -- "  FAIL  $name (http $code, $got of $size bytes)"; (( bad++ ))
  fi
done
exit $bad
