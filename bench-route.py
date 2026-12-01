#!/usr/bin/env python3
"""Turn a `fnvtool nav path` result into the engine's timed LOOK/MOVE test aids.

    bench-route.py ROUTE.json --duration 25 --speed 180 [--start 0] [--pitch 2]

The path is the polyline `path.legs[*].points` (game space, x east, y north, z up). It is
walked from its first point for `--duration` seconds at `--speed` game units a second: the
timed LOOK entries turn the view onto each leg's bearing, and MOVE holds forward for the
whole walk. Bearings are the compass heading the engine's aid takes (0 north, 90 east):
`degrees(atan2(dx, dy))`.

Prints, for a shell:
    LOOK=<seconds>:<heading>:<pitch>,...
    MOVE=<seconds>:<forward>:<right>,...
    # plus a human-readable route summary on stderr and the walked length on stdout.
"""
import argparse
import json
import math
import sys


def polyline(path_json):
    pts = []
    for leg in path_json.get("path", {}).get("legs", []):
        for p in leg.get("points", []):
            p = [float(c) for c in p[:3]]
            if not pts or math.dist(pts[-1][:2], p[:2]) > 1e-3:
                pts.append(p)
    return pts


def trim(pts, distance):
    """The polyline cut at `distance` (2-D length), with the last point interpolated."""
    out = [pts[0]]
    left = distance
    for a, b in zip(pts, pts[1:]):
        d = math.dist(a[:2], b[:2])
        if d <= 1e-6:
            continue
        if d >= left:
            t = left / d
            out.append([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t])
            return out, distance
        out.append(b)
        left -= d
    return out, distance - left


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("path_json")
    ap.add_argument("--duration", type=float, default=25.0)
    ap.add_argument("--speed", type=float, default=344.0, help="game units a second: the player runs at 344 with Always Run (player.rs MoveSpeeds::OBSERVED)")
    ap.add_argument("--start", type=float, default=0.0)
    ap.add_argument("--pitch", type=float, default=2.0)
    ap.add_argument("--stop", action="store_true", help="emit the MOVE stop at the end")
    a = ap.parse_args()

    data = json.load(open(a.path_json))
    pts = polyline(data)
    if len(pts) < 2:
        sys.exit(f"{a.path_json}: no path points")
    walked, used = trim(pts, a.duration * a.speed)

    looks, prev = [], a.start
    segs = []
    for i, (p, q) in enumerate(zip(walked, walked[1:])):
        dx, dy = q[0] - p[0], q[1] - p[1]
        heading = math.degrees(math.atan2(dx, dy)) % 360.0
        length = math.dist(p[:2], q[:2])
        dt = length / a.speed
        looks.append((prev, heading))
        segs.append((prev, prev + dt, heading, length, p, q))
        prev += dt
    # A last LOOK so the final (clipped) leg points where the walk ends.
    if segs:
        looks.append((segs[-1][1], segs[-1][2]))
    # Collapse LOOKs that would repeat the same bearing at the same time.
    dedup = []
    for t, h in looks:
        if dedup and abs(dedup[-1][0] - t) < 1e-6 and abs(dedup[-1][1] - h) < 1e-3:
            continue
        dedup.append((t, h))

    # The stop is where the walk actually ends (a shorter path is walked out sooner).
    walked_s = used / a.speed
    look = ",".join(f"{t:.2f}:{h:.1f}:{a.pitch:g}" for t, h in dedup)
    move = f"{a.start:.2f}:1:0"
    if a.stop:
        move += f",{a.start + walked_s:.2f}:0:0"
    print(f"LOOK={look}")
    print(f"MOVE={move}")
    print(f"WALKED={used:.0f}")
    print(f"SECONDS={walked_s:.2f}")

    print(f"# route {a.path_json}: {len(pts)} points, path length {data['path'].get('length', 0):.0f} units;"
          f" walking {used:.0f} units in {a.duration:.0f} s at {a.speed:.0f} u/s", file=sys.stderr)
    for t0, t1, h, length, p, q in segs:
        print(f"#   {t0:5.1f}-{t1:5.1f}s  heading {h:6.1f}  {length:6.0f} u  "
              f"({p[0]:7.0f},{p[1]:7.0f}) -> ({q[0]:7.0f},{q[1]:7.0f})", file=sys.stderr)


if __name__ == "__main__":
    main()
