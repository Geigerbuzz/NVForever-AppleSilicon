#!/bin/zsh
# setup-mini.sh — make the Mac mini a headless build/test host for the same load order.
#
# Run this ON the laptop; it copies the harness (scripts and schemas, not binaries or archives)
# and writes the environment the scripts need, since the mini's game data and mods live at
# space-free paths (macOS's rsync splits remote paths on spaces):
#
#   ~/fnv-Data   the game's Data folder (9.1 GB)
#   ~/fnv-mods   the mod overlay (13 GB)
#   ~/fnv-home   NVForever's home: plugins.txt, saves, logs
#
# It then gates the load order on the mini, headless.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
MINI="${NVF_MINI:-doras-mac-mini}"

print -r -- "1. harness -> $MINI:~/nvf-harness"
ssh "$MINI" 'mkdir -p ~/nvf-harness ~/fnv-home'
rsync -a --exclude 'downloads-*' --exclude 'snapshots' --exclude 'soak-out' --exclude 'gate-out' \
      --exclude 'nvforever*' --exclude 'fnvtool*' --exclude '*.png' --exclude 'backups' \
      "$HERE/." "$MINI:nvf-harness/"

print -r -- "2. environment file"
ssh "$MINI" 'cat > ~/nvf-harness/nvf-mini-env.sh <<"EOF"
# The mini's own paths (see setup-mini.sh): data and mods copied space-free from the laptop.
export NVF_DATA="$HOME/fnv-Data"
export NVF_MODS_DIR="$HOME/fnv-mods"
export NVF_HOME_DIR="$HOME/fnv-home"
export NVF_PLUGINS_FILE="$HOME/fnv-home/plugins.txt"
export NVF_SCH="$HOME/nvf-harness/schemas"
export NVF_BIN="$HOME/nvf-harness/nvforever"
EOF
cp ~/fnv-home-plugins.txt ~/fnv-home/plugins.txt 2>/dev/null || true
echo "  plugins: $(grep -c "^*" ~/fnv-home/plugins.txt 2>/dev/null) enabled"'

print -r -- "3. binary (the laptop's, so the mini tests exactly what a player gets)"
scp "$HERE/nvforever" "$MINI:nvf-harness/nvforever"
scp "$HERE/fnvtool" "$MINI:nvf-harness/fnvtool"

print -r -- "4. gate on the mini, headless"
ssh "$MINI" 'cd ~/nvf-harness && source ./nvf-mini-env.sh && ./gate.sh 2>&1 | tail -6'
