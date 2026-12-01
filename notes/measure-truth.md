# Making frame-time measurement trustworthy on macOS

Repo (read-only): `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
Machine: Mac14,9 (M2 Pro, 16 GB), macOS 27.0.1, Metal, 120 Hz ProMotion panel,
logs: `~/Library/Application Support/NVForever/logs` (10 runs kept, 2026-11-16 03:12–03:25 UTC).
Nothing was built or launched. Every claim below is from source, from those logs, or is marked
**UNVERIFIED** with the experiment that would settle it.

Deliverables:

* patch: `reports/patches/measure.patch` (4 files, +123/−18, applies with `git apply`)
* harness: `reports/bench.sh`

---

## 0. Verdict in one page

1. **The premise "the cap is never lifted" is not supported by the code, and the missing log line
   is not evidence of it.** `--log-frame-times` sets `Window.present_mode = AutoNoVsync` on the
   *window component* (`main.rs:1509`), not through `FramePace`. Bevy spawns the primary window
   entity with that component at plugin build (`bevy_window-0.20.1/src/lib.rs:128-131`), winit only
   attaches the native handle in `resumed` (`bevy_winit-0.20.1/src/state.rs:181-189`), and the first
   `prepare_windows` configures the surface from `ExtractedWindow.present_mode`
   (`vendor/bevy_render/src/view/window/mod.rs:339, 651`). Metal then gets `Immediate`
   (`vendor/wgpu-hal/src/metal/adapter.rs:462-467`) and calls
   `setDisplaySyncEnabled(false)` (`vendor/wgpu-hal/src/metal/surface.rs:261-266, 336-338`).
   `frame_pace::apply_vsync` (`frame_pace.rs:313-324`) does **not** need to run for this: when it
   does run it finds `w.present_mode == AutoNoVsync` and, by its own guard at `frame_pace.rs:319`,
   writes nothing and logs nothing. **The absence of `frame pace: vsync off` in every log is the
   expected behaviour of a working path, not proof of a broken one.**
2. **What is actually broken is that no run could ever prove which mode it used.** On macOS the
   present-mode probe is deliberately a no-op (`frame_pace.rs:488-495`), and Bevy's fallback
   `info!` only fires when it falls back (`vendor/bevy_render/src/view/window/mod.rs:781-783`).
   Both the "it worked" and the "it never worked" stories fit every surviving log. That is the
   defect to fix, and it is fixed by logging the mode the surface is *configured with*, not the
   mode somebody asked for.
3. **There is one real path by which a measurement run silently re-acquires vsync**: a stored INI
   `display-sync=vsync` (or `frame-cap=…`) is applied at `PostStartup`
   (`nvf-play/src/settings.rs:993-1004`), and the display-sync row names no command-line switch
   (`nvforever/src/settings.rs:465-482`), so `--log-frame-times` does not keep its own state
   (`nvforever/src/settings.rs:47-56`). `apply_vsync` then flips the window back to `AutoVsync`.
   No log ever showed this happening (no `settings:` line in any of the 10 logs), but it is
   reachable, and it applies to bench runs too: a run is "unattended" (INI skipped) only when an
   `NVF_PLAY_TEST_*` variable drives it (`nvf-play/src/test_aid.rs:476-477`,
   `nvf-play/src/settings.rs:88-94`), and `--run-seconds`/`--log-frame-times` do not. The patch pins
   the aid's state so the INI cannot re-cap it.
4. **The correct fix is the explicit measurement mode, made self-proving** (`NVF_TEST_MEASURE=1`,
   patch, §3): force `DisplaySync::Off`, force cap 0, force the window's present mode, and log the
   configured `wgpu::PresentMode` once, from the surface Bevy already made. `--log-frame-times`
   becomes a measurement run too, so the documented flag finally has the same guarantee.
5. **`gpu time: -0.00 ms` is not a missing feature request and cannot be fixed by requesting a
   feature.** `WgpuSettingsPriority::Functionality` already requests every feature the adapter
   offers (`vendor/bevy_render/src/settings.rs:89,152`;
   `vendor/bevy_render/src/renderer/mod.rs:327-347`), and the empty pass list shows the value is
   Rust's empty `f64` sum identity (−0.0), not a negative GPU time. The gate is
   `TIMESTAMP_QUERY_INSIDE_ENCODERS` at `vendor/bevy_render/src/diagnostic/internal.rs:334-336`,
   fed by Metal's blit-boundary counter-sampling capability
   (`vendor/wgpu-hal/src/metal/adapter.rs:676-693, 1208-1212`), and **wgpu's own feature docs
   exclude Apple GPUs from it and from `TIMESTAMP_QUERY_INSIDE_PASSES`**
   (`wgpu-types-30.0.1/src/features.rs:714, 737-740`: *"Metal (AMD & Intel, not Apple GPUs)"*,
   *"generally not available on tile-based rasterization GPUs"*). So on this M2 Pro the Bevy
   diagnostic path cannot measure GPU time at all; the patch logs the three booleans (so the claim
   is checkable on the actual device rather than trusted from docs) and stops printing a number
   when there is none.
6. **Even with `Immediate`, wall time is not guaranteed to fall below one display interval.**
   `nextDrawable()` is the blocking point when the layer's drawables (3, from
   `maximumFrameLatency = 2`, `metal/adapter.rs:450-461`, `metal/surface.rs:330`) are all in flight,
   and a visible window's drawables are recycled at the compositor's rate. So a 6.4 ms frame can
   read 8.33 ms on a 120 Hz panel while its CPU work is 6.4 ms. **UNVERIFIED** (§6 experiment E1);
   the honest output distinguishes "frame cost" (CPU, and GPU if timestamps work) from "wall"
   (cadence), and `bench.sh` refuses to present wall as the frame cost when the gap is > 1 ms.

---

## 1. The measurement path, link by link

### 1.1 What `--log-frame-times` sets

| where | what |
|---|---|
| `main.rs:523-527` | the switch's help: *"the picture is then not held to the display's refresh (no vsync)"* |
| `main.rs:1389-1401` | turns the switch into `Graphics::FrameTimes` (the logging systems) |
| `main.rs:1509` | `present_mode: if args.log_frame_times.is_some() { AutoNoVsync } else { default() }` — on the `Window` component |
| `main.rs:1526` | `FramePacePlugin(FramePace { sync: if log_frame_times.is_none() { Vsync } else { Off }, cap: 0 })` |

Two independent descriptions of one fact. They happen to agree today; nothing checks that they do.
The `FramePace` half is what the rest of the engine believes (physics rate `frame_pace.rs:303-308`,
frame generation's availability `frame_gen.rs:174-209`, frame telemetry's header
`frame_telemetry/plugin.rs:256-263`). The `Window` half is what actually reaches the GPU. When they
disagree, the log reports the resource, the screen obeys the window, and no line compares them.

### 1.2 The window exists before the first `Update`

* `bevy_window-0.20.1/src/lib.rs:128-131`: `WindowPlugin::build` does
  `app.world_mut().spawn(primary_window.clone())` with `PrimaryWindow` — at app build, before the
  runner starts, with the `present_mode` from `main.rs:1509`.
* `bevy_winit-0.20.1/src/state.rs:181-189`: `resumed` calls `create_windows(...)`, which gives that
  entity its `RawHandleWrapper` (`bevy_winit-0.20.1/src/system.rs:49-99`), also before the first
  `Update`.

So `apply_vsync`'s `Query<&mut Window, With<PrimaryWindow>>` is **not** empty on its first run, and
`Res<FramePace>::is_changed()` is true then. It runs, sees the requested mode and the window's mode
are the same, and skips the write. That is exactly the code at `frame_pace.rs:319-322`:

```rust
for mut w in &mut windows {
    if w.present_mode != mode {          // 319: equal, so ...
        w.present_mode = mode;
        info!("frame pace: vsync {}", …); // 321: ... this never prints
    }
}
```

**Consequence for the record:** `exp-degradation.md` §3.6 and H1 rest on "no log contains
`frame pace: vsync off`, therefore the window presented Fifo". Both halves of that inference fail:
the first Update does see the window, and the line is suppressed when the mode is already right.
`promotion.md` §2 traced the same path independently and reached the opposite conclusion. The two
reports can both be right about the numbers and both wrong about the mechanism; only a log of the
*configured* mode can decide.

### 1.3 Metal: what `Immediate` means, exactly

| step | source |
|---|---|
| `AutoNoVsync` fallbacks `[Immediate, Mailbox, Fifo]` | `vendor/bevy_render/src/view/window/mod.rs:745-786` |
| Metal offers `[Fifo, Immediate]` (macOS ≥ 10.13.2) | `vendor/wgpu-hal/src/metal/adapter.rs:462-467` |
| max drawables = `maximum_frame_latency + 1` = 3 | `metal/adapter.rs:450-461`; `metal/surface.rs:330` |
| `display_sync = matches!(present_mode, Fifo)` | `metal/surface.rs:261-266` |
| `setDisplaySyncEnabled(display_sync)` | `metal/surface.rs:336-338` |
| present = `presentDrawable` + `commit`, no `waitUntilScheduled` | `metal/mod.rs:800-826` (it waits only when `presentsWithTransaction`, which is never set) |
| acquire = `nextDrawable()`, which blocks when the pool is empty | `metal/surface.rs:369-377` |
| occluded window ⇒ `Occluded`, no acquire, no present | `metal/surface.rs:354-370` |

So `Immediate` really does unblock **the present call**: `presentDrawable` + `commit` returns
without waiting for a refresh. It does **not** make the drawable pool infinite, and
`nextDrawable()` can still block when the compositor has not returned a drawable. Nor does it
speed up the GPU. "No vsync" therefore means "no wait for the refresh inside the present", not
"wall-clock frame time equals work".

The occlusion branch is worth keeping in mind for the old numbers: an occluded window on macOS
returns `Occluded` and presents nothing (`metal/surface.rs:354-370`), which is exactly how a run can
report 6.4 ms while another run of the same build reports 25.6 ms. The engine cannot see this
distinction from `Time<Real>`; `bench.sh` therefore requires the window to be visible and
unoccluded, and says so.

### 1.4 Why the mean hid it

`graphics.rs:504` logs one number per period: `{:.2} ms mean` plus the slowest. A run that
alternates 4.167 and 8.333 ms logs 6.25 and looks like a 6.25 ms frame; a run whose cadence decays
40 Hz logs 25.0–25.6 and looks like a slow frame. The switch's own report cannot distinguish
"work" from "slot". The patch does not add a distribution (that would be a second change); instead
`bench.sh` prints CPU next to wall and refuses a wall number when the two disagree by more than
1 ms, and §5 lists the exact grids to check by hand.

### 1.5 GPU: the `-0.00` line

Observed in all 10 kept logs, e.g.
`nvforever-20261116-032400-64466.log:135`:

```
gpu time: -0.00 ms in all top-level passes; 
```

The trailing `; ` and the empty list are the evidence. `graphics.rs:513` sums
`render/*/elapsed_gpu` diagnostics with `f64`; Rust's `Sum for f64` folds from `-0.0` (the
identity that keeps `-0.0 + x == x`), so an empty iterator prints `-0.00`. Even if one distrusts
that detail, the empty list after the `;` settles it: there were **zero** GPU samples, not a free
GPU.

Where the samples would come from:

* `RenderDiagnosticsPlugin` creates the timestamp query set only if the device has
  `TIMESTAMP_QUERY` (`vendor/bevy_render/src/diagnostic/internal.rs:250-259`).
* Every span Bevy records for the frame — `main_opaque_pass_3d`, the shadow pass, the preprocessing
  passes — is a **command-encoder** span (`diagnostics.time_span(ctx.command_encoder(), …)`, e.g.
  `vendor/bevy_pbr/src/render/light.rs:3026`), and `write_timestamp` returns `None` unless the
  device also has `TIMESTAMP_QUERY_INSIDE_ENCODERS` (`internal.rs:328-336`).
* Metal advertises `TIMESTAMP_QUERY` from `STAGE_BOUNDARIES`, and
  `TIMESTAMP_QUERY_INSIDE_ENCODERS` from `ON_BLIT_ENCODER`
  (`vendor/wgpu-hal/src/metal/adapter.rs:676-693`, mapped at `1203-1217`).
* `wgpu-core` enforces the same feature on `CommandEncoder::write_timestamp`
  (`wgpu-core-30.0.1/src/command/query.rs:483`), so this cannot be fixed by ignoring the gate.
* wgpu's feature documentation says so directly: `TIMESTAMP_QUERY_INSIDE_ENCODERS` is *"Metal (AMD &
  Intel, not Apple GPUs)"* and `TIMESTAMP_QUERY_INSIDE_PASSES` the same plus *"generally not
  available on tile-based rasterization GPUs"* (`wgpu-types-30.0.1/src/features.rs:714, 737-740`).
  Apple silicon is tile-based, so neither encoder nor pass spans can be timestamped through wgpu
  here. (The runtime value is still worth logging: the docs are a platform list, not a probe; the
  patch's `GPU timestamps:` line is the probe.)

Not a missing request: the default `WgpuSettingsPriority::Functionality`
(`vendor/bevy_render/src/settings.rs:89`) sets `features = adapter.features()`
(`vendor/bevy_render/src/renderer/mod.rs:329-340`), then `|= options.features`
(`:346-347`). Whatever Metal offers is already asked for; the question is only what that is, and
wgpu's docs say Apple GPUs offer neither inside-encoders nor inside-passes. `frame_telemetry`'s
`timestamp_queries`
(`frame_telemetry/plugin.rs:287-291`) and `perf_overlay/split.rs:508-531` use the same two bits,
so the SPLIT GPU row and frame telemetry's `gpu` are dead for the same reason.

`frame_telemetry` itself (`frame_telemetry/plugin.rs:366-398`) exports whatever
`render/*/elapsed_gpu` observations the store has; with none, a capture started with
`NVF_PLAY_TEST_FRAME_TELEMETRY_GPU=1` ends with the terminal reason
`timestamp_queries_unsupported` (`plugin.rs:488-494`), which is the honest answer — the capture
format was never the problem, the device is. If a GPU number is wanted from this machine it has to
come from outside wgpu (§6 E2).

---

## 2. Which fix, and why the others are rejected

### Rejected: "fix the ordering so `apply_vsync` runs when the window appears"

As a *fix for the cap*, this is a no-op. The window is spawned with `AutoNoVsync` from
`main.rs:1509` before any system runs (`bevy_window-0.20.1/src/lib.rs:128-131`), and the surface is
configured from that component (`vendor/bevy_render/src/view/window/mod.rs:339,651`). The ordering
story in `exp-degradation.md` §3.6 (window created after the first `Update` by the winit runner, so
the query is empty) is contradicted by `bevy_winit-0.20.1/src/state.rs:181-189` and
`bevy_window-0.20.1/src/lib.rs:128-131`.

The ordering tweak is still *included* in the patch, for a different reason: it makes `FramePace`
the single authority and makes a PostStartup INI apply unable to re-cap a measurement run. But it
is not what lifts the cap, and on its own it would still leave every run unprovable.

### Adopted: an explicit measurement mode (`NVF_TEST_MEASURE=1`), self-proving

* one decision, computed once in `main.rs`, drives both the window's `present_mode` and
  `FramePace` (no two sources of truth);
* `apply_vsync` pins `DisplaySync::Off` and `cap = 0` every frame while the mode is on, so an INI
  or a settings-page write cannot re-cap the run (the one reachable silent failure, §0.3);
* the engine logs the mode the surface **is configured with**, after Bevy's fallbacks, from
  `SurfaceData` — which exists on the render thread and needs no second `NSView`/surface (the
  reason the old probe was a no-op on macOS, `frame_pace.rs:485-495`);
* off by default: `measure` is `false` unless `--log-frame-times` or the env var is present, so
  normal play keeps the exact same code path (the new `apply_vsync` only writes when the mode
  differs, as before).

This is the smallest change that cannot lie: one boolean, one log line that names the configured
mode, and one that names the device's timestamp capability.

### Rejected: "present-mode `Immediate` alone makes wall time honest"

`Immediate` removes the refresh wait inside `present`, but `nextDrawable()` still blocks when the
three drawables are in flight (`metal/surface.rs:369-377`, `metal/adapter.rs:450-461`), and an
occluded window takes a different path entirely (`metal/surface.rs:354-370`). Whether a visible
window on this panel can present faster than 120 Hz is an Apple-side property we cannot read from
the tree (**UNVERIFIED**, §6 E1). The harness therefore reports CPU as the frame cost and wall as
the cadence, and labels a >1 ms gap instead of hiding it.

### Rejected: "request `TIMESTAMP_QUERY` / `TIMESTAMP_QUERY_INSIDE_ENCODERS`"

Already requested (§1.5). The engine-side minimum is to stop asserting a GPU number when the
device cannot produce one, and to log the two capability bits so the next run is decidable.

### Adopted (harness-side): load guard and two-run agreement

No engine change can see a co-tenant. The load average can, and two runs of the same binary
minutes apart are exactly the observation that produced this investigation. Both live in
`bench.sh` (§5).

---

## 3. The patch

`reports/patches/measure.patch` — applies to the repo with `git apply` (checked), not compiled.

| file | change |
|---|---|
| `engine/nvforever/src/frame_pace.rs` | `NVF_TEST_MEASURE=1` (`measuring()`, `MEASURE_ENV`); `FramePacePlugin { pace, measure }` + `MeasureRun` resource; `apply_vsync` runs every frame, pins Off/0 while measuring, and logs the applied mode; on macOS, `log_configured_present_mode` logs the **configured** `wgpu::PresentMode` once per change (after `prepare_windows`, from `SurfaceData`); `log_gpu_timestamps` logs the three timestamp feature bits once; `vsync_mode` cfg'd so a macOS build has no dead code |
| `engine/nvforever/src/main.rs` | one `measure` decision used for both the window's `present_mode` and `FramePace`; `NVF_TEST_MEASURE` startup line |
| `engine/nvforever/src/graphics.rs` | when there are no pass timestamps, log `gpu time: no pass timestamps in this window; the GPU half is unknown` instead of `-0.00 ms … ; ` |
| `engine/vendor/bevy_render/src/view/window/mod.rs` | `SurfaceData::present_mode()` accessor (one field read) so the configured mode can be logged without a second surface |

New log lines (exact text, greppable):

```
test aid NVF_TEST_MEASURE: display sync off, frame-rate cap off
frame pace: present mode Immediate configured on the surface (asked AutoNoVsync); on Metal Immediate is displaySyncEnabled=false, so the frame does not wait for the display
frame pace: GPU timestamps: TIMESTAMP_QUERY=true, TIMESTAMP_QUERY_INSIDE_ENCODERS=?, TIMESTAMP_QUERY_INSIDE_PASSES=?
gpu time: no pass timestamps in this window; the GPU half is unknown
```

and, only when something actually changes the setting:

```
frame pace: vsync off (present mode asked: AutoNoVsync)
frame pace: measurement run: display sync off and no frame-rate cap, whatever the settings say
```

`bench.sh` requires the first line and the `present mode Immediate configured` line, and refuses to
report otherwise.

Why it cannot affect normal play: `measure` is false without `--log-frame-times` or
`NVF_TEST_MEASURE`; `apply_vsync` still only writes when the mode differs; the configured-mode log
is one `info!` at start-up (and on a rare change); the GPU-capability log is one `info!`; the
`gpu time` wording changes only when the list is empty (a case in which the old text was
meaningless).

---

## 4. `bench.sh`

`reports/bench.sh`. What it enforces, in order:

1. **Refuses to start** if the 1-minute load average is above 0.5 × `hw.ncpu`; on this 10-core
   M2 Pro that is 5.0 (two busy efficiency cores are enough to move a frame time, so the limit is
   deliberately strict). Refuses if another `nvforever` is running.
2. **Sets** `NVF_TEST_MEASURE=1 NVF_PACE_LOG=1 NVF_TEST_RUN_UNFOCUSED=1`, `--log-frame-times N`,
   `--run-seconds`, `--size`, and the Goodsprings/noon/explorer/no-audio recipe.
3. **Verifies from the run's own output** that
   * `test aid NVF_TEST_MEASURE` is present,
   * `present mode Immediate configured on the surface` is present in **every** run,
   * at least one `frame time:` window and one `frame pace: … input to hand-off …` line exist.
   Any miss ⇒ `VERDICT: NO NUMBER` and exit 1.
4. **Samples the load average** before each run and every 2 s during it; if a run's maximum is
   above 0.9 × cores it is marked contended and produces no number.
5. **Runs every configuration twice**, prints both runs' wall (median of the logged windows after
   the first, warm-up one), slowest, frame count, CPU ms/frame, GPU (or `none`/`?`), and present
   mode; requires `|wall₁ − wall₂| ≤ max(0.5 ms, 5 %)`.
6. **Prints CPU beside wall** and labels the result: wall − CPU ≤ 1.0 ms ⇒ "not waiting on the
   display"; > 1.0 ms ⇒ "WALL, CPU …, still waiting (display/compositor/driver)" and that number
   may not be quoted as the frame cost. (The CPU line needs `NVF_PACE_LOG` and pipelined
   rendering, which `frame_pace::after_hand_off` wraps; `DefaultPlugins` enables it. A build
   without a CPU line is a build the harness refuses to report rather than a build that measured
   zero.)
7. Parsing is field-based on the engine's existing formats
   (`frame time: … ms mean`, `frame pace: … fps; input to hand-off … ms`, `gpu time: …`); the
   median/slowest/frames/gpu/CPU extraction was tested against a synthetic log and against a real
   log's formats.

Usage:

```sh
reports/bench.sh --exe ~/Games/NVForever-native/nvforever \
                 --data "/Users/dora/Games/Heroic/.../Data" --size 1280x800 --seconds 40
reports/bench.sh --set "vanilla|--graphics vanilla" --set "enhanced|--graphics enhanced"
```

Keep the window visible and unoccluded; do not work on the machine while it runs. An occluded
window presents nothing (`metal/surface.rs:354-370`) and is not a comparable run.

---

## 5. What the numbers should look like

A run is a *measurement* only if all of these hold:

| check | expected |
|---|---|
| present mode in the log | `Immediate` in every run; never `Fifo`; never `PresentMode … requested but not available` |
| wall mean (a 6.4 ms frame) | 6.3–6.5 ms, continuous — **not** 4.17, 8.33, 12.5, 16.67, 20.83 or 25.0 |
| CPU (input to hand-off) | within ~1 ms of wall; stable across windows (±0.5 ms) when the scene is static |
| two runs | within 0.5 ms of each other |
| GPU | on Apple silicon, the explicit `no pass timestamps … GPU half is unknown` line (plus `INSIDE_ENCODERS=false` in the capability line) — never `-0.00`, and no GPU ms quoted. On a device where wgpu supports it, a positive sum `gpu time: 4.21 ms …` that is ≤ wall and moves with quality |
| ProMotion grid | no clustering of the per-window means at n × 4.167 ms |

The 20.85 / 22.15 / 25.42 / 25.60 ms sequence from the old campaign is 48 / 45 / 39.4 / 39.1 Hz —
a display cadence, not a frame cost (25.0 ms is exactly 40 Hz). If the fix works, that sequence
cannot reappear in a run whose log says `Immediate` **and** whose load guard passed. What replaces
it is either ~6.4 ms flat (presents free) or ~6.4 ms CPU with wall at 8.33 ms and the harness saying
"still waiting" (presents paced at 120 Hz). Both are honest; only the first is a wall-clock frame
cost, and only the second needs the Apple-side experiment below.

### Falsifiers (the fix failed, or the platform did not cooperate)

* **F1** — any measurement run whose log says `present mode Fifo configured`, or contains the
  `PresentMode … falling back` line. The aid did not take effect; do not quote the run.
* **F2** — `Immediate` logged, load under the limit, and two runs whose wall means both sit within
  ±0.3 ms of 8.333 (or 16.667, 20.833, 25.0) while CPU is materially lower. Then presentation is
  still paced by the drawable pool/compositor; the wall number is a cadence, not a frame cost.
  The fix did lift vsync, but wall time is still not measuring the frame (see E1).
* **F3** — two runs of the same configuration differ by more than max(0.5 ms, 5 %). The machine or
  the display was not stable; no number.
* **F4** — the same configuration gives one run at ~6.4 ms and one at ~8.33 ms with identical CPU;
  something outside the process changed (occlusion, focus, another GPU client). `bench.sh` flags
  it through F3; check visibility before blaming the engine.
* **F5** — anyone quotes a GPU number while the log says `no pass timestamps`. That is the mistake
  the old `-0.00` invited.
* **F6** — `gpu time` reports a *lower* number on a bigger workload, or a total above wall; the
  pass spans are nested (guard already in `perf_overlay/readings.rs:439-449`), so this would mean
  the span set changed, not that the GPU got faster.

---

## 6. Experiments that settle what the tree cannot

**E1 — does `Immediate` let wall time drop below one refresh interval?**
Run `bench.sh` at `--size 320x200 --graphics vanilla` (CPU should be ~1–2 ms) and at
`--size 1280x800`. If the small run's wall also sits at 8.33 ms while its CPU is ~1.5 ms, the
present path (three drawables recycled by the compositor) paces the loop regardless of
`displaySyncEnabled`; if it drops to ~1.5–3 ms, presents are free and wall is the frame cost.
This distinguishes "vsync was the cap" from "the compositor is the cap" without touching the
engine. (The engine cannot measure this itself: `nextDrawable()` has no timeout exposed through
wgpu.)

**E2 — what does Metal actually offer?**
The patched run's `frame pace: GPU timestamps:` line should read
`TIMESTAMP_QUERY=true, TIMESTAMP_QUERY_INSIDE_ENCODERS=false, TIMESTAMP_QUERY_INSIDE_PASSES=false`
on Apple silicon (wgpu-types `features.rs:714, 737-740`). Then the answer is final: **no in-engine
GPU time is possible on this device**, because every span Bevy records is an encoder span and the
recorder requires that feature even for pass spans (`internal.rs:334`). A `pass_span` rewrite does
not help either: `TIMESTAMP_QUERY_INSIDE_PASSES` is documented unavailable on tile-based GPUs too,
and wgpu-core requires it for `RenderPass::write_timestamp`
(`wgpu-core-30.0.1/src/command/pass.rs:326`). The GPU number has to come from outside wgpu:
`MTL_HUD_ENABLED=1`, or Instruments' Metal System Trace (the `xctrace` Metal template), or a
custom `MTLCounterSampleBuffer` path in the fork — the last is a project, not a patch. If instead
both booleans are `true` on this machine, the emptiness points at the read-back
(`internal.rs:527-560`) or `MAX_TIMESTAMP_QUERIES` (`internal.rs:24`), and the capability line has
ruled the feature story out — which is exactly why the line is worth one `info!`.

**E3 — is a stored setting re-capping runs?**
`grep 'settings:' <log>` after a run. The patched build prints
`frame pace: measurement run: display sync off…` if anything tried to change the state; the old
build would silently follow the INI. This is the one code path that can explain a run that is fast
in the morning and 25.6 ms after an INI edit with the same binary.

---

## 7. Evidence index

* Logs: 10 files under `~/Library/Application Support/NVForever/logs`, all from 2026-11-16
  03:12–03:25 UTC. Every one contains `frame pace: present modes are not read on macOS …`
  (`frame_pace.rs:488-495`) and `gpu time: -0.00 ms in all top-level passes; ` with an empty list.
  None contains `frame pace: vsync off`, `settings:`, or a `PresentMode … falling back` line.
* Source and line numbers are from the current tree at `4a58f91`; the patch applies to that tree.
* `promotion.md` §2 is consistent with §1.2–1.3 here; `exp-degradation.md` §3.6/H1 is corrected by
  §1.2. Neither report could have settled it without the configured-mode line, which is the point.
* **UNVERIFIED**: that this M2 Pro exposes `TIMESTAMP_QUERY_INSIDE_ENCODERS` (E2); whether a
  visible 120 Hz window with `displaySyncEnabled=false` can present faster than 120 Hz (E1); that
  the old 25.6 ms runs were Fifo (unknowable retroactively — their configured mode was never
  logged).
