#!/bin/zsh
# fetch-visual.sh — fetch the reference list's visual packs the moment Nexus allows it.
#
# The free account hit its download limit at 17:05 (`download-url=#ERROR-download-location-not-found`
# on every file). The browser is the only way to obtain the signed URL, so this script does the
# half that can be automated: take the captured URLs (`visual-urls.tsv`, one line per file:
# mod_id<TAB>file_id<TAB>name<TAB>url), curl each, and verify against `visual-plan.tsv`'s expected
# size plus the archive's own integrity test.
#
#   ./fetch-visual.sh                 # everything with a URL, in plan order
#   ./fetch-visual.sh 93393 43135     # only these mod ids
#
# Capture loop (when the widget is healthy): open `mods/<id>?tab=files&file_id=<fid>`, click the
# widget's "Slow download", read the tab's network log for the `files.nexus-cdn.com` document
# request, append `id<TAB>fid<TAB>name<TAB>url` here.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
PLAN="$HERE/visual-plan.tsv"
URLS="$HERE/visual-urls.tsv"
OUT="$HERE/downloads-visual"
mkdir -p "$OUT"
[[ -f "$URLS" ]] || { print -r -- "no $URLS yet (capture URLs with the browser when the limit clears)"; exit 1 }
want=("$@")
ok=0; fail=0; skip=0; bytes=0
while IFS=$'\t' read -r mid fid name url; do
  [[ -z "${mid:-}" || "$mid" == mod_id* ]] && continue
  if (( ${#want} )); then (( ${want[(I)$mid]} )) || continue; fi
  dest="$OUT/$name"
  read -r esize < <(awk -F'\t' -v i="$mid" -v n="$name" '$1==i && $3==n {print $4}' "$PLAN")
  if [[ -f "$dest" ]]; then
    got=$(stat -f%z "$dest")
    if [[ -n "${esize:-}" ]] && (( got * 100 / esize >= 99 )) && (( got * 100 / esize <= 101 )); then
      print -r -- "  have  $name"; (( skip++ )); continue
    fi
    rm -f "$dest"
  fi
  printf '  get   %-62s ' "${name:0:62}"
  code=$(curl -sS -L --retry 3 --retry-delay 2 -A 'Mozilla/5.0' -o "$dest" -w '%{http_code}' "$url" 2>/dev/null)
  got=$(stat -f%z "$dest" 2>/dev/null || echo 0)
  integrity="?"
  case "$name" in
    *.zip) unzip -tq "$dest" >/dev/null 2>&1 && integrity=zip-ok || integrity=zip-BAD ;;
    *.7z|*.rar) 7z t "$dest" >/dev/null 2>&1 && integrity=7z-ok || integrity=7z-BAD ;;
  esac
  near=""
  if [[ -n "${esize:-}" ]]; then
    pct=$(( got * 100 / esize ))
    (( pct < 99 || pct > 101 )) && near=" SIZE!=plan(${pct}%)"
  fi
  if [[ "$code" == 200 && "$got" -gt 0 && "$integrity" != *BAD* && -z "$near" ]]; then
    print -r -- "$(printf '%8.1f' $((got/1000000.0))) MB  $integrity  verified"
    (( ok++ )); (( bytes += got ))
  else
    print -r -- "FAILED http=$code bytes=$got $integrity$near"
    (( fail++ ))
  fi
done < "$URLS"
print -r -- "fetched $ok, already had $skip, failed $fail — $(printf '%.1f' $((bytes/1000000.0))) MB this run; $OUT now $(du -sh "$OUT" | cut -f1)"
(( fail == 0 )) || print -r -- "a failure usually means the signed URL expired: re-capture it (expires= is part of the URL)"
