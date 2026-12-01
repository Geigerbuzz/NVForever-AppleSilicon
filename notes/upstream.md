# Upstream issue and PR: macOS / Apple Silicon (Metal)

Branch `apple-silicon` off `main` (`f4dbc82`), one commit `1b75f5d` ("macOS/Apple Silicon:
build and run on Metal"), 11 files, +200/−17. The repo was read only; nothing in it was
edited. Issue numbers are placeholders (`#<n>`).

**Read this before posting.** The commit does not yet contain the documentation changes this
report proposes: the `engine/vendor/README.md` paragraph, the `docs/design/dependencies.md`
correction, the `docs/status.md` CI-row sentence, and the `NVForever (2026-11-16, Apple)`
marker comments in the vendored `bevy_render` files. The PR description below describes the
PR as it should be after those are added. Either add them first, or trim the corresponding
lines.

---

## 0. What I checked and what it found

### Existing statements about platform support

| Where | Text | Accurate? |
|---|---|---|
| `docs/design/dependencies.md`, §CI (last line) | "Windows and macOS are not run in CI; the local checks in CLAUDE.md cover them before each push." | **False for macOS.** `CLAUDE.md` ("Checks before every push") lists only the cargo/Python commands; no macOS step, no Mac-specific build. |
| `.github/workflows/ci.yml`, line 20 (header comment) | "# Windows/macOS are covered by the local checks in CLAUDE.md before each push." | Same false claim. |
| `.github/workflows/release.yml`, matrix | `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu` only | Accurate; no macOS archive is built. |
| `docs/status.md`, "CI" row | "Linux job on pushes to main and on every pull request…" | Accurate, and it does not mention macOS. |
| `docs/status.md`, "Releases" row | "…builds Windows and Linux archives with launchers…" | Accurate. |
| `README.md`, Getting started | "Run `nvforever.exe` (or `./nvforever.sh` on Linux)"; "NVIDIA DLSS … (Windows)" | No macOS claim, but implicitly a Windows/Linux program. |
| `docs/development.md` | Build/run instructions with a Windows PowerShell example; no platform matrix | No macOS claim; no macOS instructions either. |
| `docs/design/dependencies.md`, dependency table | "`wgpu` (Vulkan/Metal/DX12)" | A crate capability, not a support claim. |
| `crates/fnv-install/src/lib.rs:150,608,740` | macOS-aware home directory and `/var` → `/private/var` symlink handling | Incidental code that already handles macOS paths; not a statement that the engine builds there. |

No other file claims macOS support. The false sentence is duplicated in exactly two places
(`dependencies.md` and the `ci.yml` comment); `docs/status.md` does not repeat it.

### Existing macOS / Apple / Metal work

Searched GitHub on 2026-11-16 through the REST search API (unauthenticated; `gh` is not
installed here), issues and pull requests, open and closed:

- `macos in:title` → 0; `"Apple Silicon"` → 0; `apple in:title is:issue` → 0;
  `metal in:title is:issue` → 0; `darwin in:title` → 0; `platform in:title is:issue` → 0.
- `"macOS"` in the body → 5, all unrelated: #89 and #22 (CI jobs/minutes), #2301 and #2107
  (Linux crash/memory work), #1 (crate move).
- `"Metal"` in the body → 23, all the material/shading sense of the word.
- `apple` in the body → 0.

**No open or closed issue or PR exists for macOS or Apple Silicon.** The issue below is safe
to open as the first one. (Caveat: GitHub search indexes text, not code, and the request was
unauthenticated; the counts above are what it returned at the time. The local clone is shallow
— `f4dbc82` and nothing older — so the GitHub search, not the local log, is what rules out
earlier work.)

### Two things to settle before the PR is ready

1. **Does the maintainer want the platform at all?** If not, the issue still has value as the
   docs correction. The PR should stay a draft until that is answered.
2. **The pre-port build log was not kept.** There is no `target/` in this checkout, so the
   issue says "does not build" and explains the Vulkan-only paths, but quotes no compiler
   output. If you still have the first errors, add the first few lines under "Evidence";
   otherwise offer to rebuild `main` and paste them.

**Posting order** (CLAUDE.md, "Claiming work"): issue first, then `gh pr create --draft` with
`Part of #<n>`, then comment the draft's link on the issue. Mark it ready only when the push
checks pass. Ask for the `human contributor` label on the issue if you want the project's AI
sessions to leave it alone (owner decision #1254); a human PR is not covered by that rule.

---

## 1. Issue

**Template:** `.github/ISSUE_TEMPLATE/5-feature.yml` (Feature or idea). The alternative,
`4-build-or-tool.yml`, is for a user asking for build help and requires a pasted error and
tool versions; this is a contributor proposing work, which is what the project's own issues
look like (e.g. #2325). If the maintainer prefers, it can be relabelled/refiled as a build
report — say so in the first comment rather than opening two.

**Title**

```text
[Feature] macOS/Apple Silicon: a minimal Metal port (the engine does not build there today)
```

**Labels:** `enhancement` (set by the form). `build` would also fit, but the form sets
`enhancement` and the maintainer can add the rest.

**Body**

```markdown
### What you would like

macOS on Apple Silicon: the engine built for `arm64-apple-darwin` and running on Metal. It
does not build there today; the work on a local branch `apple-silicon` (one commit `1b75f5d`
on `f4dbc82`, 11 files, +200/−17) makes it build, render the Goodsprings cell, and hold
60 fps. The costs and the rough edges are below.

The engine takes a Vulkan device for granted in a handful of places, and on Apple wgpu has no
Vulkan backend at all:

- `engine/vendor/bevy_render`: Bevy's `raw_vulkan_init`, which the engine turns on for
  `anti_lag.rs`, is gated off on Apple (`not(target_vendor = "apple")` at every use in
  `src/lib.rs`, `src/renderer/mod.rs` and `src/settings.rs`), so the plain `Instance::new`
  and `request_device` path runs. That is another change to a vendored crate and would get an
  entry in `engine/vendor/README.md`.
- `anti_lag_apple.rs` and `nv_low_latency_apple.rs` (new): `VK_AMD_anti_lag` and
  `VK_NV_low_latency2` are Vulkan extensions, so Apple gets stub modules with the same names
  and surface, selected by `#[cfg_attr(target_vendor = "apple", path = …)]` in `main.rs`. The
  Vulkan files themselves are untouched.
- `memory_budget.rs`: Metal has no `VK_EXT_memory_budget`; `read_heaps` fails as it does on a
  device without the extension, and the caches keep their full limits.
- `ffx_api.rs`: the FidelityFX API library is Vulkan's; every entry point refuses on Metal.
- `frame_gen.rs`: the "storage without format" probe answers false.
- `frame_pace.rs`: the present-mode probe is skipped on Apple. A window's `NSView` is the
  main thread's; making a second surface on the render thread trapped in `raw-window-metal`
  [observed].
- `dlss/mod.rs`: `TEXTURE_BINDING_ARRAY` and `BUFFER_BINDING_ARRAY` are disabled on Apple.
  wgpu refuses a bind group with both a binding array and a uniform buffer (wgpu-core 30
  `validate_binding_arrays`), and `NifSurface`'s extension uniform shares `StandardMaterial`'s
  group with its arrays. Bindless off is slower; see "Costs and limits".

### Why

The docs say macOS is already covered: `docs/design/dependencies.md` §CI ("Windows and macOS
are not run in CI; the local checks in CLAUDE.md cover them before each push") and the same
sentence in the `.github/workflows/ci.yml` header. `CLAUDE.md` has no macOS step, and the
engine does not build on Apple today. As written the sentence is false: a contributor on a
Mac follows it and finds nothing that works. That correction is worth making whether or not
the port is wanted.

With the port, a Mac can build and run the engine from source. It is also the only platform
that exercises Bevy's non-Vulkan renderer path and the Metal backend of every crate we use;
the Windows and Linux builds never do.

### Kind

Other — a platform bring-up, not a part of the original game. (The form's nearest option;
"Tool, test or developer aid" does not fit either.)

### How the original game does it

Not applicable: *Fallout: New Vegas* has no macOS version and there is nothing to compare.
No game data is involved in the port; the engine only reads the player's own `Data` folder.

### Evidence [observed, 2026-11-16]

One machine: M2 Pro, macOS 27, `arm64-apple-darwin`, Rust stable.

- `cargo build --release` in `engine/` completes. About 41 warnings on Apple, mostly dead code
  from the Reflex/FidelityFX paths that are stubs here.
- The Goodsprings cell renders: 1948 references, 532 models, terrain, LOD and shadows. The
  log has no wgpu validation error and no panic.
- 60 fps at 1280x800, vsync-capped; one CPU thread is the limit (not profiled further).
- Not built or run on Windows or Linux. No smoke scenario, no parity-lab run, no fnvtool run.
  This is one machine, not the reference hardware, and the figures are a first look, not a
  benchmark.

The first build log was not kept before the branch was changed; if the exact errors matter
before deciding, I can rebuild `main` on the Mac and paste them.

### Costs and limits

- **Bindless off.** Material binding is slower on Apple. There is no number for the cost:
  with the features disabled there is nothing to compare against on this machine.
- **Presentation.** It looks capped at 60 Hz on a 120 Hz ProMotion panel. The present modes
  are not read on Apple (above), so this is an observation, not a diagnosis.
- **Warnings.** `cargo clippy --release --locked --all-targets -- -D warnings` is not clean
  on macOS (the ~41 warnings).
- **Upscalers.** DLSS, Reflex and the FidelityFX API library are Vulkan/Windows-only and are
  off here. FSR through the vendored `wgpu-ffx` is untested: its shaders are SPIR-V, and I
  have not checked what wgpu's Metal backend does with them.
- **GPU memory budget.** Unavailable, so the asset caches keep their full limits; RAM still
  scales them.
- **Releases.** This adds no macOS archive to `release.yml`; it would be a source build only.

### Done when

- You say whether the platform is wanted, and whether it is "unsupported source build" or
  something releases and CI should cover later.
- If yes: the vendored `bevy_render` gate is written up in `engine/vendor/README.md` with
  `NVForever (…, Apple)` comments at each site, the false CI sentence is corrected, and the
  `CI` row in `docs/status.md` says macOS is a source build only.
- If yes: the warnings are fixed or accepted, and someone with a Mac runs `tools/smoke` with
  `--exe` / `--data` to see whether the scenarios work off Windows.
- If no: I send only the docs correction.

### Questions

1. Do you want macOS at all? It is not in the releases, CI cannot run it, and someone has to
   keep it building. A source-only, best-effort port is what I can offer.
2. Is gating the vendored `bevy_render` patch the way you want it? Stable Rust has no `cfg`
   alias, so it is the same attribute repeated at each use. The alternatives are an engine
   feature around it, or carrying it outside `main` until Bevy follows the backends itself.
3. The bindless workaround is the part I like least. Is a separate bind group for
   `NifSurface`'s extension uniform the right fix, as its own issue and PR?

---

I searched the open and closed issues and pull requests for macOS, Apple and Metal work
before starting (2026-11-16): none. This is a human contribution; if you keep it, the
`human contributor` label keeps the sessions off it (#1254).
```

---

## 2. Pull request

**Title**

```text
macOS/Apple Silicon: build and run on Metal
```

**Body** (`.github/pull_request_template.md`, one topic)

```markdown
Part of #<n>

## What changed

macOS on Apple Silicon (`arm64-apple-darwin`, Metal) builds and runs. One topic: make the
engine build and run where wgpu has no Vulkan backend. Every gate is
`cfg(target_vendor = "apple")` or its negation, so Windows and Linux compile and behave as
before; nothing here is a new game behaviour.

- `engine/vendor/bevy_render` (`src/lib.rs`, `src/renderer/mod.rs`, `src/settings.rs`): every
  use of the `raw_vulkan_init` feature is also gated `not(target_vendor = "apple")`, so the
  plain `Instance::new` / `request_device` path runs. Written up in
  `engine/vendor/README.md`; each site carries an `NVForever (2026-11-16, Apple)` comment.
- `engine/nvforever/src/anti_lag_apple.rs`, `engine/nvforever/src/nv_low_latency_apple.rs`
  (new): the same names and surface as the Vulkan drivers. `available` is false, the settings
  row is dimmed, `load` says why, and nothing presents out of band. Selected by
  `#[cfg_attr(target_vendor = "apple", path = …)]` in `main.rs`; `anti_lag.rs` and
  `nv_low_latency.rs` are untouched.
- `memory_budget.rs`: `read_heaps` returns `Err("Metal has no VK_EXT_memory_budget")`, the
  same path a Vulkan device without the extension takes. RAM reading is unchanged.
- `ffx_api.rs`: `resource`, `Upscaler::new` and the dispatch refuse on Apple; the FidelityFX
  API library is Vulkan's.
- `frame_gen.rs`: `storage_without_format` answers `false` on Metal.
- `frame_pace.rs`: `log_present_modes` logs that it does not read the present modes on Apple
  instead of making a second surface (`NSView` is main-thread only; it trapped in
  `raw-window-metal`).
- `dlss/mod.rs`: `render_plugin` sets `disabled_features = TEXTURE_BINDING_ARRAY |
  BUFFER_BINDING_ARRAY` on Apple. wgpu refuses a bind group with both a binding array and a
  uniform buffer, and `NifSurface`'s extension uniform shares `StandardMaterial`'s group with
  its arrays.
- Docs: `docs/design/dependencies.md` §CI corrected (macOS is not covered by the local checks,
  and no macOS archive is released); new paragraph in `engine/vendor/README.md`; the `CI` row
  in `docs/status.md` says macOS is a source build only.

One commit, signed off (`git commit -s`).

## How it was checked

**Checked on:** macOS 27, `arm64-apple-darwin`, M2 Pro (one machine).

- `cargo build --release` in `engine/` completes. About 41 warnings on Apple, mostly dead code
  in the Reflex/FidelityFX paths that are stubs here; `cargo clippy -- -D warnings` is **not**
  clean on macOS.
- Ran with my own install: the Goodsprings cell renders (1948 references, 532 models,
  terrain, LOD, shadows). No wgpu validation error and no panic in the log.
- 60 fps at 1280x800, vsync-capped. One CPU thread is the limit; not profiled further.
- No smoke scenarios run (the change adds none and I selected none), no parity lab, no
  fnvtool run.

**Not checked:**

- Not built or run on Windows or Linux. The non-Apple arms are untouched and the gates are
  `not(target_vendor = "apple")`, but that is reading the diff, not a build.
- No Intel Mac, no other Apple Silicon model, no release packaging, no CI.
- No upscaler or frame generation on Apple: DLSS, Reflex and the FidelityFX API library are
  Vulkan/Windows-only and refuse here; FSR through `wgpu-ffx` is untested (SPIR-V shaders).
- No numbers for the bindless cost: with the features off there is nothing to compare
  against on this machine.
- No new test: the change is `cfg` gating and stubs. The build on Apple is the check; a macOS
  smoke scenario would need a decision about how the runner selects platform-specific ones.

**Known limits:**

- Presentation looks capped at 60 Hz on a 120 Hz ProMotion panel. The present modes are not
  read on Apple, so this is an observation, not a diagnosis.
- Bindless off slows material binding on Apple.
- About 41 warnings outstanding.
- The GPU memory budget is unavailable, so asset caches keep their full limits (RAM still
  scales them).

**For the maintainer to run:** `cargo clippy --release --locked --all-targets -- -D warnings`
in `engine/` on macOS (it would fail on the warnings today), the Windows and Linux builds, and
the smoke scenarios.

## Clean-room checklist
See [CONTRIBUTING.md](https://github.com/LootJunkieAzza/NVForever/blob/main/CONTRIBUTING.md#clean-room-rules).
- [x] No game data, goldens or game-derived dumps are included.
- [x] Format and behaviour facts are written in `docs/spec-notes/` and tagged
      `[documented]` (with a source), `[observed]` or `[hypothesis]`.
- [x] Nothing was taken from leaked, decompiled or disassembled Bethesda/Gamebryo code
      (no Ghidra, IDA or similar on the game or the G.E.C.K.), and nv-rs was not opened.
- [x] Every new constant or behaviour is backed by a cited source or an observation
      in the original game, and no text the game shows was transcribed from it.
- [x] No parity-lab goldens, scenarios, tolerances or comparators were changed to make
      a test pass.
- [x] This is my own work (or I have the right to submit it), I license it under
      GPL-3.0-or-later, and my commits are signed off (`git commit -s`, the
      [Developer Certificate of Origin](https://developercertificate.org/)).

Notes on the checklist: the change adds no game-format or game-behaviour facts, so there is
no spec note; the two platform claims in comments are [observed] (the `raw-window-metal`
trap) and [documented] (wgpu-core 30 `validate_binding_arrays`). The new strings are log
lines. No new crate and no `Cargo.toml` change, so `cargo deny` is not called for.
```

---

## 3. Proposed `engine/vendor/README.md` paragraph

Insert after the `raw_vulkan_init` block, whose last paragraph ends "Drop this change when a
Bevy release makes the feature follow the backends.", and before "Window images for another
thread":

```markdown
Apple gate (2026-11-16, macOS/Apple Silicon, #<n>), the same feature: every use of
`raw_vulkan_init` is also gated `not(target_vendor = "apple")` (`src/lib.rs`,
`src/renderer/mod.rs` and `src/settings.rs`), so an Apple build takes `Instance::new` and
`adapter.request_device` as a build without the feature does, and no `RawVulkanInitSettings`
is read. The feature exists to hand the instance and device to Vulkan extensions; Metal has
no Vulkan backend at all, and Bevy's default backends (`Backends::all()`) still name Vulkan,
so without the gate an Apple build goes down the raw-Vulkan branch for no purpose. Each part
is marked by a comment starting `NVForever (2026-11-16, Apple)`. Windows and Linux compile
and run what they did before. Drop it with the change above, when the feature follows the
backends by itself.
```

House-style checks: names the crate/version section it belongs to, says where each part is
marked, says why it exists, what upstream does instead, and when it can be dropped. The
marker comments are not in commit `1b75f5d` yet — add
`// NVForever (2026-11-16, Apple): no Vulkan backend here; take the plain wgpu path.` at each
of the sixteen `cfg` sites in that crate (or one per file) before claiming them in this
paragraph.

---

## 4. Proposed `docs/design/dependencies.md` correction

Replace the last sentence of §CI:

> Windows and macOS are not run in CI; the local checks in CLAUDE.md cover them before each
> push.

with:

> Only Linux runs in CI. Windows is covered by the local checks in CLAUDE.md before each push,
> on the owner's machine; macOS is not built or tested anywhere, and no macOS archive is
> released (see #<n>).

**Companion, same claim in `.github/workflows/ci.yml` line 20:** replace

> `# Windows/macOS are covered by the local checks in CLAUDE.md before each push.`

with

> `# Windows is covered by the local checks in CLAUDE.md before each push; macOS is not built`
> `# or tested anywhere (#<n>).`

`docs/status.md` does not repeat the false claim (its "CI" row says "Linux job", its
"Releases" row says Windows and Linux). With the port, append to the `CI` row:
"macOS is a source build only (#<n>), not in CI or the releases." Without the port, no
`status.md` change is needed.

---

## 5. What the maintainer is likely to object to

1. **"We never supported macOS; the releases and CI say Windows and Linux."**
   Agreed, and the PR does not add a release. But `dependencies.md` and `ci.yml` do claim the
   platform is checked locally, and `CLAUDE.md` has no such step. The docs fix stands on its
   own even if the port is declined.

2. **"The vendored `bevy_render` patch grows again, and with no marker comments."**
   Fair. The commit as it stands adds sixteen `cfg` attributes and no `NVForever (…, Apple)`
   comments, which the file's own entries all have; add them. A single shared predicate is not
   available on stable Rust, so it is repetition or a new engine feature wrapping the
   dependency. Repetition is the smaller change; if they prefer a feature, that is a different
   PR.

3. **"Who maintains it? It will rot, and it is not in CI."**
   Honest answer: no promise beyond this branch. The Apple surface is sixteen `cfg` attributes,
   two stub modules and a handful of small gate functions. If it rots, delete it; the Windows
   and Linux paths do not depend on it.

4. **"Bindless off is a hack; fix `NifSurface`'s bind group instead."**
   Agreed. The extension uniform should have its own group (or the arrays should not share
   `StandardMaterial`'s), but that touches the material shaders and every user of
   `NifSurface`; it is not a bring-up change. Proposed as a follow-up issue if the port lands.

5. **"60 Hz on a 120 Hz panel is a bug, not a platform limit."**
   Possibly. The present modes are not read on Apple because the probe traps, so this is
   undiagnosed. I can investigate `PresentMode` and the display link next; the PR does not
   claim it is fixed or unfixable.

6. **"`-D warnings` is the project's rule, and this adds ~41 warnings."**
   True, and `engine` clippy on macOS would fail today. Either the warnings are fixed in this
   branch (mostly dead-code warnings from unused stubs; mechanical but noisy) or the PR
   stays unmergeable. Say which they want before spending the time.

7. **"No tests, no smoke, no parity runs."**
   True. There is no testable game behaviour here; the platform build is the check. The smoke
   runner itself is cross-platform (`EXE_NAME` follows `os.name`, and scenarios already take
   `known_failing = { linux = … }`), but the scenarios were written and checked against the
   Windows build and I did not try them here. If they want a macOS scenario, that is a
   separate decision about platform-specific scenarios.

8. **"One M2 Pro is not a platform."**
   True: no Intel Mac, no M3/M4, no CI. The claim in the issue is exactly one machine, and no
   more.

9. **"`target_vendor = "apple"` also gates iOS/tvOS."**
   The gate is about the backend (no Vulkan on any Apple platform), which is why it is
   `target_vendor` and what the vendored wgpu code uses. The window-specific messages say
   macOS because only macOS can host this window. Narrow to `target_os = "macos"` if they
   prefer; it changes nothing today.

10. **"Who has `Data` on a Mac? The game is Windows-only."**
    A real user supplies their own install (Wine, a copied `Data` folder, an external drive).
    The port is for contributors and for the engine's portability, not a shipping platform;
    say so if it becomes a release question.

Also worth anticipating: the contributor is human, so the `human contributor` label (owner
decision #1254) is the right one if the maintainer wants the project's AI sessions not to
branch against it. The PR is a human PR, which their rule for sessions does not forbid.
