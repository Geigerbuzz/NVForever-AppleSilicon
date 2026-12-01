#!/bin/zsh
# Visual gate: render Goodsprings with a candidate binary and compare it against a known-good
# frame. A perf change that draws the wrong picture is worse than no change, and stale bind
# groups show up as wrong textures rather than as a crash -- which a log will not tell you.
#
# usage: ./verify.sh <binary> [label]
# exit: 0 = same picture (mean diff < 1.0/255 and < 1% of pixels off by >8), 2 = differs
set -u
BIN="${1:?usage: verify.sh <binary> [label]}"
LABEL="${2:-candidate}"
REF="${NVF_REF:-/Users/dora/Games/NVForever-native/reference-goodsprings.bmp}"
DATA="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
SCHEMAS="$HOME/Games/NVForever-native/schemas"
OUT=$(mktemp -t nvfverify).png

NVF_TEST_RUN_UNFOCUSED=1 "$BIN" --data "$DATA" \
  --esm-schema "$SCHEMAS/fnv" --nif-schema "$SCHEMAS/nif" \
  --cell Goodsprings --no-sound --no-voice --no-music \
  --size 1280x800 --screenshot "$OUT" > /tmp/verify.log 2>&1
rc=$?
errs=$(grep -c "ERROR" /tmp/verify.log)
if [[ ! -s "$OUT" ]]; then
  echo "  VERIFY FAIL: no screenshot (rc=$rc, errors=$errs)"; exit 1
fi

sips -s format bmp "$OUT" --out "${OUT%.png}.bmp" >/dev/null 2>&1
python3 - "$REF" "${OUT%.png}.bmp" "$LABEL" "$errs" <<'EOF'
import sys, struct
ref, new, label, errs = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]

def load(p):
    d = open(p,'rb').read()
    if d[:2] != b'BM': raise SystemExit(f"{p}: not a BMP")
    off = struct.unpack_from('<I', d, 10)[0]
    w, h = struct.unpack_from('<ii', d, 18)
    bpp = struct.unpack_from('<H', d, 28)[0]
    bpl = ((w*bpp//8)+3)//4*4
    return d, off, abs(w), abs(h), bpp, bpl

try:
    a, ao, w, h, bpp, bpl = load(ref)
    b, bo, w2, h2, bpp2, bpl2 = load(new)
except Exception as e:
    print(f"  {label}: cannot compare ({e})"); raise SystemExit(2)

if (w,h,bpp) != (w2,h2,bpp2):
    print(f"  {label}: size differs {w}x{h} vs {w2}x{h2}"); raise SystemExit(2)

step = bpp//8
tot = 0; diff = 0; big = 0
for y in range(h):
    ra = ao + y*bpl; rb = bo + y*bpl2
    for x in range(0, w*step, step):
        pa = a[ra+x:ra+x+3]; pb = b[rb+x:rb+x+3]
        d = sum(abs(pa[i]-pb[i]) for i in range(3))//3
        tot += 1; diff += d
        if d > 8: big += 1
mean = diff/tot
pct = 100*big/tot
ok = mean < 1.0 and pct < 1.0
print(f"  {label}: mean |diff| {mean:.2f}/255, {pct:.2f}% pixels off by >8, errors={errs}  "
      f"{'PASS' if ok else 'DIFFERS'}")
raise SystemExit(0 if ok else 2)
EOF
rc=$?
rm -f "$OUT" "${OUT%.png}.bmp"
exit $rc
