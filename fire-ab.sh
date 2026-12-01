#!/bin/zsh
# fire-ab.sh — the Strip spot with a 10mm SMG fired for 12 s at the road; prints, per variant,
# the frame times while firing (from the on-screen counter, logged every second, between the
# first and last shot) against the seconds before.
#
#   ./fire-ab.sh <tag> <rounds> variant…      variant: base | env:VAR=val[ VAR=val…]
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
tag="${1:?tag}"; rounds="${2:?rounds}"; shift 2
for r in $(seq 1 $rounds); do
  for v in "$@"; do
    envs=(); [[ $v == env:* ]] && envs=(${=v#env:})
    name=${${v//[:=]/_}//NVF_/}; label="fire-$tag-$name-$r"
    env NVF_STRIP_ATTRIBUTION=1 NVF_STRIP_RUN=45 NVF_FPS_LOG=1 \
      NVF_PLAY_TEST_SCRIPT="2:call:player:AddItem:Weap10mmSubmachineGun:1,2:call:player:AddItem:Ammo10mm:900,2.5:call:player:EquipItem:Weap10mmSubmachineGun" \
      NVF_PLAY_TEST_CONTROL="5:weapon,18:fire,30:fire" NVF_PLAY_TEST_LOOK="8:180:-25" \
      $envs "$HERE/strip-native.sh" "$label" >/dev/null 2>&1
    python3 -I - "$HERE/bench-logs/strip-native-$label.log" "$name round $r" <<'EOF'
import re, sys
L = [re.sub(r'\x1b\[[0-9;]*m', '', l) for l in open(sys.argv[1], errors='replace')]
def t(l):
    m = re.match(r'\S+T(\d+):(\d+):([\d.]+)Z', l)
    return int(m[1]) * 3600 + int(m[2]) * 60 + float(m[3]) if m else None
shots = [t(l) for l in L if 'kick: shot' in l]
fps = [(t(l), float(m[1])) for l in L for m in [re.search(r'fps counter: FPS \d+\s+([\d.]+) ms', l)] if m]
if not shots:
    print(sys.argv[2], ': no shots'); sys.exit()
a, b = min(shots), max(shots)
during = [ms for tt, ms in fps if a + 1 <= tt <= b + 0.5]
before = [ms for tt, ms in fps if a - 8 <= tt < a]
avg = lambda x: sum(x) / len(x) if x else float('nan')
print(f"{sys.argv[2]}: {len(shots)} shots; before {avg(before):.1f} ms, while firing {avg(during):.1f} ms (worst second {max(during) if during else float('nan'):.1f})")
EOF
  done
done
