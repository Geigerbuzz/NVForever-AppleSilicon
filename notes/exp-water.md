# exp-water — water reflections: what the mirror camera costs, and the cheapest way to keep it

Subagent experiment round 2. Repo `…/opencode/nvf`, **read only**: nothing was built, nothing
was launched, no tracked file was touched. Artifacts: this report and
`reports/patches/water.patch` (3 files, +227/−55, `git apply --check` clean against HEAD
`cf8aa73`).

Every claim is tagged **[observed]** (the code or a log/data in the tree says it, with
`file:line`), **[documented]** (a measurement in the engine's own docs, with the hardware it
was taken on) or **[inference]** (my arithmetic; never presented as measured).

---

## 0. The brief's premise does not hold, and half of its candidate wins are already in or impossible

1. **The Strip's fountains do not run the reflection camera at all.** The reflected plane's
   height comes *only* from a **cell** water surface within `SEARCH = 2` cells
   (`reflection.rs:380-391`, used at `425-428`); placed water (PWAT) is only ever *checked*
   against that height (`reflection.rs:266-300`). `TheStripWorldNew`'s default water height is
   **0.0** and all 4,097 of its cells store the sentinel ("use the worldspace default")
   **[observed: `fnvtool world list` / `world cells` on `FalloutNV.esm`; the numbers are in
   §1.3]**, so the plane
   is y = 0 while the Ultra-Luxe fountain's water is at 1,060 — 1,060 units off `SAME_HEIGHT =
   1.0` (`reflection.rs:228`). The camera therefore never renders there. (The same rule keeps it
   off across Goodsprings: `WastelandNV`'s default water height is **−2300** and its land sits
   at ~7,000 there **[observed: `fnvtool world list`]**, so no cell has a wet area at the plane
   and the trough at the Source is at another height; that is why no `water reflection:` line
   appears in any of the 22 Goodsprings logs on this machine.) The fountain's water
   would not use the reflection anyway: its PWAT (0x000A1A9D) lacks bit 0 "Reflects", so
   `water_material` zeroes `params.surface.x` (`water.rs:306-308`) and the shader's Fresnel
   weight `fr` is 0 for it (`water.wesl:340`). **So the brief's guess is inverted: on the
   Strip the water costs nothing, and what the frame spends there is the city's geometry.**
2. **The reflection target is already half resolution** — `const SCALE: u32 = 2;`
   (`reflection.rs:66`) → 640×400 at 1280×800, and `Msaa::Off` (`reflection.rs:131`). The
   brief's first "cheapest win" is done.
3. **The reflection view is already the leanest possible view**: no depth prepass (only the
   main camera gets one, `main.rs:2169`), no AO (`ssao.rs:121`, `With<FlyCam>`), no bloom
   (`graphics.rs:727`, `With<FlyCam>`), no sun shafts (`shafts.rs:99`), no TAA (`taa.rs:129`),
   no tonemapping work (`Tonemapping::Linear`, `reflection.rs:130`), no transmission copy
   (`vendor/bevy_pbr/src/transmission/texture.rs:76-95` needs transmissive items in *that*
   view; water is `WATER_LAYER`, which the mirror does not draw, `reflection.rs:61-63`,
   `136`), and no decals (they are `DECAL_LAYER = 12`, `decals.rs:62`, which only the main
   camera draws, `main.rs:2176`).
4. **There is no separate cloud or shadow pass to skip in the mirror.** The cloud layers are
   ordinary blended meshes in layer 0 (`sky.rs:1398-1414`) drawn inside the mirror's normal
   transparent pass; the only separate passes in a view are the shadow cascades, and those are
   *already* staggered (next item).
5. **The doubled cascades are the smallest part of the mirror's cost, and already amortised.**
   `HoldDirectionalShadowMaps` is a bit per **cascade index** (`shadow_rate.rs:185-190`,
   `271-273`; `vendor/bevy_pbr/src/render/light.rs:2982-2999`), so on a frame where cascade 1
   is held it is held for *every* view: the mirror draws the same 1.75-of-3 cascades per frame
   the main view does (`shadow_rate.rs:181`), not 3. The engine's own measurement of the extra
   cascade pass is **0.12 ms** of shadow-pass GPU time (`reflection.rs:39-41`,
   `docs/design/graphics-enhanced.md:329-334`). §3 quantifies it at 0.1–0.4 ms.

What *is* true from the brief: the mirror is a whole second scene render, it is one of the two
or three largest items in a frame that has water in it, and it is worth gating much harder than
it is.

---

## 1. When the reflection camera runs, and what the "GPU water-pixel counter" is

### 1.1 The conditions, in order (`reflection.rs:401-479`)

| # | Condition | Code |
|---|---|---|
| 1 | the `water-mirror` setting is on (default on in both presets) | `graphics.rs:163-167`, `230-231`; `reflection.rs:424` |
| 2 | outdoors and the main camera is perspective | `reflection.rs:425-428` |
| 3 | a **cell** water surface exists in the 5×5 cells around the camera and lies below the camera | `reflection_height`, `reflection.rs:380-391` |
| 4 | the GPU counter says water was actually drawn, not hidden by the scene (#1060) | `reflection.rs:434`, `159-207` |
| 5 | the part of some cell (or placed) water at that height is inside the main view volume | `water_on_screen`, `reflection.rs:237-260` |
| 6 | and it was seen within the last `KEEP_UNSEEN = 1.0 s` after that | `reflection.rs:71-73`, `443` |

So: **only when water is on screen** — never "every frame". There is no per-frame unconditional
second render in this build; the thing that *is* unconditional every frame is the CPU-side
`water_on_screen` test (cheap: a polygon clip per candidate cell, plus the LAND height cache in
`water.rs:332-354`) and the 4-byte readback.

### 1.2 The counter (#1060)

- The shader **counts the water pixels it draws** that no opaque surface hides, **one pixel in
  sixteen**, into an atomic in a storage buffer: `water.wesl:230-239` (`hidden_by_scene` then
  `atomicAdd` on a 4×4 grid), material field `WaterMaterial::seen` (`water.rs:140-147`), buffer
  made once in `water.rs:296-304`.
- It is read back **every frame** (Bevy's `Readback` re-arms while the component lives,
  `vendor/bevy_render/src/gpu_readback.rs:81-84`) by `reflection.rs:192-207`, and the gate is
  "the count changed since the last readback" (`reflection.rs:175-190`). 4 bytes, `map_async`
  with no stall.
- It is a **gate, not a meter**: it decides *whether* the camera may run, never how often or at
  what resolution. There is no release-notes file in the tree (no CHANGELOG); the mechanism is
  documented in `reflection.rs:22-32` and `water.rs:140-147` (issue #1060).

### 1.3 Where it actually runs (data, not guessing)

`TheStripWorldNew`: 4,097 cells, all with the sentinel water height, worldspace default 0.0
**[observed: `./fnvtool world list --schema schemas/fnv "<Data>" FalloutNV.esm` and
`./fnvtool world cells … --world TheStripWorldNew`]**. The fountain REFR (0x00165AD0) is in
`StripUltraLuxe`, grid (0,−1). With the plane at y = 0 and the fountain at 1,060, condition 5
fails for every candidate, and condition 3 fails for every placed-only place (the Goodsprings
Source trough too, whose cells' water is the worldspace's −2300). **The mirror runs at
shorelines**: Lake Mead / Boulder Beach (cell 13,9, water 2,600 — the smoke scenario
`reflection-lake`, `tools/smoke/scenarios.toml:308-320`), Lake Las Vegas, the Colorado, the
dam. That is also where the engine's own +7 ms Primm and +0.5 ms Hoover measurements were
taken (`reflection.rs:9-18`, `25-34`).

---

## 2. What the mirror costs per megapixel

### 2.1 What one mirror frame draws

640×400 = **0.256 Mpx = 25 % of the main view's pixels** at 1280×800 (1.024 Mpx);
1,512×949 = **1.435 Mpx** at the display's 3024×1898 (5.740 Mpx) **[arithmetic on
`reflection.rs:103-109`]**. One HDR opaque pass + one transparent pass (sky dome radius
350,000, `sky.rs:65`; 4 cloud layers; terrain; shapes; grass) with 1 sample, plus
**1.75 of 3** sun-cascade depth passes of 2,048² each (`graphics.rs:327`,
`shadow_rate.rs:181`).

### 2.2 The estimate, with the method

Measured cost model at 1280×800 (this Mac): 8.16 ms/Mpx with 3 cascades, 6.30 ms/Mpx without,
intercept ≈ 0 — the frame is fill-bound (`exp-quality-budget.md` §0.3, §3, from the 02:58–03:00
logs). The mirror's per-pixel work is the main view's *geometry* passes only (no prepass, no
MSAA, no post). Taking the geometry share of the 6.30 ms/Mpx as ~4.5 ms/Mpx and de-rating it
for the main view's 4× MSAA (~1.7× on the opaque pass):

| Part | @1280×800 | @3024×1898 | Basis |
|---|---|---|---|
| second scene render (0.256 / 1.435 Mpx, 1 sample, no prepass/post) | **0.7–1.4 ms** | **4–7 ms** | [inference] 25 % of the main view's geometry passes |
| its 1.75 sun cascades (7.3 Mpx of depth-only) | **0.1–0.4 ms** | 0.1–0.4 ms | [documented] 0.12 ms at Hoover (`reflection.rs:39-41`); not pixel-bound, so unchanged by resolution |
| the second view's CPU (culling, batching, GPU-preprocess bind groups, encoders) | **1–2 ms** | 1–2 ms | [inference] `perf-hotpaths.md:31-37`, §6.1: 5.4 ms/frame for 5 views × 2–4 phases |
| **total** | **1.0–1.6 ms GPU + 1–2 ms CPU** | **5–8 ms GPU + 1–2 ms CPU** | |

Cross-checks, all **[documented]**:
- Primm, 1080p, 8× MSAA, RTX 4070: 19.5 → 12.5 ms, **+7.0** (`reflection.rs:9-18`). At that
  window the mirror is 0.52 Mpx; fill alone cannot be 7 ms, so that case was CPU/per-view bound
  — which is the same warning `perf-hotpaths.md` gives for this tree on Metal.
- Hoover Dam, 1080p, CPU-bound: 7.6 → 7.1 ms, **+0.5** (`reflection.rs:25-34`).
- Goodsprings `enhanced` vs vanilla: **+0.0–0.2 ms** [log `…025510-53537.log` vs
  `…025909-55397.log`, quoted in `exp-quality-budget.md` §2.3] — because no water is on screen
  there; the mirror never ran. **The mirror has no local measurement at all**: `grep "water
  reflection:" ~/Library/Application\ Support/NVForever/logs/*.log` returns nothing in any of
  the 22 logs on this machine.

### 2.3 Why the current 8.33 ms runs measure nothing at all (read before benchmarking)

`NVF_FIXED_FRAME_TIME_MS=8.33` does not merely pin the simulation: it replaces the **real**
clock. `main.rs:1405-1413` inserts `TimeUpdateStrategy::ManualDuration(8.33 ms)`, and Bevy
applies that to `Time<Real>` itself (`bevy_time-0.20.1/src/lib.rs:186`:
`real_time.update_with_duration(*duration)`). The `frame time:` line in `graphics.rs:488-504`
accumulates `Res<Time<Real>>::delta_secs()`, so with the pin on it prints

```
frame time: 8.32-8.33 ms mean, 8.3 ms slowest over 601-602 frames
```

**identically in every run of every configuration**, and the 601–602 frames are just 5 s ÷
8.33 ms. It is the pin, reported back; the "locked 120 fps" is arithmetic, not speed. Evidence
in the tree: `nvforever-20261116-032903-65759.log:2` (`light glow` only) and
`…033914-69179.log:2` (`enhanced`) give the same three significant figures, for configurations
the same machine measured 0.1–0.2 ms apart in the 02:5x runs — which had **6.41 ms with shadows
off**, i.e. below 8.33 and therefore genuinely uncapped (`exp-quality-budget.md` §3).

Two consequences, and they point the same way:

- **Discard every `frame time:` number from a pinned run.** Keep the pin for what it is for:
  reproducible poses and frame counts (that is exactly how `--screenshot-delay` works, §6.3).
  Measure ms from `bench.sh` (`reports/bench.sh`, no pin, forces `Immediate`) or from a
  `--log-frame-times` run without the pin.
- **The stated "CPU 13.4 ms/frame" then becomes the interesting number.** If it is from the same
  run, the wall was ~13.4 ms (~75 fps), i.e. the frame was **CPU-bound** there and the GPU had
  headroom — the opposite of the 1280×800 fill-bound model the sibling reports derived from the
  uncapped 02:5x runs. That is a real possibility on this tree (`perf-hotpaths.md` §6.1: one
  serial system, `prepare_preprocess_bind_groups`, costs 5.4 ms/frame for 5 views and is
  charged **per view × phase**), and it changes which lever pays: it favours *removing whole
  views* (every hunk here) over removing pixels.

Secondary caveat, still true: on macOS the present mode is not verifiable at all
(`frame_pace.rs:494`: "present modes are not read on macOS"), which is why `bench.sh` ships a
`measure.patch` that forces display sync off and refuses to report a number without
`present mode Immediate`.

---

## 3. Can the doubled shadow cascades be avoided? (no, and it is not worth it)

**The projections are not close, so the main view's cascades cannot be reused as they are.**
The mirror camera is the main camera reflected in the plane y = h (`reflection.rs:465-469`);
its cascade orthographic boxes are the main camera's mirrored about that plane. At Boulder
Beach the eye is 145 units above the water (2,745 vs 2,600), so the mirrored fit is ~290 units
out of place — in cascade 0 (667 units over 2,048 texels, 0.65 units/texel,
`sky.rs:1607-1615`) that is **~450 texels**. A shadow lookup with the mirrored matrix against
the unmirrored map lands on the wrong texels by that much.

**What Bevy actually does, and the free half of it.** `prepare_lights` builds cascade *views*
per camera (`vendor/bevy_pbr/src/render/light.rs:1789-1865`, comment at `2037-2040`:
"Subsequent views with the same light entity will **NOT** reuse the same shadow map"), but the
depth **texture is one array of `max`-over-views layers** (`light.rs:1447-1478`) and each
camera's cascade *i* writes layer *i* (`light.rs:1915`, `1996`, base index from 0 per view).
The shadow passes are a `ViewQuery`, i.e. they run inside each camera's own pass
(`light.rs:3002-3037`, scheduled at `lib.rs:414-427`) — so the reflection's cascades are drawn
before its main pass, used for it, and then overwritten by the main camera's. **They are real
per-frame work, but the texture is not doubled; only the raster is.**

**The cost of the extra raster is small**, for three reasons: depth-only with GPU
preprocessing, the same 1.75-of-3 staggering applies to both views, and the measured shadow
delta is pixel-bound (1.86 ms/Mpx at 1.024 and 5.740 Mpx, `exp-quality-budget.md` §3), so the
fixed per-cascade part is a fraction of the 1.71 ms: **0.1–0.4 ms at 1280×800
[inference]**, against the engine's own **0.12 ms [documented]**.

**What it would take to remove it**, and why I did not put it in the patch: stop creating the
mirror's cascade draws and let it sample the main view's maps. The only cheap version is a
per-view hold in the vendored `per_view_shadow_pass` plus a copy of the main view's `Cascade`
matrices into the reflection view's entry in the `Cascades` component (otherwise the matrices
and the maps do not belong together). Note that on every *held* frame today the mirror already
samples the main view's map with its own held matrix — same mismatch, unnoticed, because the
affected cascades are the coarse far ones — so the visual risk is genuinely low. But: the
payoff is 0.1–0.4 ms, the change is in the vendored renderer, and it cannot be built or seen
here. **Recommendation: take the free route instead — `--sun-shadows=performance` draws both
views' maps every other frame (`shadow_rate.rs:175`), which halves the extra pass for nothing.**

---

## 4. What the patch does (and what it deliberately does not)

`reports/patches/water.patch`, three files. Constants are at the top of `reflection.rs` so the
reviewer can turn each one off.

### 4.a Do not run the mirror for water that shows no reflection (`reflection.rs:209-216`, `266-300`; `258-368` patched)

`PlacedWater` now carries `MeshMaterial3d<WaterMaterial>`, and `water_on_screen` passes
`reflects = material.params.surface.x > 0.0` to `placed_water_on_screen`, which skips those
objects. `water.rs:306-308` zeroes that field for a PWAT without "Reflects" (#1780), and the
shader weights *the whole reflection* by it (`water.wesl:340`), so such water can never use
the texture.

- **Expected ms: 0 at the scenes the brief named** — the camera never ran there anyway (§0 item
  1, §1.3). It is a guard: it keeps a whole second view from being drawn the moment a
  non-reflecting placed water shares a height with cell water.
- **Visual: none, by construction.**

### 4.b Only nearby water keeps the mirror (`reflection.rs:93-99` and `531-547` patched; `water.wesl:354-362`)

`water_on_screen` now also returns the distance from the camera to the nearest part of the
water it found (`quad_distance`, `reflection.rs:369-384` patched), and the camera renders only if that
is within `MIRROR_RANGE = 8_000` units (114 m). Water past it takes the sky gradient, which the
shader already computes for every water fragment — mixed in from 8,000 to 12,000 units
(`reflection_plane.w`, the fourth float of a uniform that had a free slot, `water.wesl:46-50`).

- **Expected ms: the whole mirror where it applies** — 1.0–1.6 @1280×800, 5–8 @native.
- **Visual: the one real look change.** Inside 8,000 units: bit-identical. Beyond: the far
  water's reflection becomes the sky gradient + the sun's glint (which is already added
  unconditionally, `water.wesl:367-373`) — exactly the look `--graphics-only no-water-mirror`
  ships today (#1380). **Where a player notices:** looking *along* Lake Mead, Lake Las Vegas or
  the Colorado from more than ~114 m from the water — the far shore's reflection in the far
  water softens to sky. At Boulder Beach with the shore at your feet nothing changes.

### 4.c Render the mirror every other frame, reuse the texture (`reflection.rs:86-91` and `558-568` patched)

`STRIDE = 2`: `camera.is_active = false` on alternate frames; the target image keeps what the
last render left (Bevy only clears a target it renders into). The water samples it in main-view
screen space (`water.wesl:349-355`, `view.unjittered_clip_from_world`), so nothing depends on
the mirror view existing that frame. The first frame of every sighting always renders (and a
window resize forces one: the new texture holds garbage until drawn,
`reflection.rs:179-204` patched, `Stale`), so the water never shows a stale or blank image.

- **Expected ms: −40…−60 % of the mirror where water is on screen** — −0.5…−0.9 @1280×800,
  −2…−4.5 @native, and −0.5…−1 ms of the second view's CPU.
- **Visual:** reflections are one frame old. At 120 Hz a 100°/s turn trails by ~0.7°
  (~9 px at 1280 wide), and the nearest reflected object by ~1.2 units at walking speed — read
  on a 640-wide, wave-distorted texture that is about a texel. **Stills are identical** (§6.3).
  **Where a player notices:** a fast pan across a close shoreline reflection. `STRIDE = 1`
  restores today's behaviour exactly; that is the switch to flip if a playtest dislikes it.

### 4.d Cap the reflection texture (`reflection.rs:79-84`, `136-147` patched)

`MAX_SIDE = 1280`: 3024×1898 gives 1280×803 instead of 1512×949 (−28 % of the second view's
fill). Nothing changes at 1280×800 (640×400 is under the cap).

- **Expected ms: −1.0…−2.0 @native; 0 @1280×800.**
- **Visual: native only, reflections 1.18× softer.**

### 4.e Stop rendering the mirror the moment the water leaves the view (`reflection.rs:539-568` patched)

Today the camera keeps rendering the *whole scene* for `KEEP_UNSEEN = 1.0 s` after the water
leaves the view (`reflection.rs:71-73`, `443`) — up to 120 frames that no pixel samples (the
water is not drawn). The patch keeps the *texture* alive for that one second of hysteresis (the
shader keeps sampling it, so turning along a lake edge does not flicker) but stops the
`camera.is_active` render as soon as no water is in range.

- **Expected ms:** a pan away from water no longer pays 1.0–1.6 ms for up to a second; a
  steady-state benchmark will not show it, a pan benchmark will.
- **Visual: none** — the plane stays in use, the last frame is reused.

### 4.f Keep the sun's cascade staggering (`shadow_rate.rs:29-38`, `197-207`, `219-256` patched)

Required by 4.c: `hold_cascades`'s `same_layout` counts the views each light has cascades for,
and an every-other-frame reflection view would read as "the layout changed" on **every** frame —
which sets `mask = 0` and makes *all three* cascades draw, in the main view too
(`shadow_rate.rs:236-243`). That is **3.0 cascade draws per frame instead of 1.75 for the main
view** (plus 1.5 for the mirror, which draws only on its own frames): +1.0 per frame, ≈0.1–0.3 ms
by the arithmetic of §2.2 — a third of 4.c's saving, thrown away. `same_layout` now takes a
`skip` set of views (the reflection camera) and ignores them.

- **Expected ms: 0**; it prevents that regression.
- **Visual: none.**

### 4.g Deliberately not done

| Idea | Why not |
|---|---|
| Half-resolution target | already half (`reflection.rs:66`) |
| Skip the mirror's sun cascades | 0.1–0.4 ms for a vendored-renderer change; `--sun-shadows=performance` halves it for free (§3) |
| Clip the mirror's far plane to the nearby water | impossible: the reflected sky is the mesh dome at radius 350,000 inside a 400,000 far plane (`sky.rs:65`, `1871`, `main.rs:2164`) |
| Drop the cloud layers from the mirror | 4 blended sky meshes (`sky.rs:1398-1414`), maybe 0.1–0.3 ms at 1280×800; reflected clouds over Lake Mead at dusk are a real part of the look. Not worth it |
| Scissor the mirror to the screen area the water occupies | real win (the mirror is sampled 1:1 in screen space, `water.wesl:348-353`), but the reflection texture must map to the same projection and every unsampled edge needs guarding. A separate, larger change; noted as the next step |
| Move the terrain's 575 blended layer draws and the grass out of the mirror by a new `RenderLayers` bit | plausibly the biggest remaining mirror-only win (a `RenderLayers` bit on the blended-layer children at `terrain.rs:957-967` and the grass chunks at `grass.rs:409-424`, plus the bit on the main camera at `main.rs:2176`), but it changes the main view's layer sets and I cannot build or look at it. **Measure first** with the A/B in §6 |

---

## 5. Expected frame time at a glance

Mirror on screen, per the model of §2.2. "Before" is the whole mirror's cost.

| Scene | @1280×800 before | after 4.b/4.c | @3024×1898 before | after 4.b/4.c/4.d |
|---|---|---|---|---|
| Boulder Beach shore (water at the feet) | +1.0…1.6 GPU, +1…2 CPU | **+0.4…0.8 GPU, +0.5…1 CPU** | +5…8 GPU | **+2…3.5 GPU** |
| Lake Las Vegas / a lake viewed from >114 m | +1.0…1.6 | **0** | +5…8 | **0** |
| The Ultra-Luxe fountain (Strip) | 0 (never ran) | **0** | 0 | **0** |
| Goodsprings town | 0 (no water) | **0** | 0 | **0** |

These are **[inference]**; §6 is how to replace them with numbers.

---

## 6. Benchmarks (and a screenshot acceptance test)

### 6.1 Ground rules (they bite here more than usual)

- **Do not quote `frame time:` from a run with `NVF_FIXED_FRAME_TIME_MS` set** — it prints the
  pin back (§2.3). Measure with `reports/bench.sh` (no pin; forces `present mode Immediate`,
  refuses contended runs, runs each config twice and prints "wall − CPU"), or with
  `--log-frame-times` and no pin.
- **Where to measure**: at 1280×800 the uncapped GPU work was 6.4–8.1 ms in the 02:5x runs but
  the CPU may now be the limit (~13.4 ms, §2.3); either way the **native** window
  (3024×1898) has the most headroom over any CPU floor and gives the clearest GPU delta.
- Use `NVF_FIXED_FRAME_TIME_MS=8.33` **only** where the pose/frame count must be identical
  between builds: the screenshots of §6.3 (the pin makes `--screenshot-delay` count exactly
  8.33 ms steps). If a run needs it for another reason, add it and ignore that run's ms.
- A/B **inside one launch** with `--graphics-cycle`, which can toggle `no-water-mirror`
  (`graphics.rs:263-283` through `FrameTimes::parse_cycle`, `graphics.rs:419-441`). Two
  configurations, one machine state, no drift — and it works with or without the pin.

### 6.2 The runs

`$DATA` = the game's Data folder; `EXE` = the release binary (HEAD build vs patched build).
Run each on both binaries and compare.

```
# 1 — does the mirror come on here at all? (the Strip fountain: expect 0)
NVF_TEST_RUN_UNFOCUSED=1 $EXE --data "$DATA" --play --world TheStripWorldNew \
  --pos=1176,-700,1080 --hour 12 --no-voice --no-sound --no-music \
  --size 1280x800 --run-seconds 12 --log-frame-times 4 2>&1 | grep -c "water reflection: on"

# 2 — the mirror's cost, paired in one launch, at the shore (Boulder Beach, cell 13,9).
# No pin: this run's `frame time:` windows are the measurement.
NVF_TEST_MEASURE=1 NVF_TEST_RUN_UNFOCUSED=1 \
  $EXE --data "$DATA" --play --pos=56992,37536,2745 --hour 12 \
  --no-voice --no-sound --no-music --size 1280x800 --log-frame-times 5 --run-seconds 40 \
  --graphics-cycle "vanilla;no-water-mirror;vanilla;no-water-mirror;vanilla;no-water-mirror"

# 2b — the same with the pin, for a frame-identical compare of the two builds (ms void):
… NVF_FIXED_FRAME_TIME_MS=8.33 … (same arguments)

# 3 — the same at native, where the number is real
… --size 3024x1898 …

# 4 — the look-away path: on, then 70° up and back
NVF_PLAY_TEST_LOOK=4:90:-10,12:270:70 $EXE --data "$DATA" --play --pos=56992,37536,2745 …
  # read: "water reflection: on (the water of cell 13,9 on screen)", then, ~1 s after the turn,
  # "off (no water on screen for 1 s)". The 1 s is the texture's hysteresis; the *render* stops
  # the frame the water leaves (patched), which shows as a wall-time step in the cycle A/B, not
  # as a log line.
```

Read for run 2/3: the `frame time:` windows per cycle set (the first 0.5 s after a switch is
dropped, `graphics.rs:498-502`), `present mode … Immediate`, the `frame pace:` CPU, and the
`shadow casters per cascade:` line — with water on screen it prints **one entry per view**,
named: `Sun for <main view>: [...]` **and** `Sun for Reflection camera: [...]`
(`graphics.rs:528-540`, the camera's `Name`, `reflection.rs:124`). That line is the proof of the
doubled cascades and the count of what they draw.

Acceptance for the patch: on the same scene, `vanilla − no-water-mirror` must be **smaller on
the patched binary** by the amounts in §5; and at the Strip fountain case (run 1) both builds
must print nothing.

### 6.3 Screenshot acceptance (the part that decides "looks wrong where the player is looking")

The pinned clock makes the frame deterministic (`--screenshot-delay` counts *virtual* seconds,
`main.rs:1405-1413` + `screenshot_and_exit`'s `Res<Time>`), so the same pose must come out
pixel-identical where the patch claims no visual change.

```
SHOT=before.png   # then after.png with the patched binary
NVF_TEST_RUN_UNFOCUSED=1 NVF_FIXED_FRAME_TIME_MS=8.33 $EXE --data "$DATA" --explore \
  --pos=56992,37536,2745 --heading 90 --pitch -10 --hour 12 --weather NVWastelandClear \
  --graphics vanilla --sun-shadows --msaa 4 --size 1280x800 \
  --screenshot $SHOT --screenshot-delay 6
compare -metric AE before.png after.png null:      # expect 0
```

1. **Boulder Beach shore** (water within 8,000 units): `AE = 0` — nothing inside the range
   changes; the reflection, the half-rate reuse and the texture cap are all no-ops for a static
   still. Any non-zero count is a bug, not a trade.
2. **The Strip fountain** (`--world TheStripWorldNew --pos=1176,-700,1080 --heading 0
   --pitch -8`): `AE = 0` — the mirror never ran and the fountain shows no reflection. This is
   the check that the brief's premise is really dead.
3. **Distant water**, where 4.b *should* change the picture. Two ways to get the same view on
   both sides of the change:
   - `before.png` with the patched binary and `--graphics-only no-water-mirror` must equal
     `after.png` with the patched binary default **in the water region only** — the patch is
     defined to fall back to exactly that look. (Whole-image comparison will also differ in
     nothing else, since the flag only touches water: expect `AE = 0`.)
   - or the HEAD binary vs the patched binary at a vantage where the log of run 2 says "the
     nearest water on screen is N units off, past 8000". Expected difference: the far water's
     reflection loses the far shore and takes the sky's colour; the sun's glint stays.
4. **A 200×120 crop of the water**, at 1:1, of the two natives (3024×1898): the only difference
   allowed is 4.d's softer reflection. Look for stair-stepping on a reflected edge; if it
   shows, `MAX_SIDE = 1512` restores the old size.

### 6.4 Smoke scenarios

The patch keeps the log lines the existing scenarios assert:
`reflection-lake` (`scenarios.toml:308-320`) still prints "on (the water of cell 13,9 on
screen)" and then "off (no water on screen for 1 s)" — the shore is at the camera's feet, so
§4.b does not fire, and the look-away path keeps `KEEP_UNSEEN` for the plane while stopping the
render; `reflection-switched-off` (`:322-334`) still prints nothing "on";
`placed-water-no-reflect` (`:292-306`) is untouched. `python tools/smoke plan` should list those
and the other `reflection-*` scenarios for
`engine/nvforever/src/{reflection,water,shadow_rate}.rs`.

---

## 7. What I could not do, and what is still open

- No build, so `clippy -D warnings` and the unit tests in the patch are unverified. The two
  things I would check first: `same_layout`'s new `skip` set in the shadow test, and
  `quad_distance`'s two cases (both in the patch).
- The mirror's cost is **inference**, not measurement, on this machine — there is no log with a
  `water reflection:` line in it. §6.2 run 2 is the experiment that replaces §2.2.
- 4.b's 8,000-unit range and 4.c's `STRIDE` are engineering choices, not measurements. The
  screenshot pair of §6.3 item 3 is the test for the first; a pan across a shoreline is the
  test for the second.
- Still open, and bigger than anything here if the frame is CPU-bound: the second view's CPU
  cost (`perf-hotpaths.md` §6.1 — `prepare_preprocess_bind_groups` is charged **per view ×
  phase** and is rebuilt every frame). Every gate in this patch removes a whole view; that
  report's Tier-A fix would make the views that remain cheaper.
