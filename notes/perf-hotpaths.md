# CPU hot paths on macOS/Metal: NVForever, Goodsprings, ~1.5 s `sample`

Profile: `/tmp/sample.txt` — taken 2026-11-16 02:57:00.530, 42 threads, **1482 samples per
thread, one per millisecond, so the window is 1482 ms** — not the 6 s the brief mentions
(`sample` was started at ~02:56:59, the app at 02:56:46). Every thread is walked every tick, so
each thread's count is *time*, blocked or running. If the interval were really ~4 ms instead of
1 ms every absolute figure below would be 4× larger and the process would read 8 cores instead
of 2 — the cross-check against the project's own Windows numbers in §5 rules that out.
Binary `/Users/dora/Games/NVForever-native/nvforever` (mtime 02:46, `debug=0`), i.e. built
**before** the uncommitted bindless re-enable that is in the working tree now (see §8).

Frame scaling used throughout: **89 frames in the window (60 fps)**. That assumption is
checked two ways in §5 and it lands on the project's own Windows numbers for the same scene.

---

## 0. Bottom line

1. **No thread is pegged at 100 %.** Peak is 41 % on one Compute Task Pool thread; the process
   averages **2.05 cores** over the 1.48 s window. The "one thread at 100 %" reading does not
   come from this profile.
2. **16.6 ms is the vsync interval, not a measured CPU limit.** `PresentMode` is `AutoVsync`
   unless `--log-frame-times` is passed (`engine/nvforever/src/main.rs:1494`,
   `engine/nvforever/src/frame_pace.rs:317`). The render sub-app occupies **90 % of the wall**
   (1338/1482 samples), so the uncapped frame time is probably **~14–15 ms**, not 16.6 — the
   app is *marginally* CPU-bound, with ~1–2 ms of headroom under vsync.
3. **The single biggest CPU item is one serial Bevy system:
   `prepare_preprocess_bind_groups` at 477 samples = 32 % of wall = 5.4 ms/frame** (15.7 % of
   all busy CPU), and ~85 % of that is `wgpu Device::create_bind_group` plus the allocator traffic
   around it. It is *not* about textures; it is Bevy's GPU-preprocessing bin/uniform bind
   groups, rebuilt for every (view × phase) every frame.
4. **The bindless hypothesis is mostly wrong for CPU.** Total `create_bind_group` inclusive is
   433 samples (29 % of wall) and **92 % of it is not material bind groups** — material bind-group
   churn is 3.4 % of busy CPU (`prepare_material_bind_groups` ×4 = 52, allocator = 52). Turning
   bindless back on (one line in `render_plugin()`, §8) will buy ~0.5–1.5 ms/frame, not the
   missing 8 ms. The 5.4 ms/frame is orthogonal to bindless and would have to be fixed in `bevy_pbr`.
5. **Cost is resolution-independent because it is per-view × per-phase × per-encoder, not per
   pixel**: bind groups 5.4 ms + `CommandEncoder::finish` 6.0 ms CPU + `Queue::submit` 0.9 ms +
   pass encoding 2.0 ms do not change when you shrink the framebuffer. That is exactly the
   320×200 == 1280×800 symptom.
6. Realistic best case with the five proposals below: **~9 ms/frame ≈ 110 fps**. **Sub-8.3 ms
   (120 fps) is possible but not likely** from these five alone; it needs the bind-group fix to
   land *and* a sixth change that removes a whole class of per-frame work (empty phases/views,
   or the 4 compute encoders merged into one).

---

## 1. How these numbers were produced (and their error bars)

* Symbols: `sample` gives Rust v0 (`_R…`) mangled names. No `rustfilt`/`llvm-cxxfilt` on the box
  handles v0, so I built `rustc-demangle 0.1.27` from crates.io into `/tmp/rd/dm` with plain
  `rustc` (**no cargo, no repo target dir touched**) and demangled all 1989 unique symbols.
* **208 of 1989 symbols (10 %) do not demangle**: `sample` truncates very long monomorphised
  names (`…  (in nvforever) + 228,256  [0x108a7f734,0x1`). They carry **771 / 3033 = 25 % of
  busy samples**. I attribute those by scanning the mangled text for `<len><crate>` tokens
  (`…11bevy_render…`, `…9wgpu_core…`), which is reliable for the crate, not for the function.
* Tree reconstruction: depth from the glyph prefix (`(len(prefix)-4)/2`), self time =
  `count − Σ children`, stop before `Total number in stack` (that section otherwise gets
  glued onto the last thread and fabricates a 6.5-core phantom thread — I hit this).
* "Busy" = self samples whose leaf is not a known wait (`__psynch_cvwait`, `semaphore_wait`,
  `mach_msg2_trap`, `__workq_kernreturn`, `nanosleep`, `pthread_cond_wait`, …).
  **Busy total = 3033 ms over 1482 ms wall = 2.05 cores.**
* Percentages below are of busy (3033) unless marked `%wall` (of 1482).
* No line info (`debug=0`), so inlined frames collapse and `malloc`/`memmove` are charged to
  whichever wgpu/Bevy frame called them.

Demangler: `/tmp/rd/dm`; parser: `/tmp/parse.py` (rows in `/tmp/rows.json`).

---

## 2. Threads — who is actually running

| thread | self ms | in waits | busy | busy % of 1482 | top busy frame |
|---|---:|---:|---:|---:|---|
| Compute Task Pool (1) | 1482 | 894 | **588** | 40 % | `prepare_preprocess_bind_groups` |
| Compute Task Pool (3) | 1482 | 912 | **570** | 38 % | same |
| Compute Task Pool (0) | 1482 | 925 | **557** | 38 % | same |
| Compute Task Pool (2) | 1482 | 976 | **506** | 34 % | same |
| **main thread** | 1482 | 1163 | **319** | 22 % | ECS executor, encoder finish |
| Render thread | 1482 | 1184 | **298** | 20 % | `Queue::submit`, submit waiting |
| audio IOThread | 1482 | 1433 | 49 | 3 % | `rodio` sample-rate convert |
| Metal CommandQueue/Dispatch | 212+43 | 207 | 48 | — | driver |
| gpu poll | 1482 | 1444 | 38 | 3 % | `Device::poll` every 1 ms |
| lodgen 0/1, IO pool, async compute, gilrs, NVF Read Pool, rayon, … | 1482 each | 1482 | **0** | 0 % | all parked |

There are **42 threads and 31 of them are parked for the whole window**. The four Compute Task
Pool threads carry 2221 of 3033 busy ms (73 %): the frame is *parallel*-bound on the render
sub-app's worker tasks, not on one main thread. Main thread breakdown (319 ms):
`SubApps::update` plumbing 130, `CommandEncoder::finish` 47,
`wgpu_hal::metal::CommandEncoder::update_bind_group_state` 17, `extract` 14, winit event
dispatch 14, `fnv_nif::anim::TransformTrack::rotation_at` 12, `BlendPlayer::sample` 5.

---

## 3. Where the CPU goes, by module (busy self, merged with the crate-token attribution)

| ms | %busy | module |
|---:|---:|---|
| ~623 | 20.5 | **bevy render crates** (pbr, render, core_pipeline, camera, mesh, material, ui_render) |
| ~613 | 20.2 | **wgpu** (core 451, hal 132, frontend 8, types 22) |
| ~364 | 12.0 | **bevy_ecs / app / tasks / transform** |
| 239 | 7.9 | **malloc** (`_xzm_xzone_malloc_tiny` 89, `_xzm_free_main` 73, `_malloc_zone_malloc` 17, `_free` 17, `_realloc` 7) |
| 225 | 7.4 | **Metal driver (AGX/Metal/IOGPU)** |
| 116 | 3.8 | async plumbing (async_task, async_executor, futures_lite, parking) |
| 105 | 3.5 | kernel / pthread (incl. lock contention: `__psynch_mutexdrop` 44, `pthread_mutex_trylock` 43, `pthread_mutex_unlock` 34) |
| 95 | 3.1 | `memmove` / `memset` |
| 92 | 3.0 | core/std/alloc |
| ~128 | 4.2 | **NVForever code** (nvforever 60 + fnv_nif 35 + nvf_play 15 + nvf_assets 10 + …) |
| 48 | 1.6 | macOS frameworks (winit/AppKit) |
| ~44 | 1.5 | `objc_msgSend` trampolines |
| ~95 | 3.1 | `<deduplicated_symbol>` / `???` |

**Render + driver + wgpu ≈ 48 % of all busy CPU. Game simulation (all of `nvforever`, `nvf_*`,
`fnv_*`) ≈ 4 %.** Anything you optimise in gameplay code is fighting over 4 % of the machine.

## 4. Heaviest leaf frames (self, busy only, process-wide)

| ms | %busy | leaf |
|---:|---:|---|
| 89 | 2.9 | `_xzm_xzone_malloc_tiny` |
| 73 | 2.4 | `_xzm_free_main` |
| 68 | 2.2 | `<deduplicated_symbol>` (truncated monomorphisations) |
| 68 | 2.2 | `_platform_memmove` |
| 44 | 1.5 | `__psynch_mutexdrop` (executor lock contention, real CPU) |
| 43 | 1.4 | `pthread_mutex_trylock` |
| 38 | 1.3 | `wgpu_core::device::queue::Queue::submit` |
| 34 | 1.1 | `pthread_mutex_unlock` |
| 31 | 1.0 | `MTLResourceListAddResource` |
| 30 | 1.0 | `bevy_ecs::…::Context::tick_executor` |
| 29 | 1.0 | `async_task::raw::RawTask<…>` |
| 26 | 0.9 | `wgpu_hal::metal::device::Device::create_bind_group` |
| 24 | 0.8 | `wgpu_core::device::resource::Device::create_bind_group` |
| 23 | 0.8 | `futures_lite::future::Or<… TaskPool::new_internal …>` |
| 22 | 0.7 | `fnv_nif::anim::BSplineChannel::eval_component` |
| 21 | 0.7 | `wgpu_hal::metal::command::CommandEncoder::update_bind_group_state` |
| 20 | 0.7 | `async_task::task::Task<Result<(), Box<dyn Any>>>::drop` |
| 20 | 0.7 | `Vec<Entity>::extend_desugared` (query iteration) |
| 19 | 0.6 | `bevy_mesh::skinning::entity_aabb_from_skinned_mesh_bounds` |
| 18 | 0.6 | `wgpu_core::track::buffer::BufferUsageScope::merge_bind_group` |
| 17 | 0.6 | `UnsafeWorldCell::get_resource_mut_by_id` |

The leaf distribution is **flat** (max 2.9 %) — there is no one hot loop. The cost lives in
*repeated small units*: bind groups, allocator calls, locks, `objc_msgSend`, `memmove`. That is
the signature of per-object/per-pass CPU render plumbing, not of an expensive algorithm.

---

## 5. The money table — per frame (89 frames assumed)

Inclusive counts, outermost occurrence per stack, all threads. `%wall` = share of the 1482 ms.

| ms/frame | ms(incl) | %wall | what |
|---:|---:|---:|---|
| **5.36** | 477 | 32.2 | `bevy_pbr::render::gpu_preprocess::prepare_preprocess_bind_groups` (one system, **serial**) |
| 4.87 | 433 | 29.2 | of which: `wgpu … create_bind_group` (all call sites) |
| 1.02 | 91 | 6.1 | … of which the actual `wgpu_hal::metal::Device::create_bind_group` (only ~21 %!) |
| **5.98** | 532 | 35.9 | `wgpu_core … CommandEncoder::finish` (all encoders, spread over 4 workers) |
| 2.26 | 201 | 13.6 | `wgpu_core::command::pass::flush_bindings_helper` (nested in the two above) |
| 2.02 | 180 | 12.1 | `wgpu_core::command::render::encode_render_pass` |
| 0.92 | 82 | 5.5 | `MTLResourceList*` bookkeeping |
| 0.90 | 80 | 5.4 | `Queue::submit` |
| 0.78 | 69 | 4.7 | `BinnedRenderPhase::<*>::render` (draw submission) |
| 0.72 | 64 | 4.3 | `RenderCommandState` (per-draw state changes) |
| 2.20 | 196 | 13.2 | `propagate_parent_transforms` |
| 1.16 | 103 | 7.0 | `mark_dirty_trees` |
| 0.80 | 71 | 4.8 | `check_visibility*` (ranges + CPU culling) |
| 0.58 | 52 | 3.5 | `MaterialBindGroupAllocator::prepare_bind_groups` (non-bindless path) |
| 0.58 | 52 | 3.5 | `prepare_material_bind_groups<M>` ×4 material types |
| 0.51 | 45 | 3.0 | `extract_meshes_for_gpu_building` |
| 0.53 | 47 | 3.2 | bevy_ui: `measure_text_system` + `prepare_uinodes` |
| 0.22 | 20 | 1.3 | `MeshAllocator::allocate_meshes` |
| 1.5 | 136 | 9.2 | **all actor animation** (`nvf_assets::anim_play` under `fnv_nif::anim`) |
| 1.38 | 123 | 8.3 | `nvforever::locomotion::drive` (the system that owns the above) |
| 0.44 | 39 | 2.6 | `nvforever::gpu_poll` (1 ms poll loop, own thread) |
| 0.55 | 49 | 3.3 | audio thread (`rodio` rate conversion), own thread |

Sanity checks that the 89-frame scaling is right:

* `CommandEncoder::finish` → **6.0 ms/frame summed**; the project's own Windows measurement for
  Goodsprings is "finishing costs about 4–5 ms a frame summed over the compute threads"
  (`docs/design/frame-rate-audit.md` §5, "What the submission costs").
* `Queue::submit` → **0.90 ms/frame**; the same table says 0.66 ms after the gpu-poll thread.
* `Device::create_bind_group` → the same doc says **1.0 ms/frame** on Vulkan/Windows.
  We measure **4.87 ms/frame**. That 5× is the Metal-specific finding of this profile.

Wall split: main thread inside `SubApps::update` 756/1482 = **51 %**; render thread inside the
render sub-app 1338/1482 = **90 %**. Pipelined rendering overlaps them, so the render path is
the long pole at ≈ **15 ms/frame**, i.e. ~66 fps uncapped and ~1.6 ms of vsync headroom.

---

## 6. The two big sinks, in the source

### 6.1 `prepare_preprocess_bind_groups` — 5.36 ms/frame, one serial system

`engine/vendor/bevy_pbr/src/render/gpu_preprocess.rs:2197`

```
for (view_entity, view) in &views {                       // :2234
    for (phase_type_id, phase_instance_buffers) in phase_instance_buffers {   // :2238
        create_bin_unpacking_bind_group(…)                // :3419 → create_bind_group
        create_uniform_allocation_bind_group(…)           // :3554 → create_bind_group
    }
}
```

Each bind group is thrown away at the end of the frame (`ViewPhaseBinUnpackingBindGroups` is a
component re-inserted by `Commands`; 9 samples land in its `drop_glue` → `bind_group_drop`). The
entries are `job.render_binned_mesh_instance_buffer.as_entire_binding()`,
`work_item_buffer`, `bin_metadata_buffer`, … — buffers taken from the frame ring, so the buffer
identity **and** the uniform offset change every frame (`BufferBinding { offset:
job.bin_unpacking_metadata_index.uniform_offset() }`, :3442 and :3581). There is nothing
cacheable about that as written.

Where the 477 samples sit (self time inside the subtree): allocator 85 (18 %),
`wgpu_hal::metal::Device::create_bind_group` 22, wgpu-core entry building/validation 26,
`WeakVec::push` 10, `create_buffer_binding` 9, `BufferUsageScope::merge_bind_group` 18,
`BindGroupLayoutCache::get`/`Registry::get` 12, `Arc`/entry drops 7, `memmove`/`memset` 8.

So this is **not** a Metal-driver problem: 79 % is wgpu-core bookkeeping + `malloc` for a
handful of 4–5-entry bind groups. Per bind group that is 130–270 µs depending on how many
(view × phase) pairs Goodsprings has — an order of magnitude more than a cached layout and five
entries should cost. **The bind-group count is the lever**: with 5 views (main + 4 cascades) ×
2–4 phases × 2 bind-group kinds, a large fraction of the pairs are for phases that have nothing
to draw at that view.

### 6.2 Encoder finishing — 5.98 ms/frame of CPU, ~1.5 ms of wall

`engine/vendor/bevy_render/src/renderer/render_context.rs:93` (`EarlyFinish`), `:263`
(`finish_parallel`), driven from `submit_pending_command_buffers`
(`bevy_core_pipeline 0.20.1 src/schedule.rs:270`). NVForever's own patch already finishes
encoders on the compute threads as their system ends (`vendor/README.md`, "Early finishing of
command encoders"), which is why this is spread over 4 threads (89/77/61 samples) instead of
sitting on the render thread. Inside `CommandEncoder::finish`: compute-pass encoding 29 +
13 + 12, `flush_bindings` → metal `set_bind_group` 13–15, `encode_render_pass` 10–12.
`EarlyFinish::wait` (cond_wait) is the render thread paying for the slowest encoder.

---

## 7. NVForever-side entries (top of *our* code, source read)

Total our-code CPU: **603/3033 = 20 %** has one of our crates on the stack; leaf-level it is
**~128 samples (4.2 %)**. Ranked:

| ms(incl) | samples | entry | what it does per frame |
|---:|---:|---|---|
| 1.38 | 123 | `nvforever::locomotion::drive` (`engine/nvforever/src/locomotion.rs:937`) | Collects every actor into a `Vec` (`:945`), then `par_chunk_map_mut` over `DRIVE_CHUNK` (`:958`), `drive_one` per actor: clip selection, blend, bone sampling, then writes each bone `Transform` with `set_if_neq` (`:962`). The `Vec`-of-items + `written` `Vec<bool>` + per-chunk `Vec` scratch are allocated every frame (`:945`, `:948`, `:952`). Expected per-frame work; allocation is avoidable. |
| 1.53 | 136 | `nvf_assets::anim_play::BlendPlayer::sample/_into/step` (`engine/nvf-assets/src/anim_play.rs:1094,1230`, `:548`) | The actual clip blending + bone extraction under `drive`. |
| 0.76 | 68 | `fnv_nif::anim::BSplineChannel::eval_component` (`crates/fnv-nif/src/anim.rs:191`), `TransformTrack::rotation_at` (`:369`), `sample_quat_keys` (`:464`) | B-spline key evaluation per bone per frame. `rotation_at` alone is 43 samples = 0.48 ms/frame. Real work, but `drive`'s query (`locomotion.rs:939`, `Query<ActorAnimParts>`) has no view/visibility filter, so every actor in the cell is sampled every frame. |
| 0.58 | 52 | 4 × `prepare_material_bind_groups<M>` + `MaterialBindGroupAllocator::prepare_bind_groups` (`engine/vendor/bevy_render/src/material_bind_groups.rs:2472`) | Non-bindless path: any material that changed gets `create_buffer_init` + `create_bind_group`. Fires every frame because hour-driven/animated `NifSurface` materials change every frame (comment at `engine/nvf-assets/src/nif_material.rs:397-404`). |
| 0.25 + 0.18 | 22+16 | `check_entities_needing_specialization<…ExtendedMaterial<StandardMaterial, NifSurface>>`, `mark_meshes_as_changed_if_their_materials_changed` | Per-mesh scans that exist because materials/bind groups are per-material. |
| 0.21 | 19 | `bevy_mesh::skinning::entity_aabb_from_skinned_mesh_bounds` (leaf self; inside `update_skinned_mesh_bounds`, 12 samples inclusive) | Skinned bounds recompute per animated mesh. |
| 0.07 | 6 | `nvforever::eye_adapt::mask_pass` | NVForever's own render pass; cheap, it returns early when idle. |
| 0.07 | 5 | `nvforever::actor_materials::pose` | Writes per-actor material values → feeds the material churn row above. |
| 0.03–0.05 | 2–4 each | `nvforever::lod::update_lod`, `foot_ik::place`, `treelod::update_distant_trees`, `grass::cull`, `draw_distance::apply_ranges`, `weapons::WeaponHold::set_layers`, `fnv_nif::anim` consumers | All ≤ 0.05 ms/frame. Not worth touching. |

**Anomaly check:** nothing in our code is doing obviously wrong per-frame work. The one that
smells is the material pipeline: `actor_materials::pose` → material asset changed → per-frame
`prepare_material_bind_groups` + `prepare_erased_assets` + re-specialisation + `create_buffer_init`
for *each* touched material, because bindless is off. That is category (a) below.

---

## 8. The bindless hypothesis, on the evidence

**What the commit did** (`1b75f5d`, and the file it touched):
`engine/nvforever/src/dlss/mod.rs` `render_plugin()` set
`disabled_features = TEXTURE_BINDING_ARRAY | BUFFER_BINDING_ARRAY` on Apple after first setting
those features on. The reason given: wgpu-core's `BindingTypeMaxCountValidator::validate_binding_arrays`
(`wgpu-core-30.0.1 src/binding_model.rs:626`) rejects a *layout* that has both a bindless array
and a plain uniform buffer, and a non-bindless extension material mixed with a bindless base
produces exactly that layout.

**State of the tree (this moved twice while I was reading it — re-check before acting).**
For ~10 minutes (03:16–03:26) the working tree *un-did* the disable: `render_plugin()` dropped
`disabled_features`. At **03:26 `engine/nvforever/src/dlss/mod.rs` was restored to HEAD**, so as
of this writing bindless is **still off on Apple**, matching the profiled binary. What *does*
remain uncommitted is the other half of the fix — the two extension materials now ask for 64
slots on Apple instead of 512: `engine/nvf-assets/src/nif_material.rs:414-415`
(3 textures × 64 = 192 ≤ Metal's 1024 `max_binding_array_sampler_elements_per_shader_stage`) and
`engine/nvforever/src/terrain.rs:181-182` (13 × 64 = 832). In other words the piece that makes
the two materials fit at 64 slots is in place; the one-line `disabled_features` removal is not,
and it is the whole of proposal #3 below. (Another agent's `reports/bindless-layout.md`,
03:15, is earlier than the revert — read it with the same caveat.)

**What the profile says about the cost of bindless-off:**

| path | samples | %busy | ms/frame |
|---|---:|---:|---:|
| material bind groups, per frame (4 types + allocator) | 52 + 52 | 3.4 % | 1.16 |
| `check_entities_needing_specialization` + `mark_meshes_as_changed…` | 38 | 1.3 % | 0.43 |
| `prepare_erased_assets` | 15 | 0.5 % | 0.17 |
| per-draw state changes (`RenderCommandState`, `flush_bindings_helper`, `update_bind_group_state`, `MTLResourceList*`) | 64 + 201 + 21 + 82 | — | 2.9 (mostly *not* material-related) |
| `create_bind_group` **outside** `prepare_preprocess_bind_groups` | 35 | 1.2 % | 0.39 |

The last row is the point: **398 of the 433 `create_bind_group` samples (92 %) are inside
`prepare_preprocess_bind_groups`** (bin unpacking / uniform allocation / indirect-parameter
build); the other 35 are mesh/material bind groups being built because something *changed*
(`prepare_mesh_bind_groups` 7, the material path above, and 24 inside unnamed systems).
Material bind groups are created on *change*, not per draw, and non-bindless material changes
cost ~1.2 ms/frame total. The extra draw-call cost of losing bindless — more bins, more
`set_bind_group` — is real but is buried in the 2.9 ms "per-draw state changes" line, which also
contains the *bindless* per-draw `MeshViewBindGroup` work and cannot be separated by sampling.

**Verdict:** bindless-off is worth **~0.5–1.5 ms/frame** (≈ 5–9 % of the frame), not the 8 ms the
hypothesis needs. It was the right thing to fix, it is already fixed in the tree, and it will not
move the frame time on its own. The 5.4 ms/frame log-jam in `create_bind_group` has nothing to do
with textures and survives bindless being on. **Do not spend more time on bindless as a CPU lever
— spend it on `prepare_preprocess_bind_groups`.**

Caveat worth one run: if re-enabling bindless *also* changes the number of render phases that
survive binning, the 5.4 ms could move indirectly. Measure, don't argue.

---

## 9. Top 5 optimisations, ranked by expected win / risk

### 1. Stop rebuilding GPU-preprocess bind groups for (view × phase) — `create_bind_group` 5.4 ms/frame
*Category (b) pre-existing Bevy hotspot. This is 3–5× the same code's cost on Vulkan and it is
the whole "resolution-independent 16.6 ms" story.*
`engine/vendor/bevy_pbr/src/render/gpu_preprocess.rs:2197` (+ `:3319`, `:3419`, `:3471`, `:3554`).
Two tiers, do the cheap one first:
* **Tier A (low risk, ~1–2 ms):** skip `(view, phase)` pairs that draw nothing. `job.bin_count`
  and `job.mesh_instance_count` are already in hand at `:3598`/`:3465`; a zero-count phase must
  not get a bind group, and `create_build_indirect_parameters_bind_groups` (`:3115`) should skip a
  view with no indirect work. In daylight Goodsprings very likely has empty alpha-mask or
  transmissive (and, for cascades, empty opaque) phases in some of the 5 views — but that has to
  be counted with `job.bin_count`, not assumed.
* **Tier B (medium risk, up to 5 ms):** give those buffers a stable identity (persistent
  per-view/per-phase buffer instead of a frame-ring slice) and cache the bind group keyed by
  `(view, phase, bind-group-kind)`; a cached hit is a `HashMap` lookup instead of validation +
  `malloc` + `MTLBuffer` argument encoding. Restrict to Metal first if you want to keep upstream
  diffs small.
Validate with the `Device::create_bind_group` count in the perf overlay before/after. Target:
477 samples → <150 (tier B) or <330 (tier A); anything less than a halving is a bug.

### 2. Cut encoder count / encoder-finish work — 6.0 ms CPU, ~1–1.5 ms wall
*Category (b) pre-existing.* `engine/vendor/bevy_render/src/renderer/render_context.rs:93,263`;
`bevy_core_pipeline-0.20.1 src/schedule.rs:270`.
Per the vendored README this is already 0.2–0.5 ms/frame better than upstream thanks to early
finish. What is left is the per-encoder `flush_bindings → set_bind_group` and compute-pass
encoding (13–29 samples each) for ~23 encoders. Cheapest real win: one encoder for the four
indirect-parameter compute passes (`write_indirect_parameters_buffers` /
`create_build_indirect_parameters_bind_groups`) instead of four, and skip encoders for systems
that recorded nothing (an empty `CommandEncoder::finish` still costs a wgpu encoder + a tracked
command buffer in `Queue::submit`). Risk: submission ordering — must be verified against the
project's own submission-order requirement (README "Early finishing"). Expect −0.7 to −1.5 ms.

### 3. Keep bindless on Apple (already written, unmeasured) — 0.5–1.5 ms/frame
*Category (a) — a cost we caused.* `engine/nvforever/src/dlss/mod.rs` `render_plugin()` (drop the
`disabled_features` block; it is back in the file as of 03:26), with the 64-slot limits already
in the tree at `engine/nvf-assets/src/nif_material.rs:414-415`,
`engine/nvforever/src/terrain.rs:181-182`. Risk: low, but it needs one validation run with
`RUST_LOG=warn` to prove no `ContainsBothBindingArrayAndUniformBuffer` — the exact failing layout
should be named in the error if it comes back, which also tells you which extension material still
needs the 64-slot treatment. Payoff: material bind-group prep 1.16 ms + the share of per-draw
state changes that is per-bin, plus fewer bins → less `BinnedRenderPhase::render` (0.78) and less
GPU-preprocess work. Do it for its *GPU/draw* value as much as its CPU value.

### 4. Stop re-preparing materials every frame — ~1.2 ms/frame
*Category (a)/(b) mixed.* Sources: `engine/nvforever/src/actor_materials.rs` (`pose`),
`engine/nvforever/src/emittance.rs:226` ("its bindless slab is sent to the GPU again whatever was
written"), and the per-material `create_buffer_init` path in
`engine/vendor/bevy_render/src/material_bind_groups.rs:2472`.
Concrete: (i) write only the fields that actually changed (`bytes != last` check as the vendored
`RawBufferVec::write_buffer_if_changed` already does for batches, README "unchanged uploads");
(ii) group an actor's material edits into one asset change per frame instead of one per bone/limb;
(iii) with bindless back on, these edits land in a slab buffer instead of a new bind group, which
is the cheap path. Expect −0.5 to −1.0 ms.

### 5. Trim the transform/visibility sweep — 4.2 ms CPU (~1 ms wall)
*Category (b) pre-existing, partly fed by our per-frame writes.* `propagate_parent_transforms`
2.20 + `mark_dirty_trees` 1.16 + `check_visibility*` 0.80.
`propagate_parent_transforms` is inherent to animated skeletons (every bone `Transform` is
rewritten each frame by `drive`). `mark_dirty_trees` is not: it par-iters every entity with a
changed `Transform`/`GlobalTransform` membership and splits work with a `TaskPool` scope per
frame (20–28 samples per thread, 10–15 of them inside the scope spawn itself). Cheapest wins:
make `nvforever::lod::update_lod` / `draw_distance::apply_ranges` / `treelod` write a transform
only when the LOD or range actually changed this frame, and check that
`actor_feet`/`foot_ik`/`authored_pose` are not rewriting bones that `drive` already wrote
(`set_if_neq` helps only where it is used). Expect −0.5 to −1 ms, and it also removes the
`__psynch_mutexdrop`/`pthread_mutex_trylock` contention (87 samples) that the extra task scopes
cause.

**Not recommended (measurement artefacts, or not worth the risk):** the flat leaf profile
(malloc 8 %, memmove 3 %) says allocator work is a *symptom* of 1 and 4; don't chase it
separately. `gpu_poll`'s 1 ms loop costs 0.44 ms/frame on its own thread (`gpu_poll.rs:38`) —
harmless, but if you ever want the last 0.4 ms, a 2 ms period or an event-driven wait is free.
The audio thread's 0.55 ms/frame of `rodio` resampling is off the critical path.

---

## 10. Best case, and is 120 fps plausible?

Current: render path ≈ **15 ms** wall (90 % of the 16.6 ms vsync interval); 34 ms of CPU per
frame at 60 fps (2.05 cores average).

| after | render-path wall | implied fps |
|---|---:|---:|
| today (vsync off, estimated) | ~15 ms | ~66 |
| + #3 bindless (cheap, safe) | ~14 ms | ~71 |
| + #4 material churn | ~13.5 ms | ~74 |
| + #5 transforms | ~12.5 ms | ~80 |
| + #2 encoders | ~11 ms | ~90 |
| + #1 tier A (empty phases) | ~10 ms | ~100 |
| + #1 tier B (cached bind groups) | **~8.5–9 ms** | **~110–118** |

**Blunt answer: sub-8.3 ms is not plausible from these five alone.** Two things stand in the way:

1. Even after all five, ~20 ms/frame of CPU (half of today's 34 ms) is *bullet-proof
   resolution-independent render plumbing* — 23 encoders, `Queue::submit`'s barrier prep,
   per-draw `set_bind_group`/`MTLResourceList` traffic. To get under 8.3 ms you have to delete a
   whole class of it, not shave it.
2. The remaining 1.4 ms/frame of *game* code is already cheap; there is no second 5 ms hiding in
   the simulation. Speeding up `locomotion::drive` or the NIF anim sampler (4 % of CPU combined)
   cannot buy you a 2× frame time no matter how well you do it.

Realistic target: **~11 ms (90 fps)** with #1 tier A, #3 and #4; **~9 ms (110 fps)** with tier B as
well. A credible path to <8.3 ms exists but needs *one more structural change* on top: either
collapse the four indirect-parameter compute encoders and the empty-pass encoders into one
command buffer per view (Bevy patch, high risk), or make Bevy's per-view/per-phase preprocess
buffers persistent so that ~20 bind groups and ~23 encoders per frame become a handful. That is
a 2–3 week upstream-quality change, not a tuning pass.

---

## 11. Measurement artefacts to fix before trusting any frame number

1. **16.6 ms is vsync.** `PresentMode::AutoVsync` is the default (`main.rs:1494` only switches to
   `AutoNoVsync` when `--log-frame-times` is passed; `frame_pace.rs:317` switches it from the
   pacing settings). Every "320×200 costs the same as 1280×800" observation is compatible with
   *both* a CPU bound and a 60 Hz cap — and this profile shows 22–41 % per-thread utilisation, so
   the cap is doing part of the work. **Re-measure with `--log-frame-times` (uncapped) or with
   vsync off in the settings**; that is the only number that says whether you are at 15 ms or
   8 ms of real work.
2. **`sample` truncates symbols**; 10 % of unique names (25 % of busy samples) are unreadable. For
   a CPU analysis of this codebase, take a second profile with `debug = "line-tables-only"`
   (which `engine/Cargo.toml` already has — the shipped binary evidently does not) and/or run the
   in-engine perf overlay / `NVF_PLAY_TEST_PROFILE` spans, which name every system and encoder.
3. **`Thread_<multiple>` rows** merge identical worker stacks; thread-level attribution for the
   Metal dispatch queues is approximate.
4. **No GPU trace here.** Everything above is CPU. The 2 ms/frame of `CommandEncoder::finish`
   compute-pass encoding and 0.9 ms `Queue::submit` suggest the GPU side is not idle either, but
   this profile cannot prove GPU time. If the uncapped run comes out at ~15 ms, get an
   Instruments Metal System Trace before doing #1 tier B — you may find the GPU is the wall.

### Reproduction

```
# demangler (built once, no cargo, no repo target dir):
#   rustc -O --edition 2021 -o /tmp/rd/dm /tmp/dm.rs   # #[path] mod of rustc-demangle-0.1.27/src/lib.rs
python3 /tmp/parse.py      # -> /tmp/rows.json (threads, self/inclusive per frame, demangled)
```
