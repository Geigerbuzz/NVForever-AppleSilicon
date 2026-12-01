#!/bin/zsh
# install-remaining.sh — fetch and install the rest of MODLIST-V3 in the background.
#
# Groups, smallest first, each gated quietly. Logs to install-remaining.log.
# NMC LARGE replaces MEDIUM (both would collide on every texture path).
setopt NULL_GLOB
set -u
cd "$(dirname "$0")"
LOG="install-remaining.log"
say() { print -r -- "$(date '+%H:%M:%S')  $*" | tee -a "$LOG"; }

fetch() { ./fetch-by-id.sh "$@" 2>&1 | tee -a "$LOG"; }

# Install every archive currently in downloads-new, named after its file stem, then clear them.
install_staged() {  # $1 prefix, $2 label
  local prefix="$1" label="$2" f stem
  for f in downloads-new/*(N); do
    case "$f" in *.7z|*.zip|*.rar) ;; *) continue ;; esac
    stem="$(basename "$f")"; stem="${stem%.7z}"; stem="${stem%.zip}"; stem="${stem%.rar}"
    # keep the stem short and filesystem-safe
    local name="${prefix}_$(print -r -- "$stem" | tr -cd 'A-Za-z0-9' | cut -c1-40)"
    say "  install $name"
    ./modctl.sh install "$f" "$name" 2>&1 | tail -1 | tee -a "$LOG"
  done
  rm -f downloads-new/*(N) 2>/dev/null
  say "  $label: gating"
  ./gate.sh 2>&1 | grep -E "verdict|left out|supply nothing" | tee -a "$LOG"
}

say "=== A. PsychorGames animation set (rest; the first is already in) ==="
fetch 90454 90453 90451 89186 84263 84260 84259 77748 77543 76854 76613 76558 76443 76272 75375 75372 72439
install_staged Psychor "Psychor set"

say "=== B. Liveliness / Strip and casino set (23) ==="
fetch 62317 65214 72384 74175 70859 78617 56257 77924 82336 86501 36274 66087 73395 64499 71809 87406 73412 46693 63251 69781 73741 84082 81766
install_staged Live "Liveliness set"

say "=== C. Flags HD ==="
fetch 85595
install_staged FlagsHD "Flags HD"

say "=== D. Nova Arizona (1.8 GB) ==="
fetch 85915
install_staged NovaArizona "Nova Arizona"

say "=== E. Charge's FNV HD Texture Packs (7.15 GB) ==="
fetch 66368
install_staged ChargesHD "Charge's packs"

say "=== F. NMC LARGE — swap for MEDIUM ==="
./modctl.sh remove NMCMedium1 >/dev/null 2>&1; ./modctl.sh remove NMCMedium2 >/dev/null 2>&1
KEY=$(cat "$HOME/.config/nvf/nexus-api-key")
for fid in 1000004090 1000004094 1000004130; do
  uri=$(curl -s -m 30 -H "apikey: $KEY" -H "User-Agent: NVForever-tooling/1.0" \
        "https://api.nexusmods.com/v1/games/newvegas/mods/43135/files/$fid/download_link.json" \
        | python3 nexus-uri.py 2>/dev/null)
  if [[ -n "$uri" ]]; then
    curl -sS -L --retry 3 -A 'NVForever-tooling/1.0' -o "downloads-new/NMCLARGE_$fid.7z" "$uri" \
      && say "  part $fid: $(du -h "downloads-new/NMCLARGE_$fid.7z" | cut -f1)"
  else say "  part $fid: no link"; fi
done
install_staged NMCLARGE "NMC LARGE"

say "done — free $(df -h /System/Volumes/Data | tail -1 | awk '{print $4}'), overlay $(du -sh "$HOME/Library/Application Support/NVForever/mods" | cut -f1)"
