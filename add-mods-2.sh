#!/bin/zsh
# add-mods-2.sh — fetch the owner's second mod list, with explicit file ids.
#
# The generic fetch-by-id.sh takes only the newest MAIN file; several of these are modular
# (Dynamic Encounters ships four required parts) or have mutually exclusive variants
# (Old Mormon Fort open/closed, Freeside merged/base, NoVac merged/base, Street Lamps
# normal/DN, Drowners normal/Lakelurks). The choices are named here.
#
#   ./add-mods-2.sh fetch      download into downloads-new/
#   ./add-mods-2.sh install    install every archive and gate
setopt NULL_GLOB
set -u
cd "$(dirname "$0")"
KEY=$(cat "$HOME/.config/nvf/nexus-api-key" 2>/dev/null) || { print -r -- "no API key"; exit 1 }
OUT=downloads-new; mkdir -p "$OUT"
LOG=add-mods-2.log
say() { print -r -- "$(date '+%H:%M:%S')  $*" | tee -a "$LOG"; }

get() {  # mod_id file_id filename
  local mid=$1 fid=$2 name=$3
  if [[ -s "$OUT/$name" ]]; then say "  have  $name"; return 0; fi
  local uri
  # The API hands back the CDN URL with literal spaces/apostrophes in the file name;
  # curl rejects those. Percent-encode the path (the query is already safe).
  uri=$(curl -s -m 30 -H "apikey: $KEY" -H "User-Agent: NVForever-tooling/1.0" \
        "https://api.nexusmods.com/v1/games/newvegas/mods/$mid/files/$fid/download_link.json" \
        | python3 -c "import json,sys,urllib.parse
try: d=json.load(sys.stdin)
except Exception: sys.exit(1)
if not d: sys.exit(1)
u=d[0].get('URI','')
path,_,query=u.partition('?')
print(urllib.parse.quote(path, safe='/:%') + (('?'+query) if query else ''))" 2>/dev/null)
  if [[ -z "$uri" ]]; then say "  FAIL  $name (no download link)"; return 1; fi
  if curl -sS -L --retry 3 -A 'NVForever-tooling/1.0' -o "$OUT/$name" "$uri" && [[ -s "$OUT/$name" ]]; then
    say "  get   $name  $(du -h "$OUT/$name" | cut -f1)"
  else
    say "  FAIL  $name"; rm -f "$OUT/$name"; return 1
  fi
}

fetch_all() {
  ### 94824 Vanilla Plus AO (main; INI is optional and the engine has its own settings)
  get 94824 1000166360 VanillaPlusAO.7z
  ### 94822 Animated Location Discovery (main 1.8)
  get 94822 1000183597 AnimatedLocationDiscovery.zip
  ### 97670 Dynamic Encounters — four required MAIN parts
  get 97670 1000174871 DynamicEncounters_base.zip
  get 97670 1000174586 DynamicEncounters_spawn.zip
  get 97670 1000174587 DynamicEncounters_worldspaces.zip
  get 97670 1000174585 DynamicEncounters_ini.zip
  ### 96912 Old Mormon Fort (primary = Open 1.1)
  get 96912 1000179551 OldMormonFortOpen.7z
  ### 93549 NoVac (normal, not merged)
  get 93549 1000157120 NoVac.7z
  ### 92578 Freeside WYWH (primary = MERGED 1.3) + NVMIM patch (NVMIM is installed)
  get 92578 1000179552 FreesideWYWH_merged.7z
  get 92578 1000175881 FreesideWYWH_NVMIMpatch.7z
  ### 95714 Callville Bay
  get 95714 1000166284 CallvilleBay.zip
  ### 95192 Victims of the Fiends
  get 95192 1000163847 VictimsFiends.rar
  ### 94029 Improved OWB Skeletons (main, not the darker variant)
  get 94029 1000158817 OWBSkeletons.rar
  ### 94161 Decent Rock Rubble (primary 1.02)
  get 94161 1000171777 DecentRockRubble.7z
  ### 94186 Street Lamps (normal, not DN cycle)
  get 94186 1000159606 StreetLamps.zip
  ### 94271 Physically Based Picket Fences
  get 94271 1000160090 PicketFences.7z
  ### 94317 Drowners (normal, not Lakelurks)
  get 94317 1000160195 Drowners.zip
  say "downloaded: $(ls -1 "$OUT" | wc -l | tr -d ' ') files, $(du -sh "$OUT" | cut -f1); free $(df -h / | tail -1 | awk '{print $4}')"
}

install_all() {
  local f name
  for f in "$OUT"/*(N); do
    case "$f" in *.7z|*.zip|*.rar) ;; *) continue ;; esac
    name="Add2_$(basename "$f" | sed -E 's/\.(7z|zip|rar)$//' | tr -cd 'A-Za-z0-9' | cut -c1-48)"
    say "  install $name"
    ./modctl.sh install "$f" "$name" 2>&1 | tail -1 | tee -a "$LOG"
  done
  say "gating"
  ./gate.sh 2>&1 | grep -E "plugins|verdict|left out|no file|warning: plugin" | tee -a "$LOG"
}

case "${1:-fetch}" in
  fetch) fetch_all ;;
  install) install_all ;;
  *) print -r -- "usage: $0 [fetch|install]"; exit 2 ;;
esac
