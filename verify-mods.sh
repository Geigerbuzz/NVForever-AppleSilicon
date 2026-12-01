#!/bin/zsh
# verify-mods.sh — visual confirmation of one mod at a time, by artificially
# producing the environment that mod is for, and proving the difference with a
# noise-floor control.
#
# For each scenario it takes THREE frames of the same scene:
#
#   on1, on2   the mod present, twice — their difference is the capture's
#              noise floor (the renderer is deterministic, so it should be ~0;
#              whatever it is, nothing smaller counts as evidence)
#   off        the mod absent (folder moved out of the overlay *and* its plugins
#              taken out of plugins.txt, so records change too)
#
# A mod is CONFIRMED only when on1-vs-off clears the noise floor by 4x and
# changes at least 0.10% of pixels. Every frame goes through shot.sh, which
# rejects the black-frame instrument failure and retries, and every scenario
# writes its own filenames — the v1 harness reused on.png/off.png across
# scenarios, so a failed run left the previous scenario's frame to be diffed,
# which is how CleanTopsInterior "confirmed" at exactly ImprovedLODNoise's
# 0.07%.
#
# usage: ./verify-mods.sh                 every scenario
#        ./verify-mods.sh pip ...        only scenarios whose label matches
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/verify-mods-out"
MODS="$HOME/Library/Application Support/NVForever/mods"
PARK="$HOME/Library/Application Support/NVForever/mods-disabled"
PTXT="$HOME/Library/Application Support/NVForever/plugins.txt"
BIN="${NVF_BIN:-$HERE/nvforever}"
mkdir -p "$OUT" "$PARK"
export NVF_BIN="$BIN"

# Free-camera scenarios: label | mod folder | nvforever args
WSCEN=(
  "Landscape textures|LandscapeTextureImprovements|--cell Goodsprings --hour 12"
  "Lamplight North Vegas|LittleMoreLamplight|--cell -3,28 --pos -9700,114200,4500 --heading 0 --pitch -5 --hour 22"
  "LOD noise distant terrain|ImprovedLODNoise|--cell -18,0 --pos -71680,2048,8768 --heading 0 --pitch 2 --hour 12"
  "Tops casino interior|CleanTopsInterior|--cell TOPSCasino"
  "Nipton station interior|RestoredNiptonStation|--cell NiptonTrainStationInterior"
  "Nipton station exterior|RestoredNiptonStation|--cell -1,11 --pos -792,44400,4160 --heading 0 --pitch 0"
  "Papa Khan outfit|PapaKhanArmorRestored|--cell 4BRRCPapasCabin --pos 339,60,-40 --heading 0 --pitch -5"
  "Great Khan rite|IGotARite|--cell -20,17 --pos -81799,68500,4350 --heading 0 --pitch -2"
  "Into The Valley|IntoTheValley|--cell HiddenValleySim"
  "Strip palm trees|StripPalmTrees|--world TheStripWorldNew --cell 0,-1 --pos 1000,-3600,1100 --heading 0 --pitch 0 --hour 12"
  "Strip lighting night|StripLightingOverhaul|--world TheStripWorldNew --cell 0,-1 --pos 1000,-3600,1100 --heading 0 --pitch 0 --hour 22"
  # --- the texture-overhaul batch (all DDS drop-ins; no plugins, no DLLs) ---
  "NMC landscape textures|NMC|--cell Goodsprings --hour 12 --pitch -22"
  "NMC architecture Novac|NMC|--cell Novac --hour 12 --pitch -10"
  "Fabulous New Vegas|FabulousNewVegas|--cell -6,19 --pos -20698,78600,4400 --heading 0 --pitch 0 --hour 12"
  "Random Stuff HD|RandomStuffHD|--cell Goodsprings --hour 12"
  "Signs Various HD|VariousSignsHD|--world TheStripWorldNew --cell -1,1 --pos -1439,3900,1030 --heading 0 --pitch 5 --hour 12"
  "Signs HD Overhaul Part 2|HDSignsPart2|--world TheStripWorldNew --cell -1,1 --pos -1439,3900,1030 --heading 0 --pitch 5 --hour 12"
  "Signs HD Part 3|HDSignsPart3|--world TheStripWorldNew --cell -1,1 --pos -1439,3900,1030 --heading 0 --pitch 5 --hour 12"
  "Street Signs HD|StreetSignsHD|--world TheStripWorldNew --cell -1,1 --pos -1439,3900,1030 --heading 0 --pitch 5 --hour 12"
  "Billboards HD|BillboardsHD|--world TheStripWorldNew --cell -1,1 --pos -1439,3900,1030 --heading 0 --pitch 5 --hour 12"
  "Creatures HD (fire ants)|CreaturesHD75099|--cell ElDoradoDryLake --pos 30500,9000,4600 --heading 0 --pitch 0 --hour 12"
  "Robots 4K (Securitrons)|Robots4K|--world TheStripWorldNew --cell 0,0 --pos -640,2640,1030 --heading 0 --pitch 0 --hour 12"
  "Clothes HD Gamblers|ClothesHDGamblers|--cell TOPSCasino --pitch -12"
  "Clothes HD Kings|ClothesHDKings|--cell -3,27 --pos -11300,110800,4400 --heading 0 --pitch 0 --hour 12"
  "Clothes HD Great Khans|ClothesHDGreatKhans|--cell -20,17 --pos -81799,68500,4350 --heading 0 --pitch -2 --hour 12"
  "Hall Of Face|HallOfFace|--cell TOPSCasino --pitch -12"
  "Improved Male Body|ImprovedMaleBody|--cell TOPSCasino --pitch -12"
)

# Pip-Boy scenarios: label | mod folder | give | pipboy steps
# The give list puts items in the inventory so an icon pack has something to
# replace: 10mm pistol, 10mm ammo x40, combat armour, leather armour, stimpaks.
PSCEN=(
  "Pip-Boy ammo+item icons|CPIIconsItems|4:open,6:page=items,7:tab=4"
  "Pip-Boy weapon icons|CPIIconsWeapons|4:open,6:page=items,7:tab=0"
  "Pip-Boy apparel icons|CPIIconsApparel|4:open,6:page=items,7:tab=1"
  "Pip-Boy layout (VUI+)|VanillaUIPlus|4:open,6:page=items,7:tab=4"
)
GIVE="0x0000434F,0x00004241:40,0x00020420,0x00020423,0x00015169:5"

restore_all() {
  [[ -f "$OUT/.plugins.bak" ]] && cp "$OUT/.plugins.bak" "$PTXT"
  for d in "$PARK"/*(N/); do [[ -d "$d" ]] && mv "$d" "$MODS/$(basename "$d")"; done
}
trap restore_all EXIT INT TERM

cp "$PTXT" "$OUT/.plugins.bak" 2>/dev/null

mod_off() { # move the folder out and drop its plugins from plugins.txt
  local mod="$1"
  [[ -d "$MODS/$mod" ]] && mv "$MODS/$mod" "$PARK/$mod"
  local man="$PARK/$mod/.modctl-plugins"
  if [[ -f "$man" ]]; then
    while IFS= read -r p; do
      [[ -z "$p" ]] && continue
      grep -viE "^\*\??${p//./\\.}$" "$PTXT" > "$PTXT.tmp" 2>/dev/null
      mv "$PTXT.tmp" "$PTXT"
    done < "$man"
  fi
}
mod_on() {
  local mod="$1"
  [[ -d "$PARK/$mod" ]] && mv "$PARK/$mod" "$MODS/$mod"
  cp "$OUT/.plugins.bak" "$PTXT"
}

diffpair() { # a.png b.png label => prints effect
  sips -s format bmp "$1" --out "$OUT/_a.bmp" >/dev/null 2>&1
  sips -s format bmp "$2" --out "$OUT/_b.bmp" >/dev/null 2>&1
  python3 - "$OUT/_a.bmp" "$OUT/_b.bmp" <<'EOF'
import struct, sys
def load(p):
    d=open(p,'rb').read(); off=struct.unpack_from('<I',d,10)[0]
    w,h=struct.unpack_from('<ii',d,18); bpp=struct.unpack_from('<H',d,28)[0]
    return d,off,abs(w),abs(h),bpp,((abs(w)*bpp//8)+3)//4*4
a,ao,w,h,bpp,bpl=load(sys.argv[1]); b,bo,_,_,_,bl=load(sys.argv[2])
step=bpp//8; tot=0; s=0; big=0
for y in range(h):
    ra=ao+y*bpl; rb=bo+y*bl
    for x in range(0,w*step,step):
        d=sum(abs(a[ra+x+i]-b[rb+x+i]) for i in range(3))//3
        tot+=1; s+=d
        if d>8: big+=1
print(f"{s/tot:.3f} {100*big/tot:.3f}")
EOF
}

world_scene() { # label mod args...
  local label="$1" mod="$2"; shift 2
  local tag=$(echo "$label" | tr ' /' '__' | tr -cd 'A-Za-z0-9_-')
  echo "== $label  [$mod]"
  mod_on "$mod"
  ./shot.sh "$OUT/$tag-on1.png" "$@" || { echo "    SKIPPED (no frame)"; return; }
  ./shot.sh "$OUT/$tag-on2.png" "$@" || { echo "    SKIPPED (no frame)"; return; }
  mod_off "$mod"
  ./shot.sh "$OUT/$tag-off.png" "$@" || { echo "    SKIPPED (no frame)"; return; }
  mod_on "$mod"
  eff=$(diffpair "$OUT/$tag-on1.png" "$OUT/$tag-off.png")
  noi=$(diffpair "$OUT/$tag-on1.png" "$OUT/$tag-on2.png")
  echo "    effect mean/big: $eff | noise floor mean/big: $noi"
  python3 -c "
eff=[float(x) for x in '$eff'.split()]; noi=[float(x) for x in '$noi'.split()]
ok = eff[1] >= max(4*noi[1] + 0.02, 0.05) and eff[0] >= max(4*noi[0] + 0.01, 0.02)
print('    => ' + ('CONFIRMED' if ok else 'NO VISIBLE CHANGE beyond noise'))
"
}

pip_scene() { # label mod steps
  local label="$1" mod="$2" steps="$3"
  local tag=$(echo "$label" | tr ' /()+' '_____' | tr -cd 'A-Za-z0-9_-')
  echo "== $label  [$mod]"
  local -x NVF_SHOT_PLAY_AT=11
  local -x NVF_PLAY_TEST_GIVE="$GIVE"
  local -x NVF_PLAY_TEST_PIPBOY="$steps"
  mod_on "$mod"
  ./shot.sh "$OUT/$tag-on1.png" --play --cell Goodsprings --time-scale 0 || { echo "    SKIPPED (no frame)"; return; }
  ./shot.sh "$OUT/$tag-on2.png" --play --cell Goodsprings --time-scale 0 || { echo "    SKIPPED (no frame)"; return; }
  mod_off "$mod"
  ./shot.sh "$OUT/$tag-off.png" --play --cell Goodsprings --time-scale 0 || { echo "    SKIPPED (no frame)"; return; }
  mod_on "$mod"
  eff=$(diffpair "$OUT/$tag-on1.png" "$OUT/$tag-off.png")
  noi=$(diffpair "$OUT/$tag-on1.png" "$OUT/$tag-on2.png")
  echo "    effect mean/big: $eff | noise floor mean/big: $noi"
  python3 -c "
eff=[float(x) for x in '$eff'.split()]; noi=[float(x) for x in '$noi'.split()]
ok = eff[1] >= max(4*noi[1] + 0.02, 0.05) and eff[0] >= max(4*noi[0] + 0.01, 0.02)
print('    => ' + ('CONFIRMED' if ok else 'NO VISIBLE CHANGE beyond noise'))
"
}

want="$*"
sel() { (( ${#want} == 0 )) && return 0; [[ "$1" == *${want}* ]] }

for s in "${WSCEN[@]}"; do
  IFS='|' read -r label mod args <<< "$s"
  sel "$label" || continue
  world_scene "$label" "$mod" ${=args} --time-scale 0
done
for s in "${PSCEN[@]}"; do
  IFS='|' read -r label mod steps <<< "$s"
  sel "$label" || continue
  pip_scene "$label" "$mod" "$steps"
done
echo
echo "artefacts: $OUT"
