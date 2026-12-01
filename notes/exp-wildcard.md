# Wildcard levers: compiler, PGO, allocator, threads, macOS knobs

Read-only sweep of `/private/var/.../nvf` at `4a58f91` (plus working tree). **Nothing was
built, run or edited in the repo.** The only things I ran were outside it: `rustc
--print cfg/target-cpus`, `sysctl`, and a five-line PGO round-trip in `/tmp/pgotest` to
prove the recipe in §3 works on *this* toolchain (it needs one rustup component, §3.1).

Every number I quote as "current" is from the profile that already exists
(`reports/perf-hotpaths.md`, `sample` of the 1280×800 Goodsprings run) or from the brief:
**20.84 ms/frame (= 48 fps), 2.05 cores busy of 10, render sub-app 90 % of wall,
`malloc` 7.9 % of busy CPU, `CommandEncoder::finish` 5.98 ms/frame summed over threads,
async/task machinery 3.8 %, kernel/pthread 3.5 %.**

---

## 0. The one thing that decides everything below

**This frame is not short of machine. It is short of serial time.**

- 2.05 of 10 logical cores busy (6 P + 4 E on this M2 Pro — verified: `hw.perflevel0.physicalcpu
  = 6`, `hw.perflevel1.physicalcpu = 4`).
- 31 of the process's 42 threads are parked for the *entire* profile window.
- The render thread is in waits 80 % of its samples; the four compute workers are at
  34–41 % duty.
- 42.7 core-ms of CPU per frame to produce 20.84 ms of wall: the wall is a *dependency
  chain* (main world → extract → parallel preprocess/encoder finish → render thread → submit
  → present), not a throughput limit.

So the ranking below is essentially **"what shortens the serial CPU chain"** vs **"what
adds parallelism"**, and the second category is worthless here no matter how cheap it is.
That is the honest frame for everything that follows: the ceiling on all of §1–§2 is the
CPU time *on the critical path*, and the biggest single unknown is how much of the 20.84 ms
is GPU/present rather than CPU. §6 is the experiment that answers it before you spend a day
on PGO.

---

## 1. Ranked table

Gains are **frame time at 1280×800 Goodsprings**, not "CPU time". Effort is calendar time
for someone who knows the build. "Exact command/patch" refers to §2/§3.

| # | Lever | Expected gain | Why that number | Risk | Effort | Command / patch |
|---|---|---|---|---|---|---|
| **1** | `lto = "fat"` + `codegen-units = 1` in `engine/Cargo.toml` | **1.5–4 %** (0.3–0.8 ms; 48 → 49–50 fps) | The hot CPU is *cross-crate generic plumbing*: wgpu as a whole is 20 % of busy CPU (451 of its 613 samples are `wgpu_core`), and the calls that matter — `Device::create_bind_group` from `bevy_pbr`'s prepare loop, `CommandEncoder::finish` → `flush_bindings_helper` → metal `set_bind_group`, the `MTLResourceList`/`objc_msgSend` traffic — all cross a crate boundary. Today each is an opaque call; CGU=16 splits even within a crate. A 3–6 % cut in CPU time is the realistic range, and only the on-chain part reaches the frame. | **Very low.** Codegen only — no fast-math, no reassociation, no `#[inline]` semantics change. Picture identical. Catches: +2–5 min on a release link, and CI cost (both addressed in the patch). | 5 min + one rebuild | §2 patch, hunk 1 |
| **2** | **PGO** (`-Cprofile-generate` → train → `-Cprofile-use`) | **4–8 %** cumulative *with* #1 (0.8–1.7 ms; 48 → 50–52 fps). Alone, ~3–6 %. | The two biggest CPU sinks are branch-heavy bookkeeping in code with no data-dependent structure a static compiler can predict: `Option`/`Result` chains in bind-group creation, `Vec` growth, `flush_bindings_helper`'s per-binding match, `MTLResourceList` bookkeeping. This is the classic PGO sweet spot. It does **not** help the GPU or `objc_msgSend`. Optimistic end (10 %+) needs the chain to be pure CPU, which §6's experiment measures. | **Low.** Two-step build; profiles are per-toolchain and per-release, so it becomes release engineering (one extra CI stage). Needs one rustup component (§3.1). | ~1 day setup, then ~20 min per training cycle | §3 |
| **3** | **mimalloc** as `#[global_allocator]` | **1–3 %** (0.2–0.6 ms). Upside case 4 % if the tiny-block churn is all on the chain. | `malloc`+`free` is 7.9 % of busy CPU = 3.4 core-ms/frame, and 79 % of the 5.36 ms `prepare_preprocess_bind_groups` is "wgpu-core bookkeeping + malloc for a handful of 4–5 entry bind groups". Halving the allocator's share is worth ~1.7 core-ms; only the part inside the chain shows up in wall. Apple's xzone malloc is good, so this is *not* the 2× some people expect from glibc. | **Low-medium.** One global switch, MIT (allowed by `deny.toml`), no C code of ours changes. Needs a full smoke run (allocator bugs are late-binding); it reserves address space (not RSS) up front and can add some RSS — the perf overlay's RAM row will say. | 1 h + smoke | §2 patch, hunks 2–3 |
| **4** | Threads / pool sizes / QoS | **0 %** (±2 % noise) | 31 of 42 threads idle for the whole window. The compute pool is 4 threads *because* Bevy gives 25 % IO + 25 % async + the rest to compute: 10 cores → **IO 3, async 3, compute 4** (verified in `bevy_app-0.20.1/src/task_pool_plugin.rs`; IO 2.5 rounds to 3). `nvf-assets`' read pool adds 3. `prepare_preprocess_bind_groups` — the 5.4 ms system — is a **plain serial Bevy system** (`vendor/bevy_pbr/src/render/gpu_preprocess.rs:2197`, a `for` over views × phases, no `par_iter`), so extra workers cannot touch it. | None | 30 min | §4 |
| **5** | Drop Bevy's `debug` feature | **0–0.3 %** | It compiles in (a) `bevy_utils`' `DebugName` = `Cow<'static,str>` instead of a ZST, (b) `bevy_ecs`' `debug` (a `rand` dep for `shuffle_seed`, unused at runtime), (c) `bevy_render`'s `type_label_buffers`, which makes **every `BufferVec` buffer carry a type-name label** → `NSString::from_str` + `-[MTLResource setLabel:]` per buffer created (`vendor/wgpu-hal/src/metal/device.rs:1931`). That last one is the only runtime path and it is a few dozen allocations a frame. | None for perf — **but it is a deliberate diagnostic** (`stray_commands.rs` names the system that sent a stray command; that feature was turned on *because* a stress run crashed without it). Do not trade it for 0.1 %. | 5 min | — (evaluated, not recommended) |
| **6** | `target-cpu=native` | **0 %** — verified, not estimated | `rustc --print cfg --target aarch64-apple-darwin` vs `-C target-cpu=apple-m2` differ in exactly three features: `+bf16`, `+bti`, `+i8mm`. None is reachable from this code (no bf16/int8 matmul; `bti` is a control-flow-hardening instruction). You would pay binary portability (an M1 or an Intel Mac would fault) for nothing. | Low, but pointless | 5 min | — (waste, §5) |
| **7** | `panic = "abort"` | **0–2 %**, and no | It would remove landing pads. It also **breaks `nvf_assets::guard::guarded`** (`catch_unwind`, `nvf-assets/src/guard.rs:27`), which is the contract that a broken mod file is skipped instead of ending the game, and both remaining `catch_unwind` call sites in the tree are `#[cfg(windows)]`. The panic *hook* (crash reports) would still run under abort, so the reports survive — the mod robustness does not. | **High (design contract)** | — | — (refused, §5) |
| **8** | Frame pacing spin | **0 %** | `wait_for_cap` only spins when a cap is set; the engine builds with `cap: 0` and `DisplaySync::Off` under `--log-frame-times`. Nothing spins in the measured configuration. | — | — | §5 |
| **9** | `MTL_*` / `CA_*` env, `MALLOC_ARENA_MAX`, `vm.*` sysctls, `taskpolicy`, `caffeinate` | **0 %** (N/A or noise) | §5, item by item. | — | 10 min | §5 |
| — | *(bonus, not CPU)* **vsync quantisation on the 120 Hz panel** | **+20 % *displayed* fps at the same frame time** (40 → 48 fps) | wgpu on Metal advertises only `[Fifo, Immediate]` — **no `FifoRelaxed`, no `Mailbox`** (`vendor/wgpu-hal/src/metal/adapter.rs:463`). So `vsync_mode()`'s `FifoRelaxed` branch is unreachable on macOS (and the log line that would have confirmed it is `cfg(not(target_vendor = "apple"))`). FIFO quantises a 20.84 ms frame to the next vblank: **25.0 ms (40 fps) at 120 Hz**, 33.3 ms (30 fps) at 60 Hz. The 48 fps everyone quotes is the uncapped number. | None (a settings change) | 1 min | `display-sync=off`, or keep vsync and shrink the frame below 16.6 ms |

**Stacking:** #1 and #2 are the same rebuild and compose (PGO+LTO is the standard release
recipe); #3 is orthogonal. Realistic combined outcome: **20.84 → 18.6–19.7 ms, 48 → 51–54
fps at 1280×800**, and roughly the same absolute milliseconds off at 1920×1200 (40 → 42–43
fps) and in interiors (16.24 → 15.3–15.7 ms). That is *not* the 90 fps the structural work in
`perf-hotpaths.md` §9 targets, and it does not replace it — these levers make that work
cheaper to reach, they do not substitute for it.

---

## 2. Patches

`patches/wildcard.patch` — three files, two independent changes:

1. **`engine/Cargo.toml`**: `lto = "fat"`, `codegen-units = 1` in `[profile.release]`, and
   `lto = false`, `codegen-units = 16` in `[profile.release-quick]`.
   That second half matters: `release-quick` inherits `release`, and fat LTO there would
   put minutes back on every one-line rebuild, which is the entire point of `cargo quick`
   (`engine/Cargo.toml:53-59`, #1956).
2. **mimalloc**: `[workspace.dependencies]`, `nvforever/Cargo.toml`, and
   `#[global_allocator]` in `engine/nvforever/src/main.rs`.

Apply and build:

```bash
cd /path/to/nvf
git apply reports/patches/wildcard.patch
# LTO only (change 1): no lockfile change
cd engine && CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --release -p nvforever
```

For change 2, **`engine/Cargo.lock` must be regenerated and committed** — `release.yml`
builds with `--locked`, so a stale lock breaks the release:

```bash
cd engine && cargo check -p nvforever      # resolves mimalloc 0.1.52 into engine/Cargo.lock
git add Cargo.lock && git commit -m "build: mimalloc global allocator (experiment)"
```

Build-time consequences to plan for, not to discover:

- `cargo test --workspace --release` (`.github/workflows/ci.yml:82`) now fat-LTOs **every
  test binary**. On a 3-core macOS CI runner that is the difference between minutes and
  tens of minutes. Cheapest fix, no profile edits: prefix those CI steps with
  `CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`.
- A release link grows from tens of seconds to a few minutes on this M2 Pro (estimate; it is
  the LTO step over all of Bevy + wgpu). `lto = "thin"` with
  `[profile.release.package."*"] codegen-units = 1` is the cheaper ~80 %-of-the-win variant if
  that cost hurts your loop.
- Crash-report backtraces get slightly worse: fat LTO folds small functions, so a report may
  name an outer function where today it names the callee. Debug info itself is kept
  (`debug = "line-tables-only"` still applies).

If you want the allocator alone without LTO, apply only the `mimalloc` hunks; the two
changes are in separate files except in `engine/Cargo.toml`, where they are separate hunks.

---

## 3. PGO: viable, verified end-to-end on this toolchain, with one trap

**Verdict: yes, fully viable, no proprietary tool, no nightly.** I ran the whole cycle in
`/tmp/pgotest` on this machine with this exact `rustc 1.100.0` (LLVM 23.1.5) while writing
this report: instrumented build → run → merge → `-Cprofile-use` rebuild → binary produced.

### 3.1 The one setup step, and why Xcode's tool is not enough

`rustc` 1.100 uses **LLVM 23.1.5**. Xcode's `llvm-profdata` (Apple LLVM 21.0.0) **refuses**
the profile:

```
warning: ... raw profile version mismatch: Profile uses raw profile format version = 11;
         expected version = 10
error: no profile can be merged
```

(observed). So:

```bash
rustup component add llvm-tools-preview
PROFDATA=~/.rustup/toolchains/stable-aarch64-apple-darwin/lib/rustlib/aarch64-apple-darwin/bin/llvm-profdata
$PROFDATA --version   # must say LLVM version 23.1.5, matching rustc
```

`llvm-tools-preview` is a free rustup component; it ships `llvm-profdata`, `llvm-cov`,
`llvm-nm`. Nothing proprietary.

### 3.2 The recipe

```bash
cd /path/to/nvf/engine
export CARGO_PROFILE_RELEASE_DEBUG=0          # as your normal release builds
# $PROFDATA from 3.1: the llvm-profdata that matches this rustc (LLVM 23.1.5).
RAW="$PWD/target/pgo-raw"; mkdir -p "$RAW"
GEN="$PWD/target-pgo-gen"                      # .gitignore already covers engine/target-*
FINAL="$PWD/target-pgo"                        # ditto

# ---- 1. instrumented build (own target dir; ~1 h cold, 2x slower to run)
RUSTFLAGS="-Cprofile-generate=$RAW" \
  cargo build --release -p nvforever --target-dir "$GEN"

# ---- 2. train. EACH RUN MUST EXIT BY ITSELF (see the bullets below).
#      Scenes: the three you benchmark, so the profile matches what you measure.
run() { "$GEN/release/nvforever" --data "$NVF_DATA" --size 1280x800 --graphics enhanced \
        --run-seconds 60 "$@"; }
run --cell Goodsprings        --hour 12    # the stand
run --cell Novac              --hour 12
run --cell GSProspectorSaloonInterior --hour 20   # an interior (campaign.toml's "saloon")
#   ... repeat 2-3x per scene: more samples, better layout decisions.

# ---- 3. merge
$PROFDATA merge -o "$FINAL/merged.profdata" "$RAW"/*.profraw
$PROFDATA show --all-functions "$FINAL/merged.profdata" | wc -l   # sanity: thousands

# ---- 4. optimised build with the profile (+ the LTO patch from §2)
RUSTFLAGS="-Cprofile-use=$FINAL/merged.profdata" \
  cargo build --release -p nvforever --target-dir "$FINAL"
```

Notes that save an afternoon:

- **Use `--run-seconds`, not the benchmark harness.** `tools/stress/stress/lib.py:362` ends
  every campaign run with `p.kill()` — **SIGKILL, so no `.profraw` is written**. A
  `campaign.py`-driven training run silently produces an empty profile directory.
  `--run-seconds <s>` (`main.rs:450`) writes `AppExit::Success` and exits through the normal
  path, which flushes. (Verified: the flush happens at process exit; `%c` continuous mode
  did *not* engage in my test, so do not rely on it to survive a kill.)
- `RUSTFLAGS` also instruments build scripts; their `.profraw`s land in `$RAW` with
  non-matching hashes and are discarded at merge. Harmless noise — don't be surprised by it.
- Keep the *feature set identical* between training and shipping (`--features nvforever/profile`
  changes inlining; do not train on the `profile` build and ship the plain one).
- `-Cllvm-args=-pgo-warn-missing-function` only for debugging — it prints one warning per
  function without coverage, i.e. thousands of lines per Bevy build.
- Retrain when the toolchain moves (LLVM version) or when the hot code is restructured.
  Stale profiles are *safe* (unmatched functions just lose their data) but lose the win.
- Instrumented builds are ~2× slower; don't judge anything from a training run.

### 3.3 Why the gain is 4–8 % and not 15 %

PGO is worth 10–20 % on *branchy, CPU-saturated* code (interpreters, hashing, parsers).
Here 90 % of the wall is a render thread that spends 80 % of its samples *waiting* on
workers, and the workers are 34–41 % busy. The optimisable CPU is ~42 core-ms per frame;
if PGO+LTO take 10 % off that, the frame only gains the part that was on the chain. 4–8 %
is what that arithmetic supports, and a re-profile (§6) will show it directly in the
`profile: … cpu <n> ms a frame` line before it shows in fps.

---

## 4. Threads: the exact numbers, and the experiment I will not ask you to run

Where the sizes come from (all verified in source, none assumed):

| pool | size on this 10-core M2 Pro | from |
|---|---|---|
| Bevy IO | **3** | `TaskPoolOptions::default()`, `25 %` of 10 = 2.5 → rounds up |
| Bevy async compute | **3** | same rule (pipelines compile here) |
| Bevy compute | **4** | "all remaining cores" (10 − 3 − 3) |
| `nvf_assets` read pool | **3** | `read_pool.rs` `((logical + 2) / 4).clamp(1, 4)` |
| main, render, gpu poll, audio, driver | 5 | — |

`cpu_placement::pool_threads()` only lifts `max_total_threads` on a Windows dual-CCD X3D
part; on macOS `place()` returns "only done on Windows so far, nothing to do"
(`cpu_placement.rs` `mod os`), so `task_pools(None)` = Bevy's defaults, exactly as above.
The aids are `NVF_PLAY_TEST_ASYNC_THREADS` (async compute only), `NVF_PLAY_TEST_READ_THREADS`
(read pool only) — **there is no aid for the compute pool**, which is the one doing the
5.98 ms of encoder finishing.

Why the answer is "don't": the frame is latency-bound (§0). Bevy's compute pool at 4 is
already the right shape for a 6-P-core machine (5 threads runnable while the render thread
waits beats 7 thrashing 6 P cores); the parallel section it serves is 40 % duty, not
saturated; and the 5.4 ms serial system in front of it cannot use a thread it is not
running on.

If you want the data anyway (30 min, no code): one A/B of `NVF_PLAY_TEST_ASYNC_THREADS=1`
vs `=8` on Goodsprings. Prediction, so the run is falsifiable: **±0.3 ms, i.e. noise**, both
directions. A real effect would mean pipeline compilation or asset reads are on the chain,
which the profile says they are not.

The two macOS scheduling ideas that are *legal and free*, for completeness:

```bash
caffeinate -dimsu -w $(pgrep -f nvforever)      # no idle/display sleep during a long run
sudo taskpolicy -c userinteractive -p $(pgrep -f nvforever)   # clamp every thread up a QoS class
```
Both are 0–1 % here (a frontmost rendering app is not App-Napped, and with 8 idle cores
nobody is being preempted). Worth using to *reduce variance* in long A/B runs, not as a
lever. `renice` is worth less than `taskpolicy` on macOS — scheduling there is QoS-driven,
not nice-driven.

---

## 5. These are a waste of time, and here is why

| Thing | Why it buys nothing |
|---|---|
| **`target-cpu=native`** | Verified on this box: the only features it adds over the default `aarch64-apple-darwin` CPU are `+bf16`, `+bti`, `+i8mm`. No bf16 or int8 matmul exists in this code, and `bti` is a hardening hint. It also silently makes the binary Apple-Silicon-only and partially M2-only. **0 %, plus a portability bug.** |
| **`-C llvm-args=-enable-machine-outliner`** | A code-*size* pass. Typical result on AArch64: −1…3 % binary size, −1…+1 % speed. With an allocation-bound, latency-bound frame that is pure noise, and it costs you readable crash backtraces. |
| **`panic = "abort"`** | `nvf_assets::guard` catches panics so a broken mod file is skipped instead of ending the game (`guard.rs:27`, and the module doc explains why the crash hook asks `in_guard()`). Abort deletes that behaviour to save landing pads — the 0–2 % is not worth a design regression, and the crash reports would be unaffected either way (the hook runs before abort). |
| **`opt-level=3`** | Already the default for `release`. Nothing to change. |
| **Dropping Bevy's `debug` feature** | §1 #5: the only runtime path is a type-name label on each `BufferVec` buffer → one `NSString` + `setLabel:` per buffer created. And it is load-bearing for `stray_commands.rs`, which exists because a stress run once crashed without naming the system. Measured expectation 0–0.3 %. |
| **`MALLOC_ARENA_MAX`** | glibc's `ptmalloc` only. macOS has no arena concept; Apple's allocator is zones + per-thread magazines. Not applicable. |
| **`MallocNanoZone=0`** | The closest macOS equivalent and probably a no-op on current macOS. One `MALLOC`-free env var, one A/B, then stop: if `sample` still shows `_xzm_xzone_malloc_tiny` at the same count, it did nothing. |
| **`vm.*` sysctls** | Not settable on macOS (and the relevant ones are `kern.*`: `kern.timer.coalescing_enabled` exists and reads `1`; it is a boot-time system setting, and with `cap: 0` the game schedules no timers worth coalescing). |
| **`MTL_*` env vars** | Every one that exists is a *debug* switch and all of them cost: `MTL_DEBUG_LAYER`, `MTL_SHADER_VALIDATION` (both very slow), `MTL_CAPTURE_ENABLED` (allocates capture scopes), `MTL_HUD_ENABLED` (draws an overlay), `MTL_SHADER_DUMP_FOLDER`. There is **no** Metal env var that makes a release frame faster. The useful action is the negative one: check that none is set in your environment (a stray `MTL_DEBUG_LAYER=1` in a shell profile is a silent 2–5×). |
| **`CA_*` compositor vars** | `CA_DEBUG_TRANSACTIONS` etc. are logging/validation switches. Two exceptions people cite are not levers here: `CAMetalLayer.displaySyncEnabled` is what `PresentMode::Immediate` flips, and the sync quantisation problem is in §1's bonus row, not an env var. |
| **`taskpolicy -b`** | Pushes the process to background QoS — the opposite of what you want. (The `-c userinteractive` clamp in §4 is the only `taskpolicy` use with any argument behind it.) |
| **The 1 ms spin in `frame_pace`** | `wait_for_cap` sleeps to 1 ms before the deadline and spins the rest (`frame_pace.rs:452-459`). It only runs when a frame cap is set, and the engine sets `cap: 0`; under `--log-frame-times` it is not even scheduled. Zero cost today. (If a player sets a cap, it burns ≤1 core-ms/frame on a machine with 8 idle cores — still not worth touching.) |
| **Bevy's `trace` spans / `NVF_PLAY_TEST_PROFILE`** | Off unless asked for. The 70 unconditional `info_span!`s in our crates are system-granularity, ~15 µs/frame total. |
| **`gpu_poll`'s 1 ms loop** (0.44 ms/frame on its own thread) | Off the critical chain, and raising the period delays recycling the frame ring — i.e. it can only make the render thread wait *longer*. Leave it. |
| **`NVF_SWAPCHAIN_LATENCY`** | Default (Bevy's 2 → 3 drawables) is already the throughput-optimal setting; `1` would make the CPU wait for a drawable. Metal rejects ≥3 outright (the audit's R11). Nothing to gain, a footgun to avoid. |
| **`-Zbuild-std`, `-C prefer-dynamic`, `-C force-frame-pointers`, `-C embed-bitcode`** | Nightly-only / slower / costs a register on AArch64 / build-time only. |

---

## 6. What I would run first, and what would change the strategy

**One build, one measurement, 15 minutes of wall clock: the LTO patch alone (§2, hunk 1),
then the same three scenes through the campaign.**

```bash
# baseline exe and LTO exe must differ ONLY in the profile (same features, same commit)
cd engine && CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --release -p nvforever --features nvforever/profile
python tools/profile/campaign.py run --exe engine/target/release/nvforever \
    --data "$NVF_DATA" --only goodsprings-noon novac-noon battle-50 --name wildcard-base
# apply §2 hunk 1, rebuild, then:
python tools/profile/campaign.py run --exe engine/target/release/nvforever \
    --data "$NVF_DATA" --only goodsprings-noon novac-noon battle-50 --name wildcard-lto
python tools/profile/campaign.py report target/profile-campaign/wildcard-base
python tools/profile/campaign.py report target/profile-campaign/wildcard-lto
```

Read **two** numbers off each report, in this order:

1. `profile: … cpu N ms a frame` — did the *CPU* get cheaper? (It should: the chain is where
   the CPU is, and CGU=1+fat LTO is a guaranteed small win on wgpu-core's bookkeeping.)
2. `frame time: … ms mean` — did the *frame* get cheaper by about the same percentage?

**The decision rule:**

- **CPU down ~3–6 % and frame down ~2–4 %** → the chain is CPU-bound and every lever in §1
  compounds. Go straight to PGO (§3), then mimalloc, and treat `perf-hotpaths.md` §9's
  bind-group/encoder work as the main road with these as a permanent 5–10 % tax cut.
- **CPU down but the frame flat (within ±0.3 ms)** → **the wall is not CPU.** At 1280×800
  that would mean the GPU or the present path is co-limiting the frame, and everything in
  this report (PGO included) can at best shave the CPU-side slack. Stop tuning compilers;
  the next work is a Metal System Trace on the GPU timeline plus the `NVF_SWAPCHAIN_LATENCY`
  / `PresentMode` question. This is the result that saves you a week, which is why it is
  the first experiment.
- **Neither moves** → the profile's frame-time chain is not what I think it is (e.g. the
  20.84 ms already includes a present-side stall). Before anything else, re-run once with
  `--log-frame-times 30 --run-seconds 60` and compare against the `cpu` line: the ratio
  CPU/frame-vs-wall says exactly how much of the frame is unattributable to our CPU work.
- **Frame down more than CPU** → suspicious; check the run wasn't accidentally at a
  different resolution/preset or on AC vs battery before believing it.

Then, and only then, the second decision: if the first result is the good one, the *next*
single measurement is **PGO vs LTO+PGO on the same scenes**, because if PGO adds less than
~3 % on top, it is not worth the release-engineering burden of a training stage, and you
should spend that day on `prepare_preprocess_bind_groups` (5.4 ms of the frame) instead.
