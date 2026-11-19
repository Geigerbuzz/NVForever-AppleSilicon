#!/usr/bin/env python3
"""The Strip gate/landmark camera presets: verified screenshots and native frame-time runs.

    python tools/profile/strip_gates.py shots   --exe <nvforever> --data <Data> [--only NAME...]
    python tools/profile/strip_gates.py measure --exe <nvforever> --data <Data> --runs 3 [--window fullscreen]

`shots` saves one PNG per preset under target/strip-gates/shots/ so every view checked
before a number is quoted; `measure` runs each preset at the chosen window mode with
`--log-frame-times`, `NVF_PLAY_TEST_SAMPLE` (per-frame p50/p95 at exit) and
`NVF_GPU_TIME=1` (Metal's merged GPU intervals), then writes target/strip-gates/report.md.
The presets and their landmark are tools/profile/strip-gates.toml.

One game at a time: every launch holds /tmp/nvf-game.lock (or NVF_GAME_LOCK) and never
stops a game it did not start. Each launch gets its own NVFOREVER_HOME under the output
folder, so no INI is read or written.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import statistics
import subprocess
import sys
import time
import tomllib
from pathlib import Path

try:
    import fcntl
except ImportError:  # Windows: the owner's runs use tools/smoke's locks; this script is Unix-only.
    fcntl = None

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PRESETS = HERE / "strip-gates.toml"
OUT = REPO / "target" / "strip-gates"
WORLD = "TheStripWorldNew"
HOUR = "21"

WINDOW_RE = re.compile(r"window: drawable (\d+)x(\d+), render (\d+)x(\d+) \(([^)]*)\)")
FRAME_RE = re.compile(r"frame time: ([\d.]+) ms mean, ([\d.]+) ms slowest over (\d+) frames")
GPU_RE = re.compile(r"gpu time: ([\d.]+) ms in all top-level passes; (.*)")
BUSY_RE = re.compile(r"profile gpu-busy: ([\d.]+) ms a frame over (\d+) submits; (\d+) submits without timestamps; (\d+) frames")
PCT_RE = re.compile(r"stress frame percentiles: (\d+) frames, p50 ([\d.]+) ms, p95 ([\d.]+) ms")
FRAMES_RE = re.compile(r"stress frames: (\d+) frames, mean ([\d.]+) ms, 1% low ([\d.]+) ms")


def load_presets() -> list[dict]:
    with open(PRESETS, "rb") as f:
        return tomllib.load(f)["preset"]


def lock() -> object:
    path = Path(os.environ.get("NVF_GAME_LOCK", "/tmp/nvf-game.lock"))
    path.parent.mkdir(parents=True, exist_ok=True)
    f = open(path, "a+")
    if fcntl is None:
        print(f"warning: no fcntl; running without {path}", file=sys.stderr)
        return f
    wait = float(os.environ.get("NVF_LOCK_WAIT", "1800"))
    deadline = time.time() + wait
    while True:
        try:
            fcntl.flock(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            return f
        except BlockingIOError:
            if time.time() > deadline:
                raise SystemExit(f"game lock {path} busy for {wait:.0f} s; no run started")
            time.sleep(1)


def launch(exe: Path, data: str, args: list[str], log: Path, home: Path, focus: bool) -> int:
    log.parent.mkdir(parents=True, exist_ok=True)
    home.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env.update({
        "NVF_REPORTS": "0",
        "NVFOREVER_HOME": str(home),
        "NVF_PLAY_TEST_SAMPLE": "1",
        "NVF_GPU_TIME": "1",
        "NVF_PLAY_TEST_PROFILE_COUNTS": "1",
    })
    if not focus:
        env["NVF_TEST_RUN_UNFOCUSED"] = "1"
    hold = lock()
    try:
        with open(log, "wb") as out:
            p = subprocess.Popen([str(exe), "--data", data] + args, stdout=out, stderr=subprocess.STDOUT, env=env)
            return p.wait(timeout=900)
    finally:
        if fcntl is not None:
            fcntl.flock(hold.fileno(), fcntl.LOCK_UN)
        hold.close()


def base(preset: dict) -> list[str]:
    return ["--explore", "--world", WORLD, f"--pos={preset['pos']}", f"--heading={preset['heading']}",
            f"--pitch={preset['pitch']}", f"--hour={HOUR}", "--no-voice", "--no-messages", "--no-overlay"]


def shots(args):
    exe, data = Path(args.exe), args.data
    out = OUT / "shots"
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    for p in load_presets():
        if args.only and p["name"] not in args.only:
            continue
        target = out / p["shot"]
        cmd = base(p) + ["--window", "windowed", "--size", args.size or "1600x1000", "--screenshot", str(target), "--screenshot-delay", "5"]
        log = OUT / "logs" / f"shot-{p['name']}.log"
        rc = launch(exe, data, cmd, log, OUT / "homes" / f"shot-{p['name']}", args.focus)
        size = png_size(target)
        rows.append((p["name"], p["landmark"], str(target), size, rc))
        print(f"{p['name']}: rc {rc}, {size or 'NO PNG'} -> {target}")
    print("\nVerify each PNG shows its landmark (no wall filling the view) before measuring.")
    return rows


def png_size(path: Path):
    if not path.is_file():
        return None
    b = path.read_bytes()[:24]
    if len(b) < 24 or b[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return int.from_bytes(b[16:20], "big"), int.from_bytes(b[20:24], "big")


def parse(log: Path, warmup: float):
    text = log.read_text(errors="replace")
    text = re.sub(r"\x1b\[[0-9;]*m", "", text)
    draw = WINDOW_RE.search(text)
    frames = [float(m.group(1)) for m in FRAME_RE.finditer(text)]
    gpu_lines = [m for m in GPU_RE.finditer(text)]
    busy = [float(m.group(1)) for m in BUSY_RE.finditer(text)]
    pct = PCT_RE.search(text)
    mean_low = FRAMES_RE.search(text)
    # Warm-up: drop the first `warmup` seconds of one-second frame-time lines.
    skip = int(warmup)
    steady = frames[skip:] if len(frames) > skip else frames
    passes: dict[str, list[float]] = {}
    for m in gpu_lines[skip if len(gpu_lines) > skip else 0:]:
        for item in m.group(2).split(","):
            name, _, ms = item.strip().rpartition(" ")
            try:
                passes.setdefault(name, []).append(float(ms))
            except ValueError:
                pass
    top = sorted(((name, statistics.mean(v)) for name, v in passes.items()), key=lambda x: -x[1])[:5]
    return {
        "drawable": draw.groups() if draw else None,
        "frame_mean": statistics.mean(steady) if steady else None,
        "frame_p95": percentile(steady, 95) if steady else None,
        "busy": statistics.mean(busy) if busy else None,
        "exit_p50": float(pct.group(2)) if pct else None,
        "exit_p95": float(pct.group(3)) if pct else None,
        "exit_frames": int(pct.group(1)) if pct else (int(mean_low.group(1)) if mean_low else 0),
        "top_passes": top,
    }


def percentile(values: list[float], p: float) -> float:
    s = sorted(values)
    if not s:
        return 0.0
    rank = max(1, int((p / 100.0) * len(s) + 0.999999))
    return s[min(rank, len(s)) - 1]


def measure(args):
    exe, data = Path(args.exe), args.data
    (OUT / "logs").mkdir(parents=True, exist_ok=True)
    rows = []
    for p in load_presets():
        if args.only and p["name"] not in args.only:
            continue
        runs = []
        for n in range(args.runs):
            cmd = base(p) + ["--window", args.window]
            if args.window == "windowed":
                cmd += ["--size", args.size or "1600x1000"]
            elif args.window == "borderless" and args.size:
                cmd += ["--size", args.size]
            cmd += ["--log-frame-times", "1", "--run-seconds", str(args.seconds)]
            log = OUT / "logs" / f"{args.window}-{p['name']}-run{n + 1}.log"
            rc = launch(exe, data, cmd, log, OUT / "homes" / f"{args.window}-{p['name']}-{n + 1}", args.focus)
            r = parse(log, args.warmup)
            r.update(rc=rc, log=str(log), name=p["name"])
            runs.append(r)
            print(f"{p['name']} run {n + 1}: rc {rc}, drawable {r['drawable']}, "
                  f"mean {fmt(r['frame_mean'])} ms, p95 {fmt(r['frame_p95'])} ms, "
                  f"exit p50/p95 {fmt(r['exit_p50'])}/{fmt(r['exit_p95'])} ms")
        rows.append((p, runs))
    report(args, rows)


def fmt(v):
    return "—" if v is None else f"{v:.1f}"


def median(values):
    values = [v for v in values if v is not None]
    return statistics.median(values) if values else None


def report(args, rows):
    out = OUT / "report.md"
    lines = [f"# Strip camera presets: {args.window}" + (f" {args.size}" if args.size else ""), "",
             f"Runs: {args.runs} × {args.seconds:g} s, warm-up {args.warmup:g} s dropped from the per-second lines; "
             "p50/p95 are the engine's per-frame `stress frame percentiles` (whole measured run); "
             "GPU busy is Metal's merged `profile gpu-busy`; passes are `gpu time` top-level means.", "",
             "| preset | drawable | render | run p50 (ms) | run p95 (ms) | fps at p50 | 1 s mean (ms) | GPU busy (ms) | top passes (ms) | shot |",
             "|---|---|---|---|---|---|---|---|---|---|"]
    for p, runs in rows:
        d = next((r["drawable"] for r in runs if r["drawable"]), None)
        drawable = f"{d[0]}x{d[1]}" if d else "—"
        render = f"{d[2]}x{d[3]}" if d else "—"
        p50 = median([r["exit_p50"] for r in runs])
        p95 = median([r["exit_p95"] for r in runs])
        mean = median([r["frame_mean"] for r in runs])
        busy = median([r["busy"] for r in runs])
        fps = 1000.0 / p50 if p50 else None
        top = sorted(((n, median([dict(r["top_passes"]).get(n) for r in runs])) for n, _ in runs[0]["top_passes"]), key=lambda x: -(x[1] or 0))[:3]
        top_s = "; ".join(f"{n} {fmt(v)}" for n, v in top if v is not None)
        shot = OUT / "shots" / p["shot"]
        lines.append(f"| {p['name']} | {drawable} | {render} | {fmt(p50)} | {fmt(p95)} | {fmt(fps)} | {fmt(mean)} | {fmt(busy)} | {top_s} | `{shot}` |")
    lines += ["", "Landmarks: " + "; ".join(f"{p['name']}: {p['landmark']}" for p, _ in rows)]
    out.write_text("\n".join(lines) + "\n")
    print(f"\n{out}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["shots", "measure"])
    ap.add_argument("--exe", required=True)
    ap.add_argument("--data", required=True)
    ap.add_argument("--only", nargs="*", help="preset names")
    ap.add_argument("--size", default=None, help="windowed size (default 1600x1000); with --window borderless, the letterboxed render size (omit for the display's native size)")
    ap.add_argument("--window", default="windowed", choices=["windowed", "borderless", "fullscreen"])
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--seconds", type=float, default=45)
    ap.add_argument("--warmup", type=float, default=10)
    ap.add_argument("--focus", action="store_true", help="let the window take focus (needed for some full screens)")
    args = ap.parse_args()
    if args.command == "shots":
        shots(args)
    else:
        measure(args)


if __name__ == "__main__":
    main()
