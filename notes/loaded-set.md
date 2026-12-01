# The loaded area: one setting, one set (design + patch)

Date: 2026-11-16. Repo: the NVForever checkout at
`…/T/opencode/nvf`. **Not built and not run** (the orchestrator builds). Patch:
`reports/patches/loaded-set.patch` (applies cleanly to `HEAD`; verified with
`git apply --check` in a `git archive HEAD` tree).

## 0. Short version

Today three things decide what "loaded" means:

1. the renderer: `Streamer::radius` (`--radius`, default 2) → `(2r+1)²` cells drawn;
2. the scripts: `Game::cells_around`, a **hard-coded `-2..=2`**;
3. the AI: `Streamer::loaded`.

The fix makes **one number** — the streaming radius — the definition, and derives all
three from it:

* `GameConfig::loaded_radius` carries that number into the script game
  (`Game::loaded_radius()`), so `cells_around`, `HasLoaded3D`, triggers, `GetNearCells`,
  `GetFirstRef`'s loaded test, the compass, encounter zones and the respawn clock all see
  the square that is drawn;
* `GetGridsToLoad` answers the *setting's* grid, `2r + 1` (5 → 7), never the volatile
  drawn count — that is the parity shim;
* the cell buffer (AI Mid-High) becomes `max(36, (2r+2)²)`, so it can never be smaller
  than the loaded square;
* `--radius` is clamped to `0..=8` with a warning (`MAX_LOADED_RADIUS`; `Game::scan_cells`
  already clamps depths to 8).

At `--radius 2` every value is the same as before (25 cells, 5, ±2, 36) on every path;
§5 argues it line by line.

## 1. What each consumer actually needs

Read from the code (`engine-limits.md` §2.1, §2.6, §5 T1-T6, plus the sites themselves):

| Consumer | Where | What it means by "loaded" | Should follow the radius? |
|---|---|---|---|
| `Game::loaded_cells` (the script set) | `game.rs` | cells whose references run GameMode/OnLoad/OnReset, whose triggers fire, and that `HasLoaded3D` answers for | **Yes** — this is the bug |
| `cells_around` | `game.rs:5247` | the square loaded around the player's cell | **Yes** (the actual edit) |
| `HasLoaded3D` | `functions/objects.rs:338` | ref present and its cell in `loaded_cells` | follows automatically |
| Triggers (OnTrigger, gas traps) | `script_trigger.rs:188-220`, `gas_traps.rs:50` | the script set | follows automatically |
| `GetFirstRef`/`GetNumRefs`/`GetRefs` | `nvse_refs.rs:62-70` | scan depth given by the caller; the *loaded* filter was ±2 | **Yes** for the loaded filter |
| `GetGridsToLoad` | `nvse_items.rs:272` | *the setting* (`uGridsToLoad`), per the wiki: "the effective value of the uGridsToLoad ini setting" | **Yes, as a setting**: `2r+1` |
| `GetInGrid` / `GetInGridInCell` | `nvse_items.rs:280` | grid distance from the centre cell; depth default in our code 2 | **No — contract-fixed**, see §3 |
| `GetNearCells` | `nvse_sup4.rs:139` | the `loaded_cells` set, `-1` = all | follows automatically |
| `GetBufferedCells`/`GetCellBuffered` | `nvse_jip12.rs`, `cell_buffer.rs` | the AI's Mid-High buffer | **Yes**, via the buffer size |
| Compass | `compass.rs:379` | actors in `loaded_cells` | follows automatically |
| Respawn (72 h clock) | `respawn.rs` | cells leaving/entering `set_loaded` | follows automatically (behaviour changes at r>2 — risk) |
| Encounter zones / leveled actors | `zones.rs`, `set_loaded` | new cells at a load | follows automatically |
| AI high process | `residents.rs::process_levels` | `streamer.loaded` | already followed; now agrees with scripts |
| Cell buffer (Mid-High) | `cell_buffer.rs` | cells drawn recently, capacity 36 | **Yes** — capacity must scale |
| LOD cut-out, object/actor fades | `lod.rs`, `fade.rs`, `draw_distance.rs` | `streamer.loaded` / `--radius` | already the radius |
| Pip-Boy local map | `pipboy/data/outline.rs:20-45` | **the original's 5×5** map window | **No — fidelity constant** |

## 2. Design

### 2.1 The shared truth is the radius, not the live `loaded` map

The tempting reading of "derive the script set from the streamer" is to mirror
`Streamer::loaded` every frame. That is wrong here, for four concrete reasons:

* `loaded` is a **drawing** set: it keeps cells for one extra step while they fade out
  (`world.rs`, the `steps(c) > r + 1` test), so mirroring it would keep scripts loaded in
  cells the player has left and delay their 72 h reset clock.
* cells appear in `loaded` only when their **models finish spawning** (`CellSpawn`,
  `spawn_ref`), spread over frames; `OnLoad` would move from "the cell loads" to "the last
  mesh arrives" — a visible timing change in shipped scripts, and a change at `--radius 2`.
* an interior is stored as the placeholder key `(i32::MIN, i32::MIN)`, not a cell FormID,
  so the map is not even a set of cells.
* the original itself has no per-frame set: `uGridsToLoad` is **one setting** that sizes
  the drawn square and the loaded set together. `--radius` is that setting.

So the single source of truth is `--radius` (`Streamer::radius`), which is what the
streamer's `want` set is computed from, and the script set is derived from the *same*
number. The live `streamer.loaded` remains a transient view of it.

### 2.2 The flow

```
Args --radius ──► Streamer::radius ──────────────► want square drawn (world.rs)
      │                                        └─► AI high process (residents.rs)
      ├─► CellBuffer::new(radius) ─────────────► AI Mid-High capacity (cell_buffer.rs)
      └─► nvf_play::LoadedRadius (Bevy resource, inserted before PlayPlugin)
                │
                └─► ScriptState.loaded_radius ──► GameConfig::loaded_radius
                                                        │
                          Game::loaded_radius() / Game::grids_to_load()
                              ├─ cells_around (±r, 5×5 by default)
                              ├─ GetGridsToLoad = 2r+1
                              └─ ref_walk_list's loaded filter (±r)
```

`GameConfig` (not a new `Game` field) carries it, because `Game::restore` already copies
`self.game.cfg`, so a save restored mid-run keeps the engine's area with no extra code.

## 3. Truth-following vs contract-fixed

| API / behaviour | Answer | Why |
|---|---|---|
| `Game::loaded_cells`, `HasLoaded3D`, triggers, GameMode/OnLoad/OnReset, respawn clocks, encounter zones, compass, `GetNearCells`, `GetFirstRef`'s loaded filter | **truth** (`±r`) | Their semantics are "the loaded area". The original's area is its `uGridsToLoad`; ours is `--radius`. |
| `GetGridsToLoad` | **the configured grid**, `2r + 1` | Documented as *the setting*, not an observation. It must not count cells mid-spawn, fading out or held by hysteresis — but it must be 7 when the setting is 7, as the original returns 7 with `uGridsToLoad=7`. At r=2 it is 5 (bit-identical). |
| `GetInGrid` default depth = 2 | **contract-fixed** | Kept at 2 whatever the radius. The wiki says the default is **0** and `-1` means uGridsToLoad; ours has been 2 since Layer 5, goldens and shipped scripts were recorded with it. Changing it would change `--radius 2` runs. It is deliberately *not* tied to the radius. Tested. |
| `GetRefsSortedByDistance` `-1` → 5 (`nvse_itr2.rs:1115`) | **untouched** | Its `-1` scans a radius of 5 and admits persistent refs of unloaded cells in that window. Reducing it to `r` would change radius-2 results. Listed as a follow-up below. |
| `GetFirstRef`/`GetNumRefs` `depth = -1` | **untouched** | Pre-existing: `-1` is not treated as "all loaded cells" (it scans the cell alone). A separate fidelity fix; if done, `-1` should mean `loaded_radius()`, not `grids_to_load()`. |
| Pip-Boy local map (`outline.rs` `EXTERIOR_SPAN`, the 5×5 draw) | **contract-fixed 5×5** | It reproduces *the original's* local map, a fidelity constant, not a streaming budget (§P1 of `engine-limits.md`: "do not change"). |
| Cell buffer capacity | **truth**, `max(36, (2r+2)²)` | A memory budget of the loaded area; must not fall below it, and 36 is exactly `(2·2+2)²`, so the default is unchanged. |

## 4. What changed (the minimal edit set)

1. `crates/fnv-game/src/game.rs`
   * `DEFAULT_LOADED_RADIUS = 2`, `MAX_LOADED_RADIUS = 8`.
   * `GameConfig::loaded_radius` (serde-defaulted to 2) — engine input, not saved.
   * `Game::loaded_radius()` (clamped 0..=8), `Game::grids_to_load()` (`2r+1`).
   * `cells_around` uses `loaded_radius()` instead of `-2..=2`.
2. `crates/fnv-game/src/nvse_items.rs`
   * `GetGridsToLoad` → `Game::grids_to_load()`.
   * `GetInGrid` documented as the parity shim; **no behaviour change**.
3. `crates/fnv-game/src/nvse_refs.rs`
   * `ref_walk_list`'s loaded filter → `scan_cells(here, loaded_radius())`.
4. `engine/nvf-play/src/lib.rs`
   * `pub struct LoadedRadius(pub i32)` (Bevy resource, default 2), `init_resource` in
     `PlayPlugin` so an engine that says nothing gets the original's 5×5.
5. `engine/nvf-play/src/script.rs`
   * `ScriptState.loaded_radius` read from `LoadedRadius` in `ScriptPlugin::build`;
     `Runtime::new` puts it in `GameConfig`; `Runtime::restore_save` inherits it through
     `self.game.cfg`.
6. `engine/nvforever/src/main.rs`
   * clamp `--radius` to `0..=MAX_RADIUS` with a warning (one `eprintln!`, before anything
     reads it);
   * `insert_resource(nvf_play::LoadedRadius(args.radius))` before `PlayPlugin` builds;
   * `Streamer.buffer: CellBuffer::new(args.radius)`.
7. `engine/nvforever/src/cell_buffer.rs`
   * `exterior_cells(radius) = max(36, (2r+2)²)` (36 at r=2, 64 at r=3);
   * capacity is a field, `CellBuffer::new(radius)`, manual `Default` = the original's;
     `remember` uses the field.
8. `crates/fnv-game/tests/loaded_area.rs` (new, registered as `mod loaded_area;` in
   `tests/main.rs`; that file is the single integration test binary, so a `[[test]]`
   entry is not needed).

Not touched: parity goldens, scenarios, `tools/`, `docs/` (no doc page describes the
loaded set's code path), the Pip-Boy local map, `process.rs`.

> Note: the working tree also contains another agent's in-flight `--spot-shadows`
> changes (`engine/nvforever/src/lights.rs` and three hunks of `main.rs`). The patch
> deliberately contains **only** the loaded-area hunks; they do not overlap those.

## 5. `--radius 2` is bit-identical

| Point | Before | After at r=2 |
|---|---|---|
| `GameConfig::default()` | (no field) | `loaded_radius: 2` |
| `cells_around` loop | `-2..=2` | `-2..=2` (via `loaded_radius() == 2`) |
| `GetGridsToLoad` | `5.0` | `2·2+1 = 5.0` |
| `ref_walk_list` loaded filter | `scan_cells(h, 2)` | `scan_cells(h, 2)` |
| ScriptState radius | (none) | `LoadedRadius(2)` from `args.radius` (default 2) |
| `Runtime::new` cfg | default cfg | same cfg + `loaded_radius: 2` |
| Cell buffer capacity | `EXTERIOR_CELLS = 36` | `max(36, 6²) = 36` |
| `--radius` clamp | none | no-op for 2 |
| Systems / schedule | — | no new system; one resource inserted |

The only other value that changes is `GameConfig`'s derived `Serialize`/`Debug` output
(one extra field); no golden or report serialises `GameConfig` (checked: the runner builds
it from `Input`, the snapshot does not include it).

## 6. `--radius` extremes

* **Negative** (was broken: `-r..=r` empty, and `(2r+1) as usize` in `timelapse`/ready
  checks could wrap): clamped to 0 — one cell drawn and script-loaded.
* **0 / 1**: supported; the script square now matches the drawn square (1 or 9 cells)
  instead of staying 25. Not the default, so parity is unaffected. The buffer stays 36
  (never below the original's).
* **3-8**: the intended range. 8 is 17×17 = 289 cells, buffer 324.
* **> 8**: clamped with
  `warning: --radius N: the loaded area is 0 to 8 cells each way; using 8`. Rationale:
  costs grow with the square (residency ~2× at r=3, ~11.6× at r=8), and
  `Game::scan_cells` clamps a depth to 8, so a larger radius could not even be walked.
  Above 8 the old engine was already silently corrupt (buffer 36 < loaded square).

## 7. Tests added

`crates/fnv-game/tests/loaded_area.rs` (synthetic plugin, the style of
`tests/nvse_itr2.rs`: a worldspace with a 9×9 grid of exterior cells, markers in (0,0),
(2,0), (3,0)):

1. `the_default_radius_is_the_originals_five_by_five` — 25 cells exactly, `grids_to_load`
   5, `GetGridsToLoad` 5, `HasLoaded3D` 1 for the ±2 ring and 0 for the third.
2. `a_wider_streaming_radius_loads_the_same_square_for_scripts` — 49 cells, 7, and the
   third ring is `HasLoaded3D 1`.
3. `the_reference_walk_follows_the_loaded_square` — `GetNumRefs 0 3 0` counts 2 at r=2 and
   3 at r=3 (the third-ring ref is persistent-only at r=2).
4. `get_in_grid_keeps_its_fixed_depth` — pins the parity shim: the third-ring ref is
   loaded (`HasLoaded3D 1`) yet `GetInGrid` (default 2) is 0; an explicit depth 3 is 1.

`engine/nvforever/src/cell_buffer.rs` (unit tests):
* `the_buffer_is_never_smaller_than_the_loaded_square` — 36 at r=2, 64 at r=3, `> (2r+1)²`
  for 0..=8, 36 for negative;
* `a_seven_by_seven_grid_is_not_evicted_by_the_cells_left_behind` — 49 drawn + 7 left =
  56 survive in a 64-cell buffer (this fails on the old fixed 36).

Existing `cell_buffer` tests still construct `CellBuffer::default()` and expect 36 — the
manual `Default` keeps them green.

## 8. How to verify

```sh
# The new tests
cargo test -p fnv-game --release --locked --test integration loaded_area::

# The buffer unit tests (bin target)
(cd engine && cargo test --release --locked -p nvforever --bin nvforever cell_buffer)

# The full gates the repo asks for (crates/ and engine/ changed)
cargo test --workspace --release --locked
cargo clippy --workspace --all-targets --release --locked -- -D warnings
(cd engine && cargo test --release --locked)
(cd engine && cargo clippy --release --locked --all-targets -- -D warnings)
```

Runtime check (Goodsprings, the script log line is `debug!`, so raise the subsystem):

```sh
RUST_LOG=nvf_play::script=debug cargo run --release -p nvforever -- \
  --play --cell Goodsprings --radius 2 2>&1 | grep "cells loaded for scripts"
# → 25

RUST_LOG=nvf_play::script=debug cargo run --release -p nvforever -- \
  --play --cell Goodsprings --radius 3 2>&1 | grep "cells loaded for scripts"
# → 49   (and the AI/compass now see the same 49)

cargo run --release -p nvforever -- --play --cell Goodsprings --radius 9
# → "warning: --radius 9: the loaded area is 0 to 8 cells each way; using 8", 289 cells
```

What to look for beyond the count, at `--radius 3`: an NPC on a package at 12-14k units
now reports `HasLoaded3D 1` and appears on the compass; triggers in the new ring fire;
`GetNearCells -1` returns 49. At `--radius 2` the count and every golden must be exactly
as before.

## 9. Risks

1. **Behaviour at r>2 changes by design, and by data.** More OnLoad/GameMode blocks,
   triggers firing farther out, a bigger AI high set, a longer respawn interval for all
   loaded cells (T3/T4/T5 of `engine-limits.md`). That is why the radius stays 2 by
   default; the orchestrator's `--radius 3` runs are the first time the data meets the new
   set.
2. **Cost at r=3** is ~1.96× residency and a 7-cell-wide AI high set; the streaming budgets
   (`SPAWN_BUDGET`, `SPAWNS_PER_FRAME`, …) are still the 25-cell ones (P5). Expected
   symptom: longer cell-in times and frame-time spikes, not incorrectness.
3. **The clamp is new.** Values above 8 used to "work" (badly, with evicted cells); now
   they warn and saturate. Negative radii change from "loads nothing / may underflow" to
   0. Only non-default invocations are affected.
4. **Save/load across different radii**: the saved `loaded_cells` is replaced by the new
   square on the first script frame after the load (`player_cell = None` in
   `restore_save`); cells outside it start their reset clocks. Accepted; the original
   forbids lowering `uGridsToLoad` after a save, we do not.
5. **`GetInGrid` still answers the old 5×5 depth** while the area is 7×7. Deliberate
   (parity); a mod that computes a spawn square from `GetInGrid` without a depth keeps the
   old answer until the separate `0`/`-1` fidelity fix lands.
6. **Not compiled here.** The patch was applied to a pristine `HEAD` archive to prove it
   applies; type-checking is the orchestrator's build. The one syntactic risk worth a
   look is the new `GameConfig` literal in `Runtime::new` (it uses `..GameConfig::default()`)
   and the two `ScriptState` literals that gained a field.
7. **Follow-ups, not in this patch:** `GetFirstRef`/`GetNumRefs` `depth = -1` meaning
   `loaded_radius()`; `GetRefsSortedByDistance`'s `-1` honouring the radius; a settings row
   for the radius (P6); outer-ring AI cadence (P4) before the default moves to 3.
