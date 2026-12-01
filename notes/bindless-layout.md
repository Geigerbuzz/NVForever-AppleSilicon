# Why `NifSurface` still had a uniform buffer in a bindless layout

Investigation only — no repo files changed, nothing built. All paths below are relative to
`/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf` unless they start with
`~/.cargo`, and `MACRO` = `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/bevy_render_macros-0.20.1/src/as_bind_group.rs`
(version-pinned; the vendored `bevy_render` uses the *published* macro crate, it is not vendored).

## TL;DR

Bevy's "promote uniforms to storage" step is generated **per `AsBindGroup` impl**, gated on
`Self::bindless_supported(device)`, and the only cross-type channel
(`force_no_bindless`) is derived from the *static* `bindless_slot_count()`, never from
`bindless_supported()`. `StandardMaterial`'s and `NifSurface`'s `bindless_supported()` disagree on
Apple Silicon, so the combined `ExtendedMaterial` layout contains **`StandardMaterial`'s binding
arrays (bindings 1 and 5, `count = Some(64)`) next to `NifSurface`'s un-promoted uniform at binding
50**. That is exactly the pair wgpu-core 30.0.1 refuses.

The disagreement is not a Metal hardware limitation: the macro's budget test is
`max_binding_array_sampler_elements_per_shader_stage >= sampler_binding_count * limit`, and
`sampler_binding_count` counts **textures as well as samplers** (`MACRO:643` and `:769`).

| type | counted fields | limit | required | Metal M1/M2 limit | bindless? |
|---|---|---|---|---|---|
| `StandardMaterial` | 6 textures + 6 samplers = 12 | Auto → **64** | 768 | 1024 | **yes** |
| `NifSurface` | 2 textures (51, 53) + 1 sampler (52) = 3 | `limit(512)` | **1536** | 1024 | **no** |
| `TerrainLayers` | 13 textures | `limit(512)` | 6656 | 1024 | **no** (same bug) |

So the extension takes the non-bindless code path (uniform at 50) while the base takes the bindless
one (arrays at 1/5). On M3+/Apple9 (`max_sampler_binding_array_elements = 500_000`, `engine/vendor/wgpu-hal/src/metal/adapter.rs:864-877`)
1536 passes and the first error disappears — but a *second* latent inconsistency (slab capacity 512
vs. array length 64, §2.2) then fires once a slab holds more than 64 materials.

---

## 1. The exact mechanism

### 1.1 Which entries the combined layout gets

`ExtendedMaterial`'s layout label is the extension's (`engine/vendor/bevy_pbr/src/extended_material.rs:185-187`,
`fn label() -> &'static str { E::label() }`) → hence the error message says **`NifSurface`**.

Layout generation: `engine/vendor/bevy_pbr/src/extended_material.rs:212-220` →
`engine/vendor/bevy_render/src/combined_bind_group.rs:92-102`:

```rust
force_no_bindless = force_no_bindless || bindless_slot_count::<B, E>().is_none();   // :96
let base_entries      = B::bind_group_layout_entries(render_device, force_no_bindless);   // :98
let extension_entries = E::bind_group_layout_entries(render_device, force_no_bindless);   // :99
combine_bind_group_layout_entries(base_entries, extension_entries)                        // :101
```

Both impls have a `#[bindless]` attribute, so `bindless_slot_count::<B,E>()` is
`Some(combine(Auto, Custom(512)))` (`combined_bind_group.rs:18-26,29-46`) and
`force_no_bindless == false` for **both**. The branch is then chosen inside each generated impl
independently (`MACRO:1116-1146`):

```rust
let actual_bindless_slot_count = if Self::bindless_supported(render_device) && !force_no_bindless {
    NonZeroU32::new(<limit>) } else { None };      // MACRO:1001-1008
...
match actual_bindless_slot_count {
    Some(_) => { create_bindless_bind_group_layout_entries(...); bindless layouts }   // :1125-1140
    None    => { non_bindless_binding_layouts }                                       // :1141-1143
}
```

With `TEXTURE_BINDING_ARRAY` enabled on an M2 Pro:

**From `StandardMaterial`'s impl (bindless branch), `engine/vendor/bevy_pbr/src/pbr_material.rs:22-25`
(`#[data(0, StandardMaterialUniform, binding_array(10))]`, `#[bindless(index_table(range(0..31)))]`)**:

| binding | type | count | source |
|---|---|---|---|
| 0 | storage (index table, 31×u32) | None | `engine/vendor/bevy_render/src/render_resource/bindless.rs:241-248` |
| **1** | **sampler array** | **`Some(64)`** | `bindless.rs:259-299` (from `SamplerFiltering`, `BINDING_NUMBERS` `bindless.rs:42-52`) |
| **5** | **`texture_2d` array** | **`Some(64)`** | same (from `Texture2d`) |
| 10 | storage read-only (its data buffer) | None | `MACRO:267-280` — the promotion |

**From `NifSurface`'s impl (non-bindless branch), `engine/nvf-assets/src/nif_material.rs:405-409`**:

| binding | type | count | source |
|---|---|---|---|
| **50** | **`Buffer { ty: Uniform }`** | **None** | `MACRO:291-306` (`#[data]`'s non-bindless entry) |
| 51 | `texture_2d` | None | `MACRO:645-658` |
| 52 | `sampler` | None | `MACRO:771-780` |
| 53 | `texture_2d` | None | `MACRO:645-658` |

`combine_bind_group_layout_entries` only de-duplicates by binding number (base wins,
`combined_bind_group.rs:105-121`); it never renumbers or reconciles types, so 50 stays a uniform.

### 1.2 What wgpu-core does with that

* `has_bindless_array` is set for **any** entry with `count.is_some()` — bindings 1 and 5
  (`~/.cargo/registry/.../wgpu-core-30.0.1/src/binding_model.rs:452-461`).
* `uniform_buffers` counts only `count == None` + `BufferBindingType::Uniform` — binding 50
  (`binding_model.rs:465-478`; `max()` over stages, so FRAGMENT|VERTEX|COMPUTE still counts).
* `validate_binding_arrays` → `ContainsBothBindingArrayAndUniformBuffer`
  (`binding_model.rs:626-637`).

Layout *and* the eventual bind group fail this test, which is why the error names the layout label.

### 1.3 Why `NifSurface` was the one that took the non-bindless path

`MACRO:989-1000` generates:

```rust
render_device.features().contains(TEXTURE_BINDING_ARRAY)                    // false for NifSurface: only #[data]
  && render_device.limits().max_storage_buffers_per_shader_stage > 0
  && render_device.limits().max_binding_array_sampler_elements_per_shader_stage
       >= sampler_binding_count * limit                                     // <-- the disagreement
```

* `sampler_binding_count` is incremented for every `#[texture]` field (`MACRO:643`) **and** every
  `#[sampler]` field (`MACRO:769`), i.e. it counts texture *views*, not samplers.
* `AUTO_BINDLESS_SLAB_RESOURCE_LIMIT` is **64 on macOS/iOS**, 2048 elsewhere
  (`engine/vendor/bevy_render/src/render_resource/bindless.rs:24-32`), so `StandardMaterial`
  (`limit` unspecified → `Auto`) asks for `12 × 64 = 768`.
* `NifSurface` asks for `3 × 512 = 1536`.
* Metal: `…sampler_elements = 500_000` on Apple9 (M3+), **1024** on Apple7/Mac2 (M1/M2),
  128 on Apple6, 16 otherwise (`engine/vendor/wgpu-hal/src/metal/adapter.rs:863-877`).

On an M2 Pro (commit `1b75f5d` was checked there): base 768 ≤ 1024 ✔, extension 1536 > 1024 ✘.
`TerrainLayers` (`engine/nvforever/src/terrain.rs:176-180`, 13 textures × 512 = 6656) fails the
same test and has the same latent bug.

Note this is only *possible* on Metal because `#[data]` (unlike `#[uniform]`) does not set
`has_buffer_binding_arrays` (`MACRO:79-84,237`), so `BUFFER_BINDING_ARRAY` is not demanded. Do not
"fix" this by switching `#[data]` → `#[uniform]`: that path also emits `count: Some(...)`
(`MACRO:216-229`) and would push the material back onto `BUFFER_BINDING_ARRAY`.

---

## 2. Why the storage-buffer promotion did not prevent it

### 2.1 It did fire — but only for the base material

The promotion is `uniform_binding_type` / `uniform_buffer_usages` (`MACRO:98-102` and `805-830`):

```rust
let (uniform_binding_type, uniform_buffer_usages) =
    if Self::bindless_supported(render_device) && !force_no_bindless {
        (BufferBindingType::Storage { read_only: true }, BufferUsages::STORAGE)
    } else {
        (BufferBindingType::Uniform, BufferUsages::UNIFORM)
    };
```

`StandardMaterial`'s data buffer therefore *was* promoted (binding 0 → 10, `Storage{read_only}`),
and its bind-group builder also allocates a `BufferUsages::STORAGE` buffer. `NifSurface`'s
`bindless_supported()` was false, so its identical `#[data]` stayed `Uniform` at 50 (and its
non-bindless bind-group builder creates the buffer with `BufferUsages::COPY_DST | UNIFORM`,
`engine/vendor/bevy_render/src/material_bind_groups.rs:2491-2505`).

In short: the promotion has no notion of "the other half of this bind group". Nothing anywhere
forces the two impls to agree:

* `force_no_bindless` is computed from `bindless_slot_count()` (a **compile-time** `Option`), not
  from `bindless_supported()` (`combined_bind_group.rs:96`). A disagreement in
  `bindless_supported()` is invisible to it.
* `ExtendedMaterial::bindless_supported = B::… && E::…` (`extended_material.rs:181-183`) is only used
  by the *allocator* (`material_bind_groups.rs:2198-2205`, `2744-2752`) and by the shader-def switch
  (`engine/vendor/bevy_pbr/src/material.rs:566-572`, `prepass/mod.rs:367-369`), **not** by
  `bind_group_layout_descriptor` (`engine/vendor/bevy_render/src/render_resource/bind_group.rs:616-624`,
  which calls `bind_group_layout_entries(device, false)`).
* So on this machine the runtime allocator picks `MaterialBindGroupAllocator::NonBindless`
  (`material_bind_groups.rs:2744-2753`, because `M::bindless_supported` is false) while the layout
  descriptor it stores was built with the base in bindless mode. The two disagree; wgpu rejects the
  layout first.

### 2.2 A second, latent inconsistency (bite #2 after the error is gone)

`combine_bindless_slot_count` (`combined_bind_group.rs:29-46`) returns the extension's
`Custom(512)` for `(Auto, Custom(512))`; it does **not** resolve `Auto` first. So the slab capacity
is 512 while the layout's arrays were sized from the *base's* resolved limit (64 on macOS):

* `MaterialBindGroupAllocator::new(..., M::bindless_slot_count())` → `slab_capacity = 512`
  (`material_bind_groups.rs:2744-2752`, `:938-941`).
* `try_allocate` admits up to `slot_capacity` resources per slab (`material_bind_groups.rs:1065-1092`).
* The arrays bound are the *used* entries (Metal supports `PARTIALLY_BOUND_BINDING_ARRAY`,
  `engine/vendor/wgpu-hal/src/metal/adapter.rs:1233-1242`, so no padding: `material_bind_groups.rs:1593-1606`).
* wgpu-core allows fewer bound elements than `count` only under `PARTIALLY_BOUND_BINDING_ARRAY`, but
  **never more** (`wgpu-core-30.0.1/src/device/resource.rs:3633-3660`,
  `BindingArrayPartialLengthMismatch`).

So on M3+ (where 1536 ≤ 500 000 and bindless would already be on) the 65th texture/sampler in a
slab fails. On Windows this is masked because `PARTIALLY_BOUND_BINDING_ARRAY` is available and
512 bound elements ≤ 2048 declared (`bindless.rs:31-32`).

**Invariant to restore: an extension's resolved bindless limit should be ≤ the base's resolved
limit, and the slab capacity must equal the layout's array length.**

---

## 3. Ranked fixes (engine-side first)

Swap-in numbers for every option below: `NifSurface` 3 counted fields, `TerrainLayers` 13, so the
lowest platform budget that must be satisfied is 1024 (M1/M2) and the base's array length on macOS
is 64. `64` is therefore the magic value on Apple.

### 3.1 ★ Use `Auto` (drop `limit(512)`) on `NifSurface` and `TerrainLayers` — engine-side, 2 lines

Files: `engine/nvf-assets/src/nif_material.rs:407`, `engine/nvforever/src/terrain.rs:178`.

```rust
#[bindless(index_table(range(50..54), binding(100)))]          // was: limit(512), ...
#[bindless(index_table(range(50..64), binding(100)))]          // terrain
```

* macOS: limit 64 → `3 × 64 = 192 ≤ 1024` ✔ and `13 × 64 = 832 ≤ 1024` ✔; combined
  (`Auto,Auto`) resolves to 64 = the base's 64 ⇒ §2.2 cannot fire either.
* Windows/Linux: limit 2048 → matches `StandardMaterial`'s 2048 exactly (also consistent), but the
  tuned 512-slab behaviour documented at `nif_material.rs:400-404` is lost there.
* Risk: low. Perf change confined to non-Apple; on Apple slabs become 64 (≈ 9 bind groups for the
  ~530 models instead of ~2 — more draw-batch breaks, but this is Bevy's own macOS default and is
  what `StandardMaterial` uses; rebind `limit(64)` explicitly if you want the number visible).

### 3.2 ★★ Platform-conditional limit: keep 512 off Apple, `Auto` on Apple — engine-side, 2 lines

Same two files, replace the one `#[bindless]` line with two `cfg_attr` lines:

```rust
#[cfg_attr(not(target_vendor = "apple"),
    bindless(limit(512), index_table(range(50..54), binding(100))))]
#[cfg_attr(target_vendor = "apple",
    bindless(index_table(range(50..54), binding(100))))]
```

* Keeps the measured Windows/Linux tuning, fixes both symptoms on Apple.
* Risk: low-medium — `cfg_attr` is expanded before the derive macro runs, so the macro sees exactly
  one `bindless` attribute; but no compiler run has been done here, and the duplicate-attribute
  shape is unusual for this codebase (worth a comment pointing at this report).
* Preferred if the 512 slab was a real Windows win and you can spend one build to confirm.

### 3.3 `limit(64)` unconditionally — engine-side, 2 lines, blunt

`#[bindless(limit(64), index_table(...))]` in both files. Satisfies both budgets and the
`≤ base` invariant on every platform (`64 ≤ 2048`, `PARTIALLY_BOUND` lets Windows bind 64 into a
2048-count array). Risk: low technically, but it changes Windows slab behaviour (64 instead of 512)
with unknown draw-call cost — measure before adopting.

### 3.4 Fix the root cause in vendored Bevy (two independent patches)

a) `MACRO` only — stop counting **textures** in `sampler_binding_count` (`:643`). The Metal limit is
about sampler entries in the argument buffer; `3 × 512 = 1536` becomes `1 × 512 = 512 ≤ 1024` and
`TerrainLayers` becomes `0`. Fixes the validation error on M1/M2 **without touching nvforever**.
   But it leaves §2.2 live (512 slab vs 64-count arrays).
b) `engine/vendor/bevy_render/src/combined_bind_group.rs:29-46` — resolve before combining
(`min(base.resolve(), extension.resolve())`), or, better, take the array length for the combined
layout from the same resolved value. Fixes §2.2 for every extended material.
   Risk: medium-high. (a) changes the semantics of a published macro for *all* materials on *all*
   platforms (a material could now be judged bindless-capable and then blow the real Metal sampler
   budget → driver-side failure instead of a clean fallback); (b) changes allocator slab sizes for
   every material. Both need cross-platform validation. Do 3.1/3.2 first; land these upstream-shaped
   patches separately if at all.

### 3.5 Do not do: give the extension `#[uniform(..., binding_array(101))]` instead of `#[data]`

`MACRO:216-229` would emit a `count: Some(limit)` storage binding array at 101 (so no uniform), and
`BUFFER_BINDING_ARRAY` is available on Metal (`engine/vendor/wgpu-hal/src/metal/adapter.rs:1244-1252`).
But it changes the data layout *and* the shader (`array<NifSurface>` → `binding_array<…>`), and it
still needs `bindless_supported` to be true — the same 1536 > 1024 check — so it fixes nothing that
3.1 does not.

### 3.6 Status quo (what the `apple-silicon` branch does)

`engine/nvforever/src/dlss/mod.rs:1032-1058` disables `TEXTURE_BINDING_ARRAY|BUFFER_BINDING_ARRAY`.
That is correct and safe, but it turns bindless off for *everything* (hence
`wgpu_core::Device::create_bind_group` in the profile). Revert to it only as the fallback if 3.1/3.2
misbehave.

Docs to update with whichever fix: `nif_material.rs:390-404` (the "Bindless" comment) should record
the constraint "the extension's `limit` must resolve to ≤ `StandardMaterial`'s resolved limit and
`counted_fields × limit ≤ max_binding_array_sampler_elements_per_shader_stage`", and
`engine/nvforever/src/dlss/mod.rs:1032-1042` if bindless is re-enabled there.

---

## 4. Shader side

**No change needed.** `engine/nvf-assets/src/nif_surface_bindings.wesl` already carries both
declarations, and `BINDLESS` is set from the *combined* material
(`engine/vendor/bevy_pbr/src/material.rs:566-572`, `prepass/mod.rs:367-369` via
`material_uses_bindless_resources::<M>`), so the shader follows the allocator, not the per-type
layout generator:

```
:58  @if(BINDLESS) @group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> nif_indices: array<NifSurfaceIndices>;
:59  @if(BINDLESS) @group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> nif_surfaces: array<NifSurface>;
:60  @if(!BINDLESS) @group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> nif_surface_values: NifSurface;
:61  @if(!BINDLESS) ... @binding(51) var holes_texture: texture_2d<f32>;
:62  @if(!BINDLESS) ... @binding(52) var holes_sampler: sampler;
:63  @if(!BINDLESS) ... @binding(53) var facegen_offset: texture_2d<f32>;
```

These must keep matching the Rust attributes after the fix:

* `:58` binding 100 ← `index_table(range(50..54), binding(100))`; the table's `min_binding_size` is
  `(54-50) × 4 = 16` bytes, i.e. exactly `NifSurfaceIndices` (4 × u32). If you ever change the range,
  `NifSurfaceIndices` and `#[data(50, …)]`'s bindless index must move with it.
* `:59` binding 101 ← `#[data(50, NifSurfaceUniform, binding_array(101))]`; the storage element is
  `NifSurfaceUniform` (128 bytes, all 16-byte-aligned `vec4`/`f32` groups, so WGSL agrees with
  `encase`). Read-only storage read via `array<T>` runtime-sized is fine for `Storage{read_only}`.
* `:60-63` are the non-bindless fallback and must keep existing as long as the type is
  `#[bindless]` (the extension must still work when the device has no arrays, e.g. WebGL2/old Apple6).

`engine/nvforever/src/terrain.wesl` is the same story for `TerrainLayers`; check its bindless
index-table binding is 100 and its data binding 101.

---

## 5. Verifying quickly (smallest observables, no compiler, no game launch)

Ordered from cheapest to most conclusive. All of these are pure CPU calls on `RenderDevice` —
no GPU work, so they can sit behind an env var in a startup system.

1. **Predicate that exactly mirrors wgpu's check** (best single observable; asserts the error is
   impossible without creating anything):

```rust
let d = /* RenderDevice */;
let mut entries = NifMaterial::bind_group_layout_entries(&d, false);
entries.dedup_by_key(|e| e.binding);   // (it is already deduped; belt and braces)
let arrays = entries.iter().filter(|e| e.count.is_some()).count();
let uniforms: Vec<u32> = entries.iter()
    .filter(|e| e.count.is_none() && matches!(e.ty,
        bevy::render::render_resource::BindingType::Buffer {
            ty: bevy::render::render_resource::BufferBindingType::Uniform, .. }))
    .map(|e| e.binding).collect();
info!("NifMaterial layout: {arrays} binding arrays, uniform buffers at {uniforms:?}");
assert!(uniforms.is_empty() && arrays > 0, "bindless on => no uniform, some array");
```
   (This is literally `wgpu-core-30.0.1/src/binding_model.rs:452-478` + `:626-637` re-stated.)
2. **Both halves agree** (catches 3.1/3.2 being half-applied, and is the number that explains the
   failure):

```rust
info!("bindless: std={} nif={} combined={} limit={:?}",
    StandardMaterial::bindless_supported(&d), NifSurface::bindless_supported(&d),
    NifMaterial::bindless_supported(&d),
    NifMaterial::bindless_slot_count().map(|l| l.resolve()));
```
   Expected after the fix on an M2: `true true true Some(64)` (with 3.1) and no validation error.
   Before the fix: `true false false Some(512)` — that pair *is* the bug.
3. **Allocator actually chose bindless**:
   `matches!(allocators.get(&TypeId::of::<NifMaterial>()), Some(MaterialBindGroupAllocator::Bindless(_)))`
   (built at `material_bind_groups.rs:2738-2754`). If this is `NonBindless` while the layout has
   arrays, you are in the pre-fix state.
4. **Existing counters/logs**: `trace!("Trying to allocate in slab {}", …)`
   (`material_bind_groups.rs:964`) — several slabs instead of one; and the absence of
   `Bind groups may not contain both a binding array and a uniform buffer` in the log when the
   features are re-enabled (`engine/nvforever/src/dlss/mod.rs:1032-1058`, i.e. drop
   `disabled_features`).
5. **End-to-end confirmation**: `wgpu_core::Device::create_bind_group` should drop out of the top
   of the frame's CPU profile and material draws should batch again (the original evidence for
   bindless being worth it); compare `Property`/draw-call counts for a fixed camera.
6. Do **not** use "the shader compiles" as the check: `BINDLESS` follows
   `material_uses_bindless_resources::<M>` (allocator truth), so a layout/allocator disagreement is
   caught by (1)/(3) and never reaches WGSL.

---

## Appendix — file:line index used above

* `~/.cargo/.../bevy_render_macros-0.20.1/src/as_bind_group.rs`: 79-102 (promotion comment),
  179-237 (`#[uniform]` + `binding_array`, `count: Some` at 226), 240-306 (`#[data]`: bindless entry
  at `binding_array` 267-280, non-bindless `Uniform` entry 291-306), 441-452 (field uniform rejected
  in bindless), 643/769 (`sampler_binding_count` counts textures and samplers), 805-830
  (uniform→storage switch), 933-1008 (`bindless_supported`, `actual_bindless_slot_count`),
  1116-1146 (branch selection), 1155-1176 (`add_bindless_resource_type`).
* `engine/vendor/bevy_render/src/combined_bind_group.rs`: 18-46 (limit combine), 60-102
  (`force_no_bindless`), 105-121 (dedupe), 135-174 (descriptor merge).
* `engine/vendor/bevy_render/src/render_resource/bind_group.rs`: 516-534 (trait defaults),
  603-624 (`bind_group_layout[_descriptor]` → `force_no_bindless = false`).
* `engine/vendor/bevy_render/src/render_resource/bindless.rs`: 24-32 (AUTO = 64 on macOS),
  42-52 (array binding numbers), 227-303 (`create_bindless_bind_group_layout_entries`),
  305-312 (`resolve`).
* `engine/vendor/bevy_render/src/material_bind_groups.rs`: 555-581 (allocator choice),
  938-941 (slab capacity), 964 (alloc counter), 1065-1092 (`try_allocate` capacity),
  1593-1606 (`PARTIALLY_BOUND` padding), 2198-2205 (`material_uses_bindless_resources`),
  2491-2505 (non-bindless data → `UNIFORM` buffer), 2738-2754 (`add`).
* `engine/vendor/bevy_pbr/src/extended_material.rs`: 173-225.
* `engine/vendor/bevy_pbr/src/pbr_material.rs`: 22-25, samplers/textures at 55-56, 115-116,
  171-172, 414-415, 443-444, 743-744.
* `engine/vendor/bevy_pbr/src/material.rs`: 566-572, 1788. `prepass/mod.rs`: 367-369.
* `engine/vendor/wgpu-hal/src/metal/adapter.rs`: 863-877 (sampler-array limits), 1233-1252
  (feature set incl. `PARTIALLY_BOUND_BINDING_ARRAY`, `BUFFER_BINDING_ARRAY`).
* `~/.cargo/.../wgpu-core-30.0.1/src/binding_model.rs`: 452-478, 626-637;
  `src/device/resource.rs`: 3633-3660.
* `engine/nvf-assets/src/nif_material.rs`: 390-409, 492-502, 510-530;
  `engine/nvf-assets/src/nif_surface_bindings.wesl`: 51-63, 70-79.
* `engine/nvforever/src/terrain.rs`: 169-180 (+13 `#[texture]` fields);
  `engine/nvforever/src/dlss/mod.rs`: 1028-1058.
