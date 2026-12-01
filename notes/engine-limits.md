# Engine limits: the budgets the data was authored around, and the ones NVForever still imposes

Research note, 2026-11-16. Repo read-only: no builds, no game runs, no tracked files changed.

**Question.** Fallout: New Vegas shipped in 18 months on Gamebryo, for consoles with 256 MB
of split memory and 512 MB unified. Its data files encode the answers it settled on: 5 × 5
cells, about 150 m of full detail, 256² shadow maps, 512² water reflections, 64 texels per terrain
cell in the far field, four actor shadow casters, an AI that defaults to unthreaded, a 16 ms physics step. This
note separates **(a) those authored-around limits**, **(b) what NVForever does today**, and
**(c) the ones worth lifting in a 64-bit engine on an M2 Pro** — with the exact code that
would move, and the places where lifting a limit breaks the *data* rather than the engine.

Tags follow the project's convention: `[documented]` (a public page names it), `[observed]`
(bytes or measurements in the repo/notes), `[hypothesis]` (a reading that fits), `[design]`
(NVForever's own choice). Claims about our code carry `file:line`. Public claims carry a
source in §8. No game data is present in this checkout (no `FalloutNV.esm`), so nothing here
was read with `strings`; INI/GMST values are quoted from the repo notes that recorded them and
from public INI references, and are tagged accordingly.

The mission's framing — "155-245 fps at native resolution in the base game" — is the
coordinator's measurement on the M2 Pro [observed: mission brief]; the frame-time figures in
`docs/` were taken on x86 machines (i7-7700HQ/GTX 1050, i9-14900K/RTX 4070, Ryzen 7
7700X/RTX 3070), so absolute milliseconds below are not M2 numbers, only ratios.

---

## 0. The short version

1. **The one limit we still inherit wholesale is the loaded area: 5 × 5 cells (25), 20,480
   units square.** The renderer streams `--radius 2` (`engine/nvforever/src/main.rs:261`), the
   script-visible loaded set is hard-coded to ±2 cells (`crates/fnv-game/src/game.rs:5211-5223`),
   the cell buffer is 36 (`engine/nvforever/src/cell_buffer.rs:37`), and `GetGridsToLoad`
   answers 5 (`crates/fnv-game/src/nvse_items.rs:269`). Everything else on this page has
   already been exceeded — address space, texture filtering, water reflections, shadow
   resolution, physics rate, actor shadows — or is matched (decal lifecycle, AI process
   rates), or is bound by the data itself
   (texture resolution, LOD chunk resolution, navmesh granularity).
2. **The most visible per-pixel limit is not the radius: it is the distant terrain.**
   The game ships 256 × 256 texels per 4 × 4-cell LOD chunk — 64 texels per 4,096-unit cell
   side, i.e. 64 units per texel (`docs/spec-notes/world.md` §7, [observed]). NVForever
   already bakes 1024² per chunk (16 units/texel) from the LAND records
   (`docs/design/generated-lod.md` §2); that is the cheapest lever in the whole engine and it
   has almost no behavioural risk.
3. **Do not touch the physics tick, the address space, or the texture sizes.** They are either
   already 64-bit, 160 Hz and 16× aniso, or bounded by what Bethesda authored (pow-2 DDS, ≤ 4096
   a side — `docs/spec-notes/dds.md:59`).

The three I would do first are §6.

---

## 1. What "authored around" means

Three different things get conflated when people say "FNV's engine limits". They need
different answers:

| Kind | Example | Can a new engine lift it? |
|---|---|---|
| **Hard parameter** the data names and the scripts can read | `uGridsToLoad=5`, `iMaxDecalsPerFrame=10`, `fGrassStartFadeDistance=7000` | Yes — but scripts and mods read the same numbers, so the value becomes a contract. |
| **Performance envelope**, never written down as a cap | 30 fps on a 360; four actor shadow casters; 1 AI thread | Yes — the cap exists only in the frame budget. This is where a 64-bit engine wins most. |
| **Data granularity** — geometry and texels that were baked at a resolution | 4,096-unit cells, 256² terrain LOD textures, 2,048 × 1,024 object LOD atlas, pow-2 DDS | **No.** You can sample and light it better; you cannot add detail that is not in the file. Only *generated* data (our LOD bake) escapes this. |

The fourth, and the dangerous one, is **script assumptions**: code that is correct only
because a cell, an actor or a trigger is *not* loaded. Those are not limits at all until you
raise one. §5 is mostly about them.

---

## 2. Catalogue: the limits that shaped the data

### 2.1 Space and streaming

| # | Limit | Value and source | What it shaped |
|---|---|---|---|
| S1 | Exterior cell side | 4,096 units (`crates/fnv-world/src/lib.rs:45`; `docs/spec-notes/world.md` §1, [observed]: 142,783 of 142,890 temporary refs lie inside their cell's square). The GECK tutorial says "4000" [documented: Finalize], the data says 4096. | Cell-local placement, navmesh per cell, LOD chunk grid, object LOD splitting. |
| S2 | `uGridsToLoad` | 5 → 25 cells loaded, 20,480 units across [documented: Fallout.ini; observed: the owner's `FalloutPrefs.ini`, `docs/design/layer3.md:347`]. Public sources report >5 as unstable, >7 as "decreases stability exponentially" [documented: AFK Mods thread]. | Everything that is "loaded": drawing, object scripts, triggers, AI high process, respawn clocks, `HasLoaded3D`. |
| S3 | `uExterior Cell Buffer` | 36 [observed: owner's INI, `engine/nvforever/src/cell_buffer.rs:8-12`]. The community rule is `(uGrids + 1)²` — 36 at 5, 64 at 7 [documented: TweakGuides quote in the Nexus/AFK threads]. | MID-HIGH AI process (18 s) and the "still in memory" set. 36 = the 25 loaded + 11 left last [hypothesis, `cell_buffer.rs:8-12`]. |
| S4 | `uInterior Cell Buffer` | 3 [observed: owner's INI, `cell_buffer.rs:41`]. | Interiors stay "buffered" after you leave. |
| S5 | `iPreloadSizeLimit` | 26,214,400 bytes — "has always to be `(uGridsToLoad × 1024)²`" [documented: Fallout.ini page]. 5120² is exactly that. | The preload budget is *literally* a function of the grid. Raising the grid meant raising this; few players did both. |
| S6 | Cell grid extent | WastelandNV cells span x −65..64, y −65..271; six worldspaces are complete 64 × 64 grids (`docs/spec-notes/world.md:42`). | LOD `.dlodsettings` (below) and the local map. |
| S7 | Persistent cell | One per worldspace, holding its persistent references — 6,093 in WastelandNV (`world.md:20-23`). | Always resident [documented: Sawyer: "All object data … for persistent references is loaded at all times"]. |
| S8 | References per cell | No cap is documented. What the data actually holds: 1,948 references drawn over the 5 × 5 around Goodsprings (3,085 shapes, 224 models) (`docs/design/layer3.md:244-246`, [observed]); 2,095 references in REPCONN's `RocketLabMid` alone (1,064 statics, 591 items, 88 lights) (`docs/design/frame-rate-audit.md:264`, [observed]); 142,783 temporary references across WastelandNV's exteriors (`world.md` §1). | The streaming budget: cells are spawned over frames (3 ms a frame, `engine/nvforever/src/world.rs:478`) and references batched into SCOL because a town cell is a few thousand draws. |
| S9 | Actors per cell | No cap is documented either. Observed: 26 actors (15 dead) awake in REPCONN (`frame-rate-audit.md:275`); the Strip's crowd, whose packages were observed for 5.9 game hours (`docs/outstanding.md` §4, [observed]). | Actor density is a content decision, not an engine cap — which is why "more simultaneous actors" is a *streaming-radius* question in this engine, not an actor-budget one. |

### 2.2 Memory and address space

| # | Limit | Value and source | What it shaped |
|---|---|---|---|
| M1 | 32-bit address space | 2 GB without the Large Address Aware flag; the 4 GB patch sets LAA, giving ~3.5-4 GB [documented: the 4GB Patcher install pages; LAA is a documented PE flag. The practical ceiling near 3.8 GB is a community report, `[hypothesis]`]. | The whole "keep the world small" doctrine: 5 × 5 cells, texture reuse, SCOL, LOD cut-outs, content removed from Primm because the DLC pushed the footprint [documented: Sawyer, GameBanshee]. |
| M2 | Heap | FNV ships with a fixed-size heap; the "heap replacer" mods replace the allocator and are among the most-recommended stability fixes [documented: community guides; the mechanism is `[hypothesis]`]. Separate from the 25 MB preload budget (S5). | Long-session stability; why a save with a large changed-form set degrades. |
| M3 | Save = bit-differences from the ESM | Changed placed instances are stored as a second, growing plugin and loaded into resident memory; persistent refs always resident [documented: Sawyer, Digital Foundry / GameBanshee]. | The save grows with every moved object, and the PS3's split memory makes it a performance cliff [documented: Sawyer]. |
| M4 | PS3 memory | 256 MB system + 256 MB graphics (360: 512 MB unified) [documented: Sawyer via Digital Foundry]. PS3 shipped with effects disabled and the Tops Casino entryway cut for memory [documented: Fallout Wiki overview]. | The smallest common denominator for cell content, actor counts, LOD and effects. This is the budget the *art* was cut to. |
| M5 | 18 months | [documented: Wikipedia / Digital Foundry / Sawyer]. | Explains why the data is full of low-cost tricks (SCOL, LOD atlases, imposters) rather than bespoke art. |

**Verdict for M1–M2:** NVForever is a 64-bit program with no 2 GB limit and answers
`GetIsLAA` 1 by design (`docs/spec-notes/ext-version.md:200-202`). Our own budget is VRAM:
the tour levels off at 5.4-6 GB walking and 7-9 GB in the soak (`docs/design/streaming-hitches.md:301`),
and the caches scale to the machine's RAM/GPU budget (`engine/nvforever/src/memory_budget.rs:55-71`).
**Nothing to lift here.** M3 is a *save-format* fact about the original, not ours: our saves
are ours (`docs/status.md:105`), the `.fos` reader exists only for the extender lab
(`docs/spec-notes/save-files.md:1-10`).

### 2.3 Distance, LOD and fade

All values below are from the owner's INI as recorded in `docs/design/layer3.md:347-351` and
`docs/spec-notes/world.md` §7 [observed], unless marked public.

| # | Limit | Value | What it shaped |
|---|---|---|---|
| D1 | Terrain/object LOD reach | `fBlockLoadDistance` 125,000 units; `fBlockLoadDistanceLow` 50,000; `fSplitDistanceMult` 1.5; `fTreeLoadDistance` 40,000 | The horizon: level 4 terrain to ~50k, 8/16/32 beyond, object blocks over 4 × 4-cell squares, distant trees as billboards. |
| D2 | Object/actor/item fades | `fLODFadeOutMultObjects` 15 (`Fallout.ini` 5), `fLODFadeOutMultItems` 15, `fLODFadeOutMultActors` 15, `fLODFadeOutPercent` 0.6, `fLODMultObjects` 5, `fLODMultTrees` 0.5 | Objects fade in at a distance that grows with their bounds [documented: GECK "Static Collections"]; the mapping to units is still open (`docs/spec-notes/level-design.md` §13 q6). |
| D3 | Grass | `fGrassStartFadeDistance` 7,000 (owner); engine default 3,500 (`fGrassDefaultStartFadeDistance`), fade range 1,000 [documented: Fallout.ini page] | Grass density and the "grass ends" line in every screenshot. |
| D4 | Texture degrade | `fDegradeTexturesDistance` 2,500; `fUpgradeTexturesDistance` 1,500 [documented: Fallout.ini page/Step list] | The engine dropped texture resolution with distance — a memory saving we do not reproduce. |
| D5 | Light/specular/shadow fade | `fLightLODStartFade` 1,000; `fSpecularLODStartFade` 500; `fShadowLODStartFade` 200 [documented: FalloutPrefs defaults] | Lights and speculars disappear over ~14 m; shadows over ~3 m. This is why the original's world looks flat at range and why its night Strip is a set of sprites and emissives. |
| D6 | Distant terrain resolution | Every LOD level: ~1,100-1,300 vertices per chunk, 256 × 256 DXT1 diffuse + normal per 4 × 4 cells (`world.md` §7, [observed]) | **64 units per texel, 64-100 units per vertex.** The LOD cannot resolve a road edge, a kerb, or a rock. |
| D7 | Object LOD atlas | `wastelandnv.buildings.dds`: 2,048 × 1,024 DXT3, 12 mips, 14.1 % of texels at alpha 0 (`world.md` §7, [observed]) | Building LOD is a painted card; the cut-out alpha is the tree/pylon silhouette. |
| D8 | LOD chunk footprint | `.dlodsettings` for WastelandNV: levels 4-32, grid 128 cells, south-west (−64, −64), north-east (63, 63) (`world.md` §7, [observed]) | A fixed 128 × 128-cell window. There is no LOD geometry outside it, whatever `fBlockLoadDistance` says. |
| D9 | Water reflection size | `iWaterReflectWidth/Height` 512 [documented: Fallout.ini page] | Reflections are a 512² image, upscaled; the Strip's water is a smear by design. |

**Where NVForever stands:** D1 is implemented as `--lod-distance` / `--lod-near-distance` /
`--lod-split` / `--tree-distance` with the same defaults (`engine/nvforever/src/main.rs:287-297`,
`lod.rs`); D6 is already beaten by generated LOD (1024², 65² vertices, `--lodgen-res`/
`--lodgen-step`, `main.rs:320-324`); D9 is beaten (reflection camera at half the window,
`docs/design/layer3.md:229-231`); D3/D5 are not reproduced because our lights and grass are
distance-independent up to the sliders. D2 is **not** reproduced at all: everything in a
loaded cell draws at any distance, and the sliders only ever *shorten*
(`engine/nvforever/src/draw_distance.rs:107-110`) — `docs/spec-notes/level-design.md:499`
records this as difference C5.

### 2.4 Rendering budget

| # | Limit | Value and source | What it shaped |
|---|---|---|---|
| R1 | Sun shadows | **The original casts none from the world** (`docs/design/layer3.md:117-119`, [observed]). Engine defaults: `bDrawShadows=0`, `iShadowMapResolution=256`, `iShadowMode=3`, `fShadowLODStartFade=200` [documented: FalloutPrefs defaults]. | No authored content depends on sun shadows; the game grounds objects with vertex colours, ambient lights and emittance instead. Our sun shadows are pure addition. |
| R2 | Actor shadow casters | `iActorShadowCountInt=4`, `iActorShadowCountExt=2` [documented: FalloutPrefs defaults; reading the names as interior/exterior] | **At most two actors cast a shadow outdoors.** The "few simultaneous actors" memory is partly this, not only the AI. |
| R3 | Decals | `uMaxDecals=100`, `iMaxDecalsPerFrame=10`, `iMaxSkinDecalsPerFrame=3`, `fDecalLifetime=10`, `fDecalLOD1/2` 500/1000 [documented: Fallout_default.ini, `docs/spec-notes/impact-decals.md:86-90`] | Bullet-hole budget; NVForever keeps 64 alive / 10 a frame / 3 per actor (`engine/nvforever/src/decals.rs:70-83`) — deliberately *below* the original (owner's choice, `impact-decals.md:97-103`). |
| R4 | Textures | All 26,907 DDS in the archives are pow-2 and ≤ 4,096 a side; BC1/BC3/DXT5/BC5 (`docs/spec-notes/dds.md:59`, [observed]). Our loader accepts to 16,384 (`engine/nvf-assets/src/texture.rs:323`). | Every surface's detail ceiling. Also why 4K texture packs exist as mods — the vanilla set is mostly 512/1024. |
| R5 | Anisotropy / MSAA / mips | `iMaxAnisotropy=8`, `iMultiSample=0` (launcher default), `iTexMipMapSkip=0`, `iTexMipMapMinimum=0` [documented: FalloutPrefs defaults] | Oblique ground blur (aniso 8), jagged alpha edges (no MSAA by default), and the "texture quality" launcher switch that only ever *reduces* mips. |
| R6 | Draw submission | No draw-call budget is documented. The renderer is D3D9; the only threading knobs the INI exposes are `iRenderingThread*` and `bMTRendering` [documented: Fallout.ini page], and SCOL existed to cut draw calls [documented: GECK "Static Collections"]. | Object placement style: lots of small statics + SCOL bundles. |
| R7 | Lights per object | Every light that reaches a piece of geometry roughly doubles that piece's cost [documented: GECK "Lighting"]; the original assigns lights per object, not per pixel [hypothesis, `level-design.md:131-134`]. | Light placement assumes a per-object cost, so overlapping lights on one object were expensive; alternate light sets are switched by enable state. |
| R8 | Placed light shadows | `LIGH` has `Spot Shadow` (1 << 10) and `Dynamic` flags (`crates/fnv-world/src/lighting.rs:191-192`), and the data names which lights cast [documented: LIGH DATA flags]. | **The data authored shadow-casting lights; the original honoured them. We force every placed light to cast none** (`engine/nvforever/src/lights.rs:602-632`). |

**Where NVForever stands:** R1 is 3 cascades to 8,000 units at 2048² maps
(`engine/nvforever/src/sky.rs:127-129`, `engine/nvforever/src/graphics.rs:327`) — a strictly
larger, softer budget than the original's *nothing*. R2 has no cap at all: every actor's
skinned mesh casts if in range. R3 is below the original by owner decision. R4/R5 are at or
above: 16× aniso in `enhanced`, 8× otherwise (`graphics.rs:473`), 4-8× MSAA by default,
full mip chains, no degrade. R6 is the weak spot: **about one material per mesh, nothing
instanced across models** — REPCONN draws ~3,450 meshes one by one and is CPU-bound on that
(`docs/design/frame-rate-audit.md:264-274`). R7 is a different model (Bevy per-pixel
clustered, CPU clustering, `engine/nvforever/src/main.rs:1540-1543`); R8 is unimplemented.

### 2.5 Simulation: physics and AI

| # | Limit | Value and source | What it shaped |
|---|---|---|---|
| SIM1 | Physics step | `[HAVOK] fMaxTime=0.016` (~62.5 Hz), `iNumHavokThreads=1` [observed: `Fallout_default.ini`, `docs/spec-notes/physics.md:1686`; documented: Fallout.ini page]. The step was clamped to the frame loop [hypothesis: the usual Gamebryo reading], so low fps slowed the world and high fps did not step faster than the clamp. | Grenade arcs, clutter settling, ragdoll feel — all tuned at 60 Hz. Also why "physics breaks above 60 fps" is folk wisdom about the *original*, not about physics as such. |
| SIM2 | AI threads | `bUseThreadedAI=0` by default; `iNumHWThreads` 2-4 [documented: Fallout.ini page; Step list]. | Packages/detection/combat ran on the game's main thread by default, against a 7th-gen CPU. |
| SIM3 | AI process levels | High = the loaded interior or `uGridsToLoad` cells, "every frame"; Mid-High = recently visited cells still buffered, "~18 s"; Mid-Low = unvisited interiors behind loaded doors, rate "unknown"; Low = everywhere else, "~120 s" [documented: GECK wiki via `crates/fnv-ai/src/process.rs:1-35`, `docs/design/actor-behaviour.md:901-925`]. | **The most important data assumption in the game.** Quests, patrols and scenes are written expecting an actor outside 5 × 5 to do almost nothing. |
| SIM4 | Sandbox radius | 512 units around the placed point [documented: GECK "NPC population"]. | Idle chatter, furniture use, the "living town" feel. |
| SIM5 | Navmesh | 6,129 NAVM records in the masters; one navmesh per cell; door links via `XNDP` (1,097 refs); 575k triangles in the whole-Mojave graph (`docs/design/navmesh.md:1-13, 58`). | Pathing granularity, cover, door transitions. Actors cannot walk where no navmesh was baked. |
| SIM6 | Triggers | Trigger scripts run only while their cell is loaded; `OnTrigger` runs every frame inside [documented: GECK "Basic Quest", `level-design.md:492` T4]. | Traps, quest starts, ambushes: authored to fire only when the player is close. |

**Where NVForever stands:** the physics rate is a setting of 60/120/144/160 or Match FPS with
a cost guard and interpolation (`engine/nvf-play/src/phys_rate.rs:62-77`,
`docs/spec-notes/physics.md` §5.2, §5.4) — already 2.5× the original's clamp; a proposed 240
was removed on purpose (`physics.md` §5.4). AI has three levels (High, Mid-High/Low merged
for Mid-Low, Coming) with the same 18 s / 120 s rates (`process.rs:89, 94`). Navmesh is read,
not generated (SIM5). Triggers are gated by `loaded_cells` (`engine/nvf-play/src/script_trigger.rs:188-220`).

### 2.6 Scripting: the semantics that are really limits

These are not "budgets" but they are *why* the data is shaped the way it is, and they are
what breaks when a limit is raised.

- Object scripts' `GameMode` runs only for references in loaded cells (`active_refs` /
  `scripted_refs_in`, `crates/fnv-game/src/game.rs:5190-5207`); `OnLoad` runs on a cell's
  load, disabled refs included (`set_loaded`, `game.rs:5231-5282`).
- `HasLoaded3D` = reference present **and** its cell in the loaded set
  (`crates/fnv-game/src/functions/objects.rs:338-341`). The original needed one game loop
  after load; ours answers at once (`docs/design/script-function-audit.md:316`).
- `GetFirstRef`/`GetNextRef` inside a loaded cell see the player's cell plus ±2 cells; in an
  unloaded cell only persistent refs (`crates/fnv-game/src/nvse_refs.rs:62-70`).
- A far actor's `GameMode` runs on a slider in the "away from player" form only
  (`run_far_frame`, `game.rs:5171-5178`), and 16 object scripts call `MoveTo` from such
  blocks [observed: `fnvtool script decompile`, quoted at `game.rs:5149-5170`].
- Cell reset starts its 72 h clock **when the cell leaves the loaded area** and fires when
  the area takes it back (`crates/fnv-game/src/respawn.rs:1-14, 84-95`).

---

## 3. Side by side

`> ` = NVForever exceeds the original; `=` = same; `<` = below; `≠` = different model.

| Bound | Original | NVForever today | Where |
|---|---|---|---|
| Loaded exterior area | 5 × 5 = 25 cells | = 25 (`--radius 2`) | `engine/nvforever/src/main.rs:261` |
| Loaded set for scripts/AI | same 25 | ≠ three independent definitions (renderer, scripts, AI); they diverge the moment `--radius` ≠ 2 | `game.rs:5211-5223`, `residents.rs:1767-1775` |
| Cell buffer | 36 / 3 | = 36 / 3, constants | `cell_buffer.rs:37, 41` |
| Preload budget | 25 MB = f(grid) | no such concept | — |
| Address space | 2 GB (4 GB patched) | > 64-bit | `ext-version.md:200-202` |
| Save | bit-diff, grows | ≠ ours; `.fos` read only for probes | `status.md:105`, `save-files.md` |
| Terrain LOD texels | 256²/4 cells = 64 u/texel | > 1024²/4 cells = 16 u/texel | `docs/design/generated-lod.md:42-48` |
| Terrain LOD mesh | ~29² verts/chunk | > 65² | `generated-lod.md:35-41` |
| LOD reach | 125k / 50k / 40k | = same defaults | `main.rs:287-297` |
| LOD extent | fixed 128-cell window | = same files; generated LOD adds more | `world.md` §7 |
| Object fade by bounds | yes | < none; a dithered cell↔LOD crossfade (`--cell-fade` 1 s) at the edge | `level-design.md:499` |
| Sun shadows | none | > 3 cascades / 8,000 u / 2048² | `sky.rs:127-129`, `graphics.rs:327` |
| Actor shadow cap | 4 int / 2 ext | > no cap | `graphics-enhanced.md` §1 |
| Local light shadows | data flags, honoured | < none (forced off) | `lights.rs:602-632` |
| Water reflection | 512 × 512 | > half window | `layer3.md:229-231` |
| Textures | pow-2, ≤ 4096 | = data; loader to 16k | `texture.rs:323` |
| Aniso | 8× | > 16× (enhanced) / 8× (vanilla) | `graphics.rs:473` |
| Decals | 100 live, 10/frame, 3/actor | < 64 live, 10/frame, 3/actor | `decals.rs:70-83` |
| Physics | ~62.5 Hz clamp, 1 thread | > 60-160 Hz fixed + interpolation | `phys_rate.rs:62-77` |
| AI high set | the 25 loaded cells | = 25 by default; AI follows `--radius`, scripts do not | `process.rs:154-182` |
| AI mid/low | 18 s / 120 s | = | `process.rs:89, 94` |
| Triggers | loaded cells only | = | `script_trigger.rs:188-220` |
| Cell respawn | 72 h after unload | = | `respawn.rs:1-14` |
| Draw submission | per-object; SCOL cut draws | ≠ ~1 draw/material, no cross-model instancing | `frame-rate-audit.md:264-274` |
| `GetGridsToLoad` | 5 (read from INI) | = hard-coded 5 | `nvse_items.rs:269` |

---

## 4. What is worth lifting

Each proposal: what changes, why the player sees it, the hook, the cost, the risk.

### P1 — Loaded area: 5 × 5 → 7 × 7 (and make the loaded set one thing)

**Why it is the headline.** The full-detail square's edge sits 2-3 cells from the camera
(8,192-12,288 units, ~117-176 m at the engine's ~70 units/m); 7 × 7 moves it to 3-4 cells
(12,288-16,384 units, ~176-234 m) and enlarges the square from 20,480² to 28,672² units.
That is the visible difference every uGrids=7 screenshot in 2010 showed: buildings, rocks,
trees, and *actors* stop being LOD cards and start being models. It also raises the AI's high
process, so NPCs at 10-14k units actually act — which is the "more simultaneous actors"
answer for this engine: we have no actor cap, the cell radius is the cap.

**Hooks.**
- `engine/nvforever/src/main.rs:261` — `radius` default 2 → 3, and expose it as a settings
  row (today it is CLI-only; the settings page has Distance sliders but no streaming radius —
  `engine/nvf-play/src/settings_layout.rs:126`).
- `crates/fnv-game/src/game.rs:5211-5223` — replace the literal `-2..=2` with the radius.
  **This is not optional:** today `--radius 3` draws 7 × 7 but scripts, triggers,
  `HasLoaded3D`, respawn clocks and encounter zones still use 5 × 5, while the AI uses 7 × 7
  (`engine/nvforever/src/residents.rs:1767-1775`). Two loaded sets that already disagree is a
  bug waiting for the first person to pass `--radius 3`.
- `engine/nvforever/src/cell_buffer.rs:37` — 36 → 64, i.e. `(2r + 3)²` per the documented
  `(uGrids + 1)²` rule. 49 loaded > 36 buffered, and `keep_newest` (`cell_buffer.rs:150-158`)
  would evict *loaded* cells at random, dropping their actors to Low while visible.
- `crates/fnv-game/src/nvse_items.rs:269` — `GetGridsToLoad` must return `2r + 1`, and the
  `GetInGrid` depth default 2 at `nvse_items.rs:271-277` should follow `r`. Mods compute
  spawn positions from these.
- `crates/fnv-game/src/nvse_refs.rs:65-69` — the ±2 in `ref_walk_list` must follow the radius
  or `GetFirstRef`/`GetNextRef` will not see the new ring.
- Do **not** change `engine/nvf-play/src/pipboy/data/outline.rs:21-22`: the 5 × 5 local map is
  the *original's* local map, and it is a fidelity constant, not a streaming one.

**Cost.** Residency ~1.96× (cells, refs, models, textures). Per cell-crossing the load is
linear in the edge, 5 → 7 new cells (+40 %), not 1.96× — a useful fact for the hitch budget.
Main-thread and GPU cost is content-driven: in open desert the added ring is terrain and
scatter; in Freeside/the Strip it is dense. Frame-time headroom: our main thread is ~5.4 ms
outdoors (`docs/design/frame-rate-audit.md:1032`) against a 6.4 ms budget at 155 fps, so P1
needs the budget scaling in P5 or it eats the floor.

**Risk: medium.** Not because of memory but because of §5 T1-T6. A 7 × 7 grid is a *gameplay*
change (more cells scripting, more AI, different respawn cadence), and it is a mod-contract
change.

### P2 — Generated distant terrain: 2048² and step 1 (the cheap win)

**Why the player sees it.** Every exterior frame is mostly distant terrain. At 1024² per
4 × 4 cells the bake is 16 units/texel, while the landscape layer textures it samples repeat over
256 units at hundreds of texels a side — a fraction of a unit per texel — so the LOD throws
away most of the source resolution. The visible result is the soft,
poster-like horizon. Doubling to 2048² (8 units/texel) and the mesh from 65² to 129² removes
both the blur and the faceting at the LOD transition — and it is *generated from the user's
own data*, so it is legal under `docs/design/generated-lod.md` §1 and never shipped.

**Hooks.** `--lodgen-res` (default 1024) and `--lodgen-step` (default 2) at
`engine/nvforever/src/main.rs:320-324`; the sampler at `engine/nvforever/src/lod.rs:1080-1085`
(`anisotropy_clamp: 8` → 16 when `enhanced`); the cache size maths in
`docs/design/generated-lod.md:75-76` (about 1 MB/chunk now). Optionally raise
`--lodgen-radius` 4 → 6 so generated chunks cover the level-4 zone's corners.

**Cost.** Cache ~4 MB/chunk (BC1 2048² ×4/3 + normals 1024² ×4/3) versus ~1 MB; the whole
map goes from ~250 MB to ~1 GB of *user-local* cache. Bake time ~4× the measured 8 s per
81 chunks (`generated-lod.md:89-92`) on two threads; it runs behind the shipped LOD, so the
player sees no stall. VRAM for resident generated chunks rises ~4×: the default bake radius (4 chunks) is 81 chunks,
~340 MB at 4 MB each; at 6 it is 169, ~680 MB. That is real VRAM on a 16 GB machine and the
reason to try 2048² before 4096².

**Risk: low.** No script, save or AI semantics. The only correctness risk is the generator's
inherited hypotheses (layer order, VTXT opacity, tile size) becoming more visible at higher
resolution — which is a reason to land P2 *after* those hypotheses are settled, or accept
that the cache key changes when they do (`generated-lod.md:49-50`).

### P3 — Shadow casters the data already names (local lights), and optionally longer sun reach

**Why.** `LIGH` records carry a `Spot Shadow` flag (`crates/fnv-world/src/lighting.rs:192`),
and the original honoured it [documented: LIGH DATA]. NVForever forces `shadow_maps_enabled:
false` on both spot and point lights (`engine/nvforever/src/lights.rs:602-632`), so
every interior reads flatter than the data intends: lamp posts, sconces and spotlights cast
nothing. Enabling it for spot lights whose flag is set — capped to the nearest two or three
in a cell — is the "more shadow casters" that is actually authored.

**Hooks.** `engine/nvforever/src/lights.rs:602-632` (read `light_flags::SPOT_SHADOW`, set
`shadow_maps_enabled`, and add the sun's render layers as the comment at 602-603 warns, or
the player's body casts no shadow from it). A cap and a distance test belong beside
`engine/nvforever/src/shadow_thin.rs` (which already culls small casters) or in
`shadow_rate.rs`. Survey first with `fnvtool` for how many refs carry the flag per cell — that
number decides whether the cap is per cell or global.

**Cost.** One extra shadow view per light. Point lights are 6 cube faces in Bevy, spot lights
one — so **spot only, never point**. Shadow maps are 2048² globally (`graphics.rs:327`), so
memory is fine; the cost is culling + drawing casters per light. A cap of 2 is roughly one
extra "cascade" of the sun's pass.

**Risk: low-medium.** Visual only; the failure mode is frame time, and the cap bounds it. The
fidelity risk is that the original's per-object light model made one shadowed light per room
look different from a clustered renderer with three; compare against a captured interior
frame before shipping.

**Optional inside P3:** `--shadow-distance` 8,000 → 12,000. Measured on the modern build, sun
shadows cost ~1.3 ms of a 5.5 ms Goodsprings frame at 1440p (`frame-rate-audit.md:1020`); the
older 5-13 ms figures (`graphics-enhanced.md:719-733`) predate the indirect-parameter merge
#1887 and should not be used to price it. Still: this is *our* invention, not the data's, so
it ranks below local lights.

### P4 — AI cost control for the outer ring (the enabler for P1)

**Why.** Raising the high process to 49 cells doubles the actors in `residents::drive`
(`engine/nvforever/src/residents.rs:3095`) — packages, sandboxes, searches, hellos,
conversations, every frame. That is the main-thread cost of P1 and the biggest regression
risk.

**Hook.** Split High into "near" (the player's cell ± the old radius: full update) and "outer
ring" (the new cells: package/detection/combat at 5-10 Hz, no hello/random conversation).
`fnv_ai::process` already has the machinery — `ProcessLevel` and the owed-interval spread by
FormID (`crates/fnv-ai/src/process.rs:246-300`); this adds a level between High and Mid-High
rather than a new scheduler. Keep the outer ring in `streamer.loaded` so `HasLoaded3D` and
object scripts still answer consistently (T1) — the *scripts* must not see a third notion of
"loaded".

**Cost/risk.** Zero visual change by design; the risk is far actors reacting a fraction of a
second late, which the original never had to solve because it never loaded them. Medium risk,
so land it *with* P1, not after.

### P5 — Scale the streaming budgets (mandatory with P1; not player-visible)

`SPAWN_BUDGET` 3 ms (`engine/nvforever/src/world.rs:478`), `PREPARE_BUDGET` 4 ms
(`readahead.rs:42`), `DESPAWN_PER_FRAME` 400 (`world.rs:486`), `UPLOAD_BYTES_PER_FRAME` 24 MB
(`world.rs:672`), `SPAWNS_PER_FRAME` 3 (`residents.rs:89`), `BAKE_THREADS` 2 /
`BAKES_PER_FRAME` 2 (`lod.rs:333, 336`). These are [design] constants tuned for 25 cells and
a 60 fps frame. At 155-245 fps the frame is 4-6.4 ms; the spawn/prepare budgets can rise to
~25 % of the frame without changing the 1 % low, but they must be measured, not guessed. The
read-ahead ring (`(2r+1)²` → `(2r+3)²`) scales by itself; its *budget* does not.

### P6 — Housekeeping (small, do while nearby)

- Expose the streaming radius and the LOD distances on the settings page. Today they are
  CLI-only (`main.rs:261, 287-297`) while every other distance has a row
  (`settings_layout.rs:126`); a player cannot benefit from a 64-bit engine through a flag.
- Raise the `KeepLimits` ceiling with the machine's memory: 300 s / 2048 entries
  (`engine/nvf-assets/src/release.rs:33-36`) is generous, but a 1 GB LOD cache plus a bigger
  grid makes cache pressure more likely; `memory_budget.rs:55-71` already has the inputs.
- Decals: `MAX_DECALS` 64 is *below* the original's `uMaxDecals=100`
  (`decals.rs:70` vs `impact-decals.md:88`). Raising it is free in data terms and was only a
  low-cost owner choice; worth a settings row per quality preset.

### What *not* to lift

| Candidate | Why not |
|---|---|
| Address space / heap | Already 64-bit; `GetIsLAA` 1 by design (`ext-version.md:200-202`). |
| Physics tick | Already 60-160 Hz with interpolation vs a 16 ms clamp; 240 was measured and removed (`physics.md` §5.4). More does not fix data tuned at 60 Hz. |
| Texture sizes | Data caps at 4096 (`dds.md:59`); our loader already accepts 16k. There is no higher mip to load. |
| Mip skip / texture degrade | `iTexMipMapSkip=0` was already the original's best; we never degrade. Nothing to raise. |
| Decal lifetime/rate | Ours matches the original; only the *count* is lower and that is an owner choice. |
| Light count | No documented cap; Bevy's clustered path handles the 25-88 lights a cell actually has (`world.md` §8). |
| Shadow map resolution | 4096² was tried and reverted for frame rate (#1367, `graphics.rs:322-327`); the owner chose 2048². |

---

## 5. Traps: where raising a limit breaks the *data*

### T1 — Two definitions of "loaded" already exist (highest priority)

`Game::loaded_cells` (scripts, triggers, OnLoad/OnReset, `HasLoaded3D`, respawn, encounter
zones) is hard-coded to ±2 (`crates/fnv-game/src/game.rs:5211-5223`). The AI's high set is
`streamer.loaded`, which follows `--radius` (`engine/nvforever/src/residents.rs:1767-1775`).
Run `--radius 3` today and the renderer and AI see 49 cells while every script sees 25. The
symptoms would be subtle and awful: an NPC 12k units away on its package but reporting
`HasLoaded3D 0`; a trigger that sees an actor the actor's script does not know is loaded;
compass marks missing actors that are drawn. **Unify before raising anything.**

### T2 — The cell buffer is smaller than a 7 × 7 grid

36 < 49. `keep_newest` evicts by frame number with arbitrary tie order
(`cell_buffer.rs:150-158`), so with all 49 written in the same frame it can drop loaded cells.
Those actors fall from Mid-High to Low (18 s → 120 s) and stop walking while in view. Scale to
`(2r + 3)²` (64 at r=3), as the community rule for `uExterior Cell Buffer` says.

### T3 — Scripts fire earlier and farther

More loaded cells means more `OnLoad` blocks at start and per boundary (`game.rs:5231-5282`),
more `GameMode` blocks per frame (`active_refs`, `game.rs:5190-5207`), more `HasLoaded3D 1`
answers, and more `OnReset` opportunities. The data is full of object scripts that assume
they run only when the player is near: the decompile audit found 16 object scripts calling
`MoveTo` from a `GameMode` block "beside other cell or distance tests"
(`game.rs:5149-5170`). Those tests exist *because* of the 5 × 5 grid. Widening it changes
when they pass. This is not a crash; it is a quest that starts 30 seconds early or an NPC that
leaves before the player arrives.

**Mitigation:** keep the script-visible loaded set at 5 × 5 for one release and raise only the
render/AI radius (a "visual radius" vs "script radius"), then widen the script set behind a
settings row and a playtest. That is the conservative ordering; it does mean P1 and P4 must be
designed together.

### T4 — AI and quests that assume an actor is culled

The engine's whole far-world model is the original's process levels. Concrete cases in the
notes:
- Malcolm Holmes walks in ~9,000-10,170-unit jumps once per game hour at the Low level and
  stops at the edge of the loaded area (`process.rs:55-70`, `docs/spec-notes/ai-observer.md`
  §13). A 7 × 7 grid moves that edge 4k units outward, so he arrives sooner and from a
  different place.
- Victor patrols to 15,508 units and goes 0 → 3 with no Mid-High (`actor-behaviour.md:932`) —
  a distance beyond the 5 × 5 square's corner (14,480 units) but within the 7 × 7 one (20,270).
  His process level, and therefore his walk rate, changes with the radius.
- Group fights (NCR patrols, Fiends, Legion) that start beyond the old edge now run at full
  fidelity without the player: they start earlier, last their natural length, and leave
  corpses the player never saw. The repo's own fight measurements were settled as damage
  rules, not culling (`outstanding.md` §4), so do not expect the *numbers* to change — expect
  the *timing and survival* of quest actors to.

**Rule:** any actor whose quest state depends on being unprocessed is a candidate to break;
the ones with timed stages, patrols, or a fight nearby are the ones to playtest.

### T5 — The respawn clock is defined by leaving the loaded area

`crates/fnv-game/src/respawn.rs:1-14, 84-95`: a cell's 72 h clock starts when the loaded area
drops it, and fires when it comes back. A bigger grid means a larger set of cells that never
leave while the player stays in a district, so loot, corpses and containers persist
indefinitely there — and the cells at the new edge reset less often. The original's "some
areas reset after three days" (Sawyer) is this mechanism. Fixing it properly means decoupling
respawn from the loaded set (e.g. by visit time), which is a behaviour change the owner should
rule on.

### T6 — The mod contract

Mods read `GetGridsToLoad` (hard-coded 5, `nvse_items.rs:269`), use `GetInGrid`'s default
depth 2 (`nvse_items.rs:271-277`), and enumerate refs with `GetFirstRef`/`GetNextRef`, whose
loaded-cell walk is also ±2 (`nvse_refs.rs:65-69`). `GetNearCells` uses `loaded_cells`
(`crates/fnv-game/src/nvse_sup4.rs:139-150`), so it follows the script set. If the radius
rises and these do not, mods that place/spawn "in the loaded cells" will use the wrong square
— and after T3's compromise they may *intentionally* use the script square. Decide and
document which number `GetGridsToLoad` means.

### T7 — Saves

Our saves do not carry the loaded set or the streaming radius; nothing about the physics rate
is in a save either (`docs/spec-notes/physics.md` §5.4). So raising the radius does not
invalidate a save. **The original's does**: its engine-bug list includes "fix crashes when
loading a save created with a higher `uGridsToLoad` setting" [documented: GECK Engine Bugs],
and players are warned they cannot lower it after saving. If `.fos` files are ever used for
more than extender probes, do not infer a loaded set from them.

### T8 — LOD extent and cut-out

`fBlockLoadDistance=125,000` is not arbitrary: `.dlodsettings` covers a fixed 128 × 128-cell
window (`world.md` §7). Beyond it there is no chunk, whatever the setting says. Raising
`--lod-distance` past ~250k from the map centre, or flying to a corner, shows the end of the
data. Generated LOD is the only way past it, and it is bounded by LAND coverage and
`--lodgen-radius`. Also: LOD is cut out only for *loaded* cells (`layer3.md:168-174`) and the
cell↔LOD crossfade is dithered (`engine/nvforever/src/fade.rs:1-20`). A bigger ring means a
bigger cut-out; check the object-block "reaching over the edge" rule still holds
(`layer3.md:171-174`).

### T9 — Navmesh and pathfinding

Raising the radius does not add navmesh — the data has one navmesh per cell and door links
(`docs/design/navmesh.md:36`). It does add actors wanting paths: A* can walk the whole 575k-
triangle Mojave graph before giving up (`navmesh.md:58`), and its point queries are clamped to
65,536 units (`crates/fnv-nav/src/graph.rs:32`). Path cost today is under 1 % of a frame
(`streaming-hitches.md:29`); at 49 cells with twice the actors it becomes worth measuring.
No data break, but the "actors arrive by walking" fidelity depends on it.

### T10 — Memory and the cache press

5.4-6 GB VRAM walking, 7-9 GB in the soak (`streaming-hitches.md:301`). A 7 × 7 grid is ~2×
resident cell assets worst case. On the M2 Pro (unified memory) that is affordable; on a
16 GB Windows machine, 16 GB / 8 GB thresholds (`memory_budget.rs:55-58`) will press the
caches and re-prepare models, which shows up as 1 % low, not as a crash. Ship P1 with a
machine check and a settings fallback, or the first bug report is "7 × 7 stutters on my
laptop".

### T11 — Perceived scale

A non-obvious one: the original's LOD models were scaled to *imply* distance ("the LOD models
are scaled to give the appearance of distance" [hypothesis: player reports in the Steam/AFK
threads]). Swapping them for full models 4k units earlier makes the world read as smaller.
This is the same complaint uGrids=9 players made in 2010. It is not a bug; it is a design
trade the owner should see in a side-by-side before the default changes.

### T12 — Physics and the data's tuning

Raising the physics rate does not "fix" anything in the data and was already partly tried:
at 240 Hz steps took 45 % of a battle frame, pushed objects slid 34 % farther, and the option
was removed (`physics.md` §5.4). At 160 Hz the difference is small but non-zero; the parity
lab's goldens are at 60 Hz, so a save/measurement comparison across rates is not
apples-to-apples.

### T13 — Shadows vs the authored lighting model

Enabling local-light shadows changes the *look* the interiors were lit for: the original's
per-object light model (R7) made a single shadowed key light read a certain way, and the
level's ambient/fill values were chosen against it. Start with the data's own `Spot Shadow`
lights only, cap them, and compare against captured frames — do not turn on shadows for every
light because Bevy can.

---

## 6. Ranking and the first three

Gain 5 = best; cost and risk 5 = worst. Ratio = gain ÷ (cost + risk); the table is ordered by it.

| Rank | Change | Gain | Cost | Risk | Gain/(cost+risk) | Note |
|---|---|---|---|---|---|---|
| 1 | P2 LOD 2048²/step 1 (+ aniso 16) | 4 | 2 | 1 | **1.33** | Cheapest big per-pixel win; no semantics. |
| 2 | P1 loaded area 7 × 7 + unified loaded set | 5 | 3 | 3 | **0.83** | The 2010 artifact everyone recognises; needs P4/P5 and T1-T6. |
| 3 | P3 data-flagged spot-light shadows | 3 | 2 | 2 | **0.75** | Authored feature we ignore; cap it. |
| 4 | P5 streaming budget scaling | 1 | 1 | 1 | 0.50 | Mandatory with P1; invisible alone. |
| 5 | P3b sun shadow reach 12k | 2 | 3 | 1 | 0.50 | Our invention, not the data's. |
| 6 | P6 settings/caches/decals | 1 | 1 | 1 | 0.50 | Do while nearby. |
| 7 | P4 outer-ring AI scheduling | 2 | 2 | 3 | 0.40 | Enabler for P1; land with it. |

**The three I would do first**, in execution order P2 → P1 → P3 (P1 is the biggest change, but
P2 is independent and makes P1's transition look like a step up):

1. **Generated LOD at 2048²/step 1, and 16× aniso on the generated chunks.** One PR, no
   behaviour, immediate horizon sharpness. Measure cache size and bake time, then decide
   whether `--lodgen-radius` should grow too.
2. **Unify the loaded set, then raise the radius to 3 (7 × 7).** Start with
   `crates/fnv-game/src/game.rs:5211-5223` and `engine/nvforever/src/residents.rs:1767-1775`
   sharing one radius, scale `cell_buffer.rs:37` to 64, make `GetGridsToLoad`/`GetInGrid`/
   `GetFirstRef` follow it, then flip `main.rs:261`. Land P5's budget scaling in the same PR
   and P4's outer-ring cadence right after. This is the only change on the list that alters
   what the game *is* rather than how it looks, which is why it needs the playtest list.
3. **Turn on shadows for the lights the data marks (`SPOT_SHADOW`), capped at the nearest
   two or three.** Survey the flag count first; keep point lights shadowless. This closes a
   gap where the original honoured authored data and we do not.

If only one ships this cycle, ship **P2**: it is visible in every exterior frame, it cannot
break a script, and it makes the eventual 7 × 7 transition read as a step up rather than a
detail cliff (T8).

---

## 7. What to measure next

1. **`--radius 3` A/B on the M2 Pro**: Goodsprings, Novac, Freeside, the Strip, REPCONN;
   frames, 1 % low, VRAM, actors drawn, cells waited. This prices P1 and P4.
2. **`--lodgen-res 2048 --lodgen-step 1`**: bake seconds per 81 chunks, cache MB/chunk, VRAM
   at Goodsprings and at the Strip, and SSIM against the current bake at the same cameras
   (`docs/design/generated-lod.md` §5 already has the method).
3. **Survey `LIGH` flags** for `SPOT_SHADOW` per interior cell (`fnvtool`), to pick the cap.
4. **Playtest list for T3/T4/T5**, with the radius at 3: the 16 `MoveTo` object scripts, the
   Malcolm Holmes arrival, Victor's patrol, one NCR/Fiend fight, and a 3-day wait for a
   respawn at the new edge.
5. **Mod check**: `GetGridsToLoad`, `GetInGrid`, `GetFirstRef` in a JIP/SUP-heavy list, with
   the radius at 3, to see whether anything computes a spawn square from 5.

---

## 8. Sources

**Repo (facts about the data, and about our code).** All paths relative to the repo root.

- `docs/spec-notes/world.md` §1 (cell size, grid extent, persistent cell), §7 (LOD chunks,
  textures, `.dlodsettings`, INI table), §8 (lights, `LIGH` fields).
- `docs/spec-notes/level-design.md` §3 (rooms/portals/occlusion, object fade, SCOL), §4
  (triggers, cell loading), §6 (population, sandbox 512), §11.2 (C1-C5, L1-L4, T1-T6).
- `docs/spec-notes/impact-decals.md` §3 (decals INI, our caps); `docs/spec-notes/dds.md`
  §3 (pow-2, ≤ 4096); `docs/spec-notes/physics.md` §5.2, §5.4, and the `fMaxTime=0.016`
  observation; `docs/spec-notes/ext-version.md` §5 (`GetIsLAA`); `docs/spec-notes/
  script-function-audit.md` §`HasLoaded3D`; `docs/spec-notes/navmesh.md`, §1-3.
- `docs/design/layer3.md` §2.2 (streaming, LOD, shadows, water, INI values); `docs/design/
  generated-lod.md`; `docs/design/streaming-hitches.md` §1-5; `docs/design/frame-rate-audit.md`
  §3, §7, §9-10; `docs/design/graphics-enhanced.md` §1-3; `docs/design/actor-behaviour.md`
  §5.9; `docs/spec-notes/quality-presets.md`; `docs/status.md`; `docs/outstanding.md`.
- Code: `engine/nvforever/src/{main.rs,world.rs,readahead.rs,cell_buffer.rs,residents.rs,
  draw_distance.rs,lod.rs,lodgen.rs,fade.rs,sky.rs,graphics.rs,lights.rs,decals.rs,
  memory_budget.rs,shadow_thin.rs}`, `engine/nvf-assets/src/{texture.rs,release.rs}`,
  `engine/nvf-play/src/{phys_rate.rs,script.rs,script_trigger.rs,pipboy/data/outline.rs}`,
  `crates/fnv-game/src/{game.rs,respawn.rs,nvse_items.rs,nvse_refs.rs,nvse_sup4.rs,
  functions/objects.rs}`, `crates/fnv-ai/src/process.rs`, `crates/fnv-nav/src/graph.rs`,
  `crates/fnv-world/src/{lib.rs,lighting.rs}`.

**Public.**

- Digital Foundry, "Does Fallout NV lag explain Skyrim issues?", 2011-12-05 —
  <https://www.digitalfoundry.net/articles/digitalfoundry-does-fallout-nv-lag-explain-skyrim-issues>
  (Sawyer: 18 months with the engine; PS3 256 MB + 256 MB, 360 512 MB unified; saves as
  bit-differences, persistent refs resident).
- GameBanshee's mirror of the same Sawyer Q&A —
  <https://www.gamebanshee.com/news/105955-je-sawyer-on-fallout-new-vegas-and-skyrim-save-game-lag-issue.html>
  (content removed from Primm as DLC pushed the memory footprint).
- Fallout Wiki, "Fallout.ini" — <https://fallout.wiki/wiki/Fallout.ini> (`bUseThreadedAI=0`,
  `iNumHWThreads=2`, `iPreloadSizeLimit=26214400`, `iNumHavokThreads=1`).
- Step Modifications, "Fallout New Vegas Default Values for All Valid INI Settings" —
  <https://stepmodifications.org/forum/topic/14866-fallout-new-vegas-default-values-for-all-valid-ini-settings>
  (the `[Display]`/`[General]`/`[Decals]`/`[Water]` defaults quoted in §2.3-2.4:
  `bDrawShadows=0`, `iShadowMapResolution=256`, `iActorShadowCountInt=4`,
  `iActorShadowCountExt=2`, `fShadowLODStartFade=200`, `fLightLODStartFade=1000`,
  `fSpecularLODStartFade=500`, `iMaxAnisotropy=8`, `fDegradeTexturesDistance=2500`,
  `fUpgradeTexturesDistance=1500`, `uMaxDecals=100`, `iMaxSkinDecalsPerFrame=3`,
  `iWaterReflectWidth/Height=512`, `uGridsToLoad=5`, `uExterior Cell Buffer=36`).
- GECK wiki, "Engine Bugs (Fallout New Vegas)" —
  <https://geckwiki.com/index.php?title=Engine_Bugs_(Fallout_New_Vegas)> ("fix crashes when
  loading a save created with a higher uGridsToLoad setting").
- GECK wiki, "INI Settings" — <https://geckwiki.com/index.php?title=INI_Settings>.
- AFK Mods, "UgridsToLoad — Fallout 3 and New Vegas" —
  <https://www.afkmods.com/index.php?/topic/4465-ugridstoload-fallout-3-and-new-vegas/>
  (instability above 5, "bouncing landscape", 25 → 49 cells, cannot lower after saving).
- 4GB Patcher installation pages — <https://newvegasrebuilt.github.io/essentials.html> and the
  Nexus "4GB Patcher" — and the Large Address Aware flag for 32-bit PE images [documented:
  Win32 PE `IMAGE_FILE_LARGE_ADDRESS_AWARE`].
- Fallout Wiki, "Fallout: New Vegas Overview" — <https://fallout.wiki/wiki/Fallout:_New_Vegas_Overview>
  (18 months; PS3 effects disabled and the Tops Casino entryway cut for memory).
- Digital Foundry, "Face-Off: Fallout: New Vegas", 2010-10-30 —
  <https://www.digitalfoundry.net/articles/digitalfoundry-fallout-new-vegas-face-off> (30 fps
  target; multi-second streaming pauses, worst on PS3).
- Nexus, "FNV Large Texture Support" — <https://www.nexusmods.com/newvegas/mods/66626>
  (community: a 32-bit process's ~4 GB VRAM ceiling and 4096² texture packs) — cited only as
  community context; the exact figure is `[hypothesis]`.
- GECK wiki, "DDS" — <https://geckwiki.com/index.php?title=DDS> (D3D9 formats used by the
  game), and GECK "Static Collections", "Lighting", "Optimization", "Occlusion", "Basic
  Quest", "NPC population" — quoted through `docs/spec-notes/level-design.md`, which holds the
  owner's export and the clean-room summary.
