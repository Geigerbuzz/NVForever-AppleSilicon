# Smoothness: where the 1 % low comes from, and what to do about it

Repo read: `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`,
`HEAD = cf8aa73` (`exp-preprocess-cache`, "cache preprocess bind groups by buffer identity
(EXPERIMENT)"), parent `4a58f91` (`apple-silicon`). Nothing was built or run; no tracked
file was edited. The only files written are this report and
`reports/patches/smoothness.patch`.

Related reports read and not repeated here: `exp-parallel-preprocess.md`,
`exp-degradation.md`, `exp-culling.md`, `exp-metal-tuning.md`, `perf-hotpaths.md`,
`docs/design/streaming-hitches.md`, `docs/design/frame-rate-audit.md`,
`docs/design/frame-telemetry.md`.

---

## 0. Verdict, in one page

1. **The "8.33 ms / 1202 frames" result is not evidence of a 120 fps frame.** With
   `NVF_FIXED_FRAME_TIME_MS=8.33` set, `Time<Real>` is advanced by exactly 8.33 ms every
   update whatever the frame took (`engine/nvforever/src/main.rs:1405-1412`; bevy_time
   0.20.1 advances `Real` by the manual duration, `bevy_time/src/lib.rs:186`). The engine's
   own frame-time paths read `Time<Real>`:
   - `--log-frame-times` — `engine/nvforever/src/graphics.rs:488,496`;
   - the performance overlay's FPS / 1 % low / graph —
     `engine/nvforever/src/perf_overlay/mod.rs:250-273`, `readings.rs:15,21,121-171`.
   They therefore print the forced value, not the frame. **If the "8.33 ms / 1202 frames"
   claim comes from these lines (as the brief implies), it is a tautology** — 1202 frames of
   a clock forced to advance 8.33 ms each.
   The honest in-engine instrument is `stress_sample`, which takes its own `Instant` at each
   `First` boundary (`engine/nvforever/src/stress_sample.rs:22-31,485-495`), and the
   `profile hitch:` line, which also uses `Instant` (`profile.rs:813-830`).

2. **The counter's "1 % low" is a 10 s trailing window with no start-up exclusion**
   (`readings.rs:21`, `perf_overlay/mod.rs:119-133`). The first reading after a load is
   mostly cell arrival: LOD rebuilds, reads, uploads and pipeline compiles. That is the most
   likely place the quoted **10.8 → 15.5 ms** came from, not a settled frame. Compare the
   *last* 30 s of a 120 s run before believing it is steady state.

3. **On the current `apple-silicon` branch the largest measured single cost is gone in
   `HEAD` but has never been measured there**: `prepare_preprocess_bind_groups` was
   5.36 ms/frame serial with 4.87 ms in `create_bind_group` (measured `sample` profile,
   `perf-hotpaths.md:1-30,180-205`), and `HEAD cf8aa73` caches those bind groups plus gives
   the `buffer_vec` buffers allocation headroom (`exp-parallel-preprocess.md:36-66`);
   predicted −3.2 … −4.4 ms, **unverified** by its own commit message. If the binary that
   read 10.8-15.5 ms was built from `apple-silicon`, this is the first explanation; if it was
   built from `HEAD`, this cost is no longer in it.

4. **The tail that remains is mostly event frames, not steady state.** The project's own
   budgets allow, on one main-thread frame:
   `world::stream` 3 ms (`world.rs:478`) + `take_cell_work` 2 ms (`world.rs:666`) +
   `readahead` 4 ms (`readahead.rs:42`) + `lod::update_lod` 4 ms (`lod.rs:347`) = **up to
   13 ms**, and each of the LOD/streaming loops is allowed to finish "at least one" item
   whatever the budget (`lod.rs:676-679,741-753`). A 13 ms main-thread frame on an 8.33 ms
   budget is a 1 % low of 13 ms with no allocator spike at all. Measured history agrees:
   cell load itself 2-18 ms, tour 1 % low 34.1 ms, worst 249 ms
   (`docs/design/streaming-hitches.md:8-58`).

5. **The fixes that trade nothing visible are all fixed-cost or measurement fixes.** The
   patch lands: real wall-clock frame times in the aid and overlay, a `stress tail:` count,
   no empty shadow command encoder, and a Metal staging-buffer pool. Nothing in it changes a
   pixel, a draw, a submission order or a visible pop-in time. The fixes that *do* trade
   something (LOD/streaming budgets, 24 MB upload cap, pipeline prewarming) are specified
   below with their visible cost and deliberately left out of the first A/B.

6. **Engine-side versus macOS presentation.** A 10.8-15.5 ms frame is *below* a vsync miss
   at 60 Hz (16.67 ms) and *above* the 120 Hz interval (8.33), so at least that part is real
   engine work, not macOS waiting. macOS turns every frame that misses 8.33 ms by even 0.1 ms
   into a **16.67 ms** present, so it doubles the *perceived* hitch and pins the 1 % low of a
   vsync run at 16.7; that amplification is presentation. The earlier 48→40 Hz background-
   window cadence and the impossible 156 fps were presentation, not frame work
   (`exp-degradation.md:28-54,228-243,450-461`).

---

## 1. What each instrument actually measures (and what it does not)

| instrument | clock | window | excludes start-up? | includes present wait? | honest with `NVF_FIXED_FRAME_TIME_MS`? |
|---|---|---|---|---|---|
| `--log-frame-times` (`graphics.rs:488-504`) | `Time<Real>` delta | `every` s (default per flag), mean + `slowest` + frames | no (a cycle step's first 0.5 s only) | yes, if vsync on (wall delta) | **no** — prints the forced value |
| FPS row / 1 % low / graph (`perf_overlay/readings.rs:15-21,121-171`, `mod.rs:250-273`) | `Time<Real>` delta | rate/mean 0.5 s, 1 % low & graph 10 s/5 s trailing | **no** | yes, if vsync on | **no** |
| `NVF_PLAY_TEST_SAMPLE` (`stress_sample.rs:22-31,485-495,629`) | own `Instant` in `First` | per-`every` s window + whole run | **initial start-up and loading-screen frames** (a later travel's arrival is counted, as seen) | yes, if vsync on | **yes** |
| `profile hitch:` (`profile.rs:813-830`) | own `Instant` in `Last` | each frame over threshold | no, but line says "behind a loading screen" | yes | **yes** |
| `profile:` window (`profile.rs:836-845`) | `Time<Real>` (before this patch) | `NVF_PLAY_TEST_PROFILE` s | no | yes | **no** before patch, **yes** after |
| frame telemetry (`frame_telemetry/plugin.rs:344-352`) | `Time<Real>` + `Instant` epoch | up to 60 s, 100k frames | keeps all phases, summarised separately | yes | **refuses**: non-automatic `TimeUpdateStrategy` stops the capture (`plugin.rs:344-350`) |
| GPU `render/*/elapsed_gpu` (`graphics.rs:505-515`) | GPU timestamps | last second | n/a | no | yes, but **absent on Metal** (`exp-degradation.md:463-470`: `gpu time: -0.00 ms …`, empty pass list) |

Consequences for the numbers already quoted:

- The `1 % low 10.8 → 15.5 ms` figure is a *10 s trailing* statistic. It includes the arrival
  burst if it was read within 10 s of the screen coming down; it also includes any vsync
  wait, so it cannot split "work" from "wait". It is a legitimate player-visible number, not
  an attribution.
- `stress_sample`'s 1 % low is the mean of the slowest hundredth of **seen, post-start-up,
  post-loading** frames (`frame_stats`, `stress_sample.rs:485-495`); a *travel's* first
  seconds after its screen are seen frames and are counted. Put it next to the overlay's,
  and the difference is the initial start-up share, not all arrival.
- No CPU/GPU split exists on this Mac. `exp-degradation.md` §6.4 says every Mac log prints
  `gpu time: -0.00 ms in all top-level passes` with an empty list because Bevy's
  `render/*/elapsed_gpu` diagnostics are absent. The SPLIT row's GPU figure is dead here
  (`perf_overlay/readings.rs:439-455` `gpu_frame_ms`). Any claim about GPU time on this
  machine is inference, not measurement, unless `METAL_HUD=1` / a Metal System Trace is run.

---

## 2. Ranked hitch sources

"Rank" is by expected movement of the **1 % low in the runs that produced 10.8-15.5 ms**,
with the current tree as the baseline. "Measured" means a number exists in a report or a
source instrument; "inferred" is arithmetic from the code and those numbers.

| # | source | evidence | measured / inferred | fix | expected Δ 1 % low | risk |
|---:|---|---|---|---|---|---|
| 0 | **Measurement, not a frame**: forced clock + 10 s window including arrival | `main.rs:1405-1412`; `bevy_time/src/lib.rs:186`; `graphics.rs:496`; `readings.rs:21`; `perf_overlay/mod.rs:119-133` | measured (code) | wall-clock aid/overlay, `stress tail:` counts, protocol in §5 | makes the number real; no frame change | none (diagnostics only) |
| 1 | **Preprocess bind groups** (only if the binary predates `cf8aa73`) | 5.36 ms/frame serial, 4.87 ms `create_bind_group` (`perf-hotpaths.md:1-30,180-205`); 3-5 ms realloc spikes (`exp-parallel-preprocess.md:354-413`) | measured `sample` on `apple-silicon` | already at `HEAD`: cache keyed by buffer identity + headroom (`cf8aa73`); **needs measuring** | −3.2 … −4.4 ms mean; a 13 ms frame becomes ~9 ms | low (key completeness argued in `exp-parallel-preprocess.md:311-331`); unbuilt |
| 2 | **Arrival frame: LOD rebuild + cell spawn + take-in + read-ahead share no deadline** | budgets `lod.rs:347` (4 ms), `world.rs:478` (3 ms), `world.rs:666` (2 ms), `readahead.rs:42` (4 ms); forced items `lod.rs:676-679,741-753` | inferred: up to 13 ms in one frame; measured history 2-18 ms `load_cell`, tour 1 % low 34.1 ms (`streaming-hitches.md:8-58`) | one shared frame deadline (4 ms total) and no forced item unless starved for N frames | −4 … −8 ms on arrival frames; steady state ~0 | visible: LOD/actor detail arrives 1-3 frames later; no holes (old meshes kept, `lod.rs:736-740`) |
| 3 | **Uploads: one asset over 24 MB is uploaded whole in one frame** | `world.rs:672` `UPLOAD_BYTES_PER_FRAME = 24 << 20`; soft limit (`vendor/bevy_render/src/render_asset.rs:395-400,540-560`) | inferred 1-3 ms (memcpy + `write_texture` staging + GPU copy) | 8 MB while playing (test aid already exists, `NVF_PLAY_TEST_UPLOAD_BYTES`, `world.rs:674-690`) | −0.5 … −2 ms on new-content frames | visible: texture pop-in 1-3 frames later |
| 3b | **The sun's cascade cost is bimodal** | shadows off 5.06 ms, on 6.23-6.40 ms at Goodsprings (measured, `frame-rate-audit.md:964-980`); the schedule draws 1, 2 or 3 cascades (`shadow_rate.rs:175-189`) | Windows measured, Mac inferred | no free fix: Quality (default) keeps the tail; Performance halves the update rate and drops a cascade, or lower the shadow distance | the 1 % low sits on the 2-3-cascade frames (~+1.2 ms); no mean win for free | **visible** (shadow rate/coarseness); owner's call |
| 4 | **23-25 command encoders a frame, one of them always empty** | 23 encoders, `finish` 5.98 ms summed, merge 0.3-0.5 ms wall (`exp-parallel-preprocess.md:522-655`); 25 `MTLCommandBuffer`s (`exp-metal-tuning.md:394-417`); empty shadow encoder always created at `light.rs:3028` before the hold test at `:3030` | measured (Windows/mac profiles) + source | patch: return before the encoder when every directional cascade is held; later merge the 4 early compute systems (`exp-parallel-preprocess.md:602-655`) | −0.2 … −0.5 ms on 2-of-3 frames (staggered holds), −0.5 … −1.5 ms of tail; merged compute another −0.3 … −0.5 ms | submission order only; patch's early return cannot skip a point/spot view (`_ => true`) |
| 5 | **Metal staging allocation per `write_buffer`** | ~100 allocations/frame, 0.2-0.9 ms; `write_buffer` 2.2 ms/frame on Windows (`frame-rate-audit.md:552`); wgpu-core makes a fresh shared `MTLBuffer` per call (`exp-metal-tuning.md:218-283`) | measured Windows; inferred Mac from allocator share (`perf-hotpaths.md:96-110`, malloc 7.9 %) | patch: size-bucketed pool in the vendored `wgpu-hal` | −0.2 … −0.9 ms mean; fewer `malloc` spikes | low: only `TRANSIENT` buffers are pooled, destroyed after the submission passed a fence (`exp-metal-tuning.md:256-273`) |
| 6 | **Material churn + pipeline compile on new content** | 0.58 ms bind groups, 0.43 ms specialization scans, per-frame because hour/actor-driven `NifSurface`s change (`perf-hotpaths.md:230-270`; `nif_material.rs:397-404`); `blit_warm` already fixes the 1.3 s upscaling case (`blit_warm.rs:1-39`; `streaming-hitches.md:249-258`) | measured `sample`; compile cost inferred | bindless on Apple (already sized at 64 slots, `nif_material.rs:414-415`); prewarm a cell's `NifSurfaceKey`s while read-ahead; reuse the `values`/`items` Vecs (`actor_materials.rs:195`, `locomotion.rs:945-948`) | −0.5 … −1.5 ms during new cells; −0.1 … −0.3 ms steady | bindless is a render-path switch; prewarming costs startup compiles (Metal has no disk shader cache, `exp-metal-tuning.md:336-367`) |
| 7 | **Per-frame allocation volume** | 7.9 % of busy CPU in Apple malloc, top leaf (`perf-hotpaths.md:96-110`); three Vecs per `locomotion::drive` per frame (`locomotion.rs:945-948`) | measured `sample` | covered mostly by #1/#5; then reuse scratch Vecs | −0.1 … −0.3 ms, fewer spikes | trivial |
| 8 | **macOS presentation** | vsync 8.33 → 16.67 on any miss; 48/40 Hz background cadences; 156 fps uncomposited (`exp-degradation.md:28-54,228-243`) | measured by the earlier investigation | none in the engine; use VRR or vsync off for measurement, cap 3 fps under refresh (`frame_pace.rs:1-40`) | 0 on work; changes perceived tail from 16.7 to the real value | none (player setting) |

Deliberately not ranked: GPU work. On this Mac it has never been measured (`gpu time:` is
empty), and the Windows evidence says the 1280×800 frame is CPU/submission-side
(`perf-hotpaths.md:1-30`; `frame-rate-audit.md:536-554`). If a Metal HUD run shows the GPU at
>95 % in the settled scene, this ranking is wrong and #3b/#6 (shadows, resolution, layers)
move up.

---

## 3. Detail on the sources that matter

### 3.1 The arrival frame is allowed to spend 13 ms

`world::stream` computes a per-frame deadline at `frame_start + SPAWN_BUDGET` (3 ms,
`world.rs:402-403,478`). `take_cell_work` gives `ModelCtx::take_fetched` 2 ms
(`world.rs:666,703`). `readahead` gives its queue 4 ms (`readahead.rs:42,475`).
`lod::update_lod` starts its own clock and stops terrain/block rebuilds at 4 ms
(`lod.rs:347,653-678,741-753`). These are **four independent budgets on the same thread in
the same frame**; nothing shares a deadline and nothing knows what the others spent.

On top of that, both LOD loops guarantee one item:
`if over_budget(rebuilt) { break; }` is tested before `rebuilt += 1`, so one terrain chunk
always runs (`lod.rs:676-679`), and blocks use `blocks_this_frame > 0 && over_budget(...)`,
so one block always runs (`lod.rs:741-753`). `spawn_terrain` (`lod.rs:808-849`) and
`spawn_block` (`lod.rs:774`) do the mesh/material work and are not themselves measured
against the budget. A single 4×4 block or a terrain chunk with a cold model can therefore
add several ms *after* the 4 ms is spent.

Measured history: `load_cell` took 2-18 ms in the hitch frames of a tour; the tour's 1 % low
was 34.1 ms with 155 of 48,305 frames over 33 ms (`streaming-hitches.md:10-58`). On a settled
camera `lod::update_lod` is 0.03-0.05 ms/frame (`perf-hotpaths.md:255`), which is why this
source explains arrival hitches and not a stationary 1 % low.

**Fix (not in the patch, because it changes pop-in timing):**

1. Replace the four constants with one `FRAME_BUDGET` (start at 3 ms) and pass the same
   `Instant` deadline into `world::stream`, `take_cell_work`, `readahead` and `update_lod`.
2. In `update_lod`, keep at least one rebuild per frame only when the previous N frames did
   none (`starved: u8`), e.g. force at most one every 4th frame.
3. Keep `BAKES_PER_FRAME = 2` first, but make it a time budget once `perf` shows bake cost:
   each bake uploads two textures and builds a mesh (`lod.rs:332-336`); one bake is a
   bounded spike, two are not.

Expected: 1 % low on arrival frames −4 … −8 ms, mean −0.3 … −0.8 ms. Visible cost: LOD and
actor detail appear 1-3 frames later; no holes, because the old chunk/block stays drawn
until its replacement is ready (`lod.rs:730-740`). Verify with the `stress sample` windows
(`frame worst`) and `profile hitch` at 12 ms.

### 3.2 The upload cap is 24 MB and soft

`UPLOAD_BYTES_PER_FRAME = 24 << 20` (`world.rs:672`). Bevy's limiter deliberately writes at
least one sized asset even when the budget is exhausted, and stops after the first asset
that overshoots (`vendor/bevy_render/src/render_asset.rs:395-400,540-560`). A 24 MB texture
set or mesh therefore lands in one frame: a `memcpy` into a fresh staging buffer, a
`write_texture` blit, and the GPU copy. This is exactly the frame shape that becomes a
10-15 ms tail when the base frame is 8 ms.

The engine already has the knob for the experiment (`NVF_PLAY_TEST_UPLOAD_BYTES`, parsed at
`world.rs:674-690`). Run 1 MB vs 24 MB on the same route before changing the default; if
1 MB wins the tail, set the playing value to 8 MB (3 frames of a 24 MB cell instead of 1;
texture pop-in moves 1-3 frames later) and leave loading screens unlimited, as now.

### 3.2b The sun's shadows are a visible, bimodal cost

At Goodsprings the sun's shadows took the frame from 5.06 ms (off) to 6.23-6.40 ms — +1.2 ms
— and no single filter, reach, caster class or cascade explained it; the last view carries
most of it (`frame-rate-audit.md:964-985`, measured on Windows). The default Quality mode
draws the nearest cascade every frame, the middle one every other and the far one every
fourth (`shadow_rate.rs:173-189`), so consecutive frames differ by ~0.6-1.2 ms. At an 8.33 ms
budget that bimodality *is* the 1 % low: the slowest frames are the ones that drew the far
cascade. There is no zero-visible-cost fix — Performance mode halves the shadow update rate
and drops a cascade, and shortening the shadow distance changes the picture. Measure the
settled run once with `--sun-shadows=off` as a diagnostic (not as a shipping setting): if the
1 % low crosses 8.33 ms only with shadows on, the engine is as smooth as the feature allows
and the rest is the owner's quality choice.

### 3.3 Encoders: one is created to be empty

Every recording system gets its own encoder (`render_context.rs:311-330,357-404`), finished
on the compute pool (`:263-300`) and committed as its own `MTLCommandBuffer`
(`exp-metal-tuning.md:394-417`). Measured cost: 5.98 ms CPU summed, ~1.5 ms wall, 23
encoders; merging the back-to-back compute systems is worth 0.3-0.5 ms wall
(`exp-parallel-preprocess.md:522-655`).

A specific, zero-pixel change is in the patch: `per_view_shadow_pass` asks for its timestamp
span — and therefore creates the encoder — **before** it tests which cascades are held
(`light.rs:3028` vs `:3030-3037`). With the default staggered schedule (nearest every frame,
middle every other, farthest every fourth, `shadow_rate.rs:175-189`), a frame that holds the
middle and far cascades can have nothing to draw, yet still creates, finishes and submits an
empty command buffer. The patch returns before creating it. Point and spot light views are
never skipped (`_ => true` in the test).

Not in the patch, but next: merge `allocate_uniforms`, `unpack_bins`,
`early_gpu_preprocess` and `early_prepass_build_indirect_parameters` into one system (they
already share a `.chain()` and `.before(early_prepass)`, `gpu_preprocess.rs:542-555`), which
turns 4 encoders into 1 with no change to dispatch order. `exp-parallel-preprocess.md:602-655`
gives the ordering hazards.

### 3.4 Staging buffers on Metal

`wgpu-core`'s `StagingBuffer::new` asks the HAL for a `TRANSIENT`, `MAP_WRITE` buffer for
every `write_buffer`/`write_texture`/`create_buffer_init`; Metal has no suballocation there,
so each is `newBufferWithLength_options` of shared memory (`exp-metal-tuning.md:218-245`).
At ~100 uploads/frame that is 0.2-0.9 ms of driver malloc/free and a large share of the 7.9 %
Apple-malloc leaf in the profile (`perf-hotpaths.md:96-110`).

The patch adds a 32 MiB-bounded, size-bucketed free list in the vendored `wgpu-hal`:
- only buffers created with `MemoryFlags::TRANSIENT` + `MAP_WRITE` and not `MAP_READ` are
  pooled (wgpu-core sets `TRANSIENT` in exactly one place, `StagingBuffer::new`);
- wgpu-core destroys a staging buffer only after the submission that read it passed a fence
  (`EncoderInFlight::temp_resources`), so a pooled buffer is never live;
- `StagingBuffer::write` and the blit copy exactly `size` bytes, so stale bytes never reach
  a destination;
- contents pointers stay valid for the buffer's lifetime, so the pointer wgpu takes right
  after creation is still good when it is reused.

If `Queue::write_buffer`'s inclusive time is already <0.1 ms/frame in a `sample` profile,
skip this hunk; the measurement has answered it.

### 3.5 Material churn and pipelines

`NifSurface` is non-bindless on Apple (`nif_material.rs:414-415` sizes it for 64 slots but
`dlss/mod.rs` still disables the binding-array features on Apple), so every changed material
gets a `create_buffer_init` + `create_bind_group` (`perf-hotpaths.md:230-246`). Hour-driven
and actor-animated surfaces change every frame (`nif_material.rs:397-404`), which is why this
is 0.58 ms every frame and not only on cell change.

Pipeline compilation is asynchronous and does not block a draw (Bevy skips the draw until the
pipeline is ready), so it is not a direct stall. It is CPU contention: on a 4-compute-thread
renderer, compile tasks steal cycles exactly when a new cell is being prepared. The one case
where it *did* block was the upscaling blit, now prewarmed for 12 keys
(`blit_warm.rs:16-77`; measured 1,344 → 173 ms worst frame, `streaming-hitches.md:249-258`).
Material variants do not have such a warmer. If `profile hitch` lines at 12 ms show
`pipelines … waiting` high and the spans are in pipeline cache / naga, prewarm the
`NifSurfaceKey`s of the models a read-ahead cell is about to draw. That costs startup
compiles (no Metal shader cache exists, `exp-metal-tuning.md:336-367`) and needs its own
experiment; it is not in the patch.

### 3.6 The preprocess cache is in `HEAD`, unmeasured

`HEAD` is the experiment commit; it is **not** on `apple-silicon` (`4a58f91`). Its own
message says "not compiled, not rendered, not benchmarked yet". Two consequences:

- If your 10.8-15.5 ms runs came from `apple-silicon`, this 5.36 ms serial system is the
  first thing to land and measure. A 13 ms frame is then ~9 ms, i.e. the 1 % low crosses back
  under the 120 Hz budget.
- If they came from `HEAD`, the system is already cached; the residual is the other rows.

The 3-5 ms reallocation spikes are addressed by the `buffer_vec.rs` headroom in the same
commit (`buffer_vec.rs:17-30,197-210,840-850,931-940` in the patch): a new maximum no longer
changes a buffer identity and invalidates every bind group that names it.

---

## 4. The patch (`reports/patches/smoothness.patch`)

Seven files, four concerns, no visible change:

1. **`engine/nvforever/src/graphics.rs`** — `--log-frame-times` takes its interval from
   `std::time::Instant` instead of `Time<Real>`. Real `mean`/`slowest` even when
   `NVF_FIXED_FRAME_TIME_MS` is set. Same 0.5 s post-cycle exclusion, same log text.
2. **`engine/nvforever/src/perf_overlay/mod.rs`** — the FPS row, the 1 % low and the graph
   take `Instant` deltas; the `NVF_FPS_LOG` cadence uses a wall epoch. The row now reads the
   player's rate under any `TimeUpdateStrategy`. Text and layout unchanged.
3. **`engine/nvforever/src/profile.rs`** — the `profile:` window's `frame mean` and window
   length use the `Instant` already taken for the hitch line. `profile hitch:` was already
   honest; now the window line agrees with it.
4. **`engine/nvforever/src/stress_sample.rs`** — one new exit line:
   `stress tail: <a> frames over 8.34 ms, <b> over 12 ms, <c> over 16.67 ms, <d> over 33 ms
   of <n> seen frames; longest run over 8.34 ms <k>`. The existing `stress frames:` 1 % low
   is a mean of the slowest hundredth and cannot say whether the tail was a burst or the
   whole run; this does. Additive, parsed by nothing.
5. **`engine/vendor/bevy_pbr/src/render/light.rs`** — `per_view_shadow_pass` returns before
   creating its encoder when every directional cascade is held. No shadow map, draw or
   ordering changes; point/spot views cannot be skipped.
6. **`engine/vendor/wgpu-hal/src/metal/mod.rs` + `device.rs`** — the staging-buffer pool of
   §3.4. 32 MiB idle cap, only `TRANSIENT`/`MAP_WRITE` buffers, freed after the fence.

Apply: `git apply reports/patches/smoothness.patch` from the repo root. It is based on
`cf8aa73`; `git apply --check` passes on that tree. It touches only files
`reports/patches/preprocess.patch` does not, so it also applies to `apple-silicon`
(`4a58f91`) — where `preprocess.patch` must be landed as well, since it is the biggest
measured item (§3.6). It has not been compiled (hard rule).

**Not in the patch, on purpose:** LOD/streaming budget sharing, upload cap, pipeline
prewarm, bindless, encoder merging. Each either changes visible pop-in or touches rendering,
and the first A/B should isolate the measurement fix plus the two zero-pixel wins.

---

## 5. Measurement protocol for the tail

### 5.1 The two numbers that matter

- **1 % low** = mean of the slowest hundredth of frames. Report it as the run-level
  `stress frames:` line, which excludes the initial start-up and loading-screen frames.
- **Tail count** = how many frames crossed 8.34 / 12 / 16.67 ms and the longest run of
  consecutive frames over 8.34. One 15 ms frame in a 10 s window moves the 1 % low of a 60 s
  run by ~0.25 ms; the count says whether it was one or twenty.

### 5.2 Builds and arms

1. **Warm-up:** run each binary once for 60 s and discard it (Metal compiles every pipeline
   at startup; there is no disk cache, `exp-metal-tuning.md:336-367`).
2. **Arms:** `A` = current build, `B` = current + `smoothness.patch`. Alternate
   **A/B/A/B/A/B/A/B/A/B** (5 pairs). Never A×5 then B×5: this machine drifts thermally
   within a 60 s run (`exp-metal-tuning.md:486-505`).
3. **Fixed clock:** do **not** set `NVF_FIXED_FRAME_TIME_MS` for the primary run. It advances
   `Time<Real>` by 8.33 ms and changes the simulation cadence; use it only for
   frame-for-frame screenshot comparisons.

### 5.3 The command

```sh
EXE=target/release/nvforever
DATA="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
COMMON=(--data "$DATA" --esm-schema schemas/fnv --nif-schema schemas/nif
        --cell Goodsprings --explore --graphics enhanced --sun-shadows=quality
        --no-sound --no-voice --no-music --size 1280x800 --run-seconds 120)

# Primary: real wall frame times, no forced clock.
NVF_TEST_RUN_UNFOCUSED=1 \
NVF_PLAY_TEST_SAMPLE=5 \
"$EXE" "${COMMON[@]}" --log-frame-times 10 2>&1 | tee /tmp/tail-A1.log

# Attribution (a profile build: --features profile): every frame over 12 ms, with spans.
NVF_TEST_RUN_UNFOCUSED=1 \
NVF_PLAY_TEST_SAMPLE=5 \
NVF_PLAY_TEST_PROFILE=5 \
NVF_PLAY_TEST_PROFILE_HITCH_MS=12 \
NVF_PLAY_TEST_PROFILE_COUNTS=1 \
"$EXE" "${COMMON[@]}" --log-frame-times 10 2>&1 | tee /tmp/tail-A1-profile.log

# Acceptance: 60 s of real frames in the JSONL trailer (p50/p95/p99, slowest_1pct_mean_ms,
# above_33/50/100/250 ms per phase). Do not combine with the forced clock: the capture
# refuses a non-automatic Time<Real> (frame_telemetry/plugin.rs:344-350).
NVF_PLAY_TEST_FRAME_TELEMETRY=60 "$EXE" "${COMMON[@]}" 2>&1 | tee /tmp/tail-A1-telemetry.log

# The player's view, vsync on (no --log-frame-times): the same work, quantised by the display.
NVF_TEST_RUN_UNFOCUSED=1 NVF_PLAY_TEST_SAMPLE=5 \
  "$EXE" "${COMMON[@]}" 2>&1 | tee /tmp/tail-A1-vsync.log
```

Repeat at 1920x1200 and in Novac and the Strip by changing `--cell` / `--size`. If the
Strip's cell name is not `Strip`, use the name the stress runner uses
(`tools/stress/stress/tour.py` waypoints) rather than guessing.

**`--sun-shadows=quality` is not optional here.** In the free-camera explorer the sun's
shadows are only on when the flag is given: `sky_state.shadows = (args.sun_shadows.is_some()
|| (args.play && !args.no_sun_shadows)) && …` (`main.rs:1194`). The benchmark in
`exp-degradation.md` omitted it, and its log says `sun shadows off` — it measured the
shadows-off frame, not the "enhanced + shadows" one. Include it in every arm.

### 5.4 Fields to compare, in this order

1. `stress frames: N frames, mean X ms, 1% low Y ms (Z fps), worst W ms; …`
   — **primary 1 % low**, the bench's start-up and loading-screen frames excluded (a later
   travel's arrival is seen and counted).
2. `stress tail: a frames over 8.34 ms, b over 12 ms, c over 16.67 ms, d over 33 ms of N
   seen frames; longest run over 8.34 ms k` — **tail size and burstiness** (new line).
3. The `stress sample: t …, frames n, frame mean X ms, frame worst W ms, …` lines at `t = 5,
   10, …`: compare **the last six windows (last 30 s)** to separate settled from arrival.
   The first two windows are the arrival; do not average them into the verdict.
4. `frame time: X ms mean, Y ms slowest over n frames` (every 10 s): after the patch this is
   real wall time. Its `slowest` is the same quantity as the overlay's low choice but per
   interval, so it is a second opinion on the tail.
5. `fps counter: … 1% low …` with `NVF_FPS_LOG=10` (if the overlay is on): the **10 s trailing**
   number; it should converge to the `stress frames:` figure after 30 s settled, and the gap
   before that is the arrival share.
6. `profile hitch: <ms> ms; spans ms: …; pipelines <n> (<m> new since the frame before, <k>
   waiting)` — the attribution. Grep for `lod::update_lod`, `world::stream`,
   `readahead`, `prepare_preprocess_bind_groups`, `finish_command_buffer[…]`,
   `Queue::write_buffer`, `prepare_assets`, `lodgen`. The `pipelines … waiting` count says
   whether a stall was pipeline-compile contention.
7. `frame telemetry: <path> <status> …, gameplay p50 … p95 … p99 …` and the trailer's
   `phases.gameplay.slowest_1pct_mean_ms`, `p99_ms`, `above_33_ms` — an independent
   implementation of the same statistics, useful when the stress sampler is suspect.
8. The **vsync arm**: if its 1 % low is ~16.7 ms while the uncapped arm is ~9 ms, the tail is
   presentation quantisation (a 8.4 ms frame becomes 16.7). If the vsync 1 % low matches the
   uncapped value (e.g. 15.5), the frame really took that long.

### 5.5 What counts as a win

- **Large fix (preprocess, budget sharing, upload cap):** `1 % low` down by **≥1.0 ms** and
  `frames over 8.34 ms` down by **≥40 %**, in **≥4 of 5** pairs, with `mean` no worse than
  +0.2 ms. Report the median of the five per-run values, not the best.
- **Small fix (empty encoder, staging pool):** `1 % low` down by **≥0.3 ms** in ≥4/5 pairs, or
  `frames over 8.34 ms` down in ≥4/5 with the mean flat. A single run pair cannot resolve
  0.3 ms on this box (`exp-metal-tuning.md:504-505`: ±0.2 ms run to run).
- **A regression** is `mean` +0.3 ms or `over 8.34` +25 % in ≥3/5 pairs, regardless of 1 % low.
- Always report the vsync arm too; a change that improves the uncapped tail but not the
  vsync one is real but below the display quantisation, and the owner will not see it.

---

## 6. Blunt verdict: engine or macOS

**The 10.8-15.5 ms tail is engine-side, with one large measurement caveat and one large
presentation multiplier.**

- **Engine-side:** a 15.5 ms frame is real work. The measured candidates are 5.36 ms of
  preprocess bind groups (if the binary lacks `cf8aa73`), 4-13 ms of arrival budgets, a
  24 MB upload, +1.2 ms of sun shadows on the cascade-heavy frames, and 0.3-1.5 ms of
  encoder/submission fixed cost. All of these are on the render or main thread and all
  appear in the project's own profiles. None of them is a macOS artefact.
- **Measurement caveat:** the engine's own 1 % low is a 10 s trailing window with no
  start-up exclusion, and under `NVF_FIXED_FRAME_TIME_MS` it is not a frame time at all. The
  "locked 120 fps" line is the forced clock. Until the numbers are taken with
  `stress_sample` (or the patched aid/overlay), "the 1 % low got worse" cannot be separated
  from "the run was measured 8 s after arrival".
- **Presentation multiplier:** macOS does not create the 15.5 ms, but it converts every
  frame over 8.33 ms into a 16.67 ms present under vsync, and it produced the 48→40 Hz
  background-window cadence and the impossible 156 fps in `exp-degradation.md`. So a player
  on a 120 Hz panel with vsync on sees a 16.7 ms hitch for a 9 ms engine frame. Fixing the
  engine tail to <8.33 ms is therefore worth more than its ms: it removes the quantisation
  entirely.

If the settled `stress frames:` 1 % low is **below 9 ms** and only the first 10-20 s shows
15 ms, the correct verdict is "arrival streaming, not steady state" and the fix is §3.1/§3.2,
not more renderer micro-tuning. If the settled 1 % low is still **12-15 ms** with no cell
crossing, the `profile hitch` line at 12 ms will name the system, and the order above is the
order to try.

---

## 7. What would falsify this

- **`stress tail:` shows `a`/`N` < 1 % in the last 30 s** while the overlay's 1 % low is
  15 ms → the overlay is still reading the wrong clock or the arrival window; the tail count
  is the truth.
- **The uncapped and vsync 1 % lows are identical at ~16.7** → presentation is not the
  multiplier; the engine frame is really 16.7 ms.
- **A Metal HUD / System Trace shows the GPU at >95 % in the settled scene** → the tail is
  GPU work (resolution, terrain layers, shadows), and the CPU ranking above is the wrong
  tree; `exp-culling.md` and `frame-rate-audit.md` §9 are then the better guides.
- **`profile hitch` at 12 ms is empty for a 120 s settled run** → the 1 % low is made of
  frames below 12 ms, and the fix must target the 8.3-12 ms band (encoders, staging,
  material churn), not streaming.
- **`Queue::write_buffer` is <0.1 ms/frame in `sample`** → drop the staging-pool hunk; it
  cannot help.

## 8. Open numbers (marked, not guessed)

- The current binary's `write_buffer` calls/frame and inclusive ms (the ~100 and 2.2 ms are
  Windows/profile-history figures, `exp-metal-tuning.md:509-519`).
- The current `prepare_preprocess_bind_groups` cost **at `HEAD`** (predicted 0.5-1.5 ms
  residual, `exp-parallel-preprocess.md:290-309`; never measured).
- The number and cost of material pipeline variants compiled during one Goodsprings arrival
  on Metal (no disk cache; `pipelines … waiting` in the hitch line is the first measurement).
- LOD block/terrain single-item worst case (`BlockStats::blocks_slowest_ms`,
  `lod.rs:306-322`): the stats line exists but no logged value is in the tree; a run with
  `--run-seconds` prints it at exit as `distant LOD blocks over the run: …`
  (`main.rs:1935-1936`).
