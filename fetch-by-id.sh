#!/bin/zsh
# fetch-by-id.sh — download a mod's latest MAIN file through the Nexus API (Premium).
#
#   ./fetch-by-id.sh 64623 88180 82145 …
#
# For each mod id: ask files.json for the newest MAIN file, ask download_link.json for a CDN URL,
# download it into downloads-new/, and verify the byte size the API stated. Files that are not
# MAIN (optional patches) are listed but not downloaded — the caller decides.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
KEY=$(cat "$HOME/.config/nvf/nexus-api-key" 2>/dev/null) || { print -r -- "no API key"; exit 1 }
OUT="$HERE/downloads-new"; mkdir -p "$OUT"
ok=0; bad=0; bytes=0
for mid in "$@"; do
  info=$(curl -s -m 30 -H "apikey: $KEY" -H "User-Agent: NVForever-tooling/1.0" \
         "https://api.nexusmods.com/v1/games/newvegas/mods/$mid/files.json" \
         | python3 -c "
import json,sys
try: d=json.load(sys.stdin)
except Exception: sys.exit(1)
fs=[f for f in (d.get('files') or []) if (f.get('category_name')=='MAIN' and (f.get('size_in_bytes') or 0)>0)]
if not fs: fs=[f for f in (d.get('files') or []) if (f.get('size_in_bytes') or 0)>0]
if not fs: sys.exit(1)
f=max(fs, key=lambda x:(x.get('uploaded_timestamp') or 0))
print(f\"{f['file_id']}\t{f.get('size_in_bytes') or 0}\t{f.get('file_name','').replace(chr(9),' ')}\")
" 2>/dev/null)
  if [[ -z "$info" ]]; then print -r -- "  $mid: no downloadable MAIN file"; (( bad++ )); continue; fi
  fid=${info%%$'\t'*}; rest=${info#*$'\t'}; size=${rest%%$'\t'*}; name=${rest#*$'\t'}
  dest="$OUT/$name"
  if [[ -f "$dest" ]] && (( $(stat -f%z "$dest") * 100 / size >= 99 )); then
    print -r -- "  have  ${name:0:60}"; (( ok++ )); continue
  fi
  uri=$(curl -s -m 30 -H "apikey: $KEY" -H "User-Agent: NVForever-tooling/1.0" \
        "https://api.nexusmods.com/v1/games/newvegas/mods/$mid/files/$fid/download_link.json" \
        | python3 "$HERE/nexus-uri.py" 2>/dev/null)
  if [[ -z "$uri" ]]; then print -r -- "  $mid: no link for $fid"; (( bad++ )); continue; fi
  printf '  get   %-58s ' "${name:0:58}"
  code=$(curl -sS -L --retry 3 --retry-delay 2 -A 'NVForever-tooling/1.0' -o "$dest" -w '%{http_code}' "$uri" 2>/dev/null)
  got=$(stat -f%z "$dest" 2>/dev/null || echo 0)
  if [[ "$code" == 200 ]] && (( got * 100 / size >= 99 && got * 100 / size <= 101 )); then
    printf '%7.1f MB  ok\n' $((got/1000000.0)); (( ok++ )); (( bytes += got ))
  else
    printf 'FAILED http=%s bytes=%s want=%s\n' "$code" "$got" "$size"; (( bad++ ))
  fi
done
print -r -- "downloaded $ok, failed $bad, $(printf '%.1f' $((bytes/1000000.0))) MB; free $(df -h /System/Volumes/Data | tail -1 | awk '{print $4}')"
