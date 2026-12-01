#!/bin/zsh
# play.sh — start NVForever the way the owner actually wants to look at it.
#
# The engine's own default for play is now `--graphics enhanced` (ambient occlusion, longer sun
# shadows, bloom, sharpening, 16× anisotropic filtering, light shafts, water reflections), but this
# script states it explicitly so the picture does not depend on a default that may change again.
#
#   ./play.sh                 windowed, enhanced
#   ./play.sh --graphics vanilla   the parity picture, for comparison
#
# What is NOT in this script: Windows shader DLLs (Shader Loader, Real Time Reflections, Parallax
# Shaders, Climate Control). Those never load here; their effects are implemented natively in the
# engine (see FRAMEWORKS-PARITY.md) and switched on with --graphics / the settings page.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
source "$HERE/nvf-env.sh"

exec "$NVF_BIN" "${NVF_COMMON[@]}" \
  --play --graphics enhanced --sun-shadows=quality \
  --size "${NVF_PLAY_SIZE:-1920x1200}" \
  --no-overlay "$@"
