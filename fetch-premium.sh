#!/bin/zsh
# fetch-premium.sh — fetch the visual plan through the Nexus API (Premium: direct links).
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
KEY=$(cat "$HOME/.config/nvf/nexus-api-key")
OUT="$HERE/downloads-visual"; mkdir -p "$OUT"
PLAN="$HERE/visual-plan.tsv"
want=("$@")
ok=0; fail=0; skip=0; bytes=0
while IFS=$'\t' read -r mid fid name size why; do
  [[ "$mid" == mod_id || -z "${mid:-}" ]] && continue
  if (( ${#want} )); then (( ${want[(I)$mid]} )) || continue; fi
  dest="$OUT/$name"
  if [[ -f "$dest" ]]; then
    got=$(stat -f%z "$dest")
    pct=$(( got * 100 / size ))
    if (( pct >= 99 )); then print -r -- "  have  ${name:0:60}"; (( skip++ )); continue; fi
    rm -f "$dest"
  fi
  printf '  link  %-58s ' "${name:0:58}"
  uri=$(curl -s -m 30 -H "apikey: $KEY" -H "User-Agent: NVForever-tooling/1.0" \
        "https://api.nexusmods.com/v1/games/newvegas/mods/$mid/files/$fid/download_link.json" \
        | python3 "$HERE/nexus-uri.py" 2>/dev/null)
  if [[ -z "$uri" ]]; then print -r -- "NO LINK"; (( fail++ )); continue; fi
  code=$(curl -sS -L --retry 3 --retry-delay 2 -A 'NVForever-tooling/1.0' -o "$dest" -w '%{http_code}' "$uri" 2>/dev/null)
  got=$(stat -f%z "$dest" 2>/dev/null || echo 0)
  integ="-"
  case "$name" in *.zip) unzip -tq "$dest" >/dev/null 2>&1 && integ=zip || integ=zip-BAD;; *.7z|*.rar) 7z t "$dest" >/dev/null 2>&1 && integ=7z || integ=7z-BAD;; esac
  if [[ "$code" == 200 && "$got" -gt 0 && "$integ" != *BAD* ]]; then
    printf '%7.1f MB  %s  ok\n' $((got/1000000.0)) "$integ"; (( ok++ )); (( bytes += got ))
  else
    printf 'FAILED http=%s bytes=%s %s\n' "$code" "$got" "$integ"; (( fail++ ))
  fi
done < "$PLAN"
print -r -- "fetched $ok, had $skip, failed $fail — $(printf '%.1f' $((bytes/1000000.0))) MB; free $(df -h /System/Volumes/Data | tail -1 | awk '{print $4}')"
