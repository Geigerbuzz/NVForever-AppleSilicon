#!/bin/zsh
# Install Fallout: New Vegas mods into NVForever's own mods folder.
#
#   NVForever reads  ~/Library/Application Support/NVForever/mods/  as an overlay ABOVE the
#   game's Data folder (Vfs::open_for_plugins_in: mod loose files beat Data's, mod archives
#   beat Data's, and a plugin in the mods folder is opened instead of Data's copy). So mods
#   install here and the game install stays untouched.
#
# It also SORTS the mods for you by what the engine can actually do:
#   · no .dll                     -> works (assets, records, UI xml)
#   · ships a .dll                -> NVSE plugin: NVForever never loads plugin DLLs, so the
#                                    files install but the feature cannot run (reported, not hidden)
#   · .fomod / installer scripts  -> needs a human choice; files are installed as-is, flat
#
# usage:
#   ./modctl.sh install <archive|directory> [name] [--delete]
#                                                    install one mod; --delete removes the
#                                                    archive afterwards (the installed copy
#                                                    is what the engine reads)
#   ./modctl.sh install-all                          every archive in ~/Downloads/nvmods
#   ./modctl.sh list                                 what is installed
#   ./modctl.sh plugins                              show NVForever's plugin list
#   ./modctl.sh remove <name>                        uninstall a mod
set -u
HOME_DIR="$HOME/Library/Application Support/NVForever"
MODS="$HOME_DIR/mods"
PTXT="$HOME_DIR/plugins.txt"
INBOX="$HOME/Downloads/nvmods"

typeset -A CLASS

stage() {  # $1 archive or dir -> prints a temp dir with the payload
  local src="$1" tmp
  tmp=$(mktemp -d)
  case "$src" in
    *.7z)  7z x -y -o"$tmp" "$src" >/dev/null 2>&1 ;;
    *.zip) unzip -q -o "$src" -d "$tmp" ;;
    *.rar) (unar -q -o "$tmp" "$src" >/dev/null 2>&1 || unrar x -y "$src" "$tmp/" >/dev/null 2>&1) || echo "  (rar: install unar)" >&2 ;;
    *.tar.gz|*.tgz) tar xzf "$src" -C "$tmp" ;;
    *) cp -R "$src"/. "$tmp"/ ;;
  esac
  print -r -- "$tmp"
}

install_one() {
  local src="$1" name="${2:-}"
  [[ -e "$src" ]] || { echo "no such file: $src"; return 1 }
  [[ -z "$name" ]] && name=$(basename "$src" | sed -E 's/\.(7z|zip|rar|tar\.gz|tgz)$//')

  local tmp; tmp=$(stage "$src")
  # Payload: a Data/ folder if present, else the archive root (strip one wrapper dir).
  local payload="$tmp"
  if [[ -d "$tmp/Data" ]]; then payload="$tmp/Data"
  elif [[ $(ls "$tmp" | wc -l) -eq 1 ]]; then
    # Unwrap a single top-level folder (the mod's own name wrapper), but NEVER an
    # asset root. An archive whose only top-level folder is `textures/` is a
    # texture mod: its files must keep their `textures/` prefix. Flattening it
    # installs everything one level up, where the engine never looks for it —
    # which is exactly what happened to six Pip-Boy icon packs, Clean Tops
    # Interior, Consistent Pip-Boy Icons, Loading Screens and Tribal Armor
    # Restored: installed, reported fine, and completely inert.
    local inner; inner="$(ls "$tmp" | head -1)"
    case "${inner:l}" in
      textures|meshes|sound|music|menus|shaders|misc|vis|programs|interface|nvse|fomod|config|docs|uio) ;;
      *) [[ -d "$tmp/$inner" ]] && payload="$tmp/$inner" ;;
    esac
  fi

  local dlls esps
  dlls=$(find "$payload" -maxdepth 3 -iname '*.dll' | head -3)
  # Never auto-enable a plugin that lives under a compatibility / optional / patch folder:
  # those are built against mods that may not be installed (JustAssortedMods, JWW, AWOP,
  # TTW, YUP), and a plugin with a missing master is a broken load order. It is installed
  # and stays on disk; the owner enables it by hand if the other mod is present.
  esps=$(find "$payload" -maxdepth 3 \( -iname '*.esp' -o -iname '*.esm' \) \
         | grep -viE '/(compatib|optional|patch|patches|alternative|variants?)/' | head -20)

  rm -rf "$MODS/$name"
  mkdir -p "$MODS/$name"
  # Copy, flattening a leading Data/ if the wrapper detection missed one.
  if [[ -d "$payload/Data" ]]; then cp -R "$payload/Data"/. "$MODS/$name"/; else cp -R "$payload"/. "$MODS/$name"/; fi
  rm -rf "$tmp"

  for r in "$MODS/$name"/*(N/); do
    local b; b="${$(basename "$r"):l}"
    case "$b" in
      interface|dungeons|map|icons|pipboyimages|dlc0[0-9]|dlcanch|dlcpitt|nvdlc[0-9]*|nvdlcpre[0-9]*|landscape|clutter|architecture|characters|effects|weapons|armor)
        echo "  [$name] WARNING: '$b/' sits at the mod root — an asset folder that lost its" \
             "textures/ or meshes/ level; the engine will not find it. Check the archive layout." ;;
    esac
  done
  mkdir -p "$HOME_DIR" && touch "$PTXT"
  local registered=0
  : > "$MODS/$name/.modctl-plugins"
  while IFS= read -r p; do
    [[ -z "$p" ]] && continue
    local base; base=$(basename "$p")
    echo "$base" >> "$MODS/$name/.modctl-plugins"
    grep -qix "\*\?$base" "$PTXT" || { echo "*$base" >> "$PTXT"; ((registered++)); }
  done <<< "$esps"

  if [[ -n "$dlls" ]]; then
    echo "  [$name] INSTALLED, but ships NVSE plugin DLLs — NVForever never loads these:"
    echo "$dlls" | sed 's/^/      /'
    echo "      the content (textures/meshes/records) still applies; the DLL feature does not."
  elif (( registered > 0 )); then
    echo "  [$name] installed, $registered plugin(s) enabled"
  else
    echo "  [$name] installed (no plugin to enable)"
  fi

  # `--delete`: the installed copy is what the engine reads; the archive is only the
  # source. Deleting it after a successful install is how a 12 GB Downloads folder and a
  # 12 GB overlay both fit on a laptop. Never deletes a directory install.
  if (( DELETE_ARCHIVE )) && [[ -f "$src" ]]; then
    if rm -f -- "$src"; then
      echo "  [$name] archive deleted: $src"
    else
      echo "  [$name] could not delete $src" >&2
    fi
  fi
}

DELETE_ARCHIVE=0
if [[ " $* " == *" --delete "* ]] || [[ "${NVF_DELETE_ARCHIVE:-0}" == "1" ]]; then
  DELETE_ARCHIVE=1
fi
set -- ${@:#--delete}

case "${1:-}" in
  install)      install_one "${2:?usage: modctl.sh install <archive> [name] [--delete]}" "${3:-}" ;;
  install-all)  mkdir -p "$INBOX"
                echo "installing from $INBOX"
                for f in "$INBOX"/*(.); do install_one "$f"; done
                echo; echo "plugin list now:"; sed 's/^/  /' "$PTXT" 2>/dev/null ;;
  list)         ls -1 "$MODS" 2>/dev/null | sed 's/^/  /' || echo "  (nothing installed)" ;;
  plugins)      sed 's/^/  /' "$PTXT" 2>/dev/null || echo "  (no plugins.txt yet)" ;;
  remove)       n="${2:?usage: modctl.sh remove <name>}"
                if [[ -f "$MODS/$n/.modctl-plugins" ]]; then
                  while IFS= read -r pl; do
                    [[ -z "$pl" ]] && continue
                    grep -vix "\*\?$pl" "$PTXT" > "$PTXT.tmp" 2>/dev/null && mv "$PTXT.tmp" "$PTXT"
                  done < "$MODS/$n/.modctl-plugins"
                fi
                rm -rf "$MODS/$n"
                echo "  removed $n (its plugin lines cleared)" ;;
  *) sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//' ;;
esac
