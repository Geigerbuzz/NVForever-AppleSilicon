#!/bin/bash
# bench.sh — frame-time runs whose numbers cannot quietly lie (macOS, NVForever).
#
# Why this exists.  `--log-frame-times` promises "not held to the display's refresh", but no
# log could prove it: the engine printed no line naming the present mode the window's surface
# actually got, and its `gpu time:` line printed `-0.00 ms` (Rust's empty f64 sum is -0.0)
# whether the GPU was idle or the timestamps were missing.  A run whose mode is unknown is not
# a measurement.  This script therefore
#
#   1. sets NVF_TEST_MEASURE=1 (patch `measure.patch`): display sync off, cap 0, whatever the
#      INI says, and the engine logs `present mode <mode> configured on the surface`;
#   2. refuses to report a number unless the log contains that line with `Immediate` (Metal's
#      `displaySyncEnabled = false`) and the run's own `frame time:` and CPU lines;
#   3. samples the load average before, during and after, refuses to start on a contended
#      machine, and marks a run contended if it became busy while running;
#   4. runs every configuration twice and reports both runs; it prints NO NUMBER when the two
#      disagree by more than max(0.5 ms, 5 %);
#   5. prints CPU ms/frame (main world input to the hand-off to the render thread) next to
#      wall ms/frame, so "wall - CPU" says whether the frame is still waiting on the display.
#
# Usage:
#   reports/bench.sh --exe ~/Games/NVForever-native/nvforever \
#                    --data "/Users/dora/Games/.../Data" --size 1280x800 --seconds 40
#   reports/bench.sh --set "vanilla|--graphics vanilla" --set "enhanced|--graphics enhanced"
#
# Defaults: Goodsprings at noon, the explorer camera, no sound/voice/music, 1280x800, 40 s a
# run with a `frame time:` line every 10 s (the first window is dropped as warm-up).  The
# window must stay visible and unoccluded: an occluded layer presents differently and the run
# is not comparable (the engine cannot detect that for you).
set -o pipefail

EXE="${NVF_EXE:-$PWD/target/release/nvforever}"
DATA="${NVF_DATA:-}"
SIZE="1280x800"
SECONDS_PER_RUN=40
EVERY=10
SCENE="--cell Goodsprings --explore --no-sound --no-voice --no-music"
EXTRA=()
SETS=("default|")

die() { printf 'bench: %s\n' "$*" >&2; exit 2; }
note() { printf 'bench: %s\n' "$*" >&2; }

while [ $# -gt 0 ]; do
    case "$1" in
        --exe) EXE="$2"; shift 2 ;;
        --data) DATA="$2"; shift 2 ;;
        --size) SIZE="$2"; shift 2 ;;
        --seconds) SECONDS_PER_RUN="$2"; shift 2 ;;
        --every) EVERY="$2"; shift 2 ;;
        --set) SETS+=("$2"); shift 2 ;;
        --no-scene) SCENE=""; shift ;;
        --help|-h) sed -n '2,32p' "$0"; exit 0 ;;
        --) shift; EXTRA=("$@"); break ;;
        *) die "unknown argument: $1 (see --help)" ;;
    esac
done

[ -x "$EXE" ] || die "no executable at $EXE (set --exe or NVF_EXE)"
case "$EXE" in
    /*) ;;
    *) EXE="$(cd "$(dirname "$EXE")" && pwd)/$(basename "$EXE")" ;;
esac
[ "$SECONDS_PER_RUN" -ge $((EVERY * 2)) ] || die "a run needs at least two logged windows: --seconds >= 2 x --every"

NCPU=$(sysctl -n hw.ncpu 2>/dev/null || echo 0)
[ "$NCPU" -gt 0 ] || die "cannot read hw.ncpu"
# Half the cores busy is already enough to move a frame time at this scale (M2 Pro has 6P+4E:
# two busy efficiency cores can hold the render thread back).  Refuse to start above this and
# mark a run contended if it crosses 0.9 x cores while it runs.
START_LIMIT=$(awk -v n="$NCPU" 'BEGIN { printf "%.2f", n * 0.5 }')
HARD_LIMIT=$(awk -v n="$NCPU" 'BEGIN { printf "%.2f", n * 0.9 }')

load1() { sysctl -n vm.loadavg 2>/dev/null | tr -d '{}' | awk '{ print $1 }'; }
over() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }'; }

OUT="${TMPDIR:-/tmp}/nvf-bench-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$OUT" || die "cannot make $OUT"
note "runs and parsed results in $OUT"

# ---------------------------------------------------------------- one run

# parse LOG -> "aid|wall_mean|wall_slow|frames|cpu|fps|gpu|present"
parse() {
    awk '
        /test aid NVF_TEST_MEASURE: display sync off/ { aid = 1 }
        /present mode [A-Za-z]+ configured on the surface/ {
            match($0, /present mode [A-Za-z]+ configured/)
            present = substr($0, RSTART + 13, RLENGTH - 13 - 11)
        }
        /frame time: [0-9.]+ ms mean/ {
            match($0, /frame time: /)
            s = substr($0, RSTART + RLENGTH)
            nw = split(s, w, " ")
            if (nw >= 8) { n++; mean[n] = w[1] + 0; sl[n] = w[4] + 0; fr[n] = w[8] + 0 }
        }
        /frame pace: [0-9.]+ fps/ {
            np = split($0, parts, "; ")
            if (np >= 2) {
                match(parts[1], /frame pace: [0-9.]+ fps/)
                fps = substr(parts[1], RSTART + 12, RLENGTH - 12 - 4) + 0
                split(parts[2], b, " "); cpu = b[4] + 0
            }
        }
        /gpu time: no pass timestamps/ { gpu = "none" }
        /gpu time: [-0-9.]+ ms in all top-level passes/ {
            match($0, /gpu time: [-0-9.]+/)
            gpu = substr($0, RSTART + 10, RLENGTH - 10) + 0
        }
        END {
            if (gpu != "" && gpu != "none" && gpu + 0 <= 0) gpu = "none"   # -0.00: no samples
            # Median of the windows after the first (that one includes the cache warm-up).
            k = 0
            for (i = (n >= 3 ? 2 : 1); i <= n; i++) {
                a[++k] = mean[i]
                frames += fr[i]
                if (sl[i] > slow) slow = sl[i]
            }
            for (i = 2; i <= k; i++) { x = a[i]; j = i - 1; while (j >= 1 && a[j] > x) { a[j + 1] = a[j]; j-- } a[j + 1] = x }
            med = (k == 0) ? 0 : ((k % 2) ? a[(k + 1) / 2] : (a[k / 2] + a[k / 2 + 1]) / 2)
            printf "%d|%.3f|%.3f|%d|%s|%s|%s|%s\n",
                (aid == "" ? 0 : aid), med, slow, frames,
                (cpu == "" ? "?" : sprintf("%.3f", cpu)),
                (fps == "" ? "?" : sprintf("%.1f", fps)),
                (gpu == "" ? "?" : gpu),
                (present == "" ? "?" : present)
        }' "$1"
}

# field I of "a|b|c|..."
field() { printf '%s' "$1" | cut -d'|' -f"$2"; }

run_one() { # LABEL RUN_NO LOG [config args...] -> "parsed|highest load during"
    local label="$1" n="$2" log="$3"
    shift 3
    local cfgargs=("$@")
    local before during
    before=$(load1)
    if over "$before" "$START_LIMIT"; then
        note "$label run $n: NOT STARTED — load average $before is over the start limit $START_LIMIT on $NCPU cores"
        printf 'CONTENDED|0|0|0|?|?|?|?|%s\n' "$before"
        return
    fi
    local samples="$log.load"
    : >"$samples"
    ( while :; do printf '%s %s\n' "$(date +%s)" "$(load1)" >>"$samples"; sleep 2; done ) 2>/dev/null &
    local sampler=$!
    note "$label run $n: starting (load $before)"
    local started=$SECONDS
    local -a data_args=()
    local -a scene_args=()
    [ -n "$DATA" ] && data_args=(--data "$DATA")
    [ -n "$SCENE" ] && scene_args=($SCENE)
    (
        cd "$(dirname "$EXE")" || exit 1
        env NVF_TEST_MEASURE=1 NVF_PACE_LOG=1 NVF_TEST_RUN_UNFOCUSED=1 \
            "$EXE" "${data_args[@]}" "${scene_args[@]}" \
            --size "$SIZE" --run-seconds "$SECONDS_PER_RUN" --log-frame-times "$EVERY" \
            "${EXTRA[@]}" "${cfgargs[@]}" >"$log" 2>&1
    )
    local status=$?
    kill "$sampler" 2>/dev/null
    wait "$sampler" 2>/dev/null
    note "$label run $n: finished in $((SECONDS - started)) s (exit $status), log $log"
    during=$(awk 'NR == 1 { m = $2 } $2 > m { m = $2 } END { printf "%.2f", m }' "$samples" 2>/dev/null)
    [ -n "$during" ] || during=0
    printf '%s|%s\n' "$(parse "$log")" "$during"
}

# ---------------------------------------------------------------- verdicts

verdict_config() { # LABEL "parse|load" "parse|load"
    local label="$1" a="$2" b="$3"
    local pa="${a%|*}" pb="${b%|*}" la="${a##*|}" lb="${b##*|}"
    local wa wb ca cb ga gb fa fb sa sb
    wa=$(field "$pa" 2); wb=$(field "$pb" 2)
    sa=$(field "$pa" 3); sb=$(field "$pb" 3)
    fa=$(field "$pa" 4); fb=$(field "$pb" 4)
    ca=$(field "$pa" 5); cb=$(field "$pb" 5)
    ga=$(field "$pa" 7); gb=$(field "$pb" 7)
    local pm_a pm_b
    pm_a=$(field "$pa" 8); pm_b=$(field "$pb" 8)

    printf '\n== %s ==\n' "$label"
    printf '  run 1: wall %s ms (median window, slowest %s), frames %s, CPU %s ms, GPU %s, present %s\n' "$wa" "$sa" "$fa" "$ca" "$ga" "$pm_a"
    printf '  run 2: wall %s ms (median window, slowest %s), frames %s, CPU %s ms, GPU %s, present %s\n' "$wb" "$sb" "$fb" "$cb" "$gb" "$pm_b"
    printf '  load: highest during %s (run 1) and %s (run 2); %s cores, hard limit %s\n' "$la" "$lb" "$NCPU" "$HARD_LIMIT"

    local bad=""
    case "$pa$pb" in
        *CONTENDED*) bad="a run was contended before it started";;
    esac
    if [ -z "$bad" ]; then
        [ "$(field "$pa" 1)" = 1 ] && [ "$(field "$pb" 1)" = 1 ] || bad="the NVF_TEST_MEASURE aid line is missing"
        [ "$pm_a" = Immediate ] || bad="run 1 did not present Immediate (got $pm_a): the uncapped mode did not take effect"
        [ "$pm_b" = Immediate ] || bad="run 2 did not present Immediate (got $pm_b): the uncapped mode did not take effect"
        [ "$fa" -gt 0 ] && [ "$fb" -gt 0 ] || bad="no frame-time window in a log"
        [ "$ca" != "?" ] && [ "$cb" != "?" ] || bad="no CPU line (NVF_PACE_LOG): CPU ms/frame is required"
        over "$la" "$HARD_LIMIT" && bad="run 1 was contended (load $la > $HARD_LIMIT)"
        over "$lb" "$HARD_LIMIT" && bad="run 2 was contended (load $lb > $HARD_LIMIT)"
    fi
    if [ -n "$bad" ]; then printf '  VERDICT: NO NUMBER — %s\n' "$bad"; return 1; fi

    local delta limit ok
    delta=$(awk -v a="$wa" -v b="$wb" 'BEGIN { d = a - b; if (d < 0) d = -d; printf "%.3f", d }')
    limit=$(awk -v a="$wa" -v b="$wb" 'BEGIN { m = (a > b ? a : b) * 0.05; if (m < 0.5) m = 0.5; printf "%.3f", m }')
    ok=$(awk -v d="$delta" -v l="$limit" 'BEGIN { print (d <= l) ? "ok" : "NO" }')
    printf '  agreement: |wall1 - wall2| %s ms, limit %s ms -> %s\n' "$delta" "$limit" "$ok"
    if [ "$ok" != ok ]; then
        printf '  VERDICT: NO NUMBER — the same configuration measured %s and %s ms; the machine or the display was not stable\n' "$wa" "$wb"
        return 1
    fi

    local wall cpu gap
    wall=$(awk -v a="$wa" -v b="$wb" 'BEGIN { printf "%.2f", (a + b) / 2 }')
    cpu=$(awk -v a="$ca" -v b="$cb" 'BEGIN { printf "%.2f", (a + b) / 2 }')
    gap=$(awk -v w="$wall" -v c="$cpu" 'BEGIN { printf "%.2f", w - c }')
    if awk -v g="$gap" 'BEGIN { exit !(g > 1.0) }'; then
        printf '  VERDICT: %.2f ms/frame WALL, CPU %.2f ms; wall is %s ms above CPU — something outside the measured CPU work is still waiting (display, compositor, driver). Do not quote this as "the frame costs %.2f ms".\n' "$wall" "$cpu" "$gap" "$wall"
    else
        printf '  VERDICT: %.2f ms/frame (CPU %.2f ms, wall - CPU %s ms) — not waiting on the display.\n' "$wall" "$cpu" "$gap"
    fi
    return 0
}

# ---------------------------------------------------------------- main

printf 'bench: %s on %s (%s cores), %s s a run, `frame time:` every %s s\n' "$EXE" "$SIZE" "$NCPU" "$SECONDS_PER_RUN" "$EVERY"
note "leave the NVForever window visible and unoccluded; do not work on this machine while it runs"

if pgrep -x nvforever >/dev/null 2>&1; then die "another nvforever is running (pgrep -x nvforever)"; fi

failed=0
for set in "${SETS[@]}"; do
    label="${set%%|*}"
    args="${set#*|}"
    cfg=($args)
    a=$(run_one "$label" 1 "$OUT/${label// /_}-1.log" "${cfg[@]}")
    sleep 3
    b=$(run_one "$label" 2 "$OUT/${label// /_}-2.log" "${cfg[@]}")
    verdict_config "$label" "$a" "$b" || failed=1
done

printf '\n'
if [ "$failed" -ne 0 ]; then
    printf 'bench: NO NUMBER for at least one configuration (see above). Nothing here may be quoted as a frame time.\n'
    exit 1
fi
printf 'bench: every configuration produced two agreeing, provably uncapped runs.\n'
