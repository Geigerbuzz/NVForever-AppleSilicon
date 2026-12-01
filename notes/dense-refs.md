# dense-refs — what makes Big MT's densest window 17 ms, and what to do about it

Performance investigation, 2026-11-16. Repo read-only (`…/opencode/nvf`, branch
`exp-shipped-bugs`); **nothing was built, launched or edited**. Deliverables:
this note and `reports/patches/dense-refs.patch` (sketches, not applied).

Benchmark: **Big MT (OWB), `NVDLC03BigMT` (0x03000E81 as loaded; `0x01000E81` in the
DLC's own load order), grid (2,−4), `--pos 8192,-16384,0`,
`--sun-shadows --graphics enhanced --size 1280x800`** → 16.67–18.32 ms (55–60 fps),
CPU 29–31 ms/frame, 1.44–1.49 cores. Second case, from the Lonesome Road audit:
`NVDLC04RoadTunnel` (2.17 M tri, 0 rooms, 0 portals, 4 planes), `NVDLC04Silo02`
(995 k tri, 0 rooms/portals/planes), `NVDLC04DivideUlyssesTemple` (1.86 M tri, 1 portal).

Tags: **[observed]** = the code/data/log says it (file:line); **[inference]** = my
arithmetic or estimate; **[hypothesis]** = a guess that only a run can settle.

**In five lines.**

1. **The frame is reference/instance-bound**, not streaming-bound and not pixel-fill-bound
   in the usual sense: 30 ms of CPU work per 17 ms frame, no water reflection, no trees,
   opaque kit geometry, and the cost scales with the refs (§1.3 [inference]; §1.4 is the
   one run that splits CPU-prepare from GPU-geometry).
2. **All 3,994 refs in the ring are drawn at full detail**, because the distance sliders
   default to "100 % = no range at all" and loaded cells are cut out of the distant LOD
   forever; 2,197 refs are > 8,000 units away and 920 are > 12,000 (§2).
3. **The authored occlusion planes are ignored twice over**: exteriors need a flag that
   is off, and the eye query only exists in `--play`. Five planes sit in this window; the
   Divide's exteriors have 7–10 each (§3).
4. **28 of 39 OWB interiors have no rooms and no portals and no planes**, so they draw
   everything; Hi-Z is the only culling that works there, and synthesized occluders from
   their walls are the fallback (§4).
5. **Do H1 (Bevy Hi-Z, 12 lines) first, L1 (structure LOD from the game's own object
   blocks) for the big win, O1+O2 (authored planes, safe and observable) as the cheap
   honest one.** 17.0 → ~10.0 ms with H1+O1+L1, ~8.5 with the ref budget (§5).

---

## 0. What this checkout does and does not have

Three housekeeping facts that shaped the report:

1. **There is no `reports/` inside the repo and no `perf.sh` anywhere.** The audits live
   in `…/opencode/reports/` (a sibling of the repo), and the measurement harness in the
   tree is `…/opencode/reports/bench.sh` (it needs `measure.patch`'s
   `NVF_TEST_MEASURE=1` + `present mode …` line, which this tree does **not** contain —
   `grep -r NVF_TEST_MEASURE engine/` is empty). §6 gives commands that work without it.
2. **No game data in the checkout**, so no triangle counts for Big MT. Where I use the
   DLC audits' triangle counts (RoadTunnel etc.) I tag them; where I count references I
   used `fnvtool world refs` JSON already extracted next to the reports
   (`…/opencode/bigmt_refs.json`, 16,488 refs, plus `bigmt_heights.json`). Those counts
   reproduce the audit's 3,994 for the 5×5 at (2,−4) exactly [observed].
3. **`cell_buffer.rs` is not a draw buffer** (it is the AI's process-level cell buffer,
   `cell_buffer.rs:1-28`) and the streaming budgets are already tuned
   (`world.rs:481` 3 ms spawn, `world.rs:669` 2 ms take-in, `lod.rs:347` 4 ms rebuild,
   `world.rs:675` 24 MiB upload). Streaming is not where the win is — §1.1.

---

## 1. The 17 ms: refs, fill or streaming?

### 1.1 Streaming is out [observed]

At a fixed camera there are no cell loads after warm-up: `world.rs:310` `stream` only
spawns when the camera's cell changes (`cells_loaded` in the loading line), and the
per-frame work that remains is LOD block/terrain rebuilds, which are budgeted
(`lod.rs:347` `REBUILD_BUDGET_MS = 4.0`) and only fire on a cell crossing. The measured
window is three repeatable runs at one position with `cells 25`; the earlier **3.02 ms**
reading of the same worldspace is explained by state, not by a fast frame: until the
5×5 has spawned and faded in, `refs drawn` is far below 3,928 and the frame is cheap.
That is also why §6 requires `cells 25` and `refs drawn ≥ 3,900` in the log before a
window counts.

The asset upload path is bounded per frame too (`world.rs:675` 24 MiB,
`world.rs:669`), so a steady 17 ms cannot be an upload stall.

### 1.2 Fill is bounded, and three of its usual suspects are absent [observed]

- **No water** anywhere in Big MT: every cell's `water_height` is `f32::MAX` and there
  are no `PWAT` refs (`bigmt_refs.json`). So the **water reflection camera is off**
  (`reflection.rs:455-460`), and with it the second whole-scene render *and* its own set
  of sun cascades that cost 19.5 vs 12.5 ms at Primm (`reflection.rs:15-21`). Big MT
  cannot be paying that.
- **No trees in the window**: 0 `TREE` refs in the 5×5 (41 in the whole DLC). The
  alpha-card overdraw monster that dominates Primm/Goodsprings
  (`docs/design/frame-rate-audit.md:1037-1039`, 1.74 vs 0.56 ms prepass) is not here.
- **The same post chain runs at Goodsprings in 5 ms** at this resolution and preset
  (mission brief; the MSAA of that run was not recorded — assume the 4× default until
  the runs in §6 are done). Enhanced's own post passes are ~1–2 ms on a weak x86 GPU and
  less here (`docs/design/graphics-enhanced.md:43-57`: AO "1–2 ms", shafts "~0.03 ms").
  Depth-equal shading means the opaque pass shades each pixel once
  (`frame-rate-audit.md:878-882`).

Fill is not zero — 4× MSAA is the default (`main.rs:395`), and the prepass plus resolve
cost something — but it cannot be the missing 10 ms on a 1 MP frame with no water, no
trees and no deferred pass.

### 1.3 The arithmetic that does add up: the render thread *is* the frame [inference]

`profile.rs:6-18` defines the profile line's `cpu <c> ms a frame` as **the process's
processor time over every thread**, and the measured value is **29–31 ms/frame** while
the frame is **17 ms**. That is 1.7–1.8 cores of *issued* work per frame. The machine
shows 1.44–1.49 cores busy, i.e. roughly 25 ms of CPU time in a 17 ms window.

Two consequences:

- 30 ms of CPU work issued per frame while the process runs 1.45 cores means the work is
  **not spread wide**: it is concentrated in two or three threads. (1.45 cores over
  17 ms is ~25 core-ms, and the profile's 30 ms per frame is a different interval's
  average, so the two agree to ~20 % — the point is the same either way.) A frame time
  equals the longest *serial* chain: main thread (`Update` + extract) then render thread
  (`prepare`/batch/encode/submit), with the rest beside it. That chain, not the GPU, is
  what the 17 ms measures.
- At Goodsprings the whole frame is 5 ms; the equivalent CPU figure there is ~10–12 ms
  `[inference from frame-rate-audit.md:1020-1028: "the main thread is at 5.4 ms
  outdoors"]`. So going to Big MT multiplies CPU work by ~2.5–3× while geometry only
  doubles.

That multiplication is the signature of **per-instance, per-view work**: every placed
mesh is tested, extracted, binned and its uniform written once per view, and the views
are prepass + opaque + up to three sun cascades (`sky.rs:1491`, staggered
`shadow_rate.rs:181`). At `--graphics enhanced`, fine shadows stretch the cascades to
**12,000 units** (`graphics.rs:329` `FINE_SHADOW_REACH = 1.5`, `graphics.rs:857-866`),
so at this position **3,074 of the 3,994 refs are within 12,000 units** — the upper bound
on casters, which `sky.rs:1542-1569` then clips to each cascade's slice. 2,830 of them
lie in the third cascade's distance band (geometric splits at 667 / 2,828 / 12,000
`[inference]` from `sky.rs:1607-1619`). At Goodsprings the same rules apply, but there
are half the refs.

One more anchor from the brief itself: the same worldspace at its default start (the
arrival marker at 1,891,−14,254, cell (0,−4)) sits in a 5×5 holding **3,696 refs — 8 %
fewer** than the benchmark's 3,994, and measured **14.33–16.33 ms against
16.67–18.32**: 2.2 ms less for 298 fewer refs [observed: `bigmt_refs.json`; brief]. The
sign and the order of magnitude fit a cost that grows with the refs. It is **not** a
slope measurement — two points 8 % apart cannot separate the ref term from the view
term (and a straight fit through them would imply a negative fixed cost), which is
exactly why §1.4's single run is the next step.

**Answer to Q1: the 17 ms is reference/instance-bound on the draw path, not
streaming-bound and not pixel-fill-bound in the usual sense.** More precisely it is the
per-frame cost of submitting ~3.9 k references × ~1.5–2 shapes × 3.75–4.75 views
(prepass, opaque, ~1.75 cascades). Whether the bill is paid in the render thread's
binning/uniform writes or in the GPU's vertex/depth work cannot be separated from the
numbers we have — they are the same term, and they have the same fix: **submit fewer
instances per frame**.

> **Two corrections to the brief.** (a) "1.4 cores at 17 ms means it is waiting, not
> CPU-starved" is backwards: 30 ms of CPU per 17 ms frame is *more* CPU work than the
> frame can hold at 1.45 cores, so the CPU's serial path is the limiter, and the GPU is
> what waits. (b) `--pos 8192,-16384,0` is exactly a cell corner 400–1,000 units above
> the ground (cell (2,−4) heights −424…−1,040, `bigmt_heights.json`), so it sees several
> elevation bands at once; the OWB audit's other command uses `--pos 9515,-15184,-656`,
> which is a **different view** (median ref distance 8,863 vs 8,748) — they must not be
> compared as if they were the same scene.

### 1.4 The one run that settles the sub-question

`--log-frame-times` gives the frame; add `NVF_PLAY_TEST_PROFILE=5` (a `profile`-feature
build) for `profile:` (spans + `cpu ms a frame`) and `profile gpu:` (per-pass GPU
elapsed). Then:

| Reading | Meaning | First fix |
|---|---|---|
| `profile gpu:` sums to ≈ frame time, opaque/prepass dominate | GPU vertex/geometry-bound | the changes in §5; expect them to pay on the GPU |
| `profile gpu:` sums well under the frame, `cpu` ≈ 30 | render-thread-bound | the changes in §5; expect them to pay on the CPU |
| `cpu` ≈ frame, spans in `write_binned_instance_buffers`/`bin_unpacking` | CPU prepare-bound | instance-count changes first (L1/B1) |
| a single pass ≥ frame (e.g. `enc:opaque_pass`) | fill/shading | Hi-Z + MSAA, ref changes secondary |

**A zero-code falsification test, before any patch** (each needs only an INI edit or a
flag):

```
# 1. Is it the objects' distance?  NVForever.ini: [Settings] object-distance=0.5
#    (settings.rs:739-747; 50% = 8,690 units, roughly half the refs)
# 2. Is it fill?  --msaa 2  (default is 4, main.rs:395)
# 3. Is it the sun's views?  --sun-shadows=performance   (2 cascades, every other frame)
# 4. Is it distant LOD?  --lod-distance 50000   and   --no-lod
```

Prediction from §1.3 [hypothesis, the point of the test]: **1 saves 4–7 ms, 2 saves
<0.5 ms, 3 saves 1.5–3 ms, 4 saves 0–3 ms.** If (1) does nothing and (2) saves 3 ms,
the frame is fill-bound and this report's ranking changes — see §7 for what that would
mean, and take H1 first either way.

---

## 2. Which references are drawn, and which should not be

### 2.1 The drawn set at this exact camera [observed]

From `bigmt_refs.json`, the 5×5 at grid (2,−4) holds **3,994 refs**. One is
`initially_disabled`, **65 have no model** (24 collision/radiation/COC markers, 16 `SOUN`
emitters, 14 `LIGH` records without a mesh, 5 references with no base at all), so the
loading line should read **`refs drawn ≈ 3,928`** [inference] — an easy check that the
right window is loaded.

| Class | Refs | What it is |
|---|---:|---|
| STAT | 3,594 | 90 % of the window: kit-bashed canyon rock (`NVNRockCanyon12Blk` ×271, `…06Blk` ×185, `…13Blk` ×138, `…19Blk` ×75), Big MT pipes (`NVDLC03BigPipeStr*` ×~500), `DLCPittConcblock*` ×236, `Trusswork01` ×85, 100 × `NVVLightR01` |
| CONT | 143 | containers (draw) |
| MISC | 115 | takeable items (draw; `DrawClass::Item`) |
| PROJ/MSTT/ALCH | 66 | placed projectiles, movable statics, ingestibles |
| ACTI | 15 | activators (levers, terminals, radios: drawn when they have a model) |
| LIGH | 14 | lights (no mesh; spot shadows are off by default, `main.rs:386-389`) |
| CREA/NPC_ | 8 | actors |
| DOOR/FURN/WEAP/SCOL | 18 | doors, furniture, weapons, 5 static collections |
| no base / SOUN | 21 | nothing drawn |

Distance from the benchmark camera (straight line, ref origin):

| Within | Refs | Share |
|---|---:|---:|
| 3,000 | 282 | 7 % |
| 6,000 | 1,133 | 28 % |
| 8,000 (default shadow distance) | 1,797 | 45 % |
| 10,000 | 2,358 | 59 % |
| 12,000 (enhanced cascade reach) | 3,074 | 77 % |
| 15,000 | 3,902 | 98 % |
| everything | 3,994 | 100 % |

Median 8,748; p90 13,327. **2,197 refs (55 %) are beyond the sun's 8,000 units** and
**920 (23 %) beyond even the fine-shadow 12,000**; those 920 cast nothing while still
being drawn at full detail in both main passes. Nothing in this window is farther than
11,586 *as a cell* — the far refs are far because a 4,096-unit cell is deep.

### 2.2 The five holes in the culling [observed]

1. **The object/item/actor sliders do nothing at their defaults.** `distance()` returns
   `None` unless the slider is below 1.0 (`draw_distance.rs:107-111`), and `new()` sets
   every part to 1.0 (`draw_distance.rs:84-95`). At 100 % there is *no* visibility range
   on anything, so the full distance is "as far as the loaded cells reach":
   `full_reach(2) = 3 × 4096 × √2 = 17,379` units (`draw_distance.rs:116-118`). This is
   the single largest hole: 2,197 refs beyond 8,000 are drawn because of a default.
2. **Trees ignore the sliders entirely.** The query requires
   `MeshMaterial3d<NifMaterial>` (`draw_distance.rs:185-187`); tree parts use
   `BarkMaterial`/`LeafMaterial` (`tree.rs:21-22`), terrain/water/grass/LOD use their
   own materials, and the module notes say so (`draw_distance.rs:15`). Irrelevant *here*
   (0 trees) but it is why "lower the object slider" cannot be sold as a fix in
   Goodsprings-like cells.
3. **Distant LOD gives way to loaded cells, and never comes back.** A cell's part of its
   object-LOD block is cut out as soon as the cell is fully drawn
   (`lod.rs:642` `full`; the split and its crossfade are described at `lod.rs:42-58`).
   There is no structure LOD *inside* the loaded ring, which is why the 5×5 draws at
   full detail out to 11.6 k while the game's own LOD for those objects sits in
   `…\blocks\<world>.level4.x*.y*.nif` unused. OWB ships 118 `*_lod.nif` files and a
   `lodsettings` file (OWB audit), so the geometry exists.
4. **Imposters are region-listed only.** `imposters.rs:60-64` draws a reference only if
   the camera's region lists it *and* its XSRF imposter flag is set; these are the
   Strip's stand-ins, not a general distance LOD.
5. **Interiors get distance culling only from their fog clip distance.**
   `sky.rs:1878-1889` sets the far plane to `XCLL` `fog_clip_dist`, or `OUTDOOR_FAR =
   400,000` when the cell stores 0 (`sky.rs:1871`, and the notes at `:1873-1877` say 43
   interiors store 0). At 100 % sliders, an interior draws every ref of the cell that is
   inside that plane.

### 2.3 What should not be drawn here

- **~2,197 refs beyond 8,000 units** → the cell's own object-LOD segment (§5, L1);
  beyond 12,000 they cannot even cast a shadow.
- **Whatever the 5 authored occlusion planes hide** (they exist in this window: see
  §3.3) → nothing, today, because exteriors ignore planes (§3.1).
- **Whatever the mesa/pipe walls hide** → nothing, today (no occlusion culling
  outdoors; the only occluder logic is `occlusion.rs`/`rooms.rs`, off outdoors).

---

## 3. Occlusion planes: why the authored ones are ignored, and how to honour them

### 3.1 What the engine does today [observed]

- **Reading.** `occlusion.rs:122-137` `read()` walks a set of references, keeps those
  whose base form is `0x17` (`occlusion.rs:43`) with `XPRM` bounds, and builds a
  rectangle from the placement + rotation (`Plane::new`, `occlusion.rs:60-65`).
- **Testing.** `Plane::shadow_from(eye)` builds the convex volume behind the rectangle
  as seen from the eye (`occlusion.rs:69-90`); a mesh is hidden only when **all eight
  corners** of its game-space AABB are inside (`occlusion.rs:113-118`). That test is
  conservative (never smaller than the mesh) — good.
- **Applying.** `rooms.rs:542-566` moves hidden meshes to `CULL_LAYER` (29), which no
  camera or light sees (`rooms.rs:74`). Only `DrawClass::Object | Item` meshes are
  eligible (`rooms.rs:372-380`); actors, dropped items, lights and effects stay.
- **Where the planes come from.** For an interior, the current cell's refs
  (`rooms.rs:330`). For an exterior, **only with `--occlusion-planes-outdoors`**
  (`rooms.rs:338-360`, flag at `main.rs:325-327`; the flag exists "for measuring").
- **Why the default is off.** `occlusion.rs:22-30`: at Primm, exterior plane
  `0x00177B3D` (z 5,776–6,256) sits in a retaining wall whose mesh ends at z 6,168, so
  the plane stands 88 units proud of it and hid the letters of a roof sign seen over it.
  The comment is explicit that the original only tests *multibounds* against planes,
  which would not have hidden that sign unless it were inside one; our per-mesh test is
  not safe there *because the authored rectangle can be larger than the wall it
  describes*.

### 3.2 The two things blocking authored planes, and the fix

**(a) The toggle.** Exteriors are off by default (§3.1). Turning it on unconditionally
would re-introduce the Primm bug. The fix is not "trust the data" but "shrink the
silhouette before trusting it":

- **Inset the rectangle** by `PLANE_INSET` game units on its two wide axes (Bevy/engine
  choice; 64–128 units covers the observed 88-unit protrusion) — implemented by growing
  the *side* half-spaces inward, i.e. constructing `Shadow` from a rectangle shrunk by
  the inset (`occlusion.rs:79-88`).
- **Require depth**: hide a mesh only when its *nearest* corner is at least
  `MIN_BEHIND = 256` units behind the plane (this removes the "wall thickness" band
  where the geometry that owns the plane lives).
- **Skip planes the eye is near** (already: `EYE_MIN`, `occlusion.rs:73-76`) and planes
  farther than the shadow range where their effect is a few pixels (`> 8,000`).
- **Validate with screenshots** at the known failure (`Primm`, plane 0x00177B3D) and at
  the Divide; `--occlusion-planes-outdoors --no-occlusion-planes` A/B in one run is
  already possible via `NVF_PLAY_TEST_OCCLUSION_CYCLE` (`rooms.rs:217-220`,
  `rooms.rs:513-519`).

**(b) The camera.** `rooms.rs:498` finds the eye with
`With<nvf_play::PlayerCamera>`, which is inserted **only with `--play`**
(`main.rs:2183-2184`). Every measurement in this project runs `--cell/--pos` (the free
camera), so **the plane code never even gets an eye in the harness**: `shadows` is empty
(`rooms.rs:523-526`), `visible` is `None`, and `cull` hides nothing. Two consequences:
the interior plane numbers in `frame-rate-audit.md:294-300` (1,549 of 3,600 meshes at
OVWestSewers02 etc.) were taken under `--play`, and any A/B done with `--pos` would show
zero because of a query, not because the planes are useless.
`fly::WorldCamera` is `(With<Camera3d>, With<FlyCam>, Without<ReflectionCamera>)`
(`fly.rs:29`) and the free camera has all three — it is the correct query for both
modes. Patch §O2.

### 3.3 The data: how much is actually there [observed]

| Place | Occlusion planes | Notes |
|---|---:|---|
| Big MT exterior (`NVDLC03BigMT`) | **30** total | **5 in the benchmark's 5×5**: `0x01016198` (cell 2,−4), `0x010161A0` (3,−4), `0x010161C0` (3,−5), `0x010161C1` (3,−6), `0x010161C5` (4,−6) — all on the east side, 3.7–8.5 k from the camera |
| Big MT interiors | **0** | verified over all 39 OWB interiors with refs: 0 refs of base 0x17 |
| The Divide exteriors | 7 (Road01), 10 (Courier's Mile), 2 (Divide), 1 (Road02) | LR audit §4.2 |
| The Divide interiors | 3 (Ulysses' Temple), 8 (Silo 01), 4 (RoadTunnel), 0 (Silo 02) | LR audit §1.4 |
| Big MT multibounds (0x15) | **0** | so multibound support would not help here either |
| Big MT collision markers (0x21) | 54 | collision volumes, **not** occluders |

**Expected win** [inference]: Big MT **0.2–1.0 ms** (5 planes, all in the eastern half;
only if the camera looks that way), the Divide's linear exteriors **1–3 ms**, interiors
with planes **0.5–2 ms**. It is cheap because the data is already authored and the code
exists; it is not the 8 ms fix.

---

## 4. Room-less interiors: what happens, and whether we can derive culling

### 4.1 What the engine does in a cell with no rooms and no planes [observed]

- `rooms.rs:309-336` `load` reads room markers (0x1F) and portals (0x20) from the
  interior's own refs, plus its planes; with none, all three lists are empty.
- `rooms.rs:364-381` `assign` **returns immediately** when `rooms.rooms.is_empty() &&
  rooms.planes.is_empty()`, so no mesh gets `InRooms`/`GameBounds`.
- `rooms.rs:493-505` `cull` **returns immediately** when there are no rooms, no planes
  and nothing hidden (`rooms.rs:502-504`).
- Result: **the whole cell is drawn**, frustum-culled only, with the far plane from
  `fog_clip_dist` (or 400,000 for the cells that store 0, §2.2).

So `0x01003EAB` (RoadTunnel: 719 refs, **2.17 M tri**, 4 planes), `0x010028AE` (Silo 02:
859 refs, 995 k tri, nothing) and `0x01003CAA` (Temple: 1,584 refs, 1.86 M tri, 2 rooms
and 1 portal) are effectively "draw everything" cells [triangles: LR audit]. OWB is worse in bulk:
**28 of 39 interiors with refs have 0 room markers and 0 portals**, including the
biggest that are *not* portal-mapped — `NVDLC03X42` (1,383 refs), `NVDLC03ThinkTank`
(863), `NVDLC03SLNightstalkerINT` (661), `NVDLC03SLWeatherStationINT` (619),
`NVDLC03SLChemicalINT` (548), `NVDLC03SLX12INT` (532), `NVDLC03SLCuckoosNestINT` (495),
`NVDLC03SLBloatFlyCave` (486). OWB has no interior planes at all, so the plane path
cannot help one of them.

(The 11 with room markers — 10 of them with portals: `X13RepconHQ03` 20/34,
`X8School` 13/16, `X13` 10/9, `SLSecuritronINT` 4/4, …; `ForbiddenZone` has one marker
and no portal — do cull, and are the only OWB interiors that currently can.)

### 4.2 Can we derive coarse occlusion from the data? Mostly no; two routes yes

- **Collision geometry (0x21)** — **no.** These are invisible collision volumes around
  walkable space (76 in RoadTunnel). Using them as occluders hides exactly what the
  player walks through.
- **Multibounds (0x15)** — **not available.** Their meaning is "a group of meshes always
  drawn together", not an occluder volume, and the three worst Divide cells place none
  (LR audit §4.1).
- **Room synthesis from doors / connectivity** — a research project: doors give
  connectivity, not room *volumes*, and the engine has no cell-space BSP to split.
- **Yes #1: the depth buffer.** Bevy's two-phase Hi-Z (§5, H1) needs no data at all. It
  is the only culling that works in `Silo 02` (no planes) and in `X42` (no
  rooms/portals/planes), and it also culls *actors*, which rooms deliberately do not.
- **Yes #2: occluder synthesis from rendered geometry.** Build `Plane`s from the cell's
  own large statics: a ref whose model AABB is large in two axes and thin in the third
  (a wall, a tunnel segment, a silo shell) yields a rectangle at its largest face, inset
  by `PLANE_INSET` and oriented toward the camera. Then the *existing* conservative
  plane test (`occlusion.rs:113-118`) applies unchanged, and the Primm failure mode
  cannot occur because the rectangle is the wall's own silhouette, not a designer's
  oversized marker. Cost: O(refs) at cell load, and O(planes × meshes × 8) per frame
  with a cap (`MAX_SYNTH_PLANES = 24` nearest by screen area): RoadTunnel 719 × 24 × 8 ≈
  140 k dot products/frame ≈ 0.1–0.3 ms [inference]. Expected 1–3 ms on top of Hi-Z
  [inference]; risk is false occlusion, needing the same screenshot validation.

**Recommendation:** Hi-Z first (data-free, one component); occluder synthesis only if
Hi-Z's measured win in these cells is under ~1.5 ms.

---

## 5. The changes, ranked by win over risk

**If one thing is done first: H1** (Bevy's occlusion culling on the main view) — 12 lines,
reversible, no data dependency, and it also measures how much of the 17 ms is
submitted-but-hidden geometry in *both* the exterior and the room-less interiors. **The
biggest structural win is L1**, and **O1+O2** are the cheapest honest ones.

Every row: file:line, patch section, expected ms at the benchmark and at the Divide, and
what could go wrong. Deltas are **cumulative and [inference]**; §6 says how to prove
each one. Starting point **17.0 ms**.

| # | Change | Where | Expected at Big MT | Expected at RoadTunnel / Silo 02 / Temple | Risk |
|---|---|---|---:|---:|---|
| H1 | **Bevy two-phase Hi-Z occlusion culling** on the main view (and optionally the sun) | `main.rs:2163-2184`, `vendor/bevy_render/src/occlusion_culling/mod.rs:44-84` | **−1.5…−3.5** | **−2…−6** | fixed cost; can be net-negative on open mesa views |
| O1 | **Honour authored outdoor planes** (inset rectangle, min depth) | `occlusion.rs:22-30,79-90`, `rooms.rs:338-360`, `main.rs:325-327` | −0.2…−1.0 | −1…−3 (Divide exteriors), −0.5…−2 (interiors with planes) | false occlusion (the Primm class) |
| O2 | **Let rooms/planes use the free camera** (`fly::WorldCamera`) | `rooms.rs:498` | 0 by itself; makes O1/rooms measurable | same | none |
| L1 | **Structure LOD substitution for loaded cells beyond D**, with the originals kept as shadow-only casters | `lod.rs:642,706-711`, new hide-refs system, `sky.rs:1232` `SHADOW_LAYER` | **−3…−6** (1,706 refs, 43 %) | 0 (interiors) | pop at the cell boundary; LOD atlas fidelity; deviations from the original inside the ring |
| B1 | **Window reference budget**: D becomes adaptive (budget → object distance) | `draw_distance.rs` (new system), reuses `set_part` | −4…−8 at 2,000 refs; 0 when the budget is not hit | 0 | the distant ring disappears; must ship *after* L1 |
| L2 | Object LOD only out to its own distance (not 125 k) | `main.rs:304-306`, `lod.rs:608` | 0…−2 (measure with `--lod-distance`) | 0 | distant towers (9 px at 60 k) vanish |
| I1 | **Synthesized occluders** for room-less interiors | new module over `occlusion.rs` | 0 | −1…−3 | false occlusion; ~200 lines |
| — | **Not worth doing:** tree LOD (0 trees here), per-cell ref cap (max cell = 382), merging meshes, bindless work, streaming budgets, `--shadow-thin` | | 0 | 0 | — |

### H1 — Hi-Z, one component, first

Bevy 0.20 already vendors two-phase GPU occlusion culling
(`engine/vendor/bevy_render/src/occlusion_culling/mod.rs:44-84`, plugin registered at
`vendor/bevy_render/src/lib.rs:417`). It needs only a `DepthPrepass` — already on the
camera for water (`main.rs:2174`) — and it works with Metal's indirect-first-instance
support (`exp-culling.md §3` has the limit checks). Adding the component enables an
early prepass of last frame's visible set, a depth pyramid, and a late prepass for the
rest; hidden instances are never transformed. Bevy's own docs say to enable it only
where measured (`mod.rs:60-62`), which is why the patch adds a log line and a cycle test
aid so the A/B happens **inside one run** (`NVF_PLAY_TEST_OCCLUSION_CULLING_CYCLE=<s>`,
the same shape as `rooms.rs:210-220`).

`DirectionalLight::occlusion_culling` (`vendor/bevy_pbr/src/render/light.rs:129`,
consumed at `:2066-2095`) extends it to the shadow cascades (each cascade gets its own
subview). At this position, 2,830 refs sit in the third cascade; culling casters hidden
behind other casters is the shadow-side win, but it also adds a pyramid per cascade, so
keep it a separate flag (`--occlusion-culling-shadows`) for the first measurement.

Why first: 12 lines, reversible, data-free, and it also answers the *biggest open
question* — how much of the 17 ms is submitted-but-hidden geometry — for both the
exterior and the room-less interiors that no portal data can help.

### O1 — authored planes, cheap and data-driven

The engine ignores authored exterior planes because one plane poked 88 units out of its
wall (§3.1). The inset + min-depth test (§3.2) makes the same data safe, and O2 makes it
observable in the harness at all. At the benchmark only 5 planes are in the window, all
east, so this is a small win here — but it is the cheapest win in the Divide, where 7–10
planes cover long linear sightlines, and in RoadTunnel (4 planes). Rank it second
because it is small, not because it is risky; the risk is handled by screenshots at the
one known failure.

### L1 — structure LOD inside the loaded ring (the structural fix)

The engine already has everything: `lod.rs` builds each 4×4-cell object block and splits
it **by cell** into segments (`lod.rs:42-58` describes the split; the pieces are
`BlockEntities::pieces`, `lod.rs:219-230`), and it already cuts the segments of fully
drawn cells (`lod.rs:642`). The change is to keep a far cell's segment drawn and hide
that cell's full-detail refs:

```
full  = loaded, faded-in, and NOT far        // far cells stay in the block
steps = far cell ? 0 : fade::step(cell)      // 0 = the block's piece fully drawn
```

with `far` computed from the camera's position but **only when the camera crosses a
cell, or the loaded set changes** (so it changes once per crossing — one budgeted
rebuild, no per-frame churn) and `D = --structure-lod-distance` (default 8,000, the
shadow distance).

Two details that make it safe:

1. **Keep the originals as shadow casters.** At this position *no* cell is beyond 12,000
   (the furthest is 11,586), so hiding refs beyond 8,000 would otherwise remove casters
   from the third cascade. The engine already has a shadow-only layer: `SHADOW_LAYER = 2`
   is "what casts a sun shadow without being seen" (`sky.rs:1229-1233`), and the sun
   casts from it (`sky.rs:1488`). Move far cells' refs to that layer instead of hiding
   them: the main view skips them, the sun keeps their shadows. No new layer, no sun
   change.
2. **Count only refs beyond D.** Which cells fall beyond D depends on what the distance
   is measured from, and it matters:

   | Rule | Cells beyond 8,000 | Refs |
   |---|---:|---:|
   | camera position at the benchmark (`8192,-16384`) | 14 of 25 | **1,706 (43 %)** |
   | the camera's *cell centre* (`10,240,-14,336`) | 4 of 25 | 967 (24 %) |

   The patch uses the camera position but recomputes only when the camera crosses a cell
   *or the loaded set changes* (`LodState::far_centre` is keyed on the cell and the
   loaded count: the start, when 25 cells stream in without a crossing, must not leave
   the set empty), so it is stable inside a cell and the block rebuild is still once per
   crossing. The 1,706 figure is the one to expect at this camera: ~2,500 shapes out of
   the main view's two passes, and their per-view binning.

Expected **−3…−6 ms** if §1.3 is right. Visual: those cells' objects become the game's
own object-LOD atlas at 8–12 k, which is a deviation from the original (it keeps full
models inside the loaded ring) and needs the owner's call. The shadow-loss concern is
removed by the shadow-only layer.

### B1 — a budget with graceful degradation (and why "per cell" is the wrong axis)

A hard **per-cell** cap is useless in this failure: the densest single cell is 382 refs
(`(4,−6)`) while the window holds 3,994 — the cost is the *ring*, not any cell. The
honest budget is a **window** budget, and the graceful form of it is the object slider
that already exists:

```
every cell crossing (and at most every 2 s):
  dists = sorted distances of the loaded refs
  if count > BUDGET:  D = dists[BUDGET]      // far refs are the ones to lose
  set_part(Object, (D / reach).clamp(0.1, 1.0))   // draw_distance.rs:236-244
  log "ref budget: B of N refs, objects to M units"
```

This is ~40 lines in `draw_distance.rs`/`settings.rs`, reuses `apply_ranges`' CPU culling
(so the culled refs stop casting too), and the existing `FADE = 0.1` dither makes the
transition soft (`draw_distance.rs:46`, `:218`). With `BUDGET = 2,000` at this camera the
threshold is ~10,000 units → ~2,000 refs culled → **−4…−8 ms**; with 2,800 it is ~7 ms
[inference].

**It must come after L1**, because on its own it removes whole distant buildings with no
stand-in — a visibly worse picture. With L1 the far cells are already LOD, so the budget
mostly trims what L1 left (and gives weak GPUs a way to reach 60 fps without touching
the radius). Ship it opt-in (`--ref-budget N`, or a settings row), default off.

### The path to 8.3 ms

17.0 − H1 (2.5) − O1 (0.5) − L1 (4.0) ≈ **10.0 ms**; B1 at 2,800 refs (1.5) ≈ **8.5 ms**.
Getting to 8.3 reproducibly also wants one of: `--msaa 2` (~1–1.5 ms, a quality knob,
the default is 4 at `main.rs:395`), L2's object-LOD distance trim (0–2 ms, needs a look
at the horizon), or a stricter budget. **No single change reaches 8.3 ms**; the
combination does, and only H1+L1 are load-bearing.

---

## 6. How to measure it honestly

### 6.1 The harness in the tree

`reports/bench.sh` is the right tool where it applies (it refuses numbers unless the
log proves vsync is off, samples load average, runs each configuration twice and prints
nothing when the two disagree). It depends on `measure.patch`'s `NVF_TEST_MEASURE=1` and
the `present mode <mode> configured on the surface` line, **which this tree does not
have** (`frame_pace.rs:494` says present modes are not read on macOS at all). So either
apply `reports/patches/measure.patch` first, or use the raw commands below and keep the
discipline by hand. With the patch applied, the benchmark is one line (`bench.sh` adds
`--run-seconds`, `--log-frame-times` and the run-focus aid itself):

```
reports/bench.sh --exe ./target/release/nvforever --data "$DATA" \
  --size 1280x800 --seconds 40 --every 5 --no-scene -- \
  --world NVDLC03BigMT --cell 2,-4 --pos 8192,-16384,0 --heading 90 --pitch -10 \
  --hour 12 --weather Clear --graphics enhanced --sun-shadows --msaa 4 \
  --no-sound --no-voice --no-music --no-overlay
```

Its two-runs-must-agree rule is the median discipline of §6.3 in code; run it three times
and take the median of the three printed means.

### 6.2 The exact runs

Build once with the span profile (needed for `profile:` / `profile gpu:`):

```
cargo build --release --features profile      # profile.rs:13-16: spans need Bevy's trace
```

Three runs of the benchmark, and three of each variant, interleaved (A B A B A B) so
machine drift cannot masquerade as a win. A shell function keeps the scene identical and
takes the variant's flag as extra arguments:

```
EXE=./target/release/nvforever
DATA="/path/to/Fallout New Vegas/Data"        # with OldWorldBlues.esm in the load order
run() { $EXE --data "$DATA" \
    --world NVDLC03BigMT --cell 2,-4 --pos 8192,-16384,0 \
    --heading 90 --pitch -10 --hour 12 --weather Clear \
    --size 1280x800 --graphics enhanced --sun-shadows --msaa 4 \
    --no-sound --no-voice --no-music --no-overlay \
    --run-seconds 60 --log-frame-times 5 "$@"; }

# 1. the benchmark as measured (3 runs)
run 2>&1 | tee bigmt-base-1.log

# 2. with the spans and the per-pass GPU times (one run per change is enough to attribute)
NVF_PLAY_TEST_PROFILE=5 NVF_PLAY_TEST_PROFILE_ENCODERS=1 run 2>&1 | tee bigmt-profile.log

# 3. the zero-code discriminators of §1.4 (3 runs each, interleaved with 1)
run --msaa 2                                         # fill share
#    for the shadow-mode variant, put --sun-shadows=performance in the function above
#    instead of --sun-shadows, for that variant's runs only
run --lod-distance 50000                             # distant LOD share
run --no-lod
#    and the object slider, via NVForever.ini (settings.rs:739-747):
#    [Settings] object-distance=0.5                   -> ~8,690 units
```

Notes that decide whether a number is real:

- **Name the worldspace.** `--world` defaults to `WastelandNV` (`main.rs:251-252`), so a
  command with only `--cell 2,-4 --pos …` measures the **Mojave** at that grid, not Big
  MT. (The OWB audit's own example command at `dlc-oldworldblues.md:460` omits it —
  worth re-checking before trusting that figure.)
- **The formid prefix is load-order-dependent** (0x03000E81 vs the DLC's 0x01000E81);
  use the EDID.
- **Warm-up is a variable, so pin it**: discard the first 10 s (two windows); require the
  loading line to read `cells 25` and `refs drawn ≈ 3,928` before accepting a window. If
  a run shows fewer refs, it is a different scene (that is the 3.02 ms case).
- **Same MSAA, same preset, same weather, same hour, same heading.** The failure runs
  did not record a heading; if it is not recoverable, fix one (the `--heading 90` above
  looks east, at the 5 planes and the X-8 site) and **re-baseline**: the absolute number
  will move, the comparison will not. The same applies to `--pitch`.
- **Same preset and MSAA on both sides.** `--graphics enhanced` turns on
  AO/bloom/sharpen/shafts and fine shadows (`graphics.rs:212-236`), and MSAA is 4 unless
  told otherwise (`main.rs:395`); either changing mid-A/B invalidates it.
- **Unlocked present**: `--log-frame-times` sets `AutoNoVsync` and the pace plugin's sync
  off (`main.rs:1539`, `:1556`); keep the window visible and unoccluded.
- **One run per change, with the change's cycle test aid**, where the patch adds one
  (`NVF_PLAY_TEST_OCCLUSION_CULLING_CYCLE` for H1, `NVF_PLAY_TEST_STRUCTURE_LOD_CYCLE`
  for L1): alternating on/off inside a single process removes cross-run drift entirely,
  and is how `rooms.rs`/`occlusion.rs` were judged before
  (`frame-rate-audit.md:294-300`).

### 6.3 What counts as a win

- Take the **median of the 3 per-run `frame time: … ms mean`** values (the line is
  `graphics.rs:504`; the mean covers the window since the last line, so the warm-up
  windows are already excluded by the first rule).
- A win is **median −1.0 ms or better** *and* the three post-change runs all fall below
  all three baseline runs (no overlap). Anything under 0.5 ms is noise at this
  resolution: `frame-rate-audit.md:294-300` shows a third of the meshes hidden changing
  the mean by 0.2 ms and the processor time by 3 ms in opposite directions.
- Report the spread, not just the median, and report `cpu … ms a frame` beside the frame
  time: a change that moves the frame but not the CPU is a GPU-side win (H1, L1), and
  one that moves the CPU but not the frame is being absorbed by the GPU.
- For GPU attribution, `profile gpu: ms a frame: …` lists the passes; H1 shows up as the
  prepass splitting into an early and a late range with two extra indirect-parameter
  nodes (`early_prepass`/`late_prepass`,
  `vendor/bevy_pbr/src/render/gpu_preprocess.rs:547-558`), and a smaller opaque/prepass
  total; L1 shows up as a smaller `opaque_pass` and `depth_prepass` with the shadow
  encoders unchanged.

### 6.4 The log lines that prove each change took effect

| Change | Line to grep | Expected |
|---|---|---|
| benchmark is real | `cells loaded in … refs drawn N (…), … shapes N` (`main.rs:2522`), and `cells 25 …` in the overlay (`main.rs:2249`) | `refs drawn 3928`, `cells 25`; `shapes` recorded as the baseline |
| **H1** | new: `occlusion culling: on/off (test aid)` + `profile gpu:` | the prepass splits into `early_prepass`/`late_prepass` (`vendor/bevy_pbr/src/render/gpu_preprocess.rs:547-558`); `opaque_pass` and the prepass total fall |
| **O1** | `occlusion: <n> planes in the loaded cells: …` (`rooms.rs:356`), then `occlusion: <n> planes in front, <h> of <m> meshes hidden by planes, <q> portals not followed` (`rooms.rs:583`), and at exit `occlusion summary: …` (`rooms.rs:617-621`) | Big MT: `5 planes in the loaded cells: 01016198, 010161A0, 010161C0, 010161C1, 010161C5`, then `h > 0` when looking east |
| **O2** | the same lines, in a `--pos` run | non-zero `h` where today there is no line at all |
| **L1** | new: `structure LOD: <f> of <n> cells beyond <d> units drawn as their object LOD (<r> refs shadow-only)`; plus `LOD chunks … blocks …` (`lod.rs:444`) and `profile scene: … (<v> visible …)` | `blocks` rises by the number of far cells and `visible` falls by ~2,500 shapes. `refs drawn` is a *spawn* count (`main.rs:2492`) and does not move — the refs still exist as shadow-only casters, which is the point |
| **B1** | new: `ref budget: <b> of <n> refs, objects to <m> units`; the existing `draw distances: objects …% … (<n> meshes)` (`draw_distance.rs:194-201`) | the percentage drops below 100 and the mesh count drops |
| interiors | `rooms: <cell>: <n> rooms, <p> portals` (`rooms.rs:325`), `rooms: <cell>: camera in room …` / `camera in no room, every room drawn` (`rooms.rs:601-604`), `occlusion: <cell>: <n> planes` (`rooms.rs:332`) | RoadTunnel: `0 rooms, 0 portals`, `4 planes`; Silo 02: `0 … 0`; Temple: `2 rooms, 1 portal`, `3 planes` |
| not a win but useful | `profile scene: … (<v> visible …)` (`profile.rs:856`), `profile shadows: casters per cascade …` (`profile.rs:899`), `profile batches: …` (`profile.rs:363`) | H1/L1 must lower `visible`/casters/bins while the frame drops |

---

## 7. Where this could be wrong

- **If the GPU pass times say the frame is fill** (§1.4 row 1), the ranking changes:
  H1 stays first, but L1/B1 become secondary and `--msaa 2` + the AO/bloom switches come
  before them. The report's structure is deliberately built so that §1.4's one run
  redirects it.
- **The one measurement I could not make is the triangle count.** The 3.4× difference
  from Goodsprings could be more geometry than refs (Big MT's statics are heavy), in
  which case per-ref culling pays proportionally *more*, not less.
- **The 3,994-ref window is not the drawn set**: the frustum removes whatever is behind
  the camera, and the heading was not recorded with the failure. A 90° view of a corner
  cell may draw half of the ring. That is why `profile scene: … visible` is part of the
  proof, not just `refs drawn`.
- **The authored-plane numbers are counts of refs of base 0x17**, which is how
  `occlusion.rs:43` identifies planes; if some DLC planes use another base the engine
  does not know them at all and O1's data is smaller than stated.
