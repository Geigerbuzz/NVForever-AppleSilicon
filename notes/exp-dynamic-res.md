# Experiment: dynamic resolution (a Sodium-style frame-time governor) on M2 Pro / Metal

Repo (read-only): `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
Patch: `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/reports/patches/dynres.patch`
(`git apply` clean against `4a58f91`, 420 insertions, 14 deletions, 5 files; no build was run, per the rules.)

---

## 0. Bottom line, before the design

**The scaler is cheap to build and it works. It cannot reach 8.33 ms on this machine, and on the
120 Hz panel's grid it probably changes nothing visible at 1280x800.** Both statements come from
the measurements you gave me:

A least-squares fit of the three Goodsprings points is

```
t(ms) = 16.39 + 3.84 * megapixels        (residuals -0.32, +0.52, -0.19 ms)
```

so the resolution-independent floor outdoors is **~16.4 ms (61 fps)**, and fill is only
**3.8 ms of the 20.8 ms** at 1280x800 (19 %). Removing *all* of the pixels — S = 0 — still
leaves 16.4 ms. At 1920x1200 fill is 8.8 ms of 25.0 (35 %), which is where the lever is real.

And the panel quantises: 8.33 / 12.5 / 16.67 / 20.83 ms. 20.84 ms is already the 48 Hz step;
17.4 ms is *also* the 48 Hz step. To move 48 Hz → 60 Hz the frame must be **≤ 16.67 ms**, i.e. the
fill would have to drop below 0.3 ms at 1280x800. That is S ≈ 0.27, below any sane floor.

So: build it (it is ~400 lines because the engine already has the machinery), but expect
**≈3 ms less at 1280x800 and ≈6 ms less at 1920x1200**, i.e. 54–58 fps — and expect the *display* to stay at
48 Hz until the ~16 ms of non-pixel cost in `perf-hotpaths.md` (bind groups 5.4 ms, encoder
finish 6.0 ms, submit 0.9, pass encoding 2.0) is cut. §5 has the arithmetic, and §7 has a
zero-code 10-minute measurement that decides whether my ~16.4 ms floor is real or an artefact of
MSAA 4x being on in your baseline.

---

## 1. The cheapest viable design: reuse `upscaler::prep`, skip FSR entirely

The engine does not need a new "lower-resolution render target". It already has one, and the
temporal upscalers' *shared* preparation (not FSR's Vulkan parts) is exactly the hook.

**Draw the 3D at scale S in the top-left of Bevy's HDR main texture, then one fullscreen
triangle scales that rectangle up to the whole texture, before bloom/tonemapping.** That is
verbatim what `fsr_pass` does when it has no motion vectors:

```rust
// engine/nvforever/src/fsr.rs:544-556 — this *is* the dynamic-res pass
let Some((depth, motion)) = inputs else {
    prepared.history_valid.store(false, Ordering::Relaxed);
    common.fallback(device.wgpu_device(), ctx.command_encoder(), prepared, target);
    if let Some(depth) = prepass.and_then(|prepass| prepass.depth.as_ref()) {
        common.expand_depth(device.wgpu_device(), ctx.command_encoder(), prepared, &depth.texture.texture);
    }
    return;
};
```

`common.fallback(...)` is `upscaler::prep::Pipelines::fallback` (`upscaler/prep.rs:551`) drawing
`fsr_fallback.wgsl`'s `fragment`: a fullscreen triangle that maps each output pixel into the
render rectangle with a linear sampler, into `ViewTarget::post_process_write()`'s destination
(which also swaps the main textures). No FSR context, no Vulkan, no compute, no history, no
shader of our own.

### Exact hook points

| What | Where |
|---|---|
| Put the camera at scale S | `MainPassResolutionOverride(render_size)` — the component FSR/DLSS already use. Inserted by `upscaler::prep::prepare` at `upscaler/prep.rs:418`; our new backend reuses that whole system. |
| Which views it shrinks (Bevy side) | `bevy_camera-0.20.1/src/camera.rs:119` `Viewport::from_viewport_and_override`, called by `core_3d/main_opaque_pass_3d_node.rs:78`, `core_3d/main_transparent_pass_3d_node.rs:90`, `prepass/node.rs:201`, `deferred/node.rs:220`, `oit/resolve/node.rs:79` |
| Screen UVs in shaders | `bevy_render/src/view/mod.rs:1234-1248` writes `View::main_pass_viewport`; `bevy_pbr` shaders, `engine/nvforever/src/water.wesl:19-28,148-162` and `engine/nvf-assets/src/nif_material.wesl:96-108` already read it |
| The upscale pass's slot | `Core3dSystems::EarlyPostProcess`, before `bevy::post_process::bloom::bloom` and `crate::post::bright_pass_hdr` — the same slot `fsr_pass` takes (`fsr.rs:117-128`) |
| Ambient occlusion at render size | `ssao::ao_before_fsr` (`ssao.rs:355`), prepared by `prep::prepare` via `AmbientOcclusion::before_fsr` (`ssao.rs:88`); `ao_pass` (`ssao.rs:404`) then skips itself because `Has<PreparedUpscale>` |
| Depth for the passes after the upscale | `Pipelines::expand_depth` (`upscaler/prep.rs:541`) — the sun shafts read the depth at *display* size (`shafts.wesl:38` `textureDimensions(depth)`) |
| Mip bias / no jitter | `prep::prepare` (`upscaler/prep.rs:394-395`); the patch zeroes the jitter for this backend (see §3) |
| Pipeline warm-up (already there) | `blit_warm.rs` warms the 12 *final* blit keys; our pass reuses prep's `Pipelines`, which is made lazily on the first prepared view (`prep.rs:388`). First upscaled frame therefore compiles 5 small pipelines synchronously. |

### What was added (the whole feature)

* `UpscaleSettings::Dynamic(f32)` — a third backend case in the shared preparation
  (`upscaler/prep.rs:66-77`), `choice()` → `UpscalerChoice::Off`, `policy()` →
  `dyn_res::policy`.
* `dyn_res::policy` — `render_size(output, S)`, `jitter_phases: 1`, `mip_bias = log2(S)`.
  `None` at S = 1.0, so `prep::prepare` removes the override and the camera draws natively
  (`prep.rs:381-386`) — no "S = 1.0 but still upscaled" state exists.
* `dyn_res::dyn_pass` — the 12 lines quoted above.
* `dyn_res::govern` / `attach` — the controller (§3).
* Gates in `graphics::apply` — single-sampled, HDR, jitter/mip-bias components
  (`graphics.rs:720-745, 795-828`), which is precisely the FSR/DLSS camera recipe.

Zero new shaders, zero new bind-group layouts, zero new textures of its own, zero FSR code
touched. `fsr.rs`, `ffx_api.rs` and `wgpu-ffx` are untouched.

---

## 2. Does `MainPassResolutionOverride` give us this for free?

**Half of it — the important half — and it is already vendored/patched and proven by FSR.** What
it gives, for free, by simply inserting the component:

* the viewport on the main opaque, transmissive and transparent passes, the depth prepass, the
  deferred pass and OIT resolve;
* `View::main_pass_viewport` in the view uniform, so every bevy_pbr shader *and* NVForever's own
  `water.wesl` / `nif_material.wesl` compute correct screen UVs at the smaller size;
* the previous-view/jitter bookkeeping (`bevy_pbr/src/prepass/mod.rs:736, 806-812`);
* Bevy's atmosphere node (`bevy_pbr/src/atmosphere/node.rs:158`) and the transmission node
  (`bevy_pbr/src/transmission/node.rs:31,138,156`);
* the skybox triangle, because it is drawn *inside* `main_opaque_pass_3d`
  (`main_opaque_pass_3d_node.rs:101`) and is therefore clipped by the viewport.

What is also covered, because it is ordinary 3D in those passes: **the sky** (sky meshes with
`SkyMaterial`, `sky.rs:154`), **particles** (`Mesh3d` + `NifMaterial`, `particles.rs:725`),
**decals** (`ForwardDecal`, `decals.rs:377`), water, terrain, grass, trees, actor bodies.

**What it does not cover — and this is the part that would silently produce a broken frame:**

1. **The fill itself.** The final `upscaling` node blits the *whole* main texture to the
   swapchain (`bevy_core_pipeline/upscaling/node.rs`, `main_texture_view()` → out attachment).
   Bevy's own doc says it: *"Does not affect post processing"* (`bevy_camera/src/camera.rs:139`).
   Without our pass you get the 0.7×0.7 picture magnified from the top-left corner with garbage
   in the rest of the texture. This is the one thing that must be written (or borrowed:
   `Pipelines::fallback`).
2. **Post-processing.** Bloom, tonemapping (`core_3d/mod.rs:165`), the image space, eye
   adaptation, sun shafts, SSAO-after, FXAA/SMAA all read `ViewTarget` at the **window's** size.
   So the upscale must happen *before* them (`EarlyPostProcess`), and they all keep their
   full-resolution cost. That cost stays in the "fixed" term of §5.
3. **A display-sized depth buffer.** The prepass is drawn at the render size (good, that is a
   free win), but the sun shafts and `ssao::ao_pass` read depth at display size → `expand_depth`.
   (Water reads the depth *before* this, at render size, through `main_pass_viewport`, so it is
   already correct.)
4. **The shadow maps.** Shadow views are separate `ShadowView`s and carry no override: they keep
   their full cost. Part of the ~16 ms floor.
5. **Other cameras**: the water's mirror camera (`reflection.rs:103`, already at window/`SCALE`,
   ~0.5 ms when on), the scope lens (`scope_view.rs:279`), the Pip-Boy/terminal/table views, and
   frame generation's. None of them are touched (the patch attaches only to `With<FlyCam>`).
   Scaling the mirror camera too is the obvious follow-up if water is ever expensive.
6. **The UI/HUD.** Separate 2D pass into `out_texture` at the window's size
   (`bevy_core_pipeline`'s UI pass runs after the camera). **Untouched — text stays native**, which
   is the requirement. World-space text (terminals, signs, holotape labels, the Pip-Boy's screen)
   *is* 3D and *does* blur with S.
7. FSR's constraints are inherited from the shared `prepare`: `Msaa::Off`, `Rgba16Float` HDR
   view, no viewport offset (`upscaler/prep.rs:358`). The patch makes `graphics::apply` provide
   all three when the scaler is on.

**Could the FSR plumbing be reused without FSR's Vulkan bits?** Yes, and that is what I did — but
note precisely what was reusable: `upscaler/prep.rs` (shared) and `fsr_fallback.wgsl`, **not**
`fsr.rs`'s context, masks, history, `wgpu-ffx` dispatch or `ffx_api.rs`. Those are Vulkan/SPIR-V
and storage-texture bound (`fsr.rs:133-141` gates on `Backend::Vulkan`), and the vendored
`wgpu-ffx` port being "a wgpu port" does not change that: its shaders are audited SPIR-V and its
support check is explicitly Vulkan-only. There is no free Metal FSR here, and the experiment does
not need one.

---

## 3. The controller

Measured signal: `Time<Real>::delta_secs()` in `Update` — the same number `--log-frame-times`
prints as "ms mean", so the governor and the bench agree. Metal's timestamp queries return
nothing on this build (`perf-hotpaths.md` §5, `promotion.md`), so GPU time is not available; the
`perf_overlay::split` render/wait pair would be the better signal but only exists while that row
is on. Two consequences are handled: the governor does nothing under vsync (the frame time *is*
the display's), and it does nothing in menus/dialogue/loading.

From the patch (`engine/nvforever/src/dyn_res.rs`), exactly as written:

```rust
pub const LADDER: [f32; 11] = [0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0];
const WINDOW: f32 = 0.5;      // one decision every half second
const SETTLE: f32 = 0.2;      // after a change, this much is the change's own cost
const OVER: f32 = 1.05;       // dead band: hold between 0.92 and 1.05 of the target
const UNDER: f32 = 0.92;
const FAR_OVER: f32 = 2.0;    // twice the target: two steps in one window

pub(crate) fn step(index: usize, mean_ms: f32, target_ms: f32) -> Option<usize> {
    let next = if mean_ms > target_ms * OVER {
        index.saturating_sub(if mean_ms > target_ms * FAR_OVER { 2 } else { 1 })
    } else if mean_ms < target_ms * UNDER {
        (index + 1).min(LADDER.len() - 1)
    } else {
        index                                   // in the band: hold
    };
    (next != index).then_some(next)
}

fn govern(time: Res<Time<Real>>, pace: Res<FramePace>, mut res: ResMut<DynamicRes>,
          play_state: Option<Res<State<nvf_play::PlayState>>>,
          mut window: Local<(f32, f32, u32)>, mut said: Local<u8>) {
    if pace.sync == DisplaySync::Vsync {        // the display would choose for us
        warn_once(...); *window = (0.0, 0.0, 0);
        return;
    }
    let playing = play_state.as_ref().is_none_or(|s| *s.get() == nvf_play::PlayState::Playing);
    if !res.enabled || res.hold.is_some() || !playing { *window = (0.0, 0.0, 0); return; }

    let dt = time.delta_secs();
    window.0 += dt;                             // (elapsed, sum, frames)
    if window.0 > SETTLE { window.1 += dt; window.2 += 1; }
    if window.0 < WINDOW || window.2 == 0 { return; }

    let mean_ms = window.1 * 1e3 / window.2 as f32;
    *window = (0.0, 0.0, 0);
    let index = nearest(res.scale);
    match step(index, mean_ms, res.target_millis) {
        Some(next) => { res.scale = LADDER[next]; info!("dyn res: {:.2}, {mean_ms:.2} ms mean ..."); }
        None if index == 0 && mean_ms > res.target_millis * OVER => warn_once(
            "dyn res: at 0.50, ... the rest of this frame costs the same at every resolution"),
        None => {}
    }
}
```

That is 40 lines of decision logic. Properties: 5 % steps, asymmetric (one step up per window,
two down when far over, so a cell change converges in ≤ 2 windows and a settle does not
oscillate), a 0.92–1.05 dead band, a 200 ms settle after each change (the `PreparedUpscale`
reallocation and the first bind group are not the picture's cost), quantised scales only (so the
render size is stable and `prep`'s `Transition::Recreate` fires only when the ladder moves), and
freezing in menus (the Pip-Boy is drawn over an unchanged world; scaling to the menu's frame time
would drop the world's resolution every time the player opens it).

`--dyn-res-hold=S` bypasses the governor entirely, which is what the bench uses.

---

## 4. Patch plan

Apply: `git -C <repo> apply /private/.../reports/patches/dynres.patch` (checked with
`git apply --check`, and every file re-parses).

| File | Change |
|---|---|
| `engine/nvforever/src/dyn_res.rs` | **New**, 338 lines: `LADDER`, `DynamicRes` (resource), `DynamicResolution` (camera component), `DynResPlugin`, `render_size`, `policy`, `nearest`, `step`, `govern`, `attach`, `dyn_pass`, 4 unit tests. |
| `engine/nvforever/src/main.rs:82` | `mod dyn_res;` |
| `engine/nvforever/src/main.rs:515-527` | `--dyn-res[=MS]` (`require_equals`, default 8.33) and `--dyn-res-hold=SCALE`. |
| `engine/nvforever/src/main.rs:1531` | `.add_plugins(dyn_res::DynResPlugin(dyn_res::DynamicRes::from_args(&args)))` |
| `engine/nvforever/src/graphics.rs:720` | `apply` made `pub(crate)`; takes `Option<Res<DynamicRes>>`. |
| `engine/nvforever/src/graphics.rs:741-745, 771-772` | `dynamic = !temporal && enabled && scale < 1.0`; `want_msaa` off; a `Local<Option<bool>>` so a change of the scaler re-applies the camera even though it is not a `Graphics` row. |
| `engine/nvforever/src/graphics.rs:795, 814-828` | `Hdr` when dynamic; TAA suppressed; `TemporalJitter::default() + MipBias(-1.0)` inserted (the components `prep::prepare` requires). |
| `engine/nvforever/src/upscaler/prep.rs:71` | `UpscaleSettings::Dynamic(f32)`, `choice() → Off`. |
| `engine/nvforever/src/upscaler/prep.rs:171` | `policy()` arm → `crate::dyn_res::policy`. |
| `engine/nvforever/src/upscaler/prep.rs:196-224` | `extract` reads `Option<&DynamicResolution>`; a temporal upscaler always wins. |
| `engine/nvforever/src/upscaler/prep.rs:363, 393-398` | the "unsuitable view" warning names "dynamic resolution"; the jitter is held at zero for this backend. |
| `engine/nvforever/src/settings.rs:971, 1076-1095` | one `Setting` row ("Dynamic resolution", Graphics group; persisted by key automatically through `nvf_play::settings`), dimmed while a temporal upscaler is active. |

Not in the patch, and worth doing next: warm `prep::Pipelines` at `RenderStartup` the way
`blit_warm.rs` warms the blit keys (the first upscaled frame otherwise compiles 5 small pipelines
inside `prepare`); and let `PreparedUpscale` skip its two depth textures for this backend (they
are allocated at every ladder step and never read — ~4 MB churn per 0.5 s at 1280x800).

---

## 5. Expected win, and the 8.33 ms question

Model A is the least-squares fit of your three Goodsprings numbers: `t = 16.39 + 3.84·MP`.
Model B is the brief's `t = 14.5 + 4.5·MP`. `+0.15 ms` is the added fullscreen upscale at the
window's size (one Rgba16Float read + write at 1280x800 on an M2 Pro; post-processing is
unchanged and still full-res).

| size (Mpx) | S = 1.0 | S = 0.7 | S = 0.5 | panel step at S = 0.5 |
|---|---|---|---|---|
| 640x400 (0.26) | 17.4 / 15.7 | 17.0 / 15.2 | 16.8 / 14.9 | 48 / **60** Hz |
| **1280x800 (1.02)** | **20.3 / 19.1** | **18.5 / 16.9** | **17.5 / 15.8** | **48 / 60 Hz** |
| 1920x1200 (2.30) | 25.2 / 24.9 | 20.9 / 19.7 | 18.8 / 17.2 | 48 / 48 Hz |

(measured at S = 1: 20.84 and 25.04; the fit is 0.5 ms optimistic there.)

So:

* **1280x800: 20.8 → 17.4–18.3 ms (54–57 fps) at S = 0.5–0.7.** A real 13–16 % cut, and it is the
  *only* remaining per-pixel lever. On the panel's grid that is 48 Hz → 48 Hz.
* **1920x1200: 25.0 → 18.6–20.7 ms (48–54 fps).** Here it is a genuine 17–26 % win, and it is
  worth having on its own; but 16.67 ms is still out of reach even at S = 0.5, because the floor
  plus the remaining fill (16.4 + 2.2) exceeds it.
* **8.33 ms: no.** At S → 0 the frame would still be 16.4 ms (Model A) or 14.5 ms (Model B).
  Dynamic resolution removes fill, never the floor, and 8.33 ms of 20.84 is below the floor.
  Reaching 8.33 ms requires the ~14–16 ms that is *not* per-pixel — the render thread's per-view,
  per-phase, per-encoder work in `perf-hotpaths.md` §0 (bind groups 5.4 ms, `Encoder::finish`
  6.0 ms, submit 0.9 ms, pass encoding 2.0 ms) — to fall by two thirds. That is a different
  experiment, and it is the one that matters for this display.
* **The 60 s drift (20.85 → 25.60 ms)** is +4.75 ms at a fixed size. The total fill at 1280x800
  is only ~3.9 ms, so *at best* the scaler can hide 80 % of a fill-shaped drift and none of a
  CPU- or thermal-shaped one. §7 has the run that tells you which it is; do not expect the
  governor to fix the drift, expect it to convert it into resolution loss until it hits 0.5 and
  then to lose anyway.

One confound to state plainly: the baseline was almost certainly taken with `--msaa 4` (the
default), and the scaler **requires** `Msaa::Off` (`prep.rs:358`, and `Pipelines::fallback`
samples the single-sampled main texture). So the measured delta mixes "fewer pixels" with "no
4× multisampling". That usually *helps* (4× Rgba16Float colour + depth traffic disappears), which
is why I call these numbers conservative — but it also means the first thing to measure is the
MSAA-free baseline, not the scaler (§7, step 0).

---

## 6. Risks, and how it is gated

| Risk | Reality here |
|---|---|
| **HUD/text blur** | None for the interface: Bevy's UI pass renders into `out_texture` at the window's size and the scaler never touches it. World-space text (terminal screens, signs, holotape labels, the Pip-Boy's screen on the model) *does* soften at S < 0.8; that is the visible cost of the feature. |
| **Jitter / resolution popping** | Dead band (0.92–1.05), 5 % steps, one decision per 0.5 s, 200 ms settle after a change, and no jitter at all (this backend zeroes `TemporalJitter`; a single unresolved phase would only blur — `wgpu_ffx::get_jitter_offset(frame, 1)` is `(0, -1/6)`, not zero, which is why `jitter_phases` alone was not enough). The ladder is fixed, so the render size does not drift by a pixel. |
| **TAA / temporal ghosting** | Impossible by construction: TAA is suppressed while the scaler is on (`graphics.rs:814-818`), and FSR/DLSS always win over the scaler (`prep::extract`), so the two never share a camera. FXAA/SMAA remain available and are a good companion at S < 1 (they run after the upscale). |
| **Screenshot / parity path** | Gated off: `DynamicRes::from_args` disables it in `--screenshot`, `--frame-json` and `--timelapse` runs, so every picture check keeps comparing the native picture byte-for-byte. `NVF_DYN_RES_PICTURES=1` overrides that for eyeballing one. |
| **Msaa silence** | Turning the feature on forces `Msaa::Off`; turning it off restores `--msaa`. The settings page's Anti-aliasing row still reads the stored `--msaa` (it shows `MsaaSetting`, not the camera), so document that the two interact. |
| **Vsync** | Under vsync the frame time is the display's, so the governor refuses to run and says so once. Play needs vsync off or variable refresh — which is also what `--log-frame-times` implies (bench runs are fine). |
| **First-frame hitch** | `Pipelines::new` compiles 5 small pipelines synchronously on the first upscaled frame, and `PreparedUpscale` allocates 2 depth textures at each ladder step. Both are bounded (tens of ms once, then ~1 ms per step); warm the pipelines to remove the first. |
| **Memory** | 2 depth textures per prepared view (render + display size), reallocated per step; the colour targets already exist (Bevy keeps `main_texture_a/b`). Nothing else. |
| **Default** | Off. `--dyn-res` / `--dyn-res-hold` and one settings row; `--log-frame-times` and every pictured run behave exactly as before when the flag is absent. |

---

## 7. Verification

The scripts already exist at `~/Games/NVForever-native/`: `bench.sh` (wall frame time, mean of
the last two 5 s windows, no vsync) and `bench2.sh` (CPU ms/frame and cores, which separates
"work" from "the display held it"). `--log-frame-times` sets `PresentMode::AutoNoVsync` and
`DisplaySync::Off`, so the governor is live in these runs.

**Step 0 — decide whether the lever can matter at all (no code, ~2 minutes).**

```
./bench.sh "gs 640x400 msaa4" --size 640x400
./bench.sh "gs 640x400 msaa1" --size 640x400 --msaa 1
./bench.sh "gs 1280 msaa1"    --size 1280x800 --msaa 1
```

Pass condition for continuing: `msaa1` at 640x400 lands near Model B's floor (≈ 14.5 ms). If it
lands near 16.5–17 ms, the non-pixel cost alone already misses the 60 Hz step and the scaler can
never change what the panel shows — in that case land it as an option for high resolutions and
spend the effort on `perf-hotpaths.md`'s bind groups instead. Whatever it reads, use
`--msaa 1` as the S = 1.0 baseline from here on, so the scaler's delta is only resolution.

**Step 1 — the scaler, scale by scale (each ~40 s).**

```
./bench.sh "gs 1280 base msaa1"  --size 1280x800 --msaa 1
./bench.sh "gs 1280 dyn 0.85"    --size 1280x800 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.85
./bench.sh "gs 1280 dyn 0.70"    --size 1280x800 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.70
./bench.sh "gs 1280 dyn 0.50"    --size 1280x800 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.50
./bench.sh "gs 1920 dyn 0.70"    --size 1920x1200 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.70
./bench.sh "gs 1920 dyn 0.50"    --size 1920x1200 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.50
./bench.sh "gs 1280 dyn auto"    --size 1280x800 --msaa 1 --dyn-res=8.33
```

Pass = `errors=0`, and the frame time falls along the predicted curve:

```
gs 1280 base msaa1    ~18.5-20.8 ms
gs 1280 dyn 0.85      ~17.8-19.2 ms  (1088x680: one 5 % step is worth ~1.0 ms here)
gs 1280 dyn 0.70      ~16.9-18.5 ms
gs 1280 dyn 0.50      ~15.8-17.5 ms
gs 1920 dyn 0.50      ~17.2-18.8 ms
gs 1280 dyn auto      ~17.5 ms + the log lines below
```

The log of an auto run must contain, once the ladder stops moving:

```
dyn res: 0.50, 17.98 ms mean against a 8.33 ms target
dyn res: at 0.50, 17.98 ms against a 8.33 ms target: the rest of this frame costs the
same at every resolution (CPU work per view and per pass), so it has to come from elsewhere
graphics: multisampling off
```

and the run must **not** contain `dynamic resolution: vsync hands every frame the display's
time` (that would mean the bench was not in the measuring present mode) nor
`requires a single-sampled HDR view` (that would mean the `graphics::apply` gate broke).

**Step 2 — is the win pixels or work? (the one that decides whether to keep it.)**

```
./bench2.sh "gs 1280 base"     --size 1280x800 --msaa 1
./bench2.sh "gs 1280 dyn 0.50" --size 1280x800 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.50
```

Pass = **`cpu ms/frame` unchanged within ±0.3 ms** while `wall` drops by the predicted amount. If
`cpu ms/frame` also drops, something CPU-side scales with the viewport (then say so — it is a
bigger win than advertised). If `wall` does not drop while `cpu` is flat, the GPU is not the
bottleneck in that run and the numbers above are wrong; re-measure at 1920x1200, where fill is 35 %.

**Step 3 — the 60 s drift (call the binary directly: `bench.sh` already passes `--run-seconds 18`
and clap will not take it twice).**

```
NVF_TEST_RUN_UNFOCUSED=1 ~/Games/NVForever-native/nvforever \
  --data "$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data" \
  --esm-schema ~/Games/NVForever-native/schemas/fnv --nif-schema ~/Games/NVForever-native/schemas/nif \
  --explore --no-sound --no-voice --no-music --msaa 1 \
  --size 1280x800 --run-seconds 60 --log-frame-times 5 \
  --dyn-res=16.6
```

Pass = the frame-time means stay flat for 60 s — ≈ 17.5 ms if the governor bottoms out at
0.50, less if the floor is lower — while the log shows the scale settling and then holding. If
the means still climb, compare the size of the climb with the S = 0.5 run: a drift that survives
a 4× pixel cut is not fill, and the scaler cannot hide it.

**Step 4 — the picture.**

```
# native reference (dyn-res is off in pictured runs anyway)
NVF_TEST_RUN_UNFOCUSED=1 ./nvforever ... --screenshot /tmp/native.png --msaa 1 --run-seconds 6
# the same view upscaled from 0.6
NVF_DYN_RES_PICTURES=1 NVF_TEST_RUN_UNFOCUSED=1 ./nvforever ... --screenshot /tmp/dyn.png \
  --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.6 --run-seconds 6
```

Pass = the interface (the developer overlay text, which is UI) is pixel-identical, the world is
softer but not shimmering, and `/tmp/native.png` from a run *with* `--dyn-res=8.33` but without
`NVF_DYN_RES_PICTURES` is byte-identical to `/tmp/native.png` from a run without the flag (that is
the gate in §6).

**What a failure looks like, and what it means**

| Symptom | Cause |
|---|---|
| The picture is the top-left quarter stretched (or clear colour in 3/4) | `dyn_pass` did not run — `PreparedUpscale` missing (Msaa/HDR/offset gate at `prep.rs:358`) or `UpscaleRenderer` empty |
| The frame time does not move with S | fill is not the bottleneck in that scene (see step 2), or the pass is drawing but the main pass is not clipped (no override → check `MainPassResolutionOverride` is on the extracted camera) |
| Sun shafts / AO are wrong | `expand_depth` did not run, or the AO gate (`Has<PreparedUpscale>`) is not seeing the prepared view |
| The world shifts by a fraction of a pixel each frame | the jitter was not zeroed (`prep.rs:408-418`) |
| `settings:` note over budget at start-up | the new row's note (it is 178 characters, no switches; `NOTE_BUDGET` is 200) |

---

## What I could not do (and what is most likely to need a touch-up)

No `cargo build/check/test` and no game launch were run, per the rules. The patch was verified
with `git apply --check` against `4a58f91` and each touched file parses with `rustc
--emit=metadata` (only unresolved-crate errors, as expected for a single-file parse). The four
places a compiler could still complain, all checked by reading their definitions:

1. `Policy`'s fields and `PreparedUpscale`'s are `pub(crate)` (`prep.rs:154-158, 279-292`) ✔
2. `ViewPrepassTextures::depth` is read the same way `fsr.rs:544-556` reads it ✔
3. `nvf_play::settings::set_disabled_status` takes `|&World| -> Option<&'static str>` — copied
   verbatim from `settings.rs:933` ✔
4. clap: `num_args = 0..=1` + `default_missing_value` + `require_equals` on `Option<f32>` mirrors
   `--fsr` (`main.rs:354-355`), which is the same shape on an enum ✔
