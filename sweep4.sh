#!/bin/zsh
# sweep4.sh — the 96-plugin native sweep, but only on an idle machine.
#
# The first attempt measured the compiler agent's cargo build instead of the game (see PERF.md's
# retraction). So this watches until cargo, rustc and nvforever are all absent for 20 s, then runs
# three scenes, three runs each, and writes label/best/median/cpu/valid to perf-sweep4.tsv.
set -u
cd "$(dirname "$0")"
source ./nvf-env.sh
mkdir -p sweep-out4

waited=0
while pgrep -x cargo >/dev/null || pgrep -x rustc >/dev/null || pgrep -x nvforever >/dev/null; do
  if (( waited >= 2400 )); then
    print -r -- "waited 40 min and the machine is still busy — not measuring"
    exit 3
  fi
  sleep 30
  waited=$((waited + 30))
done
sleep 20
print -r -- "idle after ${waited}s; starting"

printf 'label\tbest_ms\tmedian_ms\tcpu_ms_per_frame\tvalid\n' > perf-sweep4.tsv

for spec in "goodsprings-day:Goodsprings:12" "novac-day:Novac:12" "strip-day:The Strip:20"; do
  label=${spec%%:*}
  rest=${spec#*:}
  cell=${rest%%:*}
  hour=${rest##*:}
  out=$(./perf.sh "96pl-$label-msaa4" --runs 3 --size 3024x1964 \
        --plugins "${NVF_PLUGIN_PATHS[@]}" --msaa 4 --cell "$cell" --hour "$hour" 2>&1)
  print -r -- "$out" > "sweep-out4/$label.txt"
  line=$(print -r -- "$out" | grep '=>' | tail -1)
  best=$(print -r -- "$line" | sed -nE 's/.*best ([0-9.]+) ms.*/\1/p')
  med=$(print -r -- "$line" | sed -nE 's/.*median ([0-9.]+) ms.*/\1/p')
  cpu=$(print -r -- "$out" | grep -oE 'cpu +[0-9.]+' | awk '{print $2}' | sort -n | awk '{a[NR]=$1} END{if(NR==0){print "NA"} else if(NR%2){print a[(NR+1)/2]} else {print (a[NR/2]+a[NR/2+1])/2}}')
  valid=$(print -r -- "$line" | sed -nE 's/.*\| ([0-9]+) valid.*/\1/p')
  printf '%s\t%s\t%s\t%s\t%s\n' "96pl-$label-msaa4" "${best:-NA}" "${med:-NA}" "${cpu:-NA}" "${valid:-0}" >> perf-sweep4.tsv
  print -r -- "$line"
done

print -r -- "=== table ==="
cat perf-sweep4.tsv
