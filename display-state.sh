#!/bin/zsh
# display-state.sh — can anything present a frame right now?
#
# Three different states look the same to a screenshot check (a black PNG), and the fix
# differs for each:
#
#   awake    the display is on and the session is unlocked: a render is a real measurement
#   asleep   the display is off (or the lid is shut): a render is skipped, not failed
#   locked   the display is on but the login window covers the session: NOTHING can present
#            (this is the state on 2026-11-17 — `CGSSessionScreenIsLocked = true` — and it is
#            why every screenshot since 05:33 is pure black even after the display woke)
#
# Exit: 0 awake, 1 asleep, 2 locked, 3 unknown.
set -u
locked=$(ioreg -n Root -d1 -a 2>/dev/null | grep -A1 -i "CGSSessionScreenIsLocked" | grep -c "<true/>")
asleep=$(system_profiler SPDisplaysDataType 2>/dev/null | grep -c "Display Asleep: Yes")
online=$(system_profiler SPDisplaysDataType 2>/dev/null | grep -c "Online: Yes")

if (( locked )); then
  print -r -- "locked   the session is locked (CGSSessionScreenIsLocked=true): no frame can be presented"
  exit 2
elif (( asleep )); then
  print -r -- "asleep   the display is off (${online} display(s) online): wakes with caffeinate -u"
  exit 1
elif (( online )); then
  print -r -- "awake    the display is on and the session is unlocked: a render is measurable"
  exit 0
fi
print -r -- "unknown  no display state reported"
exit 3
