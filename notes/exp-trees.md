# exp-trees — distance LOD for SpeedTree trees inside the loaded cells

Subagent experiment. Repo `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`,
read-only. **Nothing was built, launched or modified.** The change is a precise, apply-clean
patch: `reports/patches/trees.patch` (276 insertions, 7 deletions, 6 files, `git apply
--check` passes on HEAD). It has **not** been compiled (hard rule), so treat compiler
fidelity as reviewed-by-eye, not proven; §7 lists what I checked and what to run first.

Tags: **[O]** observed in the tree (code, doc, log, data file name), **[I]** inference
(arithmetic or estimate), **[H]** hypothesis.

---

## 0. TL;DR

1. **The game ships no tree LOD meshes, but every TREE record ships a billboard picture** —
   `textures\trees\billboards\<stem>.dds` at the record's BNAM size [O: treelod.rs:4-9,
   placed.rs:214-225, speedtree.md "Distant trees"]. The engine already draws it for cells
   *outside* the loaded ring (treelod.rs) and as a per-reference fallback when a `.spt`
   fails (world.rs `billboard`). **So the change needs no generated art at all.**
2. **The change:** every TREE reference of a loaded cell gets one more child — its billboard,
   a two-triangle quad at its foot — and **two complementary `VisibilityRange`s**: the
   generated parts (bark + leaf cards) within D, the billboard beyond it. Distances, not
   decisions: no per-frame swap, **no hysteresis needed**, and the crossfade is exact
   (bit-for-bit complementary dither), so nothing pops when the camera crosses D [H, proven
   by the arithmetic of Bevy's dither in §3.2 and by a unit test in the patch].
3. **Thresholds:** `TREE_LOD_FULL = 6_000` game units (86 m; a 175-unit tree is ~20 px tall
   at 1280×800's default `--fov 75`). New `--tree-lod-distance` (0 = off, the old
   behaviour) and a new **Tree distance** row in Display (10 %–100 % of it → 600–6_000).
4. **What it removes** for every tree beyond D: its bark mesh and its leaf-card mesh (≈2 000
   alpha-tested cards) from the depth prepass, the opaque pass and every sun cascade it fell
   in — Bevy culls range-hidden entities on the CPU, so they are not instances at all — and
   adds back **one 2-triangle, shadowless card**.
5. **Expected win (fill model, §4): −0.2 to −0.5 ms at 1280×800 and −1 to −2.5 ms at native
   at D = 6 000; roughly double at D = 3 000.** That is *not* the −2…−4 ms the earlier
   culling investigation guessed; §4.4 explains why the earlier number was optimistic and
   what would make it larger.
6. **Biggest caveat:** the swap is a *quality* trade the original game does not make inside
   the loaded cells (it draws full trees to fTreeLoadDistance 25 000–40 000). At D = 6 000 a
   tree is 20 px tall, which is where I would start; D = 3 000 matches
   `shadow_rate::TREE_SHADOW_NEAR` and is free in Performance shadow mode.

---

## 1. What the game data offers for distant trees

### 1.1 No tree LOD geometry — and why

- `treelod.rs:4-9` [O]: *"The game ships no pre-built tree LOD [observed: no tree LOD meshes
  or lists in the archives; every `.spt` has a billboard texture,
  `textures\trees\billboards\<stem>.dds`, and TREE `BNAM` gives its size, world.md §2]"*.
- `docs/spec-notes/speedtree.md` §"Distant trees" [O]: *"The archives hold no tree LOD (no
  meshes, lists or atlases for trees; world.md §7)"*, and the Launcher presets set
  `fTreeLoadDistance` 0 / 25 000 / 26 000 / 40 000 (Low → Very High).
- `docs/spec-notes/world.md:1395,1405` [O]: `[TerrainManager] fTreeLoadDistance` =
  "how far distant trees are drawn".

### 1.2 The billboard each TREE record ships [O]

| Fact | Where |
|---|---|
| Picture: `textures\trees\billboards\<model stem>.dds`, one per `.spt` | `placed.rs:214-225` `tree_billboard()`; speedtree.md §6 "Billboard" |
| Size: TREE `BNAM` width, height | same; `tree_record()` `size` (`placed.rs:249-261`), speedtree.md §6 "BNAM = billboard size" |
| All ten shipped `.spt` files have one | speedtree.md §6 [observed], treelod.rs:4-9 |
| Three vanilla TREE records: WastelandShrub01 (17 998 of the 18 050 WastelandNV TREE refs), EuonymusBush01 (51), WhiteOak01 (1) | speedtree.md §6 |
| Billboard is a **square side view fitted to the tree** (opaque part spans 0.89 × 0.62 of it for the shrub, 0.61 × 0.99 for the oak) | speedtree.md §4 table, §6 |

So the cheap distant tree is *the artist's own picture of that tree*, not something we have
to render or bake.

### 1.3 The engine already draws it — three ways, all reusable

1. **Per-cell merged cards for cells outside the loaded ring** — `treelod.rs` `cards()`
   (one mesh per cell per base, vertex-shader billboard in `tree.wesl` `TREE_BILLBOARD`,
   `NotShadowCaster`/`NotShadowReceiver`, crossfaded against the cell's fade with
   `fade::complement`). Out to `LodSettings::trees` = `--tree-distance` (fTreeLoadDistance).
2. **Per-reference quads** — `world.rs` `billboard()` builds and caches (per TREE base) the
   record's picture as an upright quad (local `z` up, width `BNAM.w`, height `BNAM.h`, `UV_0`
   = the picture bottom-up), material an ordinary `NifMaterial`, `AlphaMode::Mask(0.5)`.
   `world::face_billboards` turns every `TreeBillboard` about its vertical towards the camera
   each frame. This is the path used today for TREE records whose `.spt` fails to generate.
3. **The material/shader** (`BillboardMaterial` + `TREE_BILLBOARD`) for merged card meshes.

**The patch uses path 2** for the billboard entity (one quad per reference, transform scale =
reference scale) and leaves paths 1 and 3 untouched. That means: no new shader, no new
material type, no new texture work — the billboard mesh and NifMaterial are the ones already
cached per base in `models.cache.billboard(base)` [O: world.rs:1628-1663].

### 1.4 What a tree *is* at Goodsprings today [O]

- Loading line of the reported Goodsprings view: `speedtree 1731`, `shapes 3590` → **1 731
  tree references, 3 462 SpeedTree mesh entities** (bark + leaf cards), 96 % of all shape
  instances (exp-culling.md §1.3, from `main.rs:2480` and `main.rs:2214-2220`).
- One generated tree is "about 2 000 cards, each a picture of a whole twig cluster"
  (speedtree.md §4) [O]; each part is *one* mesh entity, so per tree the frame submits
  2 instances and ≈8 000 leaf vertices (4 vertices per card, all in one buffer) plus the
  bark's.
- Leaf cards are `AlphaMode::Mask(0.5)` with `cull_mode: None` (both faces of every card are
  rasterised), and Bevy's soft-edge/alpha-to-coverage path (`nvf_assets::soft_edges`,
  `fade_prepass`) [O: tree.rs:97-119, 475-487]. They are *the* expensive part: 0.68 ms opaque
  + 0.13 ms prepass for 57 trees on an RTX 4070 at 1440p, against 1.3 ms for the whole trees
  (docs/design/frame-rate-audit.md §9) [O].
- Trees are already optimised three ways: leaf cards cut to their visible texture area
  (89 % left), 8 per-heading draw orders so the nearest cards rasterise first, and
  `NotShadowCaster` beyond 3 000 units in Performance shadow mode [O: tree.rs:248-296,
  shadow_rate.rs:84-88]. None of that changes with distance.

### 1.5 The `.spt` has its own LOD levels — unimplemented

speedtree.md §3 [O]: the LOD section is `15000, (15002 u8, 15003 f32) per level, 15001`,
meaning unknown. So the *original's* trees have authored LOD levels we do not generate; a
distance LOD here is not a fabrication of behaviour the game didn't have, only a coarser
approximation than the original's (billboard vs. reduced cards) — see §7 for the follow-up.

---

## 2. Where a tree is spawned, and why it escaped every distance rule

`world.rs:1206-1224` `spawn_ref()` [O]:

```
if base.is_speedtree() {                       // MODL ends in ".spt" (placed.rs:198-200)
    if let Some(v) = trees.visual(...) {        // tree.rs TreeCtx::build -> TreeVisual
        let rt = Mat4::from(to_cell * ref_affine(&p));
        stats.shapes += crate::tree::spawn(commands, cell_e, &v, rt, RefVisual(r));
        ...
    }
    // else: the record's billboard as one quad + TreeBillboard + RefVisual(r)
}
```

`tree::spawn` (`tree.rs:553-582`) makes **two children of the cell entity**: one with
`MeshMaterial3d<BarkMaterial>` (casts shadow), one with `MeshMaterial3d<LeafMaterial>` +
`NotShadowReceiver` + `LeafOrder`. Both carry `RefVisual(r)` and `shadow_rate::TreePart`.

Why nothing ranged them [O]:

- `draw_distance::apply_ranges` (`draw_distance.rs:181-233`) only visits
  `With<MeshMaterial3d<NifMaterial>>`; tree parts use `BarkMaterial`/`LeafMaterial`.
- The module notes say so explicitly (`draw_distance.rs:15`): *"Imposters, distant LOD,
  terrain, water and trees are not touched."*
- `fade.rs` only ever gave them their **cell's** fade step, then `drawn(16)` = "drawn at any
  distance" for the rest of the cell's life.
- `treelod.rs` only covers cells **outside** the loaded grid.

Consequence: a tree 10 000 units away is submitted with the same 2 instances and the same
thousands of cards as one 20 units away, in the prepass, the opaque pass and up to three
shadow cascades. That is the hole this patch closes.

---

## 3. The exact change

### 3.1 In one paragraph

Each TREE reference of a loaded cell gets **its billboard as one more child of the cell**
(`world.rs::spawn_lod_board`, marked `treelod::TreeLodBoard`), and its generated parts are
marked `treelod::TreeLodPart`. One system (`treelod::range_loaded_trees`) gives every part
`fade::drawn_within(D, 0.1)` and every billboard `fade::drawn_beyond(D, 0.1)`. A
`VisibilityRange` is a pure function of the camera-to-entity distance, so the decision is
**two components**: they change only when D changes or while a cell fades, and between those
the per-frame work is one comparison per tree and no writes — more like a distance rule than
a swap system, with **no hysteresis** (the band is continuous in distance, so walking back and
forth reverses the crossfade smoothly). While a cell is still fading in or out, its billboard
gets `fade::complement(k)` of the cell's step, i.e. exactly the pixels the fading tree leaves
out.

### 3.2 Why it cannot pop: the two ranges are exact complements

Bevy's dither level for a distance `d` (`fade.rs:137-141` mirrors `mesh_functions.wgsl`):

```
region [x,y) = start_margin, [z,w) = end_margin
level = if d >= z { round((d-z)/(w-z)*16) } else { -16 + round((d-x)/(y-x)*16) }
```

- parts: `drawn_within(Some(D), 0.1)` = `start_margin -1e8..0`, `end_margin D..1.1·D`
  → level `L` in `[0,16]` for `d ∈ [D, 1.1D]` (fading out), level 0 below D.
- billboard: `drawn_beyond(D, 0.1)` = `start_margin D..1.1·D`, `end_margin 2e8..3e8`
  → level `L − 16` in `[-16,0]` over the same band (fading in), and **CPU-culled** below D
  (`is_visible_at_all(d) = d >= start_margin.start && d < end_margin.end`, bevy_camera
  0.20.1 `visibility/range.rs:150-158`).

`visibility_range_dither` keeps a pixel iff its 4×4 threshold `t` satisfies
`!(level ≥ 0 && level + t ≥ 16)` / `!(level < 0 && 1 + level + t ≤ 0)`; for levels `L` and
`L − 16` those conditions are exact negations for every `t ∈ [0,16)` [O: fade.rs's
`steps_are_complementary_at_any_distance` test]. So over `D…1.1D` the tree and its picture
each draw precisely the pixels the other does not: a 10 %-of-distance dither crossfade with
**no pop and no double-drawn pixel** [H, arithmetic; the patch adds the same test for the new
pair].

Both meshes stand at the same world position (`Transform` translation = the reference's
position for the parts; `p.position − cell origin` for the board), and Bevy computes the
distance from the entity origin (`use_aabb: false`), so they always get the *same* level and
the same distance. That equality is what makes the complement exact.

### 3.3 Files and functions (see `reports/patches/trees.patch`)

| File | Change |
|---|---|
| `engine/nvforever/src/fade.rs` | new `drawn_beyond(distance, fade)` (~10 lines) + a unit test that it is the exact complement of `drawn_within`; `fade_cells`' mesh query gains `Without<TreeLodBoard>` (a tree's billboard must take the *complement* of the cell's step, not the step) |
| `engine/nvforever/src/treelod.rs` | module notes; `TREE_LOD_FULL`, `TreeLodPart`, `TreeLodBoard`, `TreeLod` (full × part), `fading_cells()`, `range_loaded_trees`, `report_tree_lod`, `TreeLodPlugin` (~164 lines incl. docs) |
| `engine/nvforever/src/world.rs` | `spawn_ref` tree branch spawns the billboard and marks the parts; new `spawn_lod_board()` beside `billboard()` |
| `engine/nvforever/src/draw_distance.rs` | `apply_ranges`' two queries gain `Without<TreeLodBoard>` (the objects slider must not re-range a tree billboard); new `set_trees`; module note |
| `engine/nvforever/src/settings.rs` | the **Tree distance** row in Display (`tree-distance`) |
| `engine/nvforever/src/main.rs` | `--tree-lod-distance` (default `treelod::TREE_LOD_FULL`), `TreeLodPlugin { full, part: 1.0 }` |

The two pieces that carry the behaviour:

```rust
// fade.rs — what a mesh beyond a distance is drawn as; the complement of drawn_within's cull.
pub fn drawn_beyond(distance: f32, fade: f32) -> VisibilityRange {
    let d = distance.max(1.0);
    let f = fade.max(0.01);
    VisibilityRange { start_margin: d..d * (1.0 + f), end_margin: drawn(STEPS).end_margin, use_aabb: false }
}

// treelod.rs — parts within D, billboards beyond; a fading cell owns both for its 1 s.
let near = fade::drawn_within((d > 0.0).then_some(d), crate::draw_distance::FADE);
let far  = if d > 0.0 { fade::drawn_beyond(d, crate::draw_distance::FADE) }
           else        { fade::complement(fade::STEPS) };          // 0: culled, as before
// parts: leave anything whose range is still a fade step (`!fade::at_rest`), else set `near`.
// boards: `fade::complement(k)` while their cell's step k < 16, else `far`.
```

### 3.4 Thresholds

| Value | Where | Meaning |
|---|---|---|
| **6 000** units (86 m) | `treelod::TREE_LOD_FULL` | full trees within, billboards beyond (the shipped default) |
| **10 %** of it = 600 units | `draw_distance::FADE` (reused) | width of the dither crossfade band: 6 000 → 6 600 |
| 10 %–100 % | the **Tree distance** row | 600 … 6 000 units, in 5 % steps |
| **0** | `--tree-lod-distance 0` | every tree whole at every distance = today's behaviour, and the billboards are CPU-culled entirely |
| ·6 000 ⇒ 20 px tall | `--fov 75` at 4:3 → ~84° horizontal at 16:10 | 175-unit tree (BNAM of the shrub) at 6 000 |

Why 6 000 as the default: it is where the generated tree and its own side view are hard to
tell apart on screen (~20 px), and it is a *row*, so 3 000 is one drag away. 3 000 is the
"performance" choice: it is exactly `shadow_rate::TREE_SHADOW_NEAR`, so in Performance shadow
mode those trees already cast nothing.

### 3.5 How it interacts with `--draw-distance` and the settings page

- **The three object/actor/item sliders still do not touch trees** (documented behaviour,
  kept). A tree billboard is excluded from `apply_ranges` so the objects slider cannot
  re-range it; the trees' own rule is the Tree distance row. Both can be "off" independently:
  objects 10 % + trees 100 % = few buildings, all trees to 6 000; trees 10 % + objects 100 % =
  all buildings, trees to 600.
- **The row**: `tree-distance`, Display group, right after Grass distance, value = the part
  of `--tree-lod-distance`. Stored in `NVForever.ini` `[Settings] tree-distance` like the
  other sliders — the page's rows are kept there by `nvf_play::settings` (draw_distance.rs:27-28)
  — so nothing new has to be persisted. `--tree-lod-distance`
  sets the *full* distance the row is a part of, exactly as `--grass-distance` does for the
  grass row; a stored row at 50 % with `--tree-lod-distance 12000` gives 6 000.
- **`--tree-distance` is a different thing** (fTreeLoadDistance for cells *outside* the loaded
  ring). Leave it alone; the two meet seamlessly at the cell boundary because both draw the
  same picture.
- **Quality presets**: `quality.rs::UNUSED` lists `fTreeLoadDistance` as unmapped; mapping it
  would need a `Map` variant (it is 0/25 000/26 000/40 000, not a part). Not in the patch —
  see §7.
- **`--no-lod`** does not disable this (trees are not "distant LOD"); `--tree-lod-distance 0`
  does.

### 3.6 What happens while a cell streams (and why the fade rule is what it is)

A loaded cell's parts get `drawn(k)` from `fade_cells` for the fade's 1 s [O: fade.rs:127-148].
For the billboard the patch gives `fade::complement(k)`: the two meshes then *share* the fade
— the tree draws `k/16` of the pixels and its picture the other `(16−k)/16`, so a fading tree
is hole-free instead of dissolving. When the fade ends (`k = 16` → its entry leaves
`streamer.fades`, fade.rs:137-147), both switch to the distance rule on that frame.

**Known artifact [H]:** a cell whose trees are all beyond 6 600 units therefore switches them
from geometry to billboard **in one frame** at the end of its fade (while they were fading in,
the parts were still drawn). A 20–40 px object changing to its own side view for one frame
during streaming is below the noise of a cell coming in — but it is the one hard edge in the
design. If it shows in a screenshot pass, the fix is 5 lines: keep the parts on
`drawn_within(D)` from the first frame (drop the "fade owns them" rule) and let the billboard
carry `complement(k)` — at the cost of near trees popping in at full size instead of fading.

### 3.7 What the patch does not change

- **Collision** — untouched: collision comes from the ESM/NIF data, not from these render
  entities [O: `crates/fnv-sim`, `physics.rs` do not read the render tree].
- Distant-tree billboards of unloaded cells (`--tree-distance`), the imposters, terrain, the
  objects sliders, the leaf-card ordering, the wind, the leaf trimming.
- Near trees keep their shadows; `shadow_rate::far_trees_cast_no_shadow` keeps working (it may
  add/remove `NotShadowCaster` on parts that are culled anyway — harmless).

---

## 4. Expected win (fill model)

### 4.1 The measured frame on this Mac [O, exp-quality-budget.md §0.3/§3]

| Config | 1280×800 (1.024 MPx) | 3024×1898 (5.74 MPx) | fit |
|---|---|---|---|
| vanilla, 3 cascades, MSAA 4× | 8.02–8.20 ms | 46.59 ms | 8.16 ms/MPx, intercept ≈ 0 |
| shadows off | 6.41 ms | 36.12 ms | 6.30 ms/MPx, intercept ≈ 0 |

Both intercepts are ≈ 0, so **what a change removes shows up in proportion to the pixels it
stops shading**, and almost nothing here is "fixed cost". That is the model I use.

### 4.2 Inputs

- Tree share of a frame, S: 14 % on the one place it was measured directly (57 trees in a
  Goodsprings view: 9.3 → 8.0 ms without them, RTX 4070, 1440p) [O, frame-rate-audit.md §9];
  a bush-filled view reached 27 % of the prepass (Primm, 1.74 of 6.3 ms) [O]; this view has
  ~3 462 tree instances (96 % of shape instances) [O], so **S = 0.14–0.25** here [I].
- Share of the tree cost the LOD removes at D, F:
  - D = 6 000: the trees beyond it are the *small* ones (a tree at 6 000 covers 1/144 of the
    screen area of one at 500), so their fill share is well below their count share;
    **F ≈ 0.15–0.25** [I].
  - D = 3 000: **F ≈ 0.30–0.45** [I].
  - D = 9 000: F ≈ 0.10–0.15 [I].
- Shadow cascades: the goodsprings-like exterior runs in this Mac's logs report
  `[77, 380, 1487]` and `[50, 396, 1836]` casters in the third cascade [O: logs 03:31 and
  03:41, `graphics.rs:540`], and the documented Goodsprings view held "920 of 1 099 casters"
  in its far cascade, "mostly trees" [O, frame-rate-audit §9] — i.e. the *far* cascade is
  where tree casters live, and its reach is 8 000, so D must be well under 8 000 to bite.

### 4.3 The table

Win = S × F × 8.1 ms at 1280×800; at native the same work is 5.6× the pixels but the
(vertex/instance) part of it does not scale, so I use 4–5.5×, not 5.6× [I].

| D (units) | 1280×800 | native 3024×1898 | of which shadow cascades |
|---|---|---|---|
| **6 000** (default) | **−0.2 … −0.5 ms** (8.1 → 7.6–7.9; 127–131 fps) | **−1.0 … −2.5 ms** (46.6 → 44–45.5) | small: only trees 6 600–8 000 leave the far cascade |
| **3 000** (row 50 %) | **−0.4 … −0.9 ms** (8.1 → 7.2–7.7; 130–139 fps) | **−2.0 … −4.5 ms** (46.6 → 42–44.5) | most trees leave the far cascade; in Performance mode this is already the case, so no further shadow loss |
| 9 000 (row 100 % of a 9 000 flag) | −0.1 … −0.3 ms | −0.6 … −1.6 ms | almost none |

Passes that lose work (per tree beyond D, in every view it was in) [O: draw_distance.rs:20-25
documents that range-hidden meshes are CPU-culled and cast no shadow]:
1. **depth prepass** of the main view — 2 instances, ~10 000 vertices, its alpha-tested fragments and overdraw;
2. **opaque pass** — the same again, plus PBR shading of the leaf cards that survive alpha test;
3. **every sun cascade** it fell in (1–3 of them; the far cascade is the crowded one);
4. **the water reflection view** if water is on screen (a second camera with its own cascades);
5. the billboard adds back **1 instance, 4 vertices, 2 triangles** in the main view only.

### 4.4 Why the earlier −2…−4 ms estimate was optimistic

exp-culling.md §2.A inferred −2…−4 ms from the *instance count* (1 731 of 1 948 refs, 96 % of
shapes). Three things pull that down:

1. **Most of the tree *fill* is in the trees next to the camera**, which stay. Screen area
   goes as 1/d²: the 10 % nearest trees cover most of the tree pixels even though they are
   ~10 % of the count. A distance LOD removes *count* and *vertices*, not the fat pixels.
2. **The frame's cost is pixels** (zero-intercept fits at both resolutions). Vertex/instance
   savings show up only in the small fixed term — the same reason the audit found "quality
   switches that only remove draw calls pay little here" (exp-quality-budget.md §3).
3. The 3 462 shapes include trees **behind the camera and outside the frustum**; only the
   in-view subset is ever submitted.

So the honest expectation is a few tenths of a millisecond at 1280×800, not a few
milliseconds — *and* it is the only tree lever that does not change what the near picture
looks like. §6.1 gives a 2-run measurement with **no code** that tells you the total tree cost
in this view before implementing, so you can scale F by what you measure.

### 4.5 What would add more, in order of expected value

1. **A mid-distance half-card leaf mesh** (1 500 → 6 000): the existing `LEAF_ORDERS`
   machinery (`tree.rs:301-309`) makes it cheap to build 8 more index buffers over the *same*
   vertex data with every other card dropped; swap by range, same dither trick
   (`start_margin 1500..1650`, `end_margin 6000..6600` on one range). This attacks exactly the
   band where most leaf fill is. ~60 lines, more visual risk (thinner crowns).
2. **Generate the `.spt` LOD levels** (tags 15000-15003, meaning unknown) — the authentic fix,
   a research project.
3. Per-cell merged billboards (one mesh per cell per base, like `treelod::cards`) instead of
   one entity per tree: −1 700 instances, but needs a rebuild per cell when the camera
   crosses thresholds, and loses the per-tree crossfade.

---

## 5. Risk

| Risk | Assessment |
|---|---|
| **Visual pop at D** | **None from the distance itself**: exact complementary dither over D…1.1D (§3.2), and it is reversible when walking back. |
| Pop when a cell's fade ends | One-frame change of that cell's far trees from geometry to picture (§3.6). At 20–40 px and during streaming. Reduce by D = 9 000, or apply the 5-line variant in §3.6. |
| **Shadow popping** | Trees beyond D stop casting. In Quality mode this removes their shadows from the far cascade (trees 6 000–8 000 only, at D = 6 000); long shadows of far shrubs get shorter. In Performance mode with D = 3 000 there is **no change at all** (they already stop at `TREE_SHADOW_NEAR = 3 000`, shadow_rate.rs:84-88). The billboard itself casts none (it would be a square). |
| Look of the billboard | The record's own side view, turned to the camera, **lit with an up normal** (like the ground), **receives no shadow** — so a far tree in a building's shadow is lit as if in sun. Same compromise the distant billboards already make (treelod.rs:15-16, world.rs:1636-1640). Acceptable at 20–40 px; visible if you push D to 12 000. |
| Alpha-test edges | **Unchanged**: both leaf cards and billboards are `Mask(0.5)` with `soft_edges` + prepass coverage (tree.rs:97-119; nif_material.rs). The billboard is one card, so the "nearest cards first" ordering is not lost — there is nothing to order. |
| Collision | **None.** Not derived from these entities. |
| CPU | +1 entity per tree (1 731): visibility-range sweep, `face_billboards` writes 1 731 `Transform`s per frame (they were already queried, now many more), `tree::order_leaves` still computes a matrix inverse per leaf entity even when culled. Order of 0.1–0.2 ms of CPU, hidden under the GPU at both resolutions [I]; a follow-up can skip both for trees beyond D. |
| GPU memory | none new: the billboard mesh + NifMaterial are the existing per-base `models.cache.billboard` entries (3 textures, already loaded for the fallback path). |
| `VisibilityRange` slots | Bevy keeps one GPU slot per *distinct* range: 2 per distinct D (parts, billboard) + up to 16 complements during fades (already in use by `fade.rs`). The row's 5 % steps mean a full drag adds ~38 slots; the table holds 65 535. |
| Mods | A TREE whose BNAM/billboard is missing keeps full geometry at every distance (no marker, no range) — safe, just no win; the report line's `M` counts only trees with a board. |
| Parity | **The real risk.** The original draws SpeedTrees whole to fTreeLoadDistance (25 000–40 000) [O]. Billboard-swapping at 6 000 inside the cells changes the picture at 86 m, and further out it changes silhouettes at a distance where the original still shows 3D trees. That is why it is a row and a flag, not a constant. |
| Settings default | Ships **on** at 6 000. If the owner wants "no change to the look by default", set `TREE_LOD_FULL`'s default to 0 and let the row/flag opt in — one-line change in the patch. |

---

## 6. Verification

### 6.1 First, measure the total tree cost with **no code** (2 runs)

The console already has a tree toggle — `tt` (`ToggleTrees`;
`schemas/script/functions.json`, alias of `ToggleTrees`). `console_toggles.rs:159-168` hides
every `LeafMaterial`/`BarkMaterial`/`BillboardMaterial` entity, i.e. whole SpeedTrees and
their billboards — exactly the quantity wanted here, even though the original's `tt` only
stops animated parts. A test aid types console lines for you
(`NVF_PLAY_TEST_CONSOLE`=<seconds>:<line>, nvf-play/src/console.rs:51). In `--play` at
Goodsprings, 1280×800:

```
(cd engine && NVF_PLAY_TEST_CONSOLE="6:tt;12:tt" cargo run --release --bin nvforever -- \
  --data "$D" --play --cell Goodsprings --hour 12 --weather NVWastelandClear \
  --no-sound --no-music --no-messages --run-seconds 18 --size 1280x800 \
  --log-frame-times 4 --sun-shadows --msaa 4)
```

Trees are hidden 6–12 s. Compare the 8–12 s window (trees hidden) with the 12–16 s window
(trees shown). That delta is **S × 8.1 ms**, the ceiling for everything in this report —
multiply by F (§4.2) for the expected win at your D. (No `--log-frame-times` windows inside
6 s; discard the first window.)

### 6.2 A/B the patch

Baseline first, then the two candidate distances, then the baseline again (drift check); the
panels' own numbers are good to ±0.1 ms within a run but move 2.5–3× between runs
(exp-quality-budget.md §1):

```
# A: off (today's behaviour)
(cd engine && cargo run --release --bin nvforever -- --data "$D" --explore --cell Goodsprings \
  --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 \
  --size 1280x800 --log-frame-times 4 --graphics vanilla --sun-shadows --msaa 4 \
  --tree-lod-distance 0)

# B1: D = 6000 (the shipped default; omit the flag)
... --tree-lod-distance 6000

# B2: D = 3000 (the performance choice)
... --tree-lod-distance 3000

# C: native
... --size 3024x1898 --tree-lod-distance 6000
```

Read the 8–12 s and 12–16 s windows of each (`frame time: … ms mean`), and discard the session
if A(first) and A(last) differ by more than 1 ms. To compare three distances **inside one
run** (no drift), use `--play` with the row:

```
(cd engine && NVF_PLAY_TEST_SETTINGS="8:tree-distance=1,12:tree-distance=0.5,16:tree-distance=0.1" \
  cargo run --release --bin nvforever -- --data "$D" --play --cell Goodsprings --hour 12 \
  --no-sound --no-music --no-messages --run-seconds 20 --size 1280x800 --log-frame-times 2 \
  --sun-shadows --msaa 4)
```
(`tree-distance` 1.0 / 0.5 / 0.1 = 6 000 / 3 000 / 600 units.)

### 6.3 Log lines that prove it took effect

| Line | Source | Before | After |
|---|---|---|---|
| `tree LOD: <far> of <total> SpeedTree refs drawn as billboards beyond <d> units` | new, every 2 s and on change | absent | `far` ≈ 60–80 % of `total` (e.g. `1180 of 1731 … beyond 6000 units`); with `--tree-lod-distance 0`: `0 of 1731 … beyond 0 units` |
| `cells loaded in … shapes <n>` and the overlay's `shapes` | main.rs:2480 / main.rs:2214 | 3 590 at Goodsprings | **+1 per tree = 5 321** (1 731 boards) |
| overlay `speedtree <n>` | main.rs:2214 | 1 731 | **unchanged 1 731** (refs, not meshes) |
| `shadow casters per cascade: Sun for view: [a, b, c]` | graphics.rs:540 (logged with `--log-frame-times`) | e.g. `[77, 380, 1487]` on an exterior run | the far cascade drops by one or two per far tree that was in it (hundreds at D = 3 000) |
| `LOD chunks … trees <n>` | lod.rs:444 | the `--tree-distance` billboards count | unchanged |
| no `More than 65535 distinct VisibilityRange`s warning | bevy_render | — | must stay absent |

A tree at 6 000 units must be visibly **there** but flat: two screenshots (`--screenshot`,
same pose) at D = 0 and D = 6 000 should differ only in the far half of the trees; the diff
should show no holes and no doubled edges (that is the complement test in the flesh).

### 6.4 What would falsify the win

- A/B at 1280×800 gives < 0.1 ms while the console `tt` run says trees cost > 1.5 ms → the
  saved work is concentrated in near trees; try D = 3 000 (and then half-cards, §4.5).
- A/B at native gives < 0.5 ms → the trees in this view are a small share; the change is not
  worth its risk in that view (it will still pay at Novac/Primm, where a bush fills a quarter
  of the screen: the prepass there was 1.74 of 6.3 ms).

---

## 7. Not verified, and housekeeping the change needs

**Not verified (no build allowed):** that the patch compiles; I checked every signature it
touches against the tree and against `~/.cargo/registry/.../bevy_camera-0.20.1`
(`VisibilityRange`'s three fields, `is_visible_at_all`, `check_visibility_ranges`,
`check_visibility_cpu_culling`'s `VisibleEntityRanges` gate), `VisibilityRange` hashing, and
the `Component + Clone` requirement of `tree::spawn`'s `extra: impl Bundle + Clone` (that is
why `TreeLodPart` derives `Clone, Copy`). The two most likely first-compile snags are
(1) a clippy `type_complexity`/`too_many_arguments` note on the new system (alls are on it)
and (2) `clippy::derivable_impls` on `TreeLod`'s manual `Default` (it cannot derive: the
default is `TREE_LOD_FULL`, not 0).

**Not measured:** every ms in §4 is [I] from the fill model plus the two published tree
measurements. The console-`tt` run in §6.1 settles it in one launch.

**Housekeeping the patch does not do (deliberate, to keep it reviewable):**
- `docs/settings-reference.md`: add a `### tree-distance: Tree distance` section under
  "Display › Picture", in the style of `grass-distance` (that file documents each row's page
  text and its registration).
- `tools/smoke/scenarios.toml`: the scenario `draw-distance-sliders` (line ~970) should list
  `engine/nvforever/src/treelod.rs` in its `paths` and drive the new row
  (`NVF_PLAY_TEST_SETTINGS` … `tree-distance=0.5`) with a check for
  `settings: tree-distance 50%` — the settings page logs one line per row as it changes.
- `docs/spec-notes/speedtree.md` "Distant trees" (line 184-194) should gain one sentence: the
  loaded cells' trees become their BNAM billboard beyond the Tree distance row, and why
  (fill), with the 0 = off rule.
- `quality.rs::MAPPED`/`UNUSED` (fTreeLoadDistance is in `UNUSED`, line 125): a preset could
  set `tree-distance` from it, but it needs a `Map` variant for an absolute distance
  (0/25 000/26 000/40 000), not a part. Skip until asked.
- The `tree::order_leaves` and `world::face_billboards` CPU follow-ups of §5 (skip trees
  beyond D).

**Where to look first when reading the patch:** `fade::drawn_beyond` (§3.2's arithmetic is
the whole trick), then `treelod::range_loaded_trees`, then the three lines in `world.rs`
`spawn_ref`. Everything else is plumbing.
