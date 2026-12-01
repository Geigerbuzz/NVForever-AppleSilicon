#!/bin/zsh
# watch-inbox.sh — install archives as they land in a dedicated inbox.
#
# Free Nexus accounts cannot fetch files through the API (download links are Premium), so
# the flow is: a browser queue you click, archives saved into one folder, and this watcher
# installing each one the moment it is complete. Only that folder is watched — never
# ~/Downloads itself, where unrelated zips live.
#
#   ./watch-inbox.sh            watch ~/Downloads/nvmods until Ctrl-C
#   ./watch-inbox.sh --once     install what is there now and exit
#
# Each archive is installed with `modctl.sh install <file> <Name> --delete`, so the archive
# disappears once its contents are in the overlay (the order you asked for). Name comes from
# the file name with the Nexus id/version stripped: "Mojave Nights-44381-1-0.zip" -> "MojaveNights".
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
INBOX="${NVF_INBOX:-$HOME/Downloads/nvmods}"
mkdir -p "$INBOX"
LOG="$HERE/inbox-installed.log"
QUEUE="${NVF_QUEUE:-$HERE/queue.tsv}"
REJECT="$INBOX/rejected"; mkdir -p "$REJECT"

# If a queue from nexus-queue.py is present, hold each archive to its expected size and
# SHA-256 before installing it. A file that fails goes to inbox/rejected and is never
# installed — cheaper than discovering a corrupt BSA three scenes later.
typeset -A Q_SIZE Q_SHA
if [[ -f "$QUEUE" ]]; then
  while IFS=$'\t' read -r mod_id mod ver fid file size sha note; do
    [[ "$mod_id" == "mod_id" || -z "$file" ]] && continue
    Q_SIZE[$file]="$size"; Q_SHA[$file]="$sha"
  done < "$QUEUE"
  print "queue: $((${#Q_SIZE} + 0)) expected file(s) from $QUEUE"
fi

verify() { # 0 = ok (or unknown), 1 = wrong
  local f="$1" b="${1:t}"
  [[ -n "${Q_SIZE[$b]:-}" ]] || return 0
  local want="${Q_SIZE[$b]}" got; got=$(stat -f%z "$f")
  if [[ "$want" != "0" && "$want" != "$got" ]]; then
    print "   REJECTED (size $got, expected $want): $b" >&2; return 1
  fi
  local sha="${Q_SHA[$b]:-}"
  if [[ -n "$sha" ]]; then
    local have; have=$(shasum -a 256 "$f" | cut -d' ' -f1)
    if [[ "$have" != "$sha" ]]; then
      print "   REJECTED (sha256 mismatch): $b" >&2; return 1
    fi
  fi
  return 0
}

name_for() {
  local b="${1:t:r}"
  # Strip every trailing "-<digits>" group: "-83432-5-07-1710266119" -> nothing.
  while [[ "$b" == *-[0-9]* ]]; do b="${b%-[0-9]*}"; done
  b="${b%-}"
  print -r -- "$(print -r -- "$b" | sed -E 's/[^A-Za-z0-9]+//g')"
}

install_file() {
  local f="$1"
  [[ -f "$f" ]] || return 0
  if ! verify "$f"; then
    mv -f "$f" "$REJECT/" 2>/dev/null
    print "$(date -u +%Y-%m-%dT%H:%M:%SZ)	$f	REJECTED" >> "$LOG"
    return 0
  fi
  local n; n=$(name_for "$f")
  [[ -z "$n" ]] && n="mod$(date +%s)"
  print "== $(date +%H:%M:%S) $f  ->  $n"
  "$HERE/modctl.sh" install "$f" "$n" --delete 2>&1 | grep -E "installed|INSTALLED|archive deleted|WARNING|no such" | sed 's/^/   /'
  print "$(date -u +%Y-%m-%dT%H:%M:%SZ)	$f	$n" >> "$LOG"
}

stable() { # a file still being written changes size; wait until it stops
  local f="$1" a b
  a=$(stat -f%z "$f" 2>/dev/null || echo 0)
  sleep 3
  b=$(stat -f%z "$f" 2>/dev/null || echo 0)
  [[ "$a" == "$b" && "$a" -gt 0 ]]
}

if [[ "${1:-}" == "--once" ]]; then
  for f in "$INBOX"/*(.N); do stable "$f" && install_file "$f"; done
  exit 0
fi

print "watching $INBOX  (Ctrl-C to stop)"
print "archives install as they finish downloading; they are deleted after install"
while true; do
  for f in "$INBOX"/*(.N); do stable "$f" && install_file "$f"; done
  sleep 5
done
