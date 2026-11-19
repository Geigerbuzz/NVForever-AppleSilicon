# The simulation thread

Status: stage A wired and testable (`NVF_SIM_THREAD=1`); stage B slice 1 (the read-only
`GameView` and the `GameCommand` queue) is in, with the remaining ownership work listed at
the end. Reports: nvf-investigations 22 §5.2 and 19 §4.4 (D4).

## What runs where

```
main, frame N                            worker "nvf-sim-script"
-----------                              -----------------------
PreUpdate  join N-1  ←───────────────┐
Input/Physics/Activation             │
Scripts    pre-tick work, queue N ───┼─→ apply N: ScriptRunner moments, Game::tick,
           (no tick)                  │   runtime tail (aid, talk, inventory)
Last       submit N (runtime + scene)─┘
PostUpdate/render of N overlaps the tick
```

`join` runs before Bevy's `InputSystems`, so the runtime and `SimState::world` are back
before anything can read them. The worker's world is authoritative for the batch: main
takes the runtime out of `ScriptState` at submit and never touches it (or
`SimState::world`, which travels with it) until the join. `PushObject` is the one physics
write a script makes; the worker returns `PushOp`s and main applies them before its next
physics step.

The tick's ray caster is `fnv_phys::QueryScene`: the colliders, their absolute poses and
the broad-phase BVH copied after `PlaySet::Physics`. It answers bit-identically to the
live `Queries` (test `a_query_scene_answers_as_the_live_world`). Bodies are not copied;
the few dynamic colliders are listed for `Filter::no_dynamic`. The copy costs about
0.13 ms in release (0.29 ms in the unoptimised test profile) at 1.2k colliders; this is
the pipeline's main-thread cost besides the pre-tick work and effect application.

## What is gated

The 60 Hz gameplay clock already gates `script_trigger::update` and `Game::tick`
(`NVF_GAMEPLAY_HZ=60`). It also gates the work that matters to the ScriptRunner mods:
their `SetGameMainLoopCallback` callbacks, `ScriptWait` continuations and event handlers
run inside `Game::tick`, which this worker owns. The ScriptRunner `.txt` files themselves
are one-shot moments (`Moment::Restart`, `Load`, `NewGame`), not a per-frame run in this
tree: the engine calls `run_script_runner` only at those moments (`script.rs`). The
pipeline puts the `Load`/`NewGame` runs in the tick batch too. The frame of a load or a
new game is kept synchronous so the file's position relative to `observe_inventory`, the
used items and the `NewGame` event is exactly today's; those are one-shot frames, not the
p50 path.

## Latency and correctness

- Script effects are applied one rendered frame later: +8.3 ms at 120 fps, +16.7 ms at
  60. Player input, the camera, physics and the crosshair are not delayed: they are on
  main and never wait for the script worker.
- The runtime's `Game` state itself is current for `Input`/`Physics`/`Activation` of the
  next frame (tick N is installed before frame N+1), so only effects and the AI's view of
  the same frame move.
- Two-tick frames, menus and the pause/loading paths use the synchronous `run_scripts`:
  the trigger update between two ticks sees the first tick's state, and a script menu
  sees its own tick.
- Input is journaled per submitted step (`InputJournal<JournalInput>`), events carry
  `(step, seq)` (`EventQueue`), and snapshots are generation-stamped
  (`SnapshotBuffer`, `SimView`). `NVF_PLAY_TEST_SIM_DIGEST=1` logs
  `game_state_digest` (the save snapshot: refs, quests, instances, RNG, effects) every
  300 ticks.
- Determinism test: `script::pipeline::tests::the_same_journal_gives_the_same_digest_serially_and_on_a_worker`
  runs 30 ticks with one journal serially and through the worker and compares the digest
  and the whole event sequence. `sim_thread` tests cover the journal, event order,
  triple buffer and pose sort.

## Flags

- `NVF_SIM_THREAD=1` (or `scripts`): the script pipeline. Default off.
- `NVF_SIM_THREAD_SNAPSHOT=1`: also publish the batch's changed ref poses, sorted by
  owner, into `SimView` (`PoseCommit::collect`). Off until the readers are moved.
- `NVF_PLAY_TEST_SIM_DIGEST=1`: log the state digest with the `sim thread:` statistics.
- `NVF_COMPUTE_THREADS=<2..8>` and `NVF_PLAY_TEST_ASYNC_THREADS=<n>`: override Bevy's
  compute and async pool sizes for an A/B (the defaults are `task_budget`'s). The chosen
  sizes are logged once as `task pools: io <n>, async <n>, compute <n> (cores <n>)`.

## Threads on the baseline machine

The baseline is 10 cores (M4 base: 4 performance + 6 efficiency; the measurement machine
is a 10-core M2 Pro), with the 8-core M1 mini as the graceful-degradation case:

| thread | count |
|---|---:|
| main (ECS/presentation/script effects) | 1 |
| render | 1 |
| simulation worker (`nvf-sim-script`, dedicated OS thread, `QOS_CLASS_USER_INTERACTIVE`) | 1 |
| Bevy io | 1 |
| Bevy async compute | 2 (≥10 cores), 1 below |
| Bevy compute (ceiling) | `(cores - 3).clamp(4, 8)` = 7 (10), 5 (8) |

The pools therefore get 10 threads on 10 cores and 7 on 8; the compute pool has 7 and 5.
The old cap of 6 is gone. Only 6 of the 10 cores are performance cores and macOS places
pool tasks on efficiency cores too, so the effective compute parallelism on the
measurement machine is 6: every parallel path in this design is chunked and thresholded
rather than assuming one task a core. The sim worker is not a pool task: it owns `Game` for
the whole frame, so it must be one named OS thread, and its QoS is raised so the scheduler
keeps it on a performance core. On an 8-core machine the sum (main 1 + render 1 + sim 1 +
pools 7) is 10 for 8 cores, deliberately: the sim worker is idle during most of the render
phase it overlaps and the pool tasks are short. `NVF_COMPUTE_THREADS` (2–8) and
`NVF_PLAY_TEST_ASYNC_THREADS` override the sizes for A/B runs.

## Stage B: what remains

Stage B is built in slices. Slice 1 (in the tree, uncommitted at the time of writing) puts
the read side in place without moving the owner:

- `nvf_play::game_view::GameView` is an `Arc`-shared, generation-stamped snapshot of what
  presentation reads: the player and its HUD numbers, quests and stages, the materialised
  refs and their names, globals, the clock, menu/pause/loading state, the actor alert
  projection, the refs a script turned or resized, the UI-tree flags the tile HUD needs,
  and the step's events. `GameView::latest` hands out `&GameViewState`; there is no
  mutable access. It is captured on main after the tick (`game_view::publish`, after
  `run_scripts`; `apply_tick_outcome` records the step's events) and only on a frame that
  ticked.
- `nvf_play::game_command::{GameCommand, GameCommands}` is the mutating side's queue:
  `UseItem`, `ConsoleLine` and `MenuAnswer` are routed today and applied at
  `TickPoint::BeforeTick` in `run_scripts`, where the engine's item and console queues
  were drained; `Activate`, `DialogueChoice`, `Save`, `Load`, `NewGame` and `Vats` are
  declared for the systems slice 2 turns over.
- Readers moved to the view: both dialogue looks, `moved`, `script_draw::follow`, the
  HUD's numbers/sneak/detectors, quest messages' AutoDisplayObjectives/KillQuestUpdates,
  the tile HUD's hide rule, and nvforever's `alert`, `creature_pace` alert stance,
  `creature_stance` and `sneaking`. The test
  `nvf_play::game_view::tests::a_view_answers_as_the_live_game_does_for_refs_quests_and_globals`
  holds the snapshot to the live state, and
  `capturing_a_view_leaves_the_state_digest_alone` holds it to the save digest.

What the slice does not move:

1. **Physics/AI ownership.** `PhysState` and `residents::drive` still run on main; the
   worker gets a `QueryScene` instead of the world. Moving them needs the character
   plans and `apply_move` to stay ordered and the cell-stream insert queue to go through
   the worker (`SimOp`), as report 22 §5.2 says.
2. **The NIF mirror.** It is a two-way bridge: it drains `Game::scene` edits and publishes
   node trees back for scripts to query. It stays on the live `Game` until the scene
   mirror has a command channel of its own; the view carries no mutable scene.
3. **The tile tree.** Tiles read *and write* `Game::ui_tree`; the view carries only the
   three flags the hand-built HUD's hide rule needs. Moving the tile menus is a UI
   ownership decision, not a read-only conversion.
4. **The remaining mutating systems.** Activation, inventory use, VATS, save/load and new
   game still call `Game` in place. Their `GameCommand` variants are declared; wiring
   them is slice 2.
5. **Save/load.** `write_final` drains a tick in flight; a save made between `Scripts`
   and `submit` is safe (the runtime is still on main), but a future worker-owned physics
   state needs the same drain on save.
6. **The 5 s quest burst.** The worker still takes 5–7 ms on burst frames; the pipeline
   hides it under the render phase (it does not remove it), and the main thread waits at
   the join if the render phase is shorter than the burst.

Slice 2 (the owner move) needs: the capture replaced by the worker's published
`GameViewState` (same readers), a scene command channel for the NIF mirror, the tile tree
moved with the UI, and the mutating systems' commands applied by the simulation at their
declared points.
