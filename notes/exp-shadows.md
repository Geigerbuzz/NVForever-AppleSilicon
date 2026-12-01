# exp-shadows — the sun's shadow cascades, round 2 (Apple/Metal)

Subagent experiment. Repo at `…/opencode/nvf`, **read-only: nothing was built, run or
launched; no tracked file was touched.** Patch: `reports/patches/shadows.patch` (a sketch —
`git apply --check` passes, it has not been compiled). Sibling report on the
`--sun-shadows=performance` anomaly: `reports/exp-shadow-anomaly.md` (its patch is
`reports/patches/shadow-fix.patch`); numbers taken from it are marked **[L]** (a run log on
this machine) or **[D]** (a doc in the tree).

Tags: **[observed]** = a file or log in the tree says it, with file:line; **[inference]** =
my arithmetic from those; **[hypothesis]** = a guess about this machine, falsifier named.

---

## 0. Verdict, and three corrections to the brief

1. **A two-cascade mode already exists and is correctly split.** `PERFORMANCE_CASCADES = 2`
   (`shadow_rate.rs:82`), set at start-up (`main.rs:1196-1198`) and by the settings row
   (`set_performance`, `shadow_rate.rs:100-123`); with `--sun-shadows=performance` there is no
   arms' shade light either (`player_body.rs:331`). What is wrong is **not** the count: it is
   the **phasing** (both cascades in the same frame, `shadow_rate.rs:175`) and the **cadence**
   the two-cascade split gives the far map (every other frame, where Quality draws its far map
   every fourth). Under that, Performance draws its far map — which holds 874 of its 891
   casters **[L]** — twice as often as Quality draws its own. That is the same conclusion as
   `exp-shadow-anomaly.md` §1.1, reached from the same lines; §1.2 below adds the missing
   half: **`performance` is not pathological, it is merely much less ahead than the presets
   assume** (−0.30 ms on the 4070, not −0.9), and it costs *fewer* depth passes but *more*
   caster draws per frame than Quality.
2. **On this Mac the far cascade's *draw* is not where the 1.7–1.9 ms goes.** The shadow delta
   fits `1.86 ms/Mpx × Mpx − 0.19 ms` over 1280×800 and 3024×1898 (both measured, **[L]**
   `exp-quality-budget.md` §0.3/§3). The intercept says the *whole* per-view machinery — 1.75
   depth passes a frame, their culling, their indirect parameters, their encoders — is
   **under ~0.3 ms** at 1280×800; the money is the **9-tap shadow sample every receiver
   fragment takes** (`shadow_sampling.wesl:101-148`), which no cascade-scheduling change can
   touch. So the three changes below are worth about **0.1–0.3 ms of the 1.7 ms here**, and
   the biggest pixel lever on this GPU is the *filter*, not the cascade budget (§4.3). On a
   CPU-bound machine (the Windows figures in the tree) the same changes are worth 0.3–0.7 ms.
3. **The `--shadow-thin` aid measures the wrong thing, which is why it "does not pay".** Its
   key is the bounding radius over the distance *from the camera* (`shadow_thin.rs:75-81`), a
   property of the object and the viewer. A caster's shadow is its **silhouette seen from the
   sun**, so the quantity that decides whether a shadow can be seen at all is the caster's
   light-space extent over the **cascade's texel size** — which the engine already computes,
   for every caster, in `sun_casters_over_slice` (`sky.rs:1556-1564`). Change (b) is that same
   test moved into the existing loop, at 2 texels = the Gaussian's own reach.

Net: the far cascade is *cheap in milliseconds already* at 1280×800; it is expensive in
**peak frames** (two passes in one frame, in Performance mode) and in **wasted work** (maps
redrawn with identical matrices). The budget in §4 is what keeps a 120 fps loop at 8.33 ms.

---

## 1. What each cascade costs

### 1.1 The split, and the texels

`sky::shadow_cascades` (`sky.rs:1607-1616`): `first_cascade_far_bound = distance/12`,
`maximum_distance = distance × reach`, `overlap 0.2`. Bevy's bounds are geometric from the
first bound to the maximum (`bevy_light-0.20.1/src/cascade.rs:41-56`), so at the default
`--shadow-distance 8000` (`sky.rs:127`) and `reach 1.0`:

| cascades | bounds | spans (units) | spans (m) | texel † |
|---|---|---|---|---|
| 3 (Quality) | 667, 2309, 8000 | 5..667 / 534..2309 / 1847..8000 | 0.1..9.5 / 7.6..33 / 26..114 | 0.78 / 2.70 / 9.34 |
| 2 (Performance) | 667, 8000 | 5..667 / **534..8000** | 0.1..9.5 / **7.6..114** | 0.78 / **9.34** |
| 2, `fine-shadows` (reach 1.5) | 667, 12000 | 5..667 / 534..12000 | 0.1..9.5 / 7.6..171 | 0.78 / 14.0 |
| 1 (the moon) | 3000 | 5..3000 | 0.07..43 | 3.5 |

† `texel = ceil(2.391 × far_bound)/2048` — the cascade's ortho box is fitted to the slice's
body diagonal (`bevy_light` `calculate_cascade`), the camera's vertical FOV is 59.9°
(`main.rs:2147-2152`, the 75° setting at 4:3), so the diameter ≈ 2.39 × the far bound at
16:10, and the map is 2048² (`graphics.rs:327`, `DirectionalLightShadowMap` inserted at
`:476`). 1 game unit ≈ 1.43 cm. **[inference]**

Consequences, and they are the whole story of "2 vs 3 cascades":

- The **far cascade's texel size is set by `maximum_distance` alone**, identical in both
  layouts (9.34 units = 13.4 cm). A two-cascade mode does not degrade far shadows; it
  degrades the **7.6–33 m band** (2.70 → 9.34 units, 3.5× coarser) by merging Quality's
  middle cascade into the far one. Moving `first_cascade_far_bound` out does **not** help the
  far cascade — for 2 cascades Bevy's bounds are `[first, max]` whatever `first` is — it only
  makes the *near* cascade coarser. The present split is the right one for "close shadows
  crisp".
- `--shadow-distance 6000` in Performance mode would shrink the far texel to 7.0 units
  (10 cm, better) and the near one to 0.58 units (better still), at the cost of shadows
  ending at 86 m instead of 114 m. **Not in the patch** (it changes `SkyState`'s distance, a
  settings-row value): measure it with `shadow-distance=6000` in `--graphics-cycle` first.

### 1.2 Casters, passes and update rates

Casters are **[L]** — the engine's own `shadow casters per cascade` line
(`graphics.rs:529-540`, from `CascadesVisibleEntities`), Goodsprings 12:00, this machine:
`[17, 162, 920]` for Quality, `[17, 874]` for Performance. Novac 07:00 (the brief's
78/750/1,750) is the doc's count after the "casters over the slice" fix
(`graphics-enhanced.md` §5.7, `sky.rs:1542-1569`), i.e. the sun at 15° is the worst hour.

| | Quality (staggered) | Performance today | Performance, this patch |
|---|---|---|---|
| maps in the tiling | 3 layers | 2 layers | 2 layers |
| update rate, nearest → far | 1, ½, ¼ | ½, ½ | ½, ¼ |
| depth passes / frame | 1.75 | 1.00 | **0.75** |
| peak passes in one frame | 2 | **2** | **1** |
| caster draws / frame (Goodsprings) | 328 | 445 | **227** |
| `LoadOp::Clear` of a 2048² depth layer / frame | 1.75 (29 MB) | 1.00 (17 MB) | 0.75 (13 MB) |

Performance's far map is the **union of Quality's middle and far cascades** (534..8000
against 1847..8000), so by depth it holds both their casters; its measured 874 are *close* to
Quality's 920 only because the mode also stops trees beyond 3,000 units (`TREE_SHADOW_NEAR`,
`shadow_rate.rs:86,141-170`) — without that rule it would be Quality's middle and far lists
added together. That one map is the whole of the "2 vs 3" difference, and before this patch it
was drawn twice as often as Quality draws its own far map. Passes and casters move in opposite
directions between the layouts; which wins is the sibling's question, and its answer (0.30 ms
on the 4070) stands.

### 1.3 Where the fill goes

| item | 1280×800 | note |
|---|---|---|
| shadow **sampling** in the lit pass, 9 `textureSampleCompare` per fragment (`shadow_sampling.wesl:101-148`, dispatched at `:259`) | ≈1.4–1.7 ms | one cascade is sampled per fragment, plus a second in a cascade's 20 % overlap band (`shadows.wesl:236-259`); scales with *window pixels* |
| the maps' raster: 2048² depth-only, no colour, no MSAA, one layer per cascade | ≤0.1 ms a cascade | 16.8 MB clear+store per drawn layer ≈ 0.08 ms at 200 GB/s; the third cascade is 1.24 M triangles at Goodsprings (`frame-rate-audit.md` §9, RenderDoc) |
| per-view CPU: culling, batch sets, indirect parameters, encoder | ≤0.1 ms a cascade on this Mac | >1 ms of the render thread on the Windows path before bindless (`graphics-enhanced.md` §5.5); the whole fixed term here is ≤0.3 ms (§0, point 2) |

So: **the maps are cheap, the receivers are expensive.** Every scheduling change in this
report moves the first three rows, i.e. at most 20 % of the shadow cost on this machine — but
all of the shadow *peak*, which is what an 8.33 ms budget feels.

### 1.4 Does Performance mode already give 2 cascades? (the brief's question)

Yes, verified end to end: `PERFORMANCE_CASCADES = 2` (`shadow_rate.rs:82`) →
`main.rs:1196-1198` at start-up and `set_performance` (`:100-123`) from the settings row →
`sun_shadow_quality` builds `CascadeShadowConfig` from `SkyState::shadow_cascades`
(`graphics.rs:697-707`) → `Cascades` → the renderer allocates `num_directional_cascades +
spot maps` layers (`light.rs:1538-1558`). The one pathological *shape* is
`PERFORMANCE_SCHEDULE = [(2,0),(2,0)]`: alternate frames carry two shadow passes and the
frames between carry none, while this Mac's frame is fill-bound and the compiler/display sees
a bursty stream. A bursty workload cannot be cheaper than its heavy frame, and 120 fps is set
by the heavy frame. That is change (a).

---

## 2. The three changes

### (a) Performance: one cascade a frame, and the far map on Quality's cadence

`shadow_rate.rs:175`.

```rust
pub const PERFORMANCE_SCHEDULE: [(u32, u32); 2] = [(2, 0), (4, 1)];   // near ½, far ¼
```

- The **near cascade keeps exactly today's cadence** (every other frame) → near-field shadows
  unchanged, frame for frame.
- The **far cascade goes from every 2nd to every 4th frame** — the cadence Quality already
  gives its own far cascade, and the map that holds 874 of the 891 casters.
- **Never two in one frame.** `held_mask` (`shadow_rate.rs:185-190`) with these phases draws
  1, 0, 1, 1 maps on four consecutive frames: mean 0.75, peak 1.
- This is `shadow-fix.patch` hunk 1 (`[(2,0),(4,2)]`) with one phase changed: theirs draws
  1, 0, 2, 0 maps on four frames — its far map lands on the same frame as the near one (frame 2
  of each four), so its mean is 0.75 but its **peak is still 2 passes**. One phase is the whole
  difference between that and 1, 0, 1, 1. Both patches rewrite the same line; **apply one, not
  both.**

Expected: **mean −0.02 to −0.05 ms, peak −0.1 to −0.2 ms** at 1280×800 **[inference]** (0.25
fewer passes a frame of a fixed term that is ≤0.3 ms in all, so a pass is ≤0.15 ms; the raster
part of it is 0.08). Visual risk: the far cascade's moving shadows lag up to 3 frames (33 ms)
instead of 1 — which is exactly what Quality's far cascade does today, in the band from 534
units out. Nothing in the near cascade changes.

### (b) Automatic caster thinning by the cascade's own texels (on by default, 2 texels)

`sky.rs:1556-1565` — inside the loop that already computes each caster's light-space extent
per cascade:

```rust
let thin = min_caster_texels() * c.texel_size;      // MIN_CASTER_TEXELS = 2.0
…
reach.min_element() >= thin && overlaps(&outline, centre, reach + margin)
```

Why this is free, and why the existing aid is not:

- A caster's shadow **is** its silhouette seen from the sun (that is what an ortho shadow map
  records), so a caster that covers fewer than two texels cannot darken a texel by more than
  one tap of the filter. The filter is Castaño 13 as nine hardware compare samples spanning
  ±2 texels (`shadow_sampling.wesl:101-148`); its centre tap carries 49/144 = 34 % weight, so
  a one-texel caster can darken a pixel by at most 34 %, and *which* texel it grazes is
  arbitrary — a shimmer, not a shadow.
- Because the test is per **cascade**, its threshold scales with the cascade: 1.56 units (2.2 cm)
  in the nearest cascade — nothing in the game is that thin, so **near shadows are untouched**
  — and 18.7 units (27 cm) in the far one, which is where the fences, wires, sign posts and
  small rocks are. That is precisely "keep close shadows crisp, make the far cascade cheap".
- `shadow_thin.rs:5-10` measured the aid "not paying" and its default stayed 0
  (`shadow_thin.rs:45`); that measurement predates bindless NIF materials
  (`graphics-enhanced.md` §5.6), when every alpha-tested material was its own batch set in
  every cascade.

Expected: **−0.01 to −0.05 ms** at 1280×800 on this Mac **[inference]** (the fixed term is
≤0.3 ms; the far cascade's pass is a fraction of it), and 0.05–0.2 ms on the CPU-bound
Windows path. Risk: a thin caster's shadow disappears in the *far* cascade only; test aid
`NVF_PLAY_TEST_SHADOW_CASTERS=<texels>` (0 = off) and the screenshot check in §6.

### (c) Hold a cascade whose light-space grid did not move — and skip one the fog hides

`shadow_rate.rs:215-274` (`hold_cascades`), new `unchanged()` and `fog_hidden()`.

Bevy rounds every cascade's grid to **whole texels** — `near_plane_center` is floored to
multiples of `cascade_texel_size` and `cascade_diameter` is `ceil`ed
(`bevy_light-0.20.1/src/cascade.rs:285-300`) — for shadow stability. So if a cascade's
matrices are unchanged since the frame that drew its map, **drawing it again writes the same
depth in the same texels**: holding it is invisible, not merely imperceptible. This is the
exact form of "distance-based cascade skipping": the grid's quantum *is* the distance, 0.78
units near and 9.34 far, so the far cascade needs 13 cm of camera movement (or the equivalent
turn) before its map can differ, and the near one never stops changing.

- **Hold** a cascade (never the nearest) when its `clip_from_world`, `world_from_cascade` and
  `clip_from_cascade` all equal the kept ones, for at most `UNCHANGED_HOLD_FRAMES = 8` frames
  (66 ms) — the bound exists because a *caster* can move while the view does not: without it a
  walking NPC's far shadow would freeze for as long as the player stands still.
- **Hold** a cascade the fog hides: `fog_hidden()` holds cascade `i ≥ 1` when
  `fog::share(near, far, power, near_bound_i) ≥ 0.995` — its whole slice is fog colour, so lit
  and shadowed are the same pixel. It uses `SkyState::fog_override` or `fog()`
  (`sky.rs:945-960`) exactly as `update_sky` does (`sky.rs:2042-2047`), i.e. what the shader
  gets. Indoors (cell XCLL fog often ends at a few thousand units) and under heavy weather this
  drops the far cascade; in clear Mojave weather at noon it never fires. Held, not rebuilt:
  the cascade count and split are untouched, so the weather fading cannot pop the shadow
  layout.

Expected at 1280×800: **−0.03 to −0.08 ms mean, and the far cascade's whole cost (−0.05 to
−0.15 ms) on any frame after the view has settled** **[inference]** — a still camera draws the
far map once and then not at all, which is most of a bench run and of a player standing at a
vendor. It also removes the stagger's *visual* debt: today a held cascade carries matrices up
to 3 frames old, which is why a fast turn can leave the view's edge outside a held cascade
(`shadow_rate.rs:26-28`); with the grid test a cascade is only held when the old matrices are
still exactly right. Risk: a moving caster's far shadow lags up to 66 ms while the camera is
still (33 ms today); the near cascade is excluded.

---

## 3. Metal: nothing separate, and no per-frame clear or copy

**[observed]**, all of it:

- **One texture, one layer per cascade.** `directional_light_depth_texture` is a single
  `D2Array` depth texture, `num_directional_cascades_enabled + spot_light_shadow_maps_count`
  layers at `shadow_map.size²` (`light.rs:1538-1558`); cascades are **layers, not separate
  textures**. Format `CORE_3D_SHADOW_MAP_FORMAT` (D32) on every backend.
- **No full-map clear, no copy.** Each *drawn* cascade gets its own depth attachment with
  `Some(0.0)` — "we want a new depth attachment for each view, so that the view is cleared for
  each view" (`light.rs:2001-2008`) — and the pass stores (`StoreOp::Store`,
  `light.rs:3116-3130`). One clear of one 2048² layer, 16.8 MB, per drawn cascade. There is no
  pass over the whole array, no resolve, no readback, no copy; a *held* cascade is skipped
  before the pass is begun (`per_view_shadow_pass`, `light.rs:3031-3037`), so its layer is not
  even touched. Metal's per-pass cost is a barrier and a load/store action, not a blit.
- **The held path does bind and sample the stale map — correctly.** The same texture, the same
  array index, read through the same cascade matrices, which `hold_cascades` has just restored
  from the frame that drew it. The one way this could break is the texture being *reallocated*
  (a shadowed spot light changing the layer count), and that is handled: `prepare_lights`
  compares the texture id and clears the hold for the frame
  (`light.rs:1560-1580`, logging `held shadow maps: a new directional shadow texture`). No log
  on this machine contains that line **[L]**.
- **What the held path still pays** (the same finding as `exp-shadow-anomaly.md` §1.4): the
  main-world per-cascade culling (`check_dir_light_mesh_visibility`) and this engine's own
  slice + thinning pass (`sky.rs:1542`, registered at `main.rs:1649`) run every frame for held
  cascades too; the render world skips only the pass (`per_view_shadow_pass`) and the GPU
  preprocess dispatches (`gpu_preprocess.rs:1083-1109`). Cheap follow-on, not in the patch:
  skip `sun_casters_over_slice` for held cascades (their matrices are the drawn frame's, so the
  list this frame would come out identical) — needs `.after(shadow_rate::hold_cascades)` on
  `main.rs:1649`. Worth ~0.05–0.15 ms of main thread **[inference]**.
- **Water.** The reflection camera gets its own set of the sun's cascades
  (`reflection.rs:12-16`) and draws the scene again, so the shadow views double on water. Emptying the reflected
  casters was measured at 0.12 ms of shadow-pass GPU time and nothing of the frame
  (`reflection.rs:38-41`), so there is nothing to win there either — but it *is* the first
  confound to pin off (`--graphics-only no-water-mirror`) in any A/B.

---

## 4. The shadow budget

### 4.1 The setting

`--shadow-budget=<casters>,<passes>` (`shadow_rate.rs` `ShadowBudget`, inserted by
`ShadowRatePlugin`; the argument sits beside `--shadow-thin`, `main.rs:361-367` today). 0 for
either is no cap, which is the default, so nothing changes until it is set. It degrades in the
order a player would choose:

1. **`passes`** — the most cascade maps one frame may draw. The nearest cascades are drawn
   first; the farthest are *held over* to the next frame (their maps and matrices kept, i.e.
   the same mechanism as the stagger — no re-split, no cascade count change). Never more than
   `UNCHANGED_HOLD_FRAMES` in a row: the code only defers a cascade whose `since[i] < 8`, so
   with `passes=1` in Quality mode every cascade is still redrawn at least every 66 ms.
2. **`casters`** — the most casters one cascade may draw. Sorted by the silhouette's area in
   the cascade's light space, largest first, truncated: the smallest and farthest go, which
   is exactly (b) made explicit and adjustable.

Suggested rows: Performance = `0,1` (one pass a frame, already what (a) gives, as a hard
guarantee), Quality = `1400,2` (the middle cascade keeps ≤1,400 casters; no frame draws three),
and a low-end row `600,1`.

### 4.2 Sketch (this is the patch, `shadow_rate.rs` `hold_cascades`)

```rust
if mask != 0 {                                   // some cascade is already held: kept maps exist
    // …unchanged-grid hold and fog hold, per cascade index ≥ 1…
    if budget.passes > 0 {
        let mut drawn: Vec<usize> = (0..count.min(32)).filter(|i| mask & (1 << i) == 0).collect();
        while drawn.len() > budget.passes {
            let Some(at) = drawn.iter().rposition(|&i| since[i] < UNCHANGED_HOLD_FRAMES) else { break };
            let i = drawn.remove(at);            // the farthest eligible one
            mask |= 1 << i;                      // held this frame, drawn next
        }
    }
}
```

…and for the caster cap, `sky.rs` `sun_casters_over_slice`, after the slice and texel culls:

```rust
if budget.casters > 0 && list.entities.len() > budget.casters {
    let area = |e: Entity| -> f32 { /* |m.row0·half| × |m.row1·half| in light space */ };
    list.entities.sort_by(|a, b| area(*b).total_cmp(&area(*a)));
    list.entities.truncate(budget.casters);
}
```

Both are idempotent per frame, need no state beyond the existing `kept`/`since`, and a cascade
never goes more than 8 frames without a draw.

### 4.3 What would actually buy a millisecond on this GPU (not in the patch)

The sampling is ~85 % of the shadow cost here (§0, point 2), and two levers touch it:

1. **The filter.** `--graphics-cycle "vanilla;shadow-filter-hardware"` at 1280×800: the
   Gaussian is 9 compare taps (`shadow_sampling.wesl:259`), the hardware filter is one bilinear
   compare (`:9-25`). On the 4070 this measured nothing (6.20 vs 6.28 ms, `frame-rate-audit.md`
   §9) — that machine was not fill-bound; this one is. **One bench slot.**
2. **A cheaper kernel for the far cascades only.** The same file could take the cascade index
   and use a 4-tap kernel for `array_index ≥ 1`. Far texels are 13.4 cm and the 9-tap Gaussian
   smears them over 54 cm; a 4-tap over ±1 texel would cost ~half the taps for the fragments in
   the far slice and make far shadow edges *harder* (13.4 cm instead of 54 cm of softening) —
   a visible change in exactly the band where shadows are already coarse. Worth a round of its
   own with the §6 screenshots; not sketched here.

---

## 5. Expected milliseconds

Fixed points **[L]**, this machine, Goodsprings noon, 1280×800, sun shadows on 8.12 ms vs off
6.41 ms, and the two-resolution fit (§0, point 2). Delivered as a change against that frame, so the
table reads "of the 1.7 ms of shadow".

| change | 1280×800 (1.024 Mpx) | native 3024×1898 (5.74 Mpx) | note |
|---|---|---|---|
| (a) `[(2,0),(4,1)]` | peak **−0.1…−0.2**, mean −0.02…−0.05 | peak −0.1…−0.2, mean −0.02…−0.05 | the peak is the point; the fixed term does **not** scale with pixels |
| (b) 2-texel thinning | −0.01…−0.05 | −0.01…−0.05 | far-cascade draw only |
| (c) unchanged-grid + fog hold | −0.03…−0.08 mean; −0.05…−0.15 on any frame after the view settles | same | far-cascade draw only |
| budget `0,1` (Quality, instead of (a)) | −0.1…−0.15 mean, −0.15…−0.25 peak | same | one pass of 1.75 |
| (a)+(b)+(c) and the budget at `0,2` | **≈ −0.15…−0.35 mean, −0.3…−0.5 peak** | same absolute, ≈5–10 % of the 10.5 ms shadow | |

Two things that follow and should be said plainly:

- The **shadow cost at native is 10.5 ms** (46.59 − 36.12 **[L]**), i.e. a native-resolution
  frame cannot hold 8.33 ms with these shadows whatever the cascade layout: 1.86 ms/Mpx
  × 5.74 Mpx. Nothing in this report changes that; the cascade budget is a *peak and pacing*
  tool on this machine, and a *real* win only where the frame is CPU/per-view-bound.
- Against the brief's premise: the far cascade is not "a big extra pass" in milliseconds here
  (it is a big extra *caster list* at Novac 07:00); it is big in **work that can be skipped
  without a pixel changing** (c) and in **peak frames** (a).

---

## 6. Visual risk, and the screenshot acceptance

| change | visual risk | how it is checked |
|---|---|---|
| (a) | far cascade's moving shadows lag 1→3 frames in 534..8000 units (Quality's own cadence there) | frame-by-frame diff against `NVF_PLAY_TEST_SHADOW_STAGGER=0` (every map every frame): the tolerance #2063 used is 0.26 % / 0.61 % of pixels over 24/255 (`frame-rate-audit.md` §10) |
| (b) | shadows of sub-2-texel casters vanish **in the far cascade only** (fences, wires, posts, small rocks beyond ~26 m) | two runs, `NVF_PLAY_TEST_SHADOW_CASTERS=0` vs default, Novac 07:00 and Goodsprings 12:00; expect < 0.2 % of pixels over 24/255 and *no* shadow edge that moves |
| (c) | a mover's far shadow lags ≤66 ms while the camera is still; nothing near the camera | identical screenshots at a still pose (should be **exactly** identical, 0.00 %: the maps are byte-identical); then a `--npc-travel` walk with `--screenshot-delay` for the lag |
| budget | a cascade held over, ≤8 frames; casters dropped smallest-first | as (b)/(c) |

**Protocol** (all with `NVF_FIXED_FRAME_TIME_MS=8.33`, so frame *N* of two runs is the same
world state — `main.rs:1405-1413`):

1. **Acne.** Sun at 07:00 at Novac (`--hour 7`), `--msaa 1 --shadow-filter-hardware`, a ground
   plane filling the lower half; look for moiré/stripes at 26–114 m (the far cascade) and under
   every fence. Acne would mean a held map read with *new* matrices, which `same_layout` and
   the `unchanged()` test exist to prevent; the check is that the pattern is identical to
   `NVF_PLAY_TEST_SHADOW_STAGGER=0`.
2. **Peter-panning** (a shadow detached from its caster): an NPC walking across sunlit ground
   at 20–50 m (`--npc-travel`), `--screenshot --screenshot-delay 8`, once with the change and
   once with `NVF_PLAY_TEST_SHADOW_STAGGER=0` (every map every frame, the reference). The
   shadow may trail its caster by the schedule's period — ≤ 1 frame today, ≤ 3 in (a), ≤ 8 in
   (c) — but it must never *float*, i.e. leave the ground contact, and it must not jump back
   when the map is redrawn.
3. **The pixel diff.** The tree's own criterion ("differ by more than 24 of 255", e.g.
   `frame-rate-audit.md` §9): decode both PNGs (8-bit, non-interlaced) and count:

   ```python
   # pngdiff.py a.png b.png -> % of pixels differing by more than 24 of 255
   import sys, zlib, struct

   def png(path):
       d = open(path, 'rb').read(); i = 8; idat = b''
       while i < len(d):
           n, kind = struct.unpack('>I4s', d[i:i+8]); body = d[i+8:i+8+n]; i += 12 + n
           if kind == b'IHDR':
               w, h, depth, color, _, _, interlace = struct.unpack('>IIBBBBB', body[:13])
               assert depth == 8 and interlace == 0, (depth, interlace)
           elif kind == b'IDAT':
               idat += body
       bpp = {0: 1, 2: 3, 4: 2, 6: 4}[color]            # grey, RGB, grey+alpha, RGBA
       raw = zlib.decompress(idat); stride = w * bpp
       rows = []; prev = bytearray(stride); i = 0
       for _ in range(h):                                # undo the per-row filters
           f = raw[i]; i += 1
           line = bytearray(raw[i:i+stride]); i += stride
           for x in range(stride):
               a = line[x-bpp] if x >= bpp else 0
               b = prev[x]
               c = prev[x-bpp] if x >= bpp else 0
               if f == 1: line[x] = (line[x] + a) & 255
               elif f == 2: line[x] = (line[x] + b) & 255
               elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
               elif f == 4:
                   p = a + b - c; pa, pb, pc = abs(p-a), abs(p-b), abs(p-c)
                   line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
           rows.append(line); prev = line
       return w, h, bpp, rows

   (wa, ha, ba, a), (wb, hb, bb, b) = png(sys.argv[1]), png(sys.argv[2])
   assert (wa, ha, ba) == (wb, hb, bb)
   over = sum(1 for y in range(ha) for x in range(0, wa * ba, ba)
              if max(abs(a[y][x+k] - b[y][x+k]) for k in range(min(3, ba))) > 24)
   print(f"{100 * over / (wa * ha):.2f} % of pixels over 24/255 of {wa}x{ha}")
   ```

   Two runs of the same build differ in 0.03–1.2 % from swaying grass alone
   (`frame-rate-audit.md` §9) — so *keep the camera still*, and read anything above that band as
   a real change.

---

## 7. Bench commands

Frame cost, vsync off, one set per 10 s window, 40 s a run, two interleaved runs per variant
(`reports/bench.sh` wraps the load/present-mode checks; below are the raw commands):

```bash
EXE=~/Games/NVForever-native/nvforever        # a release build
DATA="$HOME/Games/FalloutNV/Data"
S=1280x800                                    # then 3024x1898 for "native"
SCENE="--cell Goodsprings --explore --no-sound --no-voice --no-music --hour 12"

# 0. The baseline pair the whole report is anchored to.
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S \
  --log-frame-times 10 --seconds 40 --graphics vanilla
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S \
  --log-frame-times 10 --seconds 40 --graphics vanilla --no-sun-shadows

# 1. The mode itself is not a --graphics-cycle key: one run each, Quality against
#    Performance (read "shadow casters per cascade:" to confirm the scene).
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S --sun-shadows=quality \
  --log-frame-times 10 --seconds 40
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S --sun-shadows=performance \
  --log-frame-times 10 --seconds 40
#    …and 2 against 3 cascades at one cadence shape, in one run (Quality's stagger):
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S --sun-shadows=quality \
  --log-frame-times 10 --graphics-cycle "vanilla;vanilla,cascades=2"

# 2. (b): the thinning's own log line ("shadow thinning: ratio … of … references"),
#    and the far cascade's size breakdown, 0 vs 2 texels.
NVF_FIXED_FRAME_TIME_MS=8.33 NVF_PLAY_TEST_SHADOW_CASTERS=0 "$EXE" --data "$DATA" $SCENE \
  --size $S --sun-shadows --log-frame-times 10 --seconds 40
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S --sun-shadows \
  --log-frame-times 10 --seconds 40          # 2 texels, the new default

# 3. (c): still camera. With the change the far cascade draws once; without it, every 4th
#    frame. Watch "frame time:" (mean) and the split row's shadow passes.
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S --sun-shadows \
  --log-frame-times 10 --seconds 40
NVF_FIXED_FRAME_TIME_MS=8.33 NVF_PLAY_TEST_SHADOW_STAGGER=0 "$EXE" --data "$DATA" $SCENE \
  --size $S --sun-shadows --log-frame-times 10 --seconds 40

# 4. The budget, as a hard cap: one cascade a frame on Quality.
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size $S --sun-shadows \
  --shadow-budget=0,1 --log-frame-times 10 --graphics-cycle "vanilla;vanilla,no-sun-shadows"

# 5. The worst hour (the brief's Novac 07:00), where the far cascade is largest.
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" --cell Novac --explore --hour 7 \
  --no-sound --no-voice --no-music --size $S --sun-shadows --log-frame-times 10 --seconds 40

# 6. Native resolution: the shadow slope, i.e. whether anything here can matter at all.
NVF_FIXED_FRAME_TIME_MS=8.33 "$EXE" --data "$DATA" $SCENE --size 3024x1898 --sun-shadows \
  --log-frame-times 10 --seconds 40
```

Two traps that have bitten this project already: `--log-frame-times` turns vsync off but the
*compositor* may not (compare means strictly below 8.333 ms to know a run was uncapped
**[L]** `exp-quality-budget.md` §1), and the machine must be idle (a 2.6–3.2× swing inside one
run, same source). Pin the confounds: `--graphics-cycle "vanilla,no-water-mirror;…"`, keep the
window visible and unoccluded, and read the `shadow casters per cascade:` line to know the
scene is the same one.

---

## 8. What is in the patch, and how it relates to `shadow-fix.patch`

`reports/patches/shadows.patch` (3 files, 243 lines added; `git apply -p1` from the repo root,
`--check` passes; **not compiled**):

1. `engine/nvforever/src/shadow_rate.rs` — `PERFORMANCE_SCHEDULE = [(2,0),(4,1)]`; the
   `ShadowBudget` resource and `--shadow-budget` parsing; `UNCHANGED_HOLD_FRAMES`,
   `unchanged()`, `fog_hidden()`, the pass budget and the `since` bookkeeping in
   `hold_cascades`; the schedule test updated (`[0b10,0b11,0b10,0b01,…]`, 0.75 maps a frame,
   never two) plus tests for the grid test, the budget parser and the fog rule.
2. `engine/nvforever/src/sky.rs` — `MIN_CASTER_TEXELS = 2.0` with the
   `NVF_PLAY_TEST_SHADOW_CASTERS` aid, the per-cascade texel thinning in the existing retain,
   and the caster cap (largest silhouette first).
3. `engine/nvforever/src/main.rs` — the `--shadow-budget` argument and its wiring.

**Not in the patch, on purpose:** the shadow distance for Performance (6000, §1.1 — it
changes a settings-row value), the held-cascade culling skip (§3, needs a schedule ordering
change), the far-cascade filter kernel (§4.3), and anything to the vendored bevy_pbr.

**Conflict with the sibling patch:** both rewrite `PERFORMANCE_SCHEDULE`
(`shadow_rate.rs:175`) and its unit test. This one is `[(2,0),(4,1)]`, `shadow-fix.patch` is
`[(2,0),(4,2)]`; the difference is one phase, and it is the difference between one pass in
every frame and two passes in one frame of four. Apply one of the two, then this patch's other
hunks (they do not touch the same lines).

---

## 9. Verified, inferred, and what would falsify this

**[observed]** — the split arithmetic (`sky.rs:1607-1616`, `bevy_light` `cascade.rs:41-56`), the
texel quantisation (`cascade.rs:285-300`), the one-array texture and its per-cascade clears
(`light.rs:1538-1558`, `1990-2009`, `3116-3130`), the hold's two consultation points
(`light.rs:3031-3037`, `gpu_preprocess.rs:1083-1109`), the filter's 9 taps over ±2 texels
(`shadow_sampling.wesl:101-148`), one cascade sampled per fragment plus one in the overlap band
(`shadows.wesl:222-261`), the 2-cascade mode and its split (`shadow_rate.rs:82`,
`graphics.rs:697-707`), the caster counts and the 1.7 ms/10.5 ms shadow costs **[L]**.

**[inference]** — the ceiling in §5 (that the fixed term is ≤0.3 ms comes from a two-point fit
with ≈0 intercept and per-run noise of ±0.1–0.2 ms, so the honest statement is "under a third of
the shadow cost", not "0.2 ms"); every per-change millisecond; the 2.39 × far-bound diameter.

**[hypothesis]** — that the hardware filter or a 4-tap far kernel would pay on this GPU (§4.3),
and that Metal's burstiness (a two-pass frame every other frame) costs more than its work says.
**Falsifiers:** for §5, run commands 1/3/4 and read the *peak* frame (`frame time: … slowest`)
rather than the mean — if the peak does not move, (a) and the budget are worth nothing on this
machine and only (b)+(c)'s few hundredths remain. For §4.3, command 1 with
`shadow-filter-hardware` in the cycle: if the frame does not move, the sampling is not
tap-bound and the report's §0 ceiling is wrong about *why* it costs.
