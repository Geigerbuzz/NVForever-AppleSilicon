# Warnings cleanup spec — Apple build of NVForever (`apple-silicon`)

Scope: `cargo clippy --workspace --all-targets --release --locked -- -D warnings` (and the
`(cd engine && …)` twin from CONTRIBUTING.md §"Making a change") must be warning-free on
`aarch64-apple-darwin`, with Linux/Windows behaviour and Linux CI output unchanged.

Method: source reading only — **no** `cargo build/check/test/clippy`, nothing compiled against
the repo, no game launched. Where rustc's reporting granularity mattered I checked it with
standalone `rustc` on throw-away files outside the repo (results quoted in §2).

Working tree read: `1b75f5d "macOS/Apple Silicon: build and run on Metal"` (HEAD of
`apple-silicon`) plus two uncommitted edits that were in the tree while I read it —
`engine/nvf-assets/src/nif_material.rs` and `engine/nvforever/src/terrain.rs`
(`cfg_attr(target_vendor = "apple", bindless(limit(64)))`). Neither touches a file in §3. During
reading, `engine/nvforever/src/dlss/mod.rs` also briefly carried a `render_plugin` rewrite (same
bindless change, dropping the Apple `disabled_features` block); it was reverted before I
finished, so every line number below is the committed one, and §6 covers both forms. If the
material edits change further, re-grep by symbol rather than by line.

---

## 1. Predicted total: **41 diagnostics**

The build reports 41; the enumeration below also comes to 41, so the list is complete as far as
source analysis can tell. Nothing here is a clippy lint: **all 41 are rustc lints**
(`dead_code` 39, `unused_mut` 2). No `[lints]` table is set anywhere in the workspace, so the
effective set is rustc default warnings + clippy default groups, promoted to errors on the
command line.

| File | Diagnostics | Lints |
|---|---|---|
| `engine/nvforever/src/ffx_api.rs` | 26 | `dead_code` 24, `unused_mut` 2 |
| `engine/nvforever/src/dlss/mod.rs` | 5 | `dead_code` 5 |
| `engine/nvforever/src/frame_pace.rs` | 4 | `dead_code` 4 |
| `engine/nvforever/src/anti_lag_apple.rs` | 3 | `dead_code` 3 |
| `engine/nvforever/src/nv_low_latency_apple.rs` | 3 | `dead_code` 3 |
| `engine/vendor/bevy_render/**` | 0 | — (see §5) |
| **total** | **41** | |

Root causes, in order of contribution:

1. **`anti_lag.rs` / `nv_low_latency.rs` are replaced on Apple** (`cfg_attr(path)` in
   `main.rs:76,80`). Every item whose only callers live in those two modules becomes dead on
   Apple: 5 in `dlss/mod.rs`, 4 in `frame_pace.rs` (a cascade: `after_hand_off` → `pace_log` →
   `PaceLog`'s fields), 6 in the two stubs themselves.
2. **`ffx_api.rs` is a Vulkan FFI module** with the Vulkan-only entry points already gated
   (`resource` L544, `Upscaler::new` L600, `dispatch`'s hal block L682). Everything those
   functions used — 15 ABI constants, the proc-address shim cluster, the message callback, the
   descriptor structs' fields — has no reader left on Apple: 24 `dead_code` + the 2 `unused_mut`
   the gated assignments used to need.
3. **The vendored `bevy_render` patch is complete.** No warning from it (§5).

---

## 2. What rustc's dead-code grouping actually does (verified, so the table is exact)

Checked with standalone `rustc` (not the repo):

* a struct that is only *type-referenced* (never constructed) is **not** reported as "never
  constructed"; its unread **fields** are reported instead (one diagnostic listing them all);
* a struct that is not referenced at all **is** reported as "never constructed", and then its
  fields are **not** separately reported;
* `#[repr(C)]` structs never get field diagnostics (that is why `CreateUpscale`,
  `CreateUpscaleVersion`, `CreateBackendVk`, `DispatchUpscale`, `Resource`, … are silent), but
  they can still be reported as never constructed;
* a field is "read" by any `expr.field` node in a **live** item — including a bare assignment
  `x.field = …` — but not by a struct-literal initialiser, and **not** from dead code;
* a const/static/type alias used only by a dead item **is** reported (`message`,
  `SURFACE_FORMAT_*`, …);
* **an item carrying `#[allow(dead_code)]` counts as a liveness root**: the items it references
  are not reported. This is what lets three of the fixes below be one attribute instead of five
  (§4.1). If a reviewer dislikes relying on it, add the same attribute to each referenced item;
  the effect is identical and the count of lines goes up.
* partial brace imports (`use a::{self, B}`) are silenced by an `allow(unused_imports)` on the
  `use` item — so the existing `#[cfg_attr(target_vendor = "apple", allow(unused_imports))]` at
  `ffx_api.rs:34` **does** work; `Handle` is no longer a warning.

---

## 3. The 41 diagnostics, with the fix for each

Fix classes: **(a)** narrow `cfg_attr(target_vendor = "apple", allow(…))`; **(b)** item gated
with `cfg(not(target_vendor = "apple"))`; **(c)** item actually used on Apple; **(d)** renamed
binding; **(e)** code bug.

### 3.1 `engine/nvforever/src/ffx_api.rs` — 26

| # | line | item | predicted diagnostic | fix |
|---|---|---|---|---|
| 1 | 126 | `CREATE_CONTEXT_DESC_TYPE_UPSCALE` | constant is never used | (b) |
| 2 | 135 | `UPSCALE_ENABLE_HIGH_DYNAMIC_RANGE` | constant is never used | (b) |
| 3 | 136 | `UPSCALE_ENABLE_DEPTH_INVERTED` | constant is never used | (b) |
| 4 | 137 | `UPSCALE_ENABLE_DEPTH_INFINITE` | constant is never used | (b) |
| 5 | 138 | `UPSCALE_ENABLE_AUTO_EXPOSURE` | constant is never used | (b) |
| 6 | 148 | `RESOURCE_TYPE_TEXTURE2D` | constant is never used | (b) |
| 7 | 150 | `RESOURCE_USAGE_READ_ONLY` | constant is never used | (b) |
| 8 | 151 | `RESOURCE_USAGE_UAV` | constant is never used | (b) |
| 9 | 153 | `RESOURCE_STATE_UNORDERED_ACCESS` | constant is never used | (b) |
| 10 | 154 | `RESOURCE_STATE_COMPUTE_READ` | constant is never used | (b) |
| 11 | 128 | `CREATE_CONTEXT_DESC_TYPE_UPSCALE_VERSION` | constant is never used | (a) — its test at L773 must keep compiling on Apple |
| 12 | 217 | `DEVICE_PROC_ADDR` | static is never used | (a) on its root, #14 |
| 13 | 229 | `DEBUG_ONLY` | constant is never used | (a) on its root, #14 |
| 14 | 246 | `device_proc_addr` | function is never used | (a) — root of 12/13/15/16 |
| 15 | 278 | `debug_noop` | function is never used | (a) on its root, #14 |
| 16 | 284 | `missing_function` | function is never used | (a) on its root, #14 |
| 17 | 342 | `Library` | fields `backend_type`, `upscaler_version`, `create_context`, `dispatch` are never read (`name`, `path` are read in the `LIBRARY` closure, `destroy_context` in `Drop`) | (a) |
| 18 | 472 | `message` | function is never used (`MessageCallback` itself stays live: it is a field type of the live `CreateUpscale`) | (a) |
| 19 | 532 | `surface_format` | function is never used | (a) — root of #20–23 |
| 20 | 143 | `SURFACE_FORMAT_R16G16B16A16_FLOAT` | constant is never used | (a) on #19 |
| 21 | 144 | `SURFACE_FORMAT_R16G16_FLOAT` | constant is never used | (a) on #19 |
| 22 | 145 | `SURFACE_FORMAT_R8_UNORM` | constant is never used | (a) on #19 |
| 23 | 146 | `SURFACE_FORMAT_R32_FLOAT` | constant is never used | (a) on #19 |
| 24 | 573 | `CreateDescs` | fields `upscale`, `version`, `backend` are never read (the struct itself is reachable through `Upscaler._descs`) | (a) |
| 25 | 653 | `let mut desc` | variable does not need to be mutable | (a) `allow(unused_mut)` |
| 26 | 678 | `let mut encoder` | variable does not need to be mutable | (a) `allow(unused_mut)` |

Why (b) for #1–10 and (a) for #11/#19–23 — they differ in whether a test still uses them:

* #1–10 are referenced **only** by the two functions the port already gated on Apple
  (`Upscaler::new` L600 → L609/610; `resource` L544 → L552/559/561). No test touches them
  (`ffx_api.rs` tests assert numeric literals and `offset_of!`, never these names). Gating them
  makes the Apple build say "this value is Vulkan's" instead of carrying a dead constant.
* #11 is also read by the test `sdk_2_is_asked_first_…` (L773), and #19–23 by the test
  `the_images_fsr_hands_over_have_fidelityfx_formats` (L760–765). Those tests are
  platform-neutral tables (FfxApi values), worth keeping on every platform, so the items stay
  and are allowed to be unused in the Apple binary.

### 3.2 `engine/nvforever/src/dlss/mod.rs` — 5, all `(a)`

| # | line | item | predicted diagnostic |
|---|---|---|---|
| 27 | 309 | `reflex_running` | function is never used |
| 28 | 324 | `reflex_options` | function is never used |
| 29 | 359 | `reflex_report_line` | function is never used |
| 30 | 374 | `reflex_sleep` | function is never used |
| 31 | 389 | `reflex_mark` | function is never used |

All five are called only from `nv_low_latency.rs` (lines 229, 245, 280, 253, 265) — the module
the port replaces on Apple — and from nowhere in the test module. They are **live on Linux**, so
a `cfg_attr(target_vendor = "apple", …)` hides nothing from CI. Chosen (a) over (b): the bodies
already carry `#[cfg(not(windows))]` arms (the "Streamline is Windows only" / `false` fallbacks);
gating the whole item would turn those into `#[cfg(not(any(windows, apple)))]` noise, and
`reflex_*` is the API surface an Apple low-latency stub would grow into. Note the neighbouring
Windows-only items already use exactly this house pattern (`cfg_attr(not(windows),
allow(dead_code))` at L182, 200, 352, 495, 519, 534, 544, 779, 807).

### 3.3 `engine/nvforever/src/frame_pace.rs` — 4

| # | line | item | predicted diagnostic | fix |
|---|---|---|---|---|
| 32 | 218 | `after_hand_off` | function is never used | (a) |
| 33 | 226 | `pace_log` | function is never used | (a) on #32 makes it a root → this disappears |
| 34 | 165 | `PaceLog` | fields `since`, `frames`, `to_hand_off` are never read | (a) on #32/#33 keeps the reads live |
| 35 | 477 | `vsync_mode` | function is never used | (a) |

`after_hand_off` is called only from `anti_lag.rs:289` (the pipelined-extract wrapper), which
does not exist on Apple. Its only callee `pace_log` is called only from it (L219), and
`PaceLog`'s `since`/`frames`/`to_hand_off` are read only inside `pace_log` (`frame_start` is
assigned in the live `pace_log_frame_start`, which rustc counts as a use, so it is not named).
One `allow` on `after_hand_off` makes it a liveness root, which keeps `pace_log` and therefore
all four `PaceLog` reads live — 1 attribute clears 3 of the 4 diagnostics. `vsync_mode` is used
only by the non-Apple `log_present_modes` (L519) and by tests (L638–639), so it still needs its
own.

Do **not** reach for (b) here: gating `after_hand_off`/`pace_log` removes the reads that keep
`PaceLog` whole and you then have to allow `PaceLog` too. (c) is not available either — making
Apple walk `after_hand_off` would move the frame cap after the hand-off, a real pacing change.

### 3.4 `engine/nvforever/src/anti_lag_apple.rs` — 3

| # | line | item | predicted diagnostic | fix |
|---|---|---|---|---|
| 36 | 21 | `LatencyReduction::active` | method is never used | (c) |
| 37 | 30–31 | `Presenting::frame`, `Presenting::on` | fields `frame` and `on` are never read | (a) |
| 38 | 35 | `technique` | function is never used | (c) |

* #38: `available` (L40) is the only caller in the real module and returns `false` here without
  calling it. Make `available` ask `technique`, exactly as the Vulkan module does
  (`anti_lag.rs:186`). Behaviour is identical (`technique` returns `None`), and the two
  functions stay in the relationship the settings row expects.
* #36: nothing on Metal paces frames, so the method has no caller. (c) is still the right call
  if you accept one extra log line: the stub is otherwise silent about *why* the settings row is
  dimmed and the switch does nothing, while `anti_lag.rs` logs both (`finish`, `log_switch`).
  Reporting the switch state through `active()` in the plugin's `finish` (with `load`'s reason,
  #40) fixes #36 and #40 in one honest line. The no-behaviour-change fallback is (a).
* #37: (a) only. (c) is not honest here: the stub adds no extract system, so nothing ever writes
  `Presenting` on Metal — reading `on` in a log line would always print `false` and would be a
  lie dressed as a use. (b) is impossible: the type is in the signature of `dlss::frame_index`,
  `frame_gen::hand_to_presenter`, `frame_gen::present_generated`, `fg_presenter::Presenter::send`
  and `nv_low_latency_apple`'s `present_end`/`OutOfBandPresents::of` on every platform.

### 3.5 `engine/nvforever/src/nv_low_latency_apple.rs` — 3, all **(c)**

| # | line | item | predicted diagnostic |
|---|---|---|---|
| 39 | 18 | `NvLowLatency::through_streamline` | method is never used |
| 40 | 24 | `add_systems` | function is never used |
| 41 | 27 | `load` | function is never used |

All three have their only callers in `anti_lag.rs` (177, 219, 241). Unlike `dlss`'s five, all
three can be used on Apple for real, with no behaviour change beyond one start-up log line:

* `load` — its own doc comment says *"Why there is no driver, for the start's log line"*, so the
  stub was written to be called. Call it from the Apple plugin's `finish` (#36's line) and log
  the `Err` string: a start on Metal then says why latency reduction is unavailable, matching
  what `anti_lag.rs`'s `finish` says on a GPU with neither driver.
* `add_systems` — call it from `AntiLagPlugin::build`, at the point the Vulkan module calls it
  (`anti_lag.rs:219`). The body is empty, so nothing changes; the two modules keep the same
  wiring, which is what the file's header says the surface is for.
* `through_streamline` — consumed by #38's `technique`, which can look the resource up (and can
  only ever find `None`, because nothing inserts `NvLowLatency` on Metal).

If the reviewer prefers zero behaviour change, (a) on all three is the fallback.

---

## 4. Exact patch

All attributes are `cfg_attr(target_vendor = "apple", …)` or
`cfg(not(target_vendor = "apple"))`: none of them is unconditional, so Linux CI keeps seeing
every warning it sees today, and every allow below is on an item that is genuinely **used** on
Linux (verified caller by caller in §3).

### 4.1 `engine/nvforever/src/ffx_api.rs`

**Replace** the existing import attribute with the same thing split in two (this also removes
the need to reason about a partially-unused brace import; if you keep L33–35 as they are, the
result is identical — just leave it):

```rust
// `Handle` is only needed for the Vulkan image and command-buffer handles (Apple has none).
#[cfg(not(target_vendor = "apple"))]
use ash::vk::Handle;
use ash::vk;
```
(optional — the current `#[cfg_attr(target_vendor = "apple", allow(unused_imports))]` at L34 is
verified to work; do not change it if you would rather not touch the import.)

**Insert above each of L126, L135, L136, L137, L138, L148, L150, L151, L153, L154** (after the
existing doc comment, before the `const`):

```rust
#[cfg(not(target_vendor = "apple"))] // `Upscaler::new` / `resource` (Vulkan only) are the only readers
```
…for L126 and L135–138 the reason is `Upscaler::new`; for L148–154 it is `resource`. Keep the
comment to whichever is true for that constant, e.g.:

```rust
/// `FfxApiSurfaceFormat`, the values NVForever's images have.
#[cfg(not(target_vendor = "apple"))] // read only by `resource` (Vulkan images)
const SURFACE_FORMAT_R16G16B16A16_FLOAT: u32 = 4;
```

**Insert above L128 (after its doc comment `/// SDK 2.x: the upscaler API version …`):**

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "only `Upscaler::new` (Vulkan) reads it; the ABI test below still checks it"))]
```

**Insert above L246 (`unsafe extern "system" fn device_proc_addr`) only** — that attribute is what
keeps L217 (`DEVICE_PROC_ADDR`), L229 (`DEBUG_ONLY`), L278 (`debug_noop`) and L284
(`missing_function`) live:

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "the proc-address shim exists for AMD's Vulkan library; nothing on Metal asks for one"))]
unsafe extern "system" fn device_proc_addr(device: vk::Device, name: *const std::ffi::c_char) -> vk::PFN_vkVoidFunction {
```
(the attribute makes the function a liveness root, which is why the other four need nothing. If
you prefer not to rely on that, add the same attribute above each of the other four; same result,
four more lines.)

**Insert above L342 (`pub(crate) struct Library`):**

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "the library never loads on Metal, so its Vulkan entry points and the backend/version it was asked for are never read"))]
```

**Insert above L472 (`unsafe extern "C" fn message`):**

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "AMD's library never loads on Metal, so it never calls back"))]
```

**Insert above L532 (`fn surface_format`):**

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "only `resource` (Vulkan images) uses it; Metal has no FfxApi resources, and the format table stays checked by its test"))]
```

**Insert above L573 (`struct CreateDescs`):**

```rust
// The descriptors only exist to be handed to `ffxCreateContext`, which Metal never reaches.
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "never built on Metal: `Upscaler::new` refuses before it"))]
```

**Insert above L653 (`let mut desc = DispatchUpscale {`) and L678
(`let mut encoder = self.device.create_command_encoder…`):**

```rust
        #[cfg_attr(target_vendor = "apple", allow(unused_mut, reason = "the Vulkan command buffer and the library call are the only mutations, and Metal has no `as_hal_mut`"))]
        let mut desc = DispatchUpscale {
```
```rust
        #[cfg_attr(target_vendor = "apple", allow(unused_mut, reason = "only `as_hal_mut` below needs the encoder mutable; Metal takes the refusal path"))]
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("fsr_fidelityfx_api") });
```

### 4.2 `engine/nvforever/src/dlss/mod.rs`

**Insert above each of L309 (`pub(crate) fn reflex_running`), L324 (`pub(crate) fn
reflex_options`), L359 (`pub(crate) fn reflex_report_line`), L374 (`pub(crate) fn
reflex_sleep`), L389 (`pub(crate) fn reflex_mark`):**

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "Reflex is Streamline's and Vulkan's; only `nv_low_latency.rs` calls it, and Apple has `nv_low_latency_apple.rs`"))]
```
At all five the attribute goes **below the doc comment, immediately above the `fn`** (the doc
comments there are long; keep them with the item).

### 4.3 `engine/nvforever/src/frame_pace.rs`

**Insert above L218 (`pub(crate) fn after_hand_off`):**

```rust
// Its only callers are the pipelined-extract wrapper in `anti_lag.rs`, which Apple does not have;
// the `allow` keeps `pace_log` and `PaceLog`'s fields live through it.
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "nothing wraps the hand-off to pace a Metal frame"))]
```

**Insert above L477 (`fn vsync_mode`):**

```rust
#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "only the surface probe and the tests read present modes, and the probe is not made on Metal (raw-window-metal would trap)"))]
```

### 4.4 `engine/nvforever/src/anti_lag_apple.rs` — (c) rewrites + one (a)

**Replace L34–42** with:

```rust
/// The technique latency reduction would run on, on this GPU: never one on Metal.
pub fn technique(world: &World) -> Option<&'static str> {
    // Neither driver is ever inserted (`nv_low_latency::load` always fails and nothing asks the
    // device for an extension), so this is `None`; the shape stays the Vulkan module's
    // (`anti_lag.rs` `technique`), which is what the settings row's dimming is checked against.
    world.get_resource::<crate::nv_low_latency::NvLowLatency>().map(|driver| {
        if driver.through_streamline() { "NVIDIA Reflex (Streamline)" } else { "NVIDIA low latency" }
    })
}

/// Whether this GPU's driver takes latency reduction (for the settings row).
pub fn available(world: &World) -> bool {
    technique(world).is_some()
}
```

**Replace L26–32** (the `Presenting` doc + struct) with:

```rust
/// The render world's copy of the frame being drawn. Nothing writes it on Metal; it exists
/// so the systems that take `Option<Res<Presenting>>` compile and see nothing.
///
/// The fields are named here because several systems and helpers across the crate take the
/// resource (`dlss::dlss_pass`, `dlss::frame_index`, `dlss::frame_gen`, `frame_gen`'s presenter
/// systems, `nv_low_latency::present_end`/`OutOfBandPresents::of`); on Metal there is no extract
/// system to fill them in, so nothing reads them.
#[cfg_attr(target_vendor = "apple", allow(dead_code))]
#[derive(Resource, Default, Clone, Copy)]
pub(crate) struct Presenting {
    pub(crate) frame: u64,
    pub(crate) on: bool,
}
```
(This file is only ever compiled on Apple — `main.rs:76` chooses it — so a plain `allow` would do;
the `cfg_attr` form is used to match the rest of the patch and to keep the reason attached if the
file is ever reached another way.)

**Replace L51–58** (the `AntiLagPlugin` impl) with:

```rust
/// The switch, and no calls to a driver.
pub struct AntiLagPlugin(pub bool);

impl Plugin for AntiLagPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(LatencyReduction { on: self.0, by_frame_generation: false });
        // Nothing to add on Metal, at the point the Vulkan module adds its systems.
        crate::nv_low_latency::add_systems(app);
    }

    fn finish(&self, app: &mut App) {
        // The line `anti_lag.rs` `finish` logs for a GPU with neither technique, and what its
        // `log_switch` logs for the switch: on Metal the row is dimmed and the switch drives
        // nothing, and this says so once at the start.
        let on = app.world().resource::<LatencyReduction>().active();
        if let Err(why) = crate::nv_low_latency::load(app) {
            info!("latency reduction: {} (not available on this GPU: {why})", if on { "on" } else { "off" });
        }
    }
}
```

Notes on this rewrite:
* `info!` comes from `bevy::prelude::*` (`bevy_log` is re-exported there), already imported L9;
  `World` is already in scope for `technique`/`available`; `App` for the plugin.
* `load(app)` takes `&App`; the `&mut App` of `finish` reborrows.
* `active()` is read *before* the `load` call so the immutable borrow ends.
* The wording deliberately echoes the existing vocabulary (`anti_lag.rs:337` logs
  `latency reduction: on (not available on this GPU)`); the smoke scenarios in
  `tools/smoke/scenarios.toml:26004–26039` run on Linux and match only the Vulkan module's lines,
  so this adds no expectation there. **If you do not want a new log line**, the minimal variant
  is `#[cfg_attr(target_vendor = "apple", allow(dead_code, reason = "nothing on Metal paces
  frames; the switch and its fields are read by the settings row and `frame_gen`"))]` on
  `active`, plus (a) on `load`/`add_systems` in the stub instead of the two calls above.

### 4.5 `engine/nvforever/src/nv_low_latency_apple.rs`

**No edit needed** once §4.4 is applied: `load` and `add_systems` are called from the plugin,
`through_streamline` from `technique`. `present_end`, `OutOfBandPresents::of` and `::around` are
already used by `frame_gen.rs:298, 885, 952, 956` and `fg_presenter.rs:181, 319`.

### 4.6 `engine/vendor/bevy_render/**`

No edit (§5).

---

## 5. Vendored `bevy_render`: nothing to fix, and why

The port's change is complete and warning-free on Apple:

* `renderer/mod.rs:1` gates the whole `raw_vulkan_init` module off; every remaining reference to
  it (`initialize_renderer`'s parameter L203, `additional_vulkan_features` L234, the raw
  `Instance` L239, the raw device L373, the `RenderResources` field L392) is gated with the same
  `all(feature = "raw_vulkan_init", not(target_vendor = "apple"))`, and the fallbacks
  (`Instance::new` L232, `request_device` L370) use `any(not(feature = …), target_vendor =
  "apple")` — so exactly one binding of `instance`, `device`/`queue` and no
  `additional_vulkan_features` exists on Apple.
* `lib.rs:549,559` and `settings.rs:174,202,238,247,263,281` are the same predicate; the only
  consumers of the removed tuple field are the gated `self.5` in `unpack_into` (`settings.rs:204`)
  and the gated constructor/marshalling sites, all in the same block.
* `settings.rs:181`'s `let RenderResources(device, queue, adapter_info, render_adapter,
  instance, ..) = self;` keeps working with five fields (`..` may match nothing), and no import
  is used only by the gated code (`Instance`, `Trace`, `ForceShaderModelToken`, `Backends` are
  all used by the fallback path).

I checked the same for `wgpu-hal`/`wgpu-ffx`: their `target_vendor = "apple"` cfgs are upstream
and untouched by this branch.

---

## 6. Lints beyond dead code (task item 3)

I read every line the port added, including both new stubs, and checked the clippy default groups
(correctness, suspicious, style, complexity, perf — `perf_overlay/usage.rs:126` shows the repo
already relies on `cfg_attr` for the same purpose, and no `[lints]` table raises anything else):

* **`unused_mut`** — the only non-dead-code lint, 2 of them (§4.1 #25/#26). Both are rustc's,
  both are on `let`s whose mutation lives in the `cfg(not(apple))` half of `dispatch`.
* **`unnecessary_cast`** — none. Every `as` in the touched code is inside a `cfg(not(apple))`
  block (`ffx_api.rs:550, 686`; `memory_budget.rs:226`; `anti_lag.rs`, not compiled). The Apple
  stubs cast nothing; `None::<ReturnCode>` is a turbofish, not a cast.
* **`needless_range_loop`** — none. The only range loop is `ffx_api.rs:480`
  (`(0..1024).take_while(…)`) inside `message`, which is not index-based.
* **`let_underscore_*`** — `ffx_api.rs:694` (`let _ = (&desc, library, context);`) and
  `nv_low_latency_apple.rs:45` (`let _ = presents;`) are `restriction`-group lints, off by
  default. `clippy::no_effect` does not fire on either.
* **`unused_self` / `unnecessary_wraps` / `needless_pass_by_ref_mut` / `missing_const_for_fn`** —
  all `pedantic`/`nursery`, off. The obvious candidates (`through_streamline(&self) -> bool {
  false }`, `read_heaps(_device) -> Result<…>`, the four `Upscaler::new` params that the stub
  refuses) are therefore fine as written; do not "fix" them into a different shape.
* Also checked and clean: the stub signatures keep their parameters named (with `_`) so the
  four types `frame_pace.rs` imports for the Apple twin (`ExtractedWindow`, `RawHandleWrapper`,
  `RenderInstance`, `RenderAdapter`) stay used. `dlss::render_plugin` (L1041) puts
  `#[cfg(not(target_vendor = "apple"))]` on the `return` *inside* `if adapter_name.is_none() { }`,
  which leaves an empty `if` body on Apple: no rustc or default-clippy lint covers that, so leave
  it alone rather than restructuring `render_plugin`. (The variant that was in the tree while I
  read — block removed, `adapter_pin()` → early `default()` → `..default()` — is equally
  lint-free.)

One thing clippy *would* catch but that is not new: lints run on dead code too, so anything
already in `message`, `device_proc_addr`, `send`, `log_switch`, … is already checked on Linux. That
is why the Apple-only list is purely `dead_code`/`unused_mut`.

---

## 7. Linux / Windows behaviour

* Every new attribute is `cfg_attr(target_vendor = "apple", …)` or
  `cfg(not(target_vendor = "apple"))`; under a Linux build they expand to nothing, so the Linux
  warning set and code are byte-identical to today (this is the same discipline as the repo's
  `cfg_attr(not(windows), allow(dead_code))` uses).
* The 10 `cfg(not(apple))` constants in §4.1 exist only on Linux/Windows, where their two
  consumers (`resource`, `Upscaler::new`) also exist — nothing else names them (`grep` verified
  per constant; the tests assert literals).
* No runtime behaviour changes anywhere on Linux or Windows. On Apple the only change is one
  `info!` line at start-up (`latency reduction: off (not available on this GPU: NVIDIA low
  latency is a Vulkan extension (VK_NV_low_latency2) and this device is Metal)`), or none at all
  if you take the (a) fallback in §4.4.
* Windows-only code (`dlss/win.rs`, `ffx_api::sys` Windows half) is not affected: the
  `allow(dead_code)`s are on items that Windows *uses*, and `cfg(not(apple))` is true there.

---

## 8. Riskiest fixes, in order

1. **The 10 `cfg(not(target_vendor = "apple"))` constants** (`ffx_api.rs` #1–10). This is the
   only place an item disappears, so a missed reference is a hard `E0425` on macOS that Linux CI
   will not catch. Verified users: `CREATE_CONTEXT_DESC_TYPE_UPSCALE` → L609; `UPSCALE_ENABLE_*`
   → L610; `RESOURCE_*` → L552/559/561 — all inside `#[cfg(not(apple))]` functions already. No
   test names them. If you want zero compile risk, swap each for
   `#[cfg_attr(target_vendor = "apple", allow(dead_code))]`; the warning goes away the same way.
2. **Relying on `allow(dead_code)` as a liveness root** (3 places: `device_proc_addr`,
   `surface_format`, `after_hand_off`). Verified behaviour, but non-obvious: if a later refactor
   drops one reference inside those functions, 1–4 new warnings appear elsewhere
   (`SURFACE_FORMAT_*`, `PaceLog`'s fields). Mitigation: the comments say which items each allow
   keeps alive, and §4.1 gives the one-attribute-per-item variant.
3. **The extra `info!` line on macOS** (§4.4). Observable change at start-up, and it is the only
   way `load`/`active` become used without an allow. Apple-only; Linux smoke scenarios match the
   Vulkan module's wording and are unaffected. Take the (a) fallback if the log line is not
   wanted.
4. **`allow(unused_mut)` on `desc`/`encoder`**: inert and harmless, but note an `allow` here will
   never fail if the code later mutates `desc` on Apple — if you would rather keep the guard,
   restructure `dispatch` instead (an early `#[cfg(target_vendor = "apple")] return Err(…)` before
   `desc` is built) — but that cascades: `DispatchUpscale` construction, `resource`,
   `surface_format` and the format constants would all go dead and need their own treatment. Not
   recommended.
5. `dlss`'s five allows are the mildest: the items are a documented API surface and every one is
   used on Linux.

---

## 9. How to confirm (after the patch, when the shared target dir is free)

```bash
# separate target dir so this does not serialise against the shared build
cd engine && CARGO_TARGET_DIR=$TMPDIR/nvf-clippy \
  cargo clippy -p nvforever --all-targets --release --locked -- -D warnings
```
and the CI command unchanged, on Linux, to prove nothing regressed. To cross-check the 41-item
list first, on macOS:

```bash
cd engine && CARGO_TARGET_DIR=$TMPDIR/nvf-clippy cargo clippy -p nvforever --release --locked 2>&1 \
  | grep -E "^(warning|error)" | sort | uniq -c | sort -rn
```

The names in the output should be exactly §3.1–§3.5; if the count is 42, the extra one will be in
`ffx_api.rs` (the only file where I had to model rustc's field grouping), and the fix is the same
`cfg_attr(target_vendor = "apple", allow(dead_code))` on the named item.

---

## 10. Out of scope, but found while reading (no warning; do not fix in this PR)

`memory_budget.rs:183–186`: the `#[cfg(not(windows))] fn read_ram` reads `/proc/meminfo`, so on
macOS it returns `None` (the file does not exist). Combined with `integrated()` being true on
Apple Silicon (`read_vram` → "an integrated GPU: its memory is the RAM"), the *whole* pressure
path is inert on the port: `ram_mb`/`vram_mb` are `None`, `limits_for` keeps the defaults, and
`RAM_PRESSURE` never presses. That is a real portability gap (macOS has `hw.memsize` /
`host_statistics64`), not a lint, and it deserves its own issue rather than a lint-cleanup PR.
