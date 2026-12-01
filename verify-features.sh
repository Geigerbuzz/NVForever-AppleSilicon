#!/bin/zsh
# Verify the rebuilt features: for each one, a picture pair (off/on) and a cost A/B.
# Requires a live display — window captures are black when the lid is shut.
#
# usage: ./verify-features.sh [feature ...]     (default: all four)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
DATA="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
SCH="$HERE/schemas"
OUT="$HERE/verify-out"
mkdir -p "$OUT"

[[ -n "$(ioreg -n IODisplayWrangler -r -d 1 2>/dev/null | grep -c CurrentPowerState)" ]] || \
  echo "  warning: no active display detected — screenshots may come back black"

shoot() { # binary, label, args...
  local bin="$1" lbl="$2"; shift 2
  NVF_TEST_RUN_UNFOCUSED=1 "$HERE/$bin" --data "$DATA" --esm-schema "$SCH/fnv" --nif-schema "$SCH/nif" \
    --cell Goodsprings --no-sound --no-voice --no-music --size 1280x800 "$@" \
    --screenshot "$OUT/$lbl.png" > "$OUT/$lbl.log" 2>&1
  local sz; sz=$(du -h "$OUT/$lbl.png" 2>/dev/null | cut -f1)
  printf "    %-14s png %-6s errors %s\n" "$lbl" "${sz:-MISSING}" "$(grep -c ERROR "$OUT/$lbl.log")"
}

diffpair() { # a.png b.png label
  sips -s format bmp "$OUT/$1.png" --out "$OUT/a.bmp" >/dev/null 2>&1
  sips -s format bmp "$OUT/$2.png" --out "$OUT/b.bmp" >/dev/null 2>&1
  python3 - "$OUT/a.bmp" "$OUT/b.bmp" "$3" <<'EOF'
import struct, sys
def load(p):
    d=open(p,'rb').read(); off=struct.unpack_from('<I',d,10)[0]
    w,h=struct.unpack_from('<ii',d,18); bpp=struct.unpack_from('<H',d,28)[0]
    return d,off,abs(w),abs(h),bpp,((abs(w)*bpp//8)+3)//4*4
try:
    a,ao,w,h,bpp,bpl=load(sys.argv[1]); b,bo,_,_,_,bpl2=load(sys.argv[2])
except Exception as e:
    print(f"    {sys.argv[3]}: cannot compare ({e})"); raise SystemExit
step=bpp//8; tot=0; s=0; big=0
for y in range(h):
    ra=ao+y*bpl; rb=bo+y*bpl2
    for x in range(0,w*step,step):
        d=sum(abs(a[ra+x+i]-b[rb+x+i]) for i in range(3))//3
        tot+=1; s+=d
        if d>8: big+=1
print(f"    {sys.argv[3]}: mean |diff| {s/tot:.2f}/255, {100*big/tot:.2f}% pixels >8"
      f"  {'VISIBLE CHANGE' if big else 'NO CHANGE (check the flag)'}")
EOF
}

cost() { # binary label args...  (2 runs each: off already known ~ the baseline)
  local bin="$1"; shift
  NVF_BIN="$HERE/$bin" "$HERE/perf.sh" "$*" --runs 2 --size 1280x800 --sun-shadows --graphics enhanced \
    --cell Goodsprings 2>/dev/null | tail -1
}

want=("$@"); (( ${#want} == 0 )) && want=(moon rain clouds)

for f in $want; do
  echo "== $f"
  case "$f" in
    moon)
      shoot nvforever.moon moon-off --hour 22
      shoot nvforever.moon moon-on  --hour 22 --moonlight 1
      diffpair moon-off moon-on "moonlight 0 vs 1"
      NVF_BIN="$HERE/nvforever.moon" "$HERE/perf.sh" "moon off" --runs 2 --size 1280x800 --sun-shadows --graphics enhanced --cell Goodsprings --hour 22 2>/dev/null | tail -1
      NVF_BIN="$HERE/nvforever.moon" "$HERE/perf.sh" "moon on"  --runs 2 --size 1280x800 --sun-shadows --graphics enhanced --cell Goodsprings --hour 22 --moonlight 1 2>/dev/null | tail -1
      ;;
    rain)
      # forced rain so the feature is visible without waiting for weather
      shoot nvforever.rain rain-off
      NVF_PLAY_TEST_WEATHER_FX='precip=nvdlc02\sky\nvdlc02rain.nif' shoot nvforever.rain rain-on --rain-3d
      diffpair rain-off rain-on "rain 3d off vs on"
      NVF_BIN="$HERE/nvforever.rain" "$HERE/perf.sh" "rain off" --runs 2 --size 1280x800 --sun-shadows --graphics enhanced --cell Goodsprings 2>/dev/null | tail -1
      NVF_BIN="$HERE/nvforever.rain" "$HERE/perf.sh" "rain on"  --runs 2 --size 1280x800 --sun-shadows --graphics enhanced --cell Goodsprings 2>/dev/null | tail -1
      ;;
    clouds)
      shoot nvforever.clouds clouds-off --hour 12
      shoot nvforever.clouds clouds-on  --hour 12 --cloud-shadows --cloud-upgrade
      diffpair clouds-off clouds-on "clouds off vs on"
      NVF_BIN="$HERE/nvforever.clouds" "$HERE/perf.sh" "clouds off" --runs 2 --size 1280x800 --sun-shadows --graphics enhanced --cell Goodsprings 2>/dev/null | tail -1
      NVF_BIN="$HERE/nvforever.clouds" "$HERE/perf.sh" "clouds on"  --runs 2 --size 1280x800 --sun-shadows --graphics enhanced --cell Goodsprings --cloud-shadows --cloud-upgrade 2>/dev/null | tail -1
      ;;
  esac
done
echo
echo "artefacts in $OUT (png + log per run)"
