#!/bin/zsh
# The horde stress test: mass AI, gun animations, ragdolls, explosions and VFX at once.
#
#   §NOTE TAKES THE MOUSE while it runs (--play). Sound is off, but the cursor is captured,
#   so run it when you are not using the machine.
#
# Cast: 2 x COUNT BabyDeathclaws (EditorID Gecko, from the shipped ESM), set on each
# other as PlaceAtMe spawns them. The player gets Mercy (WeapNVGrenadeMachinegunUnique, FormID
# 0x0015FFF4: 3.1 shots/sec automatic, 25 mm grenades) and fires on a timer through the console
# aid, so the run covers weapon animation, projectile flight, explosion VFX, knockdown and
# ragdoll, with the engine's own sampler reporting the cost.
#
# The battle aid places actors at WORLDSPACE x,y -- not near the player. Defaults are Novac's
# position; pass X Y for another area.
#
# usage:
#   ./stress.sh                        # 15 a side in Novac
#   ./stress.sh 40 Novac 1280x800      # 40 a side
#   ./stress.sh 15 Goodsprings 1280x800 -71680 2048
set -u
COUNT="${1:-15}"
CELL="${2:-Novac}"
SIZE="${3:-1280x800}"
X="${4:-22528}"
Y="${5:--34820}"

BIN="$HOME/Games/NVForever-native/nvforever"
DATA="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
SCHEMAS="$HOME/Games/NVForever-native/schemas"

export NVF_TEST_RUN_UNFOCUSED=1
export NVF_PLAY_TEST_SAMPLE=5
export NVF_PLAY_TEST_SAMPLE_X=1
# Both sides are the same creature: every fighter is set on the nearest fighter of the other
# group, so this is a real brawl rather than a pile of idle actors.
export NVF_PLAY_TEST_BATTLE="15;CrDeathClawBaby:${COUNT}:${X}:${Y};CrDeathClawBaby:${COUNT}:$((${X}+200)):${Y}"
# Mercy in hand, then fire on a timer. NOTE the braces: `$t:Player` would be read by zsh as the
# `:P` path modifier and mangle every command after the first.
fire="18:Player.AddItem 0015FFF4 1;Player.EquipItem 0015FFF4 1;Player.FireWeapon WeapNVGrenadeMachinegunUnique"
for t in $(seq 19 0.5 68); do
  fire="${fire};${t}:Player.FireWeapon WeapNVGrenadeMachinegunUnique"
done
export NVF_PLAY_TEST_CONSOLE="$fire"

echo "stress: $((COUNT*2)) CrDeathClawBaby in $CELL @ $SIZE around ($X,$Y), Mercy 0.5 s timer"
echo "        (mouse is captured for ~75 s)"
"$BIN" --data "$DATA" --esm-schema "$SCHEMAS/fnv" --nif-schema "$SCHEMAS/nif" \
  --cell "$CELL" --play --no-voice --no-music \
  --graphics enhanced --sun-shadows --msaa 4 \
  --size "$SIZE" --run-seconds 75 --log-frame-times 5 --fps \
  2>&1 | grep -E "stress sample|frame time|fps counter|FireWeapon on|panic|ERROR|combat: |ragdoll|test aid"
