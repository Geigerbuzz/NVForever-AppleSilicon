# Why NVForever sits at 60 fps on a 120 Hz ProMotion display

Investigation only; nothing in the repo was changed. Everything below is either read from the
tree at `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf` (HEAD
`1b75f5d`, "macOS/Apple Silicon: build and run on Metal"), from the app's own run logs on this
machine, from the resolved crate sources in `~/.cargo/registry`, or from a read-only display
probe I ran (`swift`, no window, no GUI). Claims I could not verify are marked **UNVERIFIED**.

---

## 1. Verdict

**The present path is not the problem.** `PresentMode::AutoNoVsync` does become
`wgpu::PresentMode::Immediate`, does reach `wgpu-hal`, and does call
`-[CAMetalLayer setDisplaySyncEnabled:NO]`. There is no 60 Hz vsync lock and no 60 Hz cap: the
app's own logs contain a 10 s window that averaged **16.30 ms (61.3 fps)** and windows that
averaged **20.83 ms (48.0 Hz)**. Neither is reachable through a 60 Hz pacemaker.

**Most probable root cause (confidence ≈ 75 %): the app is CPU-bound at ~13–17 ms of one
core per frame, and the ProMotion panel's adaptive mode serves it at the refresh-grid slot that
fits that work — 16.67 ms (60 Hz) most of the time.** The panel is *not* locked; it is
quantising. Frame times are exact multiples of this display's 4.1667 ms update granularity
(measured, §3.1): 8.33 / 12.5 / 16.67 / 20.83 ms ⇔ 120 / 80 / 60 / 48 Hz. 60 fps is the slot
the CPU lands in, in every scene, because the cost is per-frame CPU work, not per-pixel work —
which is exactly why 360×240 and 1280×800 both give 16.67 ms to 0.01 ms while one core is at
100 %.

**Second, additive hypothesis (confidence ≈ 20 %): macOS also refuses >60 Hz to a window that
never registers a display link.** Apple's documented mechanism for asking for a frame rate on
macOS 14+ is `CADisplayLink`/`CAMetalDisplayLink` + `preferredFrameRateRange`; the game has no
such call anywhere (§2.3), and `displaySyncEnabled = false` is documented as a *vsync* switch
only. The 61.3 fps window argues the ceiling is not hard, but 61 fps is a long way from 120 and
could be the panel's "one step above 60" rather than a real grant. This hypothesis is not
falsified by the data I have and would have to be added *on top of* a cheaper frame.

**Ruled out** (§5): winit/Bevy display pacing, present-mode fallback to Fifo, occlusion
throttling, unfocused-window throttling, Low Power Mode, drawable-count starvation, and
`waitUntilScheduled`/`presentsWithTransaction` (wgpu does not use them).

The one measurement that separates the two hypotheses is already built into the game:
the frame split's **`wait`** figure (item 3 below). Until that number is read, treat "60 fps
lock" as unproven — the logs say it is not a lock.

---

## 2. The present path, traced end to end

### 2.1 Request → ExtractedWindow → wgpu

| Step | Where | What it does |
|---|---|---|
| Request | `engine/nvforever/src/main.rs:1494` | `present_mode: AutoNoVsync` when `--log-frame-times`, else `default()` (= `AutoVsync`). |
| Second writer | `engine/nvforever/src/frame_pace.rs:313-324` (`apply_vsync`) | On `FramePace` change only; measuring runs get `DisplaySync::Off` (`main.rs:1511`) ⇒ also `AutoNoVsync`. In the measuring path the value is already equal, so it is a no-op. With `--log-frame-times` the display-sync and frame-cap rows are not even registered (`settings.rs:458-461`, `read_old_vsync` returns early at `settings.rs:646-648`), so an INI cannot override it. |
| Extract | `engine/vendor/bevy_render/src/view/window/mod.rs:339-346, 365-385` | `ExtractedWindow { present_mode, present_mode_changed }`; changed only if the `Window` component changed (it does not, after startup). |
| Choose | `view/window/mod.rs:745-786` | `AutoNoVsync` fallbacks are `[Immediate, Mailbox, Fifo]` (line 754-758). Metal's caps are `[Fifo, Immediate]`, so **Immediate** is chosen. The "requested but not available, falling back" `info!` at line 782 is the string to grep for; it does **not** appear in any log in `~/Library/Application Support/NVForever/logs`. |
| Configure | `view/window/mod.rs:651-696` (first) and `716-739` (on change) | `SurfaceConfiguration { present_mode, desired_maximum_frame_latency, … }` → `render_device.configure_surface`. `create_surfaces` takes a `NonSendMarker` on macOS/ios, so this runs on the main thread — which `setDisplaySyncEnabled` needs. |
| Clamp | `wgpu-core-30.0.1/src/device/resource.rs:5305-5308` | `desired_maximum_frame_latency` is clamped to the adapter's `caps.maximum_frame_latency`, then passed through unchanged (`:5324`). |
| HAL | `engine/vendor/wgpu-hal/src/metal/adapter.rs:449-467` | `maximum_frame_latency: 1..=2` on macOS 10.13.2+, else `2..=2`; `present_modes: [Fifo, Immediate]` when `OsFeatures::display_sync()`. |
| Gate | `engine/vendor/wgpu-hal/src/metal/mod.rs:133-137` | `display_sync() = available!(macos = 10.13)`. True on any modern Mac, so the gate is not the issue. |
| Apply | `engine/vendor/wgpu-hal/src/metal/surface.rs:261-266, 328-338` | `display_sync = matches!(present_mode, Fifo)`; **Immediate ⇒ `false`**; then `setMaximumDrawableCount(latency + 1)` (= 2 or 3), `setDrawableSize`, `setAllowsNextDrawableTimeout(false)`, and `setDisplaySyncEnabled(false)` under the 10.13 gate. |
| Present | `engine/vendor/wgpu-hal/src/metal/mod.rs:810-826` | `presentDrawable:` then `commit()`; `waitUntilScheduled`/`drawable.present()` **only** when `presentsWithTransaction` is true, which comes from the layer (`surface.rs:399`) and is never set ⇒ false. This is the "good" path Zed arrived at in their post-mortem, and it is already what wgpu does. |

So the code does what the parent session expected it to do. If `wait` (below) turns out to be
large, the limiter is **below** wgpu, in CoreAnimation/WindowServer — not in this code.

### 2.2 What actually pushes back: `nextDrawable`

`surface.rs:377-390` — `render_layer.nextDrawable()`, with
`setAllowsNextDrawableTimeout(false)` (set at `:335`) meaning "block until a drawable is free"
rather than return nil. Apple's `CAMetalLayer` keeps **at most 3** drawables, and wgpu asks for
`latency + 1` = 2 or 3.

Consequence worth recording: **`NVF_SWAPCHAIN_LATENCY` cannot be used to get more frames in
flight.** Raising it is clamped by wgpu-core to ≤ 2 (⇒ 3 drawables, Apple's maximum), and
lowering it to 1 gives 2 drawables, i.e. *more* blocking. Throughput is set by how fast the
compositor consumes presents, not by the pool size (a bigger pool buys latency, not frames).

Two more facts from the HAL, in case a fix is written: the occluded-window check
(`surface.rs:364-375`, `NSWindowOcclusionState` bit 1) returns `SurfaceError::Occluded`, which
Bevy swallows at `view/window/mod.rs:583` — that path presents nothing and would run *faster*
than 60, so it is not our case; and the `CAMetalLayer` is a **sublayer**, not the view's root
layer, because `raw-window-metal 1.1.0` `Layer::from_ns_view` sets `wantsLayer` and then inserts
an `ObserverLayer`-owned `CAMetalLayer` under the view's plain `CALayer` (winit ships no custom
`NSView`/`CALayer`; `winit-0.30.13/src/platform_impl/macos/view.rs` has no `wantsLayer`,
`layerClass` or `displayLayer`).

### 2.3 Nothing in winit, Bevy or the game asks for a frame rate

Searched the tree (`--include=*.rs/…/md`, excluding `engine/vendor`) for
`preferredFrameRateRange`, `preferredFramesPerSecond`, `CADisplayLink`,
`CAMetalDisplayLink`, `maximumDrawableCount`, `setDisplaySyncEnabled`, `wantsLayer`,
`ProMotion`, `120 Hz`: **zero hits except prose**. Vendored Bevy/wgpu hits are only the
`CAMetalLayer` config above.

In `~/.cargo/registry`:

* `winit-0.30.13/src/platform_impl/macos/monitor.rs:260-282` uses `CVDisplayLink` only to
  *read* the nominal refresh period (a fallback for `CGDisplayModeGetRefreshRate`). No display
  link is created to drive redraws.
* `winit-0.30.13/src/platform_impl/macos/window_delegate.rs:916-918` — `request_redraw` only
  queues the window id; `app_state.rs:363-390` (`cleared()`, a `CFRunLoopObserver`) dispatches
  `RedrawRequested` on the next run-loop pass. **No display-rate pacing.**
* `bevy_winit-0.20.1/src/state.rs:690-757` — `UpdateMode::Continuous` with a visible window
  sets `ControlFlow::Wait` and re-requests a redraw every `AboutToWait`. So the loop is
  free-running; the only thing that can block it is `nextDrawable`.
* `bevy_window-0.20.1` default `WinitSettings::game()`: focused `Continuous`, **unfocused
  `ReactiveLowPower`**. So a *non-focused* game window would tick at a handful of fps, not 60 —
  the observed steady 60 means the window was focused.

---

## 3. Evidence

### 3.1 This display, measured (read-only probe, no window)

`swift` probe against AppKit on this machine (Mac14,9, macOS 27.0.1):

```
CGDisplayMode: 1512x982 pt (3024x1964 px), refreshRate = 120.0
NSScreen[0] Built-in Retina Display, scale 2.0
  maximumFramesPerSecond     = 120
  minimumRefreshInterval     = 0.008333291     (1/120)
  maximumRefreshInterval     = 0.041666667     (1/24)
  displayUpdateGranularity   = 0.004166667     (4.1667 ms)
```

`pmset -g`: `lowpowermode 0`. `system_profiler SPDisplaysDataType`: one internal display, not
mirrored.

Reading: the panel is in **Adaptive-Sync / ProMotion mode, 24–120 Hz, on a 4.1667 ms grid**.
`NSScreen.minimumRefreshInterval`/`maximumRefreshInterval` differing is exactly Apple's own test
for "this screen is in adaptive mode" (WWDC21 session 10147, `isAdaptiveSyncSupported:`), and
`displayUpdateGranularity` is documented as "the display will update at the next boundary
defined by the granularity" (objc2-app-kit 0.3.2 `NSScreen.rs:187-193`, same API on the SDK).

Two consequences:

1. `CGDisplayCopyDisplayMode().refreshRate == 120` proves only the mode's **maximum**. Apple
   says a ProMotion screen reports 120 even in Low Power Mode; the value says nothing about the
   rate in use. The useful numbers are the three above.
2. Every presented frame lands on a 4.1667 ms boundary, so **only 120/80/60/48/40… are
   observable**. That is why "16.67 exactly" is not evidence of a 60 Hz lock — it is the grid.

### 3.2 The app's own logs

From `~/Library/Application Support/NVForever/logs/nvforever-20261116-*.log`. Caveat: these runs
are from 01:50–02:10, i.e. **before** HEAD (02:58), and the binary logged a `frame_pace` line
(`"the surface (Metal) presents as Fifo through its display link"`) that is not in the tree at
HEAD — so the binary is not byte-identical to HEAD. The display numbers are unaffected (they are
properties of the machine), and this is the only frame-time data that exists.

| Log | Window | Frame time | Note |
|---|---|---|---|
| `…020737` | 640×400 | 16.67 / 16.67 / 16.67 / 16.67 over 600–601 frames per 10.02 s | exactly 60.0 Hz, max frame 18.7–32.7 ms |
| `…015200` | **360×240** | 16.67 over 300/301 frames | identical to 1280×800 ⇒ not fill-rate |
| `…020941` | 1280×800 | **16.30** over **614 frames / 10.0095 s = 61.3 fps** | **above 60**, see below |
| `…020941` | 1280×800 | 21.01 / 18.69 / 21.10 (47.5 / 53.5 / 47.4 fps) | |
| `…015221` | 640×400, shadows on | 20.78 / 20.87 / 20.78 = **48.0 Hz** | 5 grid slots |
| `…015122` | 1280×800, shadows on | 16.67 / 16.67 / 16.72 | |

The metric is sound: `graphics.rs:504` prints `mean × frames` where each sample is
`Time<Real>::delta_secs()` (`graphics.rs:503`), and mean × frames equals the log interval in
every line above (e.g. 614 × 16.30 = 10008 ms ≈ 10.0095 s).

Why 16.30 and 20.83 matter:

* **20.83 ms = 5 × 4.1667 = 48 Hz.** A fixed-60 Hz dispenser, even with dropped frames, can only
  produce 16.67 or 33.3 ms. 48 Hz means the *panel* presented at 48 Hz — the display is
  adapting, not gating.
* **16.30 ms mean over 614 frames in 10.0095 s is 61.3 fps — more presents than 60/s.** Each
  Bevy update takes a drawable and presents (`view/window/mod.rs:530-586`), so 614 updates means
  ≈614 presents; under a 60 Hz dispenser that is impossible. Algebraically the window needs
  ~54 frames of 12.5 ms (80 Hz, 3 grid slots) balancing 560 frames at 16.67.
* Therefore: no hard 60 Hz ceiling was in force, and the app is **not** held at 60 — it *lands*
  at 60 because its own frame cost is 12.5–16.67 ms and 16.67 is the next grid slot.
* With shadows in an exterior the same build fell to the 20.83 ms slot — consistent with work,
  not with a cap.

Independent corroboration from `docs/design/frame-rate-audit.md`: on Windows, unlocked, the same
scenes cost **5.0–13.4 ms** (`:308`, `:775-786`), and the audit already notes the same masking
("the run held at 60 Hz, so not measurable"). The macOS port is 1.5–2.5× slower per frame, and
the commit message itself says "(vsync-capped; **one CPU thread is the limit**)".

### 3.3 Why a fixed per-frame CPU cost is plausible on this port

Frame time is resolution-independent across a 16× pixel-count change, and one core is at 100 %:
that is a per-draw/per-system cost, not a per-pixel one. Candidates already visible in the tree:

* Bindless slot counts on Apple: `engine/nvf-assets/src/nif_material.rs:414-415` and
  `engine/nvforever/src/terrain.rs:181-182` ask for **64** slots instead of 512 on Apple
  (`max_binding_array_sampler_elements_per_shader_stage` = 1024 on Metal). A scene with ~316
  material variants needs 5+ bind groups per view instead of 1 — more binds, more draws, all CPU.
* CPU light clustering is forced on (`main.rs:1521-1526`, `gpu_clustering = None`) and runs
  every frame.
* Bevy's render graph + wgpu Metal recording of thousands of draws is pure CPU; DX12 is not
  available to compare (`frame-rate-audit.md` §7), and FSR/DLSS/TAA passes are disabled here.

**UNVERIFIED:** which of those dominates. That is exactly what the split's `main`/`render`/`wait`
numbers answer.

---

## 4. Ranked fixes (cheapest / least invasive first)

### R0 — Read the split before changing anything (0 lines of code)

See item 3. Everything below is conditional on it. Do not add a display link to fix a
CPU-bound frame; it will change nothing and add a main-thread dependency.

### R1 — System-side checks (0 lines of code, 2 minutes)

Already verified on this machine, so these are cheap exclusions rather than fixes:
`lowpowermode 0`; display in adaptive mode (`minInterval 8.33 ms`); one display, not mirrored.
Still worth doing once because they are the classic 60 Hz causes on ProMotion Macs:

* System Settings → Displays → **Refresh Rate**: pick "ProMotion" if a fixed 60 Hz is selected
  (**UNVERIFIED** that this Mac exposes the control; macOS 26+ reportedly does on some models).
* Toggle ProMotion off → on. Zed had a machine permanently stuck at 60 fps on a 120 Hz panel
  and this cleared it (zed.dev/blog/120fps, "Addendum"); Bevy issue #12097 has a report of the
  same class (fps unlocks after moving the window to another Space).
* Make sure the game window is **front and key**: Bevy's default unfocused mode is
  `ReactiveLowPower`, so a background window is ~2 fps, and the privileged path is the focused
  one.
* If it is on battery: plug in for the measurement.

### R2 — If `wait` ≈ 0 and `main`/`render` ≈ 16 ms: cut the CPU frame (the real fix)

No present-path change can help. Cheapest levers, in the order the numbers will point:

1. `--fps` + split row at `--size 320x200` and at 1280×800 with `--graphics-only vanilla`: if
   `render` is the 16 ms, it is draw/bind-group recording — the Apple 64-slot bindless limit
   (`nif_material.rs:414`, `terrain.rs:181`) and the per-mesh draw count are the place to look
   (`frame-rate-audit.md` §4 "Batching", §7).
2. If `main` is the 16 ms: CPU light clustering (`main.rs:1521`), `shadow_rate.rs`,
   `phys_rate` steps, and the streaming/LOD systems on the main schedule.
3. Target: **≤ 8.3 ms** to be offered the 8.33 ms slot (120 Hz). ≤ 12.5 ms buys 80 Hz.
4. Verify: the split's `main`/`render` and the graphics frame-time line should fall to
   8.33/12.5 ms *without* any `--log-frame-times` change — the panel follows the work.

This is the only fix that is guaranteed to matter if the verdict is right.

### R3 — If `wait` ≈ 8–16 ms (macOS is dispensing at 60): give the window a display link

This is Apple's documented way to ask for a rate on macOS 14+: `CAMetalDisplayLink`
("Achieving smooth frame rates with a Metal display link") or `-[NSView displayLinkWithTarget:selector:]`
returning a `CADisplayLink` with `preferredFrameRateRange`. Both exist in crates already in
`engine/Cargo.lock` — `objc2 0.6.5`, `objc2-app-kit 0.3.2`
(`NSView::displayLinkWithTarget_selector`, needs features `NSResponder` + `objc2-quartz-core`),
`objc2-quartz-core 0.3.2` (`CADisplayLink` `setPreferredFrameRateRange`/`addToRunLoop:forMode:`,
`CAFrameRateRange::new(min, max, preferred)`, `CAMetalDisplayLink`), `objc2-foundation 0.3.x`.
None is a direct dependency of `nvforever` today (`Cargo.toml` has only
`cfg(windows)`/`cfg(target_os = "linux")` blocks) — they would go in a new
`[target.'cfg(target_vendor = "apple")'.dependencies]` block at the versions already in the
lock, so no new download and no `deny.toml` change.

Cheapest form to try first (~40 lines, new file `engine/nvforever/src/display_link_apple.rs`,
registered the way `anti_lag_apple.rs` is: `main.rs:76` `cfg_attr(target_vendor = "apple", path = …)`
plus a stub for other targets):

```rust
// Startup system, main thread (raw-window-metal needs it; see frame_pace.rs:483-497).
let handle = raw.handle.get_window_handle();               // bevy_window::RawHandleWrapper
let RawWindowHandle::AppKit(h) = handle else { return };   // h.ns_view: NonNull<c_void>
let view: &NSView = unsafe { h.ns_view.cast().as_ref() };
let link = unsafe { view.displayLinkWithTarget_selector(target, sel!(tick)) };
link.setPreferredFrameRateRange(CAFrameRateRange::new(60.0, 120.0, 120.0));
link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
```

Two variants, in increasing cost:

* **(a) hint only** — create the link, keep it in a `Resource`, do nothing in the callback.
  ~40 lines, no scheduling change. It may be enough to make the WindowServer composite at 120.
  **UNVERIFIED** — must be measured. If it does not change `wait`, stop here.
* **(b) drive the loop** — run the app's frame from the display-link callback instead of
  `AboutToWait` (what Zed's GPUI does, and what Apple's CAMetalDisplayLink article describes).
  Correct, but it is a scheduler change and it fights `bevy_winit`'s `ControlFlow` logic
  (`state.rs:690-757`); do not start here.

Also cheap and worth one try before (b): pin the window's rate *down* from the display side is
not possible from wgpu; but note the mirror-image trick — `commandBuffer
presentDrawable:afterMinimumDuration:` makes the panel go to a hard 120 Hz according to one
thorough measurement write-up (habr.com/ru/articles/1087922, "as soon as an app schedules
presents, ProMotion goes to a hard 120 Hz"). **UNVERIFIED** (single source), and it paces
presents, which conflicts with `fg_presenter.rs`'s two-presents-per-frame design. If tried, do
it as a local experiment in `wgpu-hal/src/metal/mod.rs:810-826`, not as a committed patch.

### R4 — Only if the window is background/unbundled: defeat App Nap

`NSProcessInfo.beginActivity(options: [.userInitiated, .latencyCritical])`, or the
`NSAppSleepDisabled` Info.plist key (needs a bundle). App Nap throttles timers of apps that are
not visible/active and is a real 60 Hz-ish cause. Not applicable while the window is front —
bevy's unfocused mode would dominate first. **UNVERIFIED** as a cause here.

### Do not bother

* `NVF_SWAPCHAIN_LATENCY` > 2: clamped by wgpu-core (`resource.rs:5305`) and by Apple's 3-drawable
  maximum. No throughput gain.
* `PresentMode::Selector::Mailbox`: not advertised by Metal and would fall back to Fifo.
* `setDisplaySyncEnabled(false)` again (already applied), `wantsLayer` (already set by
  raw-window-metal), `presentsWithTransaction` (already false, and wgpu's present path is the one
  Zed converged on).
* Creating a second wgpu surface from the render thread to query present modes — it traps
  (`raw-window-metal` main-thread assertion), which `frame_pace.rs:483-497` already documents.

---

## 5. The cheapest diagnostic (no native code)

**Primary, already in the game.** The frame split row (`perf_overlay/split.rs:1-40`) reports
exactly the four numbers that decide this, and its `wait` is measured as "just before
`prepare_windows` to just after it" — i.e. the `get_current_texture` → `nextDrawable` wait:

```ini
# ~/Library/Application Support/NVForever/NVForever.ini   ([Picture] group)
fps-counter=1
fps-counter-split=1
```
```sh
NVF_FPS_LOG=1 ./nvforever --fps --log-frame-times …   # keeps AutoNoVsync, as measured
```
Log line: `fps counter: first split reading main 5.5 ms, render 6.3 ms (wait 4.0 ms), GPU 2.4 ms`
(`perf_overlay/mod.rs:328, 372-381`).

| Reading | Verdict | Then |
|---|---|---|
| `wait` ≲ 1 ms, `main`+`render` ≈ 16 ms | **CPU-bound** (this report's verdict) | R2 |
| `wait` ≈ 8–16 ms, `main`+`render` ≲ 3 ms | **macOS dispensing at 60 Hz** | R3 |
| `GPU` ≈ 16 ms | GPU-bound (implausible at 320×200) | graphics settings |
| `main` ≈ 16 ms, `render` small | main-schedule systems (`Update`) | R2 step 2 |

Note: on this build the GPU part is unreliable — every `gpu time:` line in the logs reads
`-0.00 ms in all top-level passes` because Metal timestamp queries return nothing, so trust
`main`/`render`/`wait` and ignore `GPU`.

**Second, zero code, same answer from the OS side:** `sample <pid> 5` (or Activity Monitor's
"Sample Process"). Read where the threads are:

* render thread blocked in `-[CAMetalLayer nextDrawable]` (or `__psynch_cvwait` inside
  `wgpu_hal::metal::Surface::acquire_texture`) ⇒ throttled by macOS ⇒ R3.
* main/render thread hot in game or Bevy systems ⇒ CPU-bound ⇒ R2. This also explains the
  "one core at 100 %" reading directly.

**Third, an experiment that makes the frame trivially cheap** (the task's suggestion, using
only existing switches): `--size 320x240 --window windowed --graphics-only vanilla --no-grass
--run-seconds 20` inside a small interior, with the split row on. Resolution is already proven
to be irrelevant (§3.2), so the informative version is to cut *draw count* instead: compare
`--no-room-culling` (more meshes) against the default. If `render`/`wait` move with the mesh
count, it is CPU recording; if nothing moves, you are looking at a fixed per-frame cost.

**Fourth, one env var, no code:** `MTL_HUD_ENABLED=1 ./nvforever` shows Metal's own overlay
(FPS + GPU frame time; the Zed post uses this exact trick). Low GPU time at 60 fps ⇒ not GPU.

---

## 6. Risks if a fix is applied

* **Tearing.** `Immediate` (`displaySyncEnabled = false`) is already in use for measuring and
  can tear. It is the right mode for measurement only; ship `AutoVsync`.
* **Battery / heat.** 120 Hz doubles compositor and CPU wakeups; the port already runs one core
  at 100 %. Prefer `DisplaySync::Variable` (`frame_pace.rs:120-140`) or a 120/80/60-divisor cap
  (`CAPS` at `frame_pace.rs:63`) rather than an uncapped loop.
* **Display-link lifetime.** A `CADisplayLink` must be created and added on the main thread,
  retained for the process lifetime, and either invalidated at exit or leaked deliberately.
  Dropped while registered ⇒ callbacks into freed memory. Never create one per frame.
* **Availability.** `NSView.displayLink(target:selector:)`, `CADisplayLink` and
  `NSScreen.maximumFramesPerSecond` are macOS 14+, and `CAMetalDisplayLink` too. Gate with
  `available!(macos = 14.0)` (otherwise an unrecognised-selector trap on 13 and older), in
  addition to `cfg(target_vendor = "apple")`.
* **cfg discipline.** Everything Apple-only must be a separate file behind
  `#[cfg(target_vendor = "apple")]` with a stub for other targets (the pattern already used by
  `anti_lag_apple.rs`/`nv_low_latency_apple.rs`, `main.rs:76-80`), and the `objc2*` crates must
  sit under `[target.'cfg(target_vendor = "apple")'.dependencies]`. An ungated dependency pulls
  ObjC crates into Windows/Linux builds (build time; `deny.toml` already allows their licences,
  so it will not fail the audit but will slow CI).
* **Windows/Linux regression surface.** None of R2 touches shared code; R3/R4 must not alter
  `present_mode` handling or `frame_pace`'s Windows VRR path, whose `vrr_cap` assumes the driver
  exposes a VRR switch. On macOS the panel is *already* adaptive, so `DisplaySync::Variable`
  would cap at `vrr_cap(120000) = 116` fps — i.e. it would push frames into the 8.33 ms slot
  only if the work fits; it cannot create headroom.
* **Vendored forks.** A `presentAfterMinimumDuration` experiment means editing
  `engine/vendor/wgpu-hal` — a patch that has to be re-applied on every wgpu bump and that
  changes present pacing for frame generation. Keep it out of the tree unless it demonstrably
  fixes the case.

---

## 7. What was ruled out, and why

| Candidate | Why not |
|---|---|
| `AutoNoVsync` silently falling back to Fifo | The fallback `info!` (`view/window/mod.rs:782`) is absent from all logs; Metal advertises `[Fifo, Immediate]` (`adapter.rs:463`); `display_sync` would be `false`. |
| A 60 Hz vsync lock | 20.83 ms (48 Hz) and a 16.30 ms/61.3 fps window are impossible under one. |
| `displaySyncEnabled` not applied | It is applied on the *first* configure (`surface.rs:336`), from `create_surfaces`, on the main thread (`NonSendMarker`). No reconfigure-per-frame bug found; the `present_mode_changed` flag is false after startup. |
| `waitUntilScheduled` before present (the Zed trap) | `metal/mod.rs:817-825` only does that when `presentsWithTransaction`, which is false. |
| Drawable starvation | 2–3 drawables; the app is at 60 presents/s, i.e. throughput = compositor rate, and raising the count is clamped anyway. |
| Occlusion throttling | Would yield `Occluded` → no present at all → *faster* frames, and Bevy swallows the error silently (`view/window/mod.rs:583`). Also the window is visible in these runs. |
| Unfocused / background window | Bevy's default `unfocused_mode` is `ReactiveLowPower` ⇒ a few fps, not 60. Controls at `handoff.rs:335` are only for the load hand-over. |
| Low Power Mode | `pmset -g` → `lowpowermode 0`. |
| Bare executable / Terminal launch | winit sets `NSApplicationActivationPolicy::Regular` and activates when the binary has no bundle identifier (`winit app_state.rs:112-137`); no Info.plist is required for 120 Hz that I could find. A bundle only helps for `NSAppSleepDisabled`/App Nap and for `LSUIElement` (**UNVERIFIED** as a factor). |
| winit or Bevy capping the display | No display link is created anywhere; `RedrawRequested` is dispatched from a run-loop observer (`app_state.rs:363-390`), not per refresh. |

---

## 8. Unverified claims (explicitly)

1. That macOS gives a window with no display link a 60 Hz *maximum*. Strongly suggested by
   Bevy #12097 + Zed's post-mortem, contradicted in the small by the 61.3 fps window; not
   documented by Apple in anything I could read.
2. That an idle `CADisplayLink` with `preferredFrameRateRange(min 60, max 120, preferred 120)`
   raises the window's compositing rate without being driven. Plausible, untested.
3. That `presentDrawable:afterMinimumDuration:` pins the panel to a hard 120 Hz (single source,
   one Russian measurement write-up, 2026-09).
4. That the 61.3 fps window really presented 61.3 times a second (it is 614 Bevy updates; each
   update path presents unless a frame was skipped, which would only *lower* presents/s — so the
   inference is sound, but it is an inference).
5. That App Nap / a non-bundled process contributes here.
6. Which subsystem (main schedule vs render recording vs bind-group binds) owns the ~16 ms.
   Only the split row can say.
