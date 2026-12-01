# Metal micro-tuning: driver, allocator, surface, and the one instance flag nobody noticed

Read-only audit of `/private/var/folders/.../nvf` (commit `1b75f5d` + the working-tree files
`reports/metal-audit.md` names), macOS / Metal / wgpu 30 / Bevy 0.20.1. **Nothing was built,
run, or launched** (single shared build lane), and no tracked file was touched.

Baseline for every estimate: **20.84 ms/frame at 1280×800 (48 fps), 1920×1200 25.04 ms,
interior 16.24 ms; 2.05 cores busy; render sub-app 90 % of the wall; ~34 ms of CPU per frame**
(`reports/perf-hotpaths.md`, `89 frames / 1.482 s`). Anything "ms/frame" below is per frame of
that run unless it says "of busy CPU". Because 2.05 cores are busy over a 16.6 ms interval,
**1 ms of busy CPU ≈ 0.5 ms of wall** when it is spread over the four compute workers and
≈ 1 ms when it is on the render thread — I give the wall estimate and say which.

All paths are relative to the repo. Vendored crates may be patched; `wgpu-core` and
`bevy_core_pipeline` are **not** vendored, so nothing below needs them.

---

## 0. Ranked candidates

| # | What | Exact place | Expected saving | Risk | Measure with `bench.sh` |
|---|---|---|---|---|---|
| **1** | Turn off wgpu-core's **indirect-call validation** on Metal (`VALIDATION_INDIRECT_CALL`) | `engine/nvforever/src/dlss/mod.rs:1052-1061` (adopt); test today with `WGPU_VALIDATION_INDIRECT_CALL=0` | **UNKNOWN, plausibly 0.3–2.0 ms** (CPU + GPU); see §2 | **medium**: wgpu stops clamping out-of-range indirect args → a binning bug becomes a GPU fault instead of a clipped draw. Draws themselves are unchanged | A/B the env var, `goodsprings-noon` + `battle-50`, 5 alternations; also `profile:` line: `encode_render_pass`, compute-dispatch count |
| **2** | **mimalloc** as the global allocator (macOS only) | `engine/nvforever/src/main.rs:24`, `engine/nvforever/Cargo.toml:90` | **0.2–0.6 ms** (1–3 %); allocator is 7.9 % of busy CPU = 2.7 ms/frame, and ~18 % of the worst system is allocator self time | **none**: different addresses, same lifetimes/alignment; MIT, `deny.toml` allows it | `sample` 1.5 s: `_xzm_xzone_malloc_tiny`+`_xzm_free_main` self samples must fall; frame time median |
| **3** | **Pool the Metal staging buffers** (`MemoryFlags::TRANSIENT`) instead of one `newBufferWithLength` per upload | `engine/vendor/wgpu-hal/src/metal/device.rs:465-498` (+ `mod.rs:634,843`) | **0.1–0.6 ms**; one driver allocation + free **per `queue.write_buffer`** (~100/frame after the "unchanged uploads" patch, plus one per indirect-validation pass, plus every `create_buffer_init`) | **low**: `wgpu-core` frees a staging buffer only after its submission completed (checked, §4) | `sample`: frames under `newBufferWithLength_options`; `Queue::write_buffer` inclusive ms |
| 4 | Present the drawable on the submission's last command buffer instead of a second, empty one | `engine/vendor/wgpu-hal/src/metal/mod.rs:810-818` | **0.02–0.04 ms** | medium (ordering, one extra case in wgpu-core's contract) | too small to see in frame time; count `MTLCommandBuffer` allocations in a Metal trace |
| 5 | `WGPU_DISCARD_HAL_LABELS=1` (release only) | env var, already read by `InstanceFlags::with_env` (bevy `settings.rs:145`) | **0.01–0.05 ms** (25 command-buffer `setLabel`s + `NSString` allocs per frame) | none; loses labels in Instruments captures | A/B the env var; `sample` on `setLabel`/`NSString` |
| 6 | `NVF_SWAPCHAIN_LATENCY=1` (2 drawables instead of 3) | already exists, `engine/nvforever/src/main.rs:1510-1512` | **0 ms** — it buys **one frame of input latency** (~17–21 ms at 48–60 Hz), not throughput | none; `maximumDrawableCount` 3→2 (Metal's legal range) | frame time must stay flat; latency via the existing pacing log |
| 7 | `setPreserveInvariance(false)` on `MTLCompileOptions` | `engine/vendor/wgpu-hal/src/metal/device.rs:276-278` | **GPU only, UNKNOWN (0–5 %?)**; also shrinks pipeline compile time | **medium**: WGSL conformance / bit-exactness between pipelines | only after a Metal System Trace says the GPU is the wall; GPU ms from `profile gpu:` |
| 8 | ~~`commandBufferWithUnretainedReferences` / `HazardTrackingModeUntracked`~~ | `mod.rs:387-393`, `device.rs:478` | *would* be **0.9 ms** (`MTLResourceList*` 82 samples/frame) | **breaks**: bind groups' argument buffers are not tracked to GPU completion → dangling `MTLBuffer` | — **rejected**, see §8 |

Numbers 1, 2 and 3 are the only ones that can plausibly move the frame time by ≥1 %.
Everything else is noise-level or latency, and I say so rather than pad the list.

---

## 1. What the profile says, and what it does not

The `sample` profile is flat: the biggest leaf is 2.9 %. So the question for a Metal pass is
"which *repeated small unit* is unnecessary", not "which function is slow". Four of those
units are Metal/driver-specific and are all reachable without a design change:

| unit | per frame, from `perf-hotpaths.md` | what it is |
|---|---|---|
| allocator (system malloc) | 203–239 samples ≈ **2.7 ms** of 34 ms CPU (7.9 %) | `_xzm_xzone_malloc_tiny` 2.9 %, `_xzm_free_main` 2.4 % |
| `MTLResourceList*` | 82 samples ≈ **0.92 ms** | Metal retaining each bound resource in the command buffer (only removable unsafely) |
| Metal driver (AGX/IOGPU) | 225 samples ≈ **2.5 ms** | includes every `MTLCommandBuffer`/`MTLBuffer`/`MTLTexture` allocation and every commit |
| `encode_render_pass` | 180 samples ≈ **2.0 ms** | includes wgpu-core's per-indirect-draw bookkeeping (§2) |

`gpu-allocator` is **not in this picture at all**: `wgpu-hal/src/metal/` never calls it
(`gpu_allocator` appears only under `src/vulkan/`). The vendored `gpu-allocator` patch and its
128 MiB-block story are Vulkan/Windows-only; on macOS every buffer and texture is an individual
`newBufferWithLength_options` / `newTextureWithDescriptor`. So "the allocator" has two
completely different meanings here, and only two are actionable: **the Rust global allocator**
(§3) and **wgpu's one-shot staging buffers** (§4).

---

## 2. The instance flag: wgpu-core is validating every indirect draw, on Metal, for D3D12

### What is on

`wgpu-types 30.0.1 src/instance.rs:268-274` — a **release** build's default instance flags are
`InstanceFlags::VALIDATION_INDIRECT_CALL`. `bevy_render/src/settings.rs:130-139` removes it
only when DX12 is *not* among the compiled-in backends:

```rust
let mut instance_flags = InstanceFlags::default();
#[cfg(not(debug_assertions))]
{
    if !backends.is_some_and(|backends| backends.contains(Backends::DX12)) {
        instance_flags.remove(InstanceFlags::VALIDATION_INDIRECT_CALL);
    }
}
```

On macOS `backends` is `Backends::all()` (`settings.rs:81`, no `WGPU_BACKEND` set) and
`bevy_render` compiles wgpu with `features = ["wgsl","dx12","metal","vulkan", …]`
(`vendor/bevy_render/Cargo.toml:250-257`), so `contains(DX12)` is **true** and the flag stays.
The project's own note in `vendor/README.md:216-221` records exactly this and accepts it for
DX12's sake — but it applies to Metal too.

Then `wgpu-core-30.0.1 src/device/resource.rs:501-507`:

```rust
let enable_indirect_validation = instance_flags.contains(VALIDATION_INDIRECT_CALL)
    && downlevel.flags.contains(INDIRECT_EXECUTION | COMPUTE_SHADERS)
    && limits.max_storage_buffers_per_shader_stage >= 2;
```

Metal advertises `INDIRECT_EXECUTION` (`vendor/wgpu-hal/src/metal/adapter.rs:1348-1351`) and
compute shaders, and Bevy uses the adapter's limits. **So the whole indirect-validation
subsystem is live on this Mac today.**

### What it costs

For every render pass that issues an indirect draw, `wgpu-core` runs
`indirect_validation::draw::inject_validation_pass` (`draw.rs:246-470`), which:

1. packs a 16-byte `MetadataEntry` per **indirect draw** (hash-map lookup + `Vec` push per draw:
   `draw.rs:1020-1035`, called from `command/render.rs:3336-3351` **once per draw in a
   multi-draw**);
2. allocates a **staging buffer per pass**, memcpys the metadata into it, and flushes it
   (`draw.rs:264-305`) — another `newBufferWithLength` + upload per pass;
3. gets a metadata buffer subrange and a dst buffer from a 1 MiB pool, records buffer barriers,
   opens a **compute pass** and dispatches the validation shader per batch
   (`draw.rs:316-462`);
4. the render draws then read their arguments from the **dst copy**, not from the buffer the
   game's binning wrote (`command/render.rs:3353-3363`).

The engine is a GPU-driven renderer: Bevy's binned phases issue `multi_draw_indexed_indirect`
out of the GPU-preprocessing output, for every view (main + 4 cascades) × phase. So this is
per pass, per draw. It is all inside the `encode_render_pass` 2.02 ms bucket plus extra
compute passes and one extra buffer read of the arguments on the GPU. Calibration: the cost
scales with the **number of indirect draws**, not with pixels — if a counter shows fewer than
~50 indirect draws per frame the whole thing is under 0.1 ms and this item drops off the list.
That count is UNKNOWN today (§11) and is the first thing the env-var run should print.

`wgpu-core` does this because **D3D12** doesn't give WebGPU's indirect semantics for free. On
Metal the arguments are read natively, so the only thing lost by removing the flag is wgpu's
**clamping**: an out-of-range `vertexCount`/`instanceCount` written by a buggy binning shader
would today be clipped by the validation shader, and would instead be handed to the GPU (a
fault or a device loss, not a hang by design, but not guaranteed either). The arguments here
come from the engine's own binning/preprocess shaders, which is the same trust the engine
already places in them; the flag is not a Metal conformance requirement.

### Do this first, it needs no build

```
WGPU_VALIDATION_INDIRECT_CALL=0 ./nvforever --cell Goodsprings --hour 12 --size 1280x800 --log-frame-times
```

`InstanceFlags::with_env` reads it (`wgpu-types src/instance.rs:300-320`) and macOS takes the
plain `Instance::new` path (`vendor/bevy_render/src/renderer/mod.rs:232-233` is the
`target_vendor = "apple"` arm), so the flag reaches `wgpu-core`. A/B it five times alternating;
also compare the `profile gpu:` compute-dispatch count and `encode_render_pass`.

### How to adopt it (patch text, not in the `.patch` file — measure first)

`engine/nvforever/src/dlss/mod.rs`, inside `render_plugin()`'s `WgpuSettings` literal
(lines 1052-1061) — the Apple arm already returns a custom `RenderPlugin`, so this is one field:

```rust
            #[cfg(target_vendor = "apple")]
            instance_flags: {
                use bevy::render::settings::InstanceFlags;
                // wgpu-core's indirect-call validation exists for D3D12, whose indirect
                // arguments need a compute pass to be read the way WebGPU specifies; Metal
                // reads them natively (`DownlevelFlags::INDIRECT_EXECUTION`). Bevy's release
                // default keeps the flag whenever DX12 is among the compiled-in backends, and
                // `Backends::all()` includes it, so macOS pays a validation compute pass, a
                // metadata upload and a copy of every indirect draw's arguments per frame.
                // The game's arguments come from its own binning shaders; what is lost is
                // wgpu's clamping of out-of-range arguments.
                let mut flags = InstanceFlags::default().with_env();
                flags.remove(InstanceFlags::VALIDATION_INDIRECT_CALL);
                flags
            },
```

`InstanceFlags` is re-exported from `bevy::render::settings` (`settings.rs:13-16`).
If the measurement says the win is nil, stop here and keep the clamping.

---

## 3. Allocator: mimalloc, macOS-gated, ~2–4 %

### The evidence

`malloc`'s internals are 203 of 239 allocator samples: `_xzm_xzone_malloc_tiny` 89 (2.9 % of
busy CPU), `_xzm_free_main` 73 (2.4 %), `_malloc_zone_malloc` 17, `_free` 17, `_realloc` 7.
That is **7.9 % of all busy CPU = 2.7 ms/frame**, and it is not one call site: the report
traces 18 % of the worst system (`prepare_preprocess_bind_groups`, 5.36 ms/frame) into the
allocator, and the next-largest allocator consumer is `wgpu-hal::metal::Device::create_bind_group`
(which builds 3 `Vec`s + 1 `HashMap` per bind group, ~100 bind groups per frame).

Apple's malloc serves small sizes from per-size-class zones (`xzone`) with a per-zone lock;
mimalloc keeps **thread-local free lists** and only touches the heap on a miss. The render
path allocates and frees tens of thousands of small objects per frame across five threads,
which is exactly mimalloc's case. Published mimalloc-vs-system numbers on macOS are 10–20 % on
allocation microbenchmarks and low single digits on whole engines — this profile's shape
predicts the lower end.

### Honest expected win

Halving allocator self time removes ~1.1 ms of *busy CPU* per frame; spread over the four
compute workers that is **0.3–0.6 ms of wall (1.5–4 %)**, with the render thread's own share
counting fully. If the wall turns out to be GPU-bound in the uncapped run, the win is
**0 ms** — check with `--log-frame-times` before believing it. I would budget 0.4 ms.

### Licence

`mimalloc` 0.1.52 is **MIT** (crates.io metadata, `default = []`, `secure` is opt-in and we do
not want it: it encrypts the free lists and is slower). The bundled C library in
`libmimalloc-sys` is MIT with its `LICENSE` inside the crate, so
`tools/release/third_party_licenses.py` (which walks the normal/build dependency graph and
copies each package's licence files) picks it up with no manual step. `deny.toml` allows
`MIT`; GPL-3.0-or-later is compatible with MIT. `cargo deny --manifest-path engine/Cargo.toml
check` will pass, and Cargo.lock gains exactly two packages (`mimalloc`,
`libmimalloc-sys`) — neither is currently in it.

Alternative if a C build dependency is unwelcome: `tikv-jemallocator` (MIT/Apache-2.0, jemalloc
is BSD-2-Clause — also allowed) is typically a little worse than mimalloc for this many
short-lived small objects and has a higher startup and RSS cost on macOS. `snmalloc-rs` (MIT)
is a third option; no reason to prefer either over mimalloc here.

### After it is in

- Watch RSS: mimalloc holds freed pages longer. If RSS grows, `MIMALLOC_PURGE_DELAY=-1` is the
  knob that matters (it is an env var the crate reads at init; it *increases* RSS and reduces
  page-fault churn).
- Build cost: `libmimalloc-sys` runs `cc` once; it is a small C file set.
- Gate it to macOS (as in the patch) so the Windows and Linux frame numbers stay the ones
  already measured; widen later if it wins.

---

## 4. Metal staging-buffer pool: one driver allocation per `write_buffer`

### The unit

`wgpu-core`'s `Queue::write_buffer` (`device/queue.rs:631-688`) does, per call:

1. `StagingBuffer::new(&device, data_size)` → `hal::Device::create_buffer` with
   `usage: MAP_WRITE | COPY_SRC` and **`memory_flags: MemoryFlags::TRANSIENT`**
   (`resource.rs:1255-1267`);
2. memcpy into it;
3. record a blit into the pending-writes encoder (`queue.rs:796-851`);
4. `pending_writes.consume(buffer)` — the staging buffer is kept in
   `EncoderInFlight::temp_resources` (`queue.rs:478`) and dropped **only when the submission
   that used it has completed** (`device/maintain` → `release_resources`).

On Vulkan, `gpu-allocator` suballocates this out of a block (hence the vendored 128 MiB-block
patch). **On Metal each staging buffer is a fresh `newBufferWithLength_options` of Shared
memory** and a free — for every `write_buffer`, every `write_texture`, and the staging half of
every `create_buffer_init` (which creates a `mapped_at_creation` buffer → the same
`StagingBuffer::new`). The profile's own history says that used to be ~400 `write_buffer` calls
a frame and the "unchanged uploads" patch removed ~300 of them; that leaves **~100 driver
allocations + frees a frame**, plus one staging buffer per indirect-validation pass (§2) — and
`create_buffer_init` traffic on top (materials in the non-bindless path are rebuilt on change).

`newBufferWithLength_options` of 256 B–64 KiB Shared is a driver `malloc` of page-backed,
GPU-visible memory: order 2–8 µs including the `MTLBuffer` object, and ~1 µs to free. At ~100
pairs/frame that is **0.2–0.9 ms** of the 2.5 ms Metal-driver bucket, on the render thread.

### The patch (in `patches/metal-tuning.patch`)

`Device` gains a `StagingPool` — a size-bucketed free list (capacity ≥ request
and ≤ 2× request, ≤ 32 MiB idle) — and:

- `create_buffer`: `poolable = memory_flags.contains(TRANSIENT) && map_write && !map_read`;
  take from the pool first, else allocate as today, remembering `poolable` on `Buffer`;
- `destroy_buffer`: if `poolable` and the capacity is pool-sized, push it back instead of
  letting the `Retained<MTLBuffer>` drop.

### Why it is safe (checked, not assumed)

- `MemoryFlags::TRANSIENT` is set in exactly one place in wgpu-core: `StagingBuffer::new`
  (`resource.rs:1261`). The device's zero-init buffer and every app buffer pass
  `MemoryFlags::empty()` (`resource.rs:469,491`), so nothing that must be zeroed or long-lived
  can be pooled.
- A staging buffer is destroyed only after the submission that read it has completed:
  `FlushedStagingBuffer` lives in `EncoderInFlight::temp_resources` and its `Drop` (which is
  what calls `hal::Device::destroy_buffer`, `resource.rs:1370-1377`) runs when the
  `ActiveSubmission` is drained in `triage_submissions` at a fence value that passed
  (`device/life.rs:328-348`). So a pooled buffer is never handed out while the GPU can still
  read it.
- `StagingBuffer::write` copies **exactly `size` bytes** (`resource.rs:1295-1306`) and the blit
  copies `size` bytes, so no stale content from the previous user reaches the destination.
- `contents()` is stable for a buffer's lifetime, so the pointer wgpu takes right after
  `create_buffer` stays valid.
- Buffers are created with the same `MTLResourceOptions` (Shared + write-combined) whether
  pooled or fresh.

### Measurement

`sample` before/after and look at (a) `_xzm_xzone_malloc_tiny`/`_xzm_malloc` share inside the
Metal driver frames, (b) inclusive ms under `Queue::write_buffer`. Frame time alone will be
noisy at 0.2–0.4 ms; the sample counts are the honest signal. If `Queue::write_buffer`'s
inclusive time is already < 0.1 ms/frame in your profile, skip the patch — the measurement
has answered the question.

---

## 5. The `debug` feature: what it actually does, and why to keep it

`engine/Cargo.toml:16-18` enables `bevy = { features = ["pbr_specular_textures", "debug",
"raw_vulkan_init"] }`. In Bevy 0.20.1:

```
bevy_internal 0.20.1 [features] debug = ["bevy_utils/debug", "bevy_ecs/debug", "bevy_render?/debug"]
```

- **`bevy_render/debug` = `["type_label_buffers", "bevy_utils/debug"]`**
  (`vendor/bevy_render/Cargo.toml:43-46`), and `type_label_buffers` does **one** thing:
  `make_buffer_label::<T>()` returns `core::any::type_name::<T>()` when a buffer has no label
  (`vendor/bevy_render/src/render_resource/buffer_vec.rs:1015-1029`), used by `RawBufferVec`,
  `StorageBuffer` and `UniformBuffer` when they (re)create their buffer. That turns into
  `NSString::from_str` + `MTLBuffer::setLabel` in `wgpu-hal` (`metal/device.rs:486-488`).
  **Cost = one malloc + one Objective-C call per buffer creation**, i.e. the material/buffer
  churn rate, not per frame *per se*. `type_name` is a `&'static str`: no allocation.
- **`bevy_ecs/debug`** = `["bevy_utils/debug", "bevy_reflect?/debug", "dep:rand"]`
  (`bevy_ecs-0.20.1/Cargo.toml:59-63`). It pulls `rand` for
  `ScheduleBuildSettings::shuffle_seed` — read only when a seed is set, which the engine never
  does (`schedule/schedule.rs:1305-1323`), so **zero runtime cost**. It also keeps names in
  `SystemName`/`DebugName`.
- **`bevy_utils/debug`** makes `DebugName` store a `Cow<'static, str>` instead of being a
  zero-sized type (`bevy_utils-0.20.1/src/debug_info.rs:5-127`) — 24 bytes per name, cloned
  cheaply (`Cow::Borrowed`). No per-frame cost.
- **It does not enable wgpu validation.** wgpu's validation/debug flags are
  `InstanceFlags`, driven by `debug_assertions` and the `WGPU_*` env vars
  (`bevy_render/src/settings.rs:128-145`), not by this feature. A release build with `debug`
  still sets `InstanceFlags::VALIDATION_INDIRECT_CALL` and nothing else (§2).
- **It does not change shader compilation or GPU work at all.**

**Is it worth removing?** No, and it would be a regression: the feature is what
`engine/nvforever/src/stray_commands.rs:3-12` uses to name the system and command that leaked
an entity (`ctx.kind()`, `ctx.name()`), which the file's own doc comment records as the reason
it was turned on. The *only* measurable part is the buffer type labels; if a `sample` shows
buffer creation hot, drop **just** `type_label_buffers` for release by editing the vendored
feature (`vendor/bevy_render/Cargo.toml:43-46` → `debug = ["bevy_utils/debug"]`), keeping the
error-message names. Expect 0–0.2 ms (UNKNOWN). Note that the one place where labels *do* cost
per frame — the 23–25 command-buffer labels — is not controlled by this feature at all; it is
`WGPU_DISCARD_HAL_LABELS` (#5 in the table).

**Related, and free:** every `MTLCommandBuffer`/`MTLTexture`/`MTLSamplerState` label in the
engine comes from `wgpu-core`'s `hal_label(...)`, which returns `None` when
`InstanceFlags::DISCARD_HAL_LABELS` is set (`wgpu-core src/lib.rs:146-152`). That is one
`NSString` allocation + `setLabel` per encoder per frame (23–25) that release builds pay for
nothing. `WGPU_DISCARD_HAL_LABELS=1` is already honoured (`bevy_render/src/settings.rs:145`
calls `with_env()`); measure it, then set it in the release launch script if you do not need
Instruments labels.

---

## 6. Pipeline / shader cache to disk: does not exist for Metal, and cannot be added here

- Bevy 0.20.1 has **no persistent pipeline cache**. `RenderPipelineCache`
  (`vendor/bevy_render/src/render_resource/pipeline_cache.rs`) is an in-memory map; there is no
  `pipeline_cache` field, no load/save, no `PipelineCacheDescriptor::data`.
- `wgpu-hal`'s Metal backend implements `Device::create_pipeline_cache` as
  `Ok(super::PipelineCache)` — a **unit struct** (`metal/mod.rs:1384-1387`,
  `metal/device.rs:1908-1914`) — and has no `pipeline_cache_get_data`. Only Vulkan has a real
  one (`vulkan/device.rs:2454-2472`).
- No `MTLBinaryArchive` is ever created anywhere in the tree (grep: zero hits), although
  `supports_binary_archives` is *detected* in `CapabilitiesQuery` and never used. Using it
  needs a `wgpu-core` change (the data must travel to and from the app), i.e. **not this
  mission**.
- What happens instead: every shader module is compiled from MSL source at pipeline creation
  (`metal/device.rs:272-290`, `newLibraryWithSource_options_error`), asynchronously on Bevy's
  compute pool (`PipelineCache::create_pipeline_task`), and the **Metal driver keeps its own
  on-disk compiled-shader cache outside the app** (there is no path for wgpu to hand it a
  cache; whatever it caches, it caches by itself). Whether a given launch hits that cache is
  not visible from the repo — **UNKNOWN**.
- Runtime stalls are the real issue, and the engine already handles the one that bit it:
  `blit_warm.rs` specializes every upscaling key on the render app's first frames because
  Bevy's `prepare_view_upscaling_pipelines` `block_on`s a compile
  (`blit_warm.rs:1-23,30-45`). Metal-specific leftover: the warm list is the union of the
  window's and the game's image-target formats (`blit_warm.rs:31-38`), and of those
  `Rgba8UnormSrgb`, `Rgba8Unorm` and `R32Float` can never be a Metal window surface (Metal
  offers only BGRA8, BGRA8-sRGB, RGBA16F and RGB10A2; `metal/adapter.rs:433-444`), so part of
  the warming is for keys no Metal window can ask for — `metal-audit.md` R10 counts 12 warned
  pipelines. Trimming them saves startup only (tens of ms on a cold shader cache), not frame
  time. Do it, but do not count it as a win.

---

## 7. Surface and drawable audit (every knob, verified)

`vendor/wgpu-hal/src/metal/surface.rs`, `configure` at `:248-341`, `acquire_texture` at
`:347-406`, `present` at `mod.rs:802-826`.

| Knob | Value today | Verdict |
|---|---|---|
| `maximumDrawableCount` | `config.maximum_frame_latency + 1` (`surface.rs:330`); Bevy's default latency is 2 (`bevy_render/src/view/window/mod.rs:616`), `NVF_SWAPCHAIN_LATENCY` overrides (`main.rs:1510-1512`) → **3** | Metal's own default; the third image is one extra frame of latency and no throughput on a CPU-bound frame. **Try 2** (`NVF_SWAPCHAIN_LATENCY=1`) — latency win, not a perf win |
| `presentsWithTransaction` | read from the layer, never set → **false** | correct and fastest (`mod.rs:814-823` only takes the `waitUntilScheduled` path when true) |
| `displaySyncEnabled` | FIFO→true, Immediate→false (`surface.rs:261-265,336-338`) | correct; `--log-frame-times` really does uncap |
| `allowsNextDrawableTimeout` | **false** (`surface.rs:333-335`) | already the low-latency setting; keep |
| `framebufferOnly` | `usage == COLOR_TARGET` → **true** (`surface.rs:260,278`) | correct: Bevy asks only `RENDER_ATTACHMENT` (`window/mod.rs:676`) and screenshots come from the view target, not the drawable |
| `wantsExtendedDynamicRangeContent` | only for HDR colour spaces (`surface.rs:281-284`); Bevy passes `Auto`→SDR | no cost |
| `colorspace` | `setColorspace` only for non-sRGB spaces (`surface.rs:286-327`) | no cost |
| surface usage/flags | `usage = RENDER_ATTACHMENT`, `view_formats` sRGB suffix only | nothing to trim |
| storage mode, textures | `Private`, `Memoryless` only when `TextureUses::TRANSIENT` (`device.rs:561-575`) | right. Bevy never asks for `TRANSIENT_ATTACHMENT`, and cannot for its main target: it renders into it across several passes with `Load`, which memoryless forbids |
| storage mode, buffers | `Private` unless mapped; `Shared` + `CPUWriteCombined` when mapped (`device.rs:466-476`) | right for Apple Silicon (coherent) |
| hazard tracking | **tracked** (the `//TODO: HazardTrackingModeUntracked` at `device.rs:478`) | do not change; see §8 |
| retained references | **true** (`mod.rs:387-393`, used at `command.rs:503-508`) | do not change; see §8 |
| MSAA resolve | the vendored `bevy_pbr` "NVForever one resolve" holds the resolve back and does one pass resolving straight into the transmission texture (plus one into the main target); the HAL's store action is `StoreAndMultisampleResolve` (`conv.rs:312-318`) | at the HAL there is nothing to trim: one resolve per target is what the store action already does |
| per-frame `nextDrawable` | preceded by a walk up the layer's superlayers + `occlusionState` message every frame (`surface.rs:354-371`) | ~5 ObjC calls/frame, < 0.02 ms; the alternative (caching the NSWindow) risks a stale pointer on window recreation. Leave it, it is a correct workaround for wgpu#8309 |

**`presentsWithTransaction`, `allowsNextDrawableTimeout`, `framebufferOnly` and the drawable
count are all already what a Metal tuning guide would tell you to set.** That is worth saying
plainly: there is no free 2 ms hiding in the surface code.

### 7.1 How many `MTLCommandBuffer`s per frame, and could they be merged?

Per frame, `MTLCommandBuffer` creations ≈ **25**:

| source | count | notes |
|---|---|---|
| one per non-empty wgpu command encoder | ~23 | `wgpu-hal/src/metal/command.rs:479-531` creates it lazily at the first pass/blit; one `commit()` each in `Queue::submit` (`mod.rs:784-794`) |
| wgpu's pending-writes encoder | 1 | all `queue.write_buffer`/`write_texture` blits of the frame, one CB (`wgpu-core device/queue.rs:468-485`) |
| `Queue::present` | 1 | `mod.rs:810-818` — a second, empty CB only to carry `presentDrawable` (candidate #4) |

Merging them is **not available at the HAL**: each wgpu `CommandBuffer` is a distinct
`MTLCommandBuffer` created by `begin_encoding`, and wgpu-core's contract keeps them separate
(the encoders are recorded on different threads and submitted in a fixed order). Metal
executes command buffers of one queue in order, so merging would also need explicit
`MTLSharedEvent` chaining. What *is* available is fewer encoders — that is Bevy's per-system
`RenderContext`, i.e. the `perf-hotpaths.md` #2 item, not a Metal change.

`encoder.finish()` is **already off the render thread** in this tree (the vendored
`bevy_render` "NVForever early finish" hands each encoder to the compute pool as its system
ends, `render_context.rs:93-181,374-394`), and the 6.0 ms/frame it still costs is wgpu-core's
deferred *encoding* (passes + bindings), not HAL work: `wgpu-hal`'s `end_encoding` is a
`self.raw_cmd_buf.take()` (`command.rs:556-573`). There is nothing left to shave in
`finish()` at the Metal level.

---

## 8. Rejected: the two "free" 0.9 ms that are not free

`MTLResourceListAddResource` (31 samples self, 82 inclusive ≈ **0.92 ms/frame**) is Metal
retaining every resource a command buffer binds, so that the command buffer can outlive the
app's references. Two knobs would remove it:

1. `Settings::retain_command_buffer_references = false` (`mod.rs:387-393`) →
   `commandBufferWithUnretainedReferences` (`command.rs:503-508`). Saves the whole 0.92 ms.
2. `MTLResourceOptions::HazardTrackingModeUntracked` on buffers/textures
   (`device.rs:478`, `:1925`), letting Metal skip hazard tracking within a command buffer.

Both are **unsafe here**:

- wgpu-core's command-buffer tracker holds `Arc`s to the buffers and textures it knows about
  until the submission completes (`track/buffer.rs:42`, `device/queue.rs:1733`), but **not**
  the HAL-side objects that are only reachable through a `BindGroup`: with binding arrays,
  `wgpu-hal` allocates an argument-buffer `MTLBuffer` per bind group
  (`metal/device.rs:1020-1029`) and puts the bound textures' `gpuResourceID`s in it. That
  `MTLBuffer` is owned by the `BindGroup`, which wgpu-core drops once the encoder is finished.
  With unretained references the GPU can be reading freed memory. This is the same reason
  upstream defaults the setting to `true` and never exposes a setter.
- Untracked hazard mode removes the driver's barrier insertion *inside* a command buffer.
  wgpu-hal's Metal `transition_buffers`/`transition_textures` are **empty**
  (`command.rs:582-592`) — the backend deliberately relies on Metal's automatic tracking for
  intra-command-buffer hazards. Untracking them without emitting `memoryBarrier` calls is a
  correctness bug, not a tuning knob.

If anyone wants this 0.9 ms later, the honest form is "untracked resources + explicit
`memoryBarrierWithScope` at every wgpu barrier + a bind-group lifetime that outlives the
submission" — a wgpu-hal project, not a tuning pass. Recorded so it is not rediscovered as
"free".

---

## 9. Free, currently misconfigured, or noise (measured and dismissed)

| Item | Where | Finding |
|---|---|---|
| Command-buffer labels | 23–25 per frame via `hal_label` | `WGPU_DISCARD_HAL_LABELS=1` removes an `NSString` alloc + driver call each (§5) |
| `VALIDATION_INDIRECT_CALL` | §2 | the real one; on by accident of `Backends::all()` |
| `create_bind_group`'s layout lookup | `metal/device.rs:999-1007`: linear `find` of the layout entry **inside** the per-stage loop → O(stages × entries²) | 5×5×5 comparisons per 5-entry group ≈ 0.1 µs; ×100 groups ≈ 10 µs/frame. **Not worth a patch** (would be ~30 lines for noise) |
| `BindGroup` `Vec` growth | `metal/device.rs:995` `BindGroup::default()` then `push` per entry | 3 `Vec`s + 1 `HashMap` per bind group, 2–3 reallocs each. `Vec::with_capacity(desc.entries.len())` would remove ~200–300 mallocs/frame ≈ 0.03–0.1 ms. Only worth it *together with* the broader bind-group fix in `perf-hotpaths.md` #1; on its own it is below the noise floor |
| `MTLRenderPassDescriptor::new()` per pass | `metal/command.rs:905` | one per render pass (count UNKNOWN, O(40)); 1–3 µs each ≈ 0.04–0.15 ms. Caching one descriptor per encoder is possible but must reset resolve texture/clear/visibility fields, and a missed reset is a silent wrong picture. **Not recommended** for that size |
| `set_bind_group`'s `resources_to_use` loop | `metal/command.rs:1145-1152` | empty today because bindless is off on Apple. **If bindless is turned back on it becomes a `useResource` call per texture/buffer per draw** — cap the slab or expect to lose more than the 0.5–1.5 ms bindless wins. Flag this for whoever lands `bindless-layout.md` |
| `Fence::maintain()` per submit | `metal/mod.rs:758,1286-1291` | Bevy submits all 23 command buffers in **one** `queue.submit`, so the pending list has one entry. No O(n²). Confirmed by reading `bevy_render`'s `RenderQueue::submit` path |
| `gpu_poll` 1 ms loop | `nvforever/src/gpu_poll.rs:38` | 0.44 ms/frame on its own thread, off the critical path. A 2 ms period is free but changes nothing measurable |
| LTO / codegen-units | `engine/Cargo.toml:48-51` (`[profile.release]` has only `debug = "line-tables-only"`) | not Metal, and **not proposed here** (full rebuild, invalidates every number and the shared build lane). For the record: `lto = "thin"` on a 2-core-busy CPU-bound app is usually 5–15 % and is the single largest CPU knob left; it belongs in its own experiment, with the Windows baselines re-taken |

---

## 10. How to measure, concretely

`bench.sh` does not exist in the tree yet. The repo's own harness already does everything
needed; a two-line wrapper around it is enough:

```sh
# bench.sh LABEL [extra env] -- one name per build/config, 5 runs each, A/B/A/B *outside*
EXE=${EXE:-target/profile/release/nvforever}
for i in 1 2 3 4 5; do
  python tools/profile/campaign.py run --exe "$EXE" --data "$DATA" \
      --only goodsprings-noon battle-50 --name "$LABEL-$i"
  python tools/profile/campaign.py report target/profile-campaign/"$LABEL-$i"
done
# then compare the report.md medians by hand (campaign.py has no --compare)
```

Rules that matter more than the wrapper:

1. **Vsync off.** 16.6 ms is the vsync interval, not the frame
   (`main.rs:1509`; `--log-frame-times` sets `AutoNoVsync`). Uncapped numbers are the only
   ones that can show a 0.3 ms change.
2. **Alternate A/B/A/B**, never A×5 then B×5: this box has thermal drift over a 60 s run.
   Report the median of the per-run means from campaign.py's `frame time:` line, and the
   per-span medians for the span you expect to move.
3. **Warm shader cache for both arms** (run each arm once, discard, then measure) — otherwise
   the first-run pipeline compiles dominate whatever you changed.
4. Per-change signals:
   - **#1 indirect validation**: `profile gpu:` compute dispatches, `encode_render_pass`
     median, and (Metal System Trace) compute-pass count.
   - **#2 mimalloc**: `sample` self samples under `_xzm_*` vs `mi_*`; frame-time median.
   - **#3 staging pool**: `sample` frames under `newBufferWithLength_options`, and
     `Queue::write_buffer` inclusive ms.
   - **#5 labels / #6 latency**: frame time must be flat (they are not throughput); confirm no
     regression and record latency/pacing.
5. Do not trust a win below ~0.3 ms from one run pair: `perf-hotpaths.md` §11 already shows
   ±0.2 ms run-to-run on this scene.

---

## 11. What I could not determine (UNKNOWN, marked)

- The number of indirect draws, render passes with indirect draws, and `queue.write_buffer`
  calls per frame **in the current build**. Both #1 and #3 are sized from the code path plus
  the historical ~400-write_buffer note in `vendor/README.md`; the current numbers would have
  to come from a counter or a trace. This is the main reason #1's estimate is a range.
- Actual GPU ms. Everything above is CPU-side; if the uncapped frame is GPU-bound, #1 and #7
  are the only ones that can help and #2/#3 are 0.
- Whether macOS's driver-side compiled-shader cache is warm on this machine (§6).
- Whether `setPreserveInvariance(false)` changes any picture: it is a one-line A/B, but only
  worth doing if a trace says the GPU is the wall.
