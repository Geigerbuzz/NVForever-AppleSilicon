# NVForever — upstream recon and integration plan for `apple-silicon`

**Date:** 2026-11-16
**Repos:** `LootJunkieAzza/NVForever` (upstream), `Geigerbuzz/NVForever-AppleSilicon` (fork)
**Local clone:** `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf` (read-only; only this report was written)
**Method:** GitHub REST API (unauthenticated GETs; `/pulls`, `/pulls/{n}/files`, `/branches`, `/compare`, `/issues`, `/search/issues`, `/labels`), plus `git fetch --depth=1`/`--depth=300` and `git merge-tree` locally. No pushes, comments, forks, builds or tool runs.

---

## 0. Executive summary

| # | Finding | Verdict |
|---|---|---|
| 1 | Upstream `main` is **`be6db0948d`** (2026-11-16 06:33Z), **104 commits and 165 files ahead of our base `f4dbc82`**. The fork's `main` is *identical* (`be6db0948d`) — it carries no extra work. | rebase first |
| 2 | Our 4 commits merge into `be6db0948d` **with zero textual conflicts today** (`git merge-tree --write-tree HEAD origin/main` → clean, tree `ebb0dc9cb4461bfca4d5200843b065a7bcea626f`). | good news |
| 3 | Of 28 open PRs, **exactly one overlaps a line we changed**: **#2669** (window env maps) rewrites the same `#[bindless(...)]` line in `engine/nvf-assets/src/nif_material.rs` that commit `4a58f91` replaced with two `cfg_attr` lines. | coordinate / rebase-onto |
| 4 | **#2653 / #2801** (terrain smoothing) heavily rewrite `engine/nvforever/src/terrain.rs` and `main.rs`, but not our lines (≥7 lines of separation); **#2800/#2799** (DLSS FG) touch `dlss/mod.rs` in the loader region, far from our `render_plugin`. | low risk, re-verify |
| 5 | **No macOS/Apple Silicon/Metal/aarch64 issue or PR exists upstream** (4 searches, 0 hits). The port is genuinely unclaimed work — but that also means no maintainer-positioned design, and no macOS CI (`docs/design/dependencies.md`: "Windows and macOS are not run in CI"). | ours to define |
| 6 | **Issue #1253** ("Performance testing and profiling") is labelled `help wanted`, `human contributor`, `performance` and says *"AI sessions … do not claim, comment on or open a pull request for this issue."* Our 155–245 fps / bindless-2.1× data belongs there, but **only a human may post it**. | hands off |
| 7 | All 10 upstream branches with no open PR are **stale snapshots** (2026-10-10 … 2026-11-11) that diffs against current main by ~0.9–1.2 M deleted lines (pre-restructure layout). None is finishable/adoptable as a branch. | ignore (one watch item) |
| 8 | Upstream has adopted a **shared `nvf-dlss-files` crate** (#2769) and rewrote `engine/nvforever/src/dlss/mod.rs` (−45/+12) since our base. That is the only change to a file we edited that has already landed, and it merges cleanly — but it is the file our `dlss` doc comment lives in, so it is the first thing to re-read after rebasing. | part of rebase |

---

## 1. What our branch owns (the conflict surface)

`apple-silicon` @ `798537e045f7b058850ab59e17b922fc564c41d8`, 4 commits on `f4dbc82`, **13 files, +218/−18**:

| Commit | Date | Files | Notes |
|---|---|---|---|
| `1b75f5d5757f453e7bc0ecea41ddc1788bd6aec0` | 2026-11-16 02:58 +0100 | `anti_lag_apple.rs` (new, 58), `nv_low_latency_apple.rs` (new, 48), `dlss/mod.rs`, `ffx_api.rs`, `frame_gen.rs`, `frame_pace.rs`, `memory_budget.rs`, `main.rs`, `vendor/bevy_render/{src/lib.rs,src/renderer/mod.rs,src/settings.rs}` | the port: `cfg(target_vendor = "apple")` gating of the raw-Vulkan path, stub modules chosen by `cfg_attr(path = ...)`, Vulkan-only drivers refused |
| `4a58f91d19491b02634e154f683ae77a4bd84569` | 2026-11-16 03:42 +0100 | `nif_material.rs` (407), `terrain.rs` (178), `main.rs` (1411) | bindless budget 512 → 64 on Apple (two `cfg_attr` lines replacing one `#[bindless(...)]`); `NVF_TEST_RUN_UNFOCUSED` test aid |
| `71941429b846283bc9962bcff28d896d09be923c` | 2026-11-16 05:00 +0100 | `dlss/mod.rs` (1030) | **EXPERIMENT**: stop disabling `TEXTURE/BUFFER_BINDING_ARRAY` on Apple (now redundant given the 64-slot budget) |
| `798537e045f7b058850ab59e17b922fc564c41d8` | 2026-11-16 05:54 +0100 | `dlss/mod.rs` | rewrites the Apple doc comment: "bindless must stay on; fix the slot budget" |

**Exact anchors** (`git diff f4dbc82..HEAD --unified=0`), used throughout this report:

```
engine/nvf-assets/src/nif_material.rs       @@ -407 +407,9    (the #[bindless] line)
engine/nvforever/src/terrain.rs             @@ -178 +178,5    (the #[bindless] line)
engine/nvforever/src/dlss/mod.rs            @@ -1030,0 +1031,12 (doc block above render_plugin)
engine/nvforever/src/main.rs                @@ -75,0 +76 / @@ -78,0 +80 (mod anti_lag / mod nv_low_latency)
                                            @@ -1411,0 +1414,15 (NVF_TEST_RUN_UNFOCUSED)
engine/nvforever/src/frame_pace.rs          @@ -484..486      (log_present_modes)
engine/nvforever/src/frame_gen.rs           @@ -340 / @@ -358 (storage_without_format)
engine/nvforever/src/ffx_api.rs             @@ -32 / -541 / -561 / -582 / -584 / -665 / -672
engine/nvforever/src/memory_budget.rs       @@ -206 / @@ -227 (read_heaps)
engine/vendor/bevy_render/src/lib.rs        @@ -549 / -559     (raw_vulkan_init)
engine/vendor/bevy_render/src/renderer/mod.rs, settings.rs (same cfg widening)
```

Tags in the fork: `bindless-win` → `71941429b`, `rollback-port-ok` → `4a58f91d1`.

---

## 2. Open pull requests (28, all dated 2026-11-15/16 except #1884)

Legend — **overlap**: does the PR touch one of our changed *lines* (content match against its hunks, not just the file)? **verdict**: (a) adopt now, (b) rebase-onto before opening, (c) ignore, (d) ask maintainer.

| PR | Author | Created | Size | Files | Touches our files | Overlap | Verdict |
|---|---|---|---|---|---|---|---|
| **#2669** Draw window environment maps (Camp McCarran) | LootJunkieAzza | 11-15 | +349/−14 | 10 | **`nvf-assets/src/nif_material.rs`**, `model.rs`, `nif_material.wesl` | **YES — same `#[bindless]` line** (`range(50..54)` → `range(50..57)`), adds `#[texture(54, dim="cube")]`, `#[sampler(55)]`, `#[texture(56)]`, `env: Vec4` in `NifSurfaceUniform` | **(b)/(d)** — the one real collision |
| **#2801** Terrain smoothing: Off/2x2/4x4/4x4-near | spooknik | 11-16 | +5137/−290 | 43 | `terrain.rs` (new `mod terrain_lod; mod terrain_wireframe;`), `main.rs` | no — nearest hunk `main.rs:1423` (insertion inside the upscaler comment block, **7 lines below** our `:1411` test aid); 9 `main.rs` hunks at 181/398/651/944/1167/1423/1544/1596/1980; `terrain.rs` hunks start at `TerrainCache` (133), 45 lines above our `:178` | (c) ignore; re-verify after merge |
| **#2653** Terrain: smoothed landscape surface | spooknik | 11-15 | +3220/−208 | 35 | `terrain.rs`, `main.rs` | no — same `main.rs:1423` insertion as #2801, 7 `main.rs` hunks (181/398/651/1167/1423/1544/1980) | (c); #2801 supersedes it |
| **#2800** DLSS FG: cap follows frames presented; Reflex limit re-sent | spooknik | 11-16 | +939/−46 | 23 | `dlss/mod.rs` (`FG_MULTIPLIER`→`FG_DIVISOR`, `mod fg_cap`), `main.rs` (`--frame-cap`), `frame_pace.rs` (`wait_for_cap`), `vendor/wgpu-hal/src/vulkan/*` | no (`dlss/mod.rs` hunks at 144/268 vs ours 1030; `frame_pace` at 406 vs ours 484; `main` at 528/1510 vs ours 1411) | (c) ignore; re-test Apple after it lands |
| **#2799** DLSS FG: shut Streamline down before handoff exit | spooknik | 11-16 | +366/−17 | 6 | `dlss/mod.rs` (top doc), `dlss/frame_gen.rs` (win-only), `frame_gen.rs` (+`#[cfg(windows)] stop_presenters`) | no (insertion at `frame_gen.rs:469`, ours 340/358) | (c) ignore |
| #2791 L'il Devil crown notes | spooknik | 11-16 | +40/−0 | 2 | docs | — | (c) |
| #2790 authored drops after routing fails | spooknik | 11-16 | +355/−12 | 13 | `crates/fnv-ai`, `fnv-nav` | — | (c) |
| #2789 classic VATS alignment | spooknik | 11-16 | +355/−66 | 13 | `fnv-game` | — | (c) |
| #2788 RB hotkey on ITEMS pages | spooknik | 11-16 | +460/−59 | 11 | `nvf-play` | — | (c) |
| #2787 House chamber FX via rigs | spooknik | 11-16 | +966/−209 | 22 | `main.rs` (Update systems ~1605/1833) | no | (c) |
| #2786 Roy's Say pause | spooknik | 11-16 | +235/−2 | 7 | `nvf-play` | — | (c) |
| #2785 arrival headings | spooknik | 11-16 | +434/−28 | 8 | `fnv-ai` | — | (c) |
| #2784 report control locks | spooknik | 11-16 | +1969/−14 | 29 | `nvf-play`, Cargo.toml | — | (c) |
| #2783 routes beside locked doors | spooknik | 11-16 | +505/−20 | 10 | `fnv-nav` | — | (c) |
| #2782 scripted weapon uses | spooknik | 11-16 | +601/−48 | 18 | `fnv-game` | — | (c) |
| #2781 idle-only sandboxes | spooknik | 11-16 | +184/−25 | 7 | `fnv-ai` | — | (c) |
| **#2780** Vulkan SampleMask / Intel shader crash | spooknik | 11-16 | **+41703/−2** | ≥100 | `engine/vendor/naga` (whole crate + `.cargo_vcs_info.json`), `engine/Cargo.toml`, `engine/nvf-assets/Cargo.toml`, `Cargo.lock` | no file overlap; **semantic**: naga version decides the MSL it emits for us | (c) adopt later, after Metal re-test |
| #2779 held weather across worldspaces | spooknik | 11-16 | +215/−2 | 5 | `sky.rs`, `worldspace.rs` | — | (c) |
| #2778 walk-up greetings | spooknik | 11-16 | +86/−0 | 4 | `fnv-game` | — | (c) |
| #2772 player progression/reputation cmds (draft) | jojokengly | 11-16 | +498/−7 | 20 | `fnv-game` | — | (c) |
| #2759 report anomalies (draft) | LootJunkieAzza | 11-16 | +66/−6 | 4 | `reports/` | — | (c) |
| #2678 dismemberment caps | h9x000 | 11-15 | +402/−70 | 5 | `nif_spawn.rs`, `actor.rs`, `dismember.rs` | — | (c) |
| #2594 high-FE callables (draft) | jojokengly | 11-14 | +1068/−39 | 13 | `fnv-game` | — | (c) |
| #2498 crime faction flag | LootJunkieAzza | 11-14 | +226/−60 | 8 | `fnv-game` | — | (c) |
| #2496 compass marker range | spooknik | 11-14 | +142/−23 | 5 | `nvf-play` | — | (c) |
| **#2478** Android ARM64 port (draft) | jojokengly | 11-14 | +7336/−39 | ≥100 | `.github/workflows/android.yml` (new), `game-data-guard.yml`, `Cargo.toml`, `Cargo.lock`, `crates/nvf-dlss-files/Cargo.toml`; engine files in the truncated page: none of ours | no (`anti_lag`/`ffx_api`/`frame_pace`/`memory_budget` not in the returned pages) | **(d)** — sibling platform work, same review questions |
| #2401 Quest pilot (draft) | LootJunkieAzza | 11-13 | +9540/−7 | 80 | `main.rs` (`mod pilot;` at 98 and `--pilot*` args at 610; 23+ lines from our 75/78) | no | (c) |
| **#1884** `NVF_PLAY_TEST_COMPUTE_THREADS` + `compute_sweep.py` (draft) | spooknik | 11-08 | +186/−0 | 3 | `main.rs` `fn task_pools` (~862) | no (ours 75/78/1411) | (c) — do **not** adopt; someone else's work, and it is the natural home for our "one CPU thread is the limit" finding |

Notes:
* `#2780` and `#2478` return 100 files (API page cap); both are effectively larger. Treat file lists as lower bounds.
* All 28 are **not** mergeable-state-resolved in the list payload; the 17 spooknik PRs all target `be6db094` directly, i.e. they were re-based onto current main today. #2669 targets an older base `6692d2da`, which is why its hunk line numbers sit ~12 lines above ours in `nif_material.rs`.

---

## 3. Branches

### 3.1 Upstream (`LootJunkieAzza/NVForever`, 15 branches)

| Branch | Head | Last commit | Has open PR | Verdict |
|---|---|---|---|---|
| `main` | `be6db0948d` | 2026-11-16 | — | rebase target |
| `claude/glass-2462` | `9a7faee4e2` | 2026-11-15 | #2669 | **(b)/(d)** — collision with our `nif_material.rs` |
| `claude/quest-pilot` | `0765947f2c` | 2026-11-16 | #2401 | (c) |
| `claude/strip-securitrons` | `70d1695880` | 2026-11-16 | #2498 | (c) |
| `claude/report-anomalies-2758` | `6b56a93c4c` | 2026-11-16 | #2759 | (c) |
| `claude/parallax-height-maps` | `64e7b28563` | 2026-10-18 | **no** | (c) **watch**: vendors `engine/vendor/bevy_pbr/src/parallax.rs` + `.wgsl` (pre-rename), touches `nif_material.rs`/`nif_spawn.rs`; 1.09 M lines behind main. If revived it collides with our bindless line. |
| `archive/av-temporary-pool` | `be837c2cfc` | 2026-10-10 | no | (c) stale snapshot, 1.22 M lines behind |
| `claude/list5-integration-laptop` | `43c7941800` | 2026-10-16 | no | (c) stale, 1.15 M behind |
| `claude/merge-433-434` | `a76b688b44` | 2026-10-18 | no | (c) stale, 1.08 M behind |
| `claude/fix-activate-tests-pickpocket` | `96221486ce` | 2026-10-25 | no | (c) stale test fix |
| `claude/player-reports-anomalies` | `c69503a68f` | 2026-11-11 | no | (c) superseded by #2759 |
| `claude/player-reports-dumps` | `8f406650b4` | 2026-11-11 | no | (c) superseded |
| `claude/player-reports-snapshot` | `55e9afcfae` | 2026-11-11 | no | (c) superseded |
| `claude/sandbox-sole-object-1505` | `11a64e122a` | 2026-11-06 | no | (c) superseded by #2781 |
| `local/editor-encoder` | `c6b39d00da` | 2026-11-06 | no | (c) dialogue debugger, stale |

**Nothing upstream finishes a performance, renderer, streaming, memory or platform system we would otherwise build.** The nearest things are the two terrain-smoothing PRs (#2653/#2801) and the DLSS FG fixes (#2799/#2800) — both orthogonal to the port.

### 3.2 Fork (`Geigerbuzz/NVForever-AppleSilicon`, 25 branches)

`main` = `be6db0948d` = upstream `main` exactly (verified) — **nothing extra to reconcile**. The 15 upstream branches above are mirrored unchanged; the remaining 10 are ours:

| Branch | Head | Last commit | State |
|---|---|---|---|
| `apple-silicon` | `798537e045` | 2026-11-16 05:54 | the port (4 commits) |
| `exp-bindless` | `71941429b8` | 2026-11-16 05:00 | identical to `apple-silicon`'s 3rd commit |
| `exp-dynres` | `aded58c698` | 2026-11-16 04:56 | "staged for build+measure, not merged" |
| `exp-measure` | `4cb6f70244` | 2026-11-16 04:56 | "staged for build+measure, not merged" |
| `exp-trees` | `338f08377e` | 2026-11-16 04:56 | "staged for build+measure, not merged" |
| `exp-shadows` | `b46faa5558` | 2026-11-16 05:03 | shadow schedule/budget experiment |
| `exp-water` | `b603a3c81b` | 2026-11-16 05:07 | reflection/mirror experiment |
| `exp-smoothness` | `dfd55d5588` | 2026-11-16 04:59 | wall-clock deltas, stress tail, Metal bits |
| `exp-preprocess-cache` | `47fc8d09ce` | 2026-11-16 04:51 | "fix compile (attempt 3)" — unbuildable lineage |
| `exp-gameplay` | `2e4f5d90b1` | 2026-11-16 05:54 | voice-gate / gun-wobble |

These are staging areas. **None of them belongs in the upstream PR**; `exp-preprocess-cache`'s head message ("fix compile (attempt 3)") alone is a reason to keep them out.

---

## 4. What landed in upstream `main` since our base (`f4dbc82` → `be6db09`, 104 commits, 165 files)

Compare: `api.github.com/repos/Geigerbuzz/NVForever-AppleSilicon/compare/f4dbc82...be6db09` → `status: ahead`, `ahead_by 104`, `behind_by 0`.

Grouped, with the merge commits that identify each PR:

| Area | Landed | Relevant to us? |
|---|---|---|
| **DLSS download extracted to `crates/nvf-dlss-files`** (#2765 / PR #2769, merge `cfa60c0f`) | `engine/nvforever/src/dlss/mod.rs` **+12/−45**, `dlss/preflight.rs` **+6/−54**, `dlss_download/mod.rs` +3/−4, `crates/nvf-dlss-files` | **Yes — only already-landed change to a file we edit.** Loader/folder/`security` move; `render_plugin()` untouched. Merges cleanly, but the file must be re-read (our doc comment is now ~33 lines lower). Also: `nvf-dlss-files` must compile on Apple, not just Windows; `316b3f91`/`f032d35f` fixed Linux-clippy "unused off Windows" warnings, which is good evidence it does. |
| Launcher rewrite (#2712 `5a941458`, #2708, #2713, #2717, + updater review fixes) | `crates/nvf-launcher`-side, images/fonts, release notes | No (no engine/renderer files) |
| NIF AttachModel producer (#2690 merge `cfbb1772`) | `nif_attachments.rs` (new, 574), `model/attachment.rs` (106), `model.rs` +40 | No (no `nif_material.rs`) |
| Loading-screen timings (#2730 merge `f5f120c9`) | `nvf-play/src/loading.rs` +80 | No |
| Sound cover / sneak gauges (#2694 `cd843200`) | `nvf-play/src/sound_cover.rs` (new), `sneak_gauges.rs` | No |
| Weather four readers (#2746 `0e823cdd`), Karl observer (#2741 `3af4ff0a`), house screen (#2752) | `main.rs` +16/−4 (weather reporting split into `report_script_weather`) | Small: our `main.rs` insertion at 1411 is 7+ lines from it |
| Retired-scene save persistence (#2764 `0c251373`), mod diagnostic CLI (#2742 `ee06428f`), AddSpell guard (#2775) | `nvf-play/src/save*`, `fnvtool` | No |
| Combat/use-weapon (#2760, #2770 `be6db094`, #2776, #2748, #2744, #2767 god mode) | `use_weapon.rs`, `npc_combat.rs`, `combat.rs` | No |
| Misc (#2773 pickpocket, #2752, #2771, #2777 notes) | small | No |

**Nothing rendered/platform/performance-related landed.** `engine/vendor/**` and `engine/nvforever/src/terrain.rs` are untouched between `f4dbc82` and `be6db094`. Our perf claims therefore do not have to be re-measured against a changed renderer — only against the rebase itself.

---

## 5. Issues

| Issue | Labels | State | Overlap with our work | Verdict |
|---|---|---|---|---|
| **#1253** Performance testing and profiling: find what slows the game down | `help wanted`, **`human contributor`**, `performance` | open, 2026-10-31, 2 comments (owner baseline table; spooknik says he is building profiling tooling, 2026-11-01) | **Direct.** Asks for hardware/method/numbers baselines and per-hotspot issues. Our Apple numbers (Novac/Strip/McCarran/Goodsprings, 155–245 fps, bindless 11.7→5.5 ms) are exactly the requested artefact. | **(c)/(d) — do not claim, do not comment.** `CLAUDE.md` "Claiming work": issues labelled `human contributor` "never claim one, comment on it, branch for it or open a pull request against it" (owner decision 2026-10-31, #1254). Route the numbers through the maintainer or a human contributor. |
| 22 open `performance` issues (e.g. #1387 transform propagation, #1374 FP-arm shade light 3.6 ms, #1404 character-controller hull, #2081/#2082/#1797 physics, #1799 AI chain, #1956 build time, #2414 bilinear upscaler, #1882 compute pool on restricted CPUs) | `performance` (+ variants) | open | None of them are ours; #1882/#2414 are the two most "platform-adjacent" and would change the perf profile we measured | (c) — but they are the pool our numbers feed once a human owns #1253 |
| `good first issue` | — | **0 open** | — | — |
| macOS / Apple Silicon / Metal / aarch64 | — | **0 issues, 0 PRs** (searches: `macos` 5 hits, all Linux/CI; `"apple silicon"` 0; `metal in:title` 0; `aarch64` 0) | The port is unclaimed | supports opening our own issue first |

Precedent to cite in our issue: **PR #2107** (closed, 2026-11-12) "Linux: the memory budgets are read, the GPU press check works, and stress runs record" and **#2301** (closed) "Report Linux native crashes in the run log" — the project has accepted Linux platform work of exactly this shape before.

---

## 6. Ranked adoption list

**Rank 1 — (b) Rebase onto `be6db0948d` before anything else.** 104 commits, 0 conflicts today (`merge-tree` clean). Mandatory and cheap; do it before opening the issue's PR so the branch matches what reviewers see.
*Adopt as part of it:* the `nvf-dlss-files` extraction (#2769) — we inherit it, we do not re-do it. No other landed work is worth taking.

**Rank 2 — (b)/(d) Reconcile with #2669 before we publish the bindless commit.** It is the *only* PR that rewrites a line we own. Two concrete options:
- If **#2669 merges first**: re-apply our pair onto its line, `#[cfg_attr(target_vendor = "apple", bindless(limit(64), index_table(range(50..57), binding(100))))]`, and re-check the budget: `NifSurface` becomes 5 textures (51,52,53,54,56) + 2 samplers (52,55) = 7 slots → 7 × 64 = 448 ≤ Metal's 1024. Still fits; the 64 cap stays necessary (7 × 512 = 3584).
- If **we merge first**: leave a note in our PR description that any new binding in `NifSurface`/`TerrainLayers` must respect the documented formula, so #2669's author extends the `range` and re-checks the Apple budget. Our `798537e` doc comment already says this in prose; make it a one-line formula so it is checkable.

**Rank 3 — (a) Adopt the "budget formula" framing in the comment.** Our comment says "3 textures × 512 = 1536"; after #2669 that is wrong, and a reviewer will notice. State it as `slots × (textures + samplers) ≤ max_binding_array_sampler_elements_per_shader_stage (1024 on Metal, 2048 on desktop Linux/Windows)` and list current counts for both materials. Cheap now, avoids a wrong doc on merge.

**Rank 4 — (d) Ask the maintainer about the Apple cfg idiom.** Upstream writes *inline* `#[cfg(windows)]` / `#[cfg(not(windows))]` on items (see `memory_budget.rs` `#[cfg(windows)]`/`#[cfg(not(windows))]` pairs at 175/183/189, `anti_lag.rs`). We introduced *whole-file stub modules* selected by `#[cfg_attr(target_vendor = "apple", path = "anti_lag_apple.rs")]`. Functionally equivalent; stylistically new to the repo, and the stub files (58 + 48 lines) are pure `#[cfg]` duplication of the module doc. Expect a review comment. Decide before the PR: propose inline `#[cfg]` for the ~6 entry points, keep stubs only if the API surface is wider than it looks.

**Rank 5 — (c) Everything else in the PR queue.** #2800/#2799/#2653/#2801/#2780 only need a *re-test* after they merge, not adoption:
- `#2800` adds `--frame-cap` and a `fg_cap` divisor — Windows-only DLSS-G semantics; our Apple path refuses Streamline at `dlss::render_plugin`/`ffx_api` anyway. Re-check only that `main.rs`'s new `--frame-cap` arg does not collide with our test aid block (it does not: 528/1510 vs 1411).
- `#2780` bumps vendored **naga** (+41 703 lines) to fix SampleMask SPIR-V. naga is what emits our MSL on Metal, so a naga bump can change our shader output even when our code is untouched. When it lands: re-run the Apple smoke render (Goodsprings/Novac) before claiming the port still renders identically. Do **not** rebase onto it now — it is an unmerged 100-file vendor drop.
- `#2653`/`#2801` rewrite terrain surface building; they change `TerrainCache` and add new textures/samplers over time. Our 2-line budget change survives textually, but the Apple perf numbers (bindless measured on *stored* terrain) become stale for smoothed terrain. Re-measure, do not re-adopt.

**Rank 6 — (c) Stale branches.** Nothing adoptable. `claude/parallax-height-maps` is the single watch item (it touches `nif_material.rs` and vendors `bevy_pbr`); if it is revived, it collides with the same line as #2669.

---

## 7. What our PR must rebase onto first

### 7.1 Ordered steps

1. **Fetch and rebase onto `be6db0948d`** (upstream `main`, 2026-11-16 06:33Z):
   ```
   git fetch origin main            # be6db0948d
   git rebase origin/main           # 4 commits; merge-tree says clean
   ```
   Verified: `git merge-tree --write-tree HEAD origin/main` → exit 0, no conflict list, tree `ebb0dc9cb4461bfca4d5200843b065a7bcea626f`.
2. **Re-read `engine/nvforever/src/dlss/mod.rs` after the rebase.** Upstream removed `download` module, `security`, `ENV_DIR`, `FOLDER_NAME`, `FILES`, `FG_FILES`, `FolderSource`, `resolve_folder`, `parse_sha256` and now re-exports `nvf_dlss_files::download` (commit `dc8de01d`, PR #2769). Our commit touches only the doc block at `render_plugin` (~line 1030 → ~997 after the −33 shift). Check the doc still names the right places ("the download … live in `nvf-dlss-files`" — our comment does not mention the loader at all, so this should be a no-op, but confirm `render_plugin` is still the only `WgpuSettings` site).
3. **Confirm `nvf-dlss-files` builds for `aarch64-apple-darwin`.** It is a new crate in the *engine* workspace (`engine/Cargo.toml`), Windows-shaped by design; upstream's `316b3f91` and `f032d35f` ("names used only on Windows no longer unused off it") show it is meant to compile off-Windows, but Apple has not been tried. If it needs a gate, that is a legitimate part of our PR.
4. **Split the branch before publishing** (repo rule: one issue per PR, focused commits):
   - PR A — platform port: `1b75f5d` (10 files). Issue: "Build and run on macOS/Apple Silicon (Metal)".
   - PR B — bindless budget: the `nif_material.rs` + `terrain.rs` hunks of `4a58f91`, plus `7194142` + `798537e`. Needs *measured* numbers in the description; `7194142`'s message still says "Unmeasured", which cannot ship as-is.
   - PR C — `NVF_TEST_RUN_UNFOCUSED` test aid (the `main.rs` hunk of `4a58f91`). Small, independently reviewable, and the maintainer may want it for smoke runs.
   Do not ship the `exp-*` branches.
5. **Then** reconcile with #2669 (§6 rank 2) and open the draft PRs.

### 7.2 Conflict matrix (as of today)

| Our commit | File:line | Collides with | Severity |
|---|---|---|---|
| `4a58f91` | `nif_material.rs:407` | **#2669** (same attribute, `range(50..54)`→`range(50..57)` + 2 textures + 1 sampler); *if revived*, `claude/parallax-height-maps` | **High — one line, but it is the exact line.** Textual + semantic (budget must be recounted) |
| `4a58f91` | `terrain.rs:178` | #2653/#2801 (same file, nearest hunk 45 lines away at `TerrainCache`) | Low |
| `4a58f91` | `main.rs:1411` | #2653/#2801 (`main.rs` hunks at 1423-era, 7+ lines below); #2800 (528/1510) | Low |
| `1b75f5d` | `main.rs:75/78` (`mod anti_lag`, `mod nv_low_latency`) | #2801 (adds `mod terrain_lod; mod terrain_wireframe;` at 181) | Low |
| `1b75f5d` | `frame_pace.rs:484` | #2800 (`wait_for_cap` at 406) | Low |
| `1b75f5d` | `frame_gen.rs:340/358` | #2799 (adds `stop_presenters` at 469) | Low |
| `1b75f5d` | `dlss/mod.rs:1030` | #2800 (144/268), #2799 (top doc), **already-landed** #2769 (121–190, ~1053) | Low textual; **re-read required** (landed) |
| `1b75f5d` | `vendor/bevy_render/{lib,renderer/mod,settings}.rs` | #2780 (vendor/naga), #2800 (vendor/wgpu-hal) — different crates | None textual; watch Cargo.lock |
| `1b75f5d` | `ffx_api.rs`, `memory_budget.rs` | nothing open touches them | None |

### 7.3 Checks the PR must pass (repo-defined)

- CI is **Ubuntu-only** (`docs/design/dependencies.md`: "Windows and macOS are not run in CI"). So: `cargo deny` both workspaces, root + engine `cargo test`/`cargo clippy --release --locked -- -D warnings`, and the Python self-tests. Our `cfg(target_vendor = "apple")` code is *not compiled* on Linux, so any dead-code/unused-import warning it would produce there is invisible — the reverse (unused items on the non-Apple path, e.g. `adapter_name`, `disabled_features`) **is** visible and must be clean.
- `constants`: `python tools/smoke plan` lists the checks our changed files call for — run it (read-only) and say in the PR which scenarios we could not run (no Windows/NVIDIA GPU, and game data must not be committed).
- Process: **issue first** (`CLAUDE.md`, owner decision 2026-10-30 #919 — no PR from nothing), **draft PR with the first commit**, `Fixes #n`, DCO sign-off (`git commit -s`), commit attribution lines.
- Clean-room: no screenshots or frames rendered from game data may be committed (game-data-guard refuses images). Our perf numbers must be text.

---

## 8. Open questions for the maintainer (ask, do not guess)

1. **macOS support status.** Is an Apple Silicon backend wanted in-tree, or is it a personal fork only? Nothing exists in issues, docs or CI today. (`docs/development.md`/README mention Windows and `nvforever.sh` on Linux only.)
2. **`cfg` idiom.** Stub modules via `cfg_attr(path = …)` (ours) vs inline `#[cfg(not(windows))]` on items (repo's existing style in `memory_budget.rs`, `anti_lag.rs`)?
3. **Vendored `bevy_render` patch.** We add `cfg(all(feature = "raw_vulkan_init", not(target_vendor = "apple")))` in 3 files. Is the preferred approach instead to disable the `raw_vulkan_init` feature for Apple in `engine/Cargo.toml`? (Cheaper diff, but the feature also carries the Windows device-creation path they depend on.)
4. **Bindless budget.** Is a per-platform `limit(64)` acceptable, or would they rather see the budget test fixed so both materials stay on one setting?
5. **#1253.** How should an AI session's Apple Silicon baseline reach the human contributor who owns that issue — through the maintainer, or as an issue of its own that #1253 can link?

---

## 9. Verification log (so the next session can re-check cheaply)

```
# state
git -C nvf log --oneline -5 apple-silicon      # 798537e, 7194142, 4a58f91, 1b75f5d, f4dbc82
git -C nvf rev-parse origin/main fork/main     # be6db0948… and be6db0948… (identical)
git -C nvf merge-base HEAD origin/main         # f4dbc82f80691c08ecc3d4724de996b9989af835
git -C nvf merge-tree --write-tree HEAD origin/main
#   -> ebb0dc9cb4461bfca4d5200843b065a7bcea626f   (clean, no conflict list)

# API (all GET, unauthenticated; 60 req/h budget, ~39 used)
/pulls?state=open                                   -> 28
/pulls/{n}/files  x28                               -> per-file patches (cached to /tmp/prfiles)
/branches  (both repos)                             -> 15 / 25
/compare/f4dbc82...be6db09  (fork repo)             -> ahead_by 104, 165 files
/issues/1253 + /comments                            -> human-contributor reservation
/search/issues (labels: help wanted, good first issue, human contributor,
                 macos, "apple silicon", metal, aarch64) -> 1 / 0 / 1 / 5 / 0 / 0 / 0

# local git reads
git diff f4dbc82..HEAD --unified=0                  -> 13 files, +218/−18, anchors in §1
git diff --stat origin/main fork/<stale-branch>     -> ~0.9–1.2 M lines behind (stale)
```

Nothing in the upstream or fork repositories was modified; the only file written by this session is this report.
