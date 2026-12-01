#!/bin/zsh
# soak.sh — is the list stable, and does memory stay flat?
#
#   ./soak.sh [minutes] [cell]
#
# Runs the current load order in the free-camera explorer for N minutes (default 5),
# sampling the process's resident memory every 5 s, and reports first/min/max/last, the
# frame count and rate, plus every "warning: plugin" line. A leak shows up as RSS climbing
# steadily; a bad mesh or texture shows up as repeated decode warnings in the log.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"
MINUTES="${1:-5}"
CELL="${2:-Goodsprings}"
OUT="$HERE/soak-out"; mkdir -p "$OUT"
log="$OUT/soak-$(date +%Y%m%d-%H%M%S).log"
csv="${log%.log}.rss"

swapouts() { vm_stat | awk '/Swapouts/ {gsub("\\.","",$2); print $2+0}'; }
swap_before=$(swapouts)

"$NVF_BIN" "${NVF_COMMON[@]}" --size 1280x800 --cell "$CELL" --hour 12 \
  --time-scale 0 --explore --run-seconds $(( MINUTES * 60 )) > "$log" 2>&1 &
pid=$!
print "soaking $MINUTES min in $CELL (pid $pid)…"
: > "$csv"
while kill -0 $pid 2>/dev/null; do
  # `ps` returns nothing between fork and exec, and a sample of 0 MB is not a measurement:
  # keep only real samples (the first version divided by one and crashed).
  rss=$(ps -o rss= -p $pid 2>/dev/null | tr -d ' ')
  [[ -n "$rss" ]] && (( rss > 0 )) && print -r -- "$(date +%s) $(( rss / 1024 ))" >> "$csv"
  sleep 5
done
wait $pid; rc=$?
swap_after=$(swapouts)

python3 - "$csv" "$log" "${swap_before:-0}" "${swap_after:-0}" <<'PYEOF'
import re, sys
rows = [l.split() for l in open(sys.argv[1]) if l.strip()]
mb = [float(r[1]) for r in rows if float(r[1]) > 0]
if len(mb) < 2:
    print("  too few samples to judge"); raise SystemExit(0)
# Warm-up: shader compile, archive index and the first cells make the opening seconds
# unrepresentative; measure the steady state.
steady = mb[1:] if len(mb) > 6 else mb
first, last, lo, hi = steady[0], steady[-1], min(mb), max(mb)
drift = last - first
pct = drift / first * 100 if first else 0.0
verdict = ("flat" if abs(pct) < 5 else
           "rising — look for a leak" if pct > 0 else
           "falling — file-backed pages reclaimed" )
print(f"  RSS  peak {hi:7.1f} MB   steady {first:7.1f} → {last:7.1f} MB   ({pct:+.1f}%)   {verdict}")
s0, s1 = int(sys.argv[3]), int(sys.argv[4])
if s1 >= s0:
    swapped = s1 - s0
    note = ("— the list does not fit in memory comfortably" if swapped > 20000
            else "— no memory pressure: a falling RSS is page cache being reclaimed, not a leak"
            if swapped == 0 else "— fine")
    print(f"  swapouts during the run: {swapped:,} pages ({swapped * 16384 / 2**20:.0f} MB) {note}")
log = open(sys.argv[2], errors="replace").read()
m = re.search(r"run finished after ([\d.]+)s: (\d+) cells loaded.*?(\d+) frames \(([\d.]+) per second\)", log, re.S)
if m:
    print(f"  {m.group(3)} frames at {m.group(4)}/s over {m.group(1)}s, {m.group(2)} cells")
warn = [l for l in log.splitlines() if "warning: plugin" in l]
print(f"  plugins left out: {len(warn)}")
for l in warn[:5]: print("   ", l[-120:])
PYEOF
print "  log $log"
exit $rc
