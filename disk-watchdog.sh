#!/bin/zsh
# disk-watchdog.sh — stop runaway builds before the disk fills.
#
# Checks the root volume every 60 s. Below WARN (default 4 GB): log it, create DISK-LOW,
# and stop cargo/rustc once. Below HARD (4 GB): log loudly. When space recovers, remove
# DISK-LOW and say so. Installed as a LaunchAgent (com.nvforever.diskwatch), so it survives
# terminal sessions.
#
#   NVF_DISK_WARN_GB=10 NVF_DISK_HARD_GB=5 ./disk-watchdog.sh     (foreground)
#
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
LOG="$HERE/disk-watchdog.log"
FLAG="$HERE/DISK-LOW"
WARN="${NVF_DISK_WARN_GB:-4}"
HARD="${NVF_DISK_HARD_GB:-2}"

# One line at start so the log says which thresholds are live.
print -r -- "$(date '+%Y-%m-%d %H:%M:%S') watchdog start: warn ${WARN}GB, hard ${HARD}GB, root $HERE" >> "$LOG"

while true; do
  free_gb=$(df -g / | awk 'NR==2 {print $4}')
  ts=$(date '+%Y-%m-%d %H:%M:%S')
  if [[ "$free_gb" == <-> ]]; then
    if (( free_gb < HARD )); then
      print -r -- "$ts HARD ${free_gb}GB free: killing cargo/rustc" >> "$LOG"
      touch "$FLAG"
      pkill -TERM -x cargo 2>/dev/null
      pkill -TERM -x rustc 2>/dev/null
    elif (( free_gb < WARN )); then
      if [[ ! -f "$FLAG" ]]; then
        print -r -- "$ts ALERT ${free_gb}GB free (<${WARN}GB): stopping cargo/rustc" >> "$LOG"
        touch "$FLAG"
        pkill -TERM -x cargo 2>/dev/null
        pkill -TERM -x rustc 2>/dev/null
      fi
    else
      if [[ -f "$FLAG" ]]; then
        print -r -- "$ts recovered: ${free_gb}GB free" >> "$LOG"
        rm -f "$FLAG"
      fi
    fi
  fi
  sleep 60
done
