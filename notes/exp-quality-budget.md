# Quality budget: what every graphics switch costs on M2 Pro / Metal, and what a preset can buy

Scope: NVForever (Fallout: New Vegas engine, Rust + Bevy 0.20.1), macOS 27.0.1, Apple M2 Pro
(10 cores, integrated GPU, Metal), 1280×800 unless stated, free-camera explorer at the
Goodsprings start, 12:00, NVWastelandClear, vsync off (`--log-frame-times`). Repo read-only;
this report is the only artifact.

Tags used throughout:

- **[D]** documented measurement in the code/docs, with file:line and the hardware it was
  measured on.
- **[L]** measured **on this Mac**, in the run logs under
  `~/Library/Application Support/NVForever/logs/` (logs rotate; timestamps are the durable key).
- **[I]** inference (arithmetic or scaling), never presented as measured.

---

## 0. TL;DR — the answer is uncomfortable

1. **On an idle machine the current code already runs the default 3-cascade vanilla look at
   8.02–8.20 ms at 1280×800** [L, 02:59:09–02:59:54]; the logs do not record the effective
   MSAA (default 4× per `main.rs:371-372`, but it is not printed on the first frame), so R2
   must confirm the AA. The whole `enhanced` bundle measured 8.22 ms [L, 02:55:31]. **8.3 ms
   is therefore not a settings problem at all** unless those runs were already MSAA-off.
2. **The 20.84 ms "default" is contention, not rendering.** The same binary and config went
   `20.82 → 21.01 → 11.91 → 6.46 ms` inside one 20 s run at 02:57:53–02:58:08 [L]. The
   contended/idle ratio is 2.57–3.2×. `perf-hotpaths.md` already warned that 16.6 ms was
   the vsync interval, not a CPU limit (§0.2, §11.1 of that report); its "~15 ms" render-path
   figure was an inference from a vsync-capped window, not an uncapped measurement.
3. **The frame is GPU fill-bound, with no measurable fixed term in the frame-time fit, at
   these resolutions.** (CPU work exists — physics, animation, LOD — but it is hidden under
   the GPU at both sizes; a small enough window would flatten at the CPU floor.)
   Same config at 1280×800 (1.024 Mpx) vs the display's 3024×1898 (5.740 Mpx):

   | shadows | 1.024 Mpx | 5.740 Mpx | fit `T = a·Mpx + b` |
   |---|---|---|---|
   | off | **6.41 ms** [L] | **36.12 ms** [L] | a = 6.30 ms/Mpx, b = −0.04 ms |
   | 8000/3 | **8.12 ms** [L] | **46.59 ms** [L] | a = 8.16 ms/Mpx, b = −0.24 ms |

   Both intercepts are ≈ 0. The pixel slope is the whole frame. Sun shadows add 1.86 ms/Mpx,
   i.e. **1.7–1.9 ms at 1280×800**, not a fixed 4 ms.
4. **What actually pays:** sun shadows (≈1.7 ms) and the anti-aliasing choice (≈1.2 ms for
   MSAA 4× vs FXAA) are the only switches worth more than noise at 1280×800. The entire
   enhanced-effects bundle (AO + bloom + sharpen + shafts + fine shadows + 16× aniso + water
   reflections) measured **+0.0 to +0.2 ms** against vanilla [L, 8.22 vs 8.02–8.20].
5. **A "120" preset exists on paper only if you shrink the loaded-cell ring** (`--radius 1`,
   3×3 cells instead of 5×5). With the full world, the contended floor is ≈9.3–11.6 ms and
   8.3 is missed; on an idle machine the default already meets it.

The rest of this report is the evidence, the table, the benchmark matrix that would settle
the open questions, the three presets, and the arithmetic.

---

## 1. Why the brief's baseline and the logs disagree

The brief's 20.84 ms (and 25.04 ms at 1920×1200, and 16.24 ms interior) were taken while the
machine was loaded. The logs show the same scene swinging by 3× within seconds. Selected
windows, all 1280×800, `graphics: light glow`, 8000/3 cascades, sun at heading 125/elevation 74:

| Time | Config | Frame windows (ms) | Log |
|---|---|---|---|
| 02:54:37–47 | vanilla, 3 cascades | 23.19, 23.48, 23.59 (43 fps) | `…025448-53359.log` |
| 02:57:53–02:58:08 | vanilla, shadows off | 20.82, 21.01, 11.91, **6.46** | `…025742-54694.log` |
| 02:58:15–35 | vanilla, shadows off | 12.29 (load), 6.53, 6.45, **6.41, 6.41** | `…025809-54933.log` |
| 02:59:15–30 | vanilla, 3 cascades | 23.71 (load), **8.20, 8.14, 8.02** | `…025909-55397.log` |
| 02:59:39–54 | vanilla, 3 cascades | 40.71 (load), 11.02, 8.54, **8.11** | `…025933-55638.log` |
| 02:55:16–31 | **enhanced**, 3 cascades | 43.24 (load), 23.62, 11.40, **8.22** | `…025510-53537.log` |
| 02:55:43–53 | vanilla, 3 cascades, **1920×1200** | 27.10, 27.91, 28.55 | `…025532-53757.log` |
| 03:00:08–43 | vanilla, 3 cascades, **3024×1898** | 42.69, 46.56, 46.61, 44.84, 46.96, 46.49 | `…025957-55773.log`, `…030022-56028.log` |
| 03:00:57–03:01:07 | vanilla, shadows off, **3024×1898** | 35.28, 36.21, 36.88 | `…030046-56228.log` |

Two things follow.

- The *steady* numbers are stable to ±0.1 ms within a run, but between runs they move by
  2.5–3.2×. The load is external (the shared build lane, other agents, memory-bandwidth
  contention on a unified-memory GPU), not a warm-up curve: 02:57:53 starts at 20.82 and
  ends at 6.46 with no config change.
- The **"fixed cost 14–15 ms" is an artifact**. The uncapped logs fit `T ≈ 6.3–8.2 ms/Mpx ×
  pixels` with a ≈0 intercept (table in §0.3). At 1280×800 the GPU work is 6.4–8.1 ms; the
  rest of the 20.84 is waiting/sharing. `perf-hotpaths.md` derived its "~15 ms" from
  `1338/1482 × 16.6 ms` in a **vsync-capped** window and then explicitly listed that as
  measurement artifact #1 (§11.1). It is not a floor.

**Consequence for the brief's arithmetic:** a preset can only remove GPU work. If the
machine is contended, the contention multiplies that work (roughly uniformly, because the
contention is memory bandwidth on the integrated GPU — [I]), so a preset that halves GPU
work halves both the work and the contended total. That is the model used in §5.

Caveat that only the benchmark can close: **the logs do not record `--msaa`**; `graphics.rs`
logs "multisampling …" only when the value *changes* (`graphics.rs:872-874`), and on the
first frame `done` is `None`, so the effective AA of every log above is unknown (default is
4×, `main.rs:371-372`). If those quiet runs were actually `--msaa 1`, then MSAA 4× costs
~1–2 ms more and the default is ~9.5–10 ms rather than 8.1. Every benchmark command below
sets `--msaa` explicitly and records it.

Also: **there are no usable GPU pass timers on this machine.** Every log line is
`gpu time: -0.00 ms in all top-level passes` (Metal timestamp queries return nothing usable
here; `frame-rate-audit.md:60-68` says timestamps are "subject to the device"). Pass-level
attribution is therefore impossible; all costs below are frame-time deltas.

---

## 2. The cost table

Expected ms are at **1280×800, M2 Pro**, from the logs where possible; otherwise scaled from
the documented measurement by pixel count (and, where the feature is CPU work, kept as the
document says). "Bound" = what the cost scales with. Every row says which.

Reading the tags precisely: **[L]** means the ms in that row is a direct measurement on this
Mac at 1280×800. **[D]** in the Evidence column means the *shape* of the cost is documented
there, at the cited hardware/resolution; the ms in the 1280×800 column is then my scaling to
this window, i.e. [D] for the mechanism and [I] for the number. **[I]** alone is inference
throughout. The only rows with a direct [L] ms are sun shadows, the enhanced bundle, and the
two resolutions in §3.

### 2.1 Shadows (the only large lever)

| Switch / row / flag | What it does | Expected ms @1280×800 | Bound | Evidence |
|---|---|---|---|---|
| Sun shadows **Off** (`--no-sun-shadows`, row `sun-shadows`=Off) | No sun shadow views at all | **−1.7** vs 8000/3 (8.12 → 6.41) | pixel slope 1.86 ms/Mpx + per-view CPU | [L] 02:59:09 vs 02:58:15; [D] `graphics-enhanced.md:724-731` (off 7.3–7.9 vs 8000/3 13.7–15.2 on RTX 4070 at 1280×800) |
| **Performance** (`--sun-shadows=performance`, row `sun-shadows`=Performance) | 2 cascades, maps every other frame, far trees don't cast, no arms shade light | **−0.8 to −1.0** vs Quality | 1 fewer view + half the map draws | [I] half of the measured 1.7; [D] whole mode 6.41→5.67 ms at 1440p, `graphics-enhanced.md:986-1009`; schedule `shadow_rate.rs:175-181`; 2 cascades set in `main.rs:1195-1198` |
| 3 → 2 cascades alone | Removes one shadow view | **−0.8 to −1.0** | per view | [D] "about 2 ms" at 1440p, `graphics-enhanced.md:840`; [I] at 800p |
| 3 → 1 cascade | Removes two views | **−1.3 to −1.5** | per view | [D] 1 cascade 14.3 vs 3 cascades 16.8 render thread, `graphics-enhanced.md:801-809` |
| `--shadow-distance` (row `shadow-distance`, a 10–100 % slider) | Cascade far bounds; first cascade is `distance/12` = 667 at 8000 | **−0.1 to −0.3** halving | shadow-map coverage/area | [D] 6.16 vs 6.23–6.40 ms at 1440p, `graphics-enhanced.md:966-975`; bounds `sky.rs:1607-1615` |
| `--shadow-thin` 0.04 (row: none) | Beyond 1000 units, small references cast nothing | **−1 to −2 at 1440p, −0.3 to −0.6 here** | number of casters, *not* views | [D] 2140 meshes thinned, render thread 16.2→14.4 ms, and "does not pay", `graphics-enhanced.md:811-826`, `shadow_thin.rs:5-8` |
| Shadow filter **Fast/Smooth/Temporal** (row `shadow-filter`; `--graphics-only shadow-filter-hardware` / `shadow-filter-temporal`) | Gaussian 9-tap vs hardware 2×2 vs temporal | **−0.1** (Fast vs Smooth) | per-fragment sampling | [D] within noise, `graphics-enhanced.md:765-773`, `graphics-enhanced.md:971-972` (6.20 vs 6.23–6.40) |
| Shadow map 2048² (constant `SHADOW_MAP`, no row) | All directional maps' side | 4096² would add **+0.65** at Goodsprings, **+2.1** at Novac | texels/bandwidth | [D] `graphics.rs:323-327`; removed in #1367, `graphics-enhanced.md:158-163` |
| Moon shadows (automatic below horizon) | 3000 units, 1 cascade | **≈2.5 ms on the Strip at 22:00** with 4096²; much less now | per view + coverage | [D] `graphics.rs:607-611`, `graphics-enhanced.md:180-181` |

**Important:** `--sun-shadows` is not on by default in explorer mode. `main.rs:1194`:
`shadows = (sun_shadows.is_some() || (play && !no_sun_shadows)) && shadow_distance > 0`.
A bench that omits both runs with **shadows off** and will look 1.7 ms cheaper than "default".
The brief's default assumes `--sun-shadows` (8000/3).

### 2.2 Anti-aliasing (the second real lever)

| Choice (flag / row `anti-aliasing`) | What it does | Expected ms @1280×800 | Bound | Evidence |
|---|---|---|---|---|
| MSAA 2× (`--msaa 2`) | 2 samples | **+0.4** vs off | pixels × samples | [D] +0.8 at 1080p, `graphics-enhanced.md:229-240` |
| MSAA 4× (`--msaa 4`, the default) | 4 samples | **+0.7** vs off; **~1.2** vs FXAA | pixels × samples + depth resolve | [D] +1.3 at 1080p; Goodsprings 1440p 4× = 131–134 fps vs none 161, FXAA 158, `frame-rate-audit.md:952-954` |
| MSAA 8× (`--msaa 8`) | 8 samples | **+1.2** vs off | pixels × samples | [D] +2.3 at 1080p, `graphics-enhanced.md:240` |
| **FXAA** (`--graphics-only fxaa`) | One full-screen pass; forces MSAA off | **−1.1 to −1.3** vs MSAA 4× | screen pixels | [D] pass 0.04 ms GPU, `graphics-enhanced.md:765-773` |
| **SMAA** (`--graphics-only smaa`) | Bevy SMAA, 3 passes | **−1.0** vs MSAA 4× | screen pixels | [D] 0.08–0.11 ms GPU, same table |
| **TAA** (`--graphics-only taa`) | Our depth+camera TAA; forces MSAA off; jitter + mip bias | **−1.0** vs MSAA 4× | screen pixels | [D] pass 0.04–0.05 ms, `graphics-enhanced.md:282-283`, `670-679` |

MSAA is the one thing that makes the *whole* frame cost scale with sample count (opaque,
transparent, prepass, resolves). On a tile GPU it is also the cause of the depth copy that AO
and water read ([D] 0.23 ms at 1440p, `frame-rate-audit.md:1029-1031`).

### 2.3 Enhanced effects (all cheap at 1280×800 — measured)

The whole bundle measured **+0.0 to +0.2 ms**: `enhanced` 8.22 ms vs vanilla 8.02–8.20 ms
[L, 02:55:31 vs 02:59:15–30]. The per-row numbers below are the documented costs on other
GPUs, scaled; treat them as upper bounds.

| Switch / row / flag | What it does | Expected ms @1280×800 | Bound | Evidence |
|---|---|---|---|---|
| Ambient occlusion (row `ambient-occlusion`; `--graphics-only ambient-occlusion`) | Half-res 12-sample depth AO + 4×4 blur, after tonemapping | **0.1–0.4** (0.6 at 1440p) | half-res pixels; 0.3 of it reads MSAA depth | [D] `ssao.rs:8-13`, `frame-rate-audit.md:1029-1031` |
| Longer sun shadows (row `fine-shadows`; enhanced) | Reach ×1.5: 8000 → 12,000; first cascade unchanged | **0.1–0.3** | shadow-map coverage (same view count) | [D] 0.2–0.3 at Novac, `graphics-enhanced.md:45`; `graphics.rs:329`, `859-868` |
| Bloom (row `bloom`; enhanced) | Second, custom quarter-res LDR bloom | **0.1–0.3** | quarter-res pixels | [D] estimate 0.5, `graphics-enhanced.md:47`; measured 0.03–0.05 at 720p, `:677` |
| Light glow / HDR (row `glow`; **on in vanilla**) | HDR main view + Bevy bloom NATURAL, strength from image space | **0.6–0.9** | full-res HDR + mip chain | [D] 0.9 ms at 1440p (half outside timers), `frame-rate-audit.md:790-791` |
| Eye adaptation (row `eye-adaptation`; on in vanilla) | Auto-exposure from the HDR view | **0.02–0.05** | low-res histogram/compute | [I] |
| Neon glow / bright pass (row `neon-glow`; on in vanilla) | Extra glow where Bright Scale > 2 (the Strip at night) | **0 at noon; 0.05–0.1 at night** | quarter-res, only when it runs | [D] `post.rs:120-150`, pass returns early (`post.rs:453`) |
| Sharpening (row `sharpen`; enhanced) | Contrast-adaptive full-screen pass | **0.05–0.1** | screen pixels | [D] 0.03–0.05 at 720p, `graphics-enhanced.md:677` |
| Anisotropic 16× (row `anisotropic`; enhanced) | Texture sampling; new loads only | **0.0–0.05** | texture fetches | [D] "nearly free", `graphics-enhanced.md:51` |
| Sun shafts (row `light-shafts`; enhanced) | Four quarter-size passes towards the sun; none indoors/down | **0.0–0.1** | quarter-res, only with sun on screen | [D] 0.02–0.09, `graphics-enhanced.md:675`; `shafts.rs:17` |
| Screen-space water reflections (row `water-reflections`; enhanced) | SSR in the water shader where the mirror camera doesn't reach | **0 at Goodsprings; 0.1–0.5 at water** | water pixels | [I] |
| Terrain height blending (row `terrain-height-blend`; off in both presets) | Depth-based layer blend | **0.1–0.15** (0.28–0.31 at 1440p) | ground pixels × layers | [D] `graphics-enhanced.md:603-606` |
| Terrain anti-tiling (row `terrain-anti-tiling`; off in both) | 3 offset reads per texture + lattice blend | **0.05–0.1** (0.12–0.13 at 1440p) | ground pixels | [D] same table; Triangle2 variant cost 1.2 ms and was dropped |

### 2.4 Scene / draw-distance levers (not "effects", but the real floor)

| Lever | What it does | Expected ms @1280×800 | Bound | Evidence |
|---|---|---|---|---|
| **Water mirror** (row `water-mirror`; **on in vanilla**; `--graphics-only no-water-mirror`) | Second camera renders the scene again **and gets its own sun cascades** | **0 with no water in view; +4 to +8 with water** | second full view + shadow views | [D] Primm 19.5 vs 12.5 ms (+7, 1080p, fine shadows, 8× MSAA), `reflection.rs:9-18`; Hoover 0.5 ms when CPU-bound, `reflection.rs:25-34`; doubles shadow passes, `graphics-enhanced.md:752-755` |
| Grass on/off (`--no-grass`; rows `grass`, `grass-distance`) | 73k plants over 213 cells, merged per quadrant; fill + vertex | **0.5–0.9** | fill pixels + geometry; generation is CPU burst | [D] 42.5 vs 44.2 fps on GTX 1050 (1280×720), `docs/spec-notes/grass.md:200-202`; 64 ms build for 213 cells |
| `--grass-min-size` / `--grass-density` / `--grass-distance` | Sparse / nearer grass | proportional: doubling min-size ≈ 44 % fewer plants → **−0.25 to −0.4** | fill + geometry | [I] from the formula in `grass.md` §4; flags `main.rs:376-393` |
| Distant LOD (`--no-lod`, `--lod-distance`, `--lod-near-distance`, `--lod-split`) | Terrain chunks and object blocks out to 125k, trees … | **0.3–0.5** | draw count (fixed) + raster pixels | [D] 9.2 → 8.7 ms at 1440p (profile build), `frame-rate-audit.md:866-867` |
| Distant tree billboards (`--tree-distance`, default 40,000) | One alpha-tested card per distant TREE | **0.1–0.3** | draw count + alpha fill | [I]; `treelod.rs:11-18` |
| `object-distance` / `actor-distance` / `item-distance` (rows; parts of loaded-cell reach) | Visibility range per class; full reach is 3 cells × 4096 × √2 = 17,376 units at radius 2 | **up to several ms at 50 %** (fewer draws, less shadow casting) | draw count + fill | [I]; `draw_distance.rs:6-28`, `116-118`, `sky.rs`/`draw_distance.rs:247-265` |
| Loaded-cell ring `--radius` (default 2 = 5×5 cells) | radius 1 = 3×3, 9 vs 25 cells | **−1.0 to −1.5** (our model) | every per-object/per-view cost | [I]; `main.rs:260-263`, `world.rs` streaming |
| Actors (`--no-actors`) | No NPCs/creatures: no animation, skins, draws | **−1.2 to −1.5** | CPU animation + draw | [D] `locomotion::drive` 1.38 ms + `BlendPlayer` 1.53 ms at Goodsprings, `perf-hotpaths.md:245-249` |
| Particles | Live systems rebuild their mesh each frame | **0.1–0.3**; unseen ones already culled | simulation + geometry | [I]; `frame-rate-audit.md:614-661` |
| Decals | Drawn on surfaces | **<0.1** | screen pixels | [I] |
| Sky / clouds / stars | The game's sky meshes | **0.1–0.3** | fill + draws | [I] |

**Not available on this machine:** FSR 3.1 and DLSS. FSR needs Vulkan native SPIR-V and
storage-texture formats (`fsr.rs:145-151`; every log says "FSR 3.1 unavailable … using native
rendering"); DLSS needs Windows + NVIDIA (`upscaler.rs`, `dlss/`). There is **no internal
render-scale setting** either — `--size` is the only resolution lever (`main.rs:1504`).
So the usual escape hatch (render at 0.7× and upscale) does not exist on macOS/Metal here.

---

## 3. Pixel-bound vs fixed — measured, not assumed

The two-resolution natural experiment settles it:

```
1280×800   (1.024 Mpx):  shadows off 6.41   shadows on 8.12
3024×1898  (5.740 Mpx):  shadows off 36.12  shadows on 46.59
```

- Frame slope: **6.30 ms/Mpx** off, **8.16 ms/Mpx** on; intercept ≈ **0**.
- Shadow slope: **1.86 ms/Mpx**; at 1.024 Mpx that is 1.90 ms (measured 1.71; the difference
  is a few percent of noise/non-linearity).
- Pixel ratio 5.60, frame ratio 5.64 (off) and 5.74 (on). Cost is proportional to pixels.
- A zero intercept means the CPU-side work is hidden under the GPU at both sizes, not that
  there is none: `perf-hotpaths.md` measures animation ~1.5 ms and the ECS/visibility sweep
  a few ms of CPU, all overlapped with the 6–46 ms of GPU work. At a window small enough for
  the GPU to fall below the CPU, the curve would flatten; 1280×800 is not that window.

Classification that follows:

| Class | Features | Why |
|---|---|---|
| **Pixel-bound (scales with window area)** | MSAA (samples × pixels), FXAA/SMAA/TAA, AO (half-res), bloom, glow/HDR, bright pass, sharpen, sun shafts (quarter-res), SSR, terrain layers/height-blend/anti-tiling, grass fill, tree/leaf alpha fill, water surface, sun-shadow **sampling** (9-tap Gaussian per fragment) | Fragment work × pixels |
| **Fixed / draw-count-bound (does not scale with window)** | Sun-shadow **views** (culling, batching, encoders), shadow-map raster (2048² fixed), LOD updates, animations, particles simulation, decals, sky meshes, per-object draw setup, physics | CPU/per-view/per-draw, independent of window |
| **Mixed** | Grass (vertex fixed + fill pixel), trees (draw fixed + alpha fill pixel), terrain (geometry fixed + fill pixel), distant LOD (draw fixed + raster pixel) | Both terms |

At **1280×800** the fixed term is below the noise (<0.5 ms in the fit), because the GPU is the
limiter. At **3024×1898** it is still ≈0 in the fit, which means the CPU does not become the
limiter even at native resolution. That is why quality switches that only remove draw calls
(LOD, trees, decals) pay little here, and switches that remove fragments (shadows, MSAA, glow)
pay in proportion to the window.

This also explains the documented Windows result that "sun shadows cost the CPU, one pass per
cascade" (`graphics-enhanced.md:720-722`): that was measured **before bindless NIF materials**
(§5.6 of the same doc, where shadows fell 16.5→6.4 ms). On this tree bindless is *disabled on
Apple* (`dlss/mod.rs:1032-1046`: `TEXTURE_BINDING_ARRAY | BUFFER_BINDING_ARRAY` removed to
avoid wgpu's `validate_binding_arrays` rejection of a bindless array + uniform buffer in the
same group). Per-view CPU plumbing is therefore still high in principle, but at 1280×800 it is
hidden under the GPU work; the measured shadow delta is per-fragment.

---

## 4. Benchmark matrix

### 4.1 Ground rules

- **Clean home.** Stored `NVForever.ini` `[Settings]` overrides `--size`, `--msaa`,
  `--no-sun-shadows`, `--graphics` (`frame-rate-audit.md:159-174`). bench.sh presumably
  provides a clean `NVFOREVER_HOME`; if not, point it at a home with `plugins.txt` and no
  `[Settings]`.
- **Explicit everything.** The log does not print the effective MSAA on the first frame
  (`graphics.rs:872-874`), so always pass `--msaa N` and record the command line externally.
- **Silence.** `--no-sound` removes the first-play decode spikes (9–15 ms in slow frames,
  `frame-rate-audit.md:391-393`). `--no-music` too.
- **Pin the scene.** `--cell Goodsprings --hour 12 --weather NVWastelandClear`, explorer
  (`--explore`). The 20.84 baseline's pose is not recorded; the default cell-centre start
  is what the 02:50–03:00 logs used (sun heading 125°, elevation 74°).
- **No vsync.** `--log-frame-times N` selects `AutoNoVsync` and cap 0 (`main.rs:1508-1509`,
  `1526`). `NVF_TEST_RUN_UNFOCUSED=1` is set by bench.sh.
- **Discard the warm-up.** Logs show 5–15 s of pollution (load, pipeline compilation,
  contention clearing): 02:57:53 ran 20.82 → 21.01 → 11.91 → 6.46. With `--log-frame-times 4`
  and an 18 s run there are windows at 0–4, 4–8, 8–12, 12–16 s; **use the 8–12 and 12–16
  windows, not the first two.** (The brief's "last two 5 s windows" of an 18 s run often
  includes the polluted 5–10 s window; that is how 20.84 was born.)
- **Run order.** Between-run drift is 2.5–3.2×, so a linear A/B/A/B is not enough. Run the
  10 below in the given order, then **repeat the whole list in reverse** if the machine is
  shared. Better still, start with the cycle screen (R0) and use the single runs only to
  confirm the survivors.

### 4.2 The 10 runs (18 s each)

Assumption: `bench.sh` forwards its arguments to the release binary and sets
`NVF_TEST_RUN_UNFOCUSED=1` (the game logs that aid; if bench.sh instead takes a scenario name,
use its pass-through form — the game argument list is what matters). Unabridged lines are in
Appendix A.

Common prefix, written out in every command so they are copy-pasteable:

```
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear \
  --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4
```

| # | Isolates | Command (prefix above, then:) |
|---|---|---|
| **1** | baseline: vanilla, 3 cascades, MSAA 4× | `--graphics vanilla --sun-shadows --msaa 4` |
| **2** | MSAA 4× → off | `--graphics vanilla --sun-shadows --msaa 1` |
| **3** | sun shadows off | `--graphics vanilla --no-sun-shadows --msaa 4` |
| **4** | sun shadows Performance | `--graphics vanilla --sun-shadows=performance --msaa 4` |
| **5** | the HDR/glow chain off | `--graphics-only no-glow,no-eye-adaptation,no-neon-glow --sun-shadows --msaa 4` |
| **6** | the enhanced bundle (no AA/shadow mode change) | `--graphics-only ambient-occlusion,fine-shadows,bloom,sharpen,anisotropic,light-shafts,water-reflections --sun-shadows --msaa 4` |
| **7** | grass off | `--graphics vanilla --sun-shadows --msaa 4 --no-grass` |
| **8** | candidate **performance**: shadows off, FXAA, no glow/effects, no grass/LOD | `--graphics-only fxaa,no-glow,no-eye-adaptation,no-neon-glow,no-water-mirror --no-sun-shadows --no-grass --no-lod` |
| **9** | candidate **120**: as 8, plus MSAA off and 3×3 cells | `--graphics-only no-glow,no-eye-adaptation,no-neon-glow,no-water-mirror --no-sun-shadows --no-grass --no-lod --radius 1 --msaa 1` |
| **10** | baseline again (drift check) | same as 1 |

Why this order: run 1 is the calibration; 2–7 are one change each against it; 8–9 are the
combinations; 10 measures the drift over the ~4 minutes. If `|run10 − run1| > 1 ms`, the
machine moved and **only the cycle screen (R0) is trustworthy** for that session.

### 4.3 The screen run (the one to run first if time is short)

`--graphics-cycle` changes the graphics and shadow settings **inside one run**, which is the
only way to beat between-run drift. It cannot change MSAA or the shadow filter, so AA stays a
separate pair of runs.

```
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear \
  --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 2 \
  --sun-shadows --msaa 4 \
  --graphics-cycle "vanilla;ambient-occlusion;bloom,sharpen;light-shafts;fine-shadows;no-glow,no-eye-adaptation,no-neon-glow;vanilla,cascades=2;vanilla,no-sun-shadows"
```

Each set gets 2 s (the first 0.5 s after a switch is excluded, `graphics.rs:390-395`); with 8
sets that is 16 s plus load. Read the log lines by the `graphics:` text they print, not by
position (`graphics.rs:504`). The first set overlaps the load and is meaningless; the other
seven give one-change-at-a-time costs in one run. Add `shadow-distance=4000` or
`shadow-thin=0.04` as extra sets if those are candidates.

### 4.4 What to read off

For each run take the **8–12 s and 12–16 s windows** (the last two logged with
`--log-frame-times 4`), check `sun shadows`, `shadow casters per cascade` and
`graphics:` in the same block. A run is only comparable to another if those strings match
except for the intended change. Record:

- mean ms (the headline),
- slowest ms (a hitch that is not a feature cost),
- `shadow casters per cascade` (tells you whether the scene changed; Goodsprings 3-cascade
  is `[17, 162, 920]`, performance is `[17, 874]` [L]),
- the exact command line (the log does not keep it).

---

## 5. Three presets

All are **play** flag lists (no bench-only `--run-seconds`/`--log-frame-times`). Under
`--explore`/`--screenshot` add `--sun-shadows` where the preset keeps shadows; under `--play`
shadows are on by default.

The arithmetic uses a **quiet-equivalent budget**: measured work at 1280×800 from §3, then a
contended multiplier. The multiplier is calibrated by the brief's own baseline:
`20.84 / 8.12 = 2.57×` [I]. The observed worst is `20.82 / 6.46 = 3.22×` [L]. Both columns
are shown; a preset "fits" only if it is under the target in the regime you actually run in.

### 5.1 "Quality" — keep the enhanced look, fit ~16 ms

```
--graphics-only fxaa,ambient-occlusion,fine-shadows,bloom,sharpen,anisotropic,light-shafts,water-reflections
--sun-shadows=performance
```

Keeps: ambient occlusion, longer shadows, bloom, sharpening, 16× aniso, sun shafts, water
reflections, 2-cascade sun shadows. Changes only: MSAA 4× → FXAA, Quality → Performance
shadows. The glow/HDR chain (on in vanilla) stays, because it is part of the look and only
~0.6–0.9 ms.

| Step | ms (quiet-equiv) |
|---|---|
| measured default 3 cascades + MSAA 4× | 8.12 |
| enhanced bundle (AO + fine shadows + bloom + sharpen + aniso + shafts + water refl.) | +0.1 (measured 8.02–8.20 → 8.22) |
| Quality → Performance shadows | −0.9 |
| MSAA 4× → FXAA | −1.2 |
| **total** | **6.1** |

Predicted: **15.7 ms at 2.57× contention** (fits 16), 19.6 ms at 3.22× (misses), 6.1 ms idle.
This is the best quality-per-ms preset: it is the full enhanced look with only the two
expensive choices changed.

### 5.2 "Performance" — fit ~11 ms

```
--graphics-only fxaa,no-glow,no-eye-adaptation,no-neon-glow,no-water-mirror
--no-sun-shadows --no-grass --no-lod
```

Drops: sun shadows, the HDR/glow chain, AO/bloom/sharpen/shafts, grass, distant LOD, the
water mirror. Keeps: FXAA, full 5×5 loaded cells, actors, near trees, terrain, water surface.

| Step | ms (quiet-equiv) |
|---|---|
| from §5.1 | 6.1 |
| shadows off | −0.9 |
| glow chain off | −0.6 |
| AO/bloom/sharpen/shafts off | −0.2 |
| grass off | −0.5 |
| LOD off | −0.3 |
| **total** | **3.6** |

Predicted: **9.3 ms at 2.57×** (fits 11), 11.6 ms at 3.22× (marginal/misses), 3.6 ms idle.
If the machine is at the observed worst, add `--radius 1` (−1.0 quiet-equiv) to make it 8.4 ms
at 3.22×.

### 5.3 "120" — fit 8.3 ms

```
--graphics-only no-glow,no-eye-adaptation,no-neon-glow,no-water-mirror
--no-sun-shadows --no-grass --no-lod --radius 1 --msaa 1
```

Drops everything above, plus MSAA (no AA at all), and shrinks the loaded-cell ring from 5×5 to
3×3 cells. **The radius is the load-bearing part**: without it this preset is 9.0 ms at 2.57×
and misses 8.3; with it:

| Step | ms (quiet-equiv) |
|---|---|
| from §5.2 | 3.6 |
| FXAA → MSAA off | −0.1 |
| `--radius 1` | −1.0 |
| **total** | **2.5** |

Predicted: **6.5 ms at 2.57×**, **8.1 ms at 3.22×**, 2.5 ms idle. It fits 8.3 at both
contention levels **on paper**, but it is the least attractive preset: no shadows, no AA, no
glow, no grass, no distant LOD, and a smaller streaming ring. Without `--radius 1` the honest
prediction is 9.0–11.5 ms under contention and it does **not** fit.

Alternative route to 8.3 with the full ring: `--no-actors` instead of `--radius 1`
(−1.2 to −1.5 quiet-equiv). That empties the world; not recommended as a "preset".

---

## 6. Costs that are absurd relative to their visual value

Ranked by cost ÷ visible benefit on this machine.

1. **Light glow (HDR + Bevy bloom) in daylight — on in vanilla.** `graphics.rs:783-786`
   inserts `Hdr` plus Bevy's `Bloom` (NATURAL) and `ImageSpaceGlow`; `post.rs:74-76` builds
   the glow from the image space. The whole HDR target and the bloom mip pyramid run every
   frame, but the bright pass only lets through pixels above 7.0 linear (`post.rs:111`), which
   at Goodsprings noon is essentially nothing. Documented cost ~0.9 ms at 1440p
   (`frame-rate-audit.md:790-791`), half of it outside the pass timers. At 1280×800 [I]
   ~0.6–0.9 ms for a halo visible only at night/neon. **Turning `glow` off is the cheapest
   large win in the vanilla look, and it costs nothing visually at noon.**
2. **Bloom is done twice when `enhanced` is on.** `glow` already runs Bevy bloom on the HDR
   view; `bloom` adds NVForever's own quarter-res LDR bloom on tonemapped pixels
   (`graphics.rs:773-777`, `post.rs:10-20`). Two prefilter/blur chains, two sets of passes,
   for overlapping glare. The module notes say this is deliberate ("Bloom, when on, adds its
   pass to it"), but it is literally the same visual effect paid for twice. One bloom chain
   would be enough.
3. **The third sun cascade is a whole extra view for the least visible shadows.** Quality
   draws the nearest cascade every frame, the middle every other, the farthest every fourth
   (`shadow_rate.rs:175-181`); the far cascade spans ~2,300–8,000 units and held 920 of the
   1,099 casters at Goodsprings [L, `[17, 162, 920]`], while its shadows are the coarsest and
   cover the least screen area. Each cascade is a full set of cull/batch/encoder work plus a
   2048² map; the third adds ~2 ms on desktop (`graphics-enhanced.md:840`). **Going to two
   cascades is the best shadow trade: it removes a whole view, not just pixels.**
4. **The water mirror renders the scene twice and doubles the shadow cascades.** `reflection.rs:9-18`:
   a mirrored camera draws the whole scene above the plane, and because Bevy gives every
   active camera its own sun cascades, the shadow cost doubles too. Documented +7 ms at Primm
   (19.5 vs 12.5, 1080p, 8× MSAA) — a 56 % frame increase for a reflection that covers part
   of the screen, and which is not even used for water at another height (that is SSR).
   `no-water-mirror` is free at Goodsprings and the single biggest win at Lake Mead/Primm.
5. **Tuning shadow casters (`--shadow-thin`) does not pay.** `shadow_thin.rs:5-8` and
   `graphics-enhanced.md:811-826`: halving the far cascade's casters (2,140 → 1,030 meshes)
   saved 1–2 ms of 6.5 at 1440p and visibly dropped shadows. The cost is per view/batch set,
   not per caster, because a shadow draw that writes only depth still needs each material's
   textures. Remove a *view* (cascade), not casters.
6. **MSAA 4× as the default.** `main.rs:371-372`. On this GPU it is ~1.2 ms more than FXAA,
   whose pass costs 0.04 ms (`graphics-enhanced.md:765-773`), for edges that are close at
   1280×800. It also forces the depth resolve that AO and water read. The default should be
   FXAA or SMAA on integrated GPUs.
7. **`--sun-shadows=performance` bundled four changes and inverted once.** The mode combines
   held maps every other frame, 2 cascades, no arms shade light, and no far tree shadows
   (`shadow_rate.rs:7-29`). One run on this Mac measured **21.19–21.22 ms in Performance vs
   8.02–8.20 ms in Quality** [L, 02:50:56 log], i.e. 2.5× *slower*. That contradicts the
   design and every desktop measurement; either it was contention (the same run's
   `gpu time` was unusable) or the held-map path (`HoldDirectionalShadowMaps`, a patched
   bevy_pbr) is pathological on Metal. **Do not trust Performance mode until R4 is run;
   if it repeats, use "2 cascades by another route" or shadows off.**
8. **Fine shadows (`fine-shadows`) extend the far cascade 1.5× for ~0.2–0.3 ms.** Reach
   8,000 → 12,000 units: 2.25× the far cascade's area, first cascade unchanged
   (`graphics.rs:329`, `859-868`). Cheap on desktop, near-free here (inside the bundle's
   +0.2 ms), but the visual gain is shadows on objects 114→171 m away. Low value, low cost —
   fine to keep in Quality, pointless in Performance.
9. **Terrain layers are full blended copies of the ground, lit in full.** 0.56 ms at 1440p
   (`frame-rate-audit.md:1026-1028`). Already mitigated by folding six layers into the base
   (`terrain.rs`, `graphics-enhanced.md:940-950`), but it is still the largest non-shadow
   ground cost and is not a user switch.
10. **No upscaler on Metal.** FSR 3.1 needs Vulkan SPIR-V and storage-texture formats
    (`fsr.rs:145-151`), DLSS needs Windows/NVIDIA; there is no internal render-scale. The
    cheapest possible lever — render at 0.7× and reconstruct — is unavailable. On this
    machine the only resolution lever is a smaller window (`--size`), which also shrinks the
    UI.

Honourable mention, not an absurdity but a cost multiplier: **bindless is disabled on Apple**
(`dlss/mod.rs:1032-1046`) to avoid wgpu's binding-array + uniform-buffer validation failure.
The Windows docs' post-bindless shadow numbers (16.5 → 6.4 ms, `graphics-enhanced.md:854-877`)
therefore do not apply here; every material is its own batch set in every shadow view and the
main view. It does not show up as a large *measured* delta at 1280×800 because the GPU hides
it, but it is why per-view work is expensive in principle.

---

## 7. The honest answer: is 8.3 ms reachable at 1280×800?

**Yes on an idle machine, without any preset; no under the 20.84 ms baseline unless the world
is shrunk.**

### 7.1 Under the brief's calibration (20.84 ms)

The 20.84 is not render work. The same config measured 8.02–8.20 ms at 02:59, and the
contention clears within a run (20.82 → 6.46 at 02:57–02:58). Subtract the measured quiet
work from the contended total:

```
contended baseline (brief)                       20.84 ms
quiet work of the same config (§3)                8.12 ms
contention / wait                                12.72 ms   <- not removable by settings
```

The removable quiet work is only 8.12 ms total, and the parts a preset can remove are:

```
sun shadows (3 -> off)                            1.71   [L]
MSAA 4x -> FXAA                                   1.20   [D/I]
glow chain off                                    0.60   [D/I]
AO + bloom + sharpen + shafts off                 0.20   [L, bundle +0.2]
grass off                                         0.50   [D/I]
distant LOD off                                   0.30   [D/I]
--------------------------------------------------------
everything above removed                          4.51 ms
quiet work left (GPU floor, full ring)            3.61 ms
```

At the brief's 2.57× contention, that floor is **9.3 ms**, and with the full 5×5 ring and
actors it cannot go below it. So **8.3 ms is missed by ~1.0 ms** under contention even with
every quality switch off. The only ways under it:

| Lever | quiet-equivalent saving | 2.57× result |
|---|---|---|
| `--radius 1` (3×3 cells) | −1.0 [I] | **6.7 ms** |
| `--no-actors` | −1.2 to −1.5 [D/I] | 5.8–6.2 ms |
| `--size 1024x640` (0.655 Mpx) | −1.2 [I from 6.3 ms/Mpx] | 6.2 ms |

At the observed worst contention (3.22×), the floor is 11.6 ms; the same levers reach
**7.3–8.4 ms**, so 8.3 is reachable there only with the truncated ring (`--radius 1` is
marginal at 8.4, `--no-actors` or a smaller window fits). **With the full 5×5 ring and
actors, 8.3 is impossible in the contended regime** — the floor is 11.6 ms.

### 7.2 Under the idle measurement (what the code actually costs)

```
default, 3 cascades, MSAA 4x                     8.02-8.20 ms   [L]
enhanced look, 3 cascades                        8.22 ms        [L]
sun shadows off                                  6.41 ms        [L]
```

The default **already sits at 8.1 ms**, i.e. 123 fps and inside the 8.3 ms (120 Hz) budget,
with 0.1–0.3 ms to spare. Turning sun shadows off gives a 1.9 ms margin (156 fps). MSAA off
would give more (probably 1–2 ms; R2 measures it). **No quality switch is needed to reach
8.3 on an idle machine; the default reaches it.** The entire "14–15 ms fixed cost" premise is
the contended regime, and the contention is external.

### 7.3 Why this is not a contradiction of the docs

The docs' shadow costs (4 ms for any shadows, +2 ms for the third cascade) were measured on
RTX 4070/Vulkan at 1280×800/1440p with the pre-bindless renderer
(`graphics-enhanced.md:801-809`) and with the arms' shade light (a 4th shadow view; explorer
mode has no arms, so only 3 views here). The docs' "CPU, per view" conclusion is right about
the *mechanism*; on this Mac at 1280×800 the GPU's per-fragment shadow sampling is the larger
term (1.86 ms/Mpx), so the measured delta is 1.7 ms, not 4. Both are consistent: at 3024×1898
the same shadows cost 10.5 ms (46.59 − 36.12), exactly the pixel-scaled prediction.

The one number that would overturn §7.2 is R2: if the quiet logs were `--msaa 1`, the default
is ~9.5–10 ms and needs FXAA/off to reach 8.3. **Run R1 and R2 first.**

---

## 8. Open questions the matrix closes (and what I could not test)

1. **Was the quiet default MSAA 4×?** The logs do not say. R1 vs R2 (both explicit) settles it.
2. **Is Performance shadow mode broken on Metal?** One sample says 21.2 ms vs 8.1 ms Quality.
   R4 repeats it; if it repeats, the mode must not go in a preset.
3. **How much is the glow chain here?** R5 (no-glow) vs R1. Docs say 0.9 ms at 1440p; the
   daylight visual value is nil, so this is likely the best "free" win.
4. **Does the enhanced bundle really cost only 0.2 ms at 1280×800?** R6 vs R1. One [L] sample
   says yes; if it repeats, all the AO/bloom/shafts tuning in the docs is irrelevant at this
   resolution and should be skipped.
5. **Grass and LOD:** R7/R8. The docs' 0.5–0.9 ms figures are from 720p/GTX 1050 and 1440p
   profile builds; this GPU may differ.
6. **Where is the contention coming from?** Not answerable from the game logs; the fix is
   operational (no builds/runs on the machine during measurement), not a setting. The
   `--log-frame-times` + `NVF_TEST_RUN_UNFOCUSED` path is correct; the variance is external.

What I did not do, by the hard rules: no build, no launch, no tracked-file change. All [L]
numbers are read from logs the parent session produced; all code citations are read-only.

---

## Appendix A — the 10 commands, unabridged

Run them in order; repeat the list in reverse if the machine is shared. Each is one launch,
18 s, 1280×800, no vsync, no sound, pinned weather and hour.

```
# 1 baseline: vanilla, 3 cascades, MSAA 4x
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics vanilla --sun-shadows --msaa 4

# 2 MSAA 4x -> off
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics vanilla --sun-shadows --msaa 1

# 3 sun shadows off
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics vanilla --no-sun-shadows --msaa 4

# 4 sun shadows Performance (2 cascades, held maps, far trees don't cast)
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics vanilla --sun-shadows=performance --msaa 4

# 5 the HDR/glow chain off (the rest of vanilla kept)
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics-only no-glow,no-eye-adaptation,no-neon-glow --sun-shadows --msaa 4

# 6 the enhanced effects bundle, one block (AA and shadow mode unchanged)
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics-only ambient-occlusion,fine-shadows,bloom,sharpen,anisotropic,light-shafts,water-reflections --sun-shadows --msaa 4

# 7 grass off
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics vanilla --sun-shadows --msaa 4 --no-grass

# 8 candidate performance: FXAA, shadows off, glow/effects/grass/LOD off
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics-only fxaa,no-glow,no-eye-adaptation,no-neon-glow,no-water-mirror --no-sun-shadows --no-grass --no-lod

# 9 candidate 120: as 8 without AA, 3x3 loaded cells
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics-only no-glow,no-eye-adaptation,no-neon-glow,no-water-mirror --no-sun-shadows --no-grass --no-lod --radius 1 --msaa 1

# 10 baseline again (drift check)
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 4 --graphics vanilla --sun-shadows --msaa 4
```

Screen run (optional, best signal per second):

```
./bench.sh --explore --cell Goodsprings --hour 12 --weather NVWastelandClear --no-sound --no-music --run-seconds 18 --size 1280x800 --log-frame-times 2 --sun-shadows --msaa 4 --graphics-cycle "vanilla;ambient-occlusion;bloom,sharpen;light-shafts;fine-shadows;no-glow,no-eye-adaptation,no-neon-glow;vanilla,cascades=2;vanilla,no-sun-shadows"
```

Interpretation: take the **8–12 s and 12–16 s** windows (with `--log-frame-times 4`; for the
cycle run, take the 1.5 s in each 2 s set after the excluded 0.5 s). Discard a run whose
`shadow casters per cascade` differs from the intended scene, and discard the whole session if
run 10 differs from run 1 by more than 1 ms — it was contended.

---

## Appendix B — raw evidence, with line numbers

Logs (rotating; grep by timestamp if the filename is gone):

| File | Lines | What |
|---|---|---|
| `nvforever-20261116-025809-54933.log` | 129, 134, 137, 140, 143 | shadows off, 1280×800: 12.29 load, 6.53, 6.45, 6.41, 6.41 |
| `nvforever-20261116-025909-55397.log` | 132, 139, 144, 149 | 3 cascades, 1280×800: 23.71 load, 8.20, 8.14, 8.02 |
| `nvforever-20261116-025933-55638.log` | 132, 139, 144, 149 | 3 cascades, 1280×800: 40.71 load, 11.02, 8.54, 8.11 |
| `nvforever-20261116-025510-53537.log` | 131, 138, 143, 148 | enhanced, 1280×800: 43.24 load, 23.62, 11.40, 8.22 |
| `nvforever-20261116-025742-54694.log` | 135, 138, 141, 144 | shadows off, contention clearing: 20.82, 21.01, 11.91, 6.46 |
| `nvforever-20261116-025957-55773.log` | 133, 140, 145, 150 | 3 cascades, 3024×1898: 89.37 load, 42.69, 46.56, 46.61 |
| `nvforever-20261116-030022-56028.log` | 132, 139, 144, 149 | 3 cascades, 3024×1898: 83.81 load, 44.84, 46.96, 46.49 |
| `nvforever-20261116-030046-56228.log` | 130, 135, 138, 141 | shadows off, 3024×1898: 63.60 load, 35.28, 36.21, 36.88 |
| `nvforever-20261116-025448-53359.log` | — | 3 cascades, 1280×800: 23.19, 23.22, 23.34 (contended) |
| `nvforever-20261116-025532-53757.log` | — | 3 cascades, 1920×1200: 27.10, 27.91, 28.55 |
| `nvforever-20261116-025056-51433.log` | — | Performance shadows, 1280×800: 21.19, 21.22 (the anomaly) |

Code/doc citations (paths relative to the repo root):

- `engine/nvforever/src/graphics.rs:773-787` — PostEffects vs glow; both blooms.
- `engine/nvforever/src/graphics.rs:783-786` — `Hdr` + Bevy bloom + `ImageSpaceGlow` for glow.
- `engine/nvforever/src/graphics.rs:329`, `859-868` — fine-shadow reach ×1.5 and cascade re-insert.
- `engine/nvforever/src/graphics.rs:323-327` — 2048² maps; 4096² cost.
- `engine/nvforever/src/graphics.rs:180-195`, `242-283` — `--graphics-only` keys and parsing.
- `engine/nvforever/src/graphics.rs:211-238` — vanilla/enhanced contents (AA and shadow filter independent).
- `engine/nvforever/src/graphics.rs:872-874` — multisampling logged only on change.
- `engine/nvforever/src/shadow_rate.rs:7-29`, `100-123`, `175-181` — Performance mode and schedules.
- `engine/nvforever/src/shadow_thin.rs:5-8` — thinning does not pay.
- `engine/nvforever/src/sky.rs:119-129` — 16k/4 = 19.7 ms, 8k/3 = 14.4 ms (older GPUs).
- `engine/nvforever/src/sky.rs:1607-1615` — cascade bounds (`distance/12`, overlap 0.2).
- `engine/nvforever/src/ssao.rs:8-13` — half-res AO, 1.0–1.25 ms full-res at 1080p.
- `engine/nvforever/src/post.rs:10-20`, `74-76`, `111` — custom bloom vs glow, threshold 7.0.
- `engine/nvforever/src/reflection.rs:9-18`, `25-34` — second view + doubled cascades; Primm 19.5 vs 12.5; Hoover 0.5.
- `engine/nvforever/src/taa.rs:15-17`, `282-283` in docs — TAA replaces MSAA.
- `engine/nvforever/src/shafts.rs:17` — quarter-size passes.
- `engine/nvforever/src/draw_distance.rs:6-28`, `116-118`, `247-265` — distance sliders and full reach.
- `engine/nvforever/src/main.rs:1194-1201` — shadows off without `--play` unless `--sun-shadows`; Performance = 2 cascades.
- `engine/nvforever/src/main.rs:371-372` — `--msaa` default 4.
- `engine/nvforever/src/main.rs:376-393` — grass distance/density/min-size defaults.
- `engine/nvforever/src/main.rs:260-263` — `--radius` default 2.
- `engine/nvforever/src/main.rs:288-296` — LOD/tree distances.
- `engine/nvforever/src/main.rs:1508-1509`, `1526` — no vsync + no cap with `--log-frame-times`.
- `engine/nvforever/src/fsr.rs:145-151` — FSR unavailable without Vulkan SPIR-V.
- `engine/nvforever/src/dlss/mod.rs:1032-1046` — bindless disabled on Apple.
- `docs/design/graphics-enhanced.md:229-240` — MSAA 2/4/8 = +0.8/+1.3/+2.3 ms at 1080p.
- `docs/design/graphics-enhanced.md:670-681` — per-pass GPU costs at 1280×720 (FXAA 0.04, SMAA 0.08–0.11, TAA 0.04–0.05, shafts 0.02–0.09, AO 0.11–0.19, bloom+sharpen 0.03–0.05).
- `docs/design/graphics-enhanced.md:724-731` — sun-shadow frame table (RTX 4070, 1280×800).
- `docs/design/graphics-enhanced.md:765-773` — AA pass and shadow-filter table.
- `docs/design/graphics-enhanced.md:801-809` — shadow cost is render-thread CPU (pre-bindless); 4 ms + 2 ms.
- `docs/design/graphics-enhanced.md:811-826` — `--shadow-thin` table; does not pay.
- `docs/design/graphics-enhanced.md:854-877` — bindless: shadow batch sets 830→49, frame 16.5→6.4.
- `docs/design/graphics-enhanced.md:986-1009` — Performance mode 6.41→5.67 at 1440p.
- `docs/design/graphics-enhanced.md:1020-1031` — shadow breakdown (1.3 ms at 1440p), AO 0.6.
- `docs/design/frame-rate-audit.md:790-791` — glow 0.9 ms.
- `docs/design/frame-rate-audit.md:866-867` — MSAA off 9.4→7.6, shadows off 9.4→7.9, both 6.0; grass off 8.5, LOD off 8.7.
- `docs/design/frame-rate-audit.md:872-874` — 57 trees: 9.3→8.0; leaves 0.68 + 0.13 ms.
- `docs/design/frame-rate-audit.md:952-954` — Goodsprings by AA: 4× 131–134 fps, 2× 149, none 161, FXAA 158, SMAA 154, TAA 155 (1440p).
- `docs/design/frame-rate-audit.md:1029-1031` — AO 0.6 ms, 0.3 reading MSAA depth.
- `docs/spec-notes/grass.md:200-202` — 73,177 plants, 64 ms build, 42.5 vs 44.2 fps.
- `reports/perf-hotpaths.md:154-160`, `194-225` — 5.36 ms `prepare_preprocess_bind_groups` per (view × phase); 5.98 ms encoder finishes; 0.9 ms submit.
- `reports/perf-hotpaths.md:393-423` — sub-8.3 verdict from CPU plumbing; **but** §11.1 says the 16.6 ms window was vsync.
