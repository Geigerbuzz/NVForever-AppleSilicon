# Performance and stability mods → NVForever: coverage, gaps, and what to build next

**Scope.** The community's *performance and stability* layer for Fallout: New Vegas, mapped
onto NVForever (Rust + Bevy 0.20.1). For each mod: the problem, how the mod solves it, whether
that problem can exist in a clean-room Rust engine, and — where it can — the exact module that
should own the fix.

**Method.** Read-only pass over the NVForever checkout
(`/private/var/…/opencode/nvf`), primarily `docs/status.md`, `docs/outstanding.md`,
`docs/design/{frame-rate-audit,streaming-hitches,tweaks,knvse-anim,save-load}.md`, and
`docs/spec-notes/{physics,bsa,ext-version,audio}.md`, then the mods' own Nexus pages/readmes.
No builds, no game launches, no tracked-file edits. Plugin versions are those on the Nexus
pages on 2026-11-16. I did **not** read any plugin or extender source; secondary summaries of
plugin internals (e.g. DeepWiki) were used only to understand *what* a mod targets, never for
implementation detail, and any claim resting only on them is marked **UNVERIFIED**.

**Disambiguation.** *NVHR* here is **New Vegas Heap Replacer** (iranrmrf), not "New Vegas
Reloaded" (a renderer overhaul). *NVSR* is New Vegas Stutter Remover. *MLF* is FNV Mod Limit
Fix.

---

## 1. Coverage table

Status: **yes** = the problem is solved natively; **partly** = the main mechanism exists but a
named piece is missing; **no** = the problem can exist and nothing addresses it; **N/A** = the
problem cannot exist (or is the original exe's), with the reason.

| Mod (version) | Problem it solves | Solved in NVForever? | Evidence (file:line / doc) | Work item if not |
|---|---|---|---|---|
| **NVAC – New Vegas Anti Crash** (7.5.1) | Unhandled access violations, null-pointer calls, divide-by-zero, OOM, some hangs; keeps the process alive and logs. CrashSave on unrecoverable crashes. | **Partly** (and deliberately not "suppress and continue") | Panic hook + run log + place: `engine/nvforever/src/crash.rs:1-24`; Windows minidump: `native_crash.rs:1-17`; Linux signal log: `native_crash_unix.rs:1-30`; per-file panic containment: `engine/nvf-assets/src/guard.rs` + `docs/design/broken-files.md:11-20`; runaway scripts: `crates/fnv-script/src/vm.rs:354-362`; OOM avoidance: `engine/nvforever/src/memory_budget.rs:1-30` | macOS has no native-fault handler (`main.rs:29-31` gates `native_crash_unix` to Linux) → new `native_crash_mac.rs`. Then optional per-frame script/system fault firewall (§2.1) |
| **NVTF – New Vegas Tick Fix** (10.61) | (a) low-resolution `GetTickCount` → microstutter; (b) slow vanilla hash tables → menu/load cost; (c) Havok/physics and lipsync break above ~60 fps | **Yes** for (a) and (c); **partly** for (b) | (a) Bevy/`Instant` pacing: `engine/nvforever/src/frame_pace.rs:1-35`; (c) physics-rate setting (60/120/144/160/Match FPS) with fixed step, interpolation, exact gravity, seconds-based timers: `docs/spec-notes/physics.md:955-1120`, `engine/nvf-play/src/phys_rate.rs:330,372`, `crates/fnv-phys/src/world.rs:1397-1440`; lipsync runs on the sound's real clock (`engine/nvforever/src/lips.rs:484-490`) | (b) no measured hash hot spot; candidate A/B with a faster hasher (start with `crates/fnv-esm/src/loadorder.rs`'s `HashMap<u32, Defs>` and `fnv-game`'s instance maps) in §3.6. `bModifyDirectXBehavior` is N/A (`wgpu`, not D3D9) |
| **FNV 4GB Patcher** (1.5) / LAA | 32-bit exe has a 2 GB address-space limit | **N/A** | 64-bit program: `docs/spec-notes/ext-version.md:200-202` (`GetIsLAA` answers 1) | None |
| **NVSR – New Vegas Stutter Remover** (4.1.36) | (a) 64 Hz clock jitter; (b) critical-section/hashtable contention; (c) heap allocator; (d) FPS management; (e) slow exit | **Mostly N/A / partly** | (a) script clock quantised to 1/64 s: `crates/fnv-game/src/functions/misc.rs:110-118`; (b) Bevy task pools + narrowed archive lock: `crates/fnv-vfs/src/lib.rs:394-408`, `docs/design/streaming-hitches.md:220-260`; (c) **no** custom allocator (§2.4); (d) vsync/VRR/cap/frame generation: `engine/nvforever/src/frame_pace.rs:1-35`, `docs/status.md:76-78`; (e) process exit is plain `AppExit` (`main.rs:2046-2050`) | (c) allocator A/B (§3.6); (b) per-archive lock sharding only if profiling shows waits (body: 12 waits > 5 ms/lap, streaming-hitches.md:220-226) |
| **NVHR – New Vegas Heap Replacer** (4.3) | Replace the game's heap with a faster allocator: load times, stutter, fewer heap-corruption crashes | **Partly** | No `#[global_allocator]` anywhere (`grep` of `crates/` + `engine/`); the *reason* for NVHR is absent (Rust's allocator is not Gamebryo's scrap heap), but allocation churn remains. Memory is bounded by budgets/caches: `memory_budget.rs:1-35`, `docs/design/streaming-hitches.md:164-166` | A/B a fast allocator (mimalloc/jemalloc) and profile allocations in streaming; §3.6 |
| **FNV Mod Limit Fix** (7) | 512 stdio file-handle cap, hit at ~140 plugins; caused missing assets, stutter, crashes up to the 255-plugin ceiling | **N/A** (the bug); format ceiling remains | Per-read `std::fs` / held archive handles, no stdio FILE\* pool: `crates/fnv-vfs/src/lib.rs:394-408`; 255-plugin cap is the FormID top byte, enforced at `crates/fnv-esm/src/loadorder.rs:27,56-58` | None. Document the 255 ceiling; >255 would need an extended-FormID/save-format project, not a fix |
| **FNV BSA Decompressor** (1.3) | zlib inflation cost at load; also OGG-in-BSA and MP3-in-BSA playback bugs | **N/A** for performance; audio bug already handled | Inflation is `zlib-rs` (`crates/fnv-inflate/src/lib.rs:1-10`); archive decompression is off the frame's critical path and "not the cause" of streaming hitches (`docs/design/streaming-hitches.md:9-14`); reads happen on the read pool; `.wav`-named sounds are served by `.ogg` (`engine/nvf-play/src/sfx.rs:8-12`); MP3/Ogg are decoded by rodio (`engine/nvf-play/Cargo.toml:37-41`) | Optional install-time "decompress packs" tool only if an HDD/CPU-bound load profile shows inflation dominating; measure first |
| **lStewieAl's Tweaks and Engine Fixes** (10.05) | Hundreds of engine bug fixes + optional behaviour tweaks; `bInlineVanillaFunctions` speeds up hot save/load, pathing, menu, audio, render, script paths | **Partly** | Behaviour catalogue is being ported natively: `docs/design/tweaks.md:1-80` and the per-key tables; "Fixes" deliberately not ported: `tweaks.md:23-28`; inlining is x86 call-site surgery → N/A | Port the remaining behaviour rows the owner wants, each through `fnv_game::tweaks::Tweaks` / `nvf_play::tweaks::TweakSettings` and the module named in the row's "Where" column (`docs/design/tweaks.md`); use the *targets* of the inlines as a profiling checklist (save/load, menus, pathing, audio), not as code to copy |
| **kNVSE Animation Plugin** (37) | Hard-coded anim-group limits; per-weapon/actor animation overrides; engine animation bugs (looping reload, duplicated 1st-person anims at high SpeedMult, blend/spider-hands); startup load cost of large override sets | **Yes** for features, **partly** for the per-frame cost | Overrides/folders/conditions built: `docs/design/knvse-anim.md:20-110`, `docs/status.md:87`; group limit is data-driven here (groups come from KF names), so the hard-coded limit is N/A; **but** conditional overrides are re-evaluated for every drawn actor **every frame** (`knvse-anim.md:62-66`, `engine/nvforever/src/anim_paths.rs:30-57`) | Cache/reduce the per-frame override evaluation and its per-actor `HashMap`/`Vec` allocations; §3.5 |
| **Fog-based Object Culling** (2) | The engine still draws objects/actors/items/grass/decals hidden by fog; huge win in Dead Money | **Partly** | Distance sliders exist but are user-set, not fog-derived: `engine/nvforever/src/draw_distance.rs:1-24`; fog is a shader curve only (`engine/nvforever/src/fog.rs:1-35`) | Clamp per-class cull distance to the current fog far plane; §3.7 |
| *(extra)* **OneTweak** | Borderless window, alt-tab without pausing/crashing | **N/A** | Borderless fullscreen: `engine/nvforever/src/window_mode.rs:48,307`; losing focus does not pause (`docs/design/tweaks.md`, `bNoAltTabPause` "already so") | None |
| *(extra)* **Crash Logger (CobbCrashLogger)** | A readable crash log with the faulting module/stack | **Yes** | `crash.rs` (panic + place + backtrace + run log), `native_crash.rs` (minidump), `native_crash_unix.rs` (signal + frames) | macOS handler (§3.10) |

---

## 2. Mod-by-mod notes (what the mapping really says)

### 2.1 NVAC — the crash class is mostly gone; the *response* is different

NVAC is structured exception handling plus a list of targeted sanity checks at known
`FalloutNV.exe` offsets, heuristic instruction repair, and log letters (`e`, `s`, `h`, `n`,
`o`, `u`, `v`, `q` …). It also implements minor helper-function inlining, an OOM check, and
CrashSaves. It is a *suppression* layer: the game keeps running after a fault that the code
did not expect.

What a Rust engine gets for free:

- Null/dangling pointer dereferences, buffer overruns and use-after-free are not expressible
  in safe Rust. Gameplay crates have 21 `unsafe` occurrences in all; the engine's ~310 are
  concentrated in platform FFI (DLSS/Streamline, FidelityFX, crash handlers, Windows APIs,
  CPU placement, perf counters), not in simulation code.
- Asset-driven panics are already contained per file by `nvf_assets::guard::guarded`
  (`docs/design/broken-files.md:11-20`): a broken NIF/KF/DDS is skipped, logged once, and the
  game continues. That is the *useful* half of NVAC, implemented at the right granularity.
- Runaway loops (NVAC's hang fixes) are bounded by the script VM's step budget
  (`crates/fnv-script/src/vm.rs:354-362`) and by parse limits on untrusted files
  (`broken-files.md:16-18`).
- OOM (NVAC's out-of-memory checks) is approached proactively: RAM/VRAM budgets shrink asset
  caches (`memory_budget.rs:1-35`).

What is genuinely missing:

1. **No "keep going after an unexpected fault" policy.** A panic in a per-frame gameplay
   system (not asset loading) still ends the process with a crash report. That is a defensible
   choice — NVAC hides real bugs — but for *mod*-driven faults (a script causing an index
   panic in `fnv-game`), a per-frame fault firewall would be the equivalent of NVAC's
   "recover and log". There is precedent: `crates/fnv-game/src/idles.rs:474` already wraps a
   mod-driven idle walk in `catch_unwind`.
2. **macOS has no native-fault evidence path.** Windows writes a minidump, Linux writes a
   signal line with module+offset, macOS (the port under discussion) only gets Rust's panic
   hook. A native fault in MoltenVK/Metal, or at shutdown, leaves a log that just stops.
   Work item: `native_crash_mac.rs` with `sigaction` on `SIGSEGV/SIGBUS/SIGABRT/SIGFPE/SIGILL`
   and `SA_ONSTACK`, writing module+offset (mach-o image list can be captured at start, no
   loader lock in the handler) — mirror `native_crash_unix.rs`, but do not read `/proc`.
3. **No CrashSave equivalent.** Deliberate: NVForever has autosaves/quicksaves and its own save
   format; a "save from a corrupted state" is a bad trade. No work item.

### 2.2 NVTF — the high-FPS problem is solved more thoroughly than the mod does

NVTF has three advertised components:

- **Tick Count Fix** — the original uses `GetTickCount` (10–16 ms resolution) in its timing,
  producing microstutter. A Bevy/Rust engine takes time from `Instant` (QPC on Windows,
  `mach_absolute_time` on macOS, `CLOCK_MONOTONIC` on Linux). NVForever additionally
  quantises only the *script-visible* clock to 1/64 s to match the original's observed
  `GetSecondsPassed` resolution (`crates/fnv-game/src/functions/misc.rs:110-118`), while the
  frame's delta stays high-resolution. Nothing to port.
- **Hashtable optimization** — this is real work on the original's hand-rolled tables. In
  NVForever the equivalent is `HashMap`/`BTreeMap` and Bevy's ECS. There is **no measured
  hash hot spot** in the audit; this is a candidate for a cheap experiment, not a defect.
  (UNVERIFIED which maps would dominate; do not guess — profile first.)
- **High FPS Fix** — the important one. It adjusts the original's Havok time step and frame
  timing so physics and adjacent systems stop misbehaving above ~60 fps; the Nexus description
  also promises lipsync is covered. (The exact routines and ini keys are **UNVERIFIED**; the
  plugin's source was not read.) NVForever has a *better* design: a selectable physics rate
  with a fixed step, interpolation between the last two steps, exact gravity over a step, a
  catch-up cap, and rules expressed in seconds rather than steps
  (`docs/spec-notes/physics.md:955-1120`). A cost guard steps the rate down
  when physics takes too much of the frame (`phys_rate.rs:372`). The 240 Hz option was
  removed after measurement.

Lipsync: the original's high-FPS lipsync break does not apply. NVForever drives the `.lip`
weights from the sound's real start/held clock (`engine/nvforever/src/lips.rs:484-490`), not
from frame counts.

`bModifyDirectXBehavior` (NVTF's D3D9 memory tweak, recommended by the NVHR page): N/A, the
renderer is wgpu/Vulkan.

### 2.3 4GB / LAA and the 255-plugin ceiling

The 4 GB patch flips the PE `LARGE_ADDRESS_AWARE` bit so a 32-bit process gets 4 GB instead of
2 GB of user address space. NVForever is a 64-bit process with no such ceiling; `GetIsLAA`
already reports 1 (`docs/spec-notes/ext-version.md:200-202`). Nothing to do.

Separately: FNV's *plugin* limit and MLF's file-handle bug are different things.

- MLF fixes a **512 stdio `FILE*` handle** cap that the original hits at ~140 plugins, by
  replacing stdio with Win32 handles. NVForever opens files per read and keeps only the archive
  files open (`crates/fnv-vfs/src/lib.rs:394-408`); there is no 512-handle pool. N/A.
- The **255-plugin** ceiling is not a bug in FNV, it is the 8-bit load-order index in the
  FormID. NVForever enforces exactly that (`crates/fnv-esm/src/loadorder.rs:27,56-58`).
  Going past 255 is a data-format project (wider FormIDs in saves and plugins), not a
  performance patch; do not spend time on it now.

### 2.4 NVSR and NVHR — what is left is allocator behaviour, not heap corruption

NVSR's stack is: 64 Hz fix, critical-section hooks/overrides, hashtable hooks/overrides, FPS
management, fast exit, heap replacement, `GetTickCount` replacement, experimental sleep/CPU
pinning. NVHR replaces the game's heap management outright and requires the 4 GB patch.

Mapping:

- 64 Hz fix → **N/A**, and already modelled (1/64 s script clock).
- Critical sections → **N/A as a patch**; the analogous risk is a lock held across
  decompression. That was fixed in #997: the archive mutex covers only seek+read, inflation
  happens after it is released (`crates/fnv-vfs/src/lib.rs:394-408`). Residual: one mutex per
  archive; 12 waits over 5 ms in a full tour lap (streaming-hitches.md:220-226). Low priority.
- Hashtables → same as NVTF (b).
- FPS management → **built**: vsync, VRR cap, configurable cap, frame generation, latency
  reduction (`frame_pace.rs:1-35`, `docs/status.md:74-78`).
- Fast exit → the process exits through Bevy's `AppExit` with no engine-level teardown loop
  (`main.rs:2046-2050`). Nothing to port. (UNVERIFIED exit latency, but there is no known
  slow path.)
- **Heap replacement** → this is the one that leaves a real question. Rust's default allocator
  is the system allocator; a global allocator can be swapped in one place. NVForever has no
  `#[global_allocator]` (verified by grep), and its allocation profile is unmeasured. That is
  a cheap A/B, not a rewrite.
- CPU pinning (`iThreadsFixedToCPUs`) → NVForever already has explicit thread placement for
  unequal-L3 CPUs (`engine/nvforever/src/cpu_placement.rs`, `frame-rate-audit.md` §6), but it is
  Windows-only; macOS has no P/E-core equivalent yet (§3.11).

NVHR's other value — fewer OOM crashes and less heap corruption — is addressed structurally:
bounded caches, memory budgets, fallible parsing, no raw pointers in gameplay.

### 2.5 BSA Decompressor — the benchmark says it is not a performance mod

Its own page: "this is not really meant to aid with performance, but it does reduce average
loading time by 0.5 seconds", and "more effective on SSDs … HDDs are better off dealing with
compressed data". The bigger user-visible win it ships is **audio**: OGG-in-BSA effects and
MP3-in-BSA files that the original will not play.

In NVForever:

- A record naming `x.wav` is served by `x.ogg` when only that exists (`sfx.rs:8-12`), Ogg is
  decoded by rodio, and MP3 music is loose (`docs/spec-notes/audio.md:54,121-146`). Both audio
  bugs are already absent.
- Reads are decoded on the asset read pool; the full-install measurement found cell loads of
  2–18 ms, and "Archive decompression is not the cause" of the hitches
  (`docs/design/streaming-hitches.md:9-14`).
- Inflation is `zlib-rs` through flate2 (`crates/fnv-inflate/src/lib.rs:1-10`), one of the
  faster available backends.

So: **N/A**. If a future profile on a slow HDD shows inflation dominating, the right tool is an
install-time repack/loose-file cache, not a runtime "decompressor mod" — and it should be
opt-in because it trades disk space for CPU.

### 2.6 lStewieAl's Tweaks — a behaviour catalogue, not a DLL to port

The repo already treats Stewie's Tweaks as a *requirements catalogue*: `docs/design/tweaks.md`
lists each INI key with `done / n/a / unsure`, and the owner explicitly excluded the plugin's
"Fixes" category ("if there are any fixes for the engine skip them we dont need fixes",
`tweaks.md:23-28`). That is the correct reading: a bug fix for `FalloutNV.exe` does not exist
as a bug in a reimplementation, and porting it would be cargo-culting.

Two things are still worth extracting from it:

1. **Unbuilt behaviour rows.** The tables in `tweaks.md` are the backlog. The most
   performance-adjacent ones are already done (no interior fog, no hit shader, no black
   loading screen, quiet HUD paths, faster transitions).
2. **`bInlineVanillaFunctions` as a profiling checklist, not code.** It inlines hot vanilla
   functions in these areas: misc, pathing, save/load, menus, dynamic casts, actor processes,
   audio, scripts, rendering. That list is a good map of what the original considered hot.
   NVForever's audit already found and fixed the big ones in its own architecture (sound
   decode off-thread, actor part read-ahead, FaceGen tint in the shader, material slabs,
   particle culling). Remaining candidates from that list: save/load serialization and menu
   rebuilds. Measure before adding anything.

Its "no performance impact" tag is accurate for the tweak surface; the inlines are a separate
optional download.

### 2.7 kNVSE — features are built; the remaining risk is per-frame evaluation

kNVSE's two headline problems:

- **Hard-coded anim-group limit.** The original hard-codes anim groups; kNVSE lets a mod point a
  weapon/actor/race/form list at its own KF folder and adds text keys and scripted paths.
  NVForever does not have a fixed table: group names come from the KF files, and overrides,
  folders, JSON conditions, weapon paths and script-played sequences are built
  (`docs/design/knvse-anim.md:20-110`, `docs/status.md:87`). The *limit* is obsolete by
  construction.
- **Engine animation bugs** (looping reload, diagonal idle movement, duplicated 1st-person
  animations at high SpeedMult, blend issues/spider hands). These are original-engine bugs;
  some may be reproducible in any animation system, but NVForever's animation is a different
  implementation (own blend weights, own clip player) and there is no evidence it shares them.
  Do not port fixes blindly; if a symptom shows up, own it as an animation bug.

The performance-relevant part is subtler and real:

- kNVSE had "freezing/load time when a lot of anims were stored in AnimGroupOverride" and
  "optimized file loading on startup". NVForever reads clip sets on a worker (`ClipReader`,
  `docs/design/streaming-hitches.md:80-110`) and has folder overrides, so the load-time shape
  is different. Still worth a stress case with a large folder set (e.g. Titans of the New West's
  408 files on the player).
- **Conditional overrides are evaluated per actor per frame.** `anim_paths.rs:30-57` builds a
  `HashMap<u32, Vec<String>>` for every drawn actor and calls `Game::anim_overrides_now` (which
  runs script conditions) for every actor that has one, then clones path vectors to compare.
  In a crowd at 245 fps that is a lot of allocation and script-VM work for state that changes
  rarely. This is the concrete kNVSE-related performance item (§3.5).

### 2.8 Fog-based Object Culling — a real gap, but a smaller one here

The mod lowers object/actor/item/grass/decal/light distances to the current fog far plane, so
things the fog has already hidden are not submitted. Its biggest wins are thick-fog spaces
(Dead Money).

NVForever's culling is a fixed ring + per-class distance sliders
(`engine/nvforever/src/draw_distance.rs:1-24`), with no fog coupling. Because the loaded world
is only a 5×5 cell grid (the full object distance is the grid diagonal), the absolute number of
drawn objects beyond the fog plane is smaller than in the original's much longer view. Dead
Money and heavy-weather exteriors are still plausible wins. Work item in §3.7: clamp each
class's cull distance to the current weather/interior fog far plane, and only when the fog
plane is nearer than the slider. This is a small, low-risk change with a clear visual contract
(anything beyond the fog is invisible anyway).

### 2.9 "Engine patches" as a class — why none of them port as patches

Every mod in this report except BSA Decompressor and the patchers is a **DLL that hooks
`FalloutNV.exe` at fixed addresses** (NVAC, NVTF, NVSR, NVHR, MLF, Stewie, kNVSE). The
transferable content is never the hook; it is one of:

- **a behaviour rule** (Stewie's tweaks, kNVSE's override model) → becomes a native setting or
  data path (`docs/design/tweaks.md`, `docs/design/knvse-anim.md`);
- **a missing engine capability** (NVTF's high-FPS physics, kNVSE's per-form animation paths) →
  becomes an engine feature (physics rate, `anim_paths.rs`);
- **a failure-handling policy** (NVAC) → becomes crash evidence + per-file containment;
- **a resource limit** (MLF, 4GB, NVHR) → either does not exist in 64-bit Rust, or becomes an
  allocator/memory-budget decision.

This matches the repo's own charter: `docs/design/extender-compat.md` §2 explicitly excludes
"recreating the extenders' engine patches" and says a patch whose behaviour players rely on
becomes "a separate, named NVForever option, decided case by case". Everything below should be
read in that frame: we are not porting DLLs, we are deciding which *player-visible properties*
those DLLs bought, and where the property belongs in a native engine.

---

## 3. Ranked: build these next

Ranked by player-visible symptom first, then by how much of the current CPU budget it can
move. The engine is reported CPU/serial-bound (~3 cores busy, 15–23 ms of CPU per frame at
155–245 fps), so items that cut *total* per-frame work and items that unblock the main thread
rank above pure GPU work.

| # | Work item | Player-visible symptom it removes | Why / evidence | Where it goes |
|---|---|---|---|---|
| **1** | **Optional gameplay-rate decoupling** (simulate scripts/AI/rules at 60/120 Hz even when rendering at 245) | "The faster my monitor, the more CPU the game burns"; frame drops in towns/crowds at high refresh that do not happen at 60 | `Game::tick` runs once per rendered frame with the frame's delta (`engine/nvf-play/src/script.rs:2096,2300`; `crates/fnv-game/src/game.rs:4013`). At 245 fps that is 4× the script/AI/rule work of 60 fps. Physics is already fixed-step; gameplay is not. **Likely** the largest structural lever left on a serial-bound engine, but it is a parity trade. | New `engine/nvf-play/src/game_rate.rs` modelled on `phys_rate.rs`; gate `rt.game.tick()` and per-frame rule sync. Default `fps` (today's behaviour), options 60/120; scripts can observe frame counts and `GetSecondsPassed`, so expose it as an explicit settings row next to Physics rate, not a silent change |
| **2** | **Cut detection's pair count before casting rays** (grid/height prefilter + hostility cache) | 50-a-side fights collapsing to ~46 ms frames (25-a-side ~14 ms), slow-motion combat | The campaign measured ~6,900 pairs and ~20,000 sight rays for 118 actors, +81 ms in slow frames (`docs/design/frame-rate-audit.md:395`). Rays are already chunked onto the compute pool (`engine/nvforever/src/detection.rs:476-507`), so **re-measure first**; the O(n²) pair build is the remaining scaling wall | `engine/nvforever/src/detection.rs` (pair construction around the `clear_sights` callers); spatial hash keyed by cell/space, max-sight-distance reject, hostility memo per round |
| **3** | **Long-session decay audit + regression guard** | "It gets slower after 20–40 minutes" — the classic NVSR/heap symptom | That class has already appeared here: `effects` synced every actor that ever took a package until #1992 (`crates/fnv-game/src/abilities.rs:238-252`), emittance material copies only grew until #1169 (`streaming-hitches.md:300-320`), and `Ai::agents`/`Core::list` were reported to only grow (`streaming-hitches.md:310-316`). Fixes are in, but there is **no test that fails on a slope** | Extend `tools/stress` soak + `engine/nvforever/src/stress_sample.rs`: assert frame-time slope, entity count, material count, and private bytes over ≥2 h; fail the run on a positive trend. Then fix whatever it finds (candidates: `keep_apart` O(n²) at `crates/fnv-ai/src/apart.rs:45`, ever-growing agent maps, script instance tables) |
| **4** | **Ragdoll wake policy + solver budget** | Battle frames of 28–46 ms with 98 frames over 100 ms; physics swallowing the frame after a firefight | ~half the solver time was corpses re-woken by stray shots; `MAX_AWAKE`/`MAX_AWAKE_SHOVED` already cut it (`frame-rate-audit.md:420-500`). Remaining: ~6–7 simultaneous ragdolls at 3–5 ms/step. This is partly an owner look decision | `engine/nvforever/src/ragdoll.rs` (wake/hold constants), `crates/fnv-phys` (solver iterations are global — do not change without a parity run) |
| **5** | **Cache kNVSE conditional override evaluation** | Crowd/Strip frame cost at high fps with animation mods; hitching when many actors have conditional paths | Per-frame `HashMap` + `Vec<String>` per drawn actor plus script-condition runs (`engine/nvforever/src/anim_paths.rs:30-57`; `docs/design/knvse-anim.md:62-66`) | `anim_paths.rs`: evaluate at 5–10 Hz or on condition-relevant state change; keep a revision counter per actor; reuse buffers; skip when the applied set is unchanged (already partly done at line 55) |
| **6** | **Allocator + hasher A/B** | Stutter from allocation churn in streaming/UI; menu/load pauses | No global allocator today; NVHR/NVTF/NVSR all attacked this on the original. Cheap to test, potentially broad | `engine/nvforever/src/main.rs` (`#[global_allocator]`), workspace `Cargo.toml`; A/B with `tools/profile/campaign.py` and the stress tour. Hasher: only after a profile shows a hot map |
| **7** | **Fog-derived draw distance** | Dead Money / heavy-weather exteriors: needless object and light submission; on weak GPUs, frame time | Fixed sliders, no fog coupling (`draw_distance.rs:1-24`, `fog.rs:1-35`). The mod's own claim: biggest offenders are objects, decals, lights | `engine/nvforever/src/draw_distance.rs` + `fog.rs`: per frame, `cull = min(slider, fog_far)` for objects/actors/items/decals/lights; leave terrain/LOD/water/trees alone |
| **8** | **Move the physics step off the frame chain** | Main-thread stalls in ragdoll/character-heavy scenes; serialisation of render vs physics | Designed, not built: hand the last step to a task and join at the first physics reader (`frame-rate-audit.md:460-475`). Big refactor; do it only if #4 leaves ragdolls large | `engine/nvf-play/src/player.rs` step loop, `crates/fnv-phys/src/world.rs` |
| **9** | **Start-up/handoff memory peak** | 8 GB machines paging during load; 10.5 → 7.6 GB handoff peak; start peak 6.9 → 4.1 GB | Measured: `docs/design/save-load.md:379-385`; 3.9–4.2 GB in towns/battles (`frame-rate-audit.md:415-416`) | `crates/fnv-game/src/data.rs` (stream the script data build), `engine/nvforever/src/handoff.rs`; lower `KeepLimits` on small-RAM machines (already partly in `memory_budget.rs`) |
| **10** | **macOS native-fault handler** | A hard crash in Metal/MoltenVK or at shutdown leaves no actionable report — the exact gap `crash.rs` was written to close | `main.rs:29-31` compiles the signal handler only on Linux; Windows has a minidump | New `engine/nvforever/src/native_crash_mac.rs`, wired in `main.rs`; `sigaction` + `SA_ONSTACK`, mach-o image ranges captured at start, no allocation/locks in the handler |
| **11** | **macOS thread QoS / P-core placement** | Apple-silicon laptops putting read/bake threads (or worse, main/render) on efficiency cores → the same 3-core-bound frame gets slower and hotter | The Windows/L3 placement work exists (`engine/nvforever/src/cpu_placement.rs:1-30`, `frame-rate-audit.md` §6) but is Windows-only; macOS has no equivalent. This is the modern analogue of NVSR's `iThreadsFixedToCPUs` and is cheap to try | `cpu_placement.rs` (a macOS branch) or a new `thread_qos.rs`: `pthread_set_qos_class_self_np`/`pthread_set_qos_class_np` — user-interactive for main/render, utility for read pool and `lodgen` threads. **Unmeasured**; A/B the campaign |

**Also queued (low risk, low expected gain):** shard the per-archive VFS mutex if a profile shows
waits (12 × >5 ms per lap today, `streaming-hitches.md:220-226`); profile save/load with a large
save (the Stewie inlines target this, and NVForever's save is JSON inside its own container —
`docs/design/save-load.md`); add a `--game-rate` A/B scenario to the smoke suite for item 1.

---

## 4. Obsolete by construction — do not port these

| Mod / feature | Why porting it makes no sense |
|---|---|
| **FNV 4GB Patcher / LAA** | 64-bit process. `GetIsLAA` already answers 1 (`ext-version.md:200-202`). |
| **NVAC's exception-repair tables** | They patch specific `FalloutNV.exe` addresses and instruction patterns. There is no such exe, no fixed addresses, and safe Rust does not fault the way the original did. Keep the *lesson* (contain per-file faults, log, go on), not the table. |
| **NVAC's "continue after unknown fault"** | Suppressing an unknown fault in a Rust engine would hide logic bugs in our own code; NVForever's policy is a crash report. The per-file guard is the correct granularity. |
| **NVSR's 64 Hz fix, CS hooks, hashtable overrides** | These are binary hooks into Gamebryo's hand-rolled containers. Rust/Bevy have different containers and locks; the 64 Hz quirk is already modelled only where it is observable (the script clock). |
| **NVSR/NVTF `GetTickCount` replacement** | `Instant`/Bevy `Time` already uses the platform's high-resolution clock. |
| **NVSR FPS management / `iFPSClamp`** | Replaced by vsync / VRR / explicit cap / frame generation, with a proper pacing model (`frame_pace.rs`). |
| **NVHR's heap replacement as a *crash fix*** | Gamebryo's scrap heap and its corruption modes do not exist. The only transferable part is "use a faster allocator", which is a benchmark, not a port. |
| **NVTF's `bModifyDirectXBehavior`** | D3D9-specific memory behaviour; the renderer is wgpu/Vulkan. |
| **BSA Decompressor's zlib→stored repack** | zlib-rs + off-thread reads + no per-file handle cap. Its audio fix (OGG/MP3 in BSA) is already the engine's behaviour. |
| **MLF's stdio handle patch** | No `FILE*` pool to exhaust. (The 255-plugin FormID ceiling is separate and intentional.) |
| **Stewie's `Fixes` category and `bInlineVanillaFunctions`** | Fixes target original bugs; inlines are x86 call-site rewrites. The *behaviour* tweaks are ported as native settings (`docs/design/tweaks.md`). |
| **kNVSE's "engine-bound anim group limit" fix** | There is no hard-coded group table to raise; groups come from the data. |
| **OneTweak, Crash Logger, NVSE Config heap size** | Borderless, crash reports and memory budgeting already exist natively; `DefaultHeapInitialAllocMB` has no meaning in a Rust allocator. |

---

## 5. Bug classes we might share (and the evidence we already have)

These are the transferable lessons — the places where a *different* engine can reproduce the
same class of bug even though it does not share the code.

1. **Tick-rate-dependent physics.** The classic NVTF bug. NVForever has already been through
   this: exact gravity over a step, seconds-based timers, and tests at 60/120/144/152/240
   (`docs/spec-notes/physics.md:1000-1120`). **Residual, documented:** a pushed box travels
   12–34 % farther at 120–240 Hz than at 60 (`physics.md:1087,1112`), attributed to rapier's
   per-step character impulses. If push distances matter for parity, this is an open bug, not
   a solved one. Do not add new step-counted rules; `physics.md:1056` lists what was converted.
2. **Float time accumulation.** The physics accumulator is deliberately `f64`, with a comment
   saying why (`crates/fnv-phys/src/world.rs:1388-1400`): in `f32` the remainder's rounding
   builds over hours. The game clock is `f64` (`crates/fnv-game/src/game.rs:4075`). New
   per-frame timers should follow the same rule; `f32` seconds are only acceptable for
   short-lived effects. **Residual:** world-space physics positions are `f32` metres from the
   origin, and at ~150,000 units a body under 200 units/s does not visibly move at short steps
   (`physics.md:1018-1022`) — a float-precision class the original also has, worth remembering
   for far-future world-size changes.
3. **Counting frames where the rule means seconds.** The audit found and converted several:
   corpse calm/awake timers, wreck timers, the pushed-player hold, the stuck-character retry
   (`physics.md:1056-1075`). One remains explicitly frame-based (the residents' stuck rule,
   listed there), and report tallies still count steps. Any new rule should take `dt`/seconds,
   never a frame count.
4. **Unbounded per-frame iteration over ever-growing sets.** The original's hashtable/actor
   slowdown analogue. Already found here: every-package-actor effect sync (#1992), `Ai::agents`
   growth, material copies (#1169). This is the mechanism behind "the game gets slower the
   longer you play". Item 3 in §3 is the guard against its return.
5. **Lazy work on the frame thread.** The original's load hitch class; NVForever found it in
   first sound plays (9–15 ms, now decoded off-thread, `sfx.rs:16-29`), actor parts/FaceGen
   (`streaming-hitches.md:60-110`), pipeline compilation (`blit_warm.rs`), and cell streaming
   (`streaming-hitches.md:1-60`). Rule: file I/O, decode, parse and pipeline creation never run
   in the frame that needs the result. Audit new asset types against this.
6. **Unbounded caches / memory growth.** NVHR/NVAC's OOM class. Bounded caches and
   RAM/VRAM pressure already exist (`memory_budget.rs`), and the campaign saw no growth within
   a run (`frame-rate-audit.md:415-416`) — but the *handoff* peak and the start build are large
   (§3.9). A long-session soak should assert both flat memory and flat frame time.
7. **Broken mod data as a crash source.** The NVAC class in practice. Handled at file
   granularity (`broken-files.md`), with a deliberate exception: a damaged BSA stops the start
   with a message (owner decision, `broken-files.md:68-80`). Per-frame script-driven panics are
   the remaining hole (§2.1).
8. **NaN / poison values reaching simulation.** The original's NaN crashes; NVForever refuses
   non-finite clips and poses and freezes/reports NaN bodies (`physics.md:930-950`,
   `broken-files.md:20-22`). Keep the invariant: validate at the data boundary, not per frame.
9. **Handle/descriptor exhaustion.** The MLF class. The VFS holds one handle per archive, not
   one per file; asset reads open/close. If a future change starts caching open files, cap it.
10. **Vsync/half-rate pacing and input latency.** NVSR's FPS-management territory. Already
    modelled: VRR cap below refresh, late-frame repayment, presenter feedback for frame
    generation (`frame_pace.rs:1-35`). Do not re-introduce a "sleep at end of frame" model.

---

## 6. Sources and verification

Primary (read 2026-11-16):

- NVAC – New Vegas Anti Crash 7.5.1, Nexus `newvegas/mods/53635` — description, changelog,
  log-letter list, CrashSave and helper-inlining notes.
- NVTF – New Vegas Tick Fix 10.61, Nexus `newvegas/mods/66537` — description ("Tick Count Fix,
  Hashtable Optimization, High FPS Fix") and known-issues note (cap below 120 fps; foot-IK
  trade-off). Internals (which function is hooked, exact ini keys) are **UNVERIFIED**; the
  DeepWiki page summarising the plugin's source was not used as an implementation source.
- FNV 4GB Patcher 1.5, Nexus `newvegas/mods/62552`; deprecated 4GB FNV `mods/35262` for the
  LAA explanation.
- NVSR 4.1.36, Nexus `newvegas/mods/34832` — description and feature-status list (64 Hz fix,
  CS/HT hooks and overrides, FPS management, fast exit, heap replacement, `bReplaceGetTickCount`).
- NVHR – New Vegas Heap Replacer 4.3, Nexus `newvegas/mods/69779` — description, LAA
  requirement, `bModifyDirectXBehavior` recommendation.
- FNV Mod Limit Fix 7, Nexus `newvegas/mods/68714` — the 512 stdio handle explanation and the
  255-plugin statement.
- FNV BSA Decompressor 1.3, Nexus `newvegas/mods/65854` — description and the author's own
  "not really meant to aid with performance … 0.5 s average" note; Vanilla BSAs Patcher
  `mods/98738` for the OGG/MP3-in-BSA bug context.
- lStewieAl's Tweaks and Engine Fixes 10.05, Nexus `newvegas/mods/66347` — description, docs
  page (`bInlineVanillaFunctions` categories), changelog (engine fixes).
- kNVSE Animation Plugin 37, Nexus `newvegas/mods/71336` — description, feature list, bug-fix
  list, changelog (AnimGroupOverride load-time fix, startup loading optimisation, looping
  reload, spider hands, high-SpeedMult duplicate first-person anims).
- Fog-based Object Culling 2, Nexus `newvegas/mods/79516` — description.
- OneTweak (borderless/alt-tab) — only for the N/A note; the repo's own borderless support is
  the evidence.

Internal evidence: as cited inline (`docs/…` and `engine/…` paths). Line numbers are from the
checkout as read on 2026-11-16 and may drift; the document names, function names and module
notes are the stable reference.

**UNVERIFIED / do not quote as fact:**

- Any claim about NVTF/NVAC/NVSR/NVHR *source internals* (hook addresses, exact routines).
- The current cost of `detection::measure` in the 50-a-side battle — the 81 ms figure is from
  the 2026-11-03 campaign, and the code has since gained chunked parallel rays (#1799). Item 2
  in §3 says to re-measure before changing it.
- macOS exit/crash latency and any macOS-specific performance numbers; the available campaign
  numbers are Windows (i9-14900K / Ryzen) and one Linux memory path.
- Whether any current mod's kNVSE conditional overrides are numerous enough to matter in a real
  load order; the per-frame shape is verified in code, the magnitude is not measured.
