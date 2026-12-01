#!/bin/zsh
# save-nexus-key.sh — store a Nexus API key without echoing it.
#
# Typed at a hidden prompt, so it never reaches shell history, and written 0600 to
# ~/.config/nvf/nexus-api-key, which is where the tooling reads it. It then checks the key
# against the Nexus API and reports whether the account is Premium (Premium is what allows
# direct download links; a free key still gets metadata and checksums).
set -u
dir="$HOME/.config/nvf"; file="$dir/nexus-api-key"
mkdir -p "$dir"; chmod 700 "$dir"

print -n "Paste your Nexus API key (input hidden), then press Return: "
read -rs key; print
key=${key//[[:space:]]/}
if [[ -z "$key" ]]; then print "nothing entered — nothing saved" >&2; exit 1; fi

print -rn -- "$key" > "$file"
chmod 600 "$file"
print "saved: $file  ($(wc -c < "$file" | tr -d ' ') bytes, mode $(stat -f%Lp "$file"))"

print -n "checking with the Nexus API… "
code=$(curl -s -o /tmp/nvf-nexus-probe.json -w '%{http_code}' \
       -H "apikey: $key" "https://api.nexusmods.com/v1/users/validate.json")
if [[ "$code" == "200" ]]; then
  python3 - <<'PY'
import json
d = json.load(open('/tmp/nvf-nexus-probe.json'))
print("valid — user %s, premium: %s" % (d.get("name"), d.get("is_premium")))
PY
else
  case "$code" in
    401|403) print "HTTP $code — key rejected (check it was copied whole)" ;;
    *)       print "HTTP $code — could not reach the API" ;;
  esac
fi
rm -f /tmp/nvf-nexus-probe.json
