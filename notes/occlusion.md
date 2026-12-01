# occlusion — authored planes now reach the world camera, exteriors stay an opt-in

Implementation note, 2026-11-16, branch `exp-shipped-bugs`, repo `…/opencode/nvf`.
Follows `reports/dense-refs.md` §3 (planes) and §4 (room-less interiors). **Nothing was
built, tested or launched**; the patch is in `reports/patches/occlusion.patch` (4 files,
90 insertions / 25 deletions) and is applied to the working tree.

## What changed

### O1 — the eye is the world view's camera (`rooms.rs`)

`cull` found the eye with `Query<(&Camera, &GlobalTransform), With<nvf_play::PlayerCamera>>`.
`PlayerCamera` is inserted only with `--play` (`main.rs:2184`, in `setup`), so in every
`--explore` / `--cell` / `--pos` / screenshot / benchmark run:

- `eye` was `None`, so `shadows` was empty and `visible` was `None`;
- every plane test did nothing, and room/portal culling drew every room;
- the log line read `0 planes in front, 0 of M meshes hidden` and there was no
  `occlusion summary:` at exit.

It now uses `crate::fly::WorldCamera` — `(With<Camera3d>, With<FlyCam>,
Without<ReflectionCamera>)` (`fly.rs:29`), the codebase's established "where the player
looks from" query (`world.rs:312`, `lod.rs:586`, `grass.rs:297`, `water.rs:421`,
`imposters.rs:39`, `reflection.rs:405`, …). `main.rs:2162-2184` spawns the main camera with
`FlyCam` always and adds `PlayerCamera` to **that same entity** under `--play`, so play is
byte-for-byte the same camera. The stale-height comment and module notes now say so.

One caveat, stated plainly: this is not "0 by itself". It makes room/portal culling and
interior plane culling run in non-`--play` runs too (see the default-behaviour argument
below). That is the point of the fix: those runs render the game's own view.

### O2 — exteriors are a documented opt-in, not a measurement flag (`main.rs`,
`occlusion.rs`, `rooms.rs`, `docs/spec-notes/level-design.md`)

The switch already existed as `--occlusion-planes-outdoors`; the docs called it "for
measuring" and never said what it was for. It is now described as what it is: a supported
opt-in for worldspaces whose planes cover long linear sightlines (the Divide's exteriors
have 7–10 each), **off by default** because the plane rectangle can be bigger than the wall
it describes. The `--help` text, both module headers, and the level-design spec (prose and
the C3 row) say that, and name the Primm case as the reason.

Default is unchanged: **exterior planes remain off unless `--occlusion-planes-outdoors` is
passed.** The harness turns them on with that flag; no INI row was added (see "Not done").

### Test (`rooms.rs`)

`planes_use_the_world_camera_not_only_the_player_camera` builds a minimal `App` with `cull`,
a wall plane at game x = 100 and a box wholly behind it, and asserts:

- a `Camera3d` + `FlyCam` camera (no `PlayerCamera`: the `--pos` case) hides the box —
  `RenderLayers::layer(CULL_LAYER)` + `RoomHidden` are inserted;
- a `Camera3d` without `FlyCam` is not the view, gives no eye, and hides nothing.

That is the regression this patch fixes, in one test. The pure geometry tests
(`occlusion.rs`, `visible_spaces`) are untouched.

Run it (not run here):

```
cargo test -p nvforever rooms::tests::planes_use_the_world_camera_not_only_the_player_camera
```

## Default-behaviour argument

| Run | Before | After | Same picture? |
|---|---|---|---|
| `--play`, any cell | eye = `PlayerCamera` | eye = the same entity via `WorldCamera` | **yes, exactly** |
| `--explore`/`--cell`/`--pos`, exterior | no eye; planes off by default | no eye problem; planes still **off** unless the flag | **yes** (flag absent) |
| `--explore`/`--cell`/`--pos`, exterior **with** `--occlusion-planes-outdoors` | planes read but no eye → hid nothing | planes hide meshes | intentionally different (the flag was previously a no-op in these runs) |
| `--explore`/`--cell`/`--pos`, interior with rooms and/or planes | nothing culled | rooms/portals and interior planes cull, as `--play` already does | intended fix; matches `--play` |
| interior with 0 rooms, 0 portals, 0 planes (28 of 39 OWB interiors) | everything drawn | everything drawn | **yes** |

So: no output change at all for `--play`, and none for default exterior runs. The only
default change is that non-`--play` **interiors with authored room/plane data** now cull
like the game does. The report's own numbers in `frame-rate-audit.md:294-300` (OVWestSewers02
1,549 of 3,600 meshes, etc.) were taken under `--play`; those are now reproducible from
`--pos`. If a screenshot comparison needs the old "draw the whole interior" picture, it can
pass `--no-room-culling --no-occlusion-planes` — no new escape hatch was invented.

I did **not** touch the conservative occlusion test (`occlusion.rs:103-118`), `EYE_MIN`,
`PLANE_INSET` (there is no such constant in this checkout — see below), `MARGIN`, the
room membership rule, or the exterior read/caching path in `load`.

## Things deliberately not done

- **No inset / `MIN_BEHIND`.** `reports/dense-refs.md` §3.2 proposes shrinking each plane
  rectangle and requiring depth before trusting exteriors; **that code does not exist in
  this tree** (`grep PLANE_INSET` is empty). The task said to keep insetting as-is, so O2
  must stay default-off: a plane larger than its wall can still hide what is seen past it
  (Primm 0x00177B3D). Do the inset first if exteriors are ever to default on.
- **No H1 (Bevy Hi-Z).** Optional in the task; adding a component/flag without a build to
  verify Bevy's API and feature gate would risk a broken build, and the report ranks it as
  its own measured change. It remains the right next step for the room-less interiors.
- **No `assign`/`cull` early-return change.** With 0 rooms and 0 planes there is nothing
  to test against; removing the early return would add per-frame O(refs) work and hide
  nothing. Those cells need Hi-Z or synthesized occluders (I1), not this patch.
- **No INI/settings row.** A row would need `settings-reference.md`, the pause-menu layout
  table and live-reset plumbing for `Rooms::planes_outdoors`; the harness takes the CLI
  flag today. If a row is wanted later, it is a separate, small change.

## Commands for the orchestrator

`DATA` is the folder that contains the masters + the DLC (with `OldWorldBlues.esm` and
`LonesomeRoad.esm` in the load order). Build first (the orchestrator's job):

```
cargo build --release            # add --features profile only for the `profile:` lines
```

### A. Big MT exterior, the 17 ms case (A = new default, B = +Planes)

Keep one shell function so the scene is identical; interleave A B A B A B and take the
median of the three `frame time:` means (dense-refs.md §6.2-6.3). The baseline must be the
new build too: this patch removes the "flag was a no-op" state, so compare *planar on vs
off*, not old-vs-new.

```
EXE=./target/release/nvforever
DATA="/path/to/Fallout New Vegas/Data"
run() { $EXE --data "$DATA" --world NVDLC03BigMT --cell 2,-4 --pos 8192,-16384,0 \
  --heading 90 --pitch -10 --hour 12 --weather Clear --size 1280x800 \
  --graphics enhanced --sun-shadows --msaa 4 --no-sound --no-voice --no-music \
  --no-overlay --run-seconds 60 --log-frame-times 5 "$@"; }

run > bigmt-off-1.log 2>&1
run --occlusion-planes-outdoors > bigmt-on-1.log 2>&1
run > bigmt-off-2.log 2>&1
run --occlusion-planes-outdoors > bigmt-on-2.log 2>&1
run > bigmt-off-3.log 2>&1
run --occlusion-planes-outdoors > bigmt-on-3.log 2>&1
```

Accept a window only with `cells 25` and `refs drawn ≈ 3928` (dense-refs.md §1.1), and
`--explore` is not needed (`--cell`/`--pos` already select the free camera). Expected win
0.2–1.0 ms (5 planes, all east), so < 1 ms is the expected answer here — the Divide is
where planes pay.

### B. OWB interior that can use the fix (rooms): X-13

`X13RepconHQ03` has 20 room markers / 34 portals (dlc-oldworldblues.md:107); the position
is that audit's own. Before the patch a `--pos` run said "camera in no room, every room
drawn"; now it should cull.

```
$EXE --data "$DATA" --cell NVDLC03X13RepconHQ03 --pos 2304,384,448 \
  --hour 12 --explore --size 1280x800 --graphics enhanced --sun-shadows \
  --run-seconds 30 --log-frame-times 5 > x13.log 2>&1
$EXE ... --no-room-culling ... > x13-off.log 2>&1          # A/B in a second run
```

Note the cell formid in the log: `rooms: 0100D6D4: 20 rooms, 34 portals, N linked pairs`
(the module logs the loaded formid, not the EDID).

### C. OWB/LR interior planes: RoadTunnel (2.17 M tri, 0 rooms, 4 planes)

```
$EXE --data "$DATA" --cell NVDLC04RoadTunnel --pos 3476,2,750 \
  --hour 12 --explore --size 1280x800 --graphics enhanced --sun-shadows \
  --run-seconds 30 --log-frame-times 5 > roadtunnel.log 2>&1
$EXE ... --no-occlusion-planes ... > roadtunnel-noplanes.log 2>&1
```

This cell has no rooms, so **no `rooms:` line is printed at all** in this tree (`load`
logs rooms only `if !r.is_empty()`, `rooms.rs:324`). Its planes are the whole story.
`NVDLC04DivideUlyssesTemple` (`--pos -4,-2453,-856`, 2 rooms / 1 portal / 3 planes) is the
same run for both paths at once.

## Log lines that prove it

Existing counters, no new instrumentation:

| What | Line | Before the patch (a `--pos` run) | After |
|---|---|---|---|
| planes read, exterior | `occlusion: <n> planes in the loaded cells: <ids>` (`rooms.rs:356`) | printed only with the flag; ids listed | same, ids should be `01016198, 010161A0, 010161C0, 010161C1, 010161C5` in the Big MT 5×5 |
| planes tested | `occlusion: <s> planes in front, <h> of <m> meshes hidden by planes, <q> portals not followed` (`rooms.rs:582`) | `0 planes in front, 0 of m …` | `s > 0` when facing the planes, `h > 0` behind them |
| planes ran at all | `occlusion summary: <f> frames with occlusion planes in front, at most <h> meshes hidden by planes, at most <q> portals not followed` (`rooms.rs:614-619`) | **absent** (`frames_planes == 0`) | present with `f > 0` |
| interior planes read | `occlusion: <cell>: <n> planes` (`rooms.rs:332`) | printed (independent of the camera) | same; RoadTunnel `4 planes` |
| rooms read | `rooms: <cell>: <n> rooms, <p> portals, <l> linked pairs` (`rooms.rs:325`) | printed for interiors with rooms | same; X-13 `20 rooms, 34 portals` |
| rooms culled | `rooms: <cell>: camera in room <id>, <v> of <n> rooms in view, <h> meshes hidden` / `camera in no room, every room drawn` (`rooms.rs:589-602`) | always "camera in no room" in `--pos` | "camera in room …" with `v < n` and `h > 0` where the graph is real |
| planes off everywhere | `occlusion: --no-occlusion-planes: occlusion planes hide nothing` (`rooms.rs:215`) | — | — |
| frame/time context | `frame time: <x> ms mean, …` (`graphics.rs:504`); `cells loaded in … refs drawn N (…), … shapes N` (`main.rs:2494`); overlay `cells 25 …` (`main.rs:2221`) | — | — |

The cleanest single proof is the exit line: **no `occlusion summary:` in a `--pos` run
before, one after** — that counter only increments when `shadows` was non-empty
(`rooms.rs:573-577`), i.e. when an eye was found and a plane was in front.

## Risk / review notes

- `WorldCamera` excludes `ReflectionCamera`; the reflection camera reads the main camera by
  that same type in `reflection.rs:405`, so the eye cannot accidentally be the mirrored one.
- Scope/vigor/menu cameras are their own entities without `FlyCam` (`scope_view.rs`,
  `vigor_view.rs`), so they are not the eye — same as before, where they were not
  `PlayerCamera` either.
- The added test is the only source change beyond the one query and the docs; it does not
  depend on data.
