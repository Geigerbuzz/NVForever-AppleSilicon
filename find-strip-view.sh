#!/bin/zsh
# find-strip-view.sh — search the Strip for a viewpoint that is not a wall.
#
# The Strip's boulevard runs north; Lucky 38 (x≈3453, y≈5938) and Gomorrah/Tops (x≈−1500, y≈4600–7200)
# sit on either side. Guessing positions produced wall shots, so this renders a small grid of
# candidates cheaply (640x400), scores each by how much detail it contains (a wall is flat: low
# luminance spread and low gradient), and prints the best ones. Then a full-size frame is taken at
# the winner.
#
#   ./find-strip-view.sh            # search and report
#   ./find-strip-view.sh --shoot    # also render the winner at 1600x1000
set -u
cd "$(dirname "$0")"
source ./nvf-env.sh
OUT=/tmp/strip-search; mkdir -p "$OUT"
SHOOT=0; [[ "${1:-}" == "--shoot" ]] && SHOOT=1
results=()

shoot() {  # x y heading pitch out
  "$NVF_BIN" --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
    --plugins "${NVF_PLUGIN_PATHS[@]}" --no-overlay --no-sound --no-voice --no-music \
    --explore --world TheStripWorldNew --cell 0,0 --hour 21 \
    --graphics enhanced --sun-shadows=quality --size 640x400 \
    --pos "$1,$2,1150" --heading "$3" --pitch "$4" \
    --screenshot "$5" --screenshot-delay 7 >/dev/null 2>&1
}

score() {  # png -> "stddev gradient"
  sips -s format bmp "$1" --out /tmp/s.bmp >/dev/null 2>&1 || { print -r -- "0 0"; return; }
  python3 - <<'PY'
import struct
d=open('/tmp/s.bmp','rb').read()
off=struct.unpack_from('<I',d,10)[0]
w=struct.unpack_from('<i',d,18)[0]; h=abs(struct.unpack_from('<i',d,22)[0])
px=d[off:]; row=((w*3+3)//4)*4
lum=[]
for y in range(0,h,4):
    for x in range(0,w,4):
        i=y*row+x*3
        lum.append(px[i]*0.114+px[i+1]*0.587+px[i+2]*0.299)
n=len(lum) or 1
mean=sum(lum)/n
var=sum((v-mean)**2 for v in lum)/n
# gradient: difference between horizontally adjacent samples
g=sum(abs(lum[i]-lum[i+1]) for i in range(0,len(lum)-1,7))/max(1,len(range(0,len(lum)-1,7)))
print(f"{var**0.5:.1f} {g:.1f}")
PY
}

print -r -- "searching the boulevard (x 800..3000, y -6000..+4000, headings north/south):"
for x in 800 1600 2400 3200; do
  for y in -6000 -4000 -2000 0 2000 4000; do
    for hdg in 0 180; do
      f="$OUT/x${x}_y${y}_h${hdg}.png"
      shoot "$x" "$y" "$hdg" 2 "$f"
      read -r sd gr < <(score "$f")
      results+=("$sd $gr $x $y $hdg")
      printf '  x=%-5s y=%-6s h=%-4s detail=%s\n' "$x" "$y" "$hdg" "$sd"
    done
  done
done

print -r -- "\nbest by detail (stddev of luminance):"
print -rl -- "${results[@]}" | sort -rn | head -5 | while read -r sd gr x y hdg; do
  print -r -- "  detail=$sd gradient=$gr  x=$x y=$y heading=$hdg"
done

if (( SHOOT )); then
  best=$(print -rl -- "${results[@]}" | sort -rn | head -1)
  read -r sd gr x y hdg <<< "$best"
  print -r -- "\nrendering the winner at 1600x1000: x=$x y=$y heading=$hdg"
  "$NVF_BIN" --data "$NVF_DATA" --esm-schema "$NVF_SCH/fnv" --nif-schema "$NVF_SCH/nif" \
    --plugins "${NVF_PLUGIN_PATHS[@]}" --no-overlay --no-sound --no-voice --no-music \
    --explore --world TheStripWorldNew --cell 0,0 --hour 21 \
    --graphics enhanced --sun-shadows=quality --size 1600x1000 \
    --pos "$x,$y,1150" --heading "$hdg" --pitch 2 \
    --screenshot /tmp/shots/v2-strip-best.png --screenshot-delay 8 >/dev/null 2>&1
  ls -l /tmp/shots/v2-strip-best.png | awk '{print "  bytes:", $5}'
fi
