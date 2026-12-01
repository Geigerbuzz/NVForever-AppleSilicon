#!/bin/zsh
# set-api-key.sh — store a new Nexus API key without echoing it or leaving it in history.
#
# Run it in Terminal (or let `open -a Terminal` run it). The prompt is hidden (`read -s`), the
# pasted text never reaches the screen, the shell's history or this conversation. The file is
# written with mode 600 and the previous key is overwritten. At the end it asks the API whether
# the key works and prints the account name and Premium state it reports.
set -u
dest="$HOME/.config/nvf/nexus-api-key"
mkdir -p "$(dirname "$dest")"

printf '\n  Nexus API key setup\n'
printf '  Old key: '
if [[ -s "$dest" ]]; then printf 'present (%s bytes), will be overwritten\n' "$(wc -c < "$dest" | tr -d ' ')"; else printf 'none\n'; fi
printf '\n  Paste the key and press Return (input is hidden): '

# No echo, no history. Read from the terminal only.
IFS= read -rs key || { printf '\n  cancelled\n'; exit 1; }
printf '\n'

# Strip whitespace/newlines a paste may carry; keys are plain tokens.
key="${key//[$'\r\n\t ']/}"
if [[ -z "$key" ]]; then
  printf '  nothing pasted — no change made\n'
  exit 1
fi
if (( ${#key} < 20 )); then
  printf '  that is only %d characters — an API key is much longer; no change made\n' "${#key}"
  exit 1
fi

printf '%s\n' "$key" > "$dest"
chmod 600 "$dest"
unset key
printf '  saved to %s (mode %s)\n' "$dest" "$(stat -f%Lp "$dest")"

printf '  checking with the API… '
resp=$(curl -s -m 20 -H "apikey: $(cat "$dest")" -H "User-Agent: NVForever-tooling/1.0" \
       "https://api.nexusmods.com/v1/users/validate.json" 2>/dev/null)
if printf '%s' "$resp" | grep -q '"is_premium"'; then
  name=$(printf '%s' "$resp" | sed -nE 's/.*"name": *"([^"]*)".*/\1/p')
  prem=$(printf '%s' "$resp" | sed -nE 's/.*"is_premium": *(true|false).*/\1/p')
  printf 'OK — account "%s", premium: %s\n' "${name:-?}" "${prem:-?}"
  if [[ "$prem" == "true" ]]; then
    printf '  Premium confirmed: direct download links are available to the API now.\n'
  else
    printf '  Not premium according to the API (the upgrade may take a moment to propagate).\n'
  fi
else
  printf 'FAILED — the API answered: %s\n' "${resp:0:120}"
  printf '  The key may not be active yet. Re-run this script when it is.\n'
fi
printf '\n  You can close this window.\n'
