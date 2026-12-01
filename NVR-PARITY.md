# NVR → NVForever feature-parity matrix

**Scope.** Every one of New Vegas Reloaded's 40 effects, against the actual renderer in
`engine/nvforever/src` (`features` branch). Read-only analysis: no code changed, nothing built,
nothing launched.

**NVR under study:** `pr0bability/TESReloaded10`, master, commit `86ce118` — "Bump up version to
4.4.1", 2026-05-30. Shaders in `src/hlsl/NewVegas/**`, effect logic in `src/effects/*.cpp`,
settings defaults in `resource/NewVegasReloaded.dll.defaults.toml`.

**Look under study:** the Hikikomori preset, `/tmp/hikikomori/Hikikomori NVR/config/Cartographer/`
(`NVR.ini`, `NVRPresets/Default.ini`, `TheStrip.ini`, `Freeside.ini`). Where a value differs from
NVR's shipped default it is marked *(Hiki)*.

**Licence / method.** NVR is **GPL-3.0-or-later** (`License.md`, `COPYING.txt`). Everything below
is a **clean-room reimplementation** target: read for behaviour, pass counts, settings semantics
and numerical ranges; write our own WESL. No NVR source, HLSL, constant-buffer layout or shader
text may be copied into our tree. Numbers (sample counts, resolutions, exposure values) are facts
and may be re-derived; the code that consumes them must be ours.

---

## 0. How to read this

### Status vocabulary (strict)

| status | meaning |
|---|---|
| **exact** | same algorithm, same parameters, same place in the chain. |
| **close** | same visual result by a different mechanism, or the same mechanism with a smaller feature set the owner would not notice at 1× zoom. |
| **partial** | a module with the right name exists but does materially less: missing passes, missing parameters, wrong colour space, or a different quality tier. |
| **missing** | no implementation in our tree. |
| **not-applicable** | infrastructure or a superseded legacy path, not a look feature. |

**No effect scores `exact`.** Every shared effect differs in at least colour space, pass count or
parameter surface.

### Cost model (all figures are estimates)

Native target **3024 × 1964 = 5.94 Mpx**. The repo has two useful anchors:

* SSAO at **full res 1920×1080** measured **1.0–1.25 ms** (`ssao.rs` header, owner's GTX 1050).
* At 3024×1964 our frame is **CPU/frame-bound**: 1280×800 → 3024×1964 costs **+0.39 ms for 5.8×
  the pixels** (`PERF.md` §2). The GPU is not today's gate.

From first principles on an M2 Pro / M4-class part (~160–240 GB/s effective):

* one full-res **LDR** pass (read + write RGBA8) ≈ **0.2–0.3 ms**;
* one full-res **HDR** pass (RGBA16F) ≈ **0.4–0.6 ms**;
* one **quarter-res** pass ≈ **0.03–0.05 ms**;
* +0.02 ms per extra full-res tap (cache-friendly).

Every cost cell is `[est.]`. None is measured on this Mac. They are a headroom check, not a
regression claim.

### The one structural fact that dominates everything

NVR's post chain is **linear HDR until the tonemapper**: bloom, AO, god rays, fog and the grade
all run on HDR values, and a single tonemap pass lands them on the display. Our enhanced chain
(bloom, SSAO, shafts, sharpening) runs **after `tonemapping`, on display-referred LDR**
(`post.rs`, `ssao.rs`, `shafts.rs` headers). The light glow is the only HDR path
(`graphics.rs:820`). That is why several "we have it" effects are still `partial`: the pass exists,
the domain is wrong. Fixing the domain is step 1 of §10.

---

## 1. Scoreboard

| status | count | effects |
|---|---:|---|
| exact | **0** | — |
| close | 6 | Flashlight, Grass, Rain, Exposure, SMAA, Water |
| partial | 20 | AmbientOcclusion, Bloom, Cinema, Coloring, DepthOfField, GodRays, ImageAdjust, LowHF, MotionBlur, PBR, POM, ShadowsExterior, Sharpening, Sky, Specular, SunShadows, Terrain, Tonemapping, Underwater, VolumetricFog |
| missing | 8 | BloodLens, Lens, ShadowsInteriors, Skin, Snow, SnowAccumulation, WaterLens, WetWorld |
| not-applicable | 6 | Animator, AvgLuma, BloomLegacy, CombineDepth, Debug, Normals |
| **total** | **40** | |

**The five findings that matter**

1. **Two LDR blooms and an LDR grade sit where NVR has one HDR chain.** The single highest-leverage
   change is moving the post chain into linear and adding NVR's DICE tonemapper with per-weather
   exposure/saturation/gamma. Cost ≈ 0.7 ms; it changes every pixel.
2. **Interior lights cast no shadows in our engine.** Every placed point/spot light spawns with
   `shadow_maps_enabled: false` (`lights.rs:608,623`); only the sun, the flashlight and two scripted
   lamps cast. NVR runs 12 shadow-casting point lights at 2048². This is the largest visual hole in
   interiors and the largest cost item.
3. **Atmosphere is absent.** We have distance fog with a power curve (`fog.rs`) and nothing else.
   NVR's volumetric fog (32-step height march + sky/sun scattering) is the effect that most makes
   the Mojave look like the reference. It is also the most expensive single pass in NVR.
4. **Materials are further along than expected.** Parallax, PBR, SSR, planar water, ripples and
   3-D rain already exist natively. The gaps are quality tiers and secondary terms (POM
   self-shadow, water absorption/caustics, specular sky tint), not whole systems.
5. **The Hikikomori preset turns several things OFF** (Exposure, DoF, Specular, Lens — the preset
   `.ini` files are the settings source of truth, not NVR's shipped defaults). Chasing those is
   wasted effort. Conversely it turns
   **BloomLegacy and Cinema on**, and drives **ImageAdjust at Brightness 14.5 / Strength 0.1**.

---

## 2. Summary table (40 rows)

Costs in ms at 3024×1964, estimates. "Ours" is the file that actually implements it, not a doc.

| # | NVR effect | Status | Ours | Gap (short) | Cost | P |
|---:|---|---|---|---|---:|:-:|
| 1 | AmbientOcclusion | partial | `ssao.rs`, `ssao.wesl` | LDR multiply; no luma threshold/fog tint; 12 spiral vs 10 kernel taps | 0.25–0.35 | **P0** |
| 2 | Animator | n/a | `fade.rs`, `weather_fx.rs` | tween helper | — | — |
| 3 | AvgLuma | n/a | `eye_adapt.rs` (internal) | 1×1 luma chain | — | — |
| 4 | BloodLens | missing | — | screen blood droplets | 0.25 | P3 |
| 5 | Bloom | partial | `post.rs`, `post.wesl` | no mip chain, LDR, no per-weather passes | 0.25 vs 0.9–1.3 | **P0** |
| 6 | BloomLegacy | n/a | glow path | superseded legacy bloom | — | — |
| 7 | Cinema | partial | image-space vignette only | no grain/CA/letterbox | 0.3 | P2 |
| 8 | Coloring | partial | `imagespace.rs` grade | no bleach/curve/per-weather gamma | folded | P3 |
| 9 | CombineDepth | n/a | `first_person_depth.wesl` | world+viewmodel depth merge | — | — |
| 10 | Debug | n/a | `perf_overlay/` | debug buffer views | — | — |
| 11 | DepthOfField | partial | `imagespace_blur.wesl` | fixed radius, no autofocus/CoC | 1.3–1.8 | P2 |
| 12 | Exposure | close | `eye_adapt.rs` | lift-only metering vs min/max brightness | folded | P2 |
| 13 | Flashlight | close | `flashlight.rs` | real spot light + shadows vs post cone | 0 | P3 |
| 14 | GodRays | partial | `shafts.rs`, `shafts.wesl` | no sky/light mask split, no 3-pass density | 0.4–0.7 | P1 |
| 15 | Grass | close | `grass.rs`, `grass.wesl` | no density tiers | 0 | P3 |
| 16 | ImageAdjust | partial | `imagespace.wesl` | no darks/lights tint split | 0.25 | **P0** |
| 17 | Lens | missing | — | no lens smudge/dirt | 0.25 | P2 |
| 18 | LowHF | partial | `imagespace.rs` low-health IMODs | no fatigue blur/vignette | 0.3 | P3 |
| 19 | MotionBlur | partial | `imagespace_blur.wesl` | reprojection smear vs camera-delta blur | 0.4 | P2 |
| 20 | Normals | n/a | `ssao.wesl` inline | shared normal buffer | — | — |
| 21 | PBR | partial | Bevy `StandardMaterial` | no per-weather metallic/rough/sat controls | 0 | P2 |
| 22 | POM | partial | `nvf-assets/parallax.rs` | no self-shadow, no distance fade, 8 vs 16 steps | 0.3–0.8 | P1 |
| 23 | Rain | close | `rain3d.rs`, `ripples.rs` | no screen-space refraction pass | 0 | P2 |
| 24 | SMAA | close | `graphics.rs` (Bevy SMAA) | high vs ULTRA, no edge-input choice | 0.6 | P1 |
| 25 | ShadowsExterior | partial | `sky.rs` cascades, `shadow_*.rs` | no contact shadows, no ortho fallback, no EVSM | 0.6–1.0 (contact) | P1 |
| 26 | ShadowsInteriors | missing | — | no shadow-casting interior lights | 3–5 (4-light tier) | P1 |
| 27 | Sharpening | partial | `post.wesl` CAS | no depth falloff, 4-tap vs 3×3 | +0.05 | **P0** |
| 28 | Skin | missing | — | no SSS/rim term | 0.3 | P3 |
| 29 | Sky | partial | `sky.rs`, `sky.wesl` | texture dome vs scattering model | 0.3 | P1 |
| 30 | Snow | missing | — | screen-space snow | 0.3 | P3 |
| 31 | SnowAccumulation | missing | — | ortho snow coverage | 0.5 | P3 |
| 32 | Specular | partial | Bevy PBR specular | no sky tint, no screen-space fresnel boost | 0.9 | P1 |
| 33 | SunShadows | missing | — | screen-space contact shadow march | 0.6–1.0 | P1 |
| 34 | Terrain | partial | `terrain.rs`, `terrain_pbr.wesl` | no terrain parallax, no LOD noise | 0.4 | P1 |
| 35 | Tonemapping | partial | Bevy tonemapper | 1 mode, no per-weather exposure/gamma/sat | 0.45 | **P0** |
| 36 | Underwater | partial | `underwater.rs` | fog swap only; no distortion/caustics | 1.0–1.6 | P2 |
| 37 | VolumetricFog | partial | `fog.rs` | no height march, no sun scattering | 1.8–3.0 | P1 |
| 38 | Water | close | `water.rs`, `water.wesl` | no caustics, no absorption coefficients | 0.2 | P1 |
| 39 | WaterLens | missing | — | no underwater wobble | 0.3 | P2 |
| 40 | WetWorld | missing | — | no puddles/wetness | 0.5 | P2 |

---

## 3. P0 — visual blockers and cheap wins

Five changes, **all inside passes we already run**. Combined ≈ **1.0–1.4 ms** added at 3024×1964,
which is affordable today because the frame is CPU-bound and the GPU has headroom.

> **Budget correction (2026-11-18):** the 22.3 ms native-GPU figure quoted earlier is a
> scaling assumption (3.75 ms/Mpx), **not a measurement**. `PERF.md` §3 measured **4.90 ms**
> (Goodsprings), **5.97–6.43 ms** (The Strip) at 3024×1964 with 31 plugins and the explorer's
> light-glow graphics; 5.8× the pixels cost only **+8.6%**. The current 162-plugin enhanced
> build is CPU-bound at 15.2 ms at 1600×1000. Do **not** size the native pass budget from
> 3.75 ms/Mpx; use the native profiler's per-pass numbers.

| # | change | why it is P0 | est. |
|---|---|---|---:|
| 35 | **Tonemapping**: DICE curve + per-weather Exposure / Gamma / Linearization / Saturation / WhitePoint, on a linear HDR view | The reference's contrast, highlight roll-off and colour separation are *the tonemapper*, not the textures. Mode 10 = DICE. **TheStrip override**: Main `4.09 / 1.321 / 1.25 / 0.95`, WhitePoint `0.8`; Night `1.0 / 2.2 / 1.9 / 1.0`, WhitePoint `1.0`. `Default.ini`: `3.0 / 1.3 / 1.15 / 1.5`, WhitePoint `0.95`. Ours is a single fixed Bevy curve with no exposure control. | 0.45 |
| 16 | **ImageAdjust**: darks/lights tint split blended by Strength, superseded by our IMGS grade | Second-largest colour term in the preset. Hiki drives Brightness 14.5 and per-channel dark/light tints at Strength 0.1; without the split, our grade cannot reach that separation. | 0.25 |
| 5 | **Bloom**: HDR 6-down / 5-up 13-tap+9-tap mip chain with per-weather Strength/Blending/Passes | Our single quarter-res blur is one octave wide: neon reads as a halo, not a glow, and night scenes lose the layered falloff Hiki tunes to Passes 6–8. | 0.4 |
| 1 | **AmbientOcclusion**: combine in linear, add the luminance threshold and fog-colour tint | The AO pass already exists and already costs 0.25 ms. The gap is the combine math (we multiply after tonemap; NVR lerps toward fog colour by depth then multiplies in linear). Near-free. | 0.05 |
| 27 | **Sharpening**: depth falloff + clamp + offset, 3×3 Manhattan kernel | One line of shader math in the existing composite; stops the sharpener amplifying texture noise and sky gradient at 5.94 Mpx. | 0.05 |

**Why not AO-rewrite or contact shadows in P0:** they need new buffers or passes and land in P1.
P0 is deliberately "same passes, correct math".

---

## 4. P1 — material, reflection, atmosphere

Ordered by visual return per millisecond.

1. **POM self-shadow + distance fade** (`parallax.rs`) — the single cheapest material upgrade. NVR's
   terrain parallax uses `Shadows=true, ShadowsIntensity=4.5, MaxDistance=2048, Height=0.12,
   HighQuality=true` *(Hiki)*; the Parallax Shaders mod uses **16 steps, 4 taps at 0.04, intensity
   2.0**. Ours does 8 layers with no self-shadow and no distance fade. ≈ 0.3–0.8 ms.
2. **Contact shadows** (`SunShadows`) — NVR marches 5 steps of the depth buffer and multiplies a
   detail-shadow term. `ScreenSpace.Enabled=true, Intensity=2.0, BlurRadius=2.0` *(Hiki)*. This is
   what grounds crates, poles and actors in the reference. ≈ 0.6–1.0 ms.
3. **Volumetric fog** (`VolumetricFog`) — 32-step height march with sky/sun scattering, one pass.
   Most expensive P1. ≈ 1.8–3.0 ms.
4. **Sky scattering** — NVR replaces the sky/cloud shaders with an atmosphere term
   (`AthmosphereThickness`, `SunInfluence=33`, `SunStrength=4.0`, `Sunset=(1.35,0.85,0.5)`,
   `StarStrength=3.0`) *(Hiki)*. Ours is the game's dome with weather colours. ≈ 0.3 ms.
5. **Interior shadows, limited tier** (`ShadowsInteriors`) — 4 nearest lights × 1024² cube faces,
   not NVR's 12 × 2048². ≈ 3–5 ms.
6. **Water** — add absorption (Beer–Lambert per channel from `inExtCoeff_R/G/B`), caustics and
   turbidity. ≈ 0.2 ms.
7. **Sun/exterior shadows quality** — EVSM-style prefilter and 2048 cascades if the contact-shadow
   pass exposes cascade acne; otherwise leave Bevy's Gaussian filter.
8. **Specular** — sky tint + screen-space fresnel boost; the mechanism differs (NVR post-multiplies
   a specular term) but the *look* term is cheap. Off in the Hiki preset, so **P1 only if the owner
   turns it on**.
9. **God rays** — split into sky mask + light mask + 3 density passes; the current shafts pass is
   already close, the missing piece is the luminance threshold and per-weather ray colour
   (`RayR/G/B = 1.2/1.0/0.4`, `Saturate 2.0` *(Hiki)*).
10. **Terrain** — saturation + ambient/lighting scale, LOD noise scale/tile. ≈ 0.4 ms.
11. **SMAA** — expose ULTRA and luma/colour/depth edge input, matching the reference AA.

---

## 5. P2 — post, lens, cinema

DepthOfField, MotionBlur, Lens, Cinema, Underwater, WaterLens, WetWorld, Rain refraction, PBR
controls, Exposure.

Rationale: **the Hiki preset turns most of these off** (`Exposure` off, `DoF` off, `Lens` off,
`Specular` off, `MotionBlur` off), and `Cinema` runs `Mode=3`, i.e. only during persuasion. They are
polish for the owner's *own* taste, not parity with the reference. Build them after the picture
already matches.

`WetWorld` is the exception worth flagging: it is **on** in the preset but `Amount = 0.0`, so
puddles do not darken. Rain still needs *some* wet response or it reads as dry — do the specular
roughness drop, skip the puddle map.

---

## 6. P3 — rare, expensive, or already at parity

Snow, SnowAccumulation, Skin, BloodLens, LowHF, Coloring, Grass, Flashlight.

Flashlight and Grass are **already at or beyond parity** (real shadowed spot light; full wind and
fade system) — listed for completeness, no work. Snow/SnowAccumulation/Skin are off in the target
preset and absent from the Mojave. `Coloring` is off; `LowHF` is off; `BloodLens` is off.

---

## 7. Not applicable

| effect | why |
|---|---|
| **Animator** | A tween helper (`Start(duration, target)`, game-hours clock) used by rain/snow/wetness fades. We have `fade.rs` and `weather_fx::fade_share_on`. Not a look feature. |
| **AvgLuma** | A 1×1 RGBA16F mip chain feeding exposure, DoF and god-ray dithering. `eye_adapt.rs` meters internally; nothing to port. |
| **CombineDepth** | Merges world depth and view-model depth into one buffer. `first_person_depth.wesl` is our equivalent infrastructure. |
| **Debug** | Debug buffer visualisation. `perf_overlay/` covers our needs. |
| **Normals** | Reconstruct + 24-tap blur of view-space normals into a buffer consumed by AO/Specular/WetWorld/SnowAccum. We reconstruct inline in `ssao.wesl`; correct for one consumer. **If two or more of Specular/WetWorld/SnowAccum land, build the shared buffer.** |
| **BloomLegacy** | The pre-HDR bloom path kept for vanilla parity, superseded by `Bloom`. Do not implement. |

---

## 8. Per-effect detail

Fields: what it does · passes/resolution/samples · defaults (Hiki where present) · ours · status ·
gap · cost · dependencies.

### P0

**1. AmbientOcclusion — partial**
- Hemisphere-kernel SSAO from the depth buffer, with a blue-noise–rotated kernel, rebuilt normals,
  a two-direction depth-aware blur, and a combine that lerps toward the fog colour with distance.
- **Passes:** 5 at full res — SSAO(1,0), SSAO(0,1), blur H, blur V, combine. **10 depth taps total**
  (5 per SSAO pass); `#define kernelSize 5` is hard-coded, and the shipped TOML says
  `Samples = 5 # Not used (currently hardcoded)`.
- **Defaults (Hiki):** ext `AngleBias 0.9, Clamp 0.05, LumThreshold 555.0, Range 99999,
  Strength 1.575, BlurDrop 8.0, BlurRadiusMult 2.0`; int `0.3 / 1.575 / 0.75 / 2000 / 1.0 / 0 /
  0.25`. Fades out 2000→8000 units.
- **Ours:** `ssao.rs` + `ssao.wesl` — half-res, depth-only, 12-sample spiral turned by a 4×4
  ordered pattern, one 4×4 blur, multiplied **after tonemapping**.
- **Gap:** colour space (LDR vs linear), no luminance threshold, no fog-colour blend, no separate
  normal buffer (we reconstruct per sample), half-res vs full-res.
- **Cost:** ours 0.25–0.35 ms; full-res NVR-style ≈ 1.1–1.4 ms.
- **Deps:** depth prepass ✔, HDR view (only when glow on) ✖→needs step 1.

**5. Bloom — partial**
- Threshold-free HDR bloom: 13-tap downsample chain, 9-tap tent upsample back up, additive or
  blended per pass.
- **Passes:** 1 per mip down + 1 per mip up; `Passes` 2–8, so 3–15 passes. Hiki Strip Main
  `Passes 6, Strength 0.4, Blending 0.1`; Night `Passes 9` (clamped to 8), `Strength 5.0`;
  Interiors `Passes 8, Strength 2.3`. Documentation says 7 mips max.
- **Ours:** `post.rs` — one bright pass at ¼ res with soft knee (`0.82 / 0.12`), two 9-tap Gaussian
  passes, add back at `0.9`. Plus Bevy's energy-conserving bloom on the HDR glow path.
- **Gap:** no mip chain (one octave only), wrong domain (tonemapped LDR), no per-weather pass count
  or strength, two competing blooms.
- **Cost:** ours 0.25 ms; NVR-style 0.9–1.3 ms.
- **Deps:** HDR main view + tonemap pass of its own.

**16. ImageAdjust — partial**
- Saturation → linearise → split into "darks" and "lights" by `smoothstep`, multiply each by a
  per-channel tint → brightness → strength blend → delinearise → contrast → strength blend.
- **Passes:** 1, full res.
- **Defaults (Hiki):** Main `Brightness 14.5, Contrast 2.948, Strength 0.1, Saturation 1.0,
  DarkColor (0.194, −0.3115, −0.48), LightColor ≈ (0.0001, 0.0001, 0.0001)`; Night
  `Brightness 0.97`; Interiors `Brightness 15.0, Strength 0.3`.
- **Ours:** `imagespace.wesl` — saturation, tint, brightness, contrast from the game's IMGS records,
  applied post-tonemap.
- **Gap:** no darks/lights split, no per-worldspace override, no global Strength blend.
- **Cost:** 0.25 ms (fold into the existing grade pass: **+0**).
- **Deps:** none.

**27. Sharpening — partial**
- Contrast-adaptive sharpening with exponential **depth falloff**, a 3×3 Manhattan-weighted
  average, and a depth cutoff so foreground is sharpened and distance is not.
- **Passes:** 1, full res. `#define kernelSize 3`.
- **Defaults (Hiki):** `Strength 1.0, Clamp 0.35, Offset 1.0`.
- **Ours:** `post.wesl` — 4-neighbour contrast-adaptive, no depth term, no clamp/offset.
- **Gap:** depth falloff, clamp, 3×3 kernel, separate offset control.
- **Cost:** +0.05 ms.
- **Deps:** depth prepass ✔.

**35. Tonemapping — partial**
- **11 modes:** 0 none (DXVK/HDR output), 1 VTLottes, 2 NVRLottes, 3 ReinhardExtended,
  4 ReinhardJodie, 5 ACES filmic, 6 ACES fitted, 7 Uncharted 2, 8 Uchimura GT, 9 AGX, 10 **DICE**.
  Plus per-environment Exposure, Gamma, Linearization, Saturation, ToneMappingColor, WhitePoint,
  WeatherContrast, WeatherModifier, SkyMultiplier, HighlightSaturation.
- **Passes:** 1, full res, in the HDR resolve.
- **Defaults:** Hiki `Default.ini` Main `mode 10 (DICE), Exposure 3.0, Gamma 1.3, Linearization
  1.15, Saturation 1.5, Contrast 0.325, Shoulder 1.1, WhitePoint 0.95`; Night `2.75 / 1.1 / 1.0 /
  0.9 / 0.3625 / 1.0`; Interiors `2.75 / 1.65 / 1.55 / 0.65 / 0.8`. **`TheStrip.ini` overrides**
  Main `4.09 / 1.321 / 1.25 / 0.95 / 0.475 / 1.0 / 0.8`, Night `1.0 / 2.2 / 1.9 / 1.0 / 0.7 /
  1.0 / 1.0`; `Freeside.ini` matches `Default`. *(Ship default is mode 2, NVRLottes; the preset
  turns dynamic Exposure off.)*
- **Ours:** Bevy's tonemapper on the HDR view (Camera3d default, TonyMcMapface-class), `Linear` on
  auxiliary cameras; no mode or exposure control.
- **Gap:** everything except "a curve exists". No per-weather exposure, no saturation-before-tonemap,
  no linearisation control, no highlight desaturation.
- **Cost:** 0.45 ms (replaces the existing pass: ~+0.2).
- **Deps:** linear HDR view, which means the glow path must become unconditional.

### P1

**14. GodRays — partial**
- Sky mask at half res (depth > 0.9 far, sun glare `pow(dot,180)`), light mask (5-tap bright
  extract), then **3 radial-blur passes of 10 samples each** at half res, then a combine that
  reconstructs eye direction and attenuates by `pow(shade(sun,eye), 2.5)`.
- **Passes:** 6 (2 mask + 3 blur + combine), half res except combine. `#define samples 10`.
- **Defaults (Hiki):** `RayIntensity 0.15, RayLength 1.0, RayDensity 1.0, Luminance 0.4,
  DayMultiplier 1.211, NightMultiplier 0.5, RayColor (1.2, 1.0, 0.4), Saturate 2.0`.
- **Ours:** `shafts.rs` — quarter-res brightness source from the sky, 1 blur direction ladder, add
  after TAA. No sky/light mask split, no density cascade, no per-weather ray colour.
- **Gap:** mask split, 3-step density, luminance threshold, per-weather colour/saturation.
- **Cost:** 0.4–0.7 ms.
- **Deps:** depth ✔, sun position ✔, sky ✔.

**22. POM — partial**
- Steep parallax + **height-based self-shadow** (4 taps along the light in tangent space) + height
  blending between layers, distance-capped.
- **Passes:** 0 extra (a vertex/pixel template variant set, `PAR2000…PAR2032`). 16 steps at high
  quality, **4 shadow taps**, `height 0.04` (objects) / `0.12` (terrain) *(Hiki)*,
  `MaxDistance 2048`, self-shadow intensity 2.0 (mod) / 4.5 (terrain).
- **Ours:** `nvf-assets/parallax.rs` — Bevy steep parallax, 4–12 layers (8 default), `0.03` depth
  scale, no self-shadow, no distance fade, height-map sanity check.
- **Gap:** self-shadow taps, distance fade to 2048, 16-step tier, terrain-specific height blend.
- **Cost:** 0.3–0.8 ms (per-fragment fetches, no extra passes).
- **Deps:** tangents (we generate them) ✔.

**25. ShadowsExterior — partial**
- Cascaded sun shadow maps (EVSM4, 2048², prefiltered, MSAA) + a 256² ortho map for distant world
  + **screen-space contact shadows** + optional point-light shadows, with a quality tier per
  object class (radius / form flags).
- **Passes:** 4 cascades + ortho (1/4 frames) + point-light cubes + 1 screen-space pass.
- **Defaults (Hiki):** `Quality 4, Darkness 0.8, NightMinDarkness 0.75, CascadeResolution 2 (2048),
  Distance 9000, Mode 2 (EVSM4), MSAA true, Prefilter true, CascadeLambda 1.0, LimitFrequency true,
  Ortho 256 @ 8000, ScreenSpace on (Intensity 2.0, Blur 2.0, RenderDistance 64000)`.
- **Ours:** Bevy cascades with Gaussian filtering, staggered hold (`shadow_rate.rs`), caster budget
  (`shadow_budget.rs`), thinning aid (`shadow_thin.rs`), `fine-shadows` reaching 1.5× further.
- **Gap:** contact shadows, ortho fallback, EVSM/prefilter, per-form filtering, point-light shadows.
- **Cost:** contact shadows 0.6–1.0 ms; rest is shadow-map bandwidth we already pay.
- **Deps:** depth ✔, normals (reconstruct) ✔.

**26. ShadowsInteriors — missing**
- Up to **12 point lights** rendered into 2048² cube maps, per-light radius ×1.3, distance 8000,
  darkness 11.0, player shadow in third person, quality tiers.
- **Passes:** 6 faces × N lights, plus a combine pass (3 total in the shader file).
- **Defaults (Hiki):** `Quality 2, ShadowCubeMapSize 2048, LightPoints 12, LightRadiusMult 1.3,
  DrawDistance 8000, Darkness 11.0, UseCastShadowFlag true`.
- **Ours:** **nothing**. `lights.rs:608,623` spawn every placed light with
  `shadow_maps_enabled: false`; only the sun, flashlight, `poker_view` and one creator-view lamp cast.
- **Gap:** the whole system. Recommend a 4-light × 1024² tier first.
- **Cost:** 12×2048²×6 ≈ **25–45 ms** — not viable. 4×1024² ≈ 3–5 ms.
- **Deps:** cube-map render targets (Bevy can render a camera to a texture; 6-face capture helper
  needed), per-light culling.

**32. Specular — partial**
- Screen-space specular multiplier: Blinn-Phong sun highlight, sky tint from the sky/horizon
  gradient, Fresnel boost, faded by distance, masked off water and by luminance threshold.
- **Passes:** 4 at full res (highlight, blur H, blur V, combine).
- **Defaults:** off by default; Hiki disables it. Ship defaults `Glossiness 16, Fresnel 1.0,
  SkyTint 0.5, SpecStrength 0.2, DistanceFade 30000`.
- **Ours:** Bevy PBR's own specular per material; no post-process sky tint or fresnel boost.
- **Gap:** the whole post-process term; but PBR covers most of the physical result.
- **Cost:** 0.9 ms.
- **Deps:** normals buffer (or inline reconstruct), sky colours ✔.

**34. Terrain — partial**
- Terrain-specific PBR with AmbientScale / LightingScale / Roughness / Saturation, plus
  **terrain parallax with height blending**, plus LOD noise to break up distant tiling.
- **Passes:** 0 extra (shader templates).
- **Defaults (Hiki):** `UsePBR true, AmbientScale 1.55, LightingScale 0.75, Roughness 1.1,
  TerrainSaturation 1.0; Parallax on, Height 0.12, HeightBlend true, HighQuality true,
  MaxDistance 2048, Shadows true, ShadowsIntensity 4.5; LODNoiseScale 0.5, LODNoiseTile 8.0`.
- **Ours:** `terrain.rs` + `terrain_pbr.wesl` + `terrain_sampling.wesl` — hex-3 anti-tiling,
  height blending (off by default), PBR through `StandardMaterial`.
- **Gap:** terrain parallax, LOD noise, explicit ambient/lighting scales, saturation control.
- **Cost:** 0.4 ms.
- **Deps:** tangents ✔.

**37. VolumetricFog — partial**
- Three blended fog models — simple exponential, distant fog toward the sky, and a **32-step
  height-fog march** — plus sun in-scattering, sky colour modulation and night boost.
- **Passes:** 1, full res. `#define stepnum 32`, 5 sky taps.
- **Defaults (Hiki):** Main `Amount 1.0, Inscattering 0.15, Extinction 2.0, FogSaturation 0.5,
  HeightFogDensity 1.0, HeightFogDist 0.275, HeightFogFalloff 1.0, HeightFogRolloff 1.1,
  MinimumBaseFog 0.75, DistantFogBlend 0.875, DistantFogRange 2.0, SunPower 1.0,
  WeatherImpact 0.75`; Interiors `Amount 0.6, Extinction 7.7, Inscattering 1.78`.
- **Ours:** `fog.rs` — Bevy distance fog with a `((d−near)/(far−near))^power` curve. No height
  term, no sun scattering, no sky blend.
- **Gap:** the height march, sun in-scattering, sky-colour modulation, night scaling.
- **Cost:** 1.8–3.0 ms (the most expensive single pass).
- **Deps:** depth ✔, sun direction ✔, sky colours ✔.

**38. Water — close**
- Water surface: depth-based shallow→deep colour, per-channel extinction + inscattering, refraction,
  planar reflection, sun specular, shoreline foam, caustics (underwater), turbidity, ripple normals.
- **Passes:** 0 extra (WATER*.pso variants), reads the reflection and refraction maps.
- **Defaults (Hiki):** `reflectivity 0.55, refractionPower 0.75, choppiness 1.5, waveWidth 4.5,
  waveSpeed 1.0, inExt (1.05, 1.35, 2.25), inScatt 1.0, caustics 1.0, causticsS 1.25,
  depthDarkness 0.8, shoreFactor 1.0, shoreMovement 0.2, turbidity 0.35`.
- **Ours:** `water.rs` + `water.wesl` — depth colour ramp, opacity, Schlick fresnel, planar mirror
  (`reflection.rs`), screen-space refraction, shore fade, wave normals, `ripples.rs` height field.
- **Gap:** per-channel absorption/extinction, caustics, turbidity, explicit choppiness exponent.
- **Cost:** 0.2 ms (shader ALU).
- **Deps:** depth ✔, reflection camera ✔, ripples ✔.

**24. SMAA — close**
- SMAA 1x at **ULTRA** preset: edge detection (luma / colour / depth), blend-weight calculation,
  neighbourhood blending. 3 passes, 2 full-res RGBA8 targets.
- **Defaults (Hiki):** `EdgeDetection 0 (luma)`.
- **Ours:** Bevy SMAA at its high preset, one switch, no edge-input choice.
- **Gap:** ULTRA preset, edge-input selection.
- **Cost:** 0.6 ms.
- **Deps:** none.

### P2

**11. DepthOfField — partial** · 6 passes · autofocus with distance blur, near cutoff, CoC radius,
per-view (first/third/vanity) · Hiki **off** · ours: `imagespace_blur.wesl` depth-weighted blur of
fixed radius 3 driven by IMOD records · gap: CoC model, autofocus, distant-blur range · 1.3–1.8 ms.

**12. Exposure — close** · 1 pass + 1×1 luma · min/max brightness, dark/light adapt speed, gamma
modulation · Hiki **off** · ours: `eye_adapt.rs` metering with lift-only and image-space target LUM ·
gap: no min/max clamp, no separate dark/light speeds · folded cost.

**19. MotionBlur — partial** · 2 passes · camera turn delta with cutoff, Gaussian weight/scale,
3-frame smoothing · Hiki **off** · ours: `imagespace_blur.wesl` per-pixel reprojection smear for
modifiers and iron sights · gap: no global camera-turn blur · 0.4 ms.

**7. Cinema — partial** · 1 pass · letterbox, chromatic aberration, film grain, vignette, modes
(dialog / persuasion / both) · Hiki `Mode 3, Aspect 2.05, CA 1.0, Grain 0.3, Letterbox 0,
Vignette 0` — **only during persuasion** · ours: image-space vignette only · gap: grain, CA,
letterbox · 0.3 ms.

**17. Lens — missing** · 1 pass · lens dirt/smudge texture refracting bright areas, exponent and
smudginess · Hiki **off** · 0.25 ms.

**36. Underwater — partial** · 5 passes including a **50-iteration** underwater god-ray loop, water
distortion, tint · ours: `underwater.rs` swaps distance fog to the WATR under-fog colours · gap:
distortion, caustic god rays, screen tint · 1.0–1.6 ms.

**39. WaterLens — missing** · 1 pass · sinusoidal screen wobble fading in/out on entering water
(`Amount 0.1, TimeMultA 0.1, TimeMultB 0.2, Viscosity 0.05`) · 0.3 ms.

**40. WetWorld — missing** · 4 passes + ortho map · wetness/puddle mask from rain, darkening,
specular multiplier, roughness drop through PBR · Hiki `Amount 0.0` (puddles present but not
darkening) · gap: whole system · 0.5 ms.

**23. Rain — close** · 1 screen-space pass + ripples · streaks with refraction (`1.85`), opacity
`0.1`, vertical scale `1.85`, plus a wetness trigger · ours: `rain3d.rs` 3-D streaks batched into
one draw, splashes into `ripples.rs` · gap: no screen-space refraction pass · ~0.

**21. PBR — partial** · 0 extra passes · global metallic/roughness/saturation plus separate ambient
and lighting scales, per weather · ours: per-material Bevy PBR derived from the game's gloss ·
gap: no per-weather controls. **Note:** `NVR.ini` applies a `NoPBR` preset to 180+ worldspaces, so
the owner's reference look is largely **non-PBR**. `NoPBR.ini` is not in the config folder — treat
this as an open question (§13).

### P3

**4. BloodLens** — screen blood droplets over `Time` seconds with random placement · Hiki **off** · missing · 0.25 ms.
**8. Coloring** — bleach bypass, per-channel colour curves, effect gamma, fade · Hiki **off** · partial via `imagespace.rs` · folded.
**15. Grass** — density tiers 1–8 (MinGrassSize 20–240, texture threshold 0.2–0.3), wind coefficient, min/max distance · Hiki **off**; ours `grass.rs` + `grass.wesl` already has wind, fade and density from the game INI · **close, no work**.
**13. Flashlight** — post-process cone attached to the weapon, optional shadows · Hiki on, `Angle 37.5, Distance 7000, Dimmer 0.15`, colour `5.6` on the Strip / `1.4` in Default · ours: real shadow-casting spot light · **close, beyond parity**.
**18. LowHF** — low health/fatigue vignette, blur, darkening · Hiki **off** · partial (IMODs) · 0.3 ms.
**28. Skin** — fake SSS with attenuation, thickness, rim, specular power · Hiki **off** · missing · 0.3 ms.
**30. Snow** — screen-space snowflakes · Hiki **off** · missing · 0.3 ms.
**31. SnowAccumulation** — ortho-map snow coverage with sun power · Hiki **off** · missing · 0.5 ms.

---

## 9. Excluded by the owner's constraints

These are **deliberately out of scope**, and the parity matrix above assumes none of them lands.

| excluded | why |
|---|---|
| **DLSS** (`dlss/`, `dlss_download/`) | Temporal upscaling from a lower internal resolution. Violates "native 3024×1964" and "no upscaling". The code may stay; it must not be the default and must not be used for any measurement in this plan. |
| **FSR** (`fsr.rs`, `fsr_*.wgsl`) | Same. Also adds its own RCAS sharpening, which double-sharpens against `post.wesl`. |
| **Frame generation** (`frame_gen.rs`, `fg_presenter.rs`) | Violates "no frame generation". Also doubles presented frames without reducing input latency. |
| **D3D9 path** | NVR is a D3D9 DLL that replaces shaders by name. We are WGPU/Metal. No link exists and none should be built; DX9 is also unavailable on Apple Silicon. |
| **DXVK / D3D9 translation** | Same reason, plus it would put a translation layer between us and the Metal driver — exactly the latency and correctness risk the native renderer exists to avoid. |
| **HDR *output*** (NVR `TonemappingMode 0`, "vanilla — DXVK HDR") | Requires an HDR display pipeline (EDR/scRGB) that is not part of this cycle. Note the distinction: **HDR *rendering*** (linear float targets before tonemap) is required by P0; **HDR *output*** (10-bit/EDR present) is excluded. |
| **NVR's `ForceMSAA`, `ForceReflections`, `ReplaceIntro`** | Host-game hacks with no analogue in a native renderer. |
| **ENB-style post chains** | Not in NVR and not requested. |

Also excluded **for measurement**, not because they are bad: TAA and FXAA. The 120 fps gates are
measured with SMAA or MSAA only, so temporal accumulation cannot flatter a frame time.

---

## 10. Six-step implementation sequence (next work cycle)

Each step is one build, one same-camera A/B, one measurement. Do not stack steps.

### Gate definitions (used by every step)

* **Native:** window 3024×1964, `--upscaler off`, no `--fsr`, no `--dlss`, frame generation off.
  Confirmed in the log line `window: windowed, 3024x1964`.
* **A/B:** the same save, same camera, `--screenshot`, three runs; compare with a perceptual diff.
  Pass = **mean ΔE2000 ≤ 2.0 and p95 ≤ 6.0** over the frame, plus no region (sky / midground /
  foreground) with mean ΔE > 3.0.
* **Frame time:** `--log-frame-times`, vsync **off**, 3 runs, take **median p50**. Pass = p50 ≤
  baseline + the step's GPU budget, *and* process CPU/frame unchanged within 0.3 ms (so a CPU
  regression cannot hide behind GPU headroom).
* **No 120 Hz claim** until the CPU work in `MASTER-PLAN-120.md` lands: today p50 is ~18 ms
  engine-bound, so these are GPU-budget gates.

| step | work | GPU budget | acceptance |
|---:|---|---:|---|
| **1** | **Linear post chain + DICE tonemap + per-weather exposure/gamma/saturation + ImageAdjust tint split.** Make the HDR view unconditional; move SSAO, shafts, bloom, sharpen, grade into linear; add one tonemap pass with the Hiki values as the preset. | **+1.0 ms** | Sunset at Cottonwood Cove and the Strip at night: sky gradient and neon cores match the reference within ΔE; highlights roll off instead of clipping; no banding in the sky. |
| **2** | **Bloom mip chain.** 6 downsample / 5 upsample, 13-tap / 9-tap, per-weather `Strength` / `Blending` / `Passes`; retire the quarter-res LDR bloom; make the glow path the base of the chain rather than a second bloom. | **+1.2 ms** | Lucky 38 / Gomorrah neon: glow falls off over ~6 octaves, no square halo, no grey haze over the night sky (`GLOW_LOW_FREQUENCY_BOOST = 0` behaviour preserved). Sand at noon shows no bloom. |
| **3** | **AO + sharpening parity.** Linear combine, luminance threshold, fog tint; depth-falloff sharpening with clamp and offset. | **+0.4 ms** | Interior corner crop: crevices darken without a grey ring; AO survives behind fog at 4 km; texture noise and sky gradient do not sharpen. |
| **4** | **Contact shadows + POM self-shadow/distance fade.** 5-step screen-space march; 4-tap tangent-space shadow at 2048-unit fade. | **+1.6 ms** | Crate and pillar bases at Goodsprings gain a grounded contact darkening; parallax bricks keep depth at 3 m and go flat by 2048 units; no acne on grazing terrain. |
| **5** | **Atmosphere.** 32-step height fog with sun in-scattering and sky blend; sky scattering term; god-ray mask split and per-weather ray colour. | **+2.8 ms** | Horizon at Novac at 17:00 and the Divide at noon: depth layering matches, sun disc blooms through haze, mountains blend into sky with no seam; no fog inside buildings. |
| **6** | **Interior shadows (4-light tier) + reflection probes.** 1024² cube faces for the 4 nearest lights; 512² RGBA16F probes with mips for env-mapped materials. | **+4.0 ms** | Lucky 38 casino floor: lamp pools cast furniture shadows; chrome and glass pick up a plausible reflection; p50 stays within budget with 4 lights, and the tier degrades to 2 lights under load. |

**If a gate fails:** revert that step's switch to off and keep the previous picture. The switches
already exist for AO, bloom, shafts, SSR, parallax; add one per new step so each can be A/B'd
independently.

**On the total.** The six budgets sum to **11.0 ms**, which is a *ceiling*, not a plan: each is the
worst case at which the step still ships. If the frame budget is tight, steps 5 and 6 are the ones
to defer — they are the two most expensive and the least visible in the Strip/Freeside look the
owner is chasing. Steps 1–4 total **4.2 ms** and carry most of the perceived change.

---

## 11. vsync + AA

### Current state

**`frame_pace.rs`** — `DisplaySync { Off, Vsync, Variable }` (line 61), parsed from
`vsync=0|1|vrr` (`parse`, line ~96). Present mode:

* `PresentMode::AutoVsync` when `vsync()` is true, else `AutoNoVsync` (line 317).
* The explicit fallback helper `vsync_mode()` prefers **`FifoRelaxed`**, else **`Fifo`** (lines
  477–482).
* `Variable` keeps vsync on and requests a frame-rate cap below the refresh rate for VRR
  (`vrr_cap`, line 336); it does nothing if the monitor reports no refresh rate.
* `--no-vsync` (added in `15ff50dec`) removes the 25 ms present slot that made 55 fps present at 40.

**`graphics.rs`** — `ScreenAa { Off, Fxaa, Smaa, Taa }` (line 132) plus `MsaaSetting`
(`Off / 2x / 4x / 8x`), exposed as seven `AA_CHOICES` (line 366): Off, 2x, 4x, 8x, FXAA, SMAA, TAA.
AA is *instead of* multisampling, never on top: when `ScreenAa != Off` the camera gets `Msaa::Off`.
TAA adds `TemporalJitter` + `MipBias` and needs the HDR view.

### What must be tested on this Mac (M2 Pro, 3024×1964, 120 Hz ProMotion)

Run each in borderless fullscreen **and** windowed; record which `PresentMode` the swapchain
actually got (wgpu reports the chosen mode) and the present slot in the frame log.

| # | mode | what to verify |
|---:|---|---|
| 1 | **Fifo** (vsync) | Lands on the 8.33 ms grid at 120 Hz. Below 120 fps it quantises hard: 16.67 (60), 20.83 (48), 25.00 (40). Confirm the engine reports its own cost and the presented interval separately. |
| 2 | **FifoRelaxed** | macOS/Metal support is the question. If unsupported, `vsync_mode()` must fall through to `Fifo`, not panic. Verify tearing behaviour when late. |
| 3 | **Immediate** (`AutoNoVsync`) | Tearing on ProMotion; the mode to use for measurement. Confirm no compositor-added frame in windowed mode. |
| 4 | **Mailbox** | Almost certainly **unsupported on Metal**. Verify the fallback path returns a supported mode rather than a validation error. |
| 5 | **Variable (VRR cap)** | Does `vrr_cap` find the 120 Hz monitor and cap below it? Measure the presented interval distribution: VRR should sit near 8.3–9 ms, not on a fixed grid. Test with the cap at 117 and at 0 (off). |
| 6 | **Windowed vs borderless fullscreen** | macOS composites windowed surfaces; expect +1 frame. Measure both; fullscreen is the only honest 120 fps claim. |

### Recommendation

* **Play default: `Variable` (VRR, cap 117).** On ProMotion it avoids the 8.33 ms quantisation that
  turns a 9 ms frame into a 16.67 ms present, without tearing. Fall back to `Vsync` (Fifo) if VRR
  is unavailable or stutters — which is the base M1 Mac mini test bed, where VRR may not exist.
* **Measurement default: `Off`** (`--no-vsync`) with `--log-frame-times`, reporting engine p50 and
  the present slot as two separate numbers. Never quote an fps from a vsynced run without saying
  which slot it landed on.
* **AA default: `SMAA`.** It is what the reference preset uses (`Shaders.SMAA.Status Enabled = true`,
  luma edge detection), it has no history and therefore no ghosting on foliage or thin geometry,
  and it costs ~0.6 ms at 5.94 Mpx. Keep **MSAA 4x** as the vanilla-comparison option and **TAA**
  explicitly out of the default path (it softens textures while moving, and it cannot be used for
  frame-time gates because it accumulates).
* **Do not** enable FXAA on top of SMAA; the seven-choice list treats them as alternatives.

---

## 12. The seven audited DLL mods → NVR → us

From `/tmp/nvf-dll-audit/REPORT.md`. "NVR effect" is the in-engine equivalent, not a dependency.

| mod | what it actually does | nearest NVR effect | our module | verdict |
|---|---|---|---|---|
| **Shader Loader – NVSE** | Loads loose `Shaders\Loose\*.pso/.vso` DX9 bytecode and registers post-process slots before `IS_EFFECT_VOLUMETRIC_FOG`. No visual content. | — (NVR *is* the shader replacer) | shader asset pipeline, `effect_shaders.rs`, `pipeline_gate.rs` | **not-applicable.** Pure DX9 plumbing. Its only reusable fact is the effect ordering slot. |
| **Real Time Reflections** | 512² RGBA16F cube probes with mips, 3 faces/frame, 500-frame eviction, mask→mip `lerp(0,9,sqrt(mask.a))`, brightness 0.7 indoor / 0.8 outdoor, ambient tint. Its "SSR" is a blurred 128² centre crop on six faces — not SSR. | **Specular** (sky tint/fresnel) + **Water** reflections + **PBR** env | `ssr.rs` (depth-marched, material-masked), `reflection.rs` (planar mirror), `water.rs` | **partial.** We have real SSR and a planar mirror; we have **no environment cubemap probe** (`EnvironmentMapLight` is unused). Gap: probes for surfaces SSR cannot resolve. Turnkey numbers are in the audit §5. |
| **Parallax Shaders – Objects** | POM at 16 steps, height 0.04, min 0.02, 4 self-shadow taps at 0.04, intensity 2.0, fade to 0 at 2048 units. 53 shader variants, no INI, no assets. | **POM** + **Terrain.Parallax** | `nvf-assets/parallax.rs` (8 layers, no self-shadow) | **partial.** Same gap as POM above; this is the source of the 16-step / 4-tap / 2048 numbers. |
| **Climate Control NVSE** | Weather keeps advancing indoors; optional longer transitions (`fWeatherTransMax 5.0`, `fWeatherTransAccel 16.0`). Closed source, no PDB. | — (drives every weather-dependent NVR effect) | `weather_fx.rs`, `sky.rs` | **close.** Behaviour already present; only the long-transition preset is missing. Not a renderer feature. |
| **MoonlightNVSE** | Five moon-phase brightness bands, moon rotation matrix, HSV-value-only colour scaling, night fade. | **Sky** (moon disc / night light) | `sky.rs` `--moonlight` (rebuilt natively, per its header) | **close.** Our phase curve is continuous; the mod uses hard bands. Drop-in if the owner prefers harsher quarters (audit §5). |
| **LOD Fixes and Improvements** | `uiSpecularShine = 65`, alpha-test `128/GREATER`, specular from the normal map's alpha, "always specular" flag. | — (no NVR LOD effect) | `lod.rs` (`LOD_SPECULAR_SHINE = 65`) | **exact** (the value), by construction. |
| **Better Transitions – NVSE** | Door fade 0.2 s, fast travel 0.5 s, fade out before load / in after ready. | — (NVR has no transition effect) | `fade.rs`, `door_fade.rs` | **close.** Timings are the whole feature; no shader work exists in the mod. |

**Cross-cutting:** none of the seven ships a texture, LUT or cubemap. Everything reusable is numbers
and algorithm. The two that matter for this matrix are **Parallax** (POM numbers) and **Real Time
Reflections** (probe numbers, and an explicit warning not to call their fake SSR "SSR").

---

## 13. Open questions and verification limits

1. **`NoPBR` is referenced but absent; `Performance` ships as an optional add-on.** The
   optional **Performance Mode** and **Balanced Mode** downloads define `Performance.ini`:
   Performance disables AO (exteriors and interiors), god rays, **SMAA** and terrain parallax,
   and uses shadow `Quality=1`, `Distance=6000`, no interior light points; Balanced keeps SMAA
   and shadow `Quality=4` but still disables god rays and terrain parallax. `NoPBR.ini` is in
   none of the downloaded files, so the PBR question is unresolved. **Consequence:** treat the
   reference look as PBR-optional/off for the Strip/Freeside; PBR remains a quality tier, not a
   prerequisite. The owner requires AA, so we keep SMAA even though the reference Performance
   preset disables it.
2. **Bevy's default tonemapper** could not be confirmed in-tree: `bevy_core_pipeline` is not
   vendored (only `bevy_pbr`, `bevy_render`, `gpu-allocator`, `wgpu-ffx`, `wgpu-hal`). The code
   sets `Tonemapping::Linear` only on auxiliary cameras, so the main view takes the `Camera3d`
   default. Verify against the exact Bevy revision before writing the tonemap step.
3. **No GPU timings.** `TIMESTAMP_QUERY_INSIDE_ENCODERS` is unsupported on Apple GPUs
   (`HANDOFF`), so every cost in this document is a model, not a measurement. The probes to add
   are per-pass CPU-side command submission plus the existing frame-time log.
4. **Two frame-time regimes exist in the repo and disagree** (`RENDER-FINDINGS.md` 18.04 ms p50
   walking vs `PERF.md` 4.90 ms at 3024×1964 with present free-running). Both are honest; they
   differ in whether the display was presenting. State which one a new number belongs to.
5. **`AO Samples` is vestigial.** Confirmed twice: `#define kernelSize 5` in the shader and
   `Samples = 5 # Not used (currently hardcoded)` in the shipped TOML. Do not build a "samples"
   setting to match NVR — it would be a control that does nothing.
6. **Bloom `Passes = 9`** appears in the Hiki preset Night section while the shipped default says
   `2–8`. Whatever clamp NVR applies at runtime is not visible in the preset; treat 8 as the cap.

---

## 14. Sources

| source | used for |
|---|---|
| `pr0bability/TESReloaded10` @ `86ce118` (shallow clone, `/tmp/nvr-parity`) | all 40 `src/effects/*.cpp`, `src/hlsl/NewVegas/**`, `resource/NewVegasReloaded.dll.defaults.toml`, `License.md` |
| `/tmp/hikikomori/Hikikomori NVR/config/Cartographer/` | `NVR.ini` worldspace routing, `NVRPresets/Default.ini`, `TheStrip.ini`, `Freeside.ini` |
| `/private/var/.../opencode/nvf` (`features`) | `engine/nvforever/src/*.rs`, `*.wesl`, `engine/nvf-assets/src/*` |
| `/Users/dora/Games/NVForever-native/RENDER-FINDINGS.md` | GPU/CPU split, 18.04 ms p50, vsync present-slot note |
| `/Users/dora/Games/NVForever-native/MASTER-PLAN-120.md` | GPU 6.1 ms measured, CPU 15.4 ms, stage gates |
| `/Users/dora/Games/NVForever-native/PERF.md` | 3024×1964 is CPU-bound, +0.39 ms for 5.8× pixels |
| `/tmp/nvf-dll-audit/REPORT.md` | the seven mods, their licences and reusable constants |

**Clean-room note, repeated for emphasis.** NVR is GPL-3.0-or-later. This document is a behavioural
specification for a **clean-room reimplementation** in WESL. Do not copy NVR's HLSL, its
constant-buffer packing, or its C++ into `engine/`. Re-derive the maths from the published
references NVR itself cites (Lottes 2016, DICE, ACES, the iquilezles fog article, the bgolus normal
reconstruction gist) and from the numbers recorded here.
