# Metal-backend portability audit — NVForever

Static read-only audit of `/private/var/folders/.../nvf` for things that will break, be slow,
or render subtly wrong on macOS / Apple Silicon (wgpu 30 → Metal) versus the Windows/Linux
Vulkan target the engine was written for.

**Nothing was built, run, or edited** (no cargo, no game launch). Every claim below is a
reading of the code; each row says whether it is **verified from code** or a **hypothesis**.

**State audited:** commit `1b75f5d` ("macOS/Apple Silicon: build and run on Metal")
*plus* the three uncommitted files in the working tree
(`engine/nvf-assets/src/nif_material.rs`, `engine/nvforever/src/dlss/mod.rs`,
`engine/nvforever/src/terrain.rs`). That matters a lot for risk **R2** below — the
working tree is **not** the build the screenshots of record came from.

Line numbers are from the working tree; where the uncommitted diff shifts them I say so.

---

## 0. Bottom line

* The **texture-format** side is in good shape: every DDS layout the base game ships maps to
  a Metal-supported wgpu format, and BC is genuinely on for macOS in this wgpu-hal
  (`format_bc = os_type == Macos`). No silent sRGB/BC downgrade found.
* The classic "renders but subtly wrong" traps (**y-flip, NDC depth range, front-face
  winding, bottom-left UVs**) are **not** present — wgpu normalises all four, and every
  CPU-side NDC↔UV conversion in the engine uses the wgpu top-left convention. Verified
  positively; see §2.
* The real damage is in the **plumbing around** the renderer: the **memory budget has no
  data source on macOS**, so the asset caches never scale and never get pressed — exactly on
  the platform where the "the RAM check covers the integrated GPU" argument is the only
  guard. That is the top item.
* Second: the **uncommitted bindless change flips a runtime decision** the port deliberately
  took (bindless off on Apple). The mechanism checks out and is the correct root fix, but it
  leaves the `BINDLESS` shader path live on Metal for the first time — and the captures of
  record were taken from the *other* configuration.
* Everything else is cosmetic or measurement plumbing (perf-overlay rows, native crash
  handler, report dialogs).

---

## 1. Risk table (ranked)

Severity scale: **breaks** > **wrong picture** > **slow** > **cosmetic**.
"Verified" = the code as written produces this; "hypothesis" = plausible consequence I could
not confirm without running.

| # | Severity | What | Where | Conf. | Fix |
|---|---|---|---|---|---|
| **R1** | slow → **breaks** (long play) | Memory budget has **no source at all** on macOS: RAM from `/proc/meminfo`, GPU from `VK_EXT_memory_budget`/amdgpu sysfs, and Apple Silicon is reported `IntegratedGpu` so `read_vram` bails before either. Result: `limits_for(None, None)` = full keep limits (300 s / 2048 entries per cache) and the pressure check can **never** fire (`pressed()` on an empty slice = `false`). Unified memory means GPU residency *is* system RAM, unbounded. | `memory_budget.rs:183-186` (`read_ram`), `:189-196`, `:249-264` + `:250-252` (integrated bail), `:386-388`, `:107-112`, `:434-475`; defaults `nvf-assets/src/release.rs:30,33` | **verified** (incl. `device_type` = IntegratedGpu from `wgpu-hal/src/metal/adapter.rs:1597-1603`, `has_unified_memory`) | macOS: `sysctl hw.memsize` + `host_statistics64`/`vm_stat` for RAM; a GPU budget from `MTLDevice.recommendedMaxWorkingSetSize` (via `as_hal::<Metal>()`) or simply "RAM in use is the GPU in use". |
| **R2** | wrong picture / slow (conditional) | Working tree **re-enables bindless on Apple** with `limit(64)` instead of disabling `TEXTURE_BINDING_ARRAY`/`BUFFER_BINDING_ARRAY` at device creation. Mechanism (verified): the `AsBindGroup` derive gates bindless on `max_binding_array_sampler_elements_per_shader_stage >= #textures × limit`; Metal's cap is 1024, `StandardMaterial` (6 textures) resolves to `AUTO_BINDLESS_SLAB_RESOURCE_LIMIT = 64` on macOS → 384 ✓, while the two engine materials at `limit(512)` were 1536/6656 ✗ → *extension non-bindless, base bindless*, which wgpu-core rejects (`ContainsBothBindingArrayAndUniformBuffer`). Pinning both to 64 makes the whole thing bindless and consistent. The residual hazards: (a) the shared sampler/texture arrays are deduplicated base-first, so **base and every extension must keep the same slab limit** — a future extension with a larger limit binds past the array end and fails at bind-group creation; (b) the `BINDLESS` shader path is now live on Metal for the first time and the screenshots of record came from the bindless-off build; (c) 64-slot slabs batch less than the 512 measured on Windows. | `nvf-assets/src/nif_material.rs:406-414`, `nvforever/src/terrain.rs:175-183`, `nvforever/src/dlss/mod.rs:1032-1055` (stale doc comment), `vendor/wgpu-hal/src/metal/adapter.rs:864-879` (1024), `vendor/bevy_render/src/render_resource/bindless.rs:25-32` (64 on macOS), `vendor/bevy_render/src/combined_bind_group.rs:105-120` (dedup, base wins), `bevy_render_macros-0.20.1/src/as_bind_group.rs:989-999` (the gate) | verified code / **hypothesis** on visual result | Keep it; capture + diff against HEAD, fix the `render_plugin()` doc, and add a comment/assert that the extension limit must equal the base's `AUTO` (64 on Apple). |
| **R3** | slow / breaks (low likelihood) | `Backends::all()` on macOS. wgpu's Vulkan backend is compiled in; if a MoltenVK ICD is installed (Homebrew, Steam, a DCC app) wgpu can enumerate and pick it — then FSR/frame-gen flip from "unavailable" to "available" (`backend == Vulkan`) and the whole SPIR-V path runs on MoltenVK. | `vendor/bevy_render/src/settings.rs:70-90` (`Backends::all()`), `upscaler.rs:561-564` (`vulkan_in_backends`) | **hypothesis** (depends on the machine) | Pin `Backends::METAL` (or set `WGPU_BACKEND=metal`) for Apple builds. One line in `dlss::render_plugin()`. |
| **R4** | wrong picture (if it fails) | `depth_equal()` puts **every opaque NIF shape** on `depth_compare: Equal, depth_write: false` against the depth prepass (the main world camera always has `DepthPrepass`, and FSR/DLSS views add motion-vector prepasses). This is a bit-exactness bet on interpolated `f32` depth between two passes; it holds on their Vulkan box, but any per-backend difference in depth interpolation/rasterisation turns it into speckled see-through holes. | `nvf-assets/src/nif_material.rs:371-390`, `main.rs:2157-2158`, `graphics.rs:811-840`, `nvf-assets/src/nif_material.rs:295-317` (`prepass_coverage`) | **hypothesis** (needs an A/B capture) | Canary: capture Goodsprings with and without `depth_equal` on Metal; if holes appear, gate the `Equal` path on Vulkan. |
| **R5** | cosmetic | Metal compiles MSL with **fast math on** (`MTLCompileOptions::new()`, `fastMathEnabled` defaults YES) — reassociation, approximate `pow/exp`, **denormals flushed to zero**. Vulkan/SPIR-V keeps strict IEEE. Lighting, bloom tails and dark emissive values will differ slightly from the Windows reference no matter what. | `vendor/wgpu-hal/src/metal/device.rs:1303-1310` (and `:272`) | **verified** (option never disabled) / effect cosmetic | Not fixable through wgpu 30's API; expect it, and do not chase pixel-exact parity with the Vulkan frames. |
| **R6** | cosmetic | Programmable **sample positions differ** from Vulkan. `coverage.wesl`'s `sample_mask()` picks sample indices in a fixed order assuming the D3D/Vulkan pattern; on Metal the 4×/8× positions are the D3D ones, so the soft-edge dither pattern (alpha-tested foliage edges, grass) shifts by a pixel-scale pattern. | `nvf-assets/src/coverage.wesl:21-35`; used by `nif_prepass.wesl:96`, `fade_prepass.wesl:33` | **verified** that the pattern is hard-coded; **hypothesis** on visibility | Accept, or index samples by `sample_index` positions if bit-comparable AA matters. |
| **R7** | cosmetic | `with_scale_factor_override(1.0)`: on a Retina display the window is created in *points* but the drawable is configured at 1× `physical_width`, so the compositor upscales 2× (soft windowed picture). Screenshots/F12 are still exactly `--size` px, so the record is fine. Also `--window borderless` sizes from `Monitor::physical_size`, which on macOS is the display mode in points. | `nvforever/src/main.rs:1489`; `window_mode.rs:105-121,240-250` | **verified** code / **hypothesis** on the visual result | For playable full-screen on Retina, add an opt-in 2× drawable (breaks screenshot parity — keep it off by default). |
| **R8** | cosmetic | Perf-overlay usage rows are **dead** on macOS: the sampler thread is only spawned on Windows and Linux, so CPU/GPU/RAM rows read "not available" forever; `process_cpu_secs()` is `None` off Windows so the "cores" row and per-frame CPU accounting are gone; the VRAM/RAM rows also starve from R1. | `perf_overlay/usage.rs:246-265` (`start`), `perf_overlay/mod.rs:51-54`, `profile.rs:1076-1079` | **verified** | macOS arm using `host_statistics64` / `task_info` / `MTLDevice.currentAllocatedSize`. |
| **R9** | cosmetic | No **native (signal) crash capture** on macOS: `native_crash_unix.rs` is `#[cfg(target_os = "linux")]`, `native_crash.rs`'s handler is `#[cfg(windows)]`. A Metal/driver fault leaves no crash line and no dump. Report dialogs and HTTP upload are also compiled out off Windows (reports are silently never sent). | `main.rs:30-31`, `native_crash_unix.rs:1`, `crash.rs:259`, `reports/mod.rs:300-317`, `reports/upload.rs:323-383` | **verified** | Port the `sigaction` handler (it is already nearly portable: `libc` + `SA_SIGINFO`); or accept for now but say so in the log. |
| **R10** | cosmetic | `blit_warm` warns 12 blit pipelines including `Rgba8UnormSrgb`/`Bgra8Unorm`/`R32Float` "as the window's format" — but on Metal the window surface format is **`Bgra8UnormSrgb`** (`wgpu-hal` metal surface formats are BGRA8/BGRA8sRGB/RGBA16F/RGB10A2 only). Extra startup compiles; the comment is wrong. | `blit_warm.rs:18-23,30-49`; `vendor/wgpu-hal/src/metal/adapter.rs:433-440`; `vendor/bevy_render/src/view/window/mod.rs:652-673` | **verified** | Trim the list (or leave; cost is milliseconds). |
| **R11** | cosmetic / diagnostic | `NVF_SWAPCHAIN_LATENCY=n` is passed straight to `desired_maximum_frame_latency`; Metal's `CAMetalLayer` supports only `1..=2`, so `n ≥ 3` makes `Surface::configure` fail instead of clamping. | `main.rs:1497`, `vendor/wgpu-hal/src/metal/adapter.rs:449-462` | **verified** code path | Clamp to the surface's `maximum_frame_latency`. |
| **R12** | cosmetic (all backends) | DDS formats the reader refuses: **DX10 header**, `DXT2`/`DXT4`, `BC4U`/`BC4S`, `BC5U` fourcc alias, alpha-only `A8` — each texture fails to load (logged, stand-in/material missing). Cube maps (6 files in the base game) are refused outright, so any NIF env-map slot is always empty. | `crates/fnv-dds/src/lib.rs:123-157` (enum), `:703` (BC5U), `:704-706` (DX10); `nvf-assets/src/texture.rs:238-240` (cubemaps) | **verified** | Not Metal-specific; note it so modded installs aren't blamed on the port. |
| **R13** | cosmetic / slow | `bc_supported` defaults to **true** when `CompressedImageFormatSupport` is not yet in the world (`is_none_or`). Safe here (macOS always advertises BC), but on any backend without BC this would upload BC and die at validation instead of falling back. | `texture.rs:120,128`, `model.rs:1352`, `lod.rs:1060`, `interface.rs:377-380` | **verified** code | Default to `false` and treat "unknown" as "wait". |
| **R14** | slow | Latent traps that are only *latently* wrong: (a) `PASSTHROUGH_SHADERS` **is** advertised by Metal (`adapter.rs:1191`), so any future code that gates on the feature instead of `backend == Vulkan` takes the SPIR-V route — wgpu-core then returns `NotCompiledForBackend` on Metal (`wgpu-core/src/device/resource.rs:2537-2552`), and wgpu-hal's own metal `SpirV` arm is `unreachable!()` (`metal/device.rs:1323`). (b) `Anisotropic` off still means **8×** on every DDS texture (`set_anisotropy(if on {16} else {8})`), while the `ImagePlugin` default is 1× — inconsistent, all platforms. (c) LOD bake thread priority is only lowered on Windows. | `fsr.rs:137-150`, `frame_gen.rs:302-330` (both correctly also check the backend), `nvf-assets/src/texture.rs:195-214`, `graphics.rs:473`, `settings.rs:1036`, `lodgen.rs:640-650` | verified code / cosmetic impact | Keep the "backend == Vulkan *and* feature" pattern in all new code. |

---

## 2. Verified *not* broken (so nobody re-opens these)

These are the things the task calls out as classic; I checked each and they are correct as
written. **All verified from code.**

1. **NDC depth range.** wgpu's API is 0..1 on every backend; `wgpu-hal` Vulkan passes
   `min_depth/max_depth` straight through (`vendor/wgpu-hal/src/vulkan/command.rs:1023-1033`)
   and Metal is natively 0..1. The engine's reverse-Z assumptions are therefore
   backend-neutral: `CompareFunction::GreaterEqual` everywhere, `FIRST_PERSON_DEPTH_SHARE =
   1/64` squeezed into `[1-share, 1]` near the near plane
   (`nif_material.rs:233-250`, `nif_prepass.wesl:26-32`), and the sky's hand-rolled depth
   remap (`sky.rs:1508-1523`).
2. **Y-flip.** wgpu's texture origin is top-left for all backends (`frag_coord`, `uv`,
   `copy_texture_to_buffer` order). Vulkan is normalised with a negative viewport height
   (`vulkan/command.rs:1023-1033`), Metal natively. Every CPU-side NDC↔UV conversion in the
   engine uses top-left (`ui_attach.rs:129-133`, `shafts.rs:108-115`,
   `roulette_view.rs:402-403`, `poker_view.rs:568`, `imagespace_blur.wesl:182`). **No
   per-backend flip anywhere** — correct as is.
3. **Front-face winding.** `FrontFace` maps identically in both backends
   (`metal/device.rs:1778`, `vulkan/conv.rs:860-865`) and Vulkan's Y flip makes the
   framebuffer orientation match Metal's, so `cull_mode` + `invert_culling`
   (`reflection.rs:127`, `pbr_material.rs:1603-1617`) need no per-platform work.
4. **BC textures are on.** `format_bc = os_type == Macos || supportsBCTextureCompression`
   (`wgpu-hal/src/metal/adapter.rs:775-778`) → `Features::TEXTURE_COMPRESSION_BC`
   (`:1226`) → Bevy's `WgpuSettingsPriority::Functionality` takes *all* adapter features
   (`vendor/bevy_render/src/renderer/mod.rs:327-338`) → `CompressedImageFormats::BC`
   (`bevy_image` `from_features`) → the engine's `bc_supported` is **true**. Every
   `Bc1Rgba/Bc2Rgba/Bc3Rgba` (± sRGB) and `Bc5RgUnorm/Bc5RgSnorm` in
   `nvf-assets/src/texture.rs:261-301` maps to a valid `MTLPixelFormat` (`adapter.rs:1676-1689`).
   The CPU fallbacks (non-multiple-of-4 block textures, BC5 normal maps) are unaffected by
   the backend.
5. **DDS → wgpu → Metal, every base-game layout** (`dds.md §2`):

   | DDS | wgpu | Metal | Verdict |
   |---|---|---|---|
   | DXT1 / DXT3 / DXT5 (`Bc1/Bc2/Bc3Rgba[Unorm]Srgb?`) | `Bc1RgbaUnorm(Srgb)`, `Bc2…`, `Bc3…` | `BC1_RGBA(_sRGB)`, `BC2_…`, `BC3_…` | OK |
   | `ATI2` / `BC5S` | `Bc5RgUnorm` / `Bc5RgSnorm` (Linear), CPU-expanded RGBA8 (Normal) | `BC5_RGUnorm` / `BC5_RGSnorm` | OK |
   | `A8R8G8B8`, `R8G8B8`, `A4R4G4B4` (and the mod-only X8R8G8B8/A8B8G8R8/…/A8L8) | `Rgba8UnormSrgb` / `Rgba8Unorm` | `RGBA8Unorm(_sRGB)` | OK (CPU swizzle, channel order verified against the masks) |
   | `DX10`, `DXT2/4`, `BC4`, `A8`-only, cubemaps | — | — | **refused** (R12) |

6. **No texture arrays, no cubemaps, no 3D textures, no compute read-write storage, no push
   constants, no occlusion queries, no MSAA > 8** anywhere outside the Vulkan-gated FSR/DLSS
   paths (`depth_or_array_layers: 1` throughout; `sky`/`water` use 2D only).
7. **8× MSAA is legal** (`supportsTextureSampleCount(8)`, `adapter.rs:652-661`) with
   `Rgba16Float` + `Depth32Float`, and `R32Float` is blendable on Metal via
   `FLOAT32_BLENDABLE` (`adapter.rs:1199`, `wgpu-types/src/texture/format.rs:1049-1056`) —
   relevant to `blit_warm`'s `R32Float + ALPHA_BLENDING` key.
8. **`DepthClipControl` is available on macOS** (`adapter.rs:607-611,759,1230`), so the
   `UNCLIPPED_DEPTH_ORTHO_EMULATION` paths in `tree.wesl`/`grass.wesl` are live, not silently
   disabled.
9. **FSR 3.1, frame generation, DLSS, the FidelityFX API library and Anti-Lag/Reflex are all
   correctly unavailable on Metal** and are *not* half-initialised:
   `fsr.rs:137-150` and `frame_gen.rs:302-330` require `backend == Vulkan` **and** the
   feature set; `ffx_api.rs:566-569,593-596` and the `anti_lag_apple.rs` /
   `nv_low_latency_apple.rs` stubs return errors; `platform_supports_dlss()` is
   `cfg!(windows) && …` (`upscaler.rs:479-481`); `DeferredSwapchain` (the swapchain takeover)
   is only inserted from the frame-gen path, which is off (`frame_gen.rs:488-510`).
   The camera therefore never gets `MainPassResolutionOverride`, so `upscaler/prep.rs` does
   no work at all on Metal. No SPIR-V is ever handed to Metal.
10. **Screenshots are channel- and orientation-correct**: the swapchain copy is
    `Bgra8UnormSrgb`, `reports/form.rs:405-425` unswizzles BGRA and Bevy's
    `save_to_disk`/`try_into_dynamic` handles it; no flip is needed or applied.

---

## 3. `cfg(windows)` / `cfg(not(windows))` inventory (task item 5)

Every gate in `engine/` (excluding `vendor/`) that lands on the "Linux" branch on macOS, and
whether that branch is right there.

| File:line | Gate | Branch taken on macOS | Verdict |
|---|---|---|---|
| `memory_budget.rs:183` | `not(windows)` | `/proc/meminfo` | **WRONG** — file does not exist → `None` → R1 |
| `memory_budget.rs:189` | `not(windows)` | `meminfo_ram` | dead code, harmless |
| `memory_budget.rs:268` | `not(windows)` | amdgpu sysfs `/sys/bus/pci/devices/…` | **WRONG** (dead) — unreachable on macOS anyway because of the integrated bail; logs a confusing "no VRAM figures" line |
| `memory_budget.rs:294,315,329,335,345,360,381` | `not(windows)` | `/proc/self/fdinfo`, `/sys/class/drm` | dead on macOS; harmless (all `Option`) |
| `memory_budget.rs:352` | `windows` | stub returning `why` | correct, but macOS uses the sysfs one instead |
| `memory_budget.rs:207/231` | `target_vendor="apple"` | `Err("Metal has no VK_EXT_memory_budget")` | correct (and the doc comment claiming a limits-based fallback is false — see R1) |
| `cpu_placement.rs:319` | `not(windows)` | "only done on Windows" no-op | **acceptable** (`None` pool threads, no affinity). Apple Silicon P/E cores make explicit placement less useful, but Bevy's task pool may still put render work on E-cores. |
| `handoff.rs:270` | `not(windows)` | no message box | acceptable |
| `profile.rs:1076` | `not(windows)` | `process_cpu_secs() → None` | **gap** (R8) |
| `crash.rs:421` | `not(windows)` | no dialog | acceptable |
| `crash.rs:259` | `target_os="linux"` | signal handler install | **gap on macOS** (R9) |
| `main.rs:30-31`, `native_crash_unix.rs:148,153` | `target_os="linux"` | module not compiled | **gap** (R9) |
| `native_crash.rs:54` | `windows` | `install()` only sets `DUMP_PATH`, no handler | **gap** (R9) |
| `perf_overlay/usage.rs:249,256,279,466`; `mod.rs:51,54` | `windows` / `target_os="linux"` | neither arm → no sampler thread | **gap** (R8). The nvml/drm_usage modules are Linux-only, correct. |
| `setup.rs:203` | `not(windows)` | error text instead of folder picker | acceptable |
| `reports/mod.rs:313`, `reports/upload.rs:218,369` | `not(windows)` | `ask()=false`, `still_running()=false`, HTTP no-ops | **acceptable by policy** — but note it means *no report is ever sent or offered* on macOS; say so in the docs |
| `dlss/*` (~30 sites), `dlss_download`, `dlss/preflight`, `dlss/download/*` | `windows` / `not(windows)` | DLSS unavailable | **correct** (`NotWindows`, files never touched) |
| `ffx_api.rs:396/461` | `windows`/`not(windows)` | `sys::load → NotThere` | correct |
| `frame_gen.rs:475` | `windows` | `presenters_released` absent | correct (frame gen off; only used by the Windows shutdown path) |
| `lodgen.rs:644` | `windows` | no thread-priority lowering | **minor**: bake threads run at normal priority (R14c) |
| `frame_telemetry/git_paths.rs:32` | `windows` | no git paths recorded | cosmetic |
| `main.rs:76-81` (cfg_attr path) | `target_vendor="apple"` | `anti_lag_apple.rs`, `nv_low_latency_apple.rs` | correct |
| `frame_pace.rs:485-505` | `target_vendor="apple"` | present modes not probed | correct and necessary (NSView / raw-window-metal traps off the main thread) — good catch already in the port |
| `frame_gen.rs:341/362`, `ffx_api.rs:34/544/566/593/600` | `target_vendor="apple"` | Vulkan-free stubs | correct |

**Nothing in `engine/` gates a *graphics* decision on `windows` vs `not(windows)`** except
the ones above; the graphics-specific gates are `target_vendor = "apple"` and are correct.

---

## 4. "Already wrong in the screenshots of record, but not visible yet"

Ordered by how likely I think it is to bite:

1. **The screenshots do not represent the current tree.** `1b75f5d` renders with bindless
   **disabled** on Apple (all materials plain); the working tree turns bindless on for
   `StandardMaterial` + `NifSurface` + `TerrainLayers` (R2). Same pictures in principle,
   different batching and a different shader path. Re-capture and diff before publishing any
   new screenshot set.
2. **Reduced residency pressure on a smaller Mac.** Goodsprings at 1280×800 on an M2 Pro is
   fine; a 16 GB Mac after a long tour (or a cell with many 2048² DDS) will keep up to
   2048 models + 2048 textures + BC5→RGBA8 normal maps per cache for 5 minutes with **no**
   pressure relief (R1). This will look like rising frame-time variance and eventually a
   jetsam kill — not a visual bug, so it will not show in any screenshot.
3. **Height fog / bloom / emissive tails may be a shade different** from the Vulkan frames
   because of Metal's fast-math and FTZ (R5). If you diff Metal vs Vulkan captures and see
   small differences in dark gradients, that is expected, not a bug in `fog.rs`.
4. **AA on cut-out edges** (foliage, grass, chain-link, hair) has a different dither pattern
   (R6) — visible only at 1:1 zoom, and it is "by design" undefined.
5. **Millimetre-scale z-fighting on decals** is the one thing I would watch: `DECAL_BIAS = 64`
   (`nif_material.rs:785`) is calibrated as "64 × 2⁻²³ of the depth value", the Vulkan
   reading of `r`. Metal/D3D define `r` from the *maximum z of the primitive*, so the same
   constant is applied but relative to a slightly different reference. If decals (bullet
   marks, grime cards, terrain layers) start shimmering at grazing angles at distance, raise
   `DECAL_BIAS` — this is hypothesis-level, cosmetic, and cheap to test.
6. **`ui_attach` / HUD element positioning** is fine (top-left, correct), but on a Retina
   display every 1-px UI line is being compositor-upscaled 2× (R7), so HUD text will look
   softer than the F12 screenshots suggest.

---

## 5. Notes / loose ends worth a ticket (not Metal-specific)

* `set_anisotropy(if anisotropic { 16 } else { 8 })` in `graphics.rs:473` and
  `settings.rs:1036` means "anisotropic off" still asks for **8×** on every DDS texture while
  the `ImagePlugin` default is 1× (`main.rs:1452`). Almost certainly meant to be `1`.
* `engine/vendor/README.md` should get the bindless decision recorded (it currently documents
  the *opposite* of the working tree), and `dlss/mod.rs:1032-1055`'s doc comment describing
  `disabled_features` is now wrong.
* `frame_pace::vsync_mode()` prefers `FifoRelaxed`, which Metal never offers
  (`adapter.rs:449-457`: only `Fifo` and `Immediate`), so on macOS every request lands on
  `Fifo` — correct behaviour, just worth knowing when comparing frame pacing.
* Metal advertises `Fifo`/`Immediate`, so `--log-frame-times` (`AutoNoVsync`) really does
  turn display sync off via `CAMetalLayer.setDisplaySyncEnabled(false)` — GPU-timing runs are
  meaningful on macOS.
* GPU timestamps: wgpu assumes `timestamp_period = 1.0` ns for Apple Silicon
  (`adapter.rs:100-104`) and `TIMESTAMP_QUERY(+INSIDE_ENCODERS)` is set when
  `MTLCounterSamplingPoint.AtBlitBoundary` is available (`:676-693,1204-1212`), so
  `profile gpu:` / frame telemetry timings should be usable, unlike the usage rows.
* FSR/frame-gen SPIR-V blobs are still `include_bytes!`-linked into the macOS binary and the
  FSR/FFX modules still compile; dead weight only.

---

## 6. Suggested verification (no builds needed from me)

1. Capture Goodsprings at 12:00 both from `1b75f5d` and from the working tree; pixel-diff.
   Expect near-identical; a visible diff = the bindless change (R2) is doing something.
2. For R4, temporarily drop the `depth_equal()` call and diff the frames: any change in
   opaque geometry (holes, speckle) means the `Equal` bet does not hold on Metal.
   For R6, look at foliage/grass edges at 1:1 against a Windows capture.
3. On a 16 GB Mac, play 10+ minutes across cells and watch RSS + `memory budget:` log lines:
   with R1 unfixed you will never see a "caches pressed" line.
4. `WGPU_BACKEND=metal` vs default with MoltenVK installed to confirm R3 (adapter print at
   startup already logs the backend: `renderer/mod.rs:317`).
