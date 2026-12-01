#!/usr/bin/env python3
"""profile-analyze.py — rank the span profile of a `profile` build.

    ./profile-analyze.py [run.log]        (default: newest nvforever-*.log)

Reads the lines `NVF_PLAY_TEST_PROFILE=<s>` writes (engine/nvforever/src/profile.rs):

    profile: 5.0 s, 251 frames, frame mean 19.9 ms; per frame ms: <span> <ms>, ...
    profile hitch: 84 ms; spans ms: <span> <ms> (<entries>), ...

The span names contain spaces and brackets, so a pair is split at its last space: the
value is the number, everything before it is the name. Windows are averaged per frame;
hitches are listed separately because a mean buries them.

Also reports the companion lines when present: scene, batches, changes, change sources,
transforms, shadows, gpu, visibility.
"""
import glob
import os
import re
import sys
from collections import defaultdict

LOG_DIR = os.path.expanduser("~/Library/Application Support/NVForever/logs")


def newest_log():
    files = sorted(glob.glob(os.path.join(LOG_DIR, "nvforever-*.log")), key=os.path.getmtime)
    return files[-1] if files else None


def pairs(text):
    """'a b 1.23, c 0.45' -> [('a b', 1.23), ('c', 0.45)]"""
    out = []
    for part in text.split(", "):
        part = part.strip()
        if not part:
            continue
        head, _, tail = part.rpartition(" ")
        try:
            out.append((head.strip(), float(tail)))
        except ValueError:
            continue
    return out


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else newest_log()
    if not path or not os.path.exists(path):
        sys.exit("no log")
    windows = []          # (frames, frame_mean_ms, {span: ms_per_frame})
    hitches = []          # (frame_ms, [(span, ms, entries)])
    extras = {}
    no_spans = 0
    for line in open(path, errors="ignore"):
        line = line.rstrip("\n")
        if "profile: " in line and "per frame ms:" in line:
            m = re.search(r"profile: [\d.]+ s, (\d+) frames, frame mean ([\d.]+) ms; per frame ms: (.*)$", line)
            if m:
                windows.append((int(m.group(1)), float(m.group(2)), dict(pairs(m.group(3)))))
        elif "profile: " in line and "no spans seen" in line:
            no_spans += 1
        elif "profile hitch" in line:
            m = re.search(r"profile hitch(?: \([^)]*\))?: (\d+) ms; spans ms: (.*)$", line)
            if not m:
                continue
            spans = []
            for part in m.group(2).split(", "):
                mm = re.match(r"^(.*) ([\d.]+) \((\d+)\)$", part.strip())
                if mm:
                    spans.append((mm.group(1), float(mm.group(2)), int(mm.group(3))))
            hitches.append((int(m.group(1)), spans))
        else:
            for key in ("profile scene:", "profile batches:", "profile changes:",
                        "profile change sources:", "profile transforms:",
                        "profile shadows:", "profile gpu:", "profile visibility:",
                        "profile outfits:", "profile particles:"):
                if key in line:
                    extras[key] = line.split(key, 1)[1].strip()

    print(f"log: {path}")
    if no_spans and not windows:
        print(f"  {no_spans} profile window(s) said: no spans seen — this is not a --features profile build")
        return
    if not windows:
        print("  no profile windows found (was NVF_PLAY_TEST_PROFILE set?)")
        return

    total_frames = sum(w[0] for w in windows)
    frame_mean = sum(w[0] * w[1] for w in windows) / total_frames
    print(f"windows {len(windows)}, frames {total_frames}, mean frame {frame_mean:.2f} ms")
    print()

    summed = defaultdict(float)
    counts = defaultdict(int)
    for frames, _, spans in windows:
        for name, ms in spans.items():
            summed[name] += ms * frames
            counts[name] += frames
    ranked = sorted(((summed[n] / total_frames, n) for n in summed), reverse=True)

    print(f"{'ms/frame':>9}  span (summed over threads; main-thread spans are wall)")
    for ms, name in ranked[:60]:
        print(f"{ms:9.2f}  {name}")
    print()

    if hitches:
        hitches.sort(reverse=True, key=lambda h: h[0])
        print(f"hitches (frames over the threshold): {len(hitches)}; heaviest {hitches[0][0]} ms")
        for frame_ms, spans in hitches[:6]:
            top = ", ".join(f"{n} {v:.0f}" for n, v, _ in spans[:6])
            print(f"  {frame_ms:4d} ms: {top}")
        print()

    for key, text in extras.items():
        print(f"{key} {text}")


if __name__ == "__main__":
    main()
