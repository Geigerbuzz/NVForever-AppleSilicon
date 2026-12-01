# Terrain shading on M2 Pro / Metal: what "terrain layers 575" costs per pixel, and the five wins

Scope: NVForever (Rust, Bevy 0.20.1, wgpu 30), macOS 27.0.1, Apple M2 Pro (10 cores, Metal),
1280×800 unless stated, `--explore --cell Goodsprings --hour 12 --weather NVWastelandClear`,
`--graphics enhanced --sun-shadows` (8000/3, Gaussian filter, MSAA 4×), vsync off, measured by
the parent session at **8.32–8.33 ms mean over 601–602 frames** with
`NVF_FIXED_FRAME_TIME_MS=8.33` [L, `~/Library/Application Support/NVForever/logs/nvforever-20261116-033536-68008.log`].

Repo read-only. No build, no launch, no tracked file changed; the only artifacts are this
report and `reports/patches/terrain.patch`. Tags: **[D]** documented measurement in the tree
(with file:line and the hardware), **[L]** measurement on this Mac, **[I]** inference
(arithmetic or scaling), never presented as measured.

---

## 0. TL;DR

1. **"terrain layers 575" is 575 blended ground *draws*, not 575 textures and not 575 layers
   in one quadrant.** `TerrainCache::layers` (`terrain.rs:135`) is incremented once per
   `(quadrant, layer)` entity spawned in the "blended over it" branch (`terrain.rs:963-964`)
   and is never reset, so it is a session total: at this pose 25 cells × 4 quadrants = 100
   quadrants, i.e. **5.75 blended layers per quadrant**, every one a full-PBR lighting pass
   of the ground under it.
2. **Folding is off on this machine, and that is confirmed, not inferred.** The startup line
   says "the first 6 texture layers of a quadrant are **blended over it, as every layer**
   (render device known)" [L, every log since 03:27:12]. So the 100 base quadrants and the 575
   layer draws are all there is; `cache.folded_quadrants` is 0.
3. **The per-pixel cost of a layer is a full lit fragment**: 1 base-colour sample, 1 normal
   sample, **9 shadow-map comparisons** (Gaussian = Castaño 3×3,
   `vendor/bevy_pbr/src/render/shadow_sampling.wesl:101-145`), plus an MSAA read-modify-write
   of the blend target. A ground pixel at Goodsprings is lit **3.2 times on average**
   (base + 2.2 painted layers, `terrain.rs:22-24`) — ~6.4 texture fetches and ~29 shadow taps.
4. **The whole layer system is worth ~0.4–0.9 ms of the 8.33 at 1280×800** [I: scaled from the
   one documented measurement, `frame-rate-audit.md:1026-1028`, 0.56 ms at 2560×1440 on an
   RTX 3070], not the 1.5–3 ms guessed in `exp-culling.md` §2.B. That is a 5–10 % frame, and
   ~1.0–2.3 ms under the 2.57× contention multiplier of `exp-quality-budget.md` §5.
   **One launch settles it**: the patch's `NVF_PLAY_TEST_TERRAIN_LAYERS=base` draws no layer
   at all (ceiling measurement, §6.2 R0).
5. **Order of wins** (§4): (0) stop the layers casting shadows — they are coplanar with the
   base, which already writes the same depth — one line, *zero* visual change (time saving
   unproven: the engine's own census suggests the terrain is largely out of the cascades
   already); (1) fold the first six layers into the base's draw **without bindless** (the plain
   13-texture layout already exists and fits Metal's 96 sampled textures/stage); (2) make the
   folded shader stop sampling layers whose opacity is 0, with explicit gradients; (3) drop the
   faintest layers and triangles at build time; (4) a distance budget (top two layers beyond
   D); (5) bake the far field; (6) cap the layers.
6. **The fold is genuinely gated on bindless — but the switch that turns bindless off may now be
   obsolete.** `folds()` → `material_uses_bindless_resources` → the derive's
   `bindless_supported`, which requires `WgpuFeatures::TEXTURE_BINDING_ARRAY` (and, for the
   extension's data array, `BUFFER_BINDING_ARRAY`); the engine disables both on Apple
   (`dlss/mod.rs:1043-1047`, commit 1b75f5d) because wgpu-core refuses a bind group holding both
   a binding array and a **uniform** buffer — which happened when the extension fell back to
   non-bindless at 512 slots while `StandardMaterial` stayed bindless. **The same commit lowered
   both Apple limits to 64** (`terrain.rs:181`, `nif_material.rs:414`), so at 64 slots
   `bindless_supported` is true for both and the uniform is replaced by the data *array* at
   binding 101 — the stated cause is gone. So: re-enable the two features on Apple, launch, and
   look for a wgpu validation error; if it is clean, the fold turns itself on (§5). Patch B
   (no bindless at all) is the fallback if it is not.

---

## 1. What the number counts (Q1)

### 1.1 The counter

| Fact | Where |
|---|---|
| Field `TerrainCache::layers: usize`, doc "so far" | `terrain.rs:135` |
| Incremented once per spawned layer child, in the blended branch only | `terrain.rs:963-964` |
| Never assigned anywhere else (no reset on unload) | grep: only `+= 1` and the overlay read |
| Printed in the overlay as `terrain layers {n}` | `main.rs:2215`, `main.rs:2221` |

So 575 is: **the number of blended layer *draws* spawned since start**, over all quadrants of
all cells streamed so far. At the start pose it is the 25-cell ring (radius 2, `main.rs:260-263`)
— `575 / 100 = 5.75` layers per quadrant. It excludes the base quadrants (100) and the folded
quadrants (0 here). Contrast: `cache.folded_layers` counts layers that went *into* a folded
draw (`terrain.rs:948-949`), and `cache.overflow_layers` counts the layers past the fold
(`terrain.rs:973-979`); both are 0 on this build.

It is **not** a count of unique textures: `cache.layer` is keyed by `(texture path, rank)`
(`terrain.rs:585-603`), so the same LTEX drawn as the 1st layer in one quadrant and the 3rd in
another is two materials and two draws. The view holds on the order of 10–20 distinct
landscape textures [I: `world.md:172` reports the ten LTEX of three Goodsprings-area cells].

### 1.2 Layers one pixel can be shaded with

There is **no cap in the code**. `quadrant_layers` returns every non-base layer of the
quadrant in `layer` order (`terrain.rs:857-862`), and `spawn_terrain` draws each one
(`terrain.rs:958-969`). The data sets the bound: the GECK is commonly said to allow **8 alpha
layers per quadrant** [hypothesis, `docs/design/editor.md:977`]; the fold only ever takes 6
(`FOLDED_LAYERS`, `terrain.rs:152`), the rest blend.

| Case | Lit surfaces over one pixel | Texture fetches | Shadow compares | Blend RMWs |
|---|---|---|---|---|
| Typical ground pixel (2.2 painted layers, `terrain.rs:22-24`) | 3.2 | 6.4 | 28.8 | 2.2 |
| **Worst case today** (base + 8 layers) | **9** | **18** | **81** | **8** |
| Worst case after the fold (base + 6 folded + 2 blended) | 3 (1 folded pass, 2 blended) | 13 + 4 | 27 | 2 |

The 2.2 average is *painted layer triangles per base triangle* over 50 cells
(224,778 / 102,400, `frame-rate-audit.md:942-944`). Painted patches overlap rather than tile,
so it is also a fair estimate of overdraw.

---

## 2. Branches and samples (Q2)

### 2.1 Today (folds off): no loop at all — N draws

A layer is not a branch in a shader; it is **one more `MeshMaterial3d<NifMaterial>` entity**
with `alpha_mode: Blend` and a depth bias by rank (`terrain.rs:591-599`), spawned as a child of
the cell (`terrain.rs:961-963`). Its mesh is the quadrant's painted triangles
(`quadrant_mesh`, `terrain.rs:678-697`): the vertex shader transforms 289 vertices, the
rasteriser covers only painted triangles, and each covered fragment runs the **whole**
`nif_fragment` (`nvf-assets/src/nif_material.wesl:465`): `pbr_input_from_standard_material`
(1 base-colour + 1 normal sample), alpha test/falloff, `apply_pbr_lighting` (9 shadow compares
for the sun, `apply_pbr_lighting` in `vendor/bevy_pbr/src/render/pbr_functions.wesl`), the
ambient-specular subtraction (`nif_material.wesl:589-620`), then the blend.

There is no per-layer *branch*; there is per-layer *shading*, and the GPU pays it `1 + 2.2`
times per ground pixel.

### 2.2 The folded shader (dormant here): a uniform loop that reads everything

`terrain.wesl:404-417` is the plain folded path:

```wgsl
for (var k = 0u; k < min(counts.x, 6u); k += 1u) {
    let texel = layer_diffuse(k, in.instance_index, uv);          // 1 sample
    let share = saturate(opacity[k]) * texel.a;
    @if(VERTEX_TANGENTS) if (counts.y & (1u << k)) != 0u {
        layer_n = apply_normal_mapping(..., layer_normal(k, ...)); // 1 more
    }
    colour = mix(colour, texel.rgb * tint * standard.base_color.rgb, share);
```

- The loop bound `counts.x` is per-material (uniform), so control flow is uniform and the
  samples' implicit derivatives are legal — but **every fragment of the quadrant samples every
  folded layer's two textures, even where that layer's opacity is 0**. This is stated as the
  reason the fold only bought 0.2 ms on the 3070: "the folded shader samples every layer's two
  textures over the whole quadrant" (`frame-rate-audit.md:949-950`).
- The only per-layer branch is on the normal-map bit (`counts.y`), still uniform.
- Height blending (`terrain.wesl:418-457`) keeps every layer's texel and adds a **reference read
  per contributing texture** (`base_reference` / `layer_reference`, up to 7 more), and the
  anti-tiling path (`terrain.wesl:458-534`) multiplies each texture by up to **three offset and
  rotated taps** (Hex3) — up to 18 diffuse + 18 normal fetches per pixel with 6 layers. Both
  switches are off in every preset (`graphics.rs:235-237`); never turn either on together with
  the fold on this GPU without reading §2.3.

### 2.3 Sample arithmetic

Assumptions: 1280×800 = 1.024 Mpx; native 3024×1898 = 5.740 Mpx
(`exp-quality-budget.md` §0.3); ground covers **55 %** of the frame at this pose [I — the
acceptance screenshot can measure it exactly by counting sky]; 2.2 painted layers per ground
pixel [D].

| Path | tex fetches / ground px | shadow taps / ground px | @1280×800 (563k ground px) | @native (3.16M ground px) |
|---|---|---|---|---|
| **Blended today** (base + 2.2) | 6.4 | 28.8 | 3.6 M + **16.2 M taps** | 20.2 M + **90.8 M taps** |
| **Folded, as written** (6 unconditional) | 13 | 9.0 | 7.3 M + **5.1 M taps** | 41.1 M + **28.4 M taps** |
| **Folded + per-pixel skip** (2.2 read) | 5.4 | 9.0 | 3.0 M + **5.1 M taps** | 17.0 M + **28.4 M taps** |
| + height blend | + ≤7 refs | 9.0 | — | — |
| + anti-tiling (Hex3) | ×3 on 13 | 9.0 | — | — |

Two consequences:

- **The fold alone does not reduce texture fetches — it doubles them.** It wins by cutting the
  shadow taps 3.2× and the blend traffic 2.2×. On a GPU that is bound by shadow-map bandwidth
  that is a clear win; on one bound by texture fetch it can lose. This is why the win must be
  "fold **and** skip", and why the 6-layer fold measured only −0.2 ms on the 3070.
- **MSAA 4× does not multiply these counts** for terrain: the ground is contiguous, so the
  fragment shader runs once per pixel and covers all four samples [I — standard MSAA
  behaviour; it *does* multiply the blend bandwidth below].

Blend bandwidth, the third term: each blended layer on the `enhanced` (HDR) target is an
RGBA16F MSAA read+write = 4 samples × 8 B × 2 = 64 B per pixel. 2.2 layers over 563k px ≈
**79 MB per frame** [I]; on this GPU's ~200 GB/s that is ~0.4 ms of pure bandwidth, which is
the same order as the whole measured layer cost. The fold writes the ground once.

---

## 3. What it actually costs here (the anchor)

The only measured number in the tree, and its hardware:

| Measurement | Value | Where |
|---|---|---|
| Terrain texture layers, 2560×1440 (3.69 Mpx), 4× MSAA, RTX 3070, Goodsprings noon | **0.56 ms** | `frame-rate-audit.md:1026-1028` [D, 2026-11-10] |
| … blend → fold 4 layers, FXAA | 6.39/6.32 → 6.17/6.13 ms (−0.20) | `frame-rate-audit.md:945-948` |
| … fold 4 → fold 6 (fifth and sixth layers) | −0.18 ms | `frame-rate-audit.md:998-1006` |
| … screenshot folded vs blended | 0.07 % of pixels > 24/255, 0.6 % > 8/255 (4 layers); 0.25 % > 24/255 (6) | same |
| Sun-shadow sampling alone (Gaussian, 9 taps) | ~0.5 ms of 1.3 at 1440p | `frame-rate-audit.md:1024-1026` |
| This Mac, same scene, 1280×800 | 8.16 ms/Mpx, intercept ≈ 0 | `exp-quality-budget.md` §0.3 [L] |

Scaling: 0.56 ms / 3.69 Mpx = 0.152 ms/Mpx on the 3070. That card's *marginal* cost is ~1.5
ms/Mpx (5.9 ms at 1280×720 minus a ~4.5 ms fixed term; 9.4 ms at 1440p), so the M2 Pro's
marginal cost is ~5.4× the 3070's. Terrain layers here ⇒ 0.152 × 5.4 ≈ **0.82 ms/Mpx, i.e.
0.84 ms at 1.024 Mpx**. The band I use is **0.4–0.9 ms** (the scaling factor is an inference,
and the 3070 run's layer count per quadrant is not recorded). Central estimate **0.6 ms**.

That is the *ceiling* for everything in §4. Folding + skipping should recover most of it
(the fold alone recovered 68 % of the same measurement on the 3070: 0.38 of 0.56 ms), i.e.
0.35–0.60 ms; the faint cutoff adds 0.05–0.15; the shadow-caster line 0.00–0.05.

**This is 7× smaller than `exp-culling.md` §2.B's "1.5–3 ms" estimate.** That estimate was made
before reading the one measurement that exists, and it predates `#1886` (layers drawn only
where they paint), which cut the blended cost substantially. Anyone planning the round from
that number should run R0 (§6.2) first: one launch replaces the whole band with a measurement.

---

## 4. The wins, in order

All hooks are in `engine/nvforever/src/terrain.rs` unless stated. "Expected ms" is at 1280×800
with the 8.33 setting; all values [I] except where a [D]/[L] anchor is given.

### 4.0 Stop the layers casting shadows — one line, zero picture change

| | |
|---|---|
| Hook | `terrain.rs:963` (layer child spawn) |
| Change | add `bevy::light::NotShadowCaster` to the tuple |
| Expected | **0.00–0.05 ms** [I] |
| Visual risk | **none**: a layer's triangles are the base's own triangles at identical positions (`folded_mesh` test asserts byte-equal positions/normals/UV, `terrain.rs:1043-1047`), so the base already writes exactly that depth into every shadow map. Removing the duplicate also removes a coplanar z-fight in the maps. |

Why it is first: one line, no possible change to the picture, and it makes the fold's
shadow-side saving legible. **How many of the 575 are actually in a shadow pass is not
established**: the engine's own census prints `[17, 162, 920]` casters and, in the far cascade,
"other meshes (terrain, trees, LOD, effects) **39**" [L, 03:54:37] — 920 casters of which 881 are
placed references' shapes. Either the terrain is already mostly out of the cascades at this pose
(the slice-hull clip, `sky.rs:1542-1569`), or the counting does not see it. So treat A as a
*free correctness* change whose time saving is unproven: if R3 (§6.2) shows no difference, the
terrain was never casting. (It should still be kept: coplanar shadow geometry is the classic
source of acne, and the line is what makes a later fold's shadow budget honest.)

### 4.1 Fold the first six layers without bindless — the main win

| | |
|---|---|
| Hooks | `terrain.rs:484-493` (`folds()`); the plain layout already exists at `terrain.rs:200-227` and `terrain.wesl:88-101, 185-192` |
| Change | `folds() = bindless \|\| max_sampled_textures_per_shader_stage >= 20 && max_samplers_per_shader_stage >= 6` (patch hunk B) |
| Effect | 575 blended draws → 0 at this pose (100 folded base quadrants), 1 lighting pass per ground pixel |
| Expected | **0.35–0.60 ms** [I: the 3070's −0.38 ms for 4 then 6 layers, ×5.4 per-pixel scaling = 0.57 ms/Mpx → 0.57 ms; the band allows the scaling to be off] |
| Visual risk | **documented and small**: surfaces are blended then lit, where lit colours used to be blended. On the 3070 that differed on 0.07 % of pixels by >24/255 (4 layers) and 0.25 % (6) — blend zones of normal maps, no geometry change. Seams: none (same mesh). Popping: none. |
| Risk that is not visual | **the folded shader has never been compiled on this machine.** With `folds()` false no `TerrainMaterial` is ever added, so no pipeline exists; the non-bindless folded path is dead code here. Expect the first run to surface shader/layout errors rather than a picture. Budget one smoke run before measuring. |

Metal room: `max_sampled_textures_per_shader_stage` = **96** on macOS
(`vendor/wgpu-hal/src/metal/adapter.rs:847-853`), `max_samplers` = 16 (`:1418`); the folded
material needs 13 extension textures + StandardMaterial's 6 = 19 and 6 samplers. The WebGPU
floor is 16 textures, which is what the check keeps out.

Cost side: each distinct `(base, six layers)` tuple becomes its own material bind group
(`terrain.rs:560`), so ~20–40 batch sets appear where 575 draws vanish. On the 3070 that was
inside the measured win.

### 4.2 Make the folded shader skip layers it cannot see

| | |
|---|---|
| Hook | `terrain.wesl:404-417`, plus a gradient variant of `layer_diffuse` (`:173-193`) |
| Change | take `dpdx(uv)`/`dpdy(uv)` once, before the loop, and sample with `textureSampleGrad` scaled by `exp2(view.mip_bias)`; `if (saturate(opacity[k]) <= cutoff) { continue; }` |
| Effect | 13 → ~5.4 fetches per ground pixel (§2.3); the fold's extra reads disappear |
| Expected | **0.10–0.25 ms on top of 4.1** [I] |
| Visual risk | a **contour line** where the interpolated opacity crosses the cutoff inside a fade band. Keep the cutoff at 2–4/255 so the line is ≤1/255 of the output; or scale the share smoothly over ±2× the cutoff (keeps the read, loses the saving). |

Why it needs explicit gradients: naga rejects an implicitly differentiated `textureSampleBias`
inside non-uniform control flow, and the per-vertex opacity is interpolated. The anti-tiling
path already does exactly this (`terrain.wesl:245-257, 464`), which is the pattern to copy.
Sketch in `terrain.patch` §E — not diffed, because it is the first compile of that shader
configuration and deserves to be cut against a working 4.1.

### 4.3 Drop the faintest layers and triangles at build time

| | |
|---|---|
| Hooks | `terrain.rs:857-862` (`quadrant_layers` call sites), `terrain.rs:685` (the `paints` closure), `terrain.rs:889` (`stitch_layers`) |
| Change | (a) a layer whose **peak** opacity over the quadrant is < 5/255 is not drawn nor folded, **except** one the cell merely inherited from a neighbour to close an edge seam; (b) a triangle whose three corners are all ≤ 1/255 is not built |
| Effect | fewer draws (each removed layer is one lit pass over its painted triangles) and less geometry |
| Expected | **0.05–0.15 ms** [I]; draw count 575 → unknown, the patch logs the census in one line |
| Visual risk | a uniform ≤2 % tint loss over a faint wash — invisible in a still, and *not* a seam (that is why the stitched layers are exempt). The triangle cutoff is at the 8-bit quantum. |

This is the cheapest form of "threshold" because it needs no shader branch at all: the
decision is made once per layer, at load. It also shrinks the folded material's layer count,
which is what makes 4.2's skip cheaper still.

### 4.4 A distance budget: two layers past D, none past D2

| | |
|---|---|
| Hooks | `spawn_terrain` (a distance component per quadrant) + a small system that swaps `MeshMaterial3d` with hysteresis, the pattern `fades.rs` / `draw_distance.rs` already use; `folded_material` keyed by layer count already exists |
| Change | beyond ~2,000 units fold only the **two** layers with the largest peak opacity; beyond ~6,000, the base only |
| Expected | **0.05–0.15 ms** [I] at this pose if a good part of the ground is far (the acceptance screenshot can measure the split); much more at Novac/Strip vistas |
| Visual risk | **popping** at the swap distance (15 % hysteresis is enough: the ground itself does not move, only the camera does); colour shift where the dropped layers carried the average colour. Bound it: at 2,000 units a 512² texture over a 256-unit repeat is at mip ~2–3, so a layer's contribution is its mip-averaged colour × opacity — dropping a layer of peak 10 % shifts that ground by ~10 % of the two textures' average difference, i.e. a few levels. Use the *existing* per-quadrant peak ordering so the dropped ones are the weakest. |

This is the honest version of "skip layers at distance": don't delete all of them (the
average colour is the point of a landscape layer at distance), keep the strongest two.

### 4.5 Fold the far field into a precomputed texture

| | |
|---|---|
| Hooks | the LOD bake already does this for unloaded cells: `lod.rs` writes `x-12.y-12.diffuse.dds` + `.normals.dds` per chunk into `~/Library/Application Support/NVForever/cache/lod/…` (observed on this machine); a per-quadrant bake would reuse that path at 512²/quadrant |
| Change | a quadrant past D2 is drawn with a single standard material whose base-colour texture is its base+layers composited once at load |
| Expected | **0.05–0.2 ms** at this pose [I]; it makes far ground exactly as cheap as the LOD ring |
| Visual risk | **softness**: a 512² texture over 1,024 units is 0.5 texel/unit against the source's 2 texels/unit; fine past ~2,000 units, visibly mushy before. Needs 1024² (4 MB/quadrant, 400 MB for the ring [I]) or a per-cell atlas to be safe. Bake cost: one GPU composite per cell load, inside the existing streaming budget. |

Heaviest change, smallest incremental win at this pose — do it only if 4.4 proves the far
ground dominates.

### 4.6 Lower-resolution shading at distance / reduce the max layers

Two variants of the same idea, both last resorts:

- **A second material for far quadrants** (lower-res normals, no per-layer normals) is 4.4 with
  more machinery and the same popping risk. Do 4.4 first.
- **A hard cap** (drop the weakest layer whenever a quadrant has more than N) changes authored
  data and needs the weakest-first rule the editor describes (`editor.md:977-980`). Only if the
  census (4.3) shows quadrants routinely above 6: at Goodsprings "up to 6 layers a quadrant
  were seen" [D, `frame-rate-audit.md:944`], so the cap would cost the picture and save almost
  nothing here.

---

## 5. Is the fold genuinely gated on bindless? (Q4)

**Yes, and the gate is a wgpu rule, not a Metal limit.** The chain, exactly:

1. `TerrainMaterials::folds()` returns `material_uses_bindless_resources::<TerrainMaterial>(device)`
   (`terrain.rs:490`).
2. `ExtendedMaterial::bindless_supported` = base **and** extension (`vendor/bevy_pbr/src/extended_material.rs:181-183`),
   and `material_uses_bindless_resources` also needs a slot count > 1
   (`vendor/bevy_render/src/material_bind_groups.rs:2198-2205`).
3. The `AsBindGroup` derive generates `bindless_supported` as
   `device.features().contains(TEXTURE_BINDING_ARRAY)` **and**
   `limits.max_binding_array_sampler_elements_per_shader_stage >= samplers × slots`
   (bevy_render_macros 0.20.1, `src/as_bind_group.rs:989-1005`; the macro crate is from the
   registry, not vendored).
4. On Apple that feature is **not requested**: `dlss::render_plugin()` adds
   `TEXTURE_BINDING_ARRAY | BUFFER_BINDING_ARRAY` to `disabled_features` (`dlss/mod.rs:1043-1047`),
   and commit `1b75f5d` says why: *"wgpu refuses a bind group with both a binding array and a
   uniform buffer and NifSurface's extension uniform shares the group with StandardMaterial's
   arrays."* Both extensions declare that uniform: `#[data(50, TerrainLayersUniform, binding_array(101))]`
   (`terrain.rs:177`) and `#[data(50, NifSurfaceUniform, binding_array(101))]`
   (`nvf-assets/src/nif_material.rs:405`).
5. Confirmed at runtime: "the first 6 texture layers of a quadrant are **blended over it, as
   every layer** (render device known)" — `terrain.rs:491`, logged in every run on this Mac
   [L].

So the committed **64-slot limits** (`terrain.rs:181-182`, `nif_material.rs:414-415`, chosen so
13 × 64 = 832 fits the 1,024 sampler-array elements) are **inert** while the feature switch
stands — and they are probably what makes the switch unnecessary, because they remove the
condition the commit describes. What the derive's check needs at 64 slots, per type:

| Type | Slots | Check | At 64 |
|---|---|---|---|
| `StandardMaterial` | `Auto` → 64 on macOS | 6 samplers × 64 = 384 ≤ 1024 | ✓ |
| `NifSurface` | `limit(64)` | 3 × 64 = 192 ≤ 1024 | ✓ |
| `TerrainLayers` | `limit(64)` | 13 × 64 = 832 ≤ 1024; needs BUFFER_BINDING_ARRAY for its data array at 101 | ✓ |

With all three bindless, the material group holds texture **arrays** and **storage arrays**
(binding 101), and no uniform: the failure mode in `dlss/mod.rs:1032-1038` cannot occur. The
inference is mine [I], but it is cheap to test — see Route A.

### What it would take on Metal

**Route A — try the switch first (one line, one launch).** Delete the `disabled_features` on
Apple (`dlss/mod.rs:1043-1047`) — or add a test aid that leaves it `None` — and launch. Three
outcomes:
- a clean run: bindless is on, `folds()` is true, the 575 blended draws become 100 folded ones,
  and NIF materials share slabs again (the Windows numbers for that are 16.5–17.3 → 6.4–6.6 ms
  per frame with shadows, `graphics-enhanced.md:866-870`). Measure with R1/R2 (§6.2).
- a `validate_binding_arrays` error: the commit's failure is still there, and the error names the
  group; fall back to Route B.
- a clean device but a wrong picture: then something in the bindless shader paths (which no Mac
  has run) is broken; bisect with `NVF_PLAY_TEST_TERRAIN_LAYERS=blended` and the NIF materials'
  own switch, if any.

Risk beyond terrain: at 64 slots each slab holds 64 materials, and the engine animates many
material values per frame (hour-driven emissive, falloff), so slab uploads become more frequent
but each is 8× smaller than at 512. `streaming-hitches.md` §3.1 measured smaller slabs as
*better* on Windows (30–40 % less render-graph time going 2048 → 512); 64 is below anything
measured, so it is an experiment, not a certainty.

**Route B — fold without bindless at all (patch B).** If Route A fails: `TerrainLayers` already
declares its 13 textures as plain slots (`terrain.rs:200-227`) and `terrain.wesl` has the
`@if(!BINDLESS)` reads (`:88-101, 185-192`). macOS Metal allows 96 sampled textures and 16
samplers per stage; the folded group needs 19 and 6. This is a gate change plus a log line, and
it recovers the fold without touching the device. Cost: one material per distinct layer set
instead of one slab (more batch sets, inside the measured 3070 win).

**Route C — if neither can land this round.** The 64-slot limits stay committed (they are what
Route A needs), `folds()` stays false, and the only terrain wins left are 4.0, 4.3 and 4.4 —
which need no bindless at all. That is the fallback plan of record.

---

## 6. Measuring it

### 6.1 The setting under test

The 8.33 run is `--graphics enhanced --sun-shadows`, 8000/3 cascades, MSAA 4×, HDR glow on
(the log line names `ambient occlusion, longer shadows, bloom, light glow, sharpening, 16x
anisotropic filtering, sun shafts, screen-space water reflections; sun shadows to 8000 in 3
cascades`). Reproduce that exactly, plus the two determinism aids:

```
NVF_FIXED_FRAME_TIME_MS=8.33 NVF_TEST_RUN_UNFOCUSED=1 \
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear \
  --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 \
  --graphics enhanced --sun-shadows --msaa 4
```

Without `bench.sh`, the same arguments go straight to the game binary with its schemas
(`--esm-schema schemas/fnv --nif-schema schemas/nif`), as `tools/release/nvforever.sh` does.
Read the **8–12 s and 12–16 s** windows (`--log-frame-times 4`); discard the load window
(`exp-quality-budget.md` §4.1). Take `terrain layers`, `quadrants without base` and the startup
`terrain: the first N texture layers …` line from the same log.

### 6.2 The runs

| # | Run | What it answers |
|---|---|---|
| **RA** | the same binary with `dlss/mod.rs:1043-1047`'s `disabled_features` removed, no terrain patch | **whether bindless runs on Metal at all** (§5 Route A): a clean log means the fold (4.1) and NIF batching are both available; a `validate_binding_arrays` error means Route B |
| **R0** | `NVF_PLAY_TEST_TERRAIN_LAYERS=base` (patch, §D) | **the ceiling**: the whole layer system's cost, in one launch. Do this first; it replaces §3's band with a number. |
| R1 | as 6.1 (patch applied, no aids) | the new baseline; also the first compile of the folded shader — check the log and one screenshot before measuring |
| R2 | `NVF_PLAY_TEST_TERRAIN_LAYERS=blended` | isolates the fold (4.1) against R1 |
| R3 | R1 with the `NotShadowCaster` line removed | isolates 4.0 |
| R4 | R1 + `NVF_PLAY_TEST_TERRAIN_FAINT=0.02` / `0.05` | the faint cutoff sweep (two runs), plus the one-line census in the log |
| R5 | R1 with 4.2 applied | the per-pixel skip |

Run R1 twice (first and last) as the drift check: if the two differ by >0.3 ms the machine
moved and only differences measured inside one run (or an A/B/A triple) count
(`exp-quality-budget.md` §4.1).

### 6.3 Pixel-diff acceptance

Screenshots are deterministic under `NVF_FIXED_FRAME_TIME_MS=8.33` (the virtual clock is fixed,
and MSAA 4× has no jitter — **do not use TAA** for this, its jitter differs per frame). Pin the
camera with `--pos` and use the same pose for before/after:

```
NVF_FIXED_FRAME_TIME_MS=8.33 NVF_TEST_RUN_UNFOCUSED=1 \
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear \
  --no-sound --no-music --size 1280x800 --graphics enhanced --sun-shadows --msaa 4 \
  --pos <x>,<y>,<z> --screenshot /tmp/terrain-before.png --screenshot-delay 6
```

Three poses: the start view, the ground under the player (near layers, where banding would
show), and a shadowed slope (where 4.0 could show if the premise were wrong). **First measure
the noise floor**: shoot the same build twice and diff them. The virtual clock advances one
fixed step per frame, but the number of frames before the shot depends on load, so clouds,
grass sway and any time-driven material can differ by a few levels between runs; a change whose
diff is no larger than that floor proves nothing. `sips` is on every Mac, so no image library is
needed:

```sh
sips -s format bmp /tmp/terrain-before.png --out /tmp/before.bmp >/dev/null
sips -s format bmp /tmp/terrain-after.png  --out /tmp/after.bmp  >/dev/null
python3 - <<'PY'
import struct
def load(p):
    d = open(p,'rb').read(); off, = struct.unpack_from('<I', d, 10)
    w, h = struct.unpack_from('<ii', d, 18); bpp, = struct.unpack_from('<H', d, 28)
    assert bpp == 24 and struct.unpack_from('<I', d, 30)[0] == 0, (p, bpp)
    stride = (w*3 + 3) & ~3; rows = []
    for r in range(abs(h)):
        s = off + r*stride if h < 0 else off + (abs(h)-1-r)*stride
        rows.append(d[s:s+w*3])
    return w, abs(h), rows
w, h, a = load('/tmp/before.bmp'); _, _, b = load('/tmp/after.bmp')
n = w*h; over8 = over24 = worst = 0
for ra, rb in zip(a, b):
    for i in range(0, w*3, 3):
        d = max(abs(ra[i+k]-rb[i+k]) for k in range(3))
        worst = max(worst, d); over8 += d > 8; over24 += d > 24
print(f"{w}x{h}: {over8/n:.3%} > 8/255, {over24/n:.3%} > 24/255, worst {worst}")
PY
```

Acceptance thresholds, anchored on the documented fold comparison (0.07 % > 24/255 at four
layers, 0.25 % at six; `frame-rate-audit.md:945-948, 998-1006`):

| Change | pass | investigate | reject |
|---|---|---|---|
| 4.0 (shadow casters) | **0 pixels differ** | any difference at all | — (if it differs, the coplanarity premise is wrong) |
| 4.1 (fold) | ≤0.30 % > 24/255, ≤2 % > 8/255 | 0.3–0.6 % / 2–4 % | >0.6 % > 24/255, or any straight line of differing pixels (seam) |
| 4.2 (skip), cutoff 2–4/255 | ≤0.15 % > 24/255, and **no closed contour** in the diff | contour visible at 100 % zoom | contour visible at 1× |
| 4.3 (faint cutoff) | ≤0.05 % > 24/255; differences must be *broad and low-amplitude*, never thin lines | — | any thin line (a dropped stitched edge) |

A pixel diff alone cannot see banding; for 4.2/4.3 also flip between before/after at the same
pose and look at the fade bands of the ground (south slope at the start view).

---

## 7. What this round does not do, and the honest numbers

- **No build, no launch, no tracked-file edit.** All [L] numbers are read from logs the parent
  produced; all code claims are read-only citations; every ms in §4 is [I] except the 3070
  anchors in §3.
- **The 55 % ground coverage is an assumption**, and the ceiling (R0) is the only way to remove
  it from the arithmetic.
- **The folded shader is dead code on this machine today.** Whether it compiles and looks right
  under WESL's non-bindless configuration on Metal is unknown; the tree has never exercised it
  here. Budget one run for that, and treat 4.1 as "unproven until R1".
- **The bindless switch is the one thing this report cannot settle by reading.** The 64-slot
  limits look like they remove the cause of `dlss/mod.rs`'s disable, but only a launch shows
  whether wgpu still refuses the group. If it does not refuse, the biggest win of the round is
  not terrain at all — it is NIF batching, with terrain's fold as a side effect.
- **Not investigated further:** whether `--shadow-filter=hardware` (1 tap instead of 9,
  `graphics.rs:270`) combined with the fold is a better trade here than on the 3070 (where it
  was noise, `graphics-enhanced.md:765-773`); and the base quadrant's own material, which after
  the fold is the largest remaining per-pixel terrain term and is not addressable without
  bindless/no-material work.
