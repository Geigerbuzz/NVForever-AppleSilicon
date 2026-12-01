# Simulation LOD: not doing work you cannot see

Repo `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`, commit
`4a58f91` (2026-11-16), clean tree. This is a read-only investigation: nothing was built,
run or launched. Every line number is from that tree. Claims are tagged **[measured]**
(taken from the brief or an existing report/profile), **[observed]** (read in the code),
or **[hypothesis]** (an estimate the experiments in §7 must falsify).

The proposed diff is `reports/patches/sim-lod.patch` (230 insertions, 12 deletions in
4 files). It applies cleanly with `git apply --check` and adds one opt-in switch,
`--anim-lod 0..3`, default 0 (the old pose and placement values; the patch also stops
rewriting an unchanged actor placement, which is a change-detection no-op — see the free
rider under rule 3).

---

## TL;DR — the honest version

1. **The simulation's own code is cheap.** Actor animation is **1.53 ms/frame**
   [measured] and everything else in NVForever is inside the profiler's noise in the
   Goodsprings scene. There is no 5 ms of AI/script work to LOD there.
2. **Its shadow in Bevy is not cheap.** About **950 of 7,200 transforms written each
   frame are actor bones** [observed, Windows Strip/Novac, `docs/design/frame-rate-audit.md:185`],
   and those writes are what `mark_dirty_trees` (1.16 ms) and
   `propagate_parent_transforms` (2.20 ms) traverse. Add the actor share of
   `check_visibility` (0.80 ms) and the actor animation *system* sits on roughly
   **3–4 ms of main-world CPU per frame**, not 1.5 ms.
3. **Two rules are worth building.** (1) far actors sample their pose 1/2 or 1/4 as
   often, and (2) far actors that are out of every camera and standing still stop being
   posed at all. Together: **≈1.0–1.8 ms of main-world Update CPU** (of ≈8.5–10.6 ms
   Update wall), with low/medium-low risk.
4. **The third trick, detaching far skeletons, should be rejected.** Bevy has no
   per-subtree "skip" flag; the only supported way to make propagation skip a hierarchy
   is to stop writing any `Transform` in it. That is what rules 1–2 already do. Detaching
   breaks the world-root transform, the body lookup, skinning, ragdolls and every
   `GlobalTransform` reader. Holding placement for *stationary* actors (rule 3) is safe
   but worth **<0.15 ms** — measure it, then probably drop it.
5. **Expect 0 fps at 1280×800 Goodsprings.** The render sub-app is 90 % of wall
   [measured, `reports/perf-hotpaths.md:§0`], ≈18.8 ms of the 20.84 ms frame. Cutting
   1–2 ms off a ≈10 ms main thread cannot shorten a ≈18.8 ms render path. This work buys
   **CPU headroom** for battle scenes, the post-60 s drift *if that drift is main-side*,
   and the moment the render-path fixes land. Experiment E0 below is designed to kill the
   project in one afternoon if that is the whole truth.

---

## 1. Where the simulation work goes

All values are per 1280×800 Goodsprings frame. "Actor shadow" means work Bevy does
*because* the simulation wrote transforms; it is not in `nvforever`'s own samples.

| Work | ms/frame | Status | Code path | LOD-able? |
|---|---:|---|---|---|
| Actor clip choice, blend, sampling, bone writes | **1.53** (engine counter), 1.38 inclusive (sampler) | measured | `engine/nvforever/src/locomotion.rs:937-972` → `drive_one` `:980-1135` → `BlendPlayer::sample_into` `engine/nvf-assets/src/anim_play.rs:1230-1234` → `sample` `:1094-1193`, per-track loop `:1109-1139` | **yes** |
| Transform propagation | **2.20** | measured | Bevy `PostUpdate` `TransformSystems::Propagate` → `bevy_transform-0.20.1/src/systems.rs:505-548` | yes, via dirty bones |
| Dirty-tree marking | **1.16** | measured | `bevy_transform-0.20.1/src/systems.rs:111-...` (stops at `:140`) | yes, proportional to changed transforms |
| Visibility (ranges + CPU culling) | **0.80** | measured | `bevy_camera-0.20.1/src/visibility/mod.rs:748-841`; draw ranges `engine/nvforever/src/draw_distance.rs:181-233` | no (freezing keeps the entities) |
| Foot IK + head look | unmeasured, near-only | observed | `engine/nvforever/src/foot_ik.rs:384-386`; `engine/nvforever/src/head_look.rs:561` | already distance-LOD'd at 2500 |
| AI packages / walks | not resolved in this profile; ≤2 ms with 26 actors on Windows | measured at `docs/design/frame-rate-audit.md:275`, [hypothesis] here | `engine/nvforever/src/residents.rs:2366-2374` → `crates/fnv-ai/src/carry.rs:1419-1423` → `step` `:1467-1482` | already space-LOD'd |
| Scripts + `game.tick` | within noise here | [hypothesis] | `engine/nvforever/src/residents.rs:2327`; schedule `engine/nvforever/src/main.rs:1832-1843` | **no** |
| Idle selection, detection, combat bookkeeping | inside the 1.4 ms game-code total; not resolved | [hypothesis] | `idles::drive` `main.rs:1843`; `detection.rs`, `npc_combat.rs` | **no** (gameplay) |
| Ragdoll bone writes | 0 at rest; unmeasured awake | observed | `engine/nvforever/src/ragdoll.rs:677-876`; at-rest skip `:870-873` | already handled |
| Player body | not here | observed | `engine/nvforever/src/player_body.rs:87`; plugin `engine/nvforever/src/main.rs:1750-1755` | never |

**Reconciling the 4.2 %.** The profile attributes ~128 ms inclusive over 89 frames to all
NVForever code = **≈1.44 ms/frame** [measured, `reports/perf-hotpaths.md:§3`]. That is
almost exactly actor animation by the engine's own clock (1.53 ms). So in that run the
AI, scripts and detection are **inside the measurement's noise** — probably residents were
off. The conclusion is not "game code is 4 %, so nothing matters"; it is **"the game code's
1.5 ms turns into 3–4 ms of Bevy transform/visibility work"**.

**The transform arithmetic.** 950 changed transforms, nearly all actor bones
[observed]. With ~60 tracked bones per human clip (`mtidle.kf`, `docs/spec-notes/actors.md:981-989`),
that is 13–16 actors' worth, consistent with the 19 clips at once in
`docs/spec-notes/actors.md:1050-1063`. Multiply:

* changed bones stay dirty for `mark_dirty_trees` → ≈1.2 µs each (1.16 ms / 950).
* each dirty subtree is walked by propagation → ≈2.3 µs each (2.20 ms / 950).

So the actor-attributable transform cost is **≈3.0–3.4 ms/frame**, before the actor's
0.8 ms share of visibility. That is the budget the LOD rules are attacking — not the
1.53 ms system.

**Why this is still not a frame-time project here.** At 48 fps the frame is 20.84 ms. The
render sub-app is 90 % of wall (≈18.8 ms) and the main thread ~51 % (≈10.6 ms,
scaled from the 16.6 ms profile window) [measured, `reports/perf-hotpaths.md:§0,§5`]. Pipelined rendering makes the frame
`max(main, render)`. Removing 2 ms from the shorter side does not change the frame. It
*matters* if (a) the 60 s drift to 25.6 ms [given] is main-side, (b) the scene has many
walking actors/battle physics, or (c) render CPU drops. E0 measures (a).

**The 60 s drift: the leading simulation-side suspect is walkers, not sampling.** A
walking actor's root `Transform` is written every frame (`engine/nvforever/src/nav.rs:534-535`),
so its whole skeleton is re-propagated every frame **even if no bone was sampled** (the
parent's `GlobalTransform` changed, so the child test at
`bevy_transform-0.20.1/src/systems.rs:705-712` passes all the way down). Rule 1 cannot cut
that; rule 2 deliberately excludes walkers; rule 3 does not hold their placement. So if
Goodsprings after 60 s has more residents on their way than at 10 s (packages choose every
10 s, `engine/nvforever/src/residents.rs:85-86`; `walk summary` counts the frames,
`residents.rs:3593`), the transform cost rises with no change in actor count or sampling
rate — and this design will look like it "did nothing" for the drift. E4 bins the walk
count per 30 s to test it; if confirmed, the fix is a catch-up-walk sleep for walkers
(explicitly not implemented here) or render-side work, not more animation LOD.

---

## 2. What the engine already knows about "far" and "important"

This is the part that makes the design cheap: the engine already has almost every notion
we need.

* **2500 units ≈ 36 m is the engine's existing "near" line.** Foot IK and head tracking
  stop at `ACTIVE_RADIUS = 2500.0` (`engine/nvforever/src/foot_ik.rs:50-52`,
  `engine/nvforever/src/head_look.rs:53-55`, used at `foot_ik.rs:384-386`,
  `head_look.rs:561`). Beyond it the engine already stops correcting the pose; animation
  LOD should not start earlier than this.
* **3000 units is audibility.** `anim_sounds::ACTOR_RANGE = 3000.0`
  (`engine/nvforever/src/anim_sounds.rs:81`); footsteps beyond it are not heard. Our
  freeze keeps `Locomotion::step` and the layers advancing, so sounds are unaffected
  either way.
* **The loaded-cell ring is already a hard LOD.** An actor whose space is not drawn is
  despawned whole (`engine/nvforever/src/nav.rs:472-481`); `drawn()` is a space test, not
  a distance test (`engine/nvforever/src/residents.rs:3054-3060`). Out-of-cell actors
  already cost nothing.
* **The draw-distance sliders only hide meshes.** `DrawClass::Actor` gives a
  `VisibilityRange` (`engine/nvforever/src/draw_distance.rs:108-111`, `:140-175`,
  `:181-233`), which Bevy culls in `check_visibility` (`bevy_camera …/visibility/range.rs:214`).
  The skeleton keeps being sampled and propagated at full rate. At the default 100 %
  slider the reach is `(radius+1)·4096·√2 ≈ 17,376` units
  (`draw_distance.rs:116-118`, radius default 2 at `engine/nvforever/src/main.rs:261-263`).
  That is the gap: invisible actors are still animated.
* **AI is already LOD'd by space, not distance.** `ProcessLevel::{High, Coming, MidHigh,
  Low}` with 0 / 0 / 18 / 120 s updates (`crates/fnv-ai/src/process.rs:89-114`,
  `:246-306`), classified from the loaded cells and the cell buffer
  (`engine/nvforever/src/residents.rs:1762-1845`, `:3684-3693`); the package choice itself
  is every 10 s (`residents.rs:85-86`). A low update runs the actor's script once
  (`Game::run_far_frame`, `crates/fnv-ai/src/process.rs:376-377`) and walks the time owed
  in 0.5 s steps (`:116-118`) — that is the "far script" path. There is **no**
  distance/frustum throttle inside the loaded cells.
* **Read-ahead is not a tick level.** It preloads parts/skeletons for the ring outside
  the loaded cells (`engine/nvforever/src/readahead.rs:1-30`), so it does not reduce
  per-frame cost.
* **Ragdolls already freeze at rest.** A settled, asleep ragdoll skips `write_bones`
  entirely (`engine/nvforever/src/ragdoll.rs:870-873`), which is the same "hold the last
  pose" mechanism rule 2 uses. Precedent that it is visually acceptable.

The natural thresholds are therefore:

```
near  = foot_ik::ACTIVE_RADIUS = 2500 units  (36 m)
mid   = 2 × near              = 5000 units  (72 m)
```

and "nearby" = in the drawn space **and** within 2500 units. Everything else may be
throttled, unless it is *important* (§5).

---

## 3. The three rules

The patch adds a shared `AnimLod` component (required by `Locomotion`, so every actor gets
one without touching spawn code), a `PreUpdate` system `locomotion::assign_lod`, and a
gate around the one sampling call in `drive_one`. One CLI switch selects the cumulative
modes:

| `--anim-lod` | behaviour |
|---:|---|
| 0 (default) | exactly today: sample every frame, write every bone |
| 1 | far actors sample at 30 Hz / 15 Hz (rule 1) |
| 2 | + far, out-of-view, **still** actors stop sampling entirely (rule 2) |
| 3 | + hold their placement too (rule 3) |

Default 0 is deliberate: the patch lands as a no-op and every mode is A/B-able without a
second build.

### Rule 1 — distance-based sample-rate LOD

**Mechanism.** `assign_lod` computes the camera→actor distance from the actor root's
`GlobalTransform` and the `WorldCamera` (the patch's `assign_lod`,
`locomotion.rs:1025-1093` of the patched file). Level 0 ≤2500, level 1 2500–5000, level 2 >5000, with 0.8× hysteresis
(leave a level only below 80 % of its threshold). Sampling intervals are **time-based**,
not frame-based: 0, 1/30 s, 1/15 s. At 48 fps that is every 2nd and every 3rd frame; at
30 fps nothing is skipped, so a slow machine degrades gracefully. `drive_one` still runs
`Locomotion::step(dt)` and builds the layers every frame (cheap), and skips only
`player.sample_into` (`locomotion.rs:1299-1326` of the patched file). The clips therefore stay in
phase; only the pose update rate drops.

**Files/lines (current tree).**
* `engine/nvforever/src/locomotion.rs:937-972` — `drive`, the system to gate.
* `engine/nvforever/src/locomotion.rs:1133` — the single `sample_into` call to skip.
* `engine/nvforever/src/locomotion.rs:724-759` — `Locomotion::step`, still every frame.
* `engine/nvforever/src/locomotion.rs:765-785` — `layers`, still every frame (sounds,
  materials read them).
* `engine/nvf-assets/src/anim_play.rs:1094-1193` — `sample`, the 60-track cost being
  reduced.
* `engine/nvforever/src/main.rs:1639` — the `Update` chain with `drive`; the patch adds
  `assign_lod` to `PreUpdate`, so it runs before the whole chain.
* `engine/nvforever/src/locomotion.rs:440-442` — `Locomotion`; the patch adds
  `#[require(AnimLod)]`, so every actor gets the component without touching spawn code.

**Patch sketch.**

```rust
// locomotion.rs — the gate at the end of drive_one
let mut due = true;
if let Some(l) = lod.as_deref_mut() {
    if l.frozen { due = false; }
    else if l.level > 0 {
        l.owed += dt;
        let interval = LOD_INTERVAL[usize::from(l.level.min(2))];
        if l.owed < interval { due = false; } else { l.owed = 0.0; }
    }
}
if due { cost.tracks += player.sample_into(scratch, out) as u64; }
else if lod.as_ref().is_some_and(|l| l.frozen) { cost.lod_frozen += 1; }
else { cost.lod_skipped += 1; }
```

**Expected: 0.7–1.3 ms.** Worksheet with `A = 1.53` (animation) and `T ≈ 3.0`
(actor-attributable transform + mark), far share `f ≈ 0.5–0.75` [hypothesis for
Goodsprings' 5×5 loaded cells], and a weighted sampling reduction of ~0.4–0.5:

* animation: `A · f · 0.45 ≈ 0.35–0.5 ms`
* transform/mark: `T · f · 0.3 ≈ 0.45–0.65 ms` (walks keep full propagation; see below),
  and only if the task-scope overhead in `mark_dirty_trees` does not dominate
* total **≈0.8–1.2 ms**, ceiling ~1.4. E1 settles it.

**Risk (low).**
* *Pose stutter at distance*: a limb tip moves ≲2–4 units between 30 Hz samples; at
  2500 units that is ≲1 px at 1280 wide, at 5000 units ≲1 px at 15 Hz. Below the eye.
* *Phase pop*: none — `lo.step` advances every frame, so the first new sample is the
  phase the clip would have had anyway.
* *Sounds/materials*: unchanged; they read `player.layers`, which are rebuilt every
  frame (`locomotion.rs:1127-1131`).
* *Accumulating rotation*: `BlendPlayer::sample` counts whole cycles with at most ±1 per
  call (`anim_play.rs:944-976`), so a skipped gap can lose a cycle for a clip with a
  cycle-accumulating rotation track. Actor locomotion/idle clips are in-place and longer
  than 1/15 s; this is a [hypothesis] and only matters for an exotic mod. If it ever
  shows, add a cheap `BlendPlayer::follow_loops()` on skipped frames.
* *Test aids*: default 0 keeps `--actor-pose-time`/screenshots exact.
* *Interpolation*: deliberately not done. Writing interpolated bone transforms every
  frame re-dirties every bone and restores the propagation and `mark_dirty_trees` cost
  the rule is trying to remove. At 36–72 m the temporal aliasing is sub-pixel.

### Rule 2 — freeze the pose of far, out-of-view, still actors

**Mechanism.** `assign_lod` also tests the actor against **every active 3D camera's
frustum** (main, water reflection, 3D scope), using the same `Frustum`/unset-frustum
convention as the particle culling (`engine/nvforever/src/particles.rs:1218-1285`). If the
actor is beyond 2500, inside no frustum, **standing still** (`Locomotion::velocity` below
`STAND_SPEED`), and not important, a 0.5 s timer starts; after that `frozen = true`, and
`drive_one` skips `sample_into`. It is not a hard freeze: while out of view the pose is
re-sampled every 0.5 s (`LOD_FREEZE_SAMPLE`, 2 Hz), which bounds the wake phase difference
to half a second of idle motion and still removes 13/15 of the remaining sampling.
Placement is still written, so a walking actor cannot freeze; walkers stay at rule 1's
15 Hz. On wake, `owed` is set to the interval, so the first frame after the LOD's view
test sees the actor samples the current phase (the frustum is last frame's, so this can
be one frame late).

**Why still-only:** a still actor's pose is its idle (breathing, weight shifts, small
gestures). With the 2 Hz re-sample, waking it shows at most half a second of that — sub-unit
to a few units per bone, a few pixels at 36–72 m. A walker frozen for the same time would
resume a stride later and show a leg-phase jump of up to a full step, which is exactly the
"animation pop" the brief warns about. So walkers are never frozen here.

**Files/lines.**
* Same `locomotion.rs` gate; the patch's `assign_lod` (`locomotion.rs:1025-1093` of the
  patched file) gains the frustum test and timer, and `seen()`.
* `bevy_camera-0.20.1/src/visibility/mod.rs:748-841` — the convention being mirrored.
* `engine/nvforever/src/particles.rs:1218-1285` — the in-repo precedent.

**Patch sketch.**

```rust
let frozen = if mode >= 2 && !important && still && d > LOD_NEAR
    && !seen(&cameras, at.translation()) {
    lod.unseen += dt;
    lod.unseen >= LOD_FREEZE_AFTER
} else { lod.unseen = 0.0; false };
if lod.frozen && !frozen { lod.owed = LOD_INTERVAL[usize::from(level)]; }
lod.wake = false;
if frozen { lod.owed += dt; if lod.owed >= LOD_FREEZE_SAMPLE { lod.owed = 0.0; lod.wake = true; } }
```

**Expected: +0.3–0.5 ms over rule 1.** Rule 1 already sampled these actors at 15–30 Hz;
going to 2 Hz removes ~13/15 of what is left, but that "left" is small. With a weighted
remaining rate of ~0.30 and a 0.133 floor,
`(0.30 − 0.133) · (A + T) · f · s ≈ 0.17 · 4.5 · 0.42 ≈ 0.32 ms`; budget **0.3–0.5 ms**
and let E2 settle it. It is not a second rule-1-sized win.

**Risk (medium-low).**
* *Pose pop on wake*: still actors only, and bounded by the 2 Hz re-sample: at most half
  a second of idle motion, which for the base idle is sub-unit to a few units per bone. A
  camera turn that puts a frozen actor in view samples it the same frame. If E2's
  camera-turn test still shows a pop, lower `LOD_FREEZE_SAMPLE` to 0.25 s.
* *Shadows*: the frozen actor keeps casting; its pose is unchanged, so no shadow pop. A
  still actor's shadow does not move anyway.
* *Reflections*: covered by testing every active camera, not just the world camera.
* *Dialogue/quest actors*: excluded via `TalkClip`, scripted `ActorIdle` sources,
  `TurnTo`, `OnFurniture`, `Dying`, `Flinch`, `CombatPose`, `KnockedOut`, `in_air` (§5).
* *Ragdolls*: dead actors never reach this path (`drive_one` returns in the `Dying`
  branch at `locomotion.rs:987-1024`), and `assign_lod` excludes them.
* *Interaction with `TurnTo`*: excluded; a scripted turn is not throttled.
* *Attachments*: weapon/hair/hats are children of the frozen bones and inherit the same
  held pose — no drift. A weapon's own `WeaponHold::step` still runs, but with the pose
  frozen; on wake it is sampled in the right place.

### Rule 3 — hold placement too (sleep the whole hierarchy)

**Mechanism.** For an actor that is frozen **and** still, `show_actor` does not write the
root `Transform` either; the actor sleeps completely. A step test (`feet` vs the last
drawn position, 0.5 units — about 30 u/s at 60 fps) keeps a physics shove, a slow sandbox
step or a knockback from being held. On wake the
next `show_actor` writes the walker's current feet and `was_frozen` suppresses the fake
"step" so the gait does not get a huge velocity for one frame.

**Files/lines.**
* `engine/nvforever/src/nav.rs:531-535` — the two unconditional placement writes.
* `engine/nvforever/src/nav.rs:269,464` and `engine/nvforever/src/residents.rs:3107` —
  the three actor queries gain `Option<&AnimLod>`.

**Patch sketch.**

```rust
let stepped = Vec3::from_array(feet).truncate().distance(before.0.truncate());
let hold = lod.is_some_and(|l| l.sleep) && !moving && !jumped && stepped < 0.5;
if !hold {
    t.translation = Vec3::from_array(feet);
    t.rotation = Quat::from_rotation_z(-heading);
}
```

**Expected: 0.02–0.15 ms. Likely not measurable.** A still actor whose bones are already
frozen costs only the root's `GlobalTransform` and its direct child in propagation; this
rule removes that. It does **not** help walking actors (holding their placement would
pop, and is not implemented). Keep it behind mode 3, measure with E3, and drop it if the
`profile transforms:` count does not move.

**Risk (medium-low).** Heading changes while asleep snap on wake (a still actor turned by
its package); at 2500+ units and out of view this is a few pixels of silhouette. A
knockback is caught by the step test. Doors, cell unloads and despawns all go through
`show_actor`'s `!visible` path or the door-fade path before/after, not through this hold.

**Free rider in the same hunk.** `show_actor` now writes the root only if the placement
actually differs (`nav.rs:534-548` of the patched file). At mode 0 this removes a
spurious `Transform` write for every still actor every frame, which is what
`reports/perf-hotpaths.md:§9` item 5 asks for; expect 0.02–0.1 ms, and it makes rule 3's
extra saving even smaller.

**Not implemented, deliberately:** freezing walkers too. It would recover their
propagation cost (a walking root dirties the whole skeleton every frame regardless of bone
writes), but the wake either snaps by up to `speed × sleep` (≈87 units/s × 1 s ≈ 42 px at
2500 units) or needs a multi-frame catch-up walk. Not worth the complexity for ~0.2–0.4 ms.

---

## 4. "Freeze far skeletons": can a hierarchy be marked so Bevy skips it?

**Short answer: there is no per-hierarchy skip flag in Bevy 0.20.1. The supported
mechanism is to stop writing `Transform`s in the subtree, which is exactly rules 1–3.
Detaching from the hierarchy does not remove the cost and breaks several things.**

### How Bevy decides to propagate

1. Every `Transform` requires a `GlobalTransform` and a `TransformTreeChanged` marker
   (`bevy_transform-0.20.1/src/components/transform.rs:75`, `:695-713`). The marker's own
   docs say: *"If this component is not marked `is_changed()`, propagation will halt."*
2. `mark_dirty_trees` looks at every entity whose `Transform`, `ChildOf` or
   `GlobalTransform` changed and walks **up** the ancestor chain, marking each ancestor's
   `TransformTreeChanged` until it reaches one already marked
   (`bevy_transform-0.20.1/src/systems.rs:111-160`, stop at `:140`). That is the 1.16 ms:
   one upward walk per changed bone.
3. `propagate_parent_transforms` processes hierarchy roots. A root whose
   `TransformTreeChanged` is clean is skipped whole:
   `if static_optimizations.is_enabled() && !transform_tree.is_changed() { return; }`
   (`systems.rs:524-532`). Inside a tree, a child is skipped when its own marker is clean
   **and** the parent's `GlobalTransform` did not change
   (`systems.rs:705-712`). `set_if_neq` stops the cascade when a computed global equals
   the old one (`systems.rs:718`).
4. `StaticTransformOptimizations` can only be enabled/disabled **globally**
   (`systems.rs:79-106`). There is no public "static subtree" component, no way to give
   an entity a `TransformTreeChanged` that Bevy will honour as "never visit me", and no
   opt-out marker.

Consequences, and they are the crux of this report:

* **Bones not written ⇒ their marker is not set ⇒ their subtrees are skipped.** For a
  standing actor this removes the whole skeleton from propagation, because the only
  `GlobalTransform` that changed is the actor root (written every frame in the old code,
  `nav.rs:534-535`; the patch stops rewriting an identical placement); its direct child
  compares equal (`set_if_neq`) and the cascade stops. This is why rule 2 works.
* **A walking actor's root changes every frame ⇒ every child's global changes ⇒ the whole
  skeleton is recomputed every frame, even with zero bone writes.** No amount of
  animation LOD fixes that; only holding/faking the root does (rule 3), and that pops.
* **Detaching the actor root from the world root is not a shortcut.** `ChildOf` removal
  would:
  * lose the world root's game→Bevy rotation (`engine/nvforever/src/world.rs:293-295`),
    putting the body in the wrong plane unless the rotation is baked into every bone;
  * break `show_actor`'s body lookup, which recognises a body by
    `ChildOf == world_root` (`engine/nvforever/src/nav.rs:269-270`, `:522-528`);
  * break `door_fade`, cell-fade and respawn code that assumes the body hangs under the
    world root and is despawned with it;
  * not save propagation at all: the bone subtree still propagates under its new root
    whenever its root or a bone changes, and a detached hierarchy needs its own
    `GlobalTransform` updates to be written by hand — duplicating the work;
  * desynchronise skinning and every `GlobalTransform` reader: skinned shapes are bound
    to bone entities (`engine/nvf-assets/src/actor.rs:1323-1343`), rigid parts are their
    children (`:1353-1377`), ragdolls write the bones' locals and read the root's global
    (`engine/nvforever/src/ragdoll.rs:908-935`), and foot IK, head look, lips, hit volumes
    and dialogue look all read bone globals. Two transform authorities is how you get
    doubled motion and drifting attachments.
* **What about deleting `Visibility` from bones** to cut the 0.80 ms visibility sweep?
  Every skeleton node is spawned with `Visibility::Inherited`
  (`engine/nvf-assets/src/actor.rs:1201-1207`) and `check_visibility` iterates every
  entity with it (`bevy_camera …/visibility/mod.rs:748-778`). Removing it would break clip
  visibility tracks (`Playing::show`, `engine/nvf-assets/src/anim_play.rs:605`), which
  animate cazador wings and robot screens. Not worth the 0.2–0.4 ms. Hiding a far root
  (`Visibility::Hidden`) is cheaper but stops its shadow and only early-outs inside the
  same sweep; listed as a rejected experiment in §6.

**One-line answer for the deliverable:** yes, a hierarchy can be made to skip
propagation — by keeping its `TransformTreeChanged` clear, i.e. by not writing any
`Transform` inside it. Rule 2 does that for bones, rule 3 for the root. Detaching is not
the trick; it is the trap.

---

## 5. What not to throttle, and how to define "nearby" from existing data

### Never throttled

| Category | Why | How the patch sees it |
|---|---|---|
| The player | not an actor in `drive`; posed by `player_body`'s own `Animator` (`engine/nvforever/src/player_body.rs:87`, `:1177`; plugin `main.rs:1750-1755`) | never in the query |
| Death / ragdoll | the death pose is already the one "held pose" optimization (`anim_play.rs:1218-1225`); a ragdoll writes bones from physics | `Dying`, and `drive_one` returns at `locomotion.rs:987-1024` |
| Combat | aim/attack layers are time-critical (`CombatPose` `attack_anims.rs:364`); hit reactions (`Flinch` `locomotion.rs:204`); knockouts (`KnockedOut`) | `Has<CombatPose>`, `Has<Flinch>`, `Has<KnockedOut>` |
| Scripted scenes | a script's idle/group, a dialogue speaker/listener, a scripted turn | `ActorIdle` source `Script/Speaker/Listener` (`fnv_game::idles::IdleSource`), `TalkClip`, `TurnTo` |
| Furniture | the pose is scripted by `furniture.rs` and read by `drive` | `OnFurniture` |
| Jumps | the jump/landing clip is a timed one-shot | `Locomotion::in_air` |
| Followers/companions | near the player by construction; distance keeps them at level 0 | distance |
| Dialogue listeners/speakers that stand far away | may be in a scripted scene | `TalkClip` / scripted idle |
| Actors inside `ACTOR_RANGE` | their footsteps are audible (`anim_sounds.rs:81`) | rule 2 needs >2500 **and** out of view; sounds still fire because layers advance |

### Defining "nearby" with data the engine already has

Use, in this order:

1. **Space**: `residents::drawn(world, streamer, space, feet)`
   (`engine/nvforever/src/residents.rs:3054-3060`) — same interior, or same worldspace and
   cell in `Streamer::loaded` (`engine/nvforever/src/world.rs:159-165`). Actors outside it
   have no body at all (`nav.rs:472-481`), so this is free.
2. **Distance**: `foot_ik::ACTIVE_RADIUS = 2500` (`foot_ik.rs:52`), the engine's existing
   "near" line for pose corrections; `anim_sounds::ACTOR_RANGE = 3000` for audibility.
3. **View**: any active `Camera3d`'s `Frustum`, as `ParticleViews`/`FrameViews` do
   (`engine/nvforever/src/particles.rs:1218-1285`). Err toward "seen" with a 150-unit
   sphere and treat unset frusta as seen.
4. **Importance**: the component/idle-source set above.
5. **Draw slider** (optional product policy): `DrawDistances::distance(DrawClass::Actor)`
   (`draw_distance.rs:108-111`) already says how far the *player* chose to see actors; if
   the user sets it to 50 %, animation LOD could start there instead of 2500. Do not tie
   it by default — the slider is a graphics choice, not a simulation budget.

Suggested predicate:

```
lod_allowed(actor) =
    drawn(actor.space, actor.feet)                       // already true for any body
    && distance(camera, actor) > foot_ik::ACTIVE_RADIUS  // 2500
    && !important(actor)

mode 1: level 1 at 2500, level 2 at 5000
mode 2: frozen if lod_allowed && still && outside_every_camera_frustum for 0.5 s
mode 3: sleep  if frozen && still && placement step < 0.5 units
```

---

## 6. Ranked list by (ms saved) / risk

CPU saved is main-world Update CPU, not frame time (see TL;DR). Risk is 1 (none) to 5
(breaks gameplay/visual parity). The ratio is the ranking key.

| # | Change | CPU saved | Risk | Ratio | Verdict |
|---:|---|---:|---:|---:|---|
| 1 | **Rule 1**: 30/15 Hz sampling beyond 2500/5000 units | 0.7–1.3 ms | 2 | **high** | **build first** |
| 2 | **Rule 2**: freeze still far out-of-view poses | +0.3–0.5 ms | 2.5 | high | build after E1 |
| 3 | **Rule 3**: hold placement of sleeping still actors | +0.02–0.15 ms | 2.5 | low | measure E3, likely drop |
| 4 | Visibility: hide far roots / strip bone `Visibility` | 0.2–0.4 ms | 3.5 | low | separate experiment; shadow and visibility-track risk |
| 5 | AI distance/frustum throttle inside loaded cells | 0.1–0.3 ms | 4.5 | very low | **skip**; changes packages/NPC behaviour in sight |
| 6 | Detach far skeletons from the hierarchy | ≈0 (work moves, not disappears) | 5 | none | **reject** (§4) |
| 7 | Interpolate poses between LOD samples | negative (re-dirties bones) | 2 | none | **reject** |
| 8 | Ragdoll LOD | 0 (already skipped at rest) | — | — | nothing to do |

**Why AI is ranked last despite the brief's interest.** It is already LOD'd by space
(High/18 s/120 s) and is not visible in the profile's 1.4 ms of game code. An in-cell
distance throttle would make NPCs stop mid-package while you watch them from 40 m — a
gameplay regression for ≤0.3 ms. Not worth it.

**Why rule 3 is nearly worthless.** Once rule 2 has stopped writing bones, a still actor's
propagation is the actor root's composition (and maybe its first bone); holding the root
removes at most that one or two compositions.
The big propagation cost is walking actors, and they are excluded because freezing their
placement pops. If E4 shows walkers dominate after 60 s, the answer is a separate
catch-up-walk design, not mode 3.

---

## 7. Experiment sequence (bench.sh)

**There is no `bench.sh` in the repo** (verified: only `tools/release/*.sh` and
`tools/profile/*.ps1` exist). The contract below is what the harness must do; the repo's
`tools/stress` already implements the hard parts (`--play`, per-run home, CPU share,
ABBA comparison, 3+ reps: `tools/stress/stress/cli.py:24-70`, `lib.py:412-440`).

### bench.sh contract

```
bench.sh --exe <nvforever> --data <Data> --label <name> --reps 3 -- <args...>
```

must:

1. run each rep with its own `NVFOREVER_HOME`, fixed `--weather`, `--hour 12`, a fixed
   camera path, `--run-seconds 70`, `--log-frame-times 5` (this forces `AutoNoVsync`,
   `engine/nvforever/src/main.rs:1509-1526`), 1280×800, no other load;
2. parse from the log:
   * `run finished after … frames (… per second)` — overall;
   * the `--log-frame-times` windows (`10 s`, `60 s`) — drift;
   * `actor animation: up to N actors posed at once, X ms per frame…` — the direct target
     (`engine/nvforever/src/main.rs:1952-1960`);
   * `actor animation LOD: … sampled at a lower rate, … frozen, of …` — the patch's own
     counters;
   * `walk summary: … frames of drawn residents on their way …` — walking share
     (`residents.rs:3593`);
   * process CPU share and memory (stress already samples these);
3. report medians and the min/max over reps; ABBA order when comparing two binaries
   (`python tools/stress compare battle --exe-base … --exe-candidate … --repetitions 4`).

### E0 — kill or justify the project before writing code (no patch)

Three configurations, same path/scene/weather, 3 reps each:

```
bench.sh … --label idle  -- --cell Goodsprings --auto-fly 4000 --run-seconds 70 --log-frame-times 5
bench.sh … --label bind  -- --cell Goodsprings --auto-fly 4000 --run-seconds 70 --log-frame-times 5 --actor-pose bind
bench.sh … --label none  -- --cell Goodsprings --auto-fly 4000 --run-seconds 70 --log-frame-times 5 --no-actors
```

`--actor-pose bind` adds no `Locomotion`/`BlendPlayer` at all
(`engine/nvforever/src/actors.rs:648`, `:688`; flag at `main.rs:567-570`), so it
removes **all** actor sampling and bone writes while leaving the bodies drawn. `--no-actors`
is the upper bound.

Stop rules:

* **`bind` vs `idle` frame mean Δ < 0.5 ms, and `none` does not reduce the frame** →
  actor work is not on the frame's critical path in this scene. Ship rule 1 only as cheap
  headroom; do not expect fps; spend the rest of the effort on
  `reports/perf-hotpaths.md`'s render items.
* **The 60→70 s drift persists with `--no-actors`** → the degradation is not simulation;
  simulation LOD will not fix it.
* **`bind` vs `idle` shows ≥1 ms** → continue; the scene is main-thread-sensitive and
  E1/E2 should show frame time.

### E1 — rule 1

```
bench.sh … --label lod0 -- --cell Goodsprings --auto-fly 4000 --run-seconds 70 --log-frame-times 5 --anim-lod 0
bench.sh … --label lod1 -- --cell Goodsprings --auto-fly 4000 --run-seconds 70 --log-frame-times 5 --anim-lod 1
```

Expect: `actor animation` ms/frame down 30–45 %; `actor animation LOD` non-zero; frame
mean unchanged or −0.5 ms. If the sampling ms does not drop, the far share is too low —
count it and adjust the 2500/5000 thresholds, not the code.

Visual: fixed-camera screenshots at `--actor-pose-time 0` and a walk-test pose, 0 vs 1,
pixel diff. Off-screen or sub-pixel differences only.

### E2 — rule 2

0/1/2 three-way, same scene, plus a **camera-turn** run (orbit/turn 180° at 3000–6000
units) to catch wake pops, and a **Repconn** run with ghouls awake
(`docs/design/frame-rate-audit.md:275`) to prove combat actors stay at full rate. Check
`lod_frozen` is non-zero and `walk summary` still lines up. Expected +0.3–0.5 ms of
animation/transform reduction.

Then run the stress **battle** scenario (NCR against the Legion in Goodsprings, 26 actors
and ragdolls; `tools/stress/stress/battle.py`) with mode 0 vs 2. That is the scene where
1–2 ms of main-world CPU has the best chance of being on the frame's critical path, and
therefore the one place this work might buy fps today.

### E3 — rule 3

2 vs 3, `profile transforms:` counter (`engine/nvforever/src/profile.rs:884-897`, needs a
`--features profile` build per `engine/nvforever/Cargo.toml:103`) or `mark_dirty_trees`
span. If the written-transform count does not fall by the number of sleeping actors, drop
mode 3 from the shipped patch.

### E4 — long run and the 60 s drift

5 minutes, 0 vs 2, same path. Bin the frame mean and the LOD counters per 30 s. Watch:
`walk summary` growth (walkers), ragdoll count, actor count, memory. If the drift tracks
walkers, rule 2's value falls (it excludes them) and the honest next step is a
catch-up-walk design or render-side work.

### E5 — behaviour and parity smokes

Run the smoke scenarios that exercise actors in dialogue, furniture, combat and scripted
idles (Goodsprings, Novac, Repconn, Strip) with `--anim-lod 2` pinned, plus screenshot
comparisons 0 vs 2. No pixel change is expected for anything in view; the point is to
prove nothing in the "never throttle" list slipped through.

---

## 8. Open questions that could change the answer

1. **What is the far/still share in Goodsprings?** Rule 1's value is linear in it. The
   patch's new counter line answers this on the first run; no guess survives contact with
   the data.
2. **Is the 60 s drift main- or render-side?** E0b. If render-side (bind-group churn is a
   plausible suspect at `reports/perf-hotpaths.md:§6.1`), this whole project is headroom,
   not fps.
3. **How many actors walk at once after 60 s?** Walking roots dirty the whole skeleton
   every frame; they are the part of the cost rules 1–2 cannot remove.
4. **Do any actor clips use cycle-accumulating rotation tracks?** If yes, rule 1 needs the
   cheap `follow_loops()` addition (see Rule 1 risks).
5. **Does the profiled scene run `--play`/residents?** If not, the AI/script rows in §1
   are upper bounds, and a separate battle-scene profile is needed before dismissing AI
   LOD entirely.

---

## Appendix — the patch

`reports/patches/sim-lod.patch` (apply with `git apply` from the repo root). It was
checked with `git apply --check` and **not compiled** (the shared-build-lane rule); the
only API surface it uses that is not already in `locomotion.rs` — `Query<(&Camera,
&Frustum)>`, `frustum.half_spaces`, `Camera::is_active` — is copied verbatim from
`particles.rs:1218-1285`; `Frustum::intersects_sphere(&Sphere, bool)` was read from
`bevy_camera-0.20.1/src/primitives.rs:252`. A compile failure would most likely be in my
tuple plumbing, not in an unverified Bevy API.

```
 engine/nvforever/src/locomotion.rs | 198 ++++++++++++++++++++++++++++++++++++
 engine/nvforever/src/main.rs       |  11 ++
 engine/nvforever/src/nav.rs        |  27 ++++-
 engine/nvforever/src/residents.rs  |   6 +
 4 files changed, 230 insertions(+), 12 deletions(-)
```

What each file does:

* `locomotion.rs`: `AnimLod` component + `#[require(AnimLod)]` on `Locomotion`; LOD
  constants (`LOD_NEAR = foot_ik::ACTIVE_RADIUS`, `LOD_FAR = 2×`, intervals, hysteresis,
  freeze delay, re-sample period, view radius); `lod_level`, `seen`, `assign_lod`; the
  gate around `sample_into` in `drive_one`; two counters in `ActorAnimCost` and its
  `absorb`.
* `main.rs`: `--anim-lod <0..3>` (default 0); `PreUpdate` registration of `assign_lod`;
  the exit-summary line.
* `nav.rs`: the three actor queries gain `Option<&AnimLod>`; `show_actor` writes a
  placement only when it differs, holds it only for a sleeping, still, un-stepped actor,
  and suppresses the fake step on wake.
* `residents.rs`: its `actors` query and the two tuple patterns that read it gain the
  `AnimLod` element (same `show_actor` call).

No new resources, no new assets, no new dependencies. Mode 0 keeps the old pose path
exactly: `level = 0`, `frozen = false`, `sleep = false`, `owed` untouched, and every frame
still reaches `sample_into`. The only mode-0 difference is that an identical placement is
no longer rewritten — the same values, one less change-detection event.
