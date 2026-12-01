# exp-culling — drawing less at Goodsprings (Apple/Metal)

Subagent experiment. Repo at `…/opencode/nvf`, read-only. **Nothing was built, run or
launched; no tracked file was touched.** Patches are sketches:
`reports/patches/culling.patch`.

Target: Goodsprings 1280×800, 20.84 ms/frame, M2 Pro, Metal. Loading line for that view
(from `main.rs:2480`, `--screenshot` path, and the overlay at `main.rs:2214`):

```
cells 25, refs drawn 1948 (animated 97, doors 12, … posed 4), disabled 25, not drawn 86,
shapes 3590, models 532, terrain layers 575, quadrants without base 0, water 25,
LOD chunks 45, blocks 141, trees 1731, lights 8, grass 20538 plants (13006 in range, 6 types)
```

Confidence tags: **[observed]** = code or a log/doc in the tree says it (file:line);
**[inference]** = my arithmetic or estimate, not measured; **[hypothesis]** = a guess about
how it behaves on this machine.

---

## 0. Corrections to the brief (read this first)

Five premises in the mission do not hold on this tree; three of them change the answer.

1. **Bevy 0.20 *does* have occlusion culling, and this repo already vendors it.**
   `engine/vendor/bevy_render/src/occlusion_culling/mod.rs:44-84` — two-phase
   hierarchical-Z, enabled per view by inserting one component; the plugin is already
   added by `RenderPlugin` (`vendor/bevy_render/src/lib.rs:417`). The cost of "Hi-Z" here
   is one line plus a measurement, not a renderer rework. See §3.
2. **`cell_buffer.rs` is not a draw buffer.** It is the AI's *process-level* cell buffer
   (`GetBufferedCells`, `uExteriorCellBuffer=36`) — `cell_buffer.rs:1-28`. There is no
   per-frame cell rebuild to amortise. The streaming rebuild budget Sodium calls a "chunk
   rebuild budget" already exists and is tuned: `world.rs:478` `SPAWN_BUDGET = 3 ms`,
   `world.rs:666` `TAKE_IN_BUDGET = 2 ms`, `lod.rs:347` `REBUILD_BUDGET_MS = 4.0`,
   `treelod.rs:37` `CELLS_PER_FRAME = 24`, `lod.rs:336` `BAKES_PER_FRAME = 2`,
   `world.rs:672` `UPLOAD_BYTES_PER_FRAME = 24 MiB`. **No win is available there** — it is
   already done.
3. **There is no "one draw per shape" problem.** Bevy 0.20 batches by (pipeline, mesh) and
   issues multi-draws through GPU preprocessing: the whole opaque pass at Goodsprings is
   "about 33 multi-drawn sets" (frame-rate-audit.md:493ff, §2065). The engine has no
   instancing path and does not need one; what costs is *instances* (per-view binning, one
   vertex pull each), *batch sets* (one compute dispatch each), and *pixels*.
4. **The 20.84 ms is almost certainly GPU-bound, not submission-bound.** Resolution costs
   4-5 ms/MP, the same scene runs 5.2 ms on a 4070 (§10 result table), and the render
   thread's per-view encoder cost that dominates Vulkan (§"What the submission costs") is
   not the Metal path. So: changes that only reduce CPU draw calls buy ~nothing; only
   *less geometry* and *less fill* buy milliseconds. I flag that per change below.
5. **"Bindless is off on Apple" describes HEAD, not necessarily the build that was
   measured.** The working tree carries an uncommitted change that re-enables bindless on
   Apple at `limit(64)` for both engine materials
   (`nvf-assets/src/nif_material.rs:414`, `nvforever/src/terrain.rs:181`), which is the
   correct root fix for the layout mismatch — see the sibling audit
   `reports/metal-audit.md` R2 and `reports/bindless-layout.md`. That flips
   `TerrainMaterials::folds()` (it is gated on `material_uses_bindless_resources`,
   `terrain.rs:490`) and therefore changes what `terrain layers 575` means. §1.4 covers
   both cases and how to tell them apart in one log line — this is the single largest
   uncertainty in this report.

---

## 1. What is culled today, and what is not

### 1.1 The culling that exists

| Mechanism | Where | Scope today at Goodsprings |
|---|---|---|
| View frustum, per mesh | Bevy GPU preprocessing (`GpuPreprocessingMode::Culling`) | everything: every shape instance is tested |
| Cell streaming radius 2 → 25 cells | `main.rs:261-263`, `world.rs:307ff` | 25 cells; `radius+1` hysteresis on unload |
| Object/actor/item draw-distance sliders | `draw_distance.rs` | **all at 100 %**, i.e. `distance()` returns `None` → no range → *no distance cull at all* (`draw_distance.rs:107-111`) |
| Room/portal visibility, interiors only | `rooms.rs:224`, `439-491`, `527-538` | **off outdoors** (no rooms in an exterior) |
| Occlusion planes | `occlusion.rs` | **interiors only** by default (`occlusion.rs:22-30`); exteriors only with `--occlusion-planes-outdoors` |
| Grass, per chunk (quadrant × type) | `grass.rs:294-313` | one distance test per chunk, `fade_start+fade_range` = 8,000 |
| Trees' shadow casting | `shadow_rate.rs:141-170` | only in Performance mode, within 3,000 |
| Sun cascades staggered / held | `shadow_rate.rs:181`, `graphics.rs:672-709` | 1.75 of 3 cascades drawn per frame on average |
| Shadow casters clipped to the view's slice | `sky.rs:1542-1569` | per frame, per cascade |
| Small/far casters dropped | `shadow_thin.rs` | **off by default** (`DEFAULT_RATIO = 0.0`) and *measured not to pay* (`shadow_thin.rs:5-10`) |
| Distant LOD quadtree | `lod.rs:137` `select_chunks` | 45 terrain chunks, 141 object blocks |
| Imposters | `imposters.rs` | region-driven only |
| Cell fades | `fade.rs:117-130` | dither ranges, not culling |

### 1.2 The culling that does not exist (the gap)

- **No occlusion culling anywhere outdoors.** Standing in Goodsprings, every building,
  rock and tree behind the ridge, behind the saloon, or behind the player is transformed,
  binned and shaded until the depth test rejects its pixels. The only occluder logic in
  the engine is the interior plane/portal machinery, which is off outdoors by design
  (`occlusion.rs:22-30` — the Primm roof-sign bug is why).
- **No distance LOD for placed objects.** `draw_distance.rs:7-15`: "nothing culled them
  before but their cells, so the full distance is the farthest a loaded cell reaches" —
  17,379 units at radius 2. 25 cells of full-detail geometry are submitted and only the
  frustum removes any of it.
- **Trees escape every distance rule.** The slider query is
  `With<MeshMaterial3d<NifMaterial>>` (`draw_distance.rs:185-187`) and the module notes say
  "Imposters, distant LOD, terrain, water and trees are not touched"
  (`draw_distance.rs:15`). Tree parts use `BarkMaterial`/`LeafMaterial` (`tree.rs:555-582`),
  so an object slider at 10 % still draws all 1,731 trees. This is the single biggest hole.
- **No tree LOD inside the loaded cells.** `treelod.rs` only covers cells *outside* the
  grid (`treelod.rs:186-194` builds billboards for `cells_within(camera, fTrees)`), and a
  loaded cell draws generated geometry unconditionally. A tree 10,000 units away is the
  same 2,000-card mesh as one 20 units away.
- **Terrain layers are not merged on this build.** See §1.4.
- **No per-quadrant test for terrain.** Each quadrant is its own mesh (1,024 units), so the
  frustum test is already fine-grained; nothing to add.

### 1.3 Draw submissions implied by the loading line

| What | Entities / draws | Source |
|---|---|---|
| Placed-reference shapes | **3,590** (one entity each) | `world.rs:1442`; loading line `shapes` |
| … of which SpeedTree parts | **≈3,462** (1,731 refs × 2: bark + leaf cards) | `tree.rs:555-582`, `world.rs:1212`; arithmetic on `refs drawn 1948` − `trees 1731` = 217 other refs holding 128 shapes |
| Terrain quadrants (base or folded) | **100** (25 cells × 4) | `terrain.rs:928-956` [inference] |
| Terrain blended layer draws | **575** | overlay `terrain layers` (`main.rs:2215`), counted at `terrain.rs:964` |
| LOD terrain chunks | **45** | `lod.rs`, loading line |
| LOD object blocks | **141** | loading line |
| Water planes | **25** | `world.rs:1599-1624` |
| Grass chunks | **≈100–150 in range** (quadrant × type × shape) | `grass.rs:403-424` [inference from 13,006 plants at ~100–300 plants/chunk] |
| **Total mesh instances, main view** | **≈4,500–4,700** | sum |

Passes each instance can be submitted in:

- main view: depth prepass (always on, `main.rs:2169`) **+** opaque **+** transparent
  (blended: 575 terrain layers, 25 water, blended shapes);
- sun: **1.75 cascades on average** (Quality default, `shadow_rate.rs:181`), casters only;
- water reflection camera when water is on screen: the **whole scene again** plus its own
  set of cascades (`reflection.rs:3-16`, `25-26`).

So ≈ **4,600 × (2 + 1.75) ≈ 17,000 instance-submissions per frame** without the mirror, and
≈ **30,000+** with it (a Goodsprings town view usually has the spring/water out of view, so
the mirror is normally off — worth confirming, because turning the mirror on doubles
everything and adds three shadow views).

"Each shape drawn 6+ times" is therefore **not** the situation: it is ~2 (prepass+opaque)
+ ~1.75 (shadows) ≈ 3.75, or ~5.75 with the water mirror on.

### 1.4 The one number that does not add up: `terrain layers 575`

575 blended ground draws for 25 cells = 100 quadrants = **5.75 blended layers per
quadrant**. There are two ways to get there, and they need different patches:

- **(a) No folding at all (bindless off, i.e. HEAD's Apple path).** `spawn_terrain` folds a
  quadrant's first `folded_layers()` (6) layers into the base **only when
  `TerrainMaterials::folds()`** (`terrain.rs:483-494`), and `folds()` requires
  `material_uses_bindless_resources::<TerrainMaterial>()`. If bindless is off, **every**
  layer takes the `cache.layers += 1` path (`terrain.rs:958-966`): 5.75 layer records per
  quadrant is exactly the sort of number a town landscape gives, and ~575 lit,
  alpha-blended, sorted copies of the ground are submitted per frame on top of the 100
  opaque quadrants. On a 1280×800 screen with 2.2 painted layers per ground triangle
  (`terrain.rs:20-24`) that is ~3× ground shading and ~3× ground fill in the transparent
  pass; on the 4070 the same effect was 0.56–1.2 ms at 1440p *after* the "only painted
  triangles" fix (§8, §9), and it is pure fill, so expect comparable or more here.
- **(b) Folding works and 575 is *overflow* + session accumulation (bindless on at 64, the
  working tree).** Then only layers past the 6th blend, and `TerrainCache::layers` is
  cumulative over the session (never reset), so the number covers every cell loaded since
  start, not the 25 in view: 575 over, say, 100 cells is 1.4 overflow layers per quadrant —
  also plausible (§9 measures the 5th/6th layers at 15 % of painted triangles).
  575 over exactly 25 cells would need ~12 layer records per quadrant, which is at the top
  of what a LAND record holds, so **(b) only fits if the run streamed far more cells than
  the 25 in the overlay**.

**The line that decides it, in one grep of a log** (`terrain.rs:491-493`, printed once):

```
terrain: the first 6 texture layers of a quadrant are folded into its base's draw (render device known)
terrain: the first 6 texture layers of a quadrant are blended over it, as every layer (render device known)
```

(a) → §2.B1; (b) → §2.B2 (both sketched in `culling.patch`). Also useful: `profile batches:`
prints the multi-drawn set count, which separates "many draws" from "many batch sets".

---

## 2. The three highest-value culling/batching changes

All three: GPU-side work removed, CPU unchanged. Patch sketches in
`reports/patches/culling.patch` (§A, §B, §C).

### 2.A Trees inside the loaded cells become their billboards beyond 3,000 units

**Mechanism.** Stop drawing 2,000-card generated trees past a distance and draw the
billboard the TREE record already ships — the same card mesh `treelod.rs` builds for
unloaded cells (`treelod.rs:126-155`, `225-261`). 1,731 trees ≈ 3,462 instances, of which
probably 85-90 % are beyond 3,000 units in a town view — so ~3,000 instances, their leaf
cards' vertex work, their alpha-tested overdraw, and (in Quality) their shadow casters go
away, replaced by ~25 cells × few bases ≈ 75 two-triangle cards.

**Hook point.** New system in `treelod.rs` (it already has `cell_trees`, `board`, `cards`,
`LodState::trees` caching, and `square_distance` from `lod.rs:128`), running after
`update_distant_trees` in the `main.rs:1609` chain. Hysteresis 3,000/2,700 (chosen so
Performance-mode shadows are unchanged: `shadow_rate.rs:86` `TREE_SHADOW_NEAR = 3,000`).

**Patch.** `culling.patch` §B (~70 lines: a `LoadedTreeLod` resource, a swap system, the
`TreePart` query it needs — `shadow_rate::TreePart` is already on every part,
`tree.rs:558`).

**Expected win.** 2–4 ms at 1280×800 **[inference]**: trees are the only geometry class
with (a) thousands of instances, (b) thousands of alpha-tested double-sided triangles each,
(c) a presence in every prepass and every cascade. It is the change most like Sodium's
"aggressive instance culling" and it is the one the loading line points straight at
(1,731 of 1,948 refs).

**Risk.** Popping at 3,000 units, and a *parity* deviation: the original draws full trees to
`fTreeLoadDistance` (25,000–40,000 by preset), so billboards at 3,000 are more aggressive
than the game. Shadows: swapped parts no longer cast, so the 3rd cascade loses most of its
small casters (a visible, if texel-coarse, difference in long shadows). Mitigations: make
the distance a setting with a parity-safe default (e.g. 6,000), or use a *reduced leaf
card* mesh instead of a billboard beyond D (keeps silhouette, one draw, no pop — more code).

### 2.B Terrain: one draw for the ground — in whichever of the two branches §1.4 is

**Mechanism.** The blended layers are lit, alpha-blended copies of the ground: if folds are
off, ~575 per frame; if folds are on, ~575 is (mostly) the 5th-and-later layers plus session
accumulation. Either way, ~5.75 blended ground draws per quadrant where one opaque folded
quad would do. Two patches, one per branch:

- **B1 (folds off — bindless-less path).** `TerrainMaterials::folds()` (`terrain.rs:483-494`)
  is gated on bindless, but the non-bindless layout already exists: the extension declares
  `diffuse0..5`, `normal0..5`, `burn` as plain `#[texture(51..63)]` (`terrain.rs:200-218`) and
  the shaders have the non-bindless read path. Gate it on
  `bindless || max_sampled_textures_per_shader_stage >= 20`; macOS Metal reports 96
  (`vendor/wgpu-hal/src/metal/adapter.rs:847-853`) and the WebGPU floor is 16, so the gate is
  what keeps the 16-texture floor safe.
- **B2 (folds on — the working tree).** The remaining draws are the layers past
  `folded_layers()` (`terrain.rs:958-966`). Either fold more of them (17 textures × 60 slots
  = 1,020 ≤ Metal's 1,024 sampler-array budget: raise `FOLDED_LAYERS` to 7 and the Apple
  `bindless(limit(60))`), or drop a whole layer whose peak opacity in a quadrant is below a
  cutoff in `quadrant_mesh` (`terrain.rs:682`, the `paints` closure) rather than its
  zero-alpha triangles only. The first is exact and fiddly; the second is three lines and
  visual-only in the faintest blend band.

**Hook point.** B1: `terrain.rs:490`, one expression plus a clearer log line. B2: 
`FOLDED_LAYERS` (`terrain.rs:156`), or the `paints` closure at `terrain.rs:682`. Patch
sketch: `culling.patch` §A (B1; B2 is noted there, not diffed).

**Expected win.** 1.5–3 ms **[inference]** for B1 (removes ~475 of 575 blended ground draws
and their lit PBR + normal-mapped overdraw). 0.3–1.2 ms for B2, depending on how many
overflow layers the view really has — B2 is the smaller prize but also the smaller change.

**Risk.** Low visually in both: folding blends surfaces then lights where blending used to
combine lit colours, documented to differ on 0.25 % of pixels by >24/255
(`terrain.rs:38-41`) and checked against screenshots in §9; a faint-layer cutoff is even
less visible. The real risk in B1 is *batch sets*: without bindless each distinct
(base, 6 textures) tuple is its own material bind group (`cache.folded`, `terrain.rs:560`),
so the fold trades 475 blended draws for maybe 20–40 extra batch sets, each one compute
dispatch per phase (§2065) — ~0.1–0.2 ms against 1.5–3 ms saved. B1 also becomes a no-op
once the uncommitted bindless-at-64 change lands (it makes `folds()` true again), so B1 is
worth doing only if HEAD's Apple path has to stay bindless-less for other reasons.

### 2.C Insert Bevy's `OcclusionCulling` on the main camera

**Mechanism.** Two-phase culling: early prepass draws last frame's visible set, a depth
pyramid proves which instances are wholly hidden, the late prepass draws the rest, and the
main pass runs unchanged — hidden instances are never transformed. Complements the other
two changes exactly: A and B shrink what is *drawn*, C removes what is *hidden*.

**Hook point.** `main.rs:2160-2178` `setup()` — the camera already has `DepthPrepass`
(`main.rs:2169`, for water depth), which is the one hard requirement. Add
`bevy::render::occlusion_culling::OcclusionCulling` behind `--occlusion-culling`
(`culling.patch` §C, ~12 lines including the `StartPose` plumbing).

**Expected win.** 0–2 ms at 1280×800 **[hypothesis, must be measured]**. Goodsprings from
the road has the town and the ridge in front of it, but the view is mostly open sky/ground,
so the hidden fraction may be small; Novac/Primm/Freeside should gain more. The cost side is
a depth pyramid and a split prepass, per view — including shadow views, which get an
`OcclusionCullingSubview` automatically (`vendor/bevy_pbr/src/render/light.rs:2066`).

**Risk.** No popping (the early prepass is last frame's set; anything newly visible is drawn
in the late prepass the same frame). Risk is entirely "it costs more than it saves on this
GPU", which is why it should ship as a test aid first. Note the honesty tax: Bevy's own docs
say "only enable it if you measure it to be a speedup"
(`vendor/bevy_render/src/occlusion_culling/mod.rs:60-62`).

---

## 3. Hi-Z / GPU occlusion query: feasibility on this engine

**Short answer: do not write one. Bevy 0.20's two-phase implementation is in the tree and is
one component.** Details that matter for *this* build:

- **Gates pass on Apple/Metal** [observed]:
  - `DepthPrepass` present on the main camera — `main.rs:2169`.
  - GPU preprocessing with culling requires `INDIRECT_FIRST_INSTANCE | IMMEDIATES`
    (`vendor/bevy_render/src/batching/gpu_preprocessing.rs:1571-1579`); Metal sets both
    (`vendor/wgpu-hal/src/metal/adapter.rs:1189`, `1202`).
  - Occlusion culling needs `max_storage_textures_per_shader_stage >= 12` and
    `max_storage_buffers_per_shader_stage >= 10` (same lines); macOS Metal reports 32 and 29
    (`vendor/wgpu-hal/src/metal/adapter.rs:847-853`, `1384-1391`).
  - Not deferred (we are forward) and no incompatibility with MSAA is documented in the
    module.
- **What it would cost per frame:** one depth-pyramid build (a few compute passes over the
  prepass depth) per view, plus a second prepass range. At 1280×800 that is ~0.1–0.3 ms of
  fixed cost per view; with three cascades also getting subviews, the fixed cost can reach
  ~0.5–1 ms. It only pays if the hidden instance/fill fraction exceeds that.
- **If it did not exist, the minimal home-grown version** would be: after the depth prepass,
  read back a 64×36 depth buffer with `Readback` (the engine already does GPU readback for
  water pixels, `reflection.rs:194-230`), build a min-mip chain on the CPU, and cull mesh
  AABBs against it before `extract`. That is 2–4 frames of latency, a full pipeline stall
  per readback (Apple: ~1-3 ms even for tiny buffers), and it would fight Bevy's
  preprocessing (which decides visibility in the render world). **Not worth it** — the
  engine's own readback precedent is used at most a few frames apart for a single u32.
- **Cheaper alternative worth trying first, zero code:** `--occlusion-planes-outdoors`
  (`occlusion.rs:29-30`, `rooms.rs:221-223`) uses the *existing* plane volumes outdoors.
  It was left off because it hid a roof sign at Primm (`occlusion.rs:22-30`), so it is a
  measurement, not a fix — but it tells you in one run how much occlusion culling could
  possibly win at Goodsprings. If that flag moves the frame time by <0.5 ms, change C is
  dead and should be dropped.

**Verdict:** C is worth *testing* (12 lines, reversible); it is not worth engineering.

---

## 4. Grass and trees: where the cheapest 2–4 ms actually is

### 4.1 Grass is already batched correctly — leave it

- Draw shape: **one merged mesh per (cell quadrant × grass type × model shape)**, every
  plant's copy of the model baked in (`grass.rs:402-424`, `merged_mesh` at `468-498`). Not
  per plant. 20,538 plants become ~100–150 draws in range.
- Culling: whole chunk only, by centre distance (`grass.rs:294-313`); the shader lowers the
  plants past the distance (`grass.wesl`), so vertices still run but nothing is rasterised
  off-screen. Frustum culling is per chunk and chunks are 2,048 units — coarse, but grass is
  everywhere, so there is little to gain.
- Cost: ~13k plants × ~4–8 triangles ≈ 0.05–0.1 M triangles (each drawn with both faces,
  `cull_mode: None`, `grass.rs:606`), so the cost is fill, not geometry; the alpha-tested
  prepass at Goodsprings was measured at 14 M fragments total including leaves (§10), i.e.
  ~0.2–0.5 ms here **[inference]**.
- **What halving density saves:** `--grass-density 0.5` halves plants linearly with the same
  lattice (same positions, each kept with half the chance —
  `crates/fnv-world/src/grass.rs:360`), and `--grass-min-size 113` quarters them (plants ∝
  1/s², `crates/fnv-world/src/grass.rs:332`). Expect
  **0.1–0.4 ms** for halving **[inference]**. Worth it only as a slider default on weak
  GPUs, not as engine work.

### 4.2 Trees are the money

- 1,731 refs × 2 parts = ~3,462 instances, ~96 % of all shape instances; each generated
  tree is "about 2,000 cards" of leaf geometry (`docs/spec-notes/speedtree.md:117-118`) —
  millions of alpha-tested, double-sided triangles in the case, in every prepass and (in
  Quality) up to 3 shadow cascades.
- The engine has already done the cheap tree tricks: leaf cards cut to their visible part
  (89 % area left), 8 per-heading draw orders so the nearest cards go first (Primm's prepass
  166 M → 67 M fragments, §10), and `NotShadowCaster` beyond 3,000 in Performance mode.
- The `--sun-shadows=quality` path still draws every tree that falls in a cascade. **The
  cheapest 2–4 ms, in order:**
  1. **§2.A** (billboards beyond a distance) — 2–4 ms.
  2. **`--sun-shadows=performance`** (free, no code): 2 cascades, maps every other frame,
     far trees cast nothing. Historical measurement at Goodsprings: 4 cascades/16,000 =
     19.7 ms vs no shadows 7.6 ms, 3/8,000 = 14.4 ms (`sky.rs:119-127`) — i.e. ~1.5–2.5 ms
     for the step from Quality to Performance here **[inference]**.
  3. **Leaf cards in the prepass**: already ordered; do not remove them from the prepass
     (they are the depth the main pass tests against — §10 measured the alternative).

### 4.3 What is *not* worth doing

- Merging trees per cell into one mesh (grass-style): kills per-tree frustum culling and
  the per-heading card ordering, and the wind uniform is per tree height (`tree.rs:374`).
  Expected worse.
- Chasing bindless on Apple (per brief: ~1 ms). The *terrain fold* is the part that matters
  and it does not need bindless (§2.B).
- `--shadow-thin`: measured not to pay (`shadow_thin.rs:5-10`).
- Per-frame rebuild/amortisation: already budgeted everywhere (§0.2).

---

## 5. Ranked list, predicted frame time, and what a maintainer would take

Start: **20.84 ms**. Every delta below is **[inference]** — from the structure above and
the 4070 deltas in frame-rate-audit.md §§7–10, scaled for a 1 MP Apple GPU. Each is a range,
not a promise, and every row needs a measurement run (row 0 included).

| # | Change | Effort | Predicted Δ | Frame time after (cumulative) | Risk of popping / disappearing |
|---|---|---|---|---|---|
| 0 | Settings only: `--sun-shadows=performance`, `--shadow-distance 5000`, `--grass-density 0.5`, `--msaa 2` | none | −2.5…−4.5 | 16.3–18.3 | shadow edge/pop, no geometry disappears |
| 1 | §2.A tree billboards beyond 3,000 in loaded cells | ~70 lines | −2…−4 | **12.3–16.3** | pop at 3,000; far trees stop casting in Quality |
| 2 | §2.B terrain: fold the ground (B1 if folds are off, B2 if they are on) | ~10 lines | −1.5…−3 (B1) / −0.3…−1.2 (B2) | **9.3–14.8** (B1) | 0.25 % of pixels differ; nothing disappears |
| 3 | §2.C Bevy `OcclusionCulling` on the main camera | ~12 lines | −0…−2 | 9.3–14.8 | none (one-frame lag only) |
| 4 | Material sharing for identical shapes (fewer batch sets; ~1.3k distinct `NifMaterial`s for 532 models, estimated) | ~50 lines | −0.2…−0.8 | 9.1–14.0 | none |
| 5 | Grass density / distance defaults on weak GPUs | setting | −0.1…−0.4 | 9.0–13.6 | grass thins |

Mixed CPU/GPU honesty: rows 1–2 remove *GPU* geometry and fill; row 3 removes GPU work too;
row 4 reduces *CPU + dispatch* work and will only show on the frame if submission or
preprocessing is on the critical path (on Metal it probably is not, so expect row 4 to be
near-noise here even though it is cheap).

**Which single change would a maintainer most likely accept: §2.C** — 12 lines behind a
flag, using a Bevy feature that is already vendored, no picture change when it is off, and
it can be accepted or rejected on the project's own terms (a `--log-frame-times` A/B). It is
also the only one of the three that carries no parity argument: rows 1 and 2 change what the
screen shows (tree LOD distance, layer blending) and would need the owner's call, which is
exactly what `docs/owner-review.md` is for.

Runner-up for acceptance: **§2.B**, because it is a one-expression change that makes the
Windows and Apple paths do the same thing — the kind of fix that is hard to argue with —
*provided* the startup line says folds are off (§1.4). If the line says they are on, the
same slot goes to **B2** instead: a faint-layer cutoff is three lines and removes draws
without changing anything a player can point at.

**What I would not ship:** anything that reduces only CPU draw calls. At 1 MP on a GPU that
is 4× slower than the 4070 in every other measurement here, the frame is fill and geometry,
and the multi-draw path is already ~33 sets.

### Measurement plan (no code, no build)

1. `terrain:` startup line → folds on or off (§1.4). One grep, and it decides B1 vs B2.
2. `profile batches:` (`NVF_PLAY_TEST_PROFILE=5`, frame-rate-audit.md §1) → multi-drawn sets
   per view and `transparent <v> views, <n> sorted draws`: how many of the 575 layers are
   really in the view, and how many batch sets the material slabs make on this build.
3. `--graphics-cycle "vanilla;no-sun-shadows"` + `--log-frame-times 5`: what the sun costs
   here, and the `shadow casters per cascade` / `sun's last cascade …` lines give the caster
   counts and size buckets (`graphics.rs:526-570`).
4. `--occlusion-planes-outdoors` for one run → the ceiling of any occlusion culling (§3).
5. `--draw-distance` objects slider at 100 % vs 60 % + `NVF_PLAY_TEST_PROFILE=5`: splits what
   is object draw from what is tree draw (trees are unaffected — that is the point).
6. `NVF_PLAY_TEST_SAMPLE` / `profile scene:` line for `visible` vs total mesh entities, which
   is what §2.A and §2.C are aiming at.
7. Water mirror: confirm the reflection camera is off in this view (`reflection:` log line);
   if it is on, it is the single biggest item in the frame and none of the above matters
   until it is off (`reflection.rs:7-16`: it draws the whole scene again plus cascades).