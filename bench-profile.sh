#!/bin/zsh
# bench-profile.sh — one roaming launch of a `profile` build, with the span profile on.
#
#   ./bench-profile.sh <label> --play --graphics enhanced --msaa 1
#
# Same route, window, lock and telemetry as bench.sh; adds:
#   NVF_PLAY_TEST_PROFILE=<s>        per-window span table (needs --features profile)
#   NVF_PLAY_TEST_PROFILE_COUNTS=1   physics refreshes and AI counts
#   NVF_PLAY_TEST_PROFILE_HITCH_MS=40  list the spans of every frame over 40 ms
#
# The binary is NVF_BIN, defaulting to ./nvforever-profile. A build without the feature
# logs "no spans seen", which profile-analyze.py reports plainly.
#
# Compare the SPANS, not the frame time: Bevy's `trace` feature makes the frames slower.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
if [[ -z "${NVF_BIN:-}" ]]; then
  if [[ -x "$HERE/nvforever-profile" ]]; then
    export NVF_BIN="$HERE/nvforever-profile"
  else
    print -r -- "bench-profile: no nvforever-profile; build one with" \
      "'cargo build --release -p nvforever --features nvforever/profile'"
    exit 2
  fi
fi
export NVF_PLAY_TEST_PROFILE="${NVF_PROFILE_SECS:-5}"
export NVF_PLAY_TEST_PROFILE_COUNTS=1
export NVF_PLAY_TEST_PROFILE_HITCH_MS="${NVF_PROFILE_HITCH_MS:-40}"
exec "$HERE/bench.sh" "$@"
