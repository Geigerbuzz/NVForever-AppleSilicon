#!/bin/zsh
# fetch-large.sh — download wishlist files of ANY size with curl, verify, stage.
#
# The in-app browser's own downloader stops at 5 MiB, but the link it navigates to
# (files.nexus-cdn.com/... with md5+expires+user_id) is a signed URL that has no size limit.
# `large-urls.tsv` holds the captured URLs (mod_id, file name, url). This script curls each
# one, checks the byte size and SHA-256 against `queue-large.tsv`, and leaves the archive in
# `downloads-large/`.
#
#   ./fetch-large.sh                 # fetch everything not yet staged
#   ./fetch-large.sh 83812 66347     # only these mod ids
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
URLS="$HERE/large-urls.tsv"
Q="$HERE/queue-large.tsv"
OUT="$HERE/downloads-large"
mkdir -p "$OUT"
[[ -f "$URLS" ]] || { print -r -- "no $URLS (capture URLs with the browser first)"; exit 1 }

want=("$@")
ok=0; fail=0; skip=0
while IFS=$'\t' read -r id name url; do
  [[ -z "$id" || "$id" == mod_id* ]] && continue
  if (( ${#want} )); then
    (( ${want[(I)$id]} )) || continue
  fi
  dest="$OUT/$name"
  read -r esize esha < <(awk -F'\t' -v i="$id" '$1==i {print $6, $7}' "$Q")
  if [[ -f "$dest" ]]; then
    got=$(stat -f%z "$dest")
    if [[ "$got" == "$esize" ]]; then
      if [[ -z "${esha:-}" ]] || [[ "$(shasum -a 256 "$dest" | cut -d' ' -f1)" == "$esha" ]]; then
        print -r -- "  have  $name"; (( skip++ )); continue
      fi
    fi
    rm -f "$dest"
  fi
  printf '  get   %-64s ' "${name:0:64}"
  code=$(curl -sS -L --retry 3 --retry-delay 2 -A 'Mozilla/5.0' -o "$dest" -w '%{http_code}' "$url" 2>/dev/null)
  got=$(stat -f%z "$dest" 2>/dev/null || echo 0)
  sha=$(shasum -a 256 "$dest" 2>/dev/null | cut -d' ' -f1)
  if [[ "$code" == 200 && "$got" == "$esize" ]] && { [[ -z "${esha:-}" ]] || [[ "$sha" == "$esha" ]]; }; then
    print -r -- "$(printf '%8.2f' $((got/1000000.0))) MB  verified"
    (( ok++ ))
  else
    print -r -- "FAILED http=$code bytes=$got (want $esize) sha=${sha:0:12} (want ${esha:0:12})"
    (( fail++ ))
  fi
done < "$URLS"
print -r -- "fetched $ok, already had $skip, failed $fail — $OUT ($(du -sh "$OUT" | cut -f1))"
