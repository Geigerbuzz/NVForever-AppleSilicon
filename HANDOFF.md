# ⚠ CURRENT SECTION — 2026-12-02 00:38. START HERE.

*Written by the OpenCode session (owner: "make sure all of our work is saved to remote and not
losable; start testing the native port, build the newest version and see how it runs as-is").
Limitations first. Supersedes the 2026-11-19 07:30 section below, which is kept for history.*

## What changed since the 2026-11-19 07:30 section
| Claim as written there | Truth now |
|---|---|
| ~~"CURRENT SECTION — 2026-11-19 07:30"~~ | **Stale by 13 days.** The newest record before this section is the 2026-11-21 log at the bottom of this file (late present landed; v0.8.1 merged; Strip native 17.5 ms mean / 57–61 fps). |
| ~~"Fresh native Strip baseline" queued~~ | **Done 2026-11-21** — see the bottom-of-file log: Strip native 17.5 ms mean, 57–61 fps, GPU 82–83 % busy; room 9.7 ms / 104 fps. |
| ~~"Push blocked until the owner runs `gh auth login`"~~ | **Resolved 2026-12-02 00:46:** logged in as Geigerbuzz (repo scope) and pushed the branch, 9 backup tags and the notes orphan branch to `fork`. |
| ~~"Working branch `apple-silicon-0.8` (from upstream v0.8.0)"~~ | **Still the branch, clean, now 2 commits ahead of `fork/apple-silicon-0.8`.** v0.8.1 was merged on 2026-11-21. |
| ~~"Upstream has no macOS/Metal work" (assistant's earlier answer, not this file)~~ | **Wrong as of 2026-12-01:** upstream `main` merged PR #3092, native Metal on Apple Silicon (`6120c0142`), and is **4,160 commits past the v0.8.1 tag**. Latest release/tag is still **v0.8.1** (2026-11-20); `Cargo.toml` still says 0.8.1. |

## Preservation, 2026-12-02 — local AND remote (done 00:46)
- `backups/nvforever-all-20261202.bundle` — `git bundle --all`, verified complete history (137 MB).
- Tags: `backup/apple-silicon-0.8-20261202`, one tag per local branch with commits not on `fork`
  (`main`, `rescue/perf-wip`, `mini-tree-20261119`, `rescue/merge-v0.8.0`, `features`,
  `apple-silicon-0.8-dll`), and both stashes (`backup/stash-0-20261202`, `backup/stash-1-20261202`).
- `backups/nvforever-docs-20261202.tar.gz` — every top-level doc/script plus `notes/`, `schemas/`,
  `mpi-tools/`, `asset-gaps/`, `agent-reports/`.
- The old `nvforever` binary is at `backups/nvforever-apple-silicon-0.8-20261122` (303 MB);
  `src/engine/target` (18 GB of build cache) was deleted to make room for the upstream build.
- **Remote copy done 00:46** — `fork/apple-silicon-0.8` = `c4ddefb0b`; all 9 `backup/*-20261202`
  tags; and orphan branch `backup/notes-20261202` = `112aa4f48` holding the parent notes.
  Verified with `git ls-remote fork` (every SHA matches local).
- The 137 MB bundle and 303 MB binary stay local by design (GitHub rejects files over 100 MB);
  the tags preserve the same commits remotely.

## Hard constraints — these outrank the queue
1. Push to `fork` only, additive — no force, no history rewrite (owner grant, 2026-11-19 12:15).
   Remote push is currently blocked by missing credentials.
2. Native 3024×1964, all 162 plugins, all effects on; vsync + AA on for acceptance. Optimisations
   need a measured A/B.
3. Isolated runs only (`ISOLATED-TESTING.md`): unfocused, one instance.
4. Do not delete mods; anything else only with owner consent.
5. No claim without a measurement.
6. Working branch is `apple-silicon-0.8`.

## What is broken or unverified — no softening
1. ~~**Remote preservation is NOT done.**~~ **Done 00:46** — branch, 9 tags and the notes orphan
   branch are on `fork`. Only the bundle/binary archives remain local (100 MB file limit).
2. **Upstream `main` built and runs, but its frame times are provisional.** Build finished 00:56
   (18m08s, exit 0, one non-fatal linker `__eh_frame` warning), profile `release-quick` (not
   `--release`). The screenshot renders Goodsprings correctly with no validation errors. The perf
   run was stopped by the owner at ~50 s to charge the laptop; see the partial numbers below.
3. **Upstream's Metal port is unverified on M4** (PR #3092: M1 Pro and M5 tested, M4 pending).
   This machine is an M2 Pro; its result will be a new data point.
4. **No rebase/merge decision.** Upstream's Metal port overlaps 71 of the 103 files this branch
   changed; merging 4,160 commits into 58 needs a plan and re-measurement.

## The queue — independent, priority order
1. ~~**Push** the backup tags and `apple-silicon-0.8` once credentials exist.~~ **Done 00:46.**
   `gh auth setup-git` did not take, so the repo-local `credential.helper = !gh auth git-credential`
   in `src/.git/config` is what makes HTTPS push work.
2. ~~**Finish the upstream-main build** and record its exit status.~~ **Done 00:56**, exit 0.
3. ~~**Run upstream main as-is** on base-game data with `--play --run-seconds` and
   `--log-frame-times`; record the Metal backend, validation errors and frame times.~~ **Partly
   done:** screenshot + 50 s of a 90 s perf run. **Rerun the full 90 s** and finish the
   comparison with the saved custom binary.
4. **Compare** with the saved current-branch binary on the same scene/settings.
5. **Decide** rebase-by-slices vs cherry-pick of the upstream Metal port (see "Needs a decision").

## Progress log — appended as each item lands
- **00:37 preservation** — bundle + 9 tags + docs archive written. Verified `git bundle verify`:
  "complete history"; `git tag -l 'backup/*'` lists them. Push failed:
  `fatal: could not read Username for 'https://github.com'`.
- **00:38 build** — `git worktree add ../wt-upstream-main upstream/main` at `5e9610487`;
  `cargo build --profile release-quick --bin nvforever` started in the background. Not finished.
- **00:43 auth** — `gh auth login --web` completed as Geigerbuzz (repo scope). `gh auth setup-git`
  added nothing; HTTPS push still asked for a username, so `src/.git/config` got
  `credential.helper = !gh auth git-credential`.
- **00:46 remote copy** — pushed `apple-silicon-0.8` (`c7f41f69f..c4ddefb0b`), all 9 backup tags,
  and `backup/notes-20261202` (`112aa4f48`, orphan commit built with `GIT_INDEX_FILE` plumbing,
  no working-tree change). Verified by `git ls-remote fork`: every SHA matches local.
- **00:46 build** — still compiling workspace crates (`nvf-signal-server`, `fnv-spt`, …);
  target is several GB, 25 GB free. Not finished.
- **00:56 build done** — exit 0 in 18m08s; arm64, `nvforever 0.8.1`, 338 MB. One non-fatal
  linker warning: `__eh_frame section too large (max 16MB)`.
- **00:57 screenshot** — `upstream-main-goodsprings.png` (1.8 MB): Metal on Apple M2 Pro,
  1948 refs, 3590 shapes, `models failed 0, textures failed 0`, no validation/panic/ERROR lines.
  Log `run-upstream-screenshot.log`.
- **00:58 perf (partial, stopped by owner to charge)** — 1280x800, base game, clean
  `NVFOREVER_HOME`, vsync off, default look (light glow, 4 sun cascades). 10 s periods:
  **31.2 ms** mean (startup; slowest 3347 ms), then **15.6, 16.7, 17.2, 17.3 ms** mean; slowest
  25.7–32.6 ms; ~58–64 fps. `release-quick`, not `release`; ~50 s of a 90 s run.
  Log `run-upstream-perf.log` (exit 143 = SIGTERM).

## Needs a decision — do not act on these
- ~~**How should the parent-folder notes reach a remote?**~~ **Done:** orphan
  `backup/notes-20261202` on the fork.
- **After the test, rebase or cherry-pick?** Rebase keeps the 57 perf commits but re-measures them
  on 4,160 new commits; cherry-pick keeps the old base and takes only the upstream Metal port.

---

# ⚠ SUPERSEDED — 2026-11-19 07:30. Kept for history.

*Written by the Claude Code rescue session (owner: "take over and rescue this repo; aim for
near 120 fps stable on the Strip, all mods, native 3k, this Mac"). Limitations first.
Supersedes the 04:05 section below.*

## What changed since 04:05
| Claim as written at 04:05 | Truth now |
|---|---|
| ~~Port source at `$TMPDIR/opencode/nvf`~~ | **Moved: `~/Games/NVForever-native/src`** (full git copy, all refs identical, verified before the temp folder was deleted). `snapshot.sh`, `frameworks-*.py` repointed. |
| ~~Agent reports at `.../T/opencode/reports`~~ | **`opencode-salvage/reports`** (plus `nvf-investigations`, `nvf-work`, `nvf-fix`). |
| ~~Mini `~/nvf-build` = the tree~~ | Mini tree differed in 68 files (older code + HDR experiments, built 01:42). **Saved as local branch `mini-tree-20261119` (3a778d706).** `features` @ 9844dc544 stays the source of truth. |
| ~~Old binaries `nvforever.hdr*`, `.fixed`, `.before-nif`, `.inputdebug`, `fnvtool.old/.pre-modfix`~~ | **Deleted with owner consent** (rebuildable from git). Only `nvforever` and `fnvtool` remain. |
| ~~`$TMPDIR/opencode` (8.2 GB), `/private/tmp/nvf-*`~~ | **Deleted with owner consent.** Laptop free: 8.7 → 20 GB. |
| "most mods aren't able to be loaded" (owner) | **Not at the plugin level:** last three runs drop 0 of 162 plugins. Breakage is functional (NVSE-DLL features, script functions) — see DLL-COVERAGE.md; to be re-audited. |

## Load order (owner question, answered 07:20)
The engine forces `FalloutNV.esm` first (`fnv-install/src/plugins.rs` `load_order`) and then
sorts every plugin after its masters (`fnv-esm/src/loadorder.rs` `masters_first`, called from
`engine/nvforever/src/world.rs` `open_plugins`). So **position never stops a plugin loading.**
It does NOT put ESM-flagged files before ESPs as the original game does: 62 ESMs load after
an ESP. Measured over all 162 active plugins (`lo-check.py` in this folder): of 973,990
records **43 have a different winner** than the original game would pick (23 CELL, 8 REFR,
4 DIAL, 3 NAVM …; e.g. House on The Strip → JokerineStripMall, Functional Post Game Ending →
Windows of the Mojave). Fix: sort ESM-flagged before ESP inside `masters_first`'s input. Queued.

## Hard constraints — these outrank the queue
1. **Native 3024×1964, all 162 plugins, all effects on** (owner, restated today). No upscaling.
1b. **The finished port has vsync ON and anti-aliasing ON** (owner, 12:30). Gates measure with AA
   on; headroom may be measured vsync-off, but acceptance is with vsync on.
1c. **Every optimisation is measured** — e.g. occlusion culling stays only if an A/B shows a gain
   (owner: "optimize from all angles").
2. **Isolated runs only** (`ISOLATED-TESTING.md`): `background-run.sh`, unfocused, one instance.
3. **Do not delete mods**; deletions of anything else only with owner consent.
4. **No claim without a measurement.**
5. **Commit and push allowed (owner, 12:15) — to `fork` only, additive (no force, no rewrites).** Push blocked until the owner runs `gh auth login`.
6. **Working branch is `apple-silicon-0.8`** (from upstream v0.8.0), not `features`.

## What is broken or unverified — no softening
1. **120 fps is not demonstrated.** Last native number: p50 48.2 ms (20.7 fps). GPU-bound at native.
2. **Mac mini unreachable from this network** (Tailscale relay only; "Fortinet may be blocking").
   Its approved cleanup (target-profile 7 GB, target/debug 1.7 GB, nvf-clean, nvf-tex,
   fnv-Data, /tmp logs) is **not done**. Builds must happen on the laptop until it is back.
3. The 1.2 s mid-walk hitch, the per-frame null-ref warnings (Skill-Based Extreme Recoil,
   Fire Weapon Any Time) — still open from 04:05.

## The queue — independent, priority order
1. **Fresh native Strip baseline** with today's binary (background-run, StripTops, 21:00).
2. **Metal System Trace / per-pass GPU time** at native — replace estimates.
3. **G1 (≤24 ms)** per 04:05 queue: merge full-res post passes, cheaper shadow receiver,
   one command buffer per frame.
4. **ESM-before-ESP load order** (43 records).
5. **Mini cleanup** when reachable.

## Progress log — appended as each item lands
- **07:30** — Section written. Laptop cleanup done; mini cleanup blocked on network.
- **08:04 baseline** — `./strip-native.sh baseline-0745` (new isolated gate: StripTops, 21:00,
  native 3024×1964 confirmed in the telemetry header, 162 plugins, enhanced, msaa 1, no vsync,
  walk 8–30 s). **Gameplay p50 26.4 ms (37.8 fps), p95 38.3, p99 79.6, worst 3287 ms**;
  162 frames >33 ms, 8 >100 ms; 3304 null-ref warning lines in 40 s.
  Log: `bench-logs/strip-native-baseline-0745.log`. (Different view from the 04:05 48.2 ms.)
- **08:15 CPU/GPU split** — same run at 756×491 (`NVF_TEST_SIZE=756x491`): **p50 14.3 ms,
  p95 21.1, p99 30.7.** So the CPU-side floor is ~14 ms and native pixels add ~12 ms of GPU.
  **Both** must roughly halve for 8.33 ms.
- **08:15 BUG: the game sometimes never exits after --run-seconds** (native run hung; the
  low-res run exited). `sample`: main thread in `World::clear_all` → drop
  `bevy_render::pipelined_rendering::RenderAppChannels` → parked forever; `nvf-present` and
  `gpu poll` threads idle. Suspect the present thread (6ca92402d) not handing the render app
  back on exit. Harness runs hang until killed.
- **09:20 CPU profile** (`sample` 10 s of the 756×491 run; tools `sample-tree.py`, `sample-sub.py`
  in this folder). Main thread is ~100% busy = the CPU critical path; Update runs on the
  SingleThreadedExecutor (multi was measured slower on 18 Nov: the `Game` resource serialises 91%).
  Main thread: **mod scripts `run_scripts` 31%** (~4.4 ms) · **NPC/player movement `player::step` 21%**
  (~3 ms; `plan_move` shape casts for ~230 actors) · PostUpdate wait for workers 14% ·
  GameView publish 4.6% · residents::drive 4.6% · UI tiles ~4%. Render thread only 29% busy at low res.
  Inside scripts: `run_function_here` cloned the function body each call (Stmt::clone+drop ≈0.4 ms);
  `refresh_anim_folders` re-ran every actor's conditions every 15th frame (~7 ms spike, 4×/s);
  `script_trigger::update` touch tests ≈0.35 ms; null-ref warnings 80 lines/s.
- **09:40 code changes (in tree, compiling, NOT yet measured):**
  1. `fnv-game/src/game.rs` `run_function_here`: borrow the body (`Cow`) instead of cloning.
  2. `fnv-game/src/nvse_anim_folders.rs`: refresh 1/15 of the actors per frame (same 4×/s per actor).
  3. `fnv-game/src/game.rs` `no_reference_call`: warn once per (script, command).
  4. `nvf-play/src/script_events.rs` `touches`: bounding-sphere early-out before the box search.
  5. `fnv-phys/src/character.rs` `plan_move`: exact rest replay — an NPC with no motion whose full
     step was a bit-exact fixed point replays it for ≤15 steps (0.25 s), then re-plans.
- **10:35 first measurement of those changes** (release-quick build, 9 m 44 s cold):
  756×491 Strip p50 **15.7 ms** (vs 14.3 for the older installed binary), p95 34.7, p99 132.
  NOT like-for-like (installed binary = unknown tree, `release` profile). Committed as
  **`rescue/perf-wip` 36a10a5da, unverified.** Needs an A/B against `features` built the same way.
- **10:00 GPU per pass** (Metal System Trace, native, `gpu-passes.py`): GPU busy ~89% of wall
  time; **main_opaque_pass_3d ≈ 460 ms of GPU per second ≈ 15 ms per game frame** at ~30 fps —
  the dominant GPU cost. SSAO ≈1.1, prepass ≈0.8, post tail small (per trace-frame figures ×~2.5).
  `eye_mask_pass` mask is only 160×90; its label carries nested work — not a lead.
- **10:45 disk: 4.6 GB free on the laptop** after the cold build (target/release-quick 12 GB).
  Fallback: delete `target/release-quick/incremental` (4.6 GB; slower rebuilds).
- **10:50 upstream v0.8.0** (owner asked): 977 upstream commits since our merge-base be6db0948
  vs 60 ours. Notes: many more xNVSE/JIP/JG/kNVSE functions "tested against real mod lists",
  MO2 profiles, faster frames (terrain layers lit once, far cascades less often, fewer uploads),
  physics-rate setting. Trial merge: 29 conflicted files, 4911 conflict lines (≈3.2k are
  cloud_shadows.rs add/add + a design doc). **Decision: merge on `rescue/merge-v0.8.0`
  (from `features`)**, then rebuild, re-baseline, and re-apply perf work on top.
- **11:25 PIVOT (owner offered "start Apple Silicon support fresh from 0.8"): ~~merge~~ →
  fresh branch `apple-silicon-0.8` from v0.8.0.** Merge aborted (only partial resolutions lost;
  `features`, `rescue/perf-wip`, `mini-tree-20261119` intact). Our 60 commits sorted:
  A port (~7, ~200 lines core) · B mods layer (8, ~660 lines; upstream has NO `fnv_install::mods`) ·
  C native mod features (~15; v0.8.0 now ships some: Tweaks tab, many xNVSE fns) ·
  D experiments rain/moon/clouds (drop; upstream has cloud_shadows) · E DeepSeek frame pipeline
  (~20; mostly drop — present thread = the exit hang; parallel Update measured no gain).
  Applied A: e0c6051eb port (dlss hunk → upstream's render_plugin, which disables nothing),
  370a5ef8f unfocused, 9034fc7d3 bindless budget, 526061e17 --no-vsync (blended with upstream
  --frame-cap), ec2e6e54c window isolation. Skipped 7e13486d3/ebcf0d64b (undo/doc of a disable
  upstream never had). **11:30 building.** Next: B, then baseline on the Strip, then C/E by measurement.
- **12:10** — 11:30 build was killed (exit 143, when the session moved folder) and disk fell to
  3.0 GB (old+new artifacts). Deleted `target/release-quick` (own output) → 16 GB free.
  Mods layer B applied: dc114e85b, c49dd9a5a, d95fe17c5, c4f3bacd4 (resolver; uses upstream's
  `top_archives`), 5a7dffc9a (home plugins.txt on a start without --plugins, blended with
  upstream's MO2 start; weapon_feel.rs part dropped until C), cdac4db95 masters-first,
  5ceaaf3f3, a495c0a82. **Fix on top (uncommitted until built):** `main.rs` passes each mod
  folder as its own plugin root (`mods::mod_roots`, reversed) — upstream's `plugin_path_in`
  looks only directly inside each root. **12:15 cold build running.**
- **12:15 owner: commit and push freely in this project.** Push target = `fork`
  (Geigerbuzz/NVForever-AppleSilicon) only. **Blocked: no GitHub credentials** (gh not logged
  in, no helper, SSH key refused). Owner must run `gh auth login`.
- **12:40 DeepSeek DLL-rework audit.** ~~"upstream has most of it"~~ (11:25 grep was loose):
  v0.8.0 LACKS weapon_feel, mcm.rs (+tiles/mcm.rs), parallax.rs, tweaks_ini.rs, ssr.rs/.wesl,
  ext_frameworks.rs, dropmag.rs, damage_numbers.rs, bullet_time.rs. Started cherry-picking on
  `apple-silicon-0.8-dll` (worktree); weapon feel conflicted 6 files — its B42-Inertia half
  tuned a sway model upstream replaced (double springs + Movement Weight), lowering exists
  upstream → **dropped**. **Owner (12:45): keep DeepSeek work only where I judge it useful.**
  Policy: run v0.8.0 with the 162 plugins, list concrete breakage from the log (unknown script
  functions, failing scripts, missing menus), port a DeepSeek piece only if it fixes an item
  there. SSR/parallax only if they earn their GPU cost in an A/B.
  `apple-silicon-0.8-dll` holds 974524b81 (ySI + multi-line call parentheses) for that check.
- **13:05 v0.8.0 + port + mods built and run** (`nvforever 0.8.0`, release-quick). All 162 plugins
  load (0 left out). Only 4 unknown script functions: ySIGetTagTrait(2), GetVATSFrontAreaFree(1),
  GameHour(1, a mod's own bug), GrabbedtheMoney(1). Exit is clean (no hang).
- **13:10 BUG (mine, fixed a4ce32c3c):** after 1acbd4434 the VFS got `mods.first()` = one mod's folder,
  so mod loose files were unindexed ('model not loaded' 68 → 2 after the fix).
- **13:25 v0.8.0 numbers** (msaa 1, vsync off): native p50 **36.4 ms**, 756×491 **34.8 ms** →
  CPU-bound. Sample: `nvf_play::tiles::update` 22% of main thread — the UI tree reshaped every
  frame (its own warning names `inject_text`): **Post HUD World HP/AP Visuals** re-injects its prefab
  each frame and each injection made a new copy (unbounded growth).
- **13:50 FIX 792b0c148** identical re-injection skipped while its tiles live (test added; 127/127
  fnv-ui tests). **756×491 p50 34.8 → 22.5 ms; native 36.4 → 31.1 ms.** Native is GPU-bound again.
- **14:15 builds killed (exit 143) = the disk watchdog**, LaunchAgent `com.nvforever.diskwatch`
  (`disk-watchdog.sh`, DeepSeek-era): below 4 GB free it SIGTERMs cargo/rustc; below 2 GB repeatedly.
  It is doing its job; the laptop is out of room. `target/release-quick/incremental` had grown to
  7.7 GB → deleted; **build with `CARGO_INCREMENTAL=0`** from now on. Also learned: a "measurement" at
  10:10 reused the old binary (build had been killed) → run-to-run noise ≈ ±4% (native 31.1 vs 29.9).
  Cherry-picked 36a10a5da (my CPU fixes) as 89b112aa4; fnv-phys and anim_folders tests pass; game
  build in progress. **Ask owner: OpenCode's opencode.db = 13 GB** (DeepSeek session history).
- **14:30 mods folder moved (owner: "keep things tidy")** → **`~/Games/NVForever-native/mods`** (297
  folders, 50 GB; same volume, a rename). `~/Library/Application Support/NVForever/mods` is now a
  symlink to it, so the engine, `nvf-env.sh` and the gate find it unchanged. Kept outside `src/`
  on purpose (charter: no game data in the git tree). plugins.txt, saves, logs stay in the home.
- **14:30 owner has Nexus Premium**: downloads allowed if they do not strain the disk. Nothing needed yet.
- **14:40 owner: "do we keep running the same tests?"** — partly yes. Changes: the gate refuses a stale
  binary (older than HEAD or any uncommitted source) and **refuses to run on battery**; small changes
  are attributed with samples/traces, whole-frame runs only for milestones over a fixed scene set
  (Strip walk, casino interior, Freeside, combat; each repeated); the GPU opaque pass goes first.
- **14:45 ⚠ ALL MEASUREMENTS TODAY WERE ON BATTERY** (unplugged 07:01 at 100%; 16% at 14:45).
  Runs at 14:35-14:45 gave p50 81-206 ms with startup frames 1-2.5 s — machine-wide, not code (a
  mods-symlink A/B ruled the move out). Every number above is on battery at a falling charge:
  **re-baseline on AC** before trusting any delta. 89b112aa4 (my CPU fixes) is still unmeasured.
- **15:00 ON AC.** Gate (walk), binary 89b112aa4: native p50 25.6 / 30.9 (±10% run to run while
  walking), 756×491 19.5 / 18.9. Standing still the noise vanishes (33.4 / 33.3, same view).
- **15:10 AA (owner requires AA):** native p50 — none ~28, **SMAA 28.1**, FXAA 32.1, TAA 32.1,
  MSAA2 44.1, MSAA4 58.4. **Decision: SMAA** (free within noise, no temporal smear; MSAA is out at
  native). `strip-native.sh` now defaults to enhanced + SMAA.
- **15:20 GPU per pass, native + SMAA** (Metal trace, normalised by the game's own 149 frames in the
  4 s window): GPU busy **24.4 ms/frame**. **main_opaque_pass_3d fragment 13.9**, SSAO 1.8, prepass
  ~1.7, eye-mask label 1.1 (nested), opaque vertex 1.1, sun cascades ~1.1, SMAA 0.7 (all three).
- **15:35 In-run A/B (`--graphics-cycle`, camera still, `cycle-table.py`):** full 35.8 · 8x aniso 35.1 ·
  no sun shadows 33.5 · no AO 32.2 · **vanilla+SMAA 31.3** → all enhanced effects together ≈ 4.5 ms.
  **The base opaque pass is the cost.** (Toggling AO costs a 14 s pipeline compile — a hitch to fix.)
- **15:50 Content A/B (still camera):** base 33.4/33.3 · --no-lod 33.5 · --no-grass 33.5 ·
  --tree-distance 0 33.3 → LOD, grass, trees cost ~0 here. (--no-actors gave no telemetry.)
  Next: placed lights. Added diagnostics `NVF_DEBUG_LIGHTS=off`, `NVF_DEBUG_LIGHT_RADIUS=<f>`
  (lights.rs, off by default); building.
- **16:00 LIGHTS (still camera):** native base 33.3/33.2 · `NVF_DEBUG_LIGHTS=off` **25.2 (−8 ms)** ·
  `NVF_DEBUG_LIGHT_RADIUS=0.5` 31.4 (−1.8). 756×491: base 13.5 · off 13.4 → **the 8 ms is GPU, not CPU**
  (CPU clustering is cheap). Small radius effect → suspect coarse clusters: Bevy default FixedZ 4096
  total / 24 z-slices ≈ 190 px tiles at native; every pixel shades every light touching its tile.
  Added `NVF_DEBUG_CLUSTERS=<total>,<z>` (camera ClusterConfig override); building.
  Standing CPU floor at 756×491 is **13.5 ms** (walking ~19).
- **16:05 owner guidance:** bank small wins along the way, especially ones that do not change the
  look; **streetlights may be less potent** (they are too bright) — reach, not brightness, is what
  costs GPU time.
- **16:30 clusters ruled out:** NVF_DEBUG_CLUSTERS 16384/24, 16384/48, 32768/32 → 33.6/33.6/33.5 vs default
  33.6/33.7 (override confirmed in the log; Bevy resizes only without storage buffers, Metal has them).
- **16:40 GPU trace lights on vs off (still, native, SMAA; `gpu-trace.sh`):** opaque fragment 21.3 → 14.6,
  an unlabeled nested render command 6.3 → 2.1 (likely the water-reflection camera — to confirm),
  eye_mask label 2.6 → <0.8. Lights cost in more than one view.
- **16:45 Owner idea (study open-source lighting mods): sources already on disk** —
  `reference-downloads/sources/` (TESReloaded10/NVR GPL-3, VegasShaders, Dynamic-Reflections,
  Parallax-Shaders, Shader-Loader, LOD-Fixes, Vanilla-Plus-Tonemapper, …; 209 MB). They are D3D9 DLL
  shader replacements: not installable in NVForever, ideas only. **Finding:** NVR's object shaders
  shade at most **3/4/6 lights per object** (`src/hlsl/NewVegas/Shaders/ObjectTemplate.hlsl`
  MAX_LIGHTS), tracks 12 scene lights (`src/NewVegas/Defines.h` TrackedLightsMax) ranked by distance
  to the player, drops lights with (r+g+b)×dimmer < 5/255 and lights behind the camera beyond their
  radius, 8000-unit cutoff (`src/core/ShaderManager.cpp` GetNearbyLights). NVForever shades **every**
  light in range per pixel → a per-pixel light budget is both faster and closer to the original.
  Experiment `NVF_DEBUG_LIGHT_CAP=<n>` (first n per cluster, lights.rs shader patch) building.
- **17:10 light cap:** NVF_DEBUG_LIGHT_CAP 8/4/2 → 33.6/33.1/33.0 vs base 33.3 (no gain), GPU trace at
  cap 2: opaque still 19.1. **But cap 0 ≈ lights off** in picture and speed (in-game counter 27 → 34 fps;
  screenshots `bench-logs/shots/{base,cap0,lightsoff}-small.png`). ⇒ each pixel here has only a few
  lights, and those few are expensive. The base picture is **blown out** (street near white) — matches
  the owner's "streetlights are way too bright": likely a few oversized lights over the whole view.
  ~~unlabeled render = water reflection~~: the reflection camera is off here (the Strip's PWAT does not
  set Reflects); the d1 entries are nested inside top-level passes (partly double-counted). The light
  cost is in the main opaque pass. Next: `NVF_DEBUG_LIGHT_LIST=1` (one log line per placed light:
  ref/base, position, radius, intensity, winning plugins) to find the lights that cover this view.
- **17:40 light list (164 placed lights in the loaded Strip):** placed by StripCinematicLighting (67),
  AfterglowNeonIllumination (33), Strip Lighting Overhaul (30), FPGE (9), Afterglow Monorail (8), Lux
  Aeterna (7)…; radius p50 504, p90 750, max 2000; 4 reach the camera spot. **Strip Lighting Overhaul
  ships 7 pairs of identical light refs** (same base, position, XRDS, no XESP — e.g. 010013F8/010013FB
  local) → double brightness/cost there; an authoring error in the mod (candidate data cleanup).
  Three Strip lighting overhauls are active at once (SCL + SLO + Afterglow).
- **17:50 why few lights cost ~7 ms:** contact shadows are off (Bevy default). In a world view Bevy's
  full point/spot light (GGX specular, Burley diffuse) runs per light per pixel with diffuse colour 0
  (only its specular is kept; NVForever's display sum carries diffuse) → Burley worked out ×0; and a
  cluster's pixels beyond a light's radius pay full specular before the game attenuation
  `saturate(1-d²/r²)` zeroes it. **Fix (look-identical), lights.rs `light_loop_patched`:** range
  early-out (`continue` when d²/r² ≥ 1; not with diffuse transmission) + `enable_diffuse && !nvf_display`.
  Test `light_loops_skip_out_of_range_lights_and_dead_diffuse_in_the_real_shader` (real vendored
  shader). Building/testing; then measure + screenshot diff.
- **18:30 committed e06745b28** (light-loop patch + diagnostics + compose-and-validate test
  `production_lighting_patches_compose_into_the_nif_forward_shader`: real chain → nif_material → naga, OK).
  ⚠ **UNMEASURED:** the runs after ~16:20 were taken with the **screen locked**
  (`CGSSessionScreenIsLocked=Yes`): black screenshots, "12.8 ms" frames with the patch on AND off.
  Void. `strip-native.sh` now refuses a locked screen (exit 6) as it refuses battery and stale binaries.
  Next once unlocked: A/B `NVF_LIGHT_LOOP_PATCH=0` vs default on the still view + screenshot compare.
- **18:45 light-loop patch A/B (screen unlocked, AC):** off 33.47 / 33.58 · on 33.65 / 36.77 → **no gain**.
  Default flipped to OFF (opt-in `NVF_LIGHT_LOOP_PATCH=1`). Lesson: a per-pixel skip saves nothing when
  the SIMD group still has in-range lanes.
- **18:55 GPU COUNTERS (xctrace 'Metal GPU Counters', still Strip view, native, SMAA; averages over 3 s):**
  **ALU Limiter 45%** (>50% in 49% of samples), ALU Util 41%, **Fragment Occupancy 33%**,
  **F32 Util 11.4% vs F16 Util 0.8%**, Texture Sample Limiter 15%, Texture Filtering 13%,
  Texture Cache 7%, Buffer Read 3%, bandwidth/LLC/MMU ~0. ⇒ **ALU-bound fragment shading, all in
  f32, low occupancy (register pressure).** Not texture/bandwidth-bound (anisotropic/texture sizes
  are not the lever). Levers, in order: (1) f16 for the lighting/BRDF math (Apple: 2× rate, half
  the registers) — needs `enable f16` (wgpu SHADER_F16 on Metal) through the PBR shader;
  (2) smaller material shader / fewer live registers to lift occupancy; (3) a cheaper, FNV-faithful
  light model (Blinn-Phong + game attenuation instead of GGX + sphere-light fix) for placed lights.
  Tooling: counter values are in table `gpu-counter-value` (counter-id → name via `gpu-counter-info`).
- **19:00 owner: laptop in a backpack, screen off for ~1 h** → no game runs, no long builds (heat);
  analysis/code only. Lid closed = sleep = this session pauses.
- **19:10 f16 feasibility (no build):** wgpu/naga 30.0.1; vendored wgpu-hal Metal adapter always reports
  `SHADER_F16` (adapter.rs:1193) and Bevy's default `WgpuSettingsPriority::Functionality` enables every
  adapter feature → `enable f16;` is usable in WESL on this Mac. **Plan (next, needs screen for A/B):**
  in the lights.rs patch layer, a `nvf_point_light`/`nvf_spot_light` that computes geometry in f32
  (light_to_frag, distance, game attenuation, L) and the BRDF (NdotL/NdotH/LdotH/VdotH, D_GGX,
  V_SmithGGXCorrelated, F_Schlick, sphere-light fix, colours) in f16; swap the two calls in the loops.
  Gates: (a) `production_lighting_patches_compose_...` style naga validation with f16; (b) A/B on the
  still view; (c) screenshot diff vs f32 (expect max |Δ| ≤ 1/255). Also queued: Hi-Z occlusion port
  from `features` (owner: measure culling), dedupe identical light refs (owner: lights may be dimmer),
  ySIGetTagTrait (974524b81 on `apple-silicon-0.8-dll`).
- **19:40 f16 world lights written, committed (opt-in `NVF_HALF_LIGHTS=1`, default off):** `lights/half_shader.rs`.
  naga validation of the composed NIF shader with f16 passes (test `half_precision_world_lights_compose_and_validate`);
  WESL lessons: `enable` must follow all imports, including `@if/@elif/@else ... import` lines; the
  patch runs last in the chain. `lighting_edits()` now shared by game + tests. **To do with the screen
  on:** build, A/B on the still view (off vs `NVF_HALF_LIGHTS=1`), screenshot diff, then GPU counters.
- **19:55 commits (screen off, type-checked, NOT run):** `78a4f1722` cherry-pick of ed1c1c489 — DeepSeek's
  **60 Hz gameplay clock** (scripts/AI/triggers at 60 Hz, render at full rate; `NVF_GAMEPLAY_HZ=120`
  = old per-frame ticking; it measured 16.69 → 15.46 ms on `features`) + **`--occlusion-culling`**
  (Bevy's GPU OcclusionCulling on the game camera; off by default). Conflicts were only context
  from DeepSeek's shadow-budget/cloud experiments → v0.8.0's side. `a15e30239` lockfiles.
  `52a57b488` **ySIGetTagTrait** + multi-line call parentheses (4249220de; its unit tests not run —
  root-workspace test build ≈2.3 GB, disk too tight). (8fdf9080d's message lost the words
  "`enable f16;`" to zsh backticks — commit messages now go through `-F file`.)
  **Queue with the screen on:** (1) build; (2) A/B NVF_HALF_LIGHTS; (3) A/B --occlusion-culling;
  (4) A/B NVF_GAMEPLAY_HZ 60 vs 120 at native and 756×491; (5) screenshot diffs; (6) GPU counters.
- **20:30 (lid closed, screen locked, battery 58%; no game runs).** Tried old measured wins:
  ~~e2f4de6c4 rig once a frame~~ → picked (9433bcb92) then **reverted (6ae9d0854)**: breaks 5 nif_mirror tests
  on v0.8.0 (player-model root renames, attach-form models); without it 54/54 pass. ~~96e5cb11d~~ not
  ported: depends on the intermediate tree-hash removal chain, ~850 lines, unmeasurable now.
  **Found and fixed:** 78a4f1722 carried a test for DeepSeek's shadow-budget args (not on this branch) →
  test binary did not compile; `cargo check` hid it. Dropped (eed0a78c8). **Full nvforever suite: 1457 passed,
  0 failed.** `nvf-play` lib tests (gameplay clock) **NOT RUN**: the watchdog stopped the test build at
  3.2 GB free. Deleted my own summarised traces/exports (1.5 GB) → 4.7 GB free; still not enough.
  Biggest reclaimable: OpenCode's opencode.db 13 GB (owner has not answered).
- **20:45 owner approved; deleted `~/.local/share/opencode/opencode.db` (+ -shm, -wal)** (OpenCode not running,
  no open handles) → **17 GB free**. nvf-play lib tests running. Gate: `NVF_STRIP_ATTRIBUTION=1` allows a
  locked-screen / battery run for CPU attribution only (frame times void; the run says so).
- **21:15 nvf-play lib tests: 2103 passed** (gameplay clock covered). CPU attribution sample (locked, battery,
  756×491 walk; `bench-logs/cpu-attrib-v08.sample`): main thread = Update 54% (run_scripts 18%,
  player::step 17%) + parallel stages 44% (mostly parked). On the workers **nif_mirror::mirror_game 466 of
  ~2050 system samples**, half of it `root_of` (a scan of every RefVisual per call). **FIX committed
  (VisualRoots index, test added, 55/55 + 1458/1458): root_of 255 → 13, mirror_game 466 → 299** (sample
  `cpu-attrib-v08-roots.sample`). Remaining mirror cost: rebuilding the published trees (from_iter,
  names) each frame — DeepSeek's 96e5cb11d idea (in-place update), to redo against v0.8.0.
  Tools: `sample-agg.py` merges a function's subtree over all threads. Note: `sample` sometimes fails on
  the first attempt after a build; the retry works.
- **21:50 A/Bs on AC, screen on (binary 17:50, HEAD 041a12188):**
  · **f16 world lights** (`NVF_HALF_LIGHTS=1`, confirmed in log): still native 33.18/33.34 vs off 33.35/33.39 → **no gain** (stays opt-in).
  · **Occlusion culling** (`NVF_STRIP_OCCLUSION=1`, log: two-phase Hi-Z on): native walk 25.27/25.22 vs off 25.22/25.17
    → **no gain** (prepass + depth-equal already avoid hidden shading); stays off.
  · **Gameplay clock** 60 vs 120 Hz, 756×491 walk: 16.70/16.97 vs 16.88/16.44 → neutral below 60 fps (1.00 tick/frame,
    as designed); benefit only above 60 fps. Kept.
  · **NIF-mirror index**: 756×491 walk now **16.4–17.0 ms vs 18.9–19.5** at 15:00 (same conditions; the clock is neutral
    here) → **≈ −2.5 ms CPU/frame**. Native walk p50 now **25.2 ms** (±0.05).
  · Gate: occlusion is explicit now (`NVF_STRIP_OCCLUSION=1`), clock settable (`NVF_GAMEPLAY_HZ`).
  **Open puzzle:** placed lights cost ~7 ms GPU at the still view, yet finer clusters, the range skip and f16 math
  each saved nothing; only 0 lights per cluster does. Diffuse transmission is not in use (ruled out).
- **22:20 light cost narrowed (still view, native, AC):** base 33.2 · **NVF_DEBUG_LIGHT_NO_SPECULAR=1 25.7** · lights off 25.0
  → ~7 ms is executing the light's highlight function. Self-contained f16 version (no LightingInput pointer, closest
  point inlined): 33.1/32.9 — no gain. Shared remaining suspect: **`nvf_light_colour` = 3× pow(x,2.2) per light per
  pixel** (display → linear colour). Diagnostic `NVF_DEBUG_LIGHT_NO_POW=1` (with NVF_HALF_LIGHTS=1) built, **not run:
  the screen auto-locked**. If it wins: precompute the linear colour per light per frame (CPU) instead of per pixel.
  Committed `lights: find what the lamps cost …`.
- **2026-11-20 pow ruled out (still view, native, AC, interleaved A/B/A/B, both NVF_HALF_LIGHTS=1):** with pow
  34.0 / 33.4, NVF_DEBUG_LIGHT_NO_POW=1 33.5 / 33.5 → **no gain; the per-light pow is not the cost.** Also ruled
  out by reading the code: contact shadows (the game never adds `ContactShadows`, so `CONTACT_SHADOWS` is not
  compiled in) and point/spot shadow maps (only the sun and the flashlight enable them). Note: NO_SPECULAR made the
  loop's result dead, so the compiler could drop the whole loop **including the cluster-index and light-record
  reads** — it did not separate fetch from math. New hypothesis: dependent-load latency (cluster → index list →
  light record) that 33 % fragment occupancy cannot hide. Diagnostic `NVF_DEBUG_LIGHT_LOAD_ONLY=1` (with
  NVF_HALF_LIGHTS=1): reads each light's record and returns colour × attenuation × 1e-4, no highlight math.
  ≈33 ms → fetch-bound (fix: fewer/tighter lights per cluster, pack light data, raise occupancy); ≈26 → math-bound.
  Result: half 33.2/33.4, load-only 33.1/33.4 — no gain (load-only's first screenshot was all black incl. HUD, a
  capture glitch; the retake rendered and shows the pole's highlight gone, so the patch applied).
- **2026-11-20 CORRECTION — the "~7 ms highlight" never existed.** NO_SPECULAR repeated, interleaved, AC:
  base 33.1/33.4 · **NO_SPECULAR 33.0/33.5**. The 19:18 25.7 ms was ONE run with a half-size telemetry file
  (69 KB vs ~140 KB) and p99 102 ms — the signature of a bad capture (nopow-1 38 KB/p99 1488, fetch-load-1
  56 KB/p99 115 had it too). **Rule: a run whose telemetry is far smaller than its neighbours' is void; and
  never build on a single run.** So f16, pow, load-only, light-loop patch and caps 2–8 all chased nothing.
  Still standing (to be re-verified, interleaved): lights off ≈ 25.0. Lights off also removes CPU work (Bevy
  assigns 164 lights to clusters on the CPU every frame, extraction, light entities) — next: lights-off A/B
  with GPU frame times (`NVF_STRIP_GPU=1`) to tell CPU from GPU.
- **2026-11-20 mods + split:** installed (owner's list): Improved OWB Skeletons dark variant
  (`Add2_OWBSkeletonsDark`, ranked above the main in mods.txt), LightBright Strip Overhaul 4.0 + its FPGE and
  Lucky 38 Lights Redone patches, Fixed Meshes For Popular Strip Overhaul Mods, Urban Strip Overhaul (Jewel of the
  Desert) + Speedy Resources 3.1, MAC-TEN v16 (replaced the old copy; old deleted with the owner's OK), LENT 2.2.
  Downloaded, NOT installed: Revised Mojave 2.33 + MAC-TEN F3 TTW (needs the owner's Fallout 3 BSAs: Fallout -
  Meshes.bsa + the 5 DLC Main.bsa; 493 xdelta patches inside the BSA-v105 MPI). Tools: `fetch-files.sh mid:fid…`,
  `plugin-overlap.py A.esp B.esp` (shared records). LightBright × stripurban: 7 shared records (3 vanilla
  lamp posts both move — Urban wins, re-enabling 2 LB disabled; 3 palms Urban deletes; NAVI — fnv-nav merges every
  plugin's NAVI, so no loss). Gate: 0 plugins left out.
  Split runs (walk, AC, valid coverage): **756×491 18.45 ms, native 33.2 ms** — the new Strip mods cost ≈8 ms at
  native (25.2 before), ≈1.8 ms at small. `NVF_STRIP_GPU=1` records **0 GPU observations on Metal** (no timestamp
  queries) — GPU time only via `gpu-trace.sh` (xctrace). strip-native.sh now prints frame coverage and VOID <60%.
- **2026-11-20 owner direction:** "native 3k, no upscaling"; optimise CPU and GPU from every angle; **the look need
  not match the original — performance + a good look; send screenshots of look changes, owner judges** (memory
  `look-over-parity`). Physics must behave about the same (gameplay bugs).
- **CPU profile (native walk, `sample`, sample-systems.py):** main thread busy 64% / waits 35% (in a parallel
  schedule); run_scripts ~20%, player::step ~16% (2/3 of it parry's ConvexPolyhedron support scan of the
  character's 194-vertex hull), residents::drive 4%, UI tiles 4.5%; helpers: nif_mirror::mirror_game ~18% of a
  thread (quadratic node_bound, per-frame table clones, rig_names/find string churn). Render thread idle 62%.
- **CPU fixes (uncommitted until the sweep ends):** nif_mirror (node_bounds one pass + exactness test, no table
  clones, alloc-free `find`, per-frame rig cache); fnv-phys `RingHull` (exact O(1) support, tests: support
  bit-identical over ~11k directions, casts identical; `NVF_PHYS_RING_HULL=0` = parry's hull; 216 physics tests
  pass); fnv-game `scripted_refs_in` one state lookup per ref; fnv-sim `is_enabled` no alloc / no 2nd lookup.
  Small res walk (CPU-bound): 18.45 → **16.9** (mirror+scripts), ring hull A/B 16.88/17.08 → **16.73/16.71**.
  Native unchanged (33.3): **native is GPU-bound** — CPU wins show only at small res until the GPU drops.
  fnv-game: 3 integration tests fail **on HEAD too** (null_call_context, player_source_commands, ui_more) —
  pre-existing, not ours.
- **GPU (gpu-trace, still native):** opaque fragment ~20 ms is the cost. **NVF_DEBUG_SHADE_FLOOR=1** (lighting
  replaced by base colour; new diagnostic): GPU busy **11.5 ms/frame vs ~42**, frame rate doubled → **~2/3 of the
  GPU is the per-pixel lighting function**. Lead: a lean world-lighting shader. Trace notes: d1/d2 rows overlap
  other work (not additive); traces leave ~1 GB `instruments*.ktrace` each in $TMPDIR — filled the disk twice;
  gpu-trace.sh now deletes them and defaults NVF_BIN to the fresh build (it measured the old installed binary).
  First 4 sw1 variants void (a test build ran concurrently). cost-sweep.sh: frame-time cost per part (running).
- **2026-11-20 ~09:20 MEASUREMENT CORRECTION (owner's observation: "you stop measuring before the assets and text
  load in"):** the 40 s telemetry from launch measured the LOADING (~35 s with the overhauls) and the streaming
  after it. The engine capped captures at 60 s (two checks; now 600 s, committed). strip-native.sh now runs
  60+45+40 s, captures the whole run and reports a `settled:` line from frames ≥45 s after the first gameplay
  frame (settled-stats.py; VOID under 20 settled seconds). **First settled still view, native: p50 12.8 ms,
  p95 15.5, 7295 frames / 90 s, 6% on the 120 Hz grid** — vs the "33.3" read for two days. Every frame-time
  number before this (incl. the 120 Hz-grid "snapping", the lamp/AO/shadow costs, the f16/pow/cap results) was
  taken during streaming and must be re-measured settled. To verify next: screenshots at 30/110 s (the scene
  must be drawn, not paused), then re-run the cost sweep settled. Also: nvf-env.sh/background-run.sh defaulted
  NVF_BIN to the old installed ./nvforever (now the fresh build); the old binary hit a Metal DeviceLost.

## Needs a decision — do not act on these
- If the measured GPU floor at native is far above 8.33 ms after G1, what fallback does the
  owner accept? (Owner has rejected redefining success; record the floor and ask.)

---

# ⚠ SUPERSEDED — 2026-11-19 04:05. Kept for history.

*Written at the start of the owner-requested 2-hour autonomous run. Limitations first.
Supersedes the 2026-11-18 03:05 section, kept below as history and marked where it no
longer applies.*

## What changed since 2026-11-18 03:05
| Claim as written at 03:05 | Truth now |
|---|---|
| ~~"15.46 ms p50 (65 fps) at 1600x1000; GPU 6 ms; 120 is purely main thread"~~ | **Superseded by the owner's native mandate.** 1600×1000 is not a target or a gate. Native 3024×1964, 162 plugins, owner view, no vsync, no sampler: **p50 48.2 ms (20.7 fps), p95 61.8, p99 91.8** (`/tmp/scale2-native.log`; telemetry header 3024×1964). |
| ~~"the frame is main-bound"~~ | **At native the GPU is the gate.** 1600×1000 p50 24.2 ms vs native 48.2 ms, same view/scene. Render thread 78% waiting; 642 stack samples blocked creating Metal command buffers. Main thread work ~15–20 ms. |
| ~~"the 3.5 s startup stall is the missing-NVSE popups"~~ | **The 3.27 s startup frame is the loading screen** (5.26–8.53 s: cells 2.11 s, pipelines 1.75 s, Pip-Boy warm-up 2.05 s). The boxes are at 8.8 s. |
| ~~"the 1.2 s walking stall is the GRA popups"~~ | **Unproven.** The GRA boxes are at 28.13 s but were auto-answered by `--no-messages` and never drawn. The 1206 ms frame still has no identified cause. |
| ~~"all 16 popups are one-time; fix/dismiss them"~~ | **Still true as a playability item**, but it is not the proven cause of the mid-walk hitch. |
| ~~"five of seven render investigations running"~~ | All old agents are dead (weekly usage limit). The tree is snapshotted at commit `9844dc544`. |

## Hard constraints — these outrank the queue
1. **Native 3024×1964 is the only acceptance surface.** No 1600×1000 results, no upscaling,
   no frame generation, no letterboxing. Every gate is a native walking run.
2. **All 162 plugins and all visual effects stay on.** Quality tiers may change how an
   effect is evaluated, never whether it exists.
3. **One game instance** (`/tmp/nvf-game.lock`); no run while another run or a heavy build
   is active. Test isolation rules in `ISOLATED-TESTING.md`; guard 2.
4. **Do not delete mods** or the overlay without the owner's consent.
5. **No claim without a measurement.** The target is 8.33 ms p50/p99; it is not yet proven
   reachable. If the measured floor is above it, say so with the pass and number.
6. **Subagents do not commit and do not run the game.** They read, research and write
   reports; the coordinator owns source edits, builds and runs.

## What is broken or unverified — no softening
1. **120 fps is not demonstrated.** Native owner view is 48.2 ms p50 (20.7 fps); the
   owner's walk reaches ~80 ms in the Ultra-Luxe stretch.
2. **The 1.2 s mid-walk hitch has no proven cause.** Candidates: pipeline compilation,
   texture residency/page fault, asset read, command-buffer stall. Decisive test: timed
   `sample` during 27–30 s of the walk at native.
3. **The per-frame null-reference storm is real**: `getweaponrequiredstrength` and
   `getweaponisautomatic` on a weaponless player, 2–6 warnings/frame for the whole run.
4. **No clean per-pass GPU timing.** The in-engine probe costs 4–5 ms and must not be used
   for performance runs; Metal counter sample buffer allocation failed earlier.
5. **The native baseline run had a choice box open** ("Select the packages…") for its
   duration; it does not stop rendering, but the clean baseline should use a run with no
   box, or record the box state.
6. **The three old subagents died on the weekly usage limit**; no other work is running.

## The queue — independent, priority order
1. **G0: no stalls.** Find and fix the 1.2 s hitch; remove the per-frame script errors;
   make `--no-messages` skip box construction. Gate: 3-minute native walk, no frame >250 ms.
2. **One Metal System Trace at native owner view** for per-pass times; replace estimates.
3. **G1: native p50 ≤24 ms.** Merge the full-res post passes; replace the 9-tap shadow
   receiver; one command buffer per frame and two frames in flight.
4. **G2: native p50 ≤16.7 ms.** GameView/sim lane; batch/instance the 4.7k visible refs.
5. **G3: native p50/p99 ≤8.33/10 ms.** Further fusion, overdraw, LOD; honest go/no-go on
   the measured GPU floor.

## Progress log — appended as each item lands
- **04:05** — Handoff rewritten; baseline 48.2 ms native recorded; old agents confirmed
  dead (weekly limit); tree snapshot at `9844dc544`. Next: spawn 3 static investigators,
  then Phase 0 code.

## Needs a decision — do not act on these
- If the measured GPU floor after G1 is still above 8.33 ms, what is the owner's fallback?
  Do not assume 60 fps is acceptable; the owner has rejected redefining success. Record the
  measured floor and ask.

---

# ⚠ SUPERSEDED — 2026-11-18 03:05. Kept for history.

*Written by the overnight session. Limitations first. Supersedes the 02:00 block below,
which is **struck through where it is wrong**, not deleted.*

## What changed since the 02:00 block
| Claim as written at 02:00 | Truth now |
|---|---|
| ~~"enhanced + FSR quality"~~ | **FSR removed.** Measured identical frame cost (20.3 vs 19.2 ms) — it only softens. Launcher is `--graphics enhanced --msaa 1`. |
| ~~"154 plugins"~~ | **150 enabled, 150 files, 0 left out.** Eight enabled plugins had no loadable file: the harness only scanned each mod's top level, so FOMOD-variant plugins (the whole Strip Cinematic Lighting suite) were silently dropped. `SandyRoads.esp` did not exist. Flattened the correct variants; gate now fails on any enabled plugin with no file. |
| ~~"18.83 ms / 53 fps at 960x600"~~ | **15.46 ms p50 (65 fps)** at 1600x1000 after the mirror fix, the 60 Hz tick and Hi-Z occlusion; p95 23.2. GPU busy **6.0 ms**. Target 8.33. |
| ~~"40–55 fps is the honest expectation"~~ | Measured **55 fps p50** after the mirror fix; Strip and Freeside within 1.5 ms; the new Strip lighting moved nothing. |
| ~~"NVSE `Let` unimplemented, plugin disabled"~~ | **Fixed in the source** (commit `5d5c505be`): 10,106 `let` statements decode, 0 raw; `eval` too. Binary build in progress; plugin stays disabled until that build is verified. |

## Hard constraints — these outrank the queue
1. **One game instance** (`/tmp/nvf-game.lock`); a second instance invalidates every number.
2. **Builds on the mini** (`ssh doras-mac-mini`, `-j4`, 8 GB RAM), one at a time; keep **>8 GB** free on both machines (laptop 20 GB, mini 34 GB).
3. **Do not delete mods** or the overlay; the owner has not consented.
4. **The owner's deliverable is `test-120.sh`** — one command, honest fps. Never label it 120 when it is not.
5. **Windows/DLL emulation is forbidden**; every feature is native Rust.

## What is broken or unverified — no softening
1. **The installed binary (22:10) predates the `Let` fix.** Until the mini build lands and is copied back, every mod's `let` assignments are still skipped.
2. **`SD_RadiantInfinium.esp` is disabled** because its loop hung on that bug. It must be re-enabled and verified (one walking run, expect ~20 ms not 232) before it counts as fixed in the data.
3. **Strip Cinematic 2023 Lite/Full are unusable** — they require `The Strip - 2023 Lite.esm`/`2023.esm`, which are not installed. Active: base `StripCinematicLighting.esp` + `Lux Aeterna` + `Afterglow2023`.
4. **120 fps is not reached: 65 fps p50 (15.46 ms).** The GPU is now measured at ~6 ms, so this is purely the main thread: Update ~7.6 after the tick, PostUpdate ~2.4, extract ~1.4, boundary ~0.9. Parallel Update + extraction are in flight; 8.33 needs ~7 ms more.
5. **Five of seven render investigations are still running**; two have reported (terrain: not the cost; LOD: not the p50, is the p99).
6. **Push to fork is blocked** — no GitHub credentials, no authorised SSH key.

## The queue — independent, priority order
1. ~~**Let binary**~~ **done**: built, installed, `--no-vsync` added; `SD_RadiantInfinium` re-enabled and **still rescans** (its gate global is never cleared; unknown NVSE-plugin calls remain), so it stays disabled.
2. ~~**Synthesize the seven reports**~~ **done**: `RENDER-FINDINGS.md` — terrain/LOD/textures/animation/shaders ruled out with numbers; the frame is main-bound.
3. ~~**Highest-value fix**~~ **done**: the NIF mirror's per-entry rig rebuild, 19.92 → 18.04 ms. A tree-skip hash measured no change and was **removed**: the 17.05 ms that suggested a gain did not repeat (18.15, 18.30 without it; 18.52 with it), so the honest figure is **~18.1 ms / 55 fps ± ~0.4**.
4. ~~**Update `test-120.sh` and the docs**~~ **done**: banner says 18.1 ms / 55 fps; launcher ran end-to-end (`Run ended normally`, loadout proof in `test-120.log`).
5. **NIGHT-DECISIONS.md** — questions for the owner, never blocking.

## Needs a decision — do not act on these
- **`NIGHT-DECISIONS.md`** holds the open questions (accept ~50 fps vs. wait for renderer work; re-enabling RadiantInfinium; installing the missing 2023 Lite master; GitHub credentials).

---

# ⚠ SUPERSEDED — 2026-11-17 14:25 / 2026-11-18 02:00. Kept for history.

## Play-test 120 launcher — 2026-11-18 02:00 (owner's scripted run)

`~/Games/NVForever-native/test-120.sh` is ready: one command, a level-15 male Courier with
all seven S.P.E.C.I.A.L. at 5, Desert Ranger Combat Armor + Helmet and an Anti-Materiel
Rifle equipped, 13 × .50 MG Explosive, 10 Stimpaks, 5000 caps, at FreesideExtNorthGate
(`./test-120.sh TheStripWorldNew` for the Strip). 1600×1000, focused, enhanced + FSR
quality. The loadout is applied by `NVF_PLAY_TEST_GIVE` / `_EQUIP` plus one console line
(level and S.P.E.C.I.A.L.) and **verified in the run log** after the 49 GB overlay update:
`GetLevel >> 15`, seven `GetActorValue >> 5.00`, `13 / 10 / 5000` item counts, three
`GetEquipped >> 1`. Details, the exact line and the measurements: **`PLAYTEST-120.md`**.

- **The 4–6 fps was `SD_RadiantInfinium.esp`**, whose GameMode loop calls NVSE `Let`
  (0x1539, unimplemented) and rescanned every actor every frame. Disabled; gate PASS at
  **154 plugins**. After that the same Freeside cell renders **18.83 ms / 53 fps** at
  960×600 with enhanced + FSR quality.
- **120 fps is not achievable** in Freeside or on the Strip at 1600×1000 in this build.
  The honest expectation at the launcher's 1600×1000 is 40–55 fps; the perf workstream's
  `PERF PROFILE` in `PERF.md` fills the single `PICTURE` block in `test-120.sh`.
- **Why no full setting matrix**: every 01:43–01:55 run overlapped another agent's game
  instance (one was `pkill`ed mid-run) and the overlay install, with 5.5 GB of swap. Those
  rows are kept in `PLAYTEST-120.md` only as discarded. `PERF.md` itself is the perf
  agent's and was not edited.

## In one line each
- **Mods**: 187 folders, **96 plugins in the load order** (10 base masters + 86 from mods), overlay
  **13 GB**, **9.9 GB free**. Every batch was gated; the last gate is **PASS, 0 left out**.
- **Downloads**: the 5 MiB cap was the in-app browser, not Nexus. The signed CDN link fetched by
  `curl` has no size limit; **49 of the 59 large mods fetched and SHA-verified**; **44 installed**, 5 could not mount for
  missing masters. Ten large mods (15.6 GB) remain for **disk** reasons only (`DECISIONS.md` D10).
- **Scripts**: **546 of 546 units compile from source, 0 kept as bytes** (fixes `532aa59d1`,
  `8dc02ba22`); 8 names remain unknown and 7 of them are declared nowhere in their own plugin
  (stale leftovers — refused to paper over). The live `fnvtool` reports this; the live `nvforever`
  still needs the rebuild for its runtime compiler (in progress).
- **Engine**: the loader defects are fixed and **verified**: a plain double-click start now resolves
  **96/96** enabled plugins (`verify-loader.sh`); per-mod `Config/`, Script Runner and
  `AnimGroupOverride` files are reachable; mod BSAs mount.
- **Weapon feel**: `--weapon-feel` (default **off**, needs `--play`) makes the installed mods' own INIs
  drive sway, recoil and lowering — **verified on the live overlay**, the log prints the values read
  (`fIntensityMultVertical 0.6 → ×0.60`, Viewmodel Recoil limits 0.6–4.4, `iWLMode Complex`).
- **No pixels yet**: the session is **locked** (`CGSSessionScreenIsLocked = true`), so nothing can
  present; every visual claim is deferred to `VERIFY-NEW.md`.
- **Stability**: last clean soak 35,936 frames at 59.9 fps, 25 cells, 0 plugins dropped, 0 swap-outs.
- **Conflicts**: 71 `real-substantive` + 34 `ambiguous-substantive` rows, dominated by
  specific-over-general overrides by design; the irreversible list is in `MERGE-PLAN.md`.

## Read, in this order
1. `NIGHT-REPORT.md` — the summary and what is blocked.
2. `DECISIONS.md` — D1–D11, including the three that need the owner (D9 prerequisites, D10 disk,
   D11 shadowed cosmetic payloads).
3. `IMPORT.md` — ten gated batches, every removal and why.
4. `MOD-AUDIT.md` — per-mod verdicts, the cheapest wins, and the fixes with evidence.
5. `PERF.md` — the sweep, the instrument findings, and one retraction.
6. `VERIFY-NEW.md` — the visual pass to run when the session is unlocked.

---

# HISTORICAL — 2026-11-16 04:35 (kept for the record; superseded above)


*Written by the orchestrating session. Autonomous overnight run; the human is asleep until
roughly 10:30. Technical detail lives in `STATUS.md` beside this file; investigation reports
live in `.../T/opencode/reports/`.*

## What changed since the previous record (STATUS.md, 04:15)
| Claim as written then | Truth now |
|---|---|
| ~~"20.84 ms / 48 fps is the engine's frame time"~~ | **Measurement artefact.** `--log-frame-times` never disabled vsync (`frame_pace::apply_vsync` runs once, before windows exist). The display quantises to a 4.167 ms grid (120/80/60/48/40 Hz). |
| ~~"the frame degrades 20.85 → 25.6 ms over 60 s"~~ | **Retracted.** Scene counts identical at 20 s and 60 s, RSS flat 0.86–1.36 GB. It was the display changing slots. |
| ~~"bindless was worth ~8 ms"~~ | **1 ms.** The hot `create_bind_group` is 92% `prepare_preprocess_bind_groups`, not materials. |
| ~~"bindless broke rendering (black frame)"~~ | **False.** The black frame was a Bevy-throttled *unfocused* window (~2 fps). Fixed with the `NVF_TEST_RUN_UNFOCUSED` aid. |
| ~~"`VALIDATION_INDIRECT_CALL` is worth ≥1 ms"~~ | **0.0 ms.** Six interleaved fixed-frame runs, identical. Item closed, not shipped. |
| "`--sun-shadows=performance` measured 21.2 ms vs 8.0" | **Unresolved.** Agent `shadow-anomaly` is investigating; treat as unproven. |

## Hard constraints — these outrank the queue
1. **Never push to GitHub, never open issues/PRs** ~~unless the owner asks~~ — the owner DID ask at
   14:00: pushing to the owner's fork (`Geigerbuzz/NVForever-AppleSilicon`) is authorised and
   expected. Upstream (`LootJunkieAzza/NVForever`) is still read-only: no pushes, issues or PRs.
2. **Never `git add -A` / `git commit -a` while agents are running.** Two mixed commits happened
   tonight (`3c6cead3f`, `702b5d6ea`) because several agents edit one working tree: name every path
   explicitly, or stash first and apply the agent's patch on a clean branch.
3. **Builds go on the Mac mini** (`ssh doras-mac-mini`, `~/nvf-*`), not the laptop. The mini has
   8 GB RAM; use `-j 4`. One build at a time — cargo holds a lock, so serialise.
4. **The laptop is the test machine.** Disk ~20 GB free. Do not download large things.
5. **The mini's disk is shared and small.** Ten parallel `~/nvf-*` build trees filled it to
   **119 MB free** and produced a misleading `proc-macro2` build-script failure. Keep **at most
   two** trees (`nvf-rb` for the port, one scratch), delete the rest after use, and check
   `df -h /` on the mini before blaming a build error on the code.
5. **Never modify the game install** (`~/Games/Heroic/...`) except to add DLCs (already done).
6. **No `git checkout --` over uncommitted work, no resets over agent edits, no history rewriting
   beyond the owner's own fork.** Experiments go on their own branch.
7. **A subagent's report is a claim, not a measurement.** Flip a status only after building,
   rendering, or grepping the artefact — four claims failed that check tonight (the knight test,
   the loaded-area test target, the horde spawner, spot shadows).
8. **Never `cp` a built binary** — a corrupted copy is SIGKILLed at start (`exit=137`, not even
   `--help`). Use `mv`/`scp`/`install`.

## What is broken or unverified — no softening
0a. **Screenshots are impossible while the owner is away: the display is off** (no active
   `IODisplayWrangler`), so window captures come back black (16–20 KB) *even for the known-good
   baseline*. Every visual check must be re-run when they return. Do not read a black PNG as a
   rendering failure: check `ioreg -n IODisplayWrangler` first, and check the log for
   `cells loaded … refs drawn N` + `Screenshot saved`. **Sixth instrument failure of the session,
   and the only one that is not fixable from here.**
0. **The knight fix passes its unit tests and STILL does not fire on real data (as of 15:20).**
   With `NVF_FIX_SHIPPED_BUGS=1` the production binary logs no `fixes:` line; with the switch off it
   logs none either (correct). The binary is the right one (it contains both the env-var string and
   the log format; checked with `strings`), DeadMoney is loaded (its archives are in the mount list)
   and the engine logs no parse warning. `apply` is called at `data.rs:2338` after perks are
   inserted (`:2254`, gated on `if let Some(v) = r.perk`) and `data.edids` is filled for every record
   with an EDID (`:2071`). So the silent failure is either `data.perks` missing those two records or
   `EntryPoint.conditions` being `None` on the real records — **the same silent `None` that broke
   the fixture** (a 2-byte `CTDA` parameter where the schema says 4). **Needs one diagnostic build**
   logging each branch of `apply` (edid hit? perk hit? patched?). Do not merge `exp-shipped-bugs`
   until that log appears.
1. **~~`--log-frame-times` never disabled vsync~~ — WRONG, corrected 05:05.** The uncap works:
   `Window.present_mode = AutoNoVsync` is applied when Bevy first configures the surface, Metal
   selects `Immediate` and `setDisplaySyncEnabled(false)`. The missing log line means
   `apply_vsync` found the mode already correct. `reports/measure-truth.md` has the full trace.
   What *was* real: no run could prove which mode it used, and a stored INI `display-sync=vsync`
   could silently re-cap. `NVF_TEST_MEASURE=1` (patch ready) fixes both and logs the mode.
2. **GPU time cannot be measured on this chip.** wgpu documents
   `TIMESTAMP_QUERY_INSIDE_ENCODERS` as "Metal (AMD & Intel, not Apple GPUs)". Every
   `gpu time: -0.00 ms` was an empty sum, not a measurement. Do not chase it.
3. **The "locked 120 fps in all areas" table is INVALID** — `NVF_FIXED_FRAME_TIME_MS` overrides
   `Time<Real>`, so the frame-time line echoed the fixed value. See the struck table below.
   Honest re-measurement is running with `bench3.sh` (no fixed clock, load gate, repeat runs).
4. **The preprocess caching patch has been compile-fixed** (17th system parameter folded into a
   `SystemParam`; `HashMap::get` reference) and is building. Its −3.2…−4.4 ms is still a
   prediction, and its render correctness is unverified.
5. **The horde test has never been fired.** `./stress.sh` is syntax-checked only.
6. **McCarran has never been benchmarked honestly.**
7. **Agents in flight:** `trees`, plus round-2 `water`, `terrain`, `shadows`, `gameplay-triage`,
   `smoothness`.

## THE RESULT — owner's challenge met (perf.sh, best/median of valid runs)
| Scene, enhanced + shadows, 1280×800 | Best | Median |
|---|---|---|
| Goodsprings | 4.70 ms — 213 fps | — |
| Novac | 5.50 ms — 182 fps | — |
| The Strip | 6.28 ms — 159 fps | — |
| McCarran (NCR tents) | 4.08 ms — 245 fps | — |
| **Zion Canyon** (Honest Hearts) | 4.41 ms — **227 fps** | 4.64 ms — 216 fps |
| **Big MT** (Old World Blues) | 3.02 ms — **331 fps** | 3.04 ms — 329 fps |
| **The Divide** (Lonesome Road) | 2.65 ms — **377 fps** | 2.65 ms — 377 fps |
| **Dead Money Villa** | 2.68 ms — **373 fps** | 3.60 ms — 278 fps |

Native 3024×1964 (base game): Goodsprings 4.94 / Novac 5.66 / Strip 6.47 ms. Night Strip
(22:00) 5.89 ms, Novac 07:00 (worst shadow case) 6.02 ms.

**CORRECTION 12:55 — the DLC rows above are not representative.** They were measured at each
worldspace's default start position. At Big MT's **densest** 5×5 window (grid (2,−4), 3,994 refs)
the same settings measure **16.67–18.32 ms = 55–60 fps** (three valid runs). The DLC numbers are
position-dependent and must be re-derived per position before anyone treats them as a scoreboard.
So the accurate claim is: **every base-game area measured holds 120+ fps at max settings; the
densest Big MT exterior does not.**

**Follow-on:** refs-drawn, not fill, is the next lever (3,994 refs vs Goodsprings' 1,948 for 3x the
frame time). See the engine-limits report: 29 of 40 OWB interiors lack room markers/portals and no
OWB interior has occlusion planes; the outdoor far plane is 400,000 units.

## Earlier scoreboard (bindless disabled, for comparison)
| Scene, enhanced + shadows | 1280×800 | 1920×1200 |
|---|---|---|
| Goodsprings | 7.62 ms — 131 fps | 7.79 ms — 128 fps |
| McCarran (`CampMcCarranNorth`) | 7.22 ms — 139 fps | — |
| Novac | 11.89 ms — 84 fps | 11.75 ms — 85 fps |
| The Strip (`TheStripWorldNew`) | 13.98 ms — 72 fps | — |

**Two of the owner's three areas already exceed 120 fps at max settings.** Novac and the Strip
do not, and the reason is specific: **Novac measures the same at 1280 and 1920 (11.89 vs 11.75
ms), so it is not fill-bound.** CPU/frame: Goodsprings 23.4, Novac 32.9, Strip 39.8, McCarran
22.1. The constraint in the slow areas is **serial CPU**, not pixels.

~~Earlier tables based on `NVF_FIXED_FRAME_TIME_MS` are void.~~ Cost model: fill is ~8.2 ms/MP
*when fill is the limit* — it is not, in Novac or the Strip.

## The queue — priority order (2026-11-17 15:45)

1. **Unlock the session and run the visual pass** (`VERIFY-NEW.md`). It is the only thing blocking
   every remaining visual judgement: the new Strip/Legion content, the Pip-Boy (VUI 2000 patch),
   the weapon feel, and the three shadowed cosmetic payloads (D11). `./display-state.sh` says which
   state the machine is in; `gate.sh` now names it in its skip line.
2. **Decide the two owner calls**: prerequisites (D9 — YUP, BraveNewWorld, CookCookTwo,
   SomeguySeries, Th3OverseerCore unlock six mods) and disk (D10 — the ten remaining large mods are
   15.6 GB against ~8.8 GB free; NMC Medium needs room too).
3. **Merge the eight records that ordering cannot fix** (`MERGE-PLAN.md`): 5 NPC, 2 `DIAL` `QSTI`
   unions, 1 `INFO` `CTDA` guard. Needs the writer to accept non-`REFR` records (≈3 h targeted);
   the rest of the 71 substantive rows are specific-over-general by design.
4. **Re-measure perf at native resolution** for the 96-plugin list (`PERF.md` has the 65-plugin
   sweep). CPU ms/frame is the comparable number while the session is locked; wall time becomes
   usable only when a frame is actually presented.
5. **Finish the script layer**: the one runtime gap (`ln_B42Optics.txt:319`) is with an agent; the 8
   remaining unknown names are declared nowhere in their own plugins and should stay warned.
6. **Feature gaps the audit ranked** (`MOD-AUDIT.md` §cheapest wins): MCM `*.json` menus (3 mods),
   `BaseObjectSwapper` (none installed), `.swf` menus (none installed — out of scope for a native
   renderer).
7. **Historical perf experiments** (`exp-preprocess-cache`, `exp-measure`, `exp-dynres`,
   `exp-smoothness`, `exp-shadows`, `exp-trees`) remain valid but are **superseded**: today's
   numbers show the modlist costs nothing measurable and the instrument, not the engine, is the
   open question (display lock / present regime). Re-read `PERF.md` before spending time on them.

## Progress log — appended as each item lands
- **19:40 Owner chose option 2: the GameView refactor** (only acceptable path). Slice 1 in
  flight: read-only `GameView` (Arc snapshot of player/quests/refs/globals/time/menu/events),
  `GameCommand` queue for mutating systems, first tranche of readers converted (mirror, HUD,
  tiles, dialogue, loading), simulation still on main so behaviour is identical and testable.
  Slices 2-4: worker owns Game, then physics/AI, then multi Update. Honest projection 10-12 ms
  (83-100 fps), not 8.33; the refactor is the only route left and the ceiling is unknown.

- **19:30 SimThread verdict: not viable without the GameView.** Stage A regressed in both
  schedules (off 15.18 vs on 16.33/16.4); the schedule revision alone hurt the off path and was
  reverted (patch kept as `simthread-revision.patch`). Stage B needs a read-only `GameView` and
  a command queue for 213 borrowers - a 4-6 week refactor, not a wiring job. **Best measured
  remains Strip 15.18 ms (66 fps) / Freeside 14.51 (69), all 157 plugins, native; gate PASS;
  launcher now sets 60 Hz + occlusion and installs that binary.** Present-thread screenshots
  hang, so `shot.sh` disables it for harness runs. **120 is not reachable with the levers
  measured so far; the decision is whether to commit to the GameView refactor.**

- **18:20 Best config measured: Strip p50 15.18 ms (66 fps), Freeside 14.51, overall 14.78.**
  Three findings: **the GPU probe costs 4-5 ms** (same binary 21.35 with, 16.27 without) so all
  probe-carrying numbers are void for performance; **the present thread is a real win**
  (16.27 -> 15.18 Strip); **SimThread stage A regresses** (15.18 off vs 16.33 on) and stays
  opt-in/off; **compute pool 7 beats 4** (15.18 vs 16.35). Sample: `run_scripts` now ~17% of
  main; the remaining 6.8 ms is spread. Profile build of this config in flight.

- **17:15 Owner: graceful degradation is the last priority.** The Mac mini (base M1, 8 cores)
  is the eventual test bed for it; the pool formula only has to avoid panicking until then.
  Compute-pool size is A/B-able (`NVF_COMPUTE_THREADS`) because it helps only parallel work
  (transforms, visibility, extraction, render prepare); the serial scripts/AI do not use it.

- **17:10 Thread baseline set by the owner: 10-core Apple Silicon** (not 8). SimThread budget:
  main 1 + render 1 + sim 1 + compute `cores-3` (7 on 10, 5 on 8) + async 2/io 1; the sim worker
  gets `QOS_CLASS_USER_INTERACTIVE` so it stays on a P-core. 8-core M1 remains the degrade floor.

- **16:50 With the 157-plugin scene the target is further: Strip p50 21.4-22.2 (46-47 fps),
  Freeside 17.6-17.8**, and **640x400 does not change the Strip** -> CPU-bound, GPU not the
  gate. A `sample` during the Strip: **394 of 1135 main-thread samples are in
  `script::run_scripts` (~35%)**; the new mods' scripts are what added ~5 ms. The parallel
  Update measured no gain (single 17.06 vs multi 17.42), its conflicts are on `Game` where the
  scripts live. **SimThread implementer in flight** (one-frame script pipeline, then
  physics+AI on the worker). Four-run median is the baseline: ~21.6 ms Strip.

- **15:20 Owner's second mod list installed — 11 mods, 17 files, 328 MB, gate PASS, 157
  plugins.** Vanilla Plus AO 94824; Animated Location Discovery 94822; Dynamic Encounters 97670
  (four required parts: base ScriptRunner scripts, INI, spawn tables, NV worldspaces);
  DM's Old Mormon Fort Open 96912; DM's NoVac 93549; DM's Freeside - Wish You Were Here 92578
  (MERGED 1.3 + NVMIM patch, since NVMIM is installed); Callville Bay 95714; Victims of the
  Fiends 95192; Improved OWB Skeletons 94029; Decent Rock Rubble 94161; Street Lamps 94186;
  Picket Fences 94271; Drowners 94317. ScriptRunner and `.gek` UDFs are implemented, so the
  script-based ones have a real path; Vanilla Plus AO's DLL feature does not apply (its MCM
  content does). **Load order indices unchanged: HonestHearts 2, GunRunners 5**, so the
  test-120 loadout FormIDs are still valid. Script: `add-mods-2.sh` (explicit file ids, URL
  encoding — the API returns raw spaces in CDN URLs).
- **15:19 Watchdog thresholds lowered by the owner's call: 4 GB warn / 2 GB hard** (was 8/4);
  LaunchAgent restarted, log confirms. Free space 21 GB after clearing an 11 GB
  `target-update` validation tree and the superseded probe binary.

- **14:20 THE GPU WAS DOUBLE-COUNTED.** The busy probe summed each command buffer's
  `GPUStartTime/GPUEndTime`; with 2-3 frames in flight the intervals overlap, so it reported
  exactly double. Merged: **5.96-6.24 ms a frame** (occlusion on, 60 Hz tick), not 12.8.
  **Every GPU figure in the plan that came from 12-15 ms is superseded; the GPU is not the
  wall, the main thread is.** Committed `149fa65a7` (probe merge + terrain layer skip).
- **14:40 The two levers, measured on one binary (walking route):** tick 120 -> 60:
  **16.69 -> 15.46 ms p50 (60 -> 65 fps)**, p95 24.95 -> 23.17. Occlusion does **not** move
  p50 (16.61) because the CPU is still above the ~6 ms GPU - exactly the model. GPU 5.96-6.24.
  Committed `ed1c1c489` (60 Hz clock + Hi-Z occlusion, flag-gated).
- **14:45 CPU program in flight:** one implementer on **parallel `Update`** (compute pool 6,
  ModelCtx split, transform filters, multi-thread executor), one on **extraction** (read-only
  asset extraction, held-cascade skip). Next after those: boundary (acquire/present off the
  render thread) and, if still above 8.33, the SimThread (scripts+physics+AI on a worker,
  +1 frame latency).

- **13:30 DISK EMERGENCY — 211 MB free.** `engine/target-check` on the laptop had grown to
  **23 GB** (debug artifacts from the test/check cycles; it was 4.8 GB in the morning).
  Deleted it plus ~1.3 GB of stale artifacts (`nvf-decode-*.json`, strip-test, perf-research
  downloads, two superseded 282 MB binaries, verify-mods-out) -> **25 GB free**. **No watchdog
  was running on the laptop** (only the mini had one); that is now fixed: `disk-watchdog.sh`
  installed as LaunchAgent **com.nvforever.diskwatch**, checks every 60 s, warns at 8 GB and
  kills cargo/rustc at 8/4 GB, logs to `disk-watchdog.log`, flag `DISK-LOW`.
  **New rule: before any build, `[[ -f ~/Games/NVForever-native/DISK-LOW ]] && stop`; after a
  laptop `cargo check/test`, remove its target dir; prefer the mini for checks.**

- **12:20** **Master plan written — `MASTER-PLAN-120.md`** (supersedes `PLAN-120.md`). Built
  from 16 investigations and 2 implementers. Verdict: **120 is reachable on paper, native
  1600x1000, no frame generation**, projected frame **~7.6–8.7 ms** if every stage lands:
  GPU 12.8 -> 6.5–8.3 (Hi-Z occlusion −2.5…−4.5, terrain layer skip, uber post, shadow
  Performance + far-cascade hold, slab 64->128, stagger bug, POM/aniso); main 15.4 -> 7.1–8.2
  (60 Hz gameplay tick −2.1, ModelCtx split, parallel Update 1.35–1.47x, mirror −3.0, extraction,
  boundary). Seven stages with gates and fallbacks (water→SSR, SimThread, one-frame script
  pipeline). Quick wins should reach ~12–13 ms (77–83 fps) in 1–2 weeks; the deep parallel
  work buys the last 4 ms; full program ~6–8 weeks. Investigators ruled out terrain, LOD,
  textures-as-content, animation, shaders, transform layout, extraction-off-thread, physics
  parallelism and the Neural Engine, each with numbers.

- **05:10** **The night's optimization campaign, and where it landed.** Seven read-only
  investigations (`RENDER-FINDINGS.md`) ruled out terrain (0.3-0.8 ms), LOD (0.1-0.3), textures
  (0.2), animation (0.4) and shaders (3-5), and found the frame is **main-thread bound**: in a
  `--features nvforever/profile` build the render thread waits ~12 ms for the main app and the
  render graph is 0.5 ms. Fixed the largest single item — the NIF mirror called `rig_names`
  (a String per bone) once per pending hold entry: `nif_mirror.keys` **3.79 -> 1.82 ms**, walking
  p50 **19.92 -> ~18.1 ms (55 fps)**, p95 27.1 -> 25.4. Added `--no-vsync` (an 18 ms frame sits
  on the 25 ms vsync slot: 40 fps presented while the engine renders 55), profile spans for the
  main/render boundary, and sub-spans in the mirror. Also decoded xNVSE `while`/`foreach`/`loop`/
  `print` (190/143/333/58 sites, 0 raw); `SD_RadiantInfinium` still rescans every frame because
  its scan-request global is never cleared by calls to NVSE-plugin functions we do not have, so it
  stays disabled. **Noise floor on this route is ~±0.4 ms p50** — a single 17.05 ms run did not
  repeat, so no claim is built on it. Commits: `bbd0507c3`, `8d8eeca61`, `e2f4de6c4`, `15ff50dec`,
  `7c749f90e`. Installed binary 05:05, **gate PASS, 150 plugins**.
- **05:10** **120 fps is not reached and is not a settings question.** To reach 8.33 ms the
  remaining main-thread work must shrink 2.2x: ~14.8 ms of `Update` spread over ~1000 systems,
  4.5 ms of NIF mirror, 3.9 ms of `prepare_windows`, 2.2 ms of extraction. That is system-level
  work (parallelism, per-frame caches, the script tick), not another graphics switch.

- **03:40** **The missing instrument already exists**: the engine has a span profiler
  (`NVF_PLAY_TEST_PROFILE=<s>`, `profile.rs`) that needs a build with
  `--features nvforever/profile` (Bevy `trace`). The plain release has no spans, which is why
  the 56 ms were unattributed. Added `profile-analyze.py` (ranks spans, prints hitches,
  scene/batches/changes) and `bench-profile.sh` (one profile launch on the same route).
  Added three spans to the **vendored `bevy_render`** (`pipelined_rendering.rs`), gated on
  `trace`: `extract.wait_for_render`, `extract.run`, `render.frame`, `render.wait_for_app`.
  They split main work from the cross-thread wait — the report's H4/H5.
- **03:35** Render investigation #1: the render **graph** is 0.51 ms p50, the spanned
  project work ~4 ms, so **~56 ms is unattributed**; main `Update` is single-threaded by
  policy, extraction runs on the main thread and blocks on the render thread, and the frame
  may be capped by that wait or by Metal swapchain acquire. Ranked candidates: submit path
  (2-5 ms), per-frame bind-group recreation (1.5-4), binned batch rebuild (1-3), main extract
  (1-3), material churn (0.5-1.5) — all medium confidence until the split is measured.

- **03:05** **Load-order defect: "154 plugins" was 146 loaded.** `nvf-env.sh` scanned only each
  mod's top level, so 8 enabled plugins living in FOMOD variant subfolders (`Base - Vanilla/`,
  `Patch - 2023Lite/`, `Standard Version/` ...) were dropped from `NVF_PLUGIN_PATHS` and never
  passed to the engine — including the whole **Strip Cinematic Lighting** suite. `SandyRoads.esp`
  had no file at all. Fixed by flattening the FOMOD-correct files to their mod roots
  (`Base - Vanilla`, `Lux Aeterna`, `Afterglow2023`, YellowGoodbye `Standard Version`), disabling
  the mutually exclusive `StripCinematic_2023.esp` and `StripCinematic_LightBright.esp`, the
  phantom `SandyRoads.esp`, and `StripCinematic_2023Lite.esp` (needs `The Strip - 2023 Lite.esm`,
  not installed). **Gate now fails when an enabled plugin has no file**; list is **150 enabled,
  150 files, 0 left out, PASS**. Consequence: the 19.2 ms walking profile was taken with 146
  plugins and no Strip lighting — it is being re-baselined.
- **03:00** Render investigation #5 (terrain/heightmap): **not a meaningful cost** — 0.3-0.8 ms
  per frame steady; 33x33 LAND cells built once per cell on the read pool, never per frame; height
  sampling cached on every per-frame path; navmesh has no LAND relation. Main avoidable cost is
  5 duplicate LAND decodes per cell at streaming time (est. 3-10 ms/cell, off-thread).

- **02:10** **The walking measurement, and the verdict.** One 75 s launch per configuration,
  the navmesh route in Freeside then the Strip, `NVF_PLAY_TEST_FRAME_TELEMETRY=60` gameplay
  phase, `player.getpos` proving 11,410 units of travel. 1600x1000: **enhanced MSAA 1 19.22 ms
  p50 / 26.0 p95 (52 fps)**, vanilla 20.27 (49), FSR quality 20.29, FSR performance 20.13,
  no sun shadows 18.29 (55), 1920x1080 19.72 (51). **The frame is CPU-bound**: 60 ms of
  processor time per 19 ms frame across 2.6-2.7 cores; enhanced is not slower than vanilla,
  FSR saves nothing, 1080p costs 0.5 ms. The renderer's preparation/submission is the cost and
  is uninstrumented in this build. **120 fps is not reachable by any setting** — 8.33 ms needs
  a 2.3x cut in that path, which is engine work. Full table: PERF.md, "PERF PROFILE".
- **02:26** `test-120.sh`'s `PICTURE` now matches the measured profile: `--graphics enhanced
  --msaa 1`, **FSR dropped** (it only softens at the same cost). `PLAYTEST-120.md` rebuilt
  around the walking table; the discarded rows stay at the bottom, marked.

- **01:20–01:41 (18 Nov)** **The rest of MODLIST-V3 installed in the background**: PsychorGames' 18
  animation mods, the 23-mod Liveliness/Strip-and-casino set, Flags HD, **Nova Arizona** (1.8 GB),
  **Charge's HD packs** (7.15 GB) and **NMC LARGE** (3 parts) as a swap for Medium. Every group gated;
  the run caught a real break — `Lucky38Reloadedv5_YUP_Patch.esp` needs YUP and was failing the whole
  list, so it is disabled. Final gate **PASS**, **155 plugins**, overlay **49 GB**, free **21 GB**.
- **01:45** **Precedence pass after the installs**: `AllClothingRetex2K` was losing to MUVAT2K (350
  files) — the very pack meant to supply the DM overhauls' `bale`/`zzjay` textures — and Tops Casino
  Restored, Clean Tops, two Liveliness signs/windows and Hidden Valley were losing to NMC/NVMIM.
  Named the specific content above the general texture packs in `mods.txt`: shadowed mods **14 → 9**,
  the rest being redundant variants (two extra staggering mods, two Lumen variants, a Tops duplicate).
- **01:50** **Owner's test prep in flight**: a loadout agent is building `test-120.sh` (level 15,
  SPECIAL 5s, Desert Ranger armour+helmet, AMR, 13 explosive .50, 10 stimpaks, 5000 caps, spawned at
  `FreesideExtNorthGate`) using `NVF_PLAY_TEST_GIVE`/`EQUIP` plus the console for level/SPECIAL; a
  performance agent is profiling with **walking** runs (one launch per configuration, 60–90 s) after
  the earlier static 8-second method was (rightly) rejected by the owner. The 120 fps target is
  measured against a **49 GB overlay**, so it is a harder question than before.

- **21:50** **Machine split, by owner request**: development and measurement move to the **Mac mini**
  (M1, 8 GB, headless, 38 GB free after deleting our own 38 GB of stale build trees: `~/nvf-feel`
  15 GB and the two `target/` dirs). The **MacBook becomes the playtest box**: it receives finished
  binaries only, and nothing runs on it while the owner works. The mini is being given space-free
  copies — `~/fnv-Data` (9.1 GB), `~/fnv-mods` (13 GB), `~/fnv-home-plugins.txt` — because macOS's
  old rsync splits remote paths on spaces. Guard rails: one heavy job at a time on 8 GB, disk
  watchdog at 5 GB, and builds stay `-j 4`.
- **21:52** **A converging run will never take the owner's Space or input again** (in progress): the
  window used to be created focused, so macOS switched Space and captured the keyboard/mouse even
  with `NVF_TEST_RUN_UNFOCUSED` set (that aid only keeps it *rendering* while unfocused). New
  `--window-unfocused` sets `Window::focused = false`, which never makes it the key window;
  `NVF_TEST_RUN_UNFOCUSED=1` implies it. Building on the mini.
- **21:55** **The "stretched" picture**: whole world, only in a large window, correct in a small one —
  consistent with macOS clamping the large window while the engine still renders at `--size`, i.e. a
  surface/projection mismatch rather than a camera bug. Cosmetic; fix is to take the projection
  aspect from the real surface size. Not on the critical path.
- **21:58** **Performance, measured cleanly** (1080p, unfocused, no compile running): vanilla MSAA4
  21.96 ms, MSAA2 20.37, **MSAA1 19.58**, **enhanced MSAA1 19.72**, enhanced MSAA4 23.29. So the
  enhanced picture costs **0.14 ms**; **4x MSAA costs ~3 ms**. The frame hovers just under 60 fps at
  1080p; the levers are MSAA 1–2 and the upscaler, not the lighting.

- **18:05** **Parallax landed** (`32e24f1e4`, local only): `_p.dds` confirmed as the height map
  (evidence: two vanilla NIFs name `_p` in the height slot and set flags 11/28; the IMPACT `IPCT`
  sets DODT Parallax with scale 0.5), wired at `engine/nvf-assets/src/nif_spawn.rs:926` with
  `depth_map`/scale/layers, a `parallax` graphics key (enhanced on, vanilla off), a settings row and
  7 tests. Conservative rule: only gray, same-size height maps are used; `255 - luma` because Bevy
  samples a depth map. Unverified in-game (no build then). Two **pre-existing** BC5 failures in
  `nvf-assets` on this Bevy version were confirmed on a clean tree.
- **18:10** **Pushes paused by a locked keychain**: the login keychain refused `git push` and macOS
  prompted for its password repeatedly. No SSH key is authorised on GitHub, `gh` is not logged in and
  no token is stored, so pushes cannot proceed without the owner. What was done: killed the stuck
  `git push`/`git-credential-osxkeychain` processes and set `credential.helper ""` **in this repo
  only**, so nothing prompts again. State: **remote `fork/features` = `1bda62481` (MCM); local HEAD =
  `32e24f1e4` (parallax)** — one commit ahead. To resume: click *Always Allow* once, or `gh auth
  login`, then `git push fork features`.

- **17:15** **MCM landed as code** (`1bda62481`): `crates/fnv-game/src/mcm.rs` (parse, translations,
  discovery through the mods layer with `mods.txt` precedence, read/write, handler invocation),
  `ModFiles::keep_written` so a value written by the menu is visible to `GetModINI` in the same
  frame, `engine/nvf-play/src/tiles/mcm.rs` (the pause-menu page, keys, switch) and a fixture with one
  control of every type. Tests: `fnv-game` **382 passed** (8 new mcm), `nvf-play` **1913 passed**
  (3 new). **Not linked**: the release build was killed by the disk guard, so nothing has drawn the
  page, no screenshot exists, `gate.sh` has not seen it. Finish with the commands in
  `FRAMEWORKS-PARITY.md`.
- **17:20** **Owner decision: disk is the constraint — code only.** No new textures and no release
  engine builds until space exists (D13). Free space 9.3 GB after every build tree was deleted.
  Consequence: the installed engine (`~/Games/NVForever-native/nvforever`, 16:53) is *behind* the
  branch by MCM and the parallax work; the branch is green in tests but the features are unrendered.
- **17:25** **New harness pieces, no build needed**: `display-state.sh` (awake/asleep/locked — the
  screen alternates), `visual-ab.sh` (renders six fixed scenes in the enhanced picture and reports
  per-scene pixel differences against a reference set), `fetch-visual.sh` + `visual-plan.tsv` (the
  ordered fetch list: LOD set ~100 MB first, then NMC 2.3 GB, Ojo 1.1 GB), `VISUAL-LIST.md` (their
  list vs ours: 52 installed, 42 missing), `VISUAL-FETCH-PLAN.md`. Also fixed `shot.sh` to resolve
  plugins through `nvf-env.sh` (it had the same `find`-order bug as the harness, so a screenshot
  could load a different `IMPACT.esp` than a player's start).
- **17:30** **Seen (enhanced picture, session unlocked)**: Goodsprings day and night, the Strip at
  night, Novac midday, Nipton, Goodsprings Cemetery at sundown, Red Rock Canyon at 17:00, Camp
  McCarran at noon, Freeside at 16:00. Pixel diff enhanced vs vanilla: 22 % (Goodsprings day), 18 %
  (night), 43 % (Strip night). The sixteen frames are in `/tmp/shots` and `visual-shots/reference`;
  the three in the Review pane are Red Rock, McCarran and Freeside.

- **16:40** **Why the pictures looked flat — answered.** The engine has a full `--graphics enhanced`
  preset (ambient occlusion, longer/finer sun shadows, bloom, sharpening, 16× anisotropic filtering,
  light shafts, water reflections) and **test runs default to the vanilla parity picture**, so every
  screenshot shipped all day was the deliberately-vanilla renderer. `graphics::PLAY_DEFAULT` was also
  vanilla (chosen for an old GTX 1050), so the owner's own play sessions were vanilla too. Changed:
  **play now defaults to enhanced**; test runs still default to vanilla, so parity checks are
  untouched. `play.sh` states it explicitly. Verified with frames in the enhanced picture.
- **16:45** **The owner's reference list analysed** (`~/Downloads/mods.txt`, 112 entries; report in
  `VISUAL-LIST.md`): **52 of 103 non-DLC entries are already installed**, 6 are archived only, 3 are
  framework rows, **42 are missing**. The look comes from NMC MEDIUM + Ojo Bueno + LOD packs + DM's
  location overhauls + **NVR (New Vegas Reloader)**, a whole replacement renderer, plus "Parallax
  Shaders" and "Real Time Reflections" — the last three are *renderer work*, not data, and are
  rewritten natively here (`FRAMEWORKS-PARITY.md`).
- **16:50** **Free-account download limit hit**: after ~50 files today the Nexus widget returns
  `download-url=#ERROR-download-location-not-found` for *every* file, small or large. The eight URLs
  captured just before it tripped were still fetched and installed (267 MB: Micro Clutter, Much
  Needed LOD, Classic Adobe Buildings, and four DM location packs). The big textures (NMC 2.3 GB,
  Ojo 1.1 GB, clothing 1.7 GB) wait for the limit to reset.
- **16:55** Installed the DM location packs — and **measured** what they need: Westside 30 missing
  textures (`textures\bale`, `zzjay`), Nellis 42, Jacobstown 5, Gun Runners 10; the packs are
  plugin-only merges whose assets live in the clothing packs we have not fetched yet. Novac's cell
  stayed clean (only the 2 known Dragbody textures).

- **16:05** **Clean native sweep on the 96-plugin list** (machine idle, 3 runs per scene, MSAA 4,
  3024×1964). CPU ms/frame — the display-independent column — Goodsprings **18.06** (65 plugins:
  17.95), Novac **19.89** (19.75), Strip **24.36** (25.87). So **24 more plugins cost nothing
  measurable**; wall times (4.96/5.66/6.14 ms best) are engine throughput because nothing presents.
  Method fix: the Strip needs `--world TheStripWorldNew --cell 0,0`; `--cell "The Strip"` yields no
  frames and `perf.sh` rejects it (that was my script's bug, not the game's).

- **15:55** **The last script gap is closed and installed.** `ln_B42Optics.txt:319` passes a fourth
  argument to `IsAnimPlayingEx` (documented as three); the vanilla editor drops surplus arguments, and
  ours only did so on a call line, not inside an `if eval` expression. Fixed (`3e14a7853`), engine
  rebuilt locally (9m06s, `target/` deleted again), installed. Measured on the new binary: **29 of 29
  Script Runner files run, 0 skipped** (was 28/29), gate **PASS**, plain start **96/96**, **0
  ERROR/panic** lines in the play log. One mod print is expected and harmless: a script asks for
  "ISControl Enabler plugin … 2.1 or higher" — that is a kNVSE DLL we do not emulate, and its
  behaviour is native here.
- **16:00** Committed the engine lockfile the loader work had left modified (`a495c0a82`: `fnv-vfs`
  → `fnv-install`, `fnv-game` → `tracing`), so a fresh checkout builds reproducibly.

- **15:40** **A harness bug found by a duplicate plugin name**: `IMPACTCompat/IMPACT.esp` and
  `IMPACTMain/IMPACT.esp` are different alternatives with the same name, and `nvf-env.sh` resolved
  by `find` order rather than `mods.txt` precedence — so the gate could test a different plugin than
  a player's start. Fixed (the resolver now mirrors `fnv_install::mods`: mods folder lowest, unnamed
  in name order, then `mods.txt` bottom-up so the top wins), verified `IMPACT.esp → IMPACTCompat`,
  gate PASS, 546/546 units. The Compatibility Edition is named above the main file (D12): its script
  autopatches modded weapons; the main file hardcodes 57 vanilla ones.

- **15:30** **The loader agent's closing report**, with two disclosures worth keeping: its
  acceptance plain start made the engine write `plugins.txt` once (five Data plugins appended
  **off**, no `*` added or removed — verified: 96 starred, 5 plugin lines off, 4 comments); and the
  **mini is now over-full and has two build trees** (`nvf-tex` 23 GB + `nvf-feel` 15 GB, 1.2 GiB
  free), violating `MINI.md`'s one-tree rule — it was offline by then, so this is recorded in
  `MINI.md` for when it returns. Its measured gains: archives **21 → 32** (11 from mods, 3,387
  files), `Config/` reachable for 38 mods/3,792 files, Script Runner 30 mods/186 files,
  AnimGroupOverride 5 mods/204 json, plain start **0 → 96** plugins.

- **15:24** **Soak on the rebuilt engine: clean.** 35,444 frames at 59.1 fps, 25 cells, 0 plugins
  left out, **0 swap-outs**, RSS 1.94 GB peak (settling to 164 MB as file-backed pages are
  reclaimed — not a leak, and not pressure). So the compiler and loader fixes plus `--weapon-feel`
  change nothing about stability at 96 plugins.

- **15:20** **Weapon-feel agent's closing report**: commits `e9c5618ae` + `6a92a0e0c`; on the mini
  before it went offline, 216 tests in `fnv-combat`/`fnv-vfs`/`fnv-install` and 37 in the
  weapon-feel modules passed (2 ignored: the benchmark and the real-file check); the acceptance read
  the real files through `Vfs::open_for_plugins_in` — all six B42 keys, **59 of 59** Viewmodel
  Recoil pattern files, `iWLMode Complex`, Smooth Ironsights 0 defaults. Cost from the first revision:
  +0.039 µs/frame and 0.77 ms at start to read 63 files; **not re-measured after the pivot/recenter
  keys** — treat as an estimate. Honest caveats it raised: `e9c5618ae` does **not** compile on its
  own (two of its fixes were folded into `7fc392c5c`), so a bisect landing exactly there fails; and
  the full engine suite at `6a92a0e0c` did not finish when the mini went offline (the local release
  build here is the compile evidence).

- **15:12** **The engine was rebuilt locally** (mini offline, 8m13s, then the 6.6 GB `target/`
  deleted — free space 8.8 GB) with the compiler and loader fixes plus `--weapon-feel`. Verified:
  gate **PASS** (96 plugins, 0 left out); plain start **96/96** (`verify-loader.sh`); `--weapon-feel`
  reads the live INIs (`b42inertia.ini` 0.6/0.4 → ×0.60/×0.40, Viewmodel Recoil limits 0.6–4.4,
  `iWLMode Complex`) and logs every value; and the **Script Runner executes 28 of 29 mod scripts**
  at that moment (`ln_B42Loot.txt` printed its version), the one failure being `ln_B42Optics.txt`
  line 319 (`syntax: unexpected 1 && ! Player.IsAnimPlayingEx…`) — since fixed, **29/29** on the
  15:55 engine.

- **14:40** **Script compiler closed the new gap**: braces after a call are its argument list,
  `testexpr` is a statement, a string may hold its line break, `GetVATSFrontAreaFree` was a missing
  base-game condition function, and `GameHour` was a **global var read as a call** (the plugin's
  header lists no masters, so the masters-only name table missed FalloutNV.esm's `0x38`; the shipped
  bytes even reference a dangling `0x5F000038`). Result: **546/546 units from source, 0 kept**,
  unknown 9 → 8, and the 8 are names declared in no script of their own plugin — warned, not faked.
- **14:45** **Disk crisis, handled**: a local build left a 9 GB `target/` while the overlay was
  13 GB — free space fell to **540 MB**. Deleted `target/` after taking the debug `fnvtool` from it
  (which is now the live tool and reports 546/546), free space back to **9.3 GB**. Lesson: a release
  build of the engine cannot run alongside a 13 GB overlay without a plan.
- **14:47** **The mini went offline** (ssh refuses; Tailscale last-seen minutes). The script agent
  had already built and tested locally, so its work is verified, but the **engine rebuild must be
  local** — started with a guard that kills the build if free space falls under 2 GB.

- **14:00** **Loader defects fixed and verified from this session** (commits `f80eb246d`,
  `7fc392c5c`, `6924975ff`, `5ceaaf3f3`): one resolver for the one-folder-per-mod shape; a start with
  no `--plugins` reads the home's list and each mod's files; masters are ordered before dependents;
  `fnvtool vfs order` names the mods layer. New `verify-loader.sh` runs the double-click path:
  **96 of 97 enabled plugins resolved**, the only failure being `WWP Cowboy Repeater.esp`, a nested
  `_temp` patch for a weapon mod that is not installed — removed; **96/96, PASS**. Gate with the new
  binary: PASS, 0 left out.
- **14:02** **The "display asleep" diagnosis was wrong**: the display wakes, but the session is
  **locked** (`CGSSessionScreenIsLocked = true`) and `screencapture` cannot read it, so nothing can
  present. New `display-state.sh` reports awake/asleep/**locked**, and `gate.sh` names the state in
  its skip line. Visual verification therefore waits on the owner, not on time.
- **14:05** **Dedup pass**: promoting FOMOD folders had left the originals in place — Helmet Overlay's
  `core/` (1.3 GB), JSRS's main folder (267 MB), Clean Vanilla HUD's two folders, plus `RobotsHD`
  (byte-identical to `Robots4K`, 40/40 files). Removed only after proving every file was present at
  the promoted root: **2.23 GB reclaimed**, overlay 14 → 13 GB, free disk 6.6 → 9.9 GB.
- **14:06 → 14:16** **Soak swap alarm: raised and retracted.** The 97-plugin soak reported 53,668
  swap-outs (839 MB), but a second `nvforever` (the plain-start acceptance test) was running with it.
  Re-run alone, same 96-plugin list, same binary: **0 swap-outs**, 35,936 frames at 59.9 fps, 25
  cells, 0 plugins left out, RSS 1.95 GB peak → 1.55 GB. So the number measured my own concurrency,
  not the modlist: **do not run a second instance during a soak**, which is exactly what the earlier
  perf-agent note warned about.

- **13:45** **Third wave and the disk line.** 9 more mods installed (The Inheritance and
  Headhunting need `SomeguySeries.esm`/`Th3OverseerCore.esm` and were removed). State: **187 mods,
  97 plugins, overlay 14 GB, 6.6 GB free** (later deduplicated to 13 GB / 9.3 GB free) — content
  work stops here (D10). Asset check over
  Goodsprings/Nipton/Freeside: **0 missing models, only the 2 known Dragbody textures**.
- **13:50** **Prerequisites are the new wall** (D9): five mods need masters that are not on the
  wishlist — YUP, BraveNewWorld, CookCookTwo, SomeguySeries, Th3OverseerCore. Size is no obstacle
  now, but YUP/BNW rewrite thousands of vanilla records, so installing them unasked would invalidate
  the conflict map. Archives kept for the four that only need a small master.
- **13:55** **Soak on the 88-plugin list: clean** (35,927 frames at 59.9 fps, 25 cells, 0 plugins
  left out, 0 swap-outs, RSS 1.91 GB peak → 1.48 GB). Conflict map now 71 `real-substantive` +
  34 `ambiguous-substantive`, dominated by specific-over-general overrides by design.

- **13:00** **The 5 MiB download wall is gone.** The app's own downloader stops at ~5 MiB, but the
  link it navigates to is a signed CDN URL (`files.nexus-cdn.com/...?md5=&expires=&user_id=`) and
  `curl` fetches it at any size — first test 5,666,257 bytes, exact size and SHA-256. New tools:
  `fetch-large.sh` + `large-urls.tsv` (capture the URL from the tab's network log after clicking
  "Slow download"). **36 of the 59 "blocked" mods fetched and verified (1.0 GB)**, 35 installed.
  The remaining 23 are the multi-GB texture/quest giants, held for disk, not permissions (D7).
- **13:05** **Second wave installed**: mod folders **144 → 178**, plugins **65 → 88**, overlay
  **6.4 → 8.9 GB**, gate PASS, snapshot `…-130414`. Three mods remain uninstallable for missing
  masters: Cook-Cook's Castle (`CookCookTwo.esm`), Legion Arena Expanded (`BraveNewWorld.esm`),
  King of the Ring (`SomeguySeries.esm`) — archives kept.
- **13:10** **Layout and duplicate fixes** (each measured, not assumed): Lively Joe and Friends was
  inert inside a FOMOD tree — promoted, now 287 records and 16 script units compiling (262/262 then;
  546/546 on today's list); FPS Weapon Lowering / Bullet Tracers / Iron Sights Aligned promoted out of variant
  folders; **Bullet Tracers' base plugin was a strict subset of the shotgun plugin's 21 `PROJ`
  records**, so both enabled lost 20 projectile edits — base removed, 0 lost; `AltHighGlowMoon`
  (Mojave Nights' high-glow option) now outranks its parent in `mods.txt` and contributes 9 files.
- **13:12** **SunnierSmiles: a wrong decision, corrected by measurement.** `ss-compare.py` decoded
  all 56 of its `DIAL`/`INFO` overrides: **25 change what the player hears**, so stripping them would
  have deleted the mod. What was actually damage: 4 INFOs carrying vanilla's text plus an added
  `IsPS3 == 1` guard (unplayable on PC). Those 4 were deleted from the plugin by
  `ss-remove-info.py` (round-trip proven byte-for-byte first; INFO 35→31, HEDR 80→76, 53/53 records
  still decode, backup kept). `ambiguous-substantive` 4→3, no feature lost. See `MERGE-PLAN.md`.
- **13:15** **Conflict truth after the wave**: 112 substantive rows, and they are *not* 112
  regressions — 58 are specific content mods overriding the general raider/faction overhauls by
  design (Jackals ×19, NCRCF ×12, treasure cells ×19, Factions Reloaded Legion ×8), 48 are CELL/LAND/
  NAVM placement and terrain, and the rest are the known merge list (5 NPC, 2 DIAL `QSTI`, 1 INFO
  `CTDA`, `REFR` `XESP`, `WRLD` flag). Written up in `MERGE-PLAN.md`.
- **13:18** **Audit found three loader defects that the harness hid** (`MOD-AUDIT.md`): plugin
  discovery (`fnv-install/src/plugins.rs`) reads only `mods/` top level, BSA mounting
  (`fnv-vfs/src/lib.rs`) looks only in `mods/*.bsa`, and the mod-files layer
  (`engine/nvf-play/src/script_input.rs`) uses the shared parent instead of per-mod roots — so a
  **plain start loads zero mod plugins**, and `Config/*.ini`, Script Runner and kNVSE
  `AnimGroupOverride` files in mod folders are unreachable. Our checks passed because they pass
  absolute `--plugins` paths. A subagent is fixing all three with tests and an acceptance run.
- **13:20** **Perf sweep classified** (`PERF.md`): the 4.5–6.4 ms wall times are engine throughput
  with **no display presenting** — not comparable to `baseline.tsv`'s 19–26 ms. The comparable
  number is CPU ms/frame: 16.0–18.4 (Goodsprings), 19.8–20.8 (Novac), 25.9–33.2 (Strip), against
  **18.7 / 19.6 base-only** — the modlist costs nothing measurable.

- **12:50** **The script layer is now complete for this list.** A subagent implemented
  `ySIGetTagTrait` (the only function the 65-plugin list called that the engine lacked) **and fixed
  a compiler gap**: a call's parentheses may span lines, which four `GeneralLightingOverhaul` units
  needed. Measured after the rebuild: **246 of 246 units compile from source, 0 kept as bytes,
  `unknown_functions: []`** (was 242/246 and one unknown). Commit `4249220de`. The GLO *picture* is
  still unverified (display asleep) — the scripts run, whether its lighting looks right is owed.
- **12:55** Committed the precedence feature (`mods.txt`, top wins) as `d95fe17c5`; it had been
  running on the desktop but was not yet on the branch. Pushed both to the fork.
- **13:00** Order experiments exhausted: moving `Papa Khan`/`IGotARite` last is the best order
  (21 → 19 substantive losses); putting FPGE last or the content mods before it is worse (32/34).
  The remaining losses are structural and are written up in **`MERGE-PLAN.md`**: 4 SunnierSmiles
  dialogue rows (fix by stripping its INFO/DIAL overrides), 15 FPGE-versus-content cell/world
  metadata rows (merge or accept), 2 rows where two mods blank the same navmesh (accept).

- **12:40** **Machine roles settled** (`MINI.md`): the mini is an **M1, 8 GB, macOS 15.7.1, ~27 GB
  free**, has **no game data** (`game_install: null`), and builds the current head in **13 m 25 s**
  cold (`~2 m` incremental) from `~/nvf-tex` (now 8.5 GB; one tree only). **This laptop has no Rust
  toolchain at all**, so the mini is the *only* builder, not a backup. It cannot test rendering
  without the game data; the cheapest headless-data lane is 265 MB (`FalloutNV.esm` +
  `Fallout - Misc.bsa` + `Shaders/`), the renderable vanilla lane ~4.1 GB. Nothing was copied.
- **12:45** Provenance map for reproducibility: `mods-provenance.tsv` (archive → sha256 → installed
  folder) matches **70 of 103 staged archives**; the 33 unmatched are the ones deliberately not
  installed (TTW, NVSE libraries, DLL-only) plus DLL-only installs with no assets to match.

- **12:00** **Nexus downloads cracked (partly): the app caps transfers at ~5 MiB.** Measured:
  4.34 MB succeeds; 5.67/6.3/7.3/8.0/12/15/22 MB fail with 0 bytes, matching the app's 5 MiB
  `files.get` limit; the API keeps download links Premium-only. Flow that works: file page →
  widget's "Slow download" (or "Manual" → dialog) → wait ~20 s → the file appears under
  `opencode-browser-client-*/file_*/`; `files.get` copies it locally. Result: **97 of 97 wishlist
  mods under 5 MiB fetched (69.9 MB), all verified** (SHA-256 where the API exposes one; 4 sizes
  differ only because Nexus rounds to KB; the 9 no-SHA uploads are size-consistent); the 59
  large ones (19.08 GB) are recorded in `WISHLIST.md` and `DECISIONS.md` D1.
- **12:10** **Wishlist plan** (`WISHLIST.md`, `queue-small/large.{tsv,html}`): 203 ids → 97 small,
  59 large, 34 already installed, 8 not applicable, **5 removed from Nexus** (85591, 83607, 67048,
  71072, 75856).
- **12:15** **Import in six gated batches** (`import-batch.sh`, log in `IMPORT.md`): overlay
  **81 → 144 mods, 31 → 65 plugins, 6.4 GB, gate PASS, 0 left out**. The gate removed two mods
  that cannot mount: Great Khans' Toughness (**needs YUP** — >5 MiB, so blocked) and Cook-Cook's
  Mask (**needs BraveNewWorld**). TTW-only, NVSE-library and UI-framework DLLs were skipped with
  reasons.
- **12:20** **Framework answer, measured on the new 65-plugin list**: 246 script units, **242
  compile from source**, 4 kept as bytes, and the **only missing function in the whole load order
  is `ySIGetTagTrait`** (JAM, via ySI). So the script API is effectively complete; the remaining
  gap is behaviour (animation/camera/physics), not functions. A subagent is adding the function
  and diagnosing `GeneralLightingOverhaul`'s 4 units that fail the source compiler (`kind: syntax`).
- **12:25** **Conflicts after the import**: 7,208 overrides, 346 mod-vs-mod, and **20 records lose
  real data** (was 8) — all order problems: `Mojave Raiders` beats Papa Khan's outfit and the
  IGotARite NPCs; `Strip Gamblers` beats FPGE's Strip world; `Mojave NPCs` beats Lamplight cells;
  `SunnierSmiles` still beats FPGE (the `IsPS3` INFO). Fix recorded as **D6** in `DECISIONS.md`:
  move the general mods earlier and `PapaKhan`/`IGotARite`/`FPGE` last, then re-measure.
- **12:30** **Soak with the pre-import list: three × 10 min clean** (35,925 frames at 59.9 fps,
  25 cells, 0 plugins left out, 0 swap-outs, RSS 1.27 GB peak settling to 1.15 GB). Visual pass
  for the new mods is written up in `VERIFY-NEW.md` (display asleep all night, so no pixels were
  claimed).

- **10:20** **Phase A perf baseline (native 3024x1964, 3 runs, throttling-checked).** With the
  modlist: Goodsprings 26.2 ms (38 fps), Novac 24.0 (42), Strip 25.2 (40), night 26.1 (38) at
  MSAA 4; **MSAA 1 is 18% faster** (21.6 / 20.8 / 19.5 / 21.4 ms → 46-51 fps). **Base game only:
  24.6 / 21.4 ms (41-47 fps) — the modlist costs essentially nothing.** The engine is the wall.
- **10:25** **RETRACTION: all frame-time numbers at or above 60 fps in this project's history are
  suspect.** At **320x200 the engine still reports exactly 16.67 ms** (60 Hz), and its own log says
  "present modes are not read on macOS" — so `--log-frame-times` does **not** uncap here, contrary
  to its help text. The earlier "155-245 fps scoreboard", the "2.1x bindless" figure and the MSAA
  probe's 16.67 ms were measuring the display. `perf.sh` now prints a CAUTION when a result sits on
  16.67 ms, and `baseline.tsv` keeps only the native-resolution numbers (which are below the cap and
  therefore real).
- **10:30** **Conflict map (A2) built** (`conflicts.py` / `conflicts.sh`, master-list-aware FormID
  remap): **298 records are defined by more than one mod.** Top collisions, winner = later plugin:
  Landscape Texture Improvements <-> FPGE **160**, FPGE <-> Little More Lamplight 45, Landscape <->
  Lamplight 38, FPGE <-> Simple Freeside Overhaul 34, FPGE <-> Afterglow 26, FPGE <-> Windows of the
  Mojave 18, FPGE <-> Strip Lighting 9, FPGE <-> Strip Trees 7. The WastelandNV persistent cell
  `0x000846EA` is won by NiptonTrainStation over **8** plugins. These are cell/record overrides, so
  one mod's changes are lost per record: **an order decision or a merged patch is needed** — this is
  the concrete form of "building on a bad base".
- **10:35** **Save/load PASSES under the 25-plugin list**: a new game saved through the pause menu
  (`Save 1`, 171,899 bytes, 93 changed references, thumbnail, 50 ms) and reloaded to Doc Mitchell's
  House. The existing `mactest` load failed only because my script split the path at its space;
  fixed.
- **10:40** New defect found: **LumenPatchChems' chemistry-set mesh references
  `textures\bale\clutter\lab\...` that no installed mod ships** — the Lumen patches expect a
  texture set we do not have. Marked for the next pass (remove the patch or find its texture file).

- **09:40** **NMC LARGE removed** (owner will download Medium): overlay 13 → **6.2 GB**, free
  9.2 → **19 GB**. Gate PASS, snapshot `20261117-053350`.
- **09:45** Stability research written up in **`STABILITY.md`**: of the community's canonical fixes,
  **11 do not apply by construction** (4GB patch, NVAC, heap replacer, mod-limit fix, crash logger,
  DSOAL, UIO, shader loader, console tools), **7 are behavioural** and worth auditing/baking
  (high-fps sim step, input, lipsync clock, BSA audio, region merge, script budget, save growth),
  and the big real win is **data** (YUP + Ultimate ESM Fixes) once the conflict map exists.
  Verdict on "port mods to Rust and inject into the retail game": rejected — it would mean running
  the 32-bit Windows engine, and Rust's safety stops at every hook's `unsafe` boundary.
- **09:50** Native module interface designed in **`PLUGINS.md`**: modules are Rust crates compiled
  into the binary behind flags, with a safe host API (data and typed events, no pointers), a
  versioned ABI, per-module `verify()` checks, and panic isolation. First milestones: API + a trivial
  module, then move `rain3d`, then `moonlight`/`clouds` behind it. Explicitly not a Windows-plugin
  loader and not a way to add `unsafe`.
- **09:55** Phase A tooling: `conflicts.py`/`conflicts.sh` (per-record owners, winner, and a
  mod-vs-mod / mod-vs-vanilla split, computed from each plugin's own master list so local FormIDs
  remap correctly) and `baseline.sh` (native-resolution, modlist-vs-base, MSAA 4 vs 1, through
  `perf.sh` so throttled runs are rejected).

- **09:20** Owner's next step: harden the base before importing more mods, then drive a **Nexus
  collection** through the API (free key: metadata and checksums yes, `/download_link` needs
  Premium). Plan agreed: order file → gate → manifest/snapshots → soak → batches of 10-15.
- **09:25** **Explicit precedence replaces alphabetical luck.** `mods/mods.txt`, one folder per
  line, TOP WINS; a folder not named there is indexed *below* every named one, in name order, so a
  newly installed mod lands at the bottom and cannot silently outrank a curated order. Implemented
  in `fnv-vfs` (`open_for_plugins_in`). Current file names AIO (beats LoadingScreens/MAPMO), the
  nine 4K Clothes packs (beat MUVAT 2K) and Hall Of Face (beats Improved Male Body's 12 shared face
  textures) — the three collisions the old order produced.
- **09:30** Harness hardened: `nvf-env.sh` (one load-order lookup, one overlay walk, one dedupe —
  the copies had drifted into a 7-minute-per-run `find` and duplicate masters), `gate.sh` (load
  order survives, frame renders, shadowed mods listed, sizes; exit 1 = do not build on it),
  `snapshot.sh` (freeze list+order+engine rev; restore/diff; the overlay content itself is not
  copied), `soak.sh` (RSS sampling + drift verdict + dropped-plugin count).

- **01:05** Disk audit (owner asked how the volume filled): ours is **15 GB of mods + 0.7 GB of
  tooling**; the space is `~/Documents` **96 GB** (`urban_hub` 69 GB), `/Applications` 29 GB, Apple's
  cryptexd staging 16 GB, Xcode iOS simulators 12 GB, `~/opt/homebrew` 11 GB, Claude VM bundles
  9.6 GB, `~/Downloads` 8.5 GB, Android SDK 5.9 GB, caches 4.9 GB. Removed **31 stale temp build
  copies (1.6 GB)** left by tonight's feature work; free space 3.1 → **5.2 GB**. The owner chose
  **not** to clean anything else (simulators, caches, Download installers, Claude VM, our
  screenshots) — recorded so a later session does not delete them unasked.

- **00:45** Applied the rule **retroactively**: deleted 76 archives (1.96 GB) whose mods are
  installed — chosen by an explicit installed-mod list, *not* by path coverage, because coverage
  calls the slide packs "installed" (AIO Upscales ships the same endgame/loading art). Kept every
  archive whose mod is not installed, plus all non-mod files. Free space **1.4 → 3.3 GB**;
  `~/Downloads` 12 → 8.5 GB; the overlay is untouched at 15 GB / 81 folders / 25 plugins.

- **00:25** **Installed the four big packs** (AIO Upscales, Posters Remade 4K, Creatures HD 82849,
  MUVAT 2K — 3.0 GB) and deleted each archive afterwards, as the owner asked; `modctl.sh` gained
  `install <archive> <Name> --delete` (`NVF_DELETE_ARCHIVE=1`) so the rule is the default for future
  installs. Extraction went straight into the overlay (no temp copy) to halve the peak: free space
  never fell below ~1.5 GB. Final: **overlay 15 GB, 81 mod folders, 25 plugins, 0 dropped, 1.5 GB
  free**.
- **00:30** Two precedence collisions from the new packs, reported not hidden: **MUVAT 2K shadows 40
  clothing textures** from the Clothes HD packs (name order, `M` after `C`), and **AIO Upscales loses
  53** to LoadingScreens/MAPMO. Both are one rename away from flipping.
- **00:35** `shot.sh`/`texture-coverage.sh` passed the four Courier's Stash masters twice (base list
  and now plugins.txt), which showed up as four "duplicate in load order" warnings; the load-order
  builder now dedupes by name.

- **23:55** **Audited Downloads against the overlay** with a new tool
  (`installed-from-downloads.py`: compares archives to the installed tree at asset-root level, so
  wrapper and FOMOD-variant folders do not matter). Of 144 archives, **39 were installed, 34 never
  installed**, 58 were not mods. Installed the **~300 MB small set** (26 folders: Lumen 2.0 + LLL +
  Essence + eight patches, Mojave Nights, high-glow moon, Elegant Sun, Freeside Signs, Casino
  Posters, Vault 13 Jumpsuit, Third Version, Windows To The Soul, Windows of the Mojave, Lucky 38
  Lights, Character Kit Teeth, Afterglow Neon, Glowing Ghosts, Cowboy Victor, Simple Freeside
  Overhaul). Load order **25 plugins, 0 dropped**; the four Courier's Stash packs had to be added as
  masters for `NeoClassicVaultSuit.esp`.
- **00:05** New confirmations by texture reads: **Freeside Signs 6/6**, Mojave Nights 8/10, Windows
  To The Soul 6/12, Elegant Sun 2/4, Casino Posters 2/10, Teeth 3/18. Redundant: **high-glow moon
  0/9, fully shadowed by Mojave Nights**; LumenPatchBeverages/Bottles shadowed by other Lumen
  patches. Not yet exercised: Lucky 38 Lights (interior not visited), **Lumen (mesh-only — the trace
  counts `.dds`, Lumen ships 181 `.nif`)**, Vault 13 suit, Windows of the Mojave.
- **00:10** Still not installed, for space: AIO Upscales 1.26 GB, Posters Remade 668 MB, Creatures HD
  (82849) 662 MB, MUVAT 403 MB. Free space **3.2 GB**.
- **23:25** Improved LOD Noise is **inert in this engine**: it replaces `textures\effects\noisemap.dds`,
  the engine's LOD noise is procedural, and after deleting the whole 1.5 GB LOD cache and forcing a
  rebake the file was never read — there is no reference to it in the engine at all. Little More
  Lamplight is **records only** here: its 17 lamp statics are placed in the visited cells, but its 4
  textures are Fallout 3 building windows and are never read; the night A/B could not separate the
  lamps from their own flicker.
- **23:30** Final pixel confirmations with the re-aimed scenes: **Fabulous New Vegas CONFIRMED** at
  the Welcome sign (0.94 / 3.56 % against a 0.01 / 0.05 noise floor) and **Clean Tops Interior
  CONFIRMED** (1.81 / 4.86 %, zero noise) once NMC stopped shadowing it. The sign packs' 0.000 at the
  Tops sign is a framing miss, not a mod failure: their files *are* read in the Freeside/Zion scenes.
- **23:35** Consolidated on one binary, `nvforever` (the build with all four fixes and the six
  feature flags), deleting three stale per-feature/trace builds; cleared the 1.5 GB LOD cache and the
  80 MB of invalid v1 artefacts. Free space went from 1.7 GB to **3.5 GB**; the disk, not the engine,
  is what limits this modlist now.
- **22:55** **Confirmation by texture reads, not only by pixels.** `texture-coverage.sh` ran 14 scenes
  with `NVF_TRACE_TEXTURES=1` (~4,000 textures read) and `modtexture-report.py` counted per mod how
  many of its files the engine served **from the overlay**: NMC 1317 of 5408 (24 %), Hall Of Face
  55/112, Improved Male Body 22/59, **Creatures HD 21/24 (88 %)**, **Clothes HD Workers 14/14**,
  Clothes Prewar 20/24, Gamblers 14/16, **Great Khans 6/6**, HDSignsPart2 4/12, StreetSignsHD 5/6,
  Billboards 7/37, Doctors 6/18, Robots4K 5/39, Kids 4/35, Kings 4/8, VariousSigns 4/14,
  Brotherhood 3/19, Unique 2/24, **Hectrol Duststorm 1/1**, **Papa Khan 2/2**,
  **Clean Tops Interior 1/1**, **Fabulous New Vegas 5/5** (at the Welcome sign), **Honest Hearts
  Signs 8/16** (Zion). Pip-Boy run: PopUpMessageIcons 13 files, VanillaUIPlus 5/16, LoadingScreens
  2, MapMarkerIcons 2, and one icon from each of CPIIconsItems/Weapons/Apparel — the packs are in
  use (only the selected item's icon is drawn).
- **23:05** Still **not exercised by any scene**, with the reason: ImprovedLODNoise (it replaces
  `textures\effects\noisemap.dds`, read when LOD is *generated* — ours is already cached),
  LittleMoreLamplight's 4 textures (buildings not in any scene; its lamps are records),
  RandomStuffHD's 9 (buildings not in any scene), TribalArmorRestored (needs the armour visible),
  VanillaBloodRemastered (needs damage), WeaponHotkeyIcons (0 even with the hotkey panel open: it
  is for JAM's wheel, which we do not have), CPIIconsReputation/DLC/Extension (need their screens).
- **23:10** **Harness performance bug**: `find` ran over the 12 GB overlay once per plugin, ~22 walks
  per shot, which is why a run took 7 minutes instead of 7 seconds. One indexed walk now; both
  scripts fixed.
- **22:20** **Mod precedence is alphabetical, and it was hiding mods.** The overlay indexes one
  folder per mod in name order, later winning. Consequences: the old **Consistent Pip-Boy Icons
  v4 (1098 files) shadowed all five v5 packs** (783 paths), **NMC shadowed Clean Tops Interior and
  HD Signs Part 2**, and `HallOfFace` lost 12 files to `ImprovedMaleBody`. That is why several
  A/Bs measured exactly 0.000. Re-named so precedence matches intent: **`00 NMC`** (base overhaul,
  lowest) and **`A ConsistentPipBoyIcons v4`** (so the v5 packs win overlaps and v4 fills its 315
  unique paths). New tool `overlap-report.py` prints, per mod, how many files it *supplies* and who
  shadows the rest; after the renames every specific pack supplies all its files and v4 supplies
  315, NMC 5409 of 5436.
- **22:30** Second tool `modtexture-report.py` + `texture-coverage.sh`: run scenes with
  `NVF_TRACE_TEXTURES=1` and report which of each mod's files were actually read and from where —
  confirmation by file usage, independent of spotting a 4K sleeve in a screenshot.
- **22:35** **Pixel verdicts so far** (mod on/off, `--no-overlay`, time frozen, noise floor
  measured): NMC landscape **CONFIRMED** 15.8 mean / 59.5 % of pixels (noise 0.12/0.30), NMC Novac
  **CONFIRMED** 15.5/51.2, Landscape Texture Improvements **CONFIRMED** 1.78/2.73, Papa Khan armour
  **CONFIRMED** 0.095/0.26 with a zero noise floor, Strip palm trees **CONFIRMED** 1.10/0.14,
  Strip lighting at night **CONFIRMED** 3.30/4.39, Vanilla UI Plus **CONFIRMED** 1.01/1.74 (earlier
  run). Still scene-gapped: the sign packs (first camera faced the Freeside wall), the Strip
  robot/gambler scenes (camera inside geometry), Nipton station exterior. Re-aimed from the data:
  the Tops sign at (-1439, 4640) for the sign packs, a placed Securitron at (-640, 2816) for Robots
  4K, `TOPSCasino` for the gambler/face/body mods, and the **NewVegasWelcomeSign** at
  (-20698, 79530) for Fabulous New Vegas.
- **22:40** Two "failures" are confirmations: `NiptonTrainStationInterior` and `HiddenValleySim`
  exist **only when their mod is installed**, so the off-run has no such cell to photograph. The
  scene is supplied by the mod.
- **22:45** Pip-Boy icon packs: traced at the right layer — the item icon is drawn through
  `Pictures::own_sized`, and since the overlay fix it resolves `source="loose"` to the pack's file.
  Instrumenting the *menu* path (`picture_sized`) had missed it entirely.
- **22:05** **The overlay was never mounted as an overlay — the biggest measurement bug yet.**
  The mods folder holds one folder per mod, and `index_loose` indexed the *mods folder itself*,
  so a mod's `textures/…` was registered as `mods/<Mod Name>/textures/…`, a path no asset asks
  for. Plugins were still found (by name), so mod *records* loaded and mod *assets* silently did
  not. Evidence: `NVF_TRACE_PICTURES` on the 10mm pistol icon showed
  `source="Fallout - Textures2.bsa" loose=None` while the icon pack's file sat at exactly that
  path. **No texture or mesh mod has ever been applied in this project**; every "0% change" in
  the first matrix was measuring that, and the one real result (Landscape 0.86%) is a records-only
  mod. Fixed in `fnv-vfs` (each mod folder is its own root, later folders winning by name);
  after the fix the same trace says `source="loose"`. Commits `dc114e85b`, `c49dd9a5a`,
  `a3d9d8fac`, pushed to the fork.
- **22:10** Two more engine bugs found on the way, both fixed and committed: a **`--data` run
  ignores `plugins.txt`** (base game + DLC masters only, `--plugins` required), so the first A/B
  matrix had no mods loaded at all; and **an overlay plugin given by path could never load** (the
  engine kept the path as its name, so its masters looked missing — `open_plugins` now names a
  plugin by its file name).
- **21:00** **A/B matrix v1 result was meaningless and is discarded**: a `--data` run loads the
  base game and DLC masters only — NVForever's `plugins.txt` is read only for a player's start (no
  `--data`) — so **no mod was loaded in any shot**. Every "NO VISIBLE CHANGE" from that run says
  nothing about the mods. `shot.sh` now passes the whole load order with `--plugins` and counts
  left-out plugins in each log.
- **21:05** Found while fixing that: **an overlay plugin given by path could never load** — the
  engine kept the path as the plugin's name, so every master it named looked missing
  ("plugin /…/IntoTheValley.esp left out: … requires master IntoTheValley.esm"). `open_plugins`
  now names a plugin by its file name (`world.rs`).
- **21:10** `--cell <interior>` works for base-game interiors (`TOPSCasino`, `4BRRCPapasCabin`) and
  failed for mod interiors only because their plugins were not loaded — same root cause.
- **21:20** **22 new texture mods installed** (no DLLs, no plugins — pure DDS drop-ins):
  Fabulous New Vegas, Random Stuff HD, Various Signs HD, HD Signs Overhaul Part 2, HD Signs Part 3,
  Street Signs HD, Billboards HD Remade 4K, Honest Hearts Signs HD, Vanilla Blood Remastered,
  Hectrol Duststorm HD, Hall Of Face, Creatures HD (75099, meshes+textures), Robots 4K, Improved
  Male Vanilla Body (FOMOD: `00 - Main` promoted), and nine Clothes HD 4K packs (Khans, Kings,
  Workers, Gamblers, Brotherhood, Doctors, Unique, Kids, Prewar). 5.1 GB.
- **21:35** **NMC LARGE installed complete** (parts 1+2+3, 7.2 GB at `mods/NMC`), each archive
  deleted after extraction as agreed. Extraction filled the volume once mid-merge (part 3); recovered
  by moving files (rename, no extra space) instead of copying, and by deleting rsync's partial
  `.fm*` temporaries. `mods/` is now **12 GB**, free space **~4 GB**.
- **21:40** **Deferred for disk**: Base Game Endgame Slides (360 MB) and DLC End/Intro Slides
  (718 MB) — visible only at the end of the game. TTW Loading Screens skipped (TTW-only).
- **21:45** New scenes for the texture batch, from the data: Freeside gate `-3,27` (signs, Kings),
  El Dorado Dry Lake `7,2` (fire ants), the Strip `0,0` (43 Securitrons, 33 gamblers, 66 NCR),
  Red Rock `-20,17` (Great Khans), `4BRRCPapasCabin` (faces).
- **19:05** **Installer bug, and it silently voided six texture mods**: `modctl.sh` treated a
  single top-level folder as a wrapper and copied its *contents* to the mod root. For an archive
  whose only root is `textures/`, that strips the `textures/` level, so every file lands one
  directory too high and the engine never asks for it. Affected and **reinstalled**: the six
  Consistent Pip-Boy Icons v5 packs, Consistent Pip-Boy Icons v4, Clean Tops Interior, Loading
  Screens, Original Tribal Armor Restored. `modctl.sh` now refuses to unwrap an asset root and
  warns when an asset folder (`interface/`, `dungeons/`, `dlc03/`…) sits at a mod root.
- **19:10** **Second instrument bug, in `verify-mods.sh` v1**: it wrote `on.png`/`off.png` for every
  scenario, so when a run *failed* the previous scenario's frame stayed on disk and got diffed.
  That is how CleanTopsInterior "confirmed" at exactly ImprovedLODNoise's 0.07 % — and the Tops
  scenario was invalid anyway: `--cell INTTopsCasino` does not exist (it is an audio marker); the
  cell is **`TOPSCasino`**. **All five earlier mod "CONFIRMED" verdicts are retracted** and are
  being re-measured.
- **19:12** Harness v2: per-scenario filenames, every frame through `shot.sh` (deletes the file
  first, rejects anything under 250 KB as the black-frame ghost, retries), and **three frames per
  scenario** — mod on twice (noise floor), then off. A mod is CONFIRMED only when the effect
  clears 4x the measured noise.
- **19:15** **The noise floor is exactly 0.000 once `--time-scale 0` is set.** Two runs of one scene
  differed by 0.13 % mean before, because wind, clouds, water and walking NPCs all run on game
  time; frozen, the renderer is bit-identical. Measurement is now exact rather than statistical.
- **19:20** `--play --menu` and `NVF_PLAY_TEST_PIPBOY` + `NVF_PLAY_TEST_SHOTS` give **menu and
  Pip-Boy screenshots without a human at the keyboard** — the UI mods are verifiable after all.
  `NVF_PLAY_TEST_GIVE` stocks the inventory so icon packs have something to replace.
- **19:25** **Scenario coordinates, from the data rather than from guessing**: Tops interior
  `TOPSCasino`; Nipton station interior `NiptonTrainStationInterior`, exterior grid `-1,11`
  (x -792, y 45316 — not beside Nipton town, which is `-8,-23`); Papa Khan in `4BRRCPapasCabin`
  at (339, 200, -62); Great Khan Ritemaster (IGotARite) at grid `-20,17` (-81799, 69419, 4256);
  Into The Valley in `HiddenValleySim`; Strip cells: palms at (1000, -2900) in `0,-1`, lamplight
  placements in `NorthVegasSquare` (-3,28) and `CampGolf` (7,15).
- **19:30** **Strip Palm Trees is a patch pack, not a mod**: seven of its nine plugins need masters
  that are not in the archive (`Simple Open Strip.esm`, `The Strip - 2023.esm`, `d20Strip.esm`,
  `Expanded Strip Entrance.esm`). Only **Gated** and **Extra Trees and Lights** are self-contained;
  installed **Strip Trees Gated.esm**. The engine dropped the Open variant correctly with
  "master … is missing" — the load-order guard works.
- **19:32** **Weapon Hotkey Icons ships only compatibility patches** (`JustAssortedMods.esp`,
  `JustWeaponHweel.esp`) — for mods not installed. Its 225 textures are for a hotkey wheel we do
  not have; plugins disabled. Installed, inert.
- **19:35** Pip-Boy icon packs **are** drop-in by path (Items 244/252 files exist in the vanilla
  BSAs), yet a planted magenta texture at the icon's exact path did **not** appear on screen, and
  the game's only `.tai` atlas does not list item icons. So the icon is read from somewhere else;
  instrumented `Pictures::picture_sized` with `NVF_TRACE_PICTURES=1` (path, source, loose path) and
  building it, because three picture-level experiments were inconclusive.
- **18:30** **Feature verification with a live display.** Moonlight: a night frame that was black
  in the baseline is now **lit** (cool moonlit terrain, readable house, stars) at 22:00; cost
  measured 5.47 → 5.38 ms best (nil). 3D rain: streaks visible across the frame; 20.83 → 20.73 ms
  (nil). Cloud shadows: 2.81 % of pixels change; nil cost. **Cloud upgrade failed at runtime**:
  `sky.wesl:94 c.rgb = mix(…)` — **WGSL forbids assignment to a swizzle**, so the shader module
  never built (nine errors, the pass silently did nothing). Fixed to
  `c = vec4(mix(…), c.a)`, branch `exp-clouds` updated (`177acfb73`), rebuilt, re-verifying.
- **18:35** The one black frame in the moon pass was **not** the feature: two re-runs gave 1.6 and
  1.7 MB with zero errors. Throttle ghost, sixth time.
- **18:40** Lesson worth keeping: `cargo build` cannot validate WGSL. **Three features tonight
  compiled as Rust and were broken at runtime** (clouds shader, the knight patch, the loaded-set
  test target). Rust compiling is not evidence a feature works.
- **16:40** **11 more mods installed and loading**: Clean Tops Interior, A Little More Lamplight, Papa
  Khan Armor Restored, Original Tribal Armor Restored, Improved LOD Noise, Restored Nipton Station,
  I Got A Rite, Into The Valley, Vanilla UI Plus, MAPMO, Functional Post Game Ending. Twelve plugins,
  load order written masters-first (`*IntoTheValley.esm` before `*IntoTheValley.esp`). Engine:
  **25 cells, 1,076 frames, 0 errors, no missing masters.**
- **16:45** Three install defects fixed in `modctl.sh`/by hand: **`.rar` installed empty folders**
  (7z has no rar codec — now uses `unar`); `IntoTheValley`'s `.esp` was registered before its
  `.esm`; **FPGE and VUI+ are FOMODs** whose payload sits in variant folders (`files/Main Files/`,
  `D E F A U L T/`) and had to be promoted to the mod root. FPGE's ten compatibility patches
  (AWOP/TTW/YUP/Uncut) are installed but **disabled** — those mods are not present.
- **16:50** Skipped as DLL-only (no payload that can run): MoonlightNVSE, Cloud Upgrade, 3D Rain,
  High Res Local Maps. The first three are **the features rebuilt natively tonight**.
- **16:52** Mini disk audited and the owner chose **do nothing**: 33 GB free; the big occupants are
  `~/Desktop/wii` **36 GB**, `~/Music` 25 GB, `~/Library` 15 GB, `/private/var/folders/tk` 6.7 GB —
  ours is 3.8 GB. Not a Fallout problem.
- **16:55** Display came back: feature verification (`verify-features.sh`) running — off/on
  screenshot pairs plus cost A/Bs for moonlight, 3D rain and clouds.
- **16:45** **3D rain verified at unit level**: 5/5 tests pass — camera-relative wrapping
  (`wraps_stay_in_the_box`), weather gating (`only_a_precipitating_weather_rains`), staying lit
  through a weather transition (`a_change_keeps_the_rain_until_the_end_fade`), the procedural
  atlas (`the_atlas_has_both_halves`), and splashes capped per step
  (`rain3d_impacts_wait_for_a_step_and_stay_capped`). Binary built; flags verified
  (`--rain-3d`, `--rain-3d-density 0..2`, cap 8,000, weather model suppressed but its sound kept).
- **16:50** **Moonlight** built; logic proven from the log (`moonlight: a moon light from the
  three_wan moon, 0.85 of the weather's night sunlight`). Visual + perf gates blocked on a display.
- **16:55** Cloud shadows + cloud upgrade patched together cleanly; building.
- **17:10** **Cloud shadows did not compile**: `E0499 cannot borrow ctx as mutable more than once`
  at `cloud_shadows.rs:444` — the render pass holds the encoder borrow while `span.end(ctx…)` runs.
  Fixed by scoping the pass in a block before closing the span (the AGENT could not have caught
  this: it may not build). Built after the fix.
- **17:12** Three feature branches **pushed**: `exp-moonlight` (`89c8a6e`), `exp-rain3d`
  (`23909ea`), `exp-clouds` (`581c2ef`). Each is default-off and carries its report under
  `notes/`; visual and perf gates remain blocked on a live display.
- **16:25** `moonlight` implemented (`sky.rs` + `main.rs`, 322 lines): a **second DirectionalLight**
  from `sky.moon_dir_at()` — the moon disc's real place — coloured by the weather's night sunlight,
  scaled by a phase share `(1+cos(2πp/8))/2` so a new moon gives nothing and a full moon the most.
  The entity is **despawned, not hidden**, when it has no strength (the `player_body.rs` shadow-view
  lesson), and at `--moonlight 0` (default) nothing is created, so parity is bit-identical. Moon
  shadows are a **separate** sub-option (`--moonlight-shadows`): one cascade at 3,000 units, since
  Bevy builds per-light shadow views and cannot share the sun's. Building in an isolated tree.
- **15:40** **Mods installed** into NVForever's own overlay (`~/Library/Application Support/NVForever/mods/`), never into the game folder: Consistent Pip-Boy Icons v4, Pop-Up Message Icons, Landscape Texture Improvements (base plugin only — its YUP/AWOLP/NVLORR/TTW patches were **not** enabled, they need masters we lack), plus two not on the owner's list: NightkinNeil and Sunnier Smiles. `modctl.sh` written and self-tested (install/list/plugins/remove, DLL detection).
- **15:45** NMCs LARGE is **Part 3 of 3 only** in `~/Downloads` — the first two parts are missing, so it is not installed (a third of a texture pack looks worse than none). Owner needs parts 1–2 if they want NMC.
- **15:50** **First modded screenshot came back BLACK (16 KB)**, exit 0, zero errors. ~~Bisecting:
  mods off vs only the Landscape texture plugin.~~ **RESOLVED 16:05: not the mods.** Every
  configuration renders 1.9 MB when run cleanly — Landscape+Nightkin, Landscape+Sunnier, all
  three, all three again, and no mods at all. The black frame was the unfocused-window throttle
  again, despite `NVF_TEST_RUN_UNFOCUSED`, so that aid is not fully reliable for screenshots and
  every screenshot verdict needs a repeat. Mods stay installed.
- **16:10** Mods verified working: with the landscape plugin enabled the frame differs from
  unmodded by **0.18/255 mean, 0.61 % of pixels** — the expected effect of a mod that *fixes
  landscape texture assignments* rather than shipping HD art (its archive contains **0 dds files**,
  only four ESMs + a FOMOD; Biggie404, group "Bug Fixes"). Performance identical with and without
  it (20.94 vs 20.93 ms in the same display slot).
- **16:12** Three agents rebuilding the extender-plugin features natively (no Windows shims):
  **moonlight** (a second directional light from the real moon), **3D rain** (camera-relative GPU
  rain volume + splashes), **cloud shadows + cloud upgrade** (weather-driven cloud shading and
  better cloud rendering). All default-off so parity survives; heat haze dropped by the owner.
- **14:55** `getinchargen` **verified**: 49 fnv-script + 194 fnv-game tests pass, both opcodes in
  both states (`24cd6c5`, pushed).
- **15:00** `gra-fixes` staged (`831e84dd6`, pushed): `in_list` now uses the merged list view
  (`functions::list_members`) so `AddFormToFormList` additions count — the same view `IsInList`
  already used — and type-3 challenges apply `SNAM` to the victim (marked `[hypothesis]`: no
  base-game type-3 challenge carries it). New tests in `tests/challenges_lists.rs`, registered in
  `tests/main.rs`. Base game unchanged by construction. Not built yet.
- **15:02** Knight fix rebuilt with its corrected test and the two production defects fixed;
  unit tests + end-to-end log check running.
- **14:40** `dense-refs` **corrects the premise again**: Big MT grid (2,−4) is **reference/instance
  bound**, not fill — the window has **no water** (every cell `water_height = f32::MAX`) and **no
  trees** (0 of 3,994 refs), the same post chain runs Goodsprings at 5 ms, and **55 % of refs are
  >8,000 units out with 2,830 in the third shadow-cascade band** (enhanced stretches cascades to
  12,000, `graphics.rs:329`). So it is refs × shapes × views.
  **And a methodology bomb**: occlusion culling is gated behind an off-by-default measurement flag
  (`rooms.rs:338-360`) **and** `cull` looks only for `PlayerCamera`, which exists only with
  `--play` (`rooms.rs:498`) — so **every benchmark tonight ran with occlusion disabled**. All area
  numbers are no-occlusion worst cases (comparable to each other, but not to a real play run).
  Also: `draw_distance.rs:107-111` returns **no range at all** at the 100 % default, trees are
  outside that query entirely, loaded cells are permanently cut from distant LOD (`lod.rs:642`).
  Ranked plan: Hi-Z (12 lines) → structure LOD from the game's own object-LOD segments
  (−3…−6 ms, 1,706 refs) → authored occlusion planes → a per-window ref budget. Predicted
  17.0 → ~10.0 → ~8.5 ms. Agent commissioned for O1+O2 (planes for any camera, path exposed).
- **14:45** `loaded-set` **verified**: 4/4 tests pass, including the `GetInGrid` parity shim
  (`587484280`, pushed). First correctness fix to clear every gate.
- **14:25** `loaded-set` follows a pattern I should have checked earlier: this crate declares **every
  test target explicitly** in `crates/fnv-game/Cargo.toml` (`[[test]]` entries), so the agent's new
  `tests/loaded_area.rs` would **never have run** — `cargo test --test loaded_area` listed the real
  targets and nothing else. Registered it on the branch (`3c6cead3f`); test running.
  Generalisation worth remembering: a new test file in `fnv-game` is invisible until it is listed.
- **14:27** `getinchargen`: `0x127C` is **not a missing function** — it is an older opcode for
  `GetInCharGen` (canonical `0x127F`), proven from OWB SCPT `0x010154E8`: the `SCTX` source says
  `If ( GetInCharGen == 1 )`, the matching `SCDA` carries `0x58` + u16 `0x127C`, and the script's
  line/statement counts agree (19/19). The catalogue now lists both, canonical first, and the VM
  registers the alias to the real `Game::player.in_chargen` flag.
- **14:05** `dlc-gunrunnersarsenal`: 630 new forms; **no new subrecord kind or flag** vs the base
  game — the real risk is **overrides**, and five of them silently change base-game combat data
  (`TimeBombExplosion` 150→300 dmg, Nuka-Grenade burst 500→350, three WEAP fire rates, 14 ammo
  FLSTs, 5 vendor sacks, 10 INFOs with embedded scripts), so any base-only capture is invalid
  whenever GRA loads. Four concrete bugs: (1) **fixed-vendor GRA stock never reaches barter** — 17
  prefilled `NVDLC05VendorContainer*` refs are moved/owned by the setup quest but `menu.rs:295-301`
  only resolves XMRC/`SetMerchantContainer`; (2) **"Even a God-King Can Bleed" ignores `SNAM`**
  (`challenges.rs:198-214`), counting any head cripple with a throwing spear; (3) **challenge
  filters ignore script-added form-list members** (`in_list`, `challenges.rs:142-144`, reads
  `data.form_lists` not `list_members`), so a GRA 12.7mm SMG kill can't count; (4) **mod-menu cards
  blank** for projectile-speed/regenerate-ammo mods (`item_mod.rs:444-457`). Agent commissioned for
  (2)+(3).
- **14:08** Commit hygiene repaired: a shared working tree had three agents' edits and I committed
  them together by mistake. Split into `exp-shipped-bugs` (`d23e5f4`, 3 files), `exp-getinchargen`
  (`24cd6c5`, 13 files), and `exp-loaded-set`; all pushed.
- **14:10** `fix-shipped-bugs` v2 root cause: the test fixture wrote the `CTDA` actor-value
  parameter as **u16 (2 bytes)** where the schema says 4, so the 26-byte condition failed to decode
  and the PERK parser left `conditions = None` — which is also why the *production* run logged
  nothing. Two real defects surfaced with it: the matcher required `ArgValue::Enum` (numeric
  representations never matched) and there was no FormID fallback when an override drops the EDID.
  Verified against the real records with `fnvtool`. Not yet re-tested.
- **13:55** `spot-shadows`: **premise corrected — no `LIGH` in any of the ten masters sets `Spot
  Light` or `Spot Shadow`.** All 731 records use only Dynamic / Flicker / Flicker Slow / Pulse /
  Pulse Slow. So the engine discards no vanilla data; the feature is a mod hook, not a parity fix.
  Implemented correctly for that role: `--spot-shadows <n>` default **0**, and at 0 the selector
  system is not even scheduled (pixels and logs identical). Hard ceiling 8, nearest-N with 10 %
  hysteresis, 16 MiB VRAM per spot. **Higher-value finding alongside it**: the light spawn path
  ignores reference rotation, so spot cones point at game +Y instead of where the record says — a
  real bug on data that does use spots. Patch isolated to 3 files, applies to `0578e897c`.
- **13:45** **Horde test WORKS** with the correct base form `CrDeathClawBaby`. 30 creatures
  placed and fighting in Novac, enhanced + shadows, 1280×800: `actors 24 → 55`, dynamic bodies
  `26 → 81`, bodies awake `21 → 59`, refs drawn `3772 → 3980`, **frame mean 10.68–12.69 ms
  (≈79–94 fps)**, worst frames 37–142 ms. So mass AI + explosions costs roughly 2x the idle frame
  in that scene — and the tail is where it hurts, exactly as the smoothness report said. The
  stress conditions (`bodies awake`, `actors`, `projectiles`, `ragdolls`) are the right ones and
  can be asserted in a future scenario.
- **13:35** **Zion measured at its dense spot**: The Narrows (`--pos 6819,31133,5223`) is
  **20.96–21.77 ms = 48 fps** (3 valid runs), confirming the Honest Hearts audit's 12–21 ms
  prediction at the top end. The *default* start gave 16.75 / 21.05 / **5.40** ms across three
  runs, so Zion's score depends entirely on where you stand. **DLC areas therefore do NOT all pass
  120 fps**: Zion Narrows ≈48, Big MT dense ≈60; base-game areas all do.
- **13:36** `dlc-deadmoney`: **`BabyDeathclawDT` is a spell**, not a creature (`SPEL 0x0012B893`,
  applied via `SPLO` to `CrDeathClawBaby` `0x000E5850`) — the horde test was asking the aid to
  place a spell form. That retracts the "engine bug" claim above. Dead Money introduces 8 script
  functions into the load order (all implemented, 0 stubs, 392/391 opcodes); top risks are the
  collar-speaker radius kept only while its cell is loaded, **fast travel not refused from Dead
  Money interiors** (all 25 lack the CELL bit, all DM worlds are `Can't Fast Travel`), `.mp3` sound
  names treated as folders and `_mono.wav` missed by a `_mono.ogg`-only rule, ghost `KillActor`
  landing as a knockout, and unread `Don't Allow NPC Fall Damage`/`Small World` flags.
- **13:25** `dlc-honesthearts`: Zion `NVDLC02ZionCanyon` 4,097 cells / 15,414 refs; HH has **no
  NVSE** and one unhandled opcode (`GetIsObjectType`, condition-only). **Key finding: Zion's trees
  are STATs, not TREE records**, so the engine's tree LOD/leaf/shadow exemptions never apply —
  `exp-trees` cannot fix Zion, and STAT foliage draws to the far plane. Predicted 12–21 ms at
  refs-rich spots (0.7k–2.4k refs, up to 1.2 M tree triangles). Same failure class as Big MT.
  Self-corrections: encounters *do* spawn (real gap: `ResurrectActor` does not re-roll the leveled
  pick, `resurrect.rs:81,96-116`); MQ00 makes 118 `AddFormToFormList` calls, not 594.
- **13:27** Standing conclusion from the audits: **the trees/foliage distance rules and the
  ignored authored occlusion planes are where the remaining frames are**, not fill rate. Both are
  now with the dense-refs agent (Big MT (2,−4) + Divide interiors as benchmarks).
- **13:15** `dlc-lonesomeroad`: **Mercy confirmed base-game** (`WeapNVGrenadeMachinegunUnique`
  `0x0015FFF4`); **no new script functions** (0 stubs across 2,230 units — LR needs no opcode).
  Perf: Road01's worst 25-cell view is **3,075 refs / 5.40 M triangles** vs Novac's 2,011 / 2.36 M;
  the cliff is interiors — `NVDLC04RoadTunnel` **2.17 M tri with 0 rooms/0 portals**, Silo 02 995 k
  with no culling data, Ulysses' Temple 1.86 M with 1 portal. **The Divide ships 7/10/2/1 authored
  outdoor occlusion planes the engine ignores.** Marked Men: records encode radiation-triggered
  Health regen (+15 HP on 24 triggers) but **no limb restoration** — the "regenerating limb"
  wording is not in the master; the engine has no NPC limb-regen tick. **Correction to a tempting
  fix**: the Tunnelers' DT spells are dead data (the original's placed Tunnelers also read base
  DT), so applying SPLO effects would *diverge* — do not.
- **13:17** Fed the occlusion-plane evidence to the dense-refs agent: authored planes ignored,
  plus the room-less interior cases, as a second benchmark alongside Big MT (2,−4).
- **13:05** `loaded-set`: design done and patched. "Loaded" becomes **one number — the streaming
  radius** (`Streamer::radius → nvf_play::LoadedRadius → GameConfig::loaded_radius`), not the
  volatile `Streamer::loaded` map: mirroring the live map would move `OnLoad` to "last mesh
  spawned", keep scripts alive in fade-out hysteresis cells, and treat interiors as a placeholder
  key — all of which would change `--radius 2`, which is forbidden. `GetGridsToLoad = 2r+1`,
  cell buffer `max(36,(2r+2)²)`, walk ring and `cells_around` from the radius. **Parity shims kept
  deliberately**: `GetInGrid` depth default 2 (wiki says 0; goldens were recorded at 2), Pip-Boy
  local map 5×5, `GetRefsSortedByDistance`'s -1→5. Radii clamped to 0..=8. New test
  `crates/fnv-game/tests/loaded_area.rs` (9×9 synthetic worldspace: 25/5 at r=2, 49/7 at r=3).
  Building and running that test in an **isolated copy** (`.../T/opencode/ls-build`) because two
  agents' edits are interleaved in the working tree and one is still live — no stash, no
  interference.
- **12:45** `dlc-oldworldblues`: clean data/script side (0 script stubs, 0 trailing-byte errors, an
  existing headless OWB suite). Real findings: **opcode `0x127C` (`GetInCharGen`) is unresolved**
  — OWB SCPT `0x010154E8` guards on it and silently gets 0; **29 of 40 OWB interiors have no room
  markers or portals** (X-42 with 1,383 refs, Think Tank 863) so the engine draws the whole cell;
  **zero occlusion planes**; densest Big MT 5×5 window is **3,994 refs** at grid (2,−4) with
  14,064 units of relief and a 400,000-unit far plane (predicted 12–20 ms there vs ~3 ms at the
  default start). Agent commissioned for the opcode; dense-grid benchmark running.
- **12:55** **Big MT's dense grid confirmed slow**: grid (2,−4), **3,994 refs → 16.67–18.32 ms,
  55–60 fps** (3 runs, all valid, 1.4–1.5 cores). The agent's 12–20 ms prediction was right; my
  earlier 3.02 ms was a quiet corner of the map. Even the *default* start now measures
  14.33–16.33 ms (61–70 fps) with the same command that read 3.02 ms an hour earlier — so the DLC
  scoreboard's Big MT/Divide rows are **position- and streaming-dependent** and must be re-derived
  per position before being believed. Standing caveat for the whole table: a number is only
  comparable against a repeat at the same spot, same warm-up.
- **12:57** Causes available for the Big MT dense case: 3,994 refs in a 5×5 window, **no room
  markers/portals in 29 of 40 OWB interiors**, **zero occlusion planes**, 400,000-unit outdoor far
  plane, 14,064 units of relief. Next perf work targets refs-drawn, not fill.
- **12:47** `dlc-couriersstash`: **no engine gap.** 38 records, 19 items/150 units from four
  start-enabled quests gated on `b*ItemsGiven` on `VDLCPackQuest`; **all four boxes appear** (data,
  code and the original's capture agree); 100% schema coverage, 365/365 encode round-trips equal,
  all BSAs mounted, all 112 FormID operands resolve. Its gaps are test coverage, not behaviour.
  Fixed the wrong line in `docs/development.md` (committed).
- **12:25** Rebase gates **passed**: the rebased binary renders **bit-identically** (`verify.sh`
  0.00/255, 0 errors) and perf holds — Goodsprings 5.06 ms / 198 fps, Novac 6.11 / 164, Zion
  3.11 / 322 (load 4.3; pre-rebase was 4.70/5.50/4.41 at load 0.85, so ~10% of that is load).
  Working binary promoted (old one kept as `nvforever.pre-rebase`).
- **12:28** `apple-silicon` **force-pushed** to the fork as `9034fc7d3` (rebase rewrote history),
  and `exp-shipped-bugs` pushed. The published branch is now current-upstream, not 104 commits
  behind.
- **12:30** `fix-shipped-bugs` implemented: `crates/fnv-game/src/fixes.rs`, default **off**,
  `NVF_FIX_SHIPPED_BUGS=1` or an API setter; patches `IsWeaponSkillType(2 → 34)` on
  `NVDLC01InShiningArmor` and `...Eyewear` only, logging each record. Test asserts off=2,
  on=34, and that an unrelated perk with the same defect is untouched. Branch `exp-shipped-bugs`,
  building + test running.
- **12:10** `engine-limits`: 30+ limits catalogued with sources. Most are **already exceeded**
  here (address space, anisotropy, water resolution, shadow maps, physics rate). Two are not:
  **the loaded area** (`--radius 2`, scripts hard-coded 5×5 at `game.rs:5211-5223`, buffer 36 at
  `cell_buffer.rs:37`, `GetGridsToLoad` 5) and **local light shadows** (the data's `LIGH`
  `Spot Shadow` flag is ignored; every light forced `shadow_maps_enabled: false`,
  `lights.rs:602-632`).
- **12:12** Biggest finding of that report: **three independent definitions of "loaded"** —
  renderer radius, scripts (hard-coded 5×5), AI (follows the streamer). At `--radius 3` scripts
  see 25 cells while the renderer/AI see 49, so `HasLoaded3D`, triggers, `GetFirstRef`, respawn
  and the compass disagree with what is drawn. Two agents commissioned: unify the loaded set
  (default behaviour bit-identical), and honour `Spot Shadow` behind `--spot-shadows` default 0.
- **12:15** Save/load verified on macOS: `save mactest` wrote a 445 KB `.nvfsave`, the run
  continued through the reload with no errors. Soak detail: 2,851 frames, longest 250 ms (the
  load), **13 frames over 33 ms in 40 s** — the smoothness problem is real and now measured.
- **12:00** `mods-bugfix`: **"knight in shining armor" identified, and it is a real bug with an
  objective cause.** It is the Dead Money perk **In Shining Armor** (`PERK 0x0100F216`); its
  effect condition calls `IsWeaponSkillType(2)`, and actor value 2 is **ENERGY** (an AI attribute)
  while the weapon skill is **ENERGY_WEAPONS = 34** — so +5 DT never applies. Hidden companion
  `NVDLC01InShiningArmorEyewear` (`0x0100F217`) has the same defect. NVForever reproduces it
  faithfully, so the repo's own perk audit (`docs/handoff/perk-audit-2026-10-23.md:387,431`)
  is wrong: it counted "entry evaluated" as "effect can fire". Policy proposed and adopted for
  implementation: `[Fix] ShippedBugs=off` master switch, default OFF, parity lab unaffected by
  construction (its runs read no config).
- **12:05** `mods-performance`: most NVTF/NVSR fixes are **already obsolete by construction**
  here (fixed-step physics with interpolation, seconds-based timers, 1/64 s script clock, frame
  pacing/VRR, bounded caches, per-file panic containment). Two real macOS gaps: **no native fault
  handler** (`native_crash_unix.rs` is Linux-only) and **no P/E-core QoS placement**
  (`cpu_placement.rs` is Windows-only). One real per-frame cost: `anim_paths.rs` rebuilds a
  per-actor HashMap/Vec and runs override script conditions for every drawn actor, every frame.
  Top structural proposal: **decouple gameplay rate from render rate** (scripts/AI/rules tick
  once per rendered frame today — 4x the work at 245 fps); a parity trade, so a settings row.
- **11:05** **All six add-ons installed** via `legendary` (import + per-app `--install-tag ''`):
  2.45 GiB, 32 files, no duplicate base copy. Data now has ten masters: FalloutNV,
  DeadMoney, HonestHearts, OldWorldBlues, LonesomeRoad, GunRunnersArsenal, ClassicPack,
  MercenaryPack, TribalPack, CaravanPack.
- **11:12** Ten-master smoke test **passes**: Goodsprings loads and runs (7.35 ms / 136 fps at
  1280×800 + shadows after the cell settles). DLC worldspaces found with `fnvtool world list`:
  `NVDLC01Villa` (105 cells, Dead Money), `NVDLC02ZionCanyon` (4,097, Honest Hearts),
  `NVDLC03BigMT` (4,097, OWB), `NVDLC04DivideWorld` (167, Lonesome Road), plus Villa variants,
  Higgs, Road01/02, DivideVista, NukeNCR/NukeLegion/NukeSilo2.
- **11:15** Ten agents working: six per-DLC audits + `upstream-recon`, `mods-performance`,
  `mods-bugfix`, `engine-limits`. DLC area benchmarks starting.
- **11:22** DLC area scoreboard (enhanced + shadows, 1280×800): **Big MT 3.19 ms / 314 fps**,
  **Divide 3.17 / 316**, **Dead Money Villa 8.34 / 120**, ~~**Zion 16.84 / 59** — the first area
  that genuinely fails~~ **RETRACTED**: a knob matrix on Zion produced 3.46 / 2.89 / 3.92 / 3.03
  ms for baseline / no-shadows / half-grass / grass-3k **and two obviously throttled runs**
  (`msaa1` reported **0.12 cores** at 20.4 ms; "vanilla look" 3.4× slower than enhanced). Zion is
  ~3 ms, not 16.8. Single samples on this machine are not measurements.
- **11:30** New harness `./perf.sh` (the definitive one): no fixed clock, **N runs**, rejects any
  run with **<0.5 cores** CPU as throttled, reports best + median across valid runs. `bench2.sh`'s
  single-run numbers should be treated as provisional from now on.
- **11:40** Corrected DLC scoreboard (multi-run): **Zion 3.51–4.32 ms (≈250–285 fps, 4 runs)**,
  **Dead Money Villa 3.73–6.23 ms**, Big MT 3.19 ms, Divide 3.17 ms. **Every DLC area passes
  120 fps at 1280×800 + enhanced + shadows.** The earlier Zion 16.84 ms was a throttled sample.
- **11:45** `upstream-recon`: upstream main is **104 commits ahead** of our base; the fork's main
  is byte-identical to it. Our 4 commits **merge cleanly** (verified with `merge-tree`). One real
  collision: **PR #2669** rewrites the `#[bindless(...)]` line we replaced with `cfg_attr`s
  (adds 3 bindings; 7×64 = 448 still fits). One landed change to a file we edit: **#2769**
  extracts `nvf-dlss-files` from `dlss/mod.rs` (must compile for aarch64 — untested).
  **Issue #1253 is `human contributor`** — off-limits to AI sessions, must go through the
  maintainer or a human. Recommendation: split our work into 3 PRs (port / bindless budget /
  test aid), rebase first.
- **11:50** **Rebased `apple-silicon` onto upstream `be6db0948`** after unshallowing the clone
  (`--depth 1` cannot compute divergence — the first attempt tried replaying 104 upstream
  commits and made a mess; `git fetch --unshallow` first, then the rebase is clean). All 4
  commits replayed with zero conflicts, plus a 5th: the bindless budget is now stated as
  `slots × (samplers + textures) ≤ max_binding_array_sampler_elements_per_shader_stage`, because
  #2669 adds bindings and a literal would be wrong the day it lands.
- **07:05** Native panel resolution holds the target too: Goodsprings **4.94 ms / 202 fps**, Novac
  **5.66 / 177**, Strip **6.47 / 155**. Hardest cases: **Strip 22:00 = 5.89 ms / 170 fps**,
  **Novac 07:00 (worst shadow case) = 6.02 / 166**. Three-minute soak at native Strip night:
  **5.94 ms flat over six 30 s windows**, slowest 6.9–13.2 ms, no drift.
- **07:10** Fixed a doc comment on `render_plugin` that still told readers to disable bindless
  ("`disabled_features` is the switch that works") — the exact advice that would reintroduce the
  2.1× loss. It now says to fix the slot budget instead. Committed.
- **07:15** `exp-gameplay` rebased onto the bindless tree (it had been cut before that merge) and
  builds. **`cargo test -p fnv-game`: 1,365 tests pass, 0 failed** (903 + 155 + smaller suites).
  Gates 1 and unit-tests passed; the picture gate and any play verification are still open, so it
  stays unmerged.
- **07:20** `cp` of a built binary produced a byte-different file that macOS SIGKILLed at start
  (`exit=137`, not even `--help`). Use `mv`/`scp`/`install`, never `cp`, for these binaries; a bad
  copy looks exactly like a broken build. Cost one debugging detour.
- **06:45** **BINDLESS IS THE WIN.** Re-enabling `TEXTURE_BINDING_ARRAY | BUFFER_BINDING_ARRAY` on
  Apple (the 64-slot limits had already removed the reason it was off) renders **bit-identically**
  (`verify.sh`: 0.00/255) and measures, in Novac at 1280×800 + shadows + enhanced:
  OFF **11.72/11.64 ms, cpu 32.25, ~855 frames** vs ON **5.54/5.58 ms, cpu 18.61/19.63,
  ~1800 frames** — a **2.1× win, 85 → 180 fps**. Merged into `apple-silicon` (fast-forward),
  tagged `bindless-win`, and the working binary replaced. My 04:40 decision to disable bindless
  was based on a black frame that was really the unfocused-window throttle: it cost ~2× in the
  CPU-bound scenes for two hours.
- **06:50** Scoreboard being re-run with the bindless build across Goodsprings, Novac, Strip and
  McCarran at 1280×800 and 1920×1200.
- **06:30** Horde test, three attempts, **partial**: the auto-fire harness works after two fixes of my
  own (zsh `$t:Player` → `~/…/60layer…` because `:P` is a zsh path modifier; and the battle aid
  places actors at WORLDSPACE x,y, not near the player). 100+ `FireWeapon on player >> 0.00` lines
  confirm firing. ~~**`NVF_PLAY_TEST_BATTLE` does not spawn actors** with either `BabyDeathclawDT`
  (Dead Money content we lack) or base-game `Gecko`: `actors` stays 24–25, `projectiles 0`,
  `ragdolls 1`, and the aid logs nothing on success, so it cannot be diagnosed from the log.
  That is an engine-side bug to report, not a harness misuse.~~ **RETRACTED 13:35 — my error, not an
  engine bug.** `BabyDeathclawDT` is not a creature at all: it is **SPEL `0x0012B893`** (+5 DT,
  applied via `SPLO` to `CrDeathClawBaby` `0x000E5850`, "Young Deathclaw"). The aid was being asked
  to place a spell form. The real base is **`CrDeathClawBaby`**; retest with that. Useful data
  captured anyway:
  Novac at enhanced+shadows holds **11.7–12.4 ms (~85 fps)** with 3,800 refs, 2,901 meshes,
  865 physics bodies, flat for 75 s.
- **05:30** `trees`: the archives ship **no** tree LOD meshes, but every TREE record has a
  billboard DDS (`textures\trees\billboards\<stem>.dds`); patch adds a billboard child with
  complementary `VisibilityRange`s (crossfade, no pop). Honest win: **−0.2…−0.5 ms at 1280×800,
  −1…−2.5 ms at native** — NOT the −2…−4 ms first estimated. Zero-code calibration available:
  `NVF_PLAY_TEST_CONSOLE="6:tt;12:tt"` toggles trees. Applies clean; not compiled.
- **05:32** Honest area numbers (bench3, no fixed clock, load 3.0, two runs agreeing):
  Goodsprings 1280 enhanced+shadows **20.95/21.46 ms (47–48 fps)**; Novac 1280 **25.00/24.93
  (40 fps)**; Goodsprings 1920 **28.14/27.71 (36 fps)**. So the answer to the owner's
  120-fps-at-max-settings challenge is currently **no**, and the vanilla-vs-enhanced gap
  (8.0 ms → 21 ms) is the thing to explain.
- **05:38** Enhanced-feature matrix (AO, light shafts, water reflections, fine shadows, bloom,
  TAA, FXAA, one at a time at 1280×800 + shadows): **all rows ~20.8–23.1 ms, including vanilla**.
  No single feature is the culprit; the machine is pinned to the 20.83 ms (48 Hz) slot. The 8.0 ms
  vanilla reading is therefore the outlier (a presentation-uncapped state), not enhanced being
  expensive. Next: CPU ms/frame to separate engine cost from display slot.
- **05:44** CPU ms/frame at 1280×800 + shadows: vanilla **34.63**, enhanced **35.22**, vanilla
- **04:00** port committed (`1b75f5d`), tag `rollback-port-ok`; renders Goodsprings correctly.
- **04:10** `NVF_TEST_RUN_UNFOCUSED` aid committed (`4a58f91`); unfocused screenshots fixed.
- **04:20** discovered vsync quantisation; `bench2.sh` (CPU ms/frame) written.
- **04:30** `VALIDATION_INDIRECT_CALL` A/B: no effect, item closed.
- **04:35** `exp-preprocess-cache` staged; this handoff written.
- **04:40** Area scoreboard under fixed frame time: **Novac, the Strip and Goodsprings all lock
  120 fps at both 1280×800 and 1920×1200** (enhanced + shadows, 1202 frames each, load 7.04).
  ~~Verified by `./bench2.sh … NVF_FIXED_FRAME_TIME_MS=8.33`.~~ **RETRACTED 05:05** — that aid
  overrides `Time<Real>`, so the logged frame time echoed the fixed value. Invalid.
- **05:05** `measure-truth`: `--log-frame-times` **does** uncap (Window.present_mode → Metal
  `Immediate` → `setDisplaySyncEnabled(false)`); the absent log line is the working signature.
  GPU timestamps impossible on Apple GPUs (wgpu docs say so). `NVF_TEST_MEASURE=1` patch ready.
- **05:10** `bench3.sh` written: no fixed clock, load gate, two runs, flags any mean on a 120 Hz
  slot, reports the engine's own `1% low`.
- **05:12** `dynres-review`: the original dynres patch **does not compile** (non-exhaustive
  `UpscaleSettings` match) and its screenshot fail-safe is defeated by a stored INI.
  `dynres-v2.patch` correct, applies cleanly.
- **05:18** preprocess patch: fixed the 17th-parameter compile failure by grouping the caches into
  a `SystemParam`; first attempt's span/rename bugs fixed (brace matching, word boundaries).
  Rebuilding. Render correctness still unverified.
- **05:25** preprocess cache: **built after 3 attempts, renders bit-identically** (`verify.sh`:
  mean diff 0.00/255, 0% of pixels off). First experiment to reach the timing gate.
- **05:50** preprocess A/B (interleaved ×2, load 2.4): base 23.43 / 23.32 CPU ms/frame vs cache
  23.44 / 23.54; wall 7.51–7.54 vs 7.57–7.67. **NO EFFECT — rejected, not merged.** The
  predicted −3.2…−4.4 ms did not exist. Also recorded: base at load 2.4 = **7.5 ms / 133 fps**.
- **06:00** `terrain`: whole system 0.4–0.9 ms — not a lever. `smoothness`: the 1% low is real
  and engine-side (four main-thread budgets can total 13 ms in one frame). Both patches staged.
- **06:10** Quiet-window scoreboard (load 3.2): **Goodsprings 7.62 ms / 131 fps, McCarran 7.22 /
  139 fps** — both above 120 at max settings. **Novac 11.89 / 84 fps, Strip 13.98 / 72 fps.**
  Novac is identical at 1920 (11.75), so it is NOT fill-bound: the slow areas are serial-CPU
  bound (CPU/frame 32.9 Novac, 39.8 Strip, 23.4 Goodsprings).
- **06:12** `water`: the Strip's fountains have **no reflection** (water lacks the Reflects flag,
  world water height 0, no `water reflection:` line ever logged; the mirror runs only at cell
  shorelines). Water is NOT the Strip's cost — eliminated by data. Patch staged as `exp-water`.
- **06:14** `shadows` staged (supersedes `shadow-fix`): the cost is the 9-tap Gaussian on every
  lit fragment (`1.86 ms/Mpx × Mpx − 0.19`), not the cascade machinery (<0.3 ms); the patch
  targets peak frames with `[(2,0),(4,1)]` plus an exact unchanged-grid hold.
- **06:20** `gameplay-triage`: most `known_failing` marks and "not built" handoff notes are
  **stale** — the tree already implements them (verified against code and tests). Two real bugs
  fixed and staged as `exp-gameplay`: (1) the Allow-Default-Dialog voice gate tested the
  *presence* of a gate condition rather than that one *passed*, so a quest passing via another
  OR branch opened its lines to any voice; (2) `fNPCMaxGunWobbleAngle` was read and never used.
  Neither compiled nor tested yet.

## Needs a decision — do not act on these

**Current list is `DECISIONS.md` (D1–D10, 2026-11-17).** In one line each: D1 downloads (solved —
see D7), D2/D3 SunnierSmiles and ordering, D4 NMC Medium, D5 framework work, D6 post-import order,
D7 the 5 MiB cap (solved by curl), D8 FOMOD variant choices, **D9 five missing prerequisites
(YUP, BraveNewWorld, CookCookTwo, SomeguySeries, Th3OverseerCore)**, **D10 disk — 9.9 GB free, the
12 multi-GB wishlist mods are not installed**. The older notes below are still open questions about
gameplay parity.

- **Fix bugs that shipped in the original game?** The owner asked for this ("the knight in
  shining armor not doing anything"). It conflicts with the project's charter: the parity lab
  scores NVForever *against the original's behaviour*, so diverging fails their tests unless it
  is an opt-in setting with documentation. Options: (a) leave original bugs as-is (parity),
  (b) add opt-in "fixed behaviour" switches, (c) upstream the question. Not acted on; the
  gameplay work is limited to NVForever being wrong versus the original.
- **Install the six Epic DLCs** (2.45 GiB, runbook in `reports/dlc-epic.md`). Blocks Mercy-as-
  DLC-content tests and all DLC area benchmarks. Not done because it writes to the game install.
- **Merge the port upstream?** Human wanted a Discord conversation first. Nothing published.

---
*No previous handoff sections exist; this is the first.*

## 2026-11-20 afternoon — real gains, and the measuring fixed

- **The "80 fps" of the morning was a locked screen** (black frames at 12.8 ms, same as 2026-11-19's note).
  The owner's on-screen 30 fps was right. strip-native.sh now watches the lock for the whole run (VOID, exit 7).
- **Frame times snap to the 120 Hz display's 8.3 ms steps** (a 26 ms and a 33 ms GPU frame both show as
  33.3), which hid every saving inside a step. New: `NVF_METAL_GPU_TIME=<s>` (vendored wgpu-hal
  metal/gpu_busy.rs) logs the GPU's busy share from command-buffer clocks; cost-sweep.sh prints
  "GPU ms a frame" = busy share x settled mean frame time. **Use GPU ms to decide, ±1 ms is noise.**
  Bevy's per-pass GPU timers do not work on Metal (no timestamps inside encoders); gpu-trace.sh does.
- Scene: strip-native.sh now faces **south (heading 180, owner: busier)**, still camera, 15 s warm-up +
  35 s measured (70 s a run), hardware 2x2 shadow filter in the picture.
- **Committed gains** (src, branch apple-silicon-0.8):
  · 583f58c56 lean lighting (Bevy's highlight half compiled out; display sum only): 34.2 → 27.8 ms frame (north view).
  · b468d6998 GTAO 1 slice instead of 2: −1.5 ms GPU (2 steps instead of 4 saved nothing).
  · a3b2dd913 Bevy's uniform allocation / bin unpacking dispatched concurrently on Metal (" [concurrent]"
    pass label → MTLDispatchTypeConcurrent; scan split into 3 passes): −3.9 ms GPU. Eye mask 2x2 taps.
  · Hardware 2x2 shadow filter: ~−0.8 ms (owner's setting: Shadow filter = Fast).
  South view now ~27.8 ms frame / 24.9 ms GPU (was ~32 / 29.5 before AO+concurrency).
- **Ruled out (GPU ms):** lamp cap 8 per cluster (+0.2, noise); `NVF_GPU_PREPROCESS=0` (CPU batching) looks
  −12 ms but **most world meshes are not drawn** (screenshot) — never use it.
- **Where the rest is (south view, GPU 24.9 ms):** shading floor (lighting → base colour) is −4.8 ms, so
  lighting is now ~5 ms; trace: opaque fragment ~12.8, vertex ~6 across opaque/prepass/shadow, AO ~1.9,
  shadow ~2, transparent 1.4, post ~3. Next levers: occlusion culling (re-test with GPU ms), the moon's
  single cascade every other frame, geometry (prepass + main pass both run full vertex work).
- Tool fix: gpu-passes.py (Metal trace table) was overwritten by mistake and restored; the telemetry reader
  is gpu-busy-telemetry.py. Never edit source while a sweep runs (freshness guard voids the rest).
- **Later 2026-11-20:** ceeb6cbb4 moon's single cascade every other frame (−1.1 ms GPU); 4b4ed00e8 material shader no
  longer subtracts Bevy's ambient highlight (lean stopped adding it: it was darkening surfaces; ~−2 ms with it).
  South view now **25.1 ms frame (~40 fps), 22.1 ms GPU**. Ruled out with GPU ms: anisotropic 16x (0.7, kept),
  occlusion culling (−0.9, noise), lamp cap; cloud/terrain sun shadows are off by default already. Shading floor:
  lighting ≈ 4.8 ms now. Trace (pass3): opaque fragment 12.3, opaque vertex 3.3, prepass 2.2, AO 1.8, post ~4,
  transparent 1.2. Next big levers need engineering: drop the depth prepass on Apple's TBDR (AO/water/decals
  read it), merge post passes (composite/imagespace/tonemapping/upscaling), CPU (GPU busy is 88%).
- **2026-11-20 evening (owner's playtest):** removed (owner's request) the Pip-Boy/map mods (CPI + 11 add-ons, Pip-Boy 2000,
  VUI2000Patch, Vanilla UI Plus, PipBoyUITweaks), the four recoil mods (engine Advanced Recoil only) and PHWVisuals
  (the red HP/AP screen tint). Fixed: frame telemetry no longer marks a hand-played run unattended (mouse captured).
  `walk.sh` = the measured spot, playable, live triangle counter (NVF_TRI_COUNT). Walk: 2–4.5 M tris drawn, ~1.6 ms
  per M. CPU profile (CPU-bound): main thread 76% busy — scripts 34% (RefTable BTreeMap lookups 8%), NPC movement
  sweeps `PhysWorld::plan_move_full` 15%, AI ~10%; compute pool idle 83%. Firing (10mm SMG, 76 shots): 25 → 48–98 ms
  frames, then 33–41 ms while effects linger; CPU waits on GPU (particles use the full lit world material; each
  system's mesh is rebuilt every frame). YUP is NOT installed; the Nexus account is not Premium any more, so the fix
  mods must be downloaded by hand (list in the session). Open: firing GPU cost, hitches, Freeside streetlight cones,
  overexposed neon, plan_move_full, RefTable hash index.
- **2026-11-20 night — empty-room test (owner's idea) found the fixed overhead.** RanchHouseInterior03 ("Mojave Home",
  26 wall pieces, no lights): was 15.1 ms (67 fps), GPU ~11 ms, ~55k triangles. Bisection with NVF_DEBUG_MAT_STOP:
  world material fragment ≈7.5 ms at 3K (flat grey 0.15): surface reads 0.5, pre-lighting block 1.6, lighting+hot_light
  4.3, fog/post 1.0. **b148f0ba5 hot_light early-out → room 13.3 ms (75 fps)**, picture identical. Same commit: NPC
  move plans parallel from 2 movers. Firing slowdown = per-frame particle mesh rebuild (NVF_PARTICLE_NO_UPLOAD=1:
  47.4 → 28.6 ms while firing). Overhead agent's next edits (estimates, unmeasured): shader defs so opaque walls compile
  without soft_fade/falloff/holes/discard (~1–1.4 ms); AO debug view + fog's dead shadow loop out of
  post-lighting (~0.5–0.8); PCSS compiled out of shadow fetches; interior sun with 4 cascades indoors (graphics.rs:752)
  → 1–2 cascades; transmission blit only when needed (0.28); fold post_composite into ImageSpaceGrade; GTAO variant
  loops as defs. Unfinished: RefTable hash index (worktree ../wt-reftable, branch reftable-hash-index, agent stopped
  while checking the 3 pre-existing fnv-game failures). Battery was 14% at the end: re-measure on AC.
- **2026-11-20 late:** 77f223ea2 lean world-material variants (holes / see-through / display-VC as defs) + fog's dead
  inscattering loop, the AO debug view and PCSS compiled out: room 13.3 → 10.8 ms, Strip south 25.1 → 22.6 ms mean
  (GPU busy 70%: CPU-bound now). 4f9cc3d22 interiors: 2 shadow cascades over 4,096 units (GPU busy 67 → 54% in the
  room). 3bb2312fd AO production variant as constants (AO −0.25 ms). Room now ~10.1–10.3 ms p50 (~97 fps), opaque
  pass 3.1 ms (was 7.5). Frame swings in one room run (26% of frames locked at 16.7 ms) did not reproduce in four
  later runs (1–4%): outside the game (a 60 Hz 1080p display is attached above the MacBook; the game window is on the
  built-in screen, 1512×868 pt → 3024×1736 px). Swapchain depth 3 vs 2: no difference. Glass-copy anchor kept (hiding
  it would flash white on the first frame an additive shape appears). Next: the CPU (Strip): scripts 34% of the main
  thread, HUD tiles ~1 ms, NPC AI; post composite → grade fold (~0.3–0.5 ms GPU) when GPU-bound again.
- **2026-11-20 night:** 3e7ee1820 Bevy's mesh allocator keeps a modified mesh's allocation when its footprint is
  unchanged (vendored bevy_render, upstream TODO) + fixed-size particle geometry: **firing 47.4 → ~24 ms** (floor with
  no uploads 23.6–26.0). Thread-pool split (6 compute threads) measured: no change in the room (11.73 vs 11.69) —
  reverted. Room critical path is the main thread (busy ~66% + ~26% waiting for its parallel systems); the render
  thread idles ~31% waiting for it. Particle sim on the main thread is cheap (moving it to the render thread dropped).
  First run after a fresh build had a 470 ms second while firing: first-use shader/pipeline compiles — hitch lead.
  Next (planned): per-script timing → original quest-script schedule → location guards for mod scripts → throttle
  erroring scripts (base game untouched); HUD tiles only on change; RefTable hash index (../wt-reftable); decor NPCs.
- **2026-11-20 night — hitches found and fixed:** span profile (build: CARGO_PROFILE_RELEASE_QUICK_DEBUG=0
  CARGO_TARGET_DIR=src/engine/target-profile cargo build --profile release-quick -p nvforever --features profile;
  run: NVF_BIN=… NVF_PLAY_TEST_PROFILE=5 NVF_PLAY_TEST_PROFILE_HITCH_MS=40 NVF_PIPELINE_LOG_MS=4) on a Strip walk + fire.
  Every hitch >300 ms was Bevy's synchronous pipeline compile on macOS (168 compiles, 28 s in 70 s; fragment shaders up
  to 400 ms). 9f038f628 compiles in the background on macOS too (NVF_SYNC_PIPELINES=1 restores): no hitch >100 ms after
  start, >40 ms 33 → 19 (all but one in the first 3 s), RSS flat ~3.0 GB. Disk had been 100% full (1.1 GB free):
  cleared 10 GB of my traces/build folders; build the profile binary without debug info (2.9 GB vs 22 GB).
  **Main-thread critical path (steady, Strip):** Main ~20.3 ms/frame = Update 13.3 (scripts 4.2, nif_mirror 2.1, AI
  2.1, physics 1.8, many small ~3) + PostUpdate 5.5 + PreUpdate/extract ~1.5; render thread ~10.7 (idle half).
- **2026-11-20 night — measured "no" (reverted / unchanged):** animation LOD (distant actors posed every 2nd/4th frame;
  31 → 21 posed per frame) changed nothing (21.18 vs 21.19 ms): posing runs on the pool and was not on the critical path.
  Update executor single vs multi on the M2 Pro: 21.16 vs 21.46 ms (noise), kept single. e380a6ffc script timing aid:
  mod scripts ~0.6 ms of the ~3.5; engine bookkeeping (effects_actors rebuilt every frame 0.71, anim folders 0.52).
  Remaining main-thread leads, each 0.5–1 ms measured: effects_actors cache, RefTable hash index (../wt-reftable),
  extract (~1.8), AI (~3), transforms/visibility (~3, entity counts). GPU ~15 ms: below that the GPU limits again.
- **2026-11-20 late — room is limited by drawable waits, not CPU or GPU.** Profile build in the room: main thread
  real work ~6.7 ms (Update ~5, PostUpdate ~3), render thread spends 5–11 ms in window::prepare_windows. Timed
  nextDrawable (wgpu-hal metal surface.rs → gpu_busy.rs, logged with NVF_METAL_GPU_TIME): **6.6 ms a call at
  ~90 fps**, GPU busy 65%. 2 vs 3 drawables (NVF_SWAPCHAIN_LATENCY 1/2): 10.6 vs 10.4 ms, no change, so the
  render thread effectively waits for the previous frame's GPU to finish before it may record the next
  (windowed, composited). Fix in progress: present late — draw into a stand-in (bevy_render DeferredSwapchain,
  built for frame gen) and acquire/copy/present on the presenter thread (fg_presenter.rs) without frame gen.
  Disk: cargo keeps every old compile per crate in target/release-quick/build/<crate>/<hash>; cleared 17.6 GB of
  stale ones (keep newest per crate).
- **2026-11-21 — late present landed; v0.8.1 merged.** 90adf2639 NVF_LATE_PRESENT (frame gen's presenter thread
  without frame gen) + presenter drop no longer hangs at exit. Merge b732661c4 (v0.8.1; committed and pushed by
  the owner from GitHub Desktop): conflicts resolved in game.rs (their lambda_slots + our borrowed UDF body),
  residents.rs (our think gate + their start_bodies), pipeline_cache.rs (their compile pool and pipeline list,
  macOS exclusions removed; our NVF_SYNC_PIPELINES kept). Remotes: origin = fork = Geigerbuzz/NVForever-AppleSilicon,
  upstream = LootJunkieAzza/NVForever; pushes default to fork. After the merge: room 11.4 → 9.7 ms with late present
  (104 fps), Strip 21.2 → 18.0 ms (47 → 56 fps); the Strip's render thread had waited 8 ms a frame in nextDrawable
  too. Late present now default on macOS (NVF_LATE_PRESENT=0 off) with a 1-frame queue (NVF_LATE_PRESENT_DEPTH,
  default 1): Strip 53.5 vs 53.1 fps, delay to screen 16 vs 35 ms; room 102 vs 108 fps, 10 vs 19 ms.
- **2026-11-21 — Strip after late present: main thread is the limit; mods cost +5.7 ms of it.** Profile (late present,
  native): presenter's nextDrawable 0.04 ms, render thread 12.6 of 20 ms, GPU 78%, main thread 19.1 of 20.2 ms.
  Vanilla vs full load order at the Strip spot, 756x491 (CPU-bound), release, battery: 8.3 vs 14.0 ms mean.
  Profile build diff (main thread 10.2 → 15.9 ms): scripts +2.1 (Game::tick 1.0 → 2.6: quest scripts +0.39,
  sync_loaded_actor_effects +0.4, anim_folders_tick +0.26, NVSE run_main_loop +0.28), player+physics +1.3
  (cast_shape, move_shape, npc_plan, player_move), PostUpdate +1.1, NPC AI +0.7, and three systems at 0.00 in
  vanilla: nif_attachments::produce 0.46 (walks every AttachModel intent each frame), tiles::update 0.32,
  script_draw::sync 0.20. Costliest mod scripts: the Psychor combat mods (~0.4 ms together). Reference: the
  developer's Ryzen 7700X Strip main thread ~5.7 ms (main.rs comment, vanilla presumably).
- **2026-11-21 — script work + dispatcher.** Commits 6be7b1678 (per-cell actor cache; NPCs skip first-person anim
  entries), 532c8b042 (extender handlers match the name first; IdMap hash index for placed refs), 4511ba142
  (nvse_dispatch.rs: route cache over 91 steps, 66 pure / 26 impure; NVF_DISPATCH_CHECK=1 validates; in-game check
  run on the Strip with 162 plugins: no mismatch). Script tick on the Strip (NVF_SCRIPT_TIMING, 756x491):
  2.66 -> 1.73-1.79 ms. Strip native now 17.5 ms mean (57-61 fps), GPU 82-83% busy. At 756x491 the GPU is still
  ~70% busy (~9.5 ms resolution-independent). Idea backlog: TODO-perf.md (owner asked to keep every idea).
