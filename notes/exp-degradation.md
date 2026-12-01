# The 20.85 → 25.60 ms drift at 1280×800: mechanism, memory guard, and the experiment

Repo (read-only): `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
Machine: Mac14,9 (MacBook Pro 14", M2 Pro, Liquid Retina XDR = ProMotion 120 Hz, 6P+4E, 16 GB),
macOS 27.0.1, Metal backend, vsync path `CAMetalLayer`. Nothing was built or launched by this
investigation; all numbers below come from files already on disk plus process observation of runs
another task was making on the same machine.

---

## 0. Verdict in one page

1. **The memory guard is dead on macOS** (§1), and it is the only budget that drives the asset
   cache limits (§2). That is a real defect and the patch in §4 fixes it. **It is not the cause of
   these 23 %**, for a reason that is arithmetic, not opinion: on this 16 GB machine a *correct*
   read gives `limits_for(Some(16384), None)` = `{300 s, 2048}`, exactly what the broken read gives
   today (`limits_for(None, None)`), because `FULL_RAM_MB` is also 16 GB. Nothing would be released
   earlier. And nothing grows to release: measured RSS is **flat at 0.86–1.36 GB** for the whole of
   every run (§3.3).
2. **The scene is not growing either.** The 60 s run and the 20 s run print *identical* end-of-run
   world counts — 25 cells, 532 models cached, LOD 45 chunks (60/42/3/0 generated), 141 blocks,
   1731 trees, 20 538 grass plants, 216 new + 20 rebuilt blocks. The world is complete by ≈20 s in
   both. So the 23 % is not more geometry, more cells, more LOD, or the sun (heading 125°,
   elevation 74° in every window; shadows off in the failing run).
3. **What is left is per-frame presentation and per-frame render plumbing.** Not memory, not game
   simulation (a `sample` profile of the same scene puts all of `nvforever`/`nvf_*`/`fnv_*` at
   ≈4 % of busy CPU; `perf-hotpaths.md` §3, this folder).
4. The strongest single explanation, consistent with every number I have, is **that the bench was
   measuring through a display-sync-limited present of a background window, and the march to a
   plateau was the presentation cadence settling, not the app slowing down**. Three pieces of
   evidence are new and checkable:
   * `--log-frame-times` is supposed to turn display sync off (`main.rs:1526`), and the system that
     would do it (`frame_pace::apply_vsync`) only runs `if pace.is_changed()`, which is true on one
     tick only. Bevy's `create_windows` is called from the winit runner (`bevy_winit-0.20.1/src/
     state.rs:187`) *after* that tick, so the `Query<&mut Window, With<PrimaryWindow>>` is empty when
     it runs. **Not one log from the current build contains the `frame pace: vsync off` line it would
     print.** The runs that produced the 23 % were therefore presenting with
     `CAMetalLayer.displaySyncEnabled = true` — the aid measures through the display link, contrary
     to its own doc comment.
   * The failing run's means are *exactly* ProMotion cadences, not a smooth ramp: 20.85 ms = 48 Hz,
     22.15 ms ≈ 45 Hz, then 25.42/25.64/25.60 ms = 40 Hz (25.0 ms + jitter), holding flat for 30 s.
     A frame cost that is genuinely 17–25 ms cannot produce a flat 25.0–25.6 ms for 30 s; a
     display-link cadence does.
   * The same 1280×800 configuration, same binary, measures **6.4 and 8.1 ms** in runs whose window is
     not being composited (§3.2, runs 02:58:09 and 02:59:33; their cell is unproven, §8) and
     **20.9–25.6 ms** in runs whose window is (02:09, 02:43). 156 fps is impossible under Fifo; it is
     exactly what an occluded layer does.
5. **Predictions** (§6). The single change that should remove the 23 %: make the vsync choice reach
   the window (apply `present_mode` when the window appears, not only when the resource changes),
   i.e. present with `displaySyncEnabled = false` for the frame-time aid. Predicted result at
   1280×800: **25.60 → ≤16.7 ms and flat** (6.4–8.1 ms if the window is not composited), with the
   upward drift gone. If instead it still reads 16 → 21 ms uncapped, this hypothesis is falsified
   and the growth is real frame work — then §6 run D (the span profile) names the system, and the
   memory patch is irrelevant to it either way.

Everything I could not prove is marked as such, with what would falsify it.

---

## 1. `engine/nvforever/src/memory_budget.rs` on macOS, exactly

### 1.1 What is read

| piece | Windows | Linux | **macOS today** |
|---|---|---|---|
| `read_ram()` (`:174–196`) | `GlobalMemoryStatusEx` | `/proc/meminfo` `MemTotal:` / `MemAvailable:` | `#[cfg(not(windows))]` ⇒ tries `/proc/meminfo` ⇒ **open fails ⇒ `None`** |
| `read_heaps()` (`:207–234`) | Vulkan `VK_EXT_memory_budget` | same | `#[cfg(target_vendor = "apple")]` ⇒ `Err("Metal has no VK_EXT_memory_budget")` |
| `read_vram()` (`:249–264`) | extension → amdgpu sysfs | extension → sysfs | `integrated == true` ⇒ returns **before** anything else, with `Err("an integrated GPU: its memory is the RAM")` |
| `device_local(heaps, integrated)` (`:140–147`) | sums device-local heaps | same | `if integrated { return None }` — so even a heap list would be discardable |

`integrated()` (`:386`) is `adapter.device_type == wgpu::DeviceType::IntegratedGpu`, and the log
confirms the adapter is exactly that:

```
AdapterInfo { name: "Apple M2 Pro", device_type: IntegratedGpu, backend: Metal, ... }
memory budget: RAM not read, GPU budget not read: an integrated GPU: its memory is the RAM;
caches keep unused models and textures 300 s, at most 2048 per cache
```
(`logs/nvforever-20261116-024203-48843.log`, and every other Mac run.)

### 1.2 What the numbers become

```rust
limits_for(ram_mb, vram_mb)              // :107
  share(have, full) = have.map_or(1.0, |h| (h/full).min(1.0))   // None ⇒ 1.0  ← fail-open
  s = min(share(ram, 16384), share(vram, 8192))
  KeepLimits { secs: (300·s).max(30), max: ((2048·s) as usize).max(128) }
```

With `ram_mb = None`, `vram_mb = None`: `s = 1.0` ⇒ **`{secs: 300.0, max: 2048}`**, the
`KeepLimits::default()` (`nvf-assets/src/release.rs:33,36`). Logged, as above.

`pressed(was, shares)` (`:117–125`) needs `shares`. `watch_use` (`:434–475`) builds it from the GPU
read and `read_ram()`; both are `None` on macOS, so `shares` is empty, and `pressed(false, &[])` is
`false` (the `any` is false and the `all` over an empty slice is vacuously true ⇒ "let go"). The
system then returns early forever (`now_pressed == budget.pressed`), so:

* `GPU_PRESSURE = (0.85, 0.75)` — never evaluated (no GPU use figure).
* `RAM_PRESSURE = (0.90, 0.80)` — never evaluated (no RAM figure).
* `PRESSED = {30 s, 128}` — unreachable.
* `MemoryBudget::vram_use_mb` / `ram_share` stay `None` ⇒ the performance overlay's **VRAM and RAM
  rows are blank** and `reports`' `memory` snapshot is `null` (`reports/mod.rs:733,747`).
* The only thing that *could* press the caches on a Mac is the test aids
  (`NVF_PLAY_TEST_RAM_MB` / `_VRAM_MB`), which are not set in these runs.

Two secondary facts that matter for the arithmetic:

* `FULL_RAM_MB = 16 * 1024` (`:55`). This exact machine is `hw.memsize = 17179869184` =
  **16384 MB**, so a correct Apple read gives `s = 1.0` anyway. The constant was chosen for the
  owner's 48 GB machine; on a 16 GB Mac it makes the guard a no-op by construction.
* `FULL_VRAM_MB = 8 * 1024`: on unified memory, if the GPU budget is passed through as the RAM
  total, the VRAM share is also 1.0. So on this machine the *only* thing that could scale the caches
  down is `pressed()`, i.e. RAM > 90 % in use. Measured during the campaign: 43 % free, 398 MB
  swap, no pressure (see §3.4).

### 1.3 The failure is "fail open"

`None` is treated as "a full budget" everywhere (`limits_for`'s `map_or(1.0)`, `capped`). On the
only platform where the engine runs with a *shared* CPU/GPU memory pool, the guard therefore
silently grants the most permissive setting it has. That is the defect worth fixing; the patch in
§4 makes the values real and the log honest.

---

## 2. Everything that follows those limits (and what is unbounded)

`KeepLimits` is a resource inserted by `read_budgets` (`memory_budget.rs:429`). Readers:

| reader | file | what it keeps |
|---|---|---|
| `ModelCache::release` | `nvf-assets/src/model.rs:948` | prepared models, billboards, particle defs (strong `Arc`s to meshes/materials) |
| `ActorParts::release` | `nvf-assets/src/actor.rs:532` | actor bodies/parts + their per-part material copies |
| `TextureCache::release` | `nvf-assets/src/texture.rs:421` | every `Image` ever made (GPU bytes, `image_bytes` counts mips) |
| `retain_held` / copies | `nvf-assets/src/release.rs:198` | material copies made per look (emittance, see-through, swaps) |
| `FileBytes` sweep | `nvf-play/src/file_bytes.rs:126,141` | cached file bytes |
| `Sfx` / `Ambient` / `Radio` / `Music` | `nvf-play/src/{sfx,ambient,radio,music}.rs` | decoded audio files |

Sweep cadence: `SWEEP_SECS = 2.0` (`release.rs:28`), unused entry kept `KEEP_UNUSED_SECS = 300`,
at most `KEEP_UNUSED_MAX = 2048` per cache. **All of these are bounded only by the `KeepLimits`
above**, i.e. by "300 s and 2048 entries" on macOS; `ImageHints` is pruned to 20 s.

Not budget-driven but worth listing because they are unbounded-in-principle:

* `LodState.meshes` / `pieces` / `put_off_runs` — pruned on cell change (`lod.rs:618–620`), i.e. by
  geometry, not memory.
* `LodState.outgoing` — old terrain chunks kept until covered (`lod.rs:661`); bounded by a cell
  transition, not by time.
* `LodState.gen.skip` — a `HashSet` of chunks that failed to bake, never pruned (`lod.rs:357`).
  Grows with the *visited* set over a whole session (a long tour would leak a few bytes per chunk;
  not per frame).
* `TerrainCache.folded` — one `TerrainMaterial` per distinct (base, layer list, tile) (`terrain.rs:120`),
  never pruned: grows with the layers seen in the session.
* Terrain `materials.iter()` scans (`terrain.rs:399,440`) — O(all folded materials), but only on a
  settings change (guarded by `Local<Option<bool>>`), not per frame.

**No per-frame `Vec`/`HashMap` growth was found** in the files named by the brief:
`cell_buffer.rs` (`carried: Mutex<Vec<Key>>` is drained every frame by `remember`),
`readahead.rs` (rings bounded by the cells), `lodgen.rs` (bake threads, `BAKES_PER_FRAME`),
`terrain.rs`, `events_log.rs` (`MAX_BYTES = 32 MiB`, repeat-suppressed), `frame_telemetry`
(`MAX_FRAMES`/`MAX_BYTES`, opt-in and off here). `frame_telemetry` and the span profile were **not
active** in these runs (no `NVF_PLAY_TEST_FRAME_TELEMETRY`, no `NVF_PLAY_TEST_PROFILE`), so they
neither cost nor measure anything here.

---

## 3. Measurement forensics: what the numbers actually say

### 3.1 The 60 s run is the quoted series; the sun and the shadow work are constant

`logs/nvforever-20261116-024353-49377.log`, `--explore --no-sound --no-voice --no-music
--size 1280x800 --run-seconds 60 --log-frame-times 10` (from the sibling command line observed in
`ps`), `NVF_TEST_RUN_UNFOCUSED=1`:

| window (s) | 0–10 | 10–20 | 20–30 | 30–40 | 40–50 | 50–60 |
|---|---|---|---|---|---|---|
| mean ms | 26.33* | **20.85** | **22.15** | **25.42** | **25.64** | **25.60** |
| frames | 380* | 480 | 453 | 394 | 390 | 391 |
| slowest | 778.8* | 33.6 | 43.1 | 42.7 | 49.7 | 43.2 |

\* includes the load (first frame 0.78 s, loading on the main thread 0.84 s).

Same line every window: `graphics: light glow; sun shadows off; sun at heading 125, elevation 74`.
The game clock runs (the AI summary says 12:09 after 18 s), so the sun moves a fraction of a degree
per 10 s; the log prints whole degrees and it never changes. **"The sun moving" is excluded for
this run.**

### 3.2 The same scene and flags measure 6–8 ms in some runs and 21–25 ms in others

Every run below has the frame-time aid on, at 1280×800, in `--explore` (the cell and flags of the
02:58–03:02 runs are not in the surviving logs — see §8 — so treat their caption cell as likely
Goodsprings, unproven):

| log | shadows | windows (ms) | implied |
|---|---|---|---|
| 01:54:41 `cpu.log` | off | 33.66*, 16.67, 16.66, 16.67 | flat 60 fps |
| 02:09:41 `cput.log` | off | 21.01*, 16.30, 18.69, 21.10 | rises, ends 47 fps |
| 02:43:53 `…-49377.log` | off | 26.33*, 20.85, 22.15, 25.42, 25.64, 25.60 | rises, plateaus 39 fps |
| 02:58:09 `…-54933.log` | off | 12.29*, 6.53, 6.45, 6.41 | flat **156 fps** |
| 02:59:33 `…-55638.log` | on | 40.71*, 11.02, 8.54, 8.11 | flat **123 fps** |
| 03:01:58 `…-56782.log` | on | 41.02*, 21.57, 21.37, 21.53 | flat 46 fps |

Two runs with shadows *on* differ **2.6×** (8.11 vs 21.53 ms); a shadows-on run (8.11) beats a
shadows-off one (21.10); and the same 1280×800 scene reads 16.30 and 20.85 ms at t = 10–20 s in two
different runs. Between-run variance on this box is at least as large as the 23 % we are chasing.
Whatever the mechanism is, it is **strongly dependent on run state, not on the scene**.

Other resolutions from the same campaign (`--sun-shadows` unless noted): 1920×1200 → 24.9/24.9 ms
and 27.1/26.8/26.6 ms; 3024×1898 → 35.3/36.2/36.9 ms (shadows off) and 42.7/46.6/46.6,
44.8/47.0/46.5 ms (shadows on). Cost scales with pixels — consistent with a pixel-bound GPU path or
with a composited present, which is one of the things run D must separate.

### 3.3 Memory does not grow

Sampled `ps -o rss` every 2 s during live runs of this binary (another task's campaign, observed
read-only):

```
03:58:12 … 1354MB → 1357 → 1350 → 1326 → 1313 → 1313 → 1313 → 1313 → 1313 → 1313   (26 s run)
03:59:09 … 1254MB → 1020 → 970 → 967 → 967 → 957 → 951 → 951 → 950                (19 s run)
03:59:48 …  961MB → 935 → 933 → 933 → 932                                        (24 s run)
04:00:37 …  902MB → 893 → 895 → 894 → 894 → 895                                  (24 s run)
```

RSS peaks right after the load and then **declines slightly and holds**. That is the opposite of the
signature the unbounded caches would give, and it agrees with the earlier 100 s observation
(~1.0 GB settled) quoted in the brief.

### 3.3b Processor time says the slow runs are waiting, not working

Cumulative processor time from `ps -o time` between two samples of the same process:

| run | window / shadows | frames | cores busy | per frame |
|---|---|---|---|---|
| 02:59:33 `…-55638` | 1280×800, on | 8.1–11.0 ms (91–123 fps) | **2.28–2.62** | ~19 core·ms |
| 03:00:22 `…-56028` | 3024×1898, on | 44.8–47.0 ms (21–22 fps) | **0.72–0.85** | ~35 core·ms |

The run with the *shorter* frame time is using **three times more CPU per second** than the slow one.
If the frame time were set by CPU work, the slow run would show more busy cores, not fewer. It shows
the signature of a frame that ends by waiting — for a drawable (H1) or for the GPU (which at 4× the
pixels is equally plausible; §6.4 run D separates them). What it rules out is CPU work as the cause
of those 45 ms.

### 3.4 The machine was shared while these numbers were taken

During the campaign the box ran, in the same minutes: two to three `./nvforever` instances
back-to-back (a 1920×1200 shadow sweep and a Novac run were live at the same time as a Goodsprings
run), `opencode`, `Claude`, a browser, and a second browser tab holding a **`Video Wake Lock`
`NoDisplaySleepAssertion`** (1 % GPU + display kept awake), with load average 6.96 on 10 cores and
`memory_pressure` at 43 % free. Any single-window number from this period is a *shared* machine
number.

### 3.5 What the failing run's means are

* 20.85 ms = 48.0 Hz, 22.15 ms = 45.1 Hz, 25.42–25.60 ms = 39.4–39.1 Hz.
* ProMotion's native rates include 48 Hz and 40 Hz; 25.0 ms is exactly 40 Hz. The last three
  windows sit on 25.0 ms + 0.4–0.6 ms of jitter.
* Frame counts fall 480 → 453 → 394 → 390 → 391 and then *stop falling* while the world content
  (which is what would cost work) has been complete since t ≈ 20 s (§0.2).

A CPU- or GPU-bound frame whose cost grew smoothly from 20.9 to 25.6 ms would keep growing, or at
least would not sit on a round 25.0 ms. A present wait does.

### 3.6 Why the vsync choice probably never reached the window

`main.rs:1526`:

```rust
.add_plugins(frame_pace::FramePacePlugin(frame_pace::FramePace {
    sync: if args.log_frame_times.is_none() { DisplaySync::Vsync } else { DisplaySync::Off },
    cap: 0,
}))
```

`frame_pace::apply_vsync` (`frame_pace.rs:313–326`) is the only thing that writes
`window.present_mode` (grep: no other writer of `present_mode` in `nvforever` or `nvf-play`), and it
starts with:

```rust
if !pace.is_changed() { return; }
```

`FramePace` is inserted by the plugin and never mutated afterwards (no `ResMut<FramePace>` in the
tree). `Res::is_changed()` is true for one run of each system after insertion — the *first* `Update`.
The primary window does not exist at that tick: Bevy 0.20 calls `create_windows` from the winit
runner (`bevy_winit-0.20.1/src/state.rs:187`), not from a `Startup` system. So the
`Query<&mut Window, With<PrimaryWindow>>` is empty, nothing is written, and `pace` is never
"changed" again.

**No current-build log contains `frame pace: vsync off`** (I checked every log in
`~/Library/Application Support/NVForever/logs` and `/tmp/*.log`). The bench-era builds of the port
(01:47–02:43 UTC) print, for every run made with the frame-time aid, `frame pace: the surface
(Metal) presents as Fifo through its display link; present modes are not read on macOS`: the port
had already found that Metal presents Fifo here and had stopped asking. So every benchmark above ran
with Bevy's default `PresentMode::AutoVsync` ⇒ Metal `Fifo` ⇒
`CAMetalLayer.displaySyncEnabled = true`: the frame time includes the wait for the next drawable, and
the aid documents the opposite. This also means the perf profile's "the render path is the long pole
at ≈15 ms/frame" (`perf-hotpaths.md` §5, this folder) counts the drawable wait as work — the render
thread's *busy* samples there are 20 % of the wall, ≈3.4 ms.

This is a one-line bug, it is exactly the kind of thing that produces "20.85 → 25.60 and then flat",
and it is checkable without touching the engine by logging `window.present_mode` once after
start-up.

---

## 4. The macOS fix (patch: `reports/patches/macos-memory.patch`)

`git apply --check` against the repo passes; the patch touches three files and was **not compiled**
(no build lane). It is written conservatively: one dependency already in the tree, no new types
outside the module, `cfg` on every platform arm, and a unit test for the new reader.

### 4.1 Which API, and why

* **Total RAM: `sysctl hw.memsize`** (`libc::sysctlbyname`). This is the exact number `SystemInfo`
  and Activity Monitor use; `NSProcessInfo.physicalMemory` is the same value behind Foundation, and
  adding an Objective-C dependency for it buys nothing.
* **Free RAM: `host_statistics64(HOST_VM_INFO64, vm_statistics64)`** (`libc`), free =
  `free_count + inactive_count + speculative_count + purgeable_count`. That is the closest
  equivalent of `/proc/meminfo`'s `MemAvailable`: the pages the machine can hand out or reclaim
  without paging. `free_count` alone is useless on macOS (the file cache always fills RAM).
  `vm_stat`/`vm_statistics` would be the 32-bit legacy flavour; `host_statistics64` is the one that
  does not wrap on a 16 GB+ machine.
* **This process's footprint: `proc_pid_rusage(RUSAGE_INFO_V4).ri_phys_footprint`** (`libc`). That
  is Activity Monitor's "Memory" for the process — the right figure for unified memory, because it
  counts the Metal/IOSurface allocations that `RSS` alone under-reports. `task_info(TASK_VM_INFO)`
  gives the same field but libc does not bind `task_vm_info`, so `proc_pid_rusage` is the one that
  compiles without a bindgen step. (`MTLDevice.currentAllocatedSize`/`recommendedMaxWorkingSetSize`
  would be nicer still, but wgpu does not hand out the raw device on the Metal backend.)
* **Where:** inside `memory_budget.rs`, as a `#[cfg(target_vendor = "apple")] mod apple`, called by
  `read_ram()`; the per-2 s `watch_use` path then re-reads it for free. The same module is what a
  future macOS `perf_overlay/usage.rs` source should use (§7, R8).

### 4.2 The integrated-GPU path

`read_vram`'s `integrated` early return now calls `unified_vram()`, which on Apple reports the RAM
total as the budget and the footprint as this process's use:

```
GPU budget 16384 MB (unified memory: the machine's RAM, Metal having no VK_EXT_memory_budget;
this process uses 950 MB)
```

so `GPU_PRESSURE` finally has two real numbers to compare (85 % of RAM ≈ 13.6 GB of footprint), and
`RAM_PRESSURE` keeps watching the machine's own free RAM. `device_local()` keeps returning `None`
for an integrated device — that is correct: there is no separate VRAM to sum.

### 4.3 What the patch deliberately does not claim

On a 16 GB Mac the base limits stay `{300 s, 2048}` (§1.2). To make the guard bite on 16 GB, the
design constant has to move too — `FULL_RAM_MB` should be ~32 GB if "full limits" is meant to be a
48 GB machine (the brief's own rationale) rather than a 16 GB one. That is a one-line, cross-platform
behaviour change, so it is **not** in the patch; it is a decision for the owner:

```rust
pub const FULL_RAM_MB: u64 = 32 * 1024;   // then a 16 GB Mac gets {150 s, 1024}
```

With the patch, the run's log will read
`memory budget: RAM 16384 MB (nnnn free), GPU budget 16384 MB (…); caches keep unused … 300 s, at most 2048`
— which is the point: the numbers become visible and the overlay/report rows come alive.

---

## 5. Ranked hypotheses (by evidence, not plausibility)

**H1 — the frame is waiting on a display-sync-limited present of a background window; the "growth"
is the presentation cadence settling (48 → 40 Hz), not the app slowing.** *Evidence:* §3.5 (means
sit on ProMotion rates, flat for 30 s, content complete at 20 s), §3.6 (`apply_vsync` never applies
the aid's Off, and the port's own line says the surface presents Fifo through its display link),
§3.2 (6.4/8.1 ms in runs whose layer is not composited — 156 fps is impossible under Fifo, trivial
when occluded), and §3.3b (the 8 ms run burns **2.3–2.6 cores** while a 46 ms run burns **0.72–0.85**
— the slow runs are waiting, not computing). *Falsified if:* a log of `window.present_mode` during a
bench says `AutoNoVsync`, **or** the same 120 s bench with presentation genuinely uncapped still
drifts 16 → 21 ms. **Prediction: 25.6 → ≤16.7 ms, flat (6–8 ms if uncomposited).**

**H2 — a real per-frame render-plumbing cost that scales with the *count of prepared
materials/bins*, reaching steady state when the cell's materials are all in.** This is the only
in-app mechanism compatible with flat RSS, flat world counts and a 2 s-cadence-independent plateau.
The profile already puts 5.36 ms/frame in `prepare_preprocess_bind_groups` (`perf-hotpaths.md` §5, this
folder) and 6.0 ms in `CommandEncoder::finish`, both scaling with bins/batches, and **bindless is off on
Apple** (`terrain: the first 6 texture layers … are blended`, i.e.
`material_uses_bindless_resources::<TerrainMaterial>() == false` even at the new `limit(64)`), so
every material is its own bind group and a new one every time the set changes. *Falsified if:* the
span profile over a 120 s run shows those systems' **shares** flat (not just their absolute cost)
while `bevy_ecs`/`propagate_parent_transforms`/`lodgen` grow — or if H1's uncapped control comes back
flat.

**H3 — thermal/DVFS steady state on a 14" M2 Pro.** Fits the "≈25 s ramp then flat" shape and the
hot-machine-warm-up seen at 02:43 (first window 20.85 vs 16.30 at 02:09). *Falsified if:* the run
after 10 min idle repeats the ramp, **and** a second run started immediately after the first begins
at the first run's plateau. `powermetrics --samplers gpu_power,cpu_power` during the bench settles it
(needs root; the agent cannot run it).

**H4 — co-tenant load.** Proven present (§3.4) and it explains the *variance* (8.1 vs 21.5 ms) and
why the same 1280×800 scene is 16.67 ms in one run and 21 ms in another. As a *monotone* in-run
cause it is weak: the other tasks' runs came and went, while the failing run's own cadence only went
down. It is best understood as the amplifier that pushes a marginal frame across a presentation
threshold (i.e. H1's trigger). *Falsified if:* a bench on an otherwise idle machine with nothing
composited reproduces the ramp.

**H5 — the unbounded caches / missing memory pressure.** *Excluded for this run:* RSS flat
(§3.3), no scene growth (§0.2), and on 16 GB `limits_for(Some(16384), None) == limits_for(None, None)`
(§1.2). It remains a real defect for 8 GB Macs, for `VRAM`-tight eGPUs, and for multi-hour tours
where 2048 entries/300 s/`gen.skip`/`TerrainCache.folded` do grow. *Confirmable if:* a 20-minute tour
shows RSS climbing past ~3 GB and frame time falling with it; the patch's log line then makes the
guard fire.

**Rejected outright:** "the sun moved" (sun fixed in every window, §3.1); "LOD/streaming completes
later and later" (world complete at 20 s in a 20 s run and in the 60 s run, §0.2); "events log /
frame telemetry accumulate" (bounded, and off in these runs, §2).

---

## 6. The experiment that proves it

### 6.1 Run A — the bench as specified, with the new instruments

```sh
cd ~/Games/NVForever-native            # the shared build lane's ./nvforever
NVF_TEST_RUN_UNFOCUSED=1 \
NVF_TEST_LOG_RSS=1 \
./nvforever \
  --data "/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data" \
  --esm-schema schemas/fnv --nif-schema schemas/nif \
  --cell Goodsprings --explore --no-sound --no-voice --no-music \
  --run-seconds 120 --log-frame-times 10 --size 1280x800 2>&1 | tee /tmp/deg-A.log
```

`NVF_TEST_LOG_RSS=1` is added by the patch: each window's `frame time:` line is followed by
`test aid NVF_TEST_LOG_RSS: footprint NNN MB`. Read the two together; the pass criterion is *RSS
flat within ±5 % and the per-window means flat within ±0.5 ms*.

If the binary has the `profile` feature, add `NVF_PLAY_TEST_PROFILE=10` for one line per 10 s with
the top systems, plus `NVF_PLAY_TEST_PROFILE_COUNTS=1`. Without it, record the same window with:

```sh
sample nvforever 120 -file /tmp/deg-A.sample &   # the perf-hotpaths.md method
```

and compare the *shares* of `prepare_preprocess_bind_groups`, `CommandEncoder::finish`,
`encode_render_pass`, `BinnedRenderPhase::render`, `propagate_parent_transforms` between the first
and last 20 s of the profile.

### 6.2 Run B — the state test (immediately after A, nothing else running)

Same command, same second. **If B starts where A ended (≈25 ms) → the state is the machine's
(thermal/co-tenant/display), not the process's. If B starts fast (≈16 ms) and ramps again → the
state is the process's (an in-app accumulation).**

### 6.3 Run C — the present test (the decisive one for H1)

Same command plus, in the engine, `frame_pace::apply_vsync` made to run when the window appears
(one hunk: drop the `is_changed()` early return, or also apply in `PostStartup`), and log
`window.present_mode` once. Two sub-variants:

* **C1** — window visible and frontmost (click it after start).
* **C2** — window completely covered by another window (or minimised) for the whole 120 s.

Prediction: C1 ≈ C2 ≈ the app's work, **flat 6–8 ms**; and the `frame pace: vsync off` line is
present. If C1 still ramps 16 → 21 ms with `displaySyncEnabled = false`, H1 is dead and H2/H3 own
the drift.

### 6.4 Run D — the CPU/GPU split (fixes the blind spot)

Every Mac log prints `gpu time: -0.00 ms in all top-level passes;` with an empty pass list: Bevy's
`render/*/elapsed_gpu` diagnostics are **absent**, so the GPU half has never been measured on this
platform, and `perf_overlay`'s SPLIT GPU row / frame telemetry's `gpu` are equally dead. Either
enable `Features::TIMESTAMP_QUERY` on the device for measuring runs, or run once under
`METAL_HUD=1` / Instruments' Metal System Trace. That single number (GPU ms flat? rising with the
frame?) splits H2 into "CPU plumbing" vs "GPU work" in one run.

### 6.5 Decision table

| A/B/C result | verdict | fix |
|---|---|---|
| C1/C2 flat at 6–8 ms, A ramps | H1 | apply `present_mode` when the window appears; measure with the layer uncomposited or at fixed `AutoNoVsync` |
| C1 ramps 16→21, B starts fast, RSS flat | H2 | span profile names the system; the profile's top item is `prepare_preprocess_bind_groups` (5.36 ms serial) |
| B starts at 25 ms | H3/H4 | cool down + idle machine, `powermetrics`; nothing to fix in the engine |
| RSS climbs and means track it | H5 | the memory patch (then `FULL_RAM_MB`), as the brief hoped |
| GPU ms rises, CPU shares flat | GPU work/H2-GPU | bindless on Metal at a fitting size; batch/draw-call count |

### 6.6 Predicted single change

**`frame_pace::apply_vsync` must apply the frame-time aid's `DisplaySync::Off` to the window** (it
currently only runs when the resource changes, and no log shows it ever doing so). Predicted effect
on the quoted bench at 1280×800: **25.60 → ≤16.7 ms, flat, no drift; 6–8 ms if the layer is not
composited.** That removes the measured 23 % because the 23 % was the display's cadence, not the
app's work. The falsifier is explicit in §6.3: if the drift survives a genuinely uncapped present,
the cause is real frame work and §6.5 row 2 takes over — and in *both* cases the memory guard is a
separate bug (§1, §4), not the cause of this number.

---

## 7. Follow-ups this investigation found in passing

* **R8 in `metal-audit.md` (this folder) is confirmed and bites the experiment**: `perf_overlay/usage.rs`
  spawns its sampler only on Windows/Linux (`usage.rs:246–265`), so on macOS the CPU/GPU/RAM rows
  read "not available", `game_ram_mb` is `None`, and `cores_busy` cannot be computed. The same
  `apple` module from §4 (`proc_pid_rusage` for the process, `host_statistics` for the machine)
  fills it in one file.
* **`gpu time: -0.00 ms`** (§6.4): no GPU timestamps on the Metal build; fix or drop the line so it
  cannot be mistaken for "the GPU is free".
* **Bindless is still off on Apple** even at `limit(64)`: the log says
  `the first 6 texture layers … are blended over it`, so `4a58f91`'s "64 fits" did not make
  `material_uses_bindless_resources::<TerrainMaterial>()` true (13 textures × 64 = 832 ≤ 1024 is the
  sampler budget, but the *bind group* also carries `StandardMaterial`'s arrays). If H2 wins, this is
  one of the things to fix.
* **`--log-frame-times` claims to turn vsync off and, on the evidence of every log, does not** (§3.6).
  That is the single most misleading thing about this measurement setup.

## 8. Caveats

* No build, run or test was executed here. The patch passed `git apply --check` only.
* The failing run's own log is gone (the shared log directory keeps a handful of runs and the
  campaign rotated it); its numbers are quoted from the copy captured while it existed, and the
  20/45/60 s world-count comparison uses the two `/tmp` copies plus that capture.
* The runs at 02:58–03:02 were made by another task on the same machine; their cell/flags are not in
  the surviving logs. The 6.4/8.1 ms figures are therefore *strong* but not *conclusive* evidence for
  H1 — §6.3 is what makes it conclusive.
* RSS is `ps` resident size, not `phys_footprint`; the patched log line will give the footprint,
  which is the number that includes Metal allocations and is the one to trust in run A.
