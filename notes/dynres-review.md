# Review: `dynres.patch` (dynamic resolution)

Repo (read-only, HEAD `cf8aa73`, tag `rollback-port-ok`): `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
Patch reviewed: `reports/patches/dynres.patch` (`git apply --check` clean against `cf8aa73` and `4a58f91`; 420 +, 14 −, 5 files).
Corrected patch: `reports/patches/dynres-v2.patch` (523 +, 15 −, **7** files; applies clean to `cf8aa73`).

No build, compile, test or launch was run, per the rules. Every finding below is from reading the code; line numbers are the base files (the `+`/`-` numbers of the patch where a file does not exist yet).

**Verdict: do not build the original. It does not compile, and the pictured-run gate it advertises does not hold.**

---

## Summary

| # | Question | Verdict |
|---|---|---|
| — | Does it compile? | **BUG (blocker)** — `dlss/mod.rs:913` match becomes non-exhaustive (`UpscaleSettings::Dynamic`). |
| 1 | HUD native, post/tonemap at the right size? | **PASS** (with one caveat: the pass must run, or you get the quarter picture). |
| 2 | The other cameras (reflection, shadows, arms, Pip-Boy/screens)? | **PASS**, one **BUG** in the `attach` filter (a camera FSR draws can get the component; harmless only because `extract` prefers FSR). |
| 3 | Frame pacing/vsync, screenshots, `--size`? | **BUG** ×3: the pictured-run gate is overridden by the stored INI; the vsync warning fires in *every* run; a frame-rate cap is treated as work. `--size`/handoff: PASS. |
| 4 | `Msaa::Off` forced; does anything break? | **BUG** (oscillation at the ladder's top: MSAA 4×↔Off + main-texture swap on every crossing). No pipeline breaks. TAA silently off (documented); cut-outs lose soft edges (not documented). |
| 5 | Shader-side requirement? | **PASS** — `fsr_fallback.wgsl` is self-sufficient (uniform + linear sampler already bound), `TEXTURE_BINDING` is in the default main-texture usages. One 1-texel alpha nit. |
| 6 | Lifetime/state (scale change, resize, cell load, settings toggle)? | **BUG** ×2: no ordering against `graphics::apply` (one native frame + a spurious warning per fresh prepare); a single stall frame takes two ladder steps. Resize/cell-load/settings otherwise fine. |
| 7 | Fail safe (off by default, off in pictured/parity runs)? | **BUG** — off by default PASS; off in pictured runs **FAILS** when the settings INI has the row on. |

---

## 0. Blocker: it does not compile

`engine/nvforever/src/dlss/mod.rs:912-916`

```rust
let dlss_view = views.iter().find_map(|(view, prepared)| match prepared.camera.settings {
    UpscaleSettings::Dlss(quality) => Some((view, quality)),
    UpscaleSettings::Fsr(_) => None,          // <-- exhaustive over the old two variants
});
```

Adding `UpscaleSettings::Dynamic(f32)` (`prep.rs:68-77` in the patch) makes this `match`
non-exhaustive: **E0004, `non-exhaustive patterns: UpscaleSettings::Dynamic(_) not covered`**.
This is the only exhaustive `match` on `UpscaleSettings` besides `choice()` and `policy()`,
which the patch does update; everything else is `let … else` or `matches!`
(`fsr.rs:309,545`, `dlss/mod.rs:968`, `dlss/frame_gen.rs:512`, `graphics.rs:1044`,
`prep.rs:390`) and is fine.

**Fix** (in v2): `UpscaleSettings::Fsr(_) | UpscaleSettings::Dynamic(_) => None,`

---

## 1. HUD/UI and the post chain — PASS

The claim "the interface is never drawn smaller" holds, and it holds by construction:

* `bevy_ui_render-0.20.1/src/lib.rs:300-302` adds `ui_pass` to **`Core3d`**, `.after(Core3dSystems::PostProcess).before(upscaling)`.
* `bevy_ui_render-0.20.1/src/render_pass.rs:56-63` draws into `target.get_unsampled_color_attachment()` and only ever applies `camera.viewport` — never `MainPassResolutionOverride`.
* The main texture is allocated at `camera.physical_target_size` (`bevy_render/src/view/mod.rs:1440,1477-1491`), i.e. the window, and the override only changes a render-pass viewport.
* Bloom/tonemapping/SSAO-after/AA/imagespace all live in `Core3dSystems::PostProcess` (`bevy_core_pipeline/src/schedule.rs:69` chains `Prepass → MainPass → EarlyPostProcess → PostProcess`), and `dyn_pass` runs in `EarlyPostProcess` (patch, `DynResPlugin::build`), so everything after it is at the window's size.
* `upscaling` (`core_3d/mod.rs:166`) blits the whole output-sized main texture 1:1 to `out_texture`.

So: 3D at the render rect → `dyn_pass` expands it to the window → tonemap/bloom/imagespace at the window → UI at the window (**native**) → blit. Correct.

Caveat (this is the quarter-picture bug, §Verification): if `dyn_pass` returns early (no
`PreparedUpscale`, or `UpscaleRenderer.0 == None`), you get the render rect in the top-left at
**full** size and the rest of the frame at the clear colour — **not** stretched, because the
final blit is 1:1. The design doc's wording ("magnified from the top-left corner", §2.1) has
this backwards; see §Verification for the corrected symptom table.

---

## 2. The other cameras — PASS, one bug

`attach` uses `With<FlyCam>` (patch `dyn_res.rs`, `attach`), and `FlyCam` is spawned exactly
once, on the player camera (`main.rs:2167`); `fly.rs:25-29` documents it as "never the water
reflection's, a scope lens's or a menu view's `Camera3d` beside it". `graphics::apply` has the
same filter (`graphics.rs:727`). So the override cannot land on:

| View | Where | What it does |
|---|---|---|
| Water mirror | `reflection.rs:111-131` (own `Image` target, `Hdr`, `Msaa::Off`) | unaffected (and already at `window/SCALE`) |
| Shadow maps | `ShadowView` entities; `prep::extract` queries `&Camera` (`prep.rs:196`) and `apply` queries `With<FlyCam>` | unaffected, full cost (as the design says) |
| Scope lens, Pip-Boy, terminal, table/roulette/poker/blackjack, vigor, lockpick, vats, bc5 field | `scope_view.rs:187-279`, `nvf-play/src/pipboy.rs:707`, `terminal.rs:530`, `terminal_view.rs:207`, `roulette_view.rs:274`, `poker_view.rs:663`, `blackjack_view.rs:312`, `vigor_view.rs:142`, `lockpick_view.rs:316`, `vats_highlight.rs:578`, `nvf-assets/src/bc5_field.rs:208` | all `RenderTarget::Image` → their own `ViewTarget`, their own key (`bevy_render/src/view/mod.rs:1399-1418`) |
| First-person arms | **not a separate camera**: the same camera, depth squeezed into a share of the range (`fsr_depth.wgsl:10` `FIRST_PERSON_DEPTH_SHARE`, `nif_material.rs` "first-person depth"), drawn on `RenderLayers` (`main.rs:2176`) | safe; `expand_depth` copies the *raw* encoding back (`fsr_depth.wgsl:25-28`), so the unsqueeze the AO/shafts do still works. Arms now blur with the world at S < 1 — an intended cost. |
| Frame generation | `frame_gen.rs:672-699` filters on `Has<PreparedFsr>` | DLSS/FSR only; the dynamic view never enters it |

**BUG 2.1 — `attach` can put `DynamicResolution` on a camera FSR/DLSS draws.**
`attach` only checks `res.enabled`/`scale`; it never asks whether a temporal upscaler owns the
camera. `prep::extract` prefers FSR (`prep.rs` patch, `camera_settings(...).or_else(dynamic)`),
so the frame is still FSR's and `dyn_pass` returns early — no broken frame — but the governor
keeps stepping `res.scale` down while FSR draws, and the moment FSR is switched off the world
jumps to whatever scale the governor had walked to (possibly 0.5). Reachable with
`--dyn-res --upscaler fsr` (Windows/Vulkan), not through the settings page (the row is dimmed).
**Fix (in v2):** skip when any `FlyCam` has `FsrUpscaling`/`DlssUpscaling` — in both `govern`
and `attach`.

---

## 3. Frame pacing, vsync, screenshots, `--size`

### BUG 3.1 (fail-safe, blocker) — the pictured-run gate is overridden by the stored INI

Patch `dyn_res.rs` `from_args`: `enabled: args.dyn_res.is_some() && !pictured`, and the settings
row's `set` writes `dynamic.enabled = on` (`settings.rs:1085-1089`).

`--screenshot` runs are gated only in `from_args`. But `nvf_play::settings::apply_stored`
(`nvf-play/src/settings.rs:956-1031`) runs at `PostStartup` and applies every INI key, calling
the row's setter — *unless* the row's switches were given **and** the run is a test run
(`GivenSwitches::keeping`, `nvf-play/src/settings.rs:118-124`). No `--dyn-res` on the command
line → `named_in(...)` is `None` → `keeping` is `None` → **the stored `dynamic-resolution=on`
is applied**.

So with a saved setting, `nvf --screenshot /tmp/x.png` renders a *scaled* frame, at whatever
ladder step the governor happens to be on after `screenshot_delay` (`main.rs:2486-2495`), and
the "byte-identical to the native picture" check (§6 of the design, §7 step 4) is not just
false, it is **non-deterministic**. `--timelapse` and `--frame-json` (which requires
`--screenshot`, `main.rs:431`) have the same hole.

**Fix (in v2):** split the flag into `enabled` (what the row/switch say) and `allowed` (this run
may scale at all), and gate the two *consumers* on `allowed`, not on the parse:

```rust
pub struct DynamicRes { pub enabled: bool, pub allowed: bool, … }
impl DynamicRes {
    pub fn requested(&self) -> bool { self.allowed && self.enabled }
    pub fn active(&self) -> bool { self.requested() && self.scale < 1.0 }
}
```

`from_args`: `enabled: args.dyn_res.is_some(), allowed: !pictured`. `govern` uses `requested()`,
`attach`/`graphics::apply` use `active()`/`requested()`. The row can now only change user intent,
never the run's gate. A unit test covers it (`only_a_requested_scale_below_native_draws_smaller`).

### BUG 3.2 — the vsync warning is logged in every run, feature off

Patch `dyn_res.rs` `govern`, first branch: the `pace.sync == DisplaySync::Vsync` warning is
**before** the `!res.enabled` check (patch lines 201-213). `DynResPlugin` is added
unconditionally (`main.rs:1531`) and `DisplaySync` defaults to `Vsync`
(`frame_pace.rs:60-66`, `main.rs:1526`), so **every ordinary launch** now logs

```
WARN dynamic resolution: vsync hands every frame the display's time; …
```

for a feature nobody enabled. That is exactly the kind of warn that sends the next person
hunting, and it will also show up in every log attached to a report.
**Fix (in v2):** the `requested()`/`hold` gate first, then the display checks.

### BUG 3.3 — a frame-rate cap is measured as work

`FramePace { sync, cap }` (`frame_pace.rs:112-118`), set by the "Frame rate limit" row
(`settings.rs:486-502`, `CAPS = [0,30,60,90,120,144]` at `frame_pace.rs:57`). With `sync = Off`
and `cap = 60`, every frame lasts 16.7 ms because the limiter waits, not because of the GPU, and
a `--dyn-res=8.33` governor drives the scale to 0.5 and keeps it there for nothing. The design
only excludes vsync (§3 of the doc).
**Fix (in v2):** hold the scale and say so once when `pace.cap != 0` and its interval is not
below `target × UNDER`. (Left alone deliberately: `DisplaySync::Variable`, where the cap is the
panel's own pacing and the design *wants* the governor live.)

### PASS items
* `--size`: `render_size` is derived from `ExtractedView::viewport` = physical target
  (`bevy_render/src/view/mod.rs:1237`), and the engine forces `scale_factor` 1
  (`main.rs:1500-1505`), so a `--size 1280x800` run produces exactly 1280x800 and the ladder
  lands on 896x560 at 0.7. No dependence on HiDPI.
* `--handoff`: takes no picture; it forwards `--size` (`handoff.rs:116-123`) and
  `given_switches` deliberately drops `--size` for it (`settings.rs:47-57`). The new run enters
  `PlayState::Loading`, where the governor is frozen. Nothing to do.
* `--log-frame-times` sets `DisplaySync::Off` and `cap: 0` (`main.rs:1526`), so bench runs do
  see the frame's own time. Good.

---

## 4. `Msaa::Off` — forced, safe, but it oscillates

**Forced:** `want_msaa` (`graphics.rs:745`, patched) is `Msaa::Off` for every `FlyCam` camera
whenever the scaler is on. It is required: `prep.rs:358` rejects a multisampled view and
`Pipelines::fallback` samples a single-sampled texture.

**Does anything break?** No validation break:

* alpha-to-coverage is guarded — `nvf-assets/src/nif_material.rs:281-292` returns early when
  `descriptor.multisample.count <= 1`, with a test for exactly that (`:1267-1271`);
* the prepass-coverage soft-edge path needs 2/4/8 samples (`nif_material.rs:299-303`) and simply
  does not apply.
* FSR already forces `Msaa::Off` on this engine (`fsr.rs:66-69`), so the single-sampled paths are
  shipped.

**Degradations the design should state, not hide:**
1. **Cut-out edges get hard.** With MSAA off, foliage/grass/fences lose the prepass-coverage soft
   edge (`nif_material.rs:299-303`) *and* alpha-to-coverage (`:282`) — they are tested at the
   cutoff. Without FXAA/SMAA on top this is visibly worse than the current default (4×).
2. **TAA is silently disabled** — `graphics.rs:807-811` → patched `820-824`. Documented in the
   design §6, but the settings page's "Anti-aliasing" row still shows the stored choice
   (`settings.rs:904-913`), so the page can read "TAA" while TAA is off. At minimum the new row's
   note should say it, and the AA row should be dimmed like the upscaler does
   (`settings.rs:933`).
3. **HDR comes with it.** `graphics.rs:788-790` → patched `if temporal || dynamic`, so with
   "Light glow (HDR)" off, enabling the scaler turns **tonemapping** on and changes the whole
   picture's grade. Unavoidable (the prepared view must be `Rgba16Float`, `prep.rs:358`), so the
   row's note in v2 now says "Needs HDR.".

### BUG 4.1 — the ladder's top step flips MSAA and the main texture format, and the governor oscillates there

The patch computes `dynamic = !temporal && enabled && scale < 1.0` (`graphics.rs:745` patched).
At the ladder's last step (`1.0`) that turns `Hdr` off again (when glow is off) and restores
`--msaa` (`Msaa::Sample4` by default). Those are not viewport changes:

* `Msaa` is part of `MainTextureKey` (`bevy_render/src/view/mod.rs:1399-1404`) → the main
  textures and the depth texture are reallocated;
* every material pipeline is specialised per sample count → the whole scene re-specialises
  (`PipelineCache`), i.e. a hitch, once per crossing.

Worse, the crossing is *self-reinforcing*: at 1.0 the frame gets 4× MSAA back, so the next
half-second window is over `target × 1.05`, the governor steps back to 0.95 (MSAA off again,
cheap), the next window is under `0.92`, it steps to 1.0 — **a guaranteed 2 Hz resolution+AA
pump with a pipeline hitch on every step**. The dead band does not help because the two states
have different costs.

**Fix (in v2):** make the camera's *kind* follow `requested()` (the feature is on), not
`active()` (the scale is below native). `prep::policy` still returns `None` at 1.0, so the
override and `dyn_pass` still disappear at native — the world is drawn at the window's size with
no pass, just single-sampled HDR. Only the on/off transition touches the pipeline set now.
Also changed to `MipBias(0.0)` in `apply`: `prep::prepare` writes the policy's
`log2(render/output)` every prepared frame, but at native there is no prepared view to write it,
and FSR's AMD `-1` would blur every texture of a native-size picture. `dynamic_before` now tracks
*requested and below-native*, so the step back to 1.0 re-applies the camera and resets that bias
(otherwise the camera would keep the last step's −0.5 for the rest of the session).

---

## 5. Shader side — PASS

`fsr_fallback.wgsl:10-13`:

```wgsl
let at = clamp(p.xy * resolution.xy / resolution.zw, 0.5, resolution.xy - 0.5);
return textureSampleLevel(source, linear_sampler, at / textureDimensions(source), 0.0);
```

* `p.xy` is in **destination** pixels (the fullscreen triangle covers the destination);
  `resolution.xy/resolution.zw` = render/output, so `at` walks the render rect in **source**
  texels; dividing by `textureDimensions(source)` (the main texture = output size) is correct.
  The `resolution` uniform is written once per prepared view by `PreparedUpscale::new`
  (`prep.rs:296-306`), and never goes stale (same sizes ⇒ same buffer).
* The linear sampler is `Pipelines::sampler` (`prep.rs:484`); the fallback layout already binds
  it (`prep.rs:472-475`).
* The main texture already has `TextureUsages::TEXTURE_BINDING` (`bevy_camera/src/camera.rs:1051-1058`),
  so no `CameraMainTextureUsages` change is needed (unlike FSR's storage binding).
* Every screen-space read *inside* the main pass uses `View::main_pass_viewport`, which
  `bevy_render/src/view/mod.rs:1237-1242` derives from the override:
  `clustered_forward.wesl:62` (light clusters), `nif_material.wesl:99-108` (soft intersections),
  `water.wesl:19-28,148-162` (refraction/depth), `water.wesl:271-287`.
* Sun shafts read the depth at `textureDimensions(depth)` = output size, and `dyn_pass` runs
  `expand_depth` (`prep.rs:541-547`) before them — ordering is safe because `dyn_pass` is in
  `EarlyPostProcess` and shafts in `PostProcess` (`shafts.rs:78-87`).
* Transmission: `bevy_pbr/src/transmission/node.rs:122-127` copies the whole output-size main
  texture and `transmission.wesl:47-48` samples with `view.viewport.zw` (output size), which is
  self-consistent with that copy. No NVForever material is transmissive anyway.

**Nits, not blockers:**
* The fallback's mapping is `at = p·S` where the exact inverse of the bilinear sampling is
  `(p+0.5)·S − 0.5`; the difference is `0.5(1−S)` source texels (0.5 output px at S = 0.5). Same
  as FSR's fallback — but it means an A/B screenshot diff has a sub-pixel world shift. Do not
  read it as a viewport offset (see §Verification).
* Alpha: the fallback carries the scene's alpha through the linear filter, whereas FSR's real
  path calls `restore_alpha` (`prep.rs:566-575`, nearest copy). The Pip-Boy screen mark is
  `abs(a − 0.25) < 0.02` (`imagespace.wesl:63,130`), so a 1-texel soft edge on that mark loses the
  mark. Cosmetic; the FSR *fallback* branch has the same property (`fsr.rs:544-556`).

---

## 6. Lifetime/state

| Situation | Behaviour | Verdict |
|---|---|---|
| Scale changes mid-frame | `prep::prepare` (one system, before the target prep) computes the size, `Transition::Recreate` on a new size (`prep.rs:409-417`), new `PreparedUpscale` + override inserted together | PASS |
| Resize | `render_size` from the new `ExtractedView::viewport`; `cleanup_view_targets_for_resize` (`bevy_render/src/view/mod.rs:1381-1394`) rebuilds the targets; `Recreate`; if the render size gets under 64 px `policy()` returns `None` and the view renders native (`prep.rs:381-386`) | PASS |
| Cell load / menu / dialogue | `govern` freezes on `PlayState != Playing`; `Loading` too | PASS |
| A stall *while playing* | **BUG 6.1**: one 300 ms frame lands in a 0.5 s window as `mean_ms ≈ 300 → > target×FAR_OVER` → **two ladder steps down** for the next half second. The upscaler already treats `delta_ms > 250` as "not a frame" (`prep.rs:132`), the governor does not. | BUG |
| Settings toggle on | **BUG 6.2**: `govern`/`attach` have no ordering against `graphics::apply`. If `apply` runs first, the frame that first gets `DynamicResolution` still has the camera at `--msaa 4` and (with glow off) no `Hdr`, so `prep::prepare` takes the *unsuitable view* branch (`prep.rs:358-370`): the frame renders **natively**, and the run logs `WARN … requires a single-sampled HDR view …` once — a false alarm in every session that enables the feature. | BUG |
| Settings toggle off | OK: `apply` reads the resource (not the component), so MSAA/HDR come back in the same frame whatever the system order | PASS |
| `--dyn-res-hold` off-ladder (0.73) | `render_size` from that scale, `nearest()` is only used by the governor, which is bypassed | PASS |
| `hold` in a window too small to scale | `policy` → `None`, but `apply` still forces HDR + `Msaa::Off` for nothing (cosmetic; a 100×100 window) | note |

**Fix 6.1:** drop windows with `dt > 0.25` (v2).
**Fix 6.2:** `.add_systems(Update, (govern, attach).chain().before(crate::graphics::apply))` (v2 —
this is presumably why the patch made `apply` `pub(crate)` and then never used it).

---

## 7. Fail safe

* Off without the flag: PASS (`from_args`).
* Off in `--screenshot`/`--frame-json`/`--timelapse`: **FAILS** with a stored INI row — BUG 3.1.
* Off in a "parity run": the parity/frame-document path goes through `--frame-json`, which
  requires `--screenshot`, so it is the same gate.
* `NVF_DYN_RES_PICTURES=1` override: kept.
* Off by default also means the **vsync warning in ordinary runs** (BUG 3.2) must be fixed, or the
  "no new warnings in a normal run" property is gone.

---

## The corrected patch

`reports/patches/dynres-v2.patch` — same structure, same design, plus:

| Change | Why |
|---|---|
| `dlss/mod.rs`: `Fsr(_) \| Dynamic(_) => None` | blocker: E0004 |
| `DynamicRes.allowed` + `requested()` / `active()`; `from_args` sets `enabled` from the switch and `allowed` from the pictured gate; `govern`/`attach`/`apply` use them | the stored INI could enable scaling in a pictured run |
| `govern`: `requested()`/`hold` gate **before** the vsync warning | no warning in a run that never asked for the feature |
| `govern`: frame-rate-cap gate (page's `FramePace.cap`) | the limiter's wait is not the frame's cost |
| `govern`: drop `dt > 0.25` windows | one cell-load stall no longer costs two ladder steps |
| `govern`/`attach`: stand down while a `FlyCam` has `FsrUpscaling`/`DlssUpscaling` | never scale a camera FSR/DLSS draws; no scale drift under FSR |
| `(govern, attach).chain().before(graphics::apply)` | no native frame + spurious "requires a single-sampled HDR view" on the first prepare |
| `graphics::apply`: `dynamic = …requested()` (not `scale < 1.0`); `MipBias(0.0)`; `apply` re-runs when the ladder crosses native | no MSAA/HDR flip at the ladder's top (2 Hz pump + pipeline hitch); no `-1` mip bias at native, and no stale one left there |
| `dyn_res` startup `info!` (`on, held at …` / `on, holding … ms`), `info!` when a pictured run is gated | the hold path had *no* log line at all, and the gate should say it acted |
| `perf_overlay/readings.rs`: `Dynamic resolution 896x560 -> 1280x800` arm + test | without it the overlay reads `Off 896x560 -> 1280x800`; this row is also the cheapest in-game proof of the render size |
| settings note: "…takes. **Needs HDR.** Neither…" | says why the grade can change; 182 of 200 chars |
| new unit test `only_a_requested_scale_below_native_draws_smaller` | locks the pictured-run gate |

Unchanged from the original (and correct): the `Dynamic` backend in `prep.rs`, zero jitter, the
mip bias, `attach`'s eager-remove, the `EarlyPostProcess` ordering
(`after ao_before_fsr`, `before bloom`/`bright_pass_hdr`/`fsr_pass` — no cycle: `ao_before_fsr`
is `.before(fsr_pass)` at `ssao.rs:116`), the `render_size` even/clamp rules, and the design's
defaults.

---

## Build, then verify

### Step 0 — compile (do this first; nothing else is worth the time until it passes)

```
cd <repo>
git apply --check reports/patches/dynres-v2.patch && git apply reports/patches/dynres-v2.patch
cargo check -p nvforever
```

* **If you had used the original patch**: it fails at `engine/nvforever/src/dlss/mod.rs:915`
  with `error[E0004]: non-exhaustive patterns: UpscaleSettings::Dynamic(_) not covered`.
* Expect **no new warnings** from `cargo check` (`dyn_res.rs` no longer imports the unused
  `Render`). The one warning to look for in a *run* is none of ours:
  `graphics: multisampling off` is an `info!`.

```
cargo test -p nvforever dyn_res                 # 5 tests incl. the pictured-run gate
cargo test -p nvforever the_upscaling_row        # the overlay's new arm
cargo test -p nvforever upscaler                 # prep.rs still parses/behaves
```

### Step 1 — the gate (2 runs, screenshots, ~15 s each)

Put the row on in the INI first, so this tests BUG 3.1 and not the happy path:

```
printf '\n[Settings]\ndynamic-resolution=on\n' >> <the run's NVForever.ini>
```
(or toggle it in the pause menu once, then quit, so it is stored).

```
# A: flag given but pictured → must be gated
./nvforever … --size 1280x800 --msaa 1 --screenshot /tmp/gate-a.png --dyn-res=8.33 --dyn-res-hold=0.5 --run-seconds 6
# B: no flag at all → the reference
./nvforever … --size 1280x800 --msaa 1 --screenshot /tmp/gate-b.png --run-seconds 6
cmp /tmp/gate-a.png /tmp/gate-b.png && echo GATE-OK
```

Pass: `GATE-OK`, and the log of run A contains
`dynamic resolution: off in this run, which saves a picture` and **not** `dynamic resolution: on`.
(PNG metadata can differ between runs on some builds; compare with
`magick compare -metric AE a.png b.png null:` = `0` if `cmp` is too strict.)

Also check a plain run (no `--screenshot`) does **not** log the vsync warning when the flag is
absent — BUG 3.2.

### Step 2 — the picture: world lower, HUD native

```
# native reference
NVF_TEST_RUN_UNFOCUSED=1 ./nvforever … --size 1280x800 --msaa 1 --screenshot /tmp/native.png --run-seconds 6
# the same view upscaled from 0.5
NVF_DYN_RES_PICTURES=1 NVF_TEST_RUN_UNFOCUSED=1 ./nvforever … --size 1280x800 --msaa 1 \
  --dyn-res=8.33 --dyn-res-hold=0.5 --screenshot /tmp/dyn.png --run-seconds 6
```

Expected log (v2): `dynamic resolution: on, held at 0.50`, `graphics: multisampling off`, and **no**
`requires a single-sampled HDR view` and no `Unsuitable` anything.

**Prove the 3D pass is smaller while the HUD is native**, three independent ways:

1. **The overlay row** (run without `--screenshot`, with the developer overlay on):
   `Upscaling: Dynamic resolution  640x400 -> 1280x800`. That number is read from
   `prep::prepare`'s `DrawnUpscale`, i.e. from the render world's actual override — it is not a
   guess. (In the original patch this row reads `Off 640x400 -> 1280x800`; still a valid proof,
   just confusingly worded.)
2. **The HUD is bit-identical.** Crop the UI text (top-left developer overlay, radius large
   enough to include a glyph edge) from both shots:
   ```
   magick native.png -crop 420x40+8+8 +repage ui-n.png
   magick dyn.png    -crop 420x40+8+8 +repage ui-d.png
   magick compare -metric AE ui-n.png ui-d.png null:      # must print 0
   ```
   If the UI is blurred or moved, the UI pass got the override (it never should; §1).
3. **The world lost its top octave.** Same crop somewhere with fine detail (road texture, a
   fence, sign lettering) in both shots and measure high-frequency energy:
   ```
   for f in native dyn; do magick $f.png -crop 256x256+512+420 +repage -colorspace Gray \
       -morphology Convolve Laplacian:0 -format "%[fx:standard_deviation]" info:; echo " $f"; done
   ```
   The `dyn` figure must be clearly lower (roughly 1/2 at 0.5). Then cross-check the resolution:
   the upscaled world has (almost) no energy above the render grid, so
   `magick dyn.png -crop … -resize 50% -resize 200%` should look like the crop itself, while the
   same trick on `native.png` visibly softens it.

Tolerances: the world will be shifted by **≤ 0.5 output pixels** at 0.5 (the fallback's
`at = p·S` vs the exact `(p+0.5)S − 0.5`, §5). Do not read a half-pixel shift as a bug; a *whole*
pixel or more means a viewport origin that is not 0.

### Step 3 — how to spot a quarter picture (and what each signature means)

The final blit is a **1:1** `main_texture_view() → out_texture` (`core_3d/mod.rs:166`), so a
missing upscale is *not* a stretched image. Four distinct signatures:

| What you see | What it is |
|---|---|
| The world in the **top-left rectangle** of the window (exactly the render size, e.g. 640×400 of 1280×800), the rest the clear colour, the HUD full-size on top | `dyn_pass` did not run: no `PreparedUpscale` (msaa/HDR/offset gate, `prep.rs:358`), `UpscaleRenderer.0` empty, or the pass was not scheduled. This is the "quarter picture" of this design. |
| The world fills the frame but is the **corner** of the scene magnified (an object at the centre natively now sits near the edge), no black border | the fallback sampled with the wrong scale — `resolution.zw` ≠ the real output size, or the render size in the uniform disagrees with the override. Displacement is `(1/S − 1)·(x − W/2)`; at S = 0.5 a centred object moves by half the frame. |
| The world is right but the **HUD/UI is tiny in the top-left quarter** | the override landed on the UI's view/camera, not the 3D one. |
| The world is right but a **few-pixel black band on the right/bottom** | the render rect's origin is not (0,0) — a camera `viewport` set, so `View::main_pass_viewport.xy ≠ 0`. `prep.rs:358` rejects that and warns; the log would show it. |
| Water splashes/reflections **misaligned** (only the water) | depth sampled at the wrong size: `water.wesl` reads `main_pass_viewport` before `expand_depth`, so this means the water was drawn after the expansion or with `view.viewport`. |
| Sun shafts / AO in the **top-left rectangle only** | `expand_depth` did not run (no `ViewPrepassTextures`), or ran after the shafts. |
| The picture **shimmers** between two resolutions at ~2 Hz, with a hitch at each change | the ladder-top MSAA flip, BUG 4.1 (fixed in v2). At 60 s you would also see the `resource` churn. |

### Step 4 — the measurement (unchanged from the design, now with a log line to anchor it)

```
./bench.sh "gs 1280 base msaa1" --size 1280x800 --msaa 1
./bench.sh "gs 1280 dyn 0.50"   --size 1280x800 --msaa 1 --dyn-res=8.33 --dyn-res-hold=0.50
./bench.sh "gs 1280 dyn auto"   --size 1280x800 --msaa 1 --dyn-res=8.33
```
(`bench.sh` already passes `--run-seconds 18`; `--dyn-res-hold` needs `--dyn-res`, which it has.)
Pass: `errors=0`, `dynamic resolution: on, held at 0.50` at start, `dyn res: 0.50, …`/the
at-the-floor warning in the auto run, wall time along the design's curve, and **no**
`dynamic resolution: vsync hands every frame` nor `a …-fps frame-rate cap hands every frame`
warning (those mean the run was not a measurement). Then `bench2.sh` for the CPU-unchanged check.

---

## What I could not check (and would look at first in a build)

1. **Nothing was compiled.** The E0004 is certain (the only exhaustive match left); the rest of
   the type-level reading is in the design's §"What I could not do" plus this review's file:line
   citations. `cargo check` is the first gate for a reason.
2. **The `Core3d` per-camera scheduling** was verified in `bevy_core_pipeline/src/schedule.rs:136-240`
   (`world.insert_resource(CurrentView(view_entity)); world.run_schedule(schedule)` per camera, and
   `ViewQuery` is `query.get(CurrentView)`). So `dyn_pass` runs once per camera and *skips*
   cameras without `PreparedUpscale` (`renderer/render_context.rs:604-620`) — no multi-view panic.
   A build would confirm the `Render` schedule's deferred commands land before `camera_driver`
   (the same mechanism FSR uses today).
3. **Whether the win is real** is the design's §7 step 0, not mine; the governor's signal
   (`Time<Real>`) is the presentation interval, so the step-0 `--msaa 1` baseline must be taken
   with vsync off *and* cap off, or the number is the display's.
4. **Whether `Msaa::Off` alone already recovers most of the delta** (the design flags this as a
   confound): measure the `--msaa 1` baseline before believing any of the scaler's numbers.
