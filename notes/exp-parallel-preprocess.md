# Radical experiment: make render prep scale across cores (Sodium-style)

Target: the 1280x800 Goodsprings frame in the CPU profile (89 frames, 1.48 s window), where
`bevy_pbr::gpu_preprocess::prepare_preprocess_bind_groups` is **one serial system taking
5.36 ms/frame (32 % of wall)**, 4.87 ms of it in `wgpu::Device::create_bind_group` and only
21 % of *that* in the Metal HAL call. Bindless is worth ~1 ms and is not touched here.

Machine: M2 Pro, 10 cores. The system uses one of them.

Patch: `reports/patches/preprocess.patch` — three cumulative steps, in the order of the brief:

| step | the brief's option | hunks | file |
|---|---|---|---|
| A | (a) skip empty (view, phase) / phase | 1-5 | `bevy_pbr/src/render/gpu_preprocess.rs` |
| B | (b) cache bind groups keyed by buffer identity | 6-26 | same |
| C | (c) persist rather than rebuild per frame | 27-30 | `bevy_render/src/render_resource/buffer_vec.rs` |

Validated: `git apply reports/patches/preprocess.patch` from the repo root applies all 30 hunks to
a pristine checkout and reproduces the edited files byte for byte; each step also applies on its
own on top of the previous one, so measure them one at a time with

```
git apply reports/patches/preprocess.patch            # all three
head -300 reports/patches/preprocess.patch | git apply # step A only
head -940 reports/patches/preprocess.patch | git apply # A + B
```

Nothing in the patch changes what is recorded or the order it is recorded in.

Options are presented cheapest-risk-first, as asked: §2 = (a) skip empty, §3 = (b) cache,
§4 = (c) persist. §5-§7 are the parallelisation plan, the encoder problem and the staging that
follows.

---

## 0. Verdict, in one table

| # | change | CPU saved on the render thread | wall saved | risk of visual corruption | effort |
|---|---|---:|---:|---|---|
| **B** | **cache the bind groups, keyed by what they bind** (the "persist" option (c) is what makes this hit) | **−3.2 … −4.4 ms** | **−3.2 … −4.4 ms** | low, if the key is complete (it is, see §3.5) | half a day |
| A | skip `(view, phase)` / phase pairs with nothing to draw | −0.3 … −1.0 ms | same | none (a skipped dispatch is a no-op dispatch) | 30 min |
| C | stop reallocating buffers on every new maximum (stable buffer identities) | −0.1 … −0.3 ms steady, **removes 3-5 ms spikes** | same | none | 1 h |
| §6 | fewer command encoders (merge the back-to-back compute systems, 5 → 2, and drop empty ones) | −0.6 … −1.0 ms | −0.5 … −1.0 ms | ordering only, no pixels | 1-2 days |
| §5 | parallelise what is left over (below) | −0.3 … −0.5 ms after B, −2.5 … −3.5 ms *instead of* B | same | none | 1-2 days |
| §7 | stage 2: work-item count as an immediate → the preprocess bind groups become cacheable too, and nothing at all is created per frame | −0.6 … −1.2 ms beyond B | same | low; a missing `set_immediates` is a loud wgpu validation error | 1 day |

**If you only do one thing: B.** It is 80 % of the win, it needs no schedule change and no
threading, and it turns a 5.36 ms system into ~0.5 ms. A is a freebie to land first because it
shrinks B's blast radius; C is what keeps B's hit rate near 100 %.

Predicted render-path wall (today ≈ 15.0 ms = 1338 samples / 89 frames):

| after | render path | implied fps (vsync off) |
|---|---:|---:|
| today | 15.0 ms | ~66 |
| + A | 14.4 ms | ~69 |
| + B | **11.3 ms** | **~88** |
| + C | 11.1 ms | ~90 |
| + encoders (§6) | 10.3 ms | ~97 |
| + parallelism (§5) | 10.0 ms | ~100 |
| + stage 2 (§7) | 9.3 ms | ~107 |

Caveat that matters for every number below: `PresentMode` is `AutoVsync`
(`engine/nvforever/src/main.rs:1494`, `frame_pace.rs:317`), so as long as the render path is
under 16.6 ms the *frame* stays 60 fps and these gains show up as headroom and fewer hitches,
not as fps. Measure with `--log-frame-times`.

---

## 1. Why `prepare_preprocess_bind_groups` is serial today

Five separate reasons, all in the source:

**(1) It is literally one system with two `for` loops.** `gpu_preprocess.rs:2197` (declaration),
`:2234` `for (view_entity, view) in &views`, `:2238` `for (phase_type_id,
phase_instance_buffers) in phase_instance_buffers`, then a second pass at `:2346`
`for (_, view) in &views`. Bevy's scheduler parallelises *systems*; nothing inside a system is
split. Every `create_bind_group` below happens on whichever single thread got the system.

**(2) Its outputs are `&mut` resources**, so not only is it serial, it also cannot overlap with
anything else that wants them:

```rust
    mut bin_unpacking_bind_groups: ResMut<BinUnpackingBindGroups>,        // :2212
    mut uniform_allocation_bind_groups: ResMut<UniformAllocationBindGroups>, // :2213
```

plus `commands: Commands` (`:2198`), which is a deferred world access.

**(3) The unit of work is "one small bind group, many times".** Per frame:

| site | bind groups per frame | code |
|---|---:|---|
| preprocess, frustum culling (2 per view×phase with multidraw batch sets) | `2 × pairs` | `:2979` (`create_bind_group` at `:3004`), `:3038` (`:3063`) |
| bin unpacking (1 per multidraw batch set) | `#jobs` | `:3419` (`:3428`) |
| uniform allocation (1 per multidraw batch set) | `#jobs` | `:3554` (`:3563`) |
| indirect-parameter reset/build (≤4 per phase) | `≤4 × phases` | `:3134`, `:3154`, `:3182`, `:3248` |

`wgpu_core::device::Device::create_bind_group` (`wgpu-core-30.0.1/src/device/resource.rs:3368`)
is dominated by per-call overhead, not by data: it validates every entry against the layout,
does `label: desc.label.to_string()` (`:3610`, a `String` malloc), allocates
`dynamic_binding_info`, `late_buffer_binding_sizes` (a `FastHashMap`), `BindGroupStates`, five
`Vec`s of `hal_entries`/`hal_buffers`/…, then an `Arc<BindGroup>`, then takes
`buffer.bind_groups.lock()` **once per buffer bound** (`:3623`, `:3627`) to push a `Weak`. The
Metal HAL call is 21 % of it. That is exactly the profile's shape (allocator 18 %, wgpu-core
entry building/validation, `WeakVec::push`, `memcpy`).

**(4) Every one of those bind groups is thrown away again at the end of the frame.** Not because
the buffers changed (see §3.1 — they mostly didn't), but because the code unconditionally
overwrites the table entries:

- `bin_unpacking_bind_groups.insert(key, …)` (`:3370`), `uniform_allocation_bind_groups.insert`
  (`:3498`) — `insert` drops the old value and its `BindGroup`s (the profile sees it as
  `bind_group_drop` under `drop_glue`);
- `commands.entity(view_entity).insert(PreprocessBindGroups(bind_groups))` (`:2325`) — every
  frame, so the view entity's `PreprocessBindGroups` component is replaced (archetype move +
  drop of up to 4 `BindGroup`s) even when nothing about it changed;
- `commands.insert_resource(build_indirect_parameters_bind_groups)` (`:3314`) — the whole
  per-phase table is replaced every frame.

**(5) It is on the critical path by construction.** It runs in
`RenderSystems::PrepareBindGroups` (`:535`; set declared in
`engine/vendor/bevy_render/src/lib.rs:228`), the last prepare set before
`RenderSystems::Render` (`:231`). It runs *after* every buffer is final
(`PrepareResourcesFlush`, `:226`), and nothing may start using its tables until it returns.
Nothing else in `PrepareBindGroups` can absorb the latency: `prepare_material_bind_groups` and
friends run *beside* it, so 5.36 ms of this system is 5.36 ms of the render thread's wall.

For scale: present-mode ≤ 16.6 ms, render path ≈ 15 ms, so this one system is a **third of the
render thread's budget**.

---

## 2. Option A — skip the `(view, phase)` pairs (and phases) that have nothing to draw

### Why there is anything to skip

The phase tables are **recycled**, not rebuilt: `collect_buffers_for_phase`
(`batching/gpu_preprocessing.rs:2611`) `mem::take`s the per-phase struct, inserts it into the
global table and hands the *previous* global struct back to the per-phase resource
(`:2629-2650`). So a phase that had indirect draws last frame still has allocated
`batch_sets`/`metadata`/`data` buffers this frame even if it has nothing — and
`batch_sets_buffer()` / `metadata_buffer()` return `Some` for them.

`create_build_indirect_parameters_bind_groups` (`:3115`) iterates **every registered phase**
(`:3126`, `indirect_parameters_buffers.iter()`) and creates up to four bind groups per phase
from buffers that merely exist. Bevy registers nine binned/sorted phases
(`bevy_pbr/src/render/mesh.rs:185-191`: `Opaque3d`, `AlphaMask3d`, `Shadow`,
`Opaque3dDeferred`, `AlphaMask3dDeferred`, `Transmissive3d`, `Transparent3d`;
`prepass/mod.rs:140-141`: `Opaque3dPrepass`, `AlphaMask3dPrepass`). Goodsprings at noon draws
`Opaque3d`, `AlphaMask3d`, the two prepass phases and `Shadow` — the rest exist as tables with
allocated buffers and cost 4 bind groups each for nothing.

The honest emptiness test already exists and is already used for the *dispatch*:
`MeshClassIndirectParametersBuffers::batch_count()` (`:1532`), cleared every frame by
`clear()` (`:1537`) and filled by the batcher (`:1209`, `:1251`). It is the number of indirect
draw parameters the batching allocated for that phase *this frame*.

### The patch (hunks 1-5 of `preprocess.patch`)

1. `create_build_indirect_parameters_bind_groups` (`:3126`): `continue` unless
   `indexed.batch_count() + non_indexed.batch_count() > 0`.
2. `create_bin_unpacking_bind_groups` (`:3370`) and `create_uniform_allocation_bind_groups`
   (`:3498`): build the vectors first, and don't insert an entry when both are empty (the
   dispatch loops look the entry up and skip a pair that has none — `:766`, `:666` — so an
   empty entry only costs an insert and a `Vec` allocation).
3. `prepare_preprocess_bind_groups` (`:2367`): `retain` both tables by the live keys in
   `scene_unpacking_buffers.view_phase_buffers`. Without this the two tables grow with every
   view that ever existed (`insert`s are only ever *overwritten*, never removed), and a dead
   view's bind groups keep its buffers alive.

Note what this does **not** skip: the per-job bind groups (bin unpacking, uniform allocation)
are built only for batch sets that exist, i.e. they have ≥1 bin by construction
(`write_binned_instance_buffers`, `:2989-3020`; a batch set is created from a mesh). There is no
dead work there.

### Expected saving

`D = ≤4 × (phases with zero batches)`. Goodsprings has ~4-6 such phases out of 9 (`Deferred` ×2
are never used; `Transmissive3d` rarely; `Transparent3d` has no multidraw batch sets, so its
buffers are usually never allocated and it is already free; a held shadow cascade can empty
`Shadow`'s batch list — NVForever's `HoldDirectionalShadowMaps`, `light.rs:2990`).

That is 8-24 calls out of an estimated 100-120, of which A removes maybe 4-12 → **0.2-0.5 ms**
if 1-3 phases are empty, up to ~1.0 ms if several are. Do not budget 2 ms for this: A is cheap
because it is small, not because it removes a class of work.

### Risk

Zero for A's emulation of "dispatch 0 workgroups". The one case to keep straight: never skip a
`reset_indirect_batch_sets` for a class that still has **batch sets** (`batch_set_count() > 0`),
because `multi_draw_indirect_count` reads a stale count from the buffer otherwise
(`reset_indirect_batch_sets.wesl:19-27`). `batch_count() == 0` implies
`batch_set_count() == 0` (a batch set allocates a batch in the same call, `:1209`), so the test
is safe as written; if you want belt and braces, test both.

---

## 3. Option B — cache the bind groups by what they bind

### 3.1 The finding that makes this work: there is no frame ring

The brief (and the previous report) say the bind groups bind "frame-ring slices" and are
therefore uncacheable. **That is not what this code does.** Checked end to end:

* There is no `FRAMES_IN_FLIGHT` / ring buffer anywhere in `bevy_render` or `bevy_pbr`
  (grep: no hits in either vendored crate; `wgpu` 30 has no automatic ring either).
* `current_input_buffer` / `previous_input_buffer` are two *stable* buffers, not two slots of a
  rotating set: `InstanceInputUniformBuffer` holds an `AtomicSparseBufferVec`
  (`batching/gpu_preprocessing.rs:315`, `:320`) and `PreviousInstanceInputUniformBuffer` an
  `AtomicRawBufferVec` (`:442`),
  and `Previous…::clear()` only resets an atomic length (`:491-493`) — "Don't actually clear the
  underlying buffer out".
* Every per-phase buffer (`data_buffer`, `work_item_buffers`, `late_*_indirect_parameters_buffer`)
  is *recycled across frames* by the `mem::take`/swap in `collect_buffers_for_phase` (`:2611`,
  `:2629-2650`), and the buffer Vecs only reallocate when the item count grows:
  `UninitBufferVec::reserve` (`buffer_vec.rs:819`) and `PartialBufferVec::reserve` (`:909`)
  return early while `capacity <= self.capacity`.
* What *looks* like a ring at the cited line is
  `BufferBinding { offset: job.bin_unpacking_metadata_index.uniform_offset() }`
  (`gpu_preprocess.rs:3442`, and `:3581`): a byte offset into **one** `RawBufferVec`
  (`SceneUnpackingBuffers::bin_unpacking_metadata`, `:1346`) that the CPU clears and refills
  every frame (`clear_scene_unpacking_buffers`, `:3082`). The offset can move because the job
  *packing order* can change, not because the buffer rotated.

So the buffers are already persistent. The bind groups are recreated because the code was
written to recreate them, not because anything forced it. A `wgpu::BindGroup` **names** buffers
and ranges; it does not snapshot their contents. Keeping one alive while the CPU rewrites the
same buffer bytes with `queue.write_buffer` is exactly what every `Material` bind group in Bevy
already does. The only thing that must not happen is the buffer *identity* changing under it,
and `BufferId` (`bevy_render/src/render_resource/buffer.rs:5`, `:20`) makes that detectable for
free.

One buffer size in this path *is* derived from per-frame data, so it is worth being precise:
`create_indirect_frustum_culling_{indexed,non_indexed}_bind_group` bind the work item buffer with
`size = len × size_of::<PreprocessWorkItem>()` (`:2997-3001`, `:3056-3059`) because
`mesh_preprocess.wesl:175` does `if (instance_index >= arrayLength(&work_items)) { return; }`.
That size changes whenever the visible mesh count changes, so *those* bind groups can only be
cached when the count is unchanged. Fixing that properly is stage 2 (§7) and is the difference
between "most bind groups cached" and "all of them".

### 3.2 What the key must contain

The key is "every buffer and slice the bind group captured". Missing one is a stale bind group,
i.e. silent visual corruption, so the patch builds the key *at the same place* as the entries and
keeps them adjacent with a comment. Per site:

| bind group | bindings that must be in the key |
|---|---|
| `unpack_bins` (`:3428`) | metadata buffer + `uniform_offset` + size; `render_binned_mesh_instance_buffer`; `work_item_buffer`; `bin_metadata_buffer`; `bin_index_to_bin_metadata_index_buffer` |
| `allocate_uniforms` (`:3563`) | metadata buffer + `uniform_offset` + size; `bin_metadata_buffer`; `indirect_parameters_metadata_buffer`; `fan_buffer` (plus `bin_count`, which is the dispatch count, not a binding) |
| indirect params (`:3134`/`:3154`/`:3182`/`:3248`) | `batch_sets_buffer`; `current_input_buffer`; `metadata_buffer`; `data_buffer`; `indirect_parameters_build_jobs.buffer()` (sliced to `size_of::<IndirectParametersBuildJob>()`); and for the non-indexed build, the metadata slice sized by `batch_count()` (note: when the count is 0 the original code passes `size: None`, i.e. "rest of buffer" — the key mirrors that, `NonZeroU64::new(0)` → entire) |
| preprocess, frustum culling (`:3004`/`:3063`) | `current_input_buffer`; `previous_input_buffer`; work item buffer **+ size**; `data_buffer`; `metadata_buffer`; `mesh_culling_data_buffer`; `visibility_ranges`; `view_uniforms` (the buffer, not the dynamic offset — the offset is passed at dispatch time, `:894`, `:949`) |
| preprocess, occlusion (`:2537` etc.) | the above **plus** `view_depth_pyramid.all_mips` (a texture view) and `previous_view_uniforms` + offset |

The last row is why the patch does not cache the occlusion-culling bind groups: a `TextureView`
has no cheap stable id in Bevy, and NVForever does not use occlusion culling anyway (no
`OcclusionCulling` component anywhere in `engine/nvforever` or `engine/nvf-play`), so the
`IndirectFrustumCulling` path is the one that runs. If occlusion culling is ever enabled, either
add it to the key via `RetainedViewEntity` + the view's depth pyramid entity or leave those four
bind groups on the old "rebuild always" path.

### 3.3 The patch (hunks 6-26)

* New `BindingKey { buffer, offset, size }` and `BindGroupKey(SmallVec<[BindingKey; 8]>)`
  (`gpu_preprocess.rs`, after the `PhasePreprocessBindGroups` enum). `buffer` is the
  `NonZero<u32>` inside `BufferId`, widened to `u64`.
* `ViewPhaseBinUnpackingBindGroup` / `ViewPhaseUniformAllocationBindGroup` gain a `key` field;
  `PhaseBuildIndirectParametersBindGroups` gains a `PhaseBuildIndirectParametersKey`.
* `create_*_bind_group` take `cached: Option<&…>`, compute the key **once**, and return
  `cached.clone()` (an `Arc` bump) when the key and the dispatch count both match.
* The per-view functions compare the whole rebuilt vector against the cached one and `continue`
  without touching the table when every entry was reused — so the old bind groups are not even
  dropped.
* `create_build_indirect_parameters_bind_groups` takes `&mut BuildIndirectParametersBindGroups`
  instead of `&mut Commands`, compares per phase, `retain`s the live phases, and the resource is
  now created once in `finish()` (`init_resource`, which works because
  `impl<T: Default> FromWorld for T`, `bevy_ecs-0.20.1/src/world/mod.rs:4079`) instead of being
  re-inserted every frame.

Layouts are deliberately *not* in the key. `PipelineCache::get_bind_group_layout`
(`pipeline_cache.rs:538`) returns from `BindGroupLayoutCache` (`:220`), which is keyed by the
descriptor and never evicted, so a layout cannot change identity while the device lives. If this
ever becomes false (device loss, a cache reset), a stale bind group is a *loud* wgpu validation
error, not a wrong image. If you want it closed, `BindGroupLayout::id()`
(`bind_group_layout.rs:22,41`) is a `BindGroupLayoutId` and can be added to the key for the price
of one Arc-guarded lookup per bind group — which is most of what we are trying to avoid, so the
patch leaves it out and this paragraph is the accepted risk.

### 3.4 Expected saving

At steady state the only work left per (view, phase) is: gather the job list, compute ~5
`BindingKey`s per job, compare, `continue`. That is pointer chasing and a few integer compares,
on the order of 0.3-0.6 µs per job.

Breakdown of the 4.87 ms (assuming ~40-45 µs per `create_bind_group`, from 100-120 calls; if the
counter says 50 calls it is ~95 µs each and every number below doubles — the ranking does not
change):

| site | calls/frame (est.) | cached? | saved |
|---|---:|---|---:|
| bin unpacking | 30-40 | yes, always (key is buffer identities + a metadata offset) | 1.3-1.8 ms |
| uniform allocation | 30-40 | yes, always | 1.3-1.8 ms |
| indirect params (after A) | 8-20 | yes, unless a phase's `batch_count()` changed (non-indexed metadata slice size) | 0.3-0.9 ms |
| preprocess (frustum) | 14 | only when the visible count is unchanged | 0-0.6 ms |
| **total** | | | **3.2-4.4 ms** |

Residual ≈ the preprocess bind groups on a moving camera + `get_bind_group_layout` for the ones
that do miss. That is the 0.5-1.5 ms left in the system.

### 3.5 Risk of visual corruption

Low, and the failure mode is "meshes drawn with the previous frame's view of a buffer", which is
what a *persistent* buffer already gives you. The specific hazards, in order of likelihood:

1. **A key that misses a binding** (e.g. a future edit adds entry 8 and forgets the key). Guard:
   keep the key immediately above the entries (as patched), and add a
   `debug_assert_eq!(key.0.len(), entries.len())` where practical.
2. **A dispatch count read from the cached struct but changed in the key's inputs** — handled by
   comparing `mesh_instance_count` / `bin_count` as well as the key.
3. **The non-indexed metadata slice size** (`batch_count() × size_of::<IndirectParametersMetadata>()`)
   — the key mirrors the `NonZeroU64`/`None` behaviour exactly.
4. **Occlusion culling** — not covered by the patch (see §3.2). Leaving that path as it was means
   the patch is silent no-op if occlusion culling is switched on.
5. **Layout identity** — see above; loud, not silent.

Validation experiment (cheap, no profiling needed): run the patch with an env switch that forces
`create_bind_group` every frame (`NVF_PREPROCESS_NO_CACHE=1`), take screenshots at the same spot
in Goodsprings and Novac, and compare with the cached run — the project already does this kind of
A/B (`docs/design/frame-rate-audit.md`, "Screenshots at Goodsprings … differ no more than two
runs"). Then check the bind-group counter (below) to confirm the hit rate.

### 3.6 Instrumentation that settles the estimate in one run

Add to `prepare_preprocess_bind_groups` (not in the patch, it is measurement only):

```rust
static CREATED: AtomicU32 = AtomicU32::new(0);
// around every create_* call site, on a miss:
CREATED.fetch_add(1, Ordering::Relaxed);
// once a second in `profile.rs`, next to `profile batches:`:
info!("preprocess bind groups: {created} created, {jobs} jobs, {pairs} (view,phase) pairs, {phases} live phases");
```

and read the number against the existing `profile batches:` line, which already prints exactly
the inputs this system consumes: `profile batches: <phase> <v> views, <m> multi-drawn sets, …`
(`engine/nvforever/src/profile.rs:24-31`, emitted from `ViewBinnedRenderPhases` for `Shadow`,
`Opaque3d`, `AlphaMask3d`, `Opaque3dPrepass`, `AlphaMask3dPrepass`, `Transparent3d`, `:354`).
`Σ <m>` over phases **is** the number of bin-unpacking and uniform-allocation bind groups;
`Σ <v>` bounds the number of preprocess bind groups (×2).

---

## 4. Option C — "persist the indirect-parameter buffers and bind groups per view/phase instead of per frame-ring slice"

### The ring does not exist (see §3.1). What does exist, and what C actually fixes

The one thing that *does* rotate identities is **`RawBufferVec`'s allocate-exactly growth policy**:

```rust
// engine/vendor/bevy_render/src/render_resource/buffer_vec.rs:183
pub fn reserve(&mut self, capacity: usize, device: &RenderDevice) {
    let size = self.item_size * capacity;
    if capacity > self.capacity || (self.changed && size > 0) {
        self.capacity = capacity;                      // <- capacity := exactly what was asked
        self.buffer = Some(device.create_buffer(... size ...)); // <- new identity
```

`UninitBufferVec::reserve` (`:819`) and `PartialBufferVec::reserve` (`:909`) do the same
(exact size on every new maximum). Consequences for this system, all of them bad:

* any buffer whose item count reaches a new maximum is reallocated → new `BufferId` → **every
  cached bind group that names it is invalidated that frame**, so B's hit rate is 0 on that
  frame and you eat the full 5 ms;
* that is exactly the shape of the hitches: a new cell, a new material, a new cascade, more
  visible meshes → a new maximum → a 5 ms spike;
* `RawBufferVec` is used for `bin_unpacking_metadata`, `uniform_allocation_metadata`,
  `batch_sets`, the direct work item buffer and the late-phase indirect parameters — so a single
  new maximum invalidates whole families of bind groups at once.

C therefore = allocate with headroom (`capacity + capacity/4 + 16`) in all three Vecs (hunks
27-30). Nothing depends on the exact capacity: `capacity()` is documented as "space before
reallocating" and no caller in `bevy_render`/`bevy_pbr` reads it for these types; the shaders
that read `arrayLength` bound their loops with a metadata count anyway
(`unpack_bins.wesl:72`, `reset_indirect_batch_sets.wesl:19` plus the dispatch count).

A "double-buffered persistent set" is **not** needed and would be wrong: double buffering exists
to let the GPU read frame N-1 while the CPU writes frame N, and Bevy gets that from
`queue.write_buffer`'s staging (wgpu copies into a staging belt with the right barriers) and from
the fact that the *indirect draw* buffers are rebuilt inside the frame's own command buffer. The
bind groups themselves are immutable objects; one set is enough.

### What is genuinely per-frame and must stay so

* The *contents* of `bin_unpacking_metadata` / `uniform_allocation_metadata` (offsets to this
  frame's packing) — rewritten every frame (`:2828-2837`) and read by the bind groups'
  *offsets*, which is why the offset is in the key.
* The indirect draw parameters and batch set counts — rebuilt by compute every frame.
* Nothing else.

### Expected saving

Steady state: 0.1-0.3 ms (a few fewer `create_buffer` + zero spikes). The real value is that it
turns B's "usually a hit" into "always a hit", and removes the 3-5 ms reallocation spikes.
**Risk: none for correctness.** Bigger buffers, same contents, and wgpu zero-initialises them
(WebGPU requirement), so the bytes beyond the written range read as zeros; every consumer either
reads an explicit count from a metadata/uniform buffer (`unpack_bins.wesl:72`) or is dispatched
with a workgroup count derived from the live length. The cost is 25 % more VRAM on these
CPU-authored buffers, and the change is global to `RawBufferVec`, which also backs sprite/UI
vertex and index buffers (`bevy_sprite_render …/render/mod.rs:389-397`) — those are drawn with
explicit counts too, and they are small. If you want to be conservative, apply the headroom only
in `UninitBufferVec::reserve` and `PartialBufferVec::reserve` (the two that back the mesh uniform
and work item buffers this system binds) and leave `RawBufferVec` alone.

---

## 5. Parallelising the remaining per-view work

### 5.1 What may be parallel, and what may not

Legal, because of where this system sits:

* `RenderSystems::PrepareBindGroups` (`lib.rs:228`) runs **before** `RenderSystems::Render`
  (`:231`), i.e. before any command encoder exists for the frame. Nothing here is recorded in
  submission order, so **the order in which bind groups are created is irrelevant**. The only
  ordering constraints are "all buffers final" (`PrepareResourcesFlush` is the set before it,
  `:226`) and "the tables are complete before `Core3d` runs".
* `wgpu::Device::create_bind_group` takes `&self` and `RenderDevice` is a `Clone` of `Arc`s, so
  it is callable from any thread. `Device` is `Send + Sync`.
* Bevy already does exactly this kind of fan-out in this crate:
  `ComputeTaskPool::get().scope(|scope| …)` in `bevy_pbr/src/render/mesh.rs:2560`, and
  `Query::par_iter()` at `mesh.rs:1835`/`:2076`.

Must stay serial:

* **Merging results.** `BinUnpackingBindGroups`, `UniformAllocationBindGroups` and the
  `BuildIndirectParametersBindGroups` table are `&mut HashMap`s. Have each task return
  `Vec<(Key, Value)>` and extend the map on one thread; that is ~100 hash inserts, ~10 µs.
* **`Commands`.** `PreprocessBindGroups` insertion is a deferred world access — collect
  `Vec<(Entity, PreprocessBindGroups)>` from the tasks and insert serially at the end. Never
  touch `Commands` from a task.
* **Nothing else in this system.**

The two things that will actually cap the speed-up are inside wgpu-core, and both are lock-based:

1. `PipelineCache::get_bind_group_layout` takes a global `Mutex`
   (`pipeline_cache.rs:542`, `bindgroup_layout_cache: Arc<Mutex<…>>`, `:253`) and hashes the
   whole `BindGroupLayoutDescriptor` on every call — **once per `create_bind_group`**. Hoist the
   ≤8 layout lookups out of the loops (or let B remove them entirely) before parallelising, or
   every task will queue on that mutex.
2. `Device::create_bind_group` pushes a `Weak` into **each bound buffer's** `bind_groups` list
   under `buffer.bind_groups.lock()` (`wgpu-core …/device/resource.rs:3623`, `:3627`). Our bind
   groups all share the same ~6 hot buffers (`current_input_buffer`, `bin_unpacking_metadata`,
   `uniform_allocation_metadata`, the per-phase metadata/data buffers), so N threads contend on
   N-of-6 locks. Expect ~3-4× on 10 cores, not 10×, and expect the allocator to be the next cap.

### 5.2 Sketch

```rust
pub fn prepare_preprocess_bind_groups(/* same params */) {
    // …single cheap serial pass to snapshot what the tasks need…
    let views: Vec<(Entity, RetainedViewEntity)> = views
        .iter()
        .map(|(e, v)| (e, v.retained_view_entity))
        .collect();

    // One task per view: everything a task touches is `&` (Res) except its own output.
    let per_view: Vec<ViewBindGroupSet> = ComputeTaskPool::get().scope(|scope| {
        let handles: Vec<_> = views
            .iter()
            .map(|&(entity, retained)| {
                let render_device = &render_device;
                let pipeline_cache = &pipeline_cache;
                let batched = &batched_instance_buffers;
                let indirect = &indirect_parameters_buffers;
                let scene = &scene_unpacking_buffers;
                let cached = &bin_unpacking_bind_groups;   // read-only: Arc clones only
                scope.spawn(async move { build_for_view(/* … */) })
            })
            .collect();
        handles.into_iter().map(|h| h.join()).collect()
    });

    // Serial, ~10 µs: merge into the tables and insert the per-view components.
    for set in per_view {
        for (key, value) in set.bin_unpacking { bin_unpacking_bind_groups.insert(key, value); }
        for (key, value) in set.uniform_allocation { uniform_allocation_bind_groups.insert(key, value); }
        commands.entity(set.entity).insert(PreprocessBindGroups(set.preprocess));
    }
}
```

Two notes that make this simple in practice:

* Read the cache table by `&` inside the tasks and produce *new* entries; the `BindGroup`s are
  `Arc`s so the clone is an atomic increment. Do not try to mutate the tables from tasks.
* If you prefer query-driven fan-out, `views.par_iter()` works today
  (`bevy_pbr/src/render/mesh.rs:1835`), but you still need a serial merge, so `scope` with one
  task per view is the clearer shape. `#views` is 1 + cascade count (`DEFAULT_SHADOW_CASCADES = 3`,
  `engine/nvforever/src/sky.rs:129`) = 4 today; if you want more parallelism than 4, split
  inside a view **by phase** (up to 5 binned phases), which is also where the job lists are
  independent.
* The indirect-parameter phase loop (`:3126`) trivially parallelises the same way (one task per
  phase, each producing one `(TypeId, PhaseBuildIndirectParametersBindGroups)`), if you want a
  one-line first experiment: it is the site with 9 iterations of 4 bind groups.

### 5.3 Expected saving, and why it is *not* the first thing to do

* Instead of B: 5.36 ms → ~1.7-2.6 ms (3-4× on the creation part, plus the serial merge and key
  computation). Riskier than B for half the win.
* After B: only the residual 0.3-1.5 ms (key computation + the preprocess bind groups that miss
  on a moving camera) is left, so ~0.2-0.4 ms of wall. That is the *insurance policy*: if the
  counter says B's hit rate is low (e.g. the visible counts change every frame in a way that
  breaks the preprocess bind groups), parallelising recovers most of it — but so does stage 2
  (§7), cheaply and without threads.

Read it the Sodium way: Sodium removed the per-frame work instead of spreading it. Here that is
B + C + stage 2, and the "scale across cores" part is the last 5 %.

---

## 6. The encoder-count problem

### 6.1 How many, and where they come from

**One encoder per system that records**, because `RenderContextState::queue` flushes the system's
encoder into the shared `PendingCommandBuffers` at the end of every system
(`engine/vendor/bevy_render/src/renderer/render_context.rs:357-404`; `flush_encoder` `:311`,
`EarlyFinish::start` `:386`). Encoders are created lazily by the first `command_encoder()` /
`begin_tracked_render_pass` call (`:450`, `:494`). `PendingCommandBuffers::finish()` then
finishes them on the compute pool (`:263`) and `submit_pending_command_buffers`
(`bevy_core_pipeline-0.20.1/src/schedule.rs:254-266`) submits them **in topological order**.

So the encoder count *is* the number of systems that record something in a frame. For
Goodsprings that is ~23. The ones I can name from the source (the authoritative list is the
`enc:<system>` spans the project already prints with `NVF_PLAY_TEST_PROFILE_ENCODERS=1`,
`engine/nvforever/src/profile.rs:930`/`:1041`):

| # | encoder | code |
|---:|---|---|
| 1-4 | `allocate_uniforms`, `unpack_bins`, `early_gpu_preprocess`, `early_prepass_build_indirect_parameters` (all GPU-preprocessing compute) | `gpu_preprocess.rs:589`, `:716`, `:794`, `:1154` |
| 5 | `per_view_shadow_pass::<EARLY>` — **one** for all 3-4 cascades | `light.rs:3003`, encoder at `:3028` |
| 6 | `early_prepass` (depth prepass) | `bevy_core_pipeline …/prepass/node.rs:92` |
| 7 | `late_prepass` (only with occlusion culling, so usually absent) | same file `:92` |
| 8 | `main_build_indirect_parameters` | `gpu_preprocess.rs:1205` |
| 9 | `main_opaque_pass_3d` | `…/core_3d/main_opaque_pass_3d_node.rs:36` |
| 10 | `main_transparent_pass_3d` | `…/core_3d/main_transparent_pass_3d_node.rs:31` |
| 11 | `tonemapping` | `…/tonemapping/node.rs:41` |
| 12 | Bevy bloom | `bevy_post_process-0.20.1/src/bloom/mod.rs:102` |
| 13 | `upscaling` | `…/upscaling/node.rs:27` |
| 14 | NVForever `ssao` (1-2 systems) | `engine/nvforever/src/ssao.rs:361`, `:410` |
| 15 | `taa` | `taa.rs:287` |
| 16 | sun shafts | `shafts.rs:300` |
| 17-18 | NVForever post (bright pass / bloom+sharpen/grade) | `post.rs:432`, `:450` |
| 19 | imagespace/grade | `imagespace.rs:815` |
| 20 | eye adaptation mask | `eye_adapt.rs:282` |
| 21 | FSR passes (`capture_opaque`, then FSR's own submission) | `fsr.rs:435`, `:466` |
| 22 | frame generation / DLSS-G, when enabled | `frame_gen.rs:708`, `dlss/frame_gen.rs:531` |
| 23 | `handle_uncovered_swap_chains` — only when a window is not drawn by any camera | `schedule.rs:286`, `:339` |

Some rows are conditional (deferred, occlusion culling, frame generation); the profile's 23 are
whichever set Goodsprings actually turned on. `upscaler/prep.rs` is *not* its own encoder — it
draws into an encoder the caller supplies (`prep.rs:505`, `:518`), which is the pattern the
encoder work should copy.

Windows measurements of the same frame agree on the shape and give per-encoder finishing costs:
shadow pass 1.05 ms, blended draws 1.02, depth prepass 0.70, opaque 0.69, "GPU culling and
indirect parameters" (4 listed encoders) 1.59, Bevy bloom 0.37, each NVForever pass <0.25
(`docs/design/frame-rate-audit.md:524-535`).

**Why it costs**: `wgpu-hal`'s Metal `Queue::submit`
(`engine/vendor/wgpu-hal/src/metal/mod.rs:681`) ends with

```rust
for cmd_buffer in command_buffers {
    cmd_buffer.raw.commit();
    …
}
```

so 23 encoders is **23 `MTLCommandBuffer` commits per 15 ms frame** (plus wgpu's own signal/wait
buffers). Each commit is a scheduling unit, each carries its own list of tracked resources
(`Queue::submit`'s `prepare` was 0.4 ms, and `cleanup`/`triage_submissions` 0.8 ms per the same
document), and `CommandEncoder::finish` on 4 workers is 5.98 ms of CPU in the Mac profile.

### 6.2 What merging can and cannot buy

The 5.98 ms decomposes as `flush_bindings_helper` 2.26 + `encode_render_pass` 2.02 + compute/render
pass encoding 1.5-2.0. Those are **per pass and per draw**, and merging encoders does not remove a
single pass or draw. What merging removes is the per-encoder fixed cost: `MTLCommandBuffer`
creation, `endEncoding`, the `wgpu_core::CommandBuffer` wrapper, and one entry in submit's
per-command-buffer bookkeeping. The Windows table's cheap NVForever passes (<0.25 ms each
*including* one or two passes) bracket that: 0.1-0.15 ms of fixed cost per encoder is the right
order of magnitude, not a measurement.

So, with 5.98 ms summed over 23 encoders (0.26 ms each *including* its passes), removing ~10
cheap encoders at ~0.1-0.15 ms each is **~1.0-1.5 ms of summed CPU ≈ 0.3-0.4 ms of wall on 4
workers, plus ~0.2-0.3 ms of `Queue::submit`** (its per-command-buffer `prepare` is 0.4 ms for
the whole set). Do not expect 6 ms: the 4.3 ms of `flush_bindings` + `encode_render_pass` in
that number is per pass, and the passes stay.

### 6.3 Concrete proposal

**(a) Merge the back-to-back GPU-preprocessing compute systems** (biggest single cut, and they are
already serial). Per camera there are five: `allocate_uniforms`, `unpack_bins`,
`early_gpu_preprocess`, `early_prepass_build_indirect_parameters` (one `.chain()`, all
`.before(early_prepass)`) and `main_build_indirect_parameters`. The first four merge into **one**
system, so 5 encoders become 2:

```
before:  allocate_uniforms | unpack_bins | early_gpu_preprocess | early_prepass_build_indirect_parameters | early_prepass | … | main_build_indirect_parameters | main_opaque
after:   (allocate_uniforms + unpack_bins + early_gpu_preprocess + early_prepass_build_indirect_parameters) | early_prepass | … | main_build_indirect_parameters | main_opaque
```

They are already `.chain()`ed and `.before(early_prepass)` (`gpu_preprocess.rs:542-555`), so the
GPU ordering is *unchanged by construction* — this is a refactor of four systems into one system
that records the same four compute passes into one encoder in the same order. Same trick for the
late group (`:556-568`: `late_gpu_preprocess` + `late_prepass_build_indirect_parameters`, absent
without occlusion culling) and for `main_build_indirect_parameters` (`:569-577`), and for the
two `per_view_shadow_pass` systems when occlusion culling is on (`light.rs:410-420`).

**Ordering hazards**: the merge must keep the *dispatch* order within the compute pass, and must
not move any pass across `early_prepass` / `early_downsample_depth` / `late_prepass` /
`Core3dSystems::MainPass`. Those are the four barriers the current `.before`/`.after` chain
encodes. A merged system is fine as long as it replaces exactly the group that shares an
`.chain()` and keeps that group's `.before(x)`.

**(b) Do not create encoders that record nothing.** Three cases, all cheap to fix:

* `per_view_shadow_pass` grabs an encoder for its timestamp span *before* the cascade loop
  (`light.rs:3028`), so a frame where NVForever holds every cascade
  (`HoldDirectionalShadowMaps`, `light.rs:2990`, hold check at `:3030-3037`) still creates and finishes an
  empty shadow encoder. Move the `time_span` inside the "did any cascade draw" test.
* `run_build_indirect_parameters` (`gpu_preprocess.rs:1228`) creates the encoder at `:1250`
  before looking at whether any phase has work; with A's emptiness information it can return
  first (and with A the *bind group table* is empty for those phases, so the loop is already a
  no-op — it still pays for the encoder and the pass).
* The same for `allocate_uniforms` (`:638`) and `unpack_bins` (`:731`): a camera whose phases are
  all empty (common for a shadow subview or a secondary camera) still allocates an encoder.

A generic "never finish an encoder that recorded nothing" is possible but needs a
`recorded_anything` flag set by `begin_tracked_render_pass`/`begin_compute_pass`, which
`RenderContext` doesn't own (passes are begun through `command_encoder()`). Not worth it.

**(c) Do not go to one encoder per view.** Tempting and wrong on this machine: recording is
currently spread over ~4 workers (`finish` is 5.98 ms *summed*, 1.5 ms wall), so one shared
encoder per view means a `Mutex` around recording and serialises 2.0 ms of `encode_render_pass`
that is currently parallel. The 23-commit problem is a *driver* cost, and the fix for it is
fewer, larger commits per *serial group*, not one global encoder. If you want to push further
later, the right unit is "one encoder per `Core3dSystems` set per view" (Prepass, MainPass,
PostProcess), which are already serialised as sets — that would land at ~5-7 encoders with no
recording parallelism lost. Expect another ~0.3-0.5 ms.

**Predicted: −0.5 to −1.0 ms of render-path wall for (a) + (b), risk confined to submission
order (no pixels).**

---

## 7. Stage 2 — the change that makes the system disappear (and the last word on "persist per view/phase")

The only bind groups B cannot cache are the preprocess ones, because their binding *size* is the
live work item count (`:2997`, `:3056`) and `mesh_preprocess.wesl:175` uses
`arrayLength(&work_items)` as the loop bound. The shader already has the pattern to fix this:
the **late** (occlusion) path takes its count from a buffer the early path fills
(`mesh_preprocess.wesl:170-173`) and the CPU already uses `set_immediates` in this very shader
(`gpu_preprocess.rs:943`, `:967`). So:

1. `mesh_preprocess.wesl`: add `work_item_count: u32` to `Immediates` (declare
   `var<immediate> immediates: Immediates;` unconditionally, not under `@if(OCCLUSION_CULLING)`),
   and use `instance_index >= immediates.work_item_count` in the non-late branch at `:175`.
2. `PreprocessPipeline::specialize` (`gpu_preprocess.rs:1496`): `immediate_size` 8 (two `u32`s)
   for **all** variants, not just occlusion. The Rust side needs a `#[repr(C)]` mirror of the
   WGSL struct (the occlusion path today passes a bare `u32` at `:943`, `:967`, `:1117`, `:1132`
   via `bytemuck::bytes_of`), so this is "make the two fields explicit" rather than new plumbing.
3. `early_gpu_preprocess`: `set_immediates(0, …)` before **every** dispatch — the direct branch
   (`:905-909`), the indexed branch (`:949-953`) and the non-indexed one (`:973-977`), passing 0
   for the late-phase offset where it does not apply. Forgetting one is a validation error, not a
   silent frame.
4. Bind the work item buffer with a *stable* size (the buffer's, or `as_entire_binding()`), so
   the preprocess key stops depending on the visible count.

Then every bind group in `prepare_preprocess_bind_groups` is cacheable, the `Commands`
re-insert can be skipped, and the system's steady-state cost becomes "walk 4 views × ~5 phases,
compare u64s" — tens of microseconds. This is the Sodium shape: not "prepare faster", but
"prepare nothing".

Risk: low, but it is a shader + pipeline-layout change; a missing `set_immediates` for any
variant is a loud wgpu validation error (the layout declares the range, the shader reads it).
`Features::IMMEDIATES` is already required for the culling path (`:1563-1565`).

Expected beyond B: −0.6 … −1.2 ms (the ~14 preprocess bind groups on a moving camera, plus the
component churn), and it makes B's worst case (a camera that never stops moving) the same as its
best case.

---

## 8. Ranked: if you only do one thing

Numbers are render-path wall on this M2 Pro from the 89-frame Goodsprings profile (render path
15.0 ms). They are CPU-side; if the GPU is the limit in a given scene, none of this shows, which
is why the profile was taken at 1280x800.

| rank | do this | predicted render path | implied uncapped fps | why here |
|---:|---|---:|---:|---|
| **1** | **B — cache the bind groups** | **11.3 ms** | **~88** | −3.2…−4.4 ms for one file, no threading, no schedule change. Everything else is a fraction of this. |
| 2 | A — skip empty phases/jobs (land first, it is 30 min and it shrinks what B has to key) | 14.4 ms alone | ~69 | cheap, but the win depends on how many phases are empty-but-allocated: measure with `profile batches:` before believing 1 ms. |
| 3 | C — headroom in `buffer_vec.rs` | 11.1 ms (with A+B) | ~90 | not a steady-state win as much as "B keeps hitting" and "no 5 ms reallocation spikes". |
| 4 | encoders: (a) merge the compute group, (b) no empty shadow/compute encoders | 10.3 ms (with A+B+C) | ~97 | −0.5…−1.0 ms; touches submission order, so it needs the ordering review in §6.3. |
| 5 | parallelism (§5) | 10.0 ms | ~100 | −0.2…−0.4 ms after B. Do it as insurance if the counter says B is missing, not as the plan. |
| 6 | stage 2 immediates (§7) | 9.3 ms | ~107 | the "no per-frame work at all" endpoint; needed to make B's hit rate 100 % on a moving camera. |

Beyond that (9 ms ≈ 110 fps) the remaining render-thread cost is per-pass and per-draw work in
`wgpu-core` and the Metal HAL — 23 commits, `flush_bindings`/`set_bind_group` per pass, per-draw
`MTLResourceList` traffic — which is why the earlier report's "sub-8.3 ms" needs the encoder
work *and* something structural beyond it, not another tuning pass.

---

## 9. Experiments that would settle the open questions (in the order they matter)

1. **How many bind groups, really?** One run with the counter from §3.6, plus
   `NVF_PLAY_TEST_PROFILE=1` for `profile batches:`. Settles the per-option ms in §0/§3.4
   (everything scales linearly in the call count) and tells you whether A is worth 0.2 or 1.0 ms.
2. **B's hit rate.** Same counter with B applied, on a *moving* camera. If
   `created/frame` is >20, stage 2 (§7) is mandatory before B is worth its full 4 ms.
3. **Is `create_bind_group` really parallel-friendly on Metal?** Two-line micro-benchmark inside
   the game (or a 200-line binary): create 200 identical bind groups on 1/2/4/8 threads and time
   it. If the per-buffer `bind_groups.lock()` (`wgpu-core :3623`) serialises, §5 caps at 2-3× and
   the answer is "cache, don't parallelise" — which is where the ranking already points.
4. **Encoder merge ordering.** Apply §6.3(a) with `NVF_PLAY_TEST_PROFILE_ENCODERS=1`, and compare
   the `enc:` span list and one screenshot against baseline. The GPU work is identical, so any
   difference is an ordering bug.
5. **Cache correctness.** The screenshot A/B in §3.5, plus one run with the cache disabled by env
   switch, on Goodsprings noon, Novac, and a battle (the project's own three-scene campaign,
   `docs/design/frame-rate-audit.md:571`).

## 10. Things I am not sure about (stated, not hidden)

* The **call count** (100-120) is inferred from the code and the published "17-22 multi-drawn sets
  in the opaque phases" (`docs/design/frame-rate-audit.md:540`), not measured. Every ms figure in
  §0/§3.4 is linear in it.
* **Whether Goodsprings has empty-but-allocated phases** (A's whole win). `Deferred` and
  `Transmissive` are the likely ones; measure.
* **Whether the visible-mesh count changes every frame** in the preprocess bind groups. If it
  does, the preprocess third of the calls never hits until stage 2. This is the one place where
  I disagree with the earlier report's "~8.5-9 ms with tier A+B": I predict 11.3 ms, because the
  preprocess bind groups are the ones whose key is not stable.
* **Layout identity** across a device loss / bind group layout cache reset. The patch assumes it
  is stable (it is, per `BindGroupLayoutCache`), and a violation is a loud error rather than a
  bad frame. Not tested, because testing it means losing the device on purpose.
* **Occlusion culling**: none of the patch covers the `IndirectOcclusionCulling` bind groups
  (they bind a depth pyramid texture view with no cheap stable identity). NVForever does not
  enable it today; if that changes, those bind groups fall back to being rebuilt every frame.
* `clippy`/`rustc` were **not** run on the patch (no build allowed). It was checked with
  `rustc --edition 2024 --emit=metadata` for syntax (no parse errors; only the expected
  unresolved-crate errors) and `git apply` for applicability, and the edited files were diffed
  back after applying. Compile it before believing it.
