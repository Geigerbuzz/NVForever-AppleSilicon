# Weapon feel — a native design, specified from the mods' own configs

This is the first *behaviour* cluster (the framework gap is behaviour, not functions: 2,923 of
3,064 extender functions exist and the 65-plugin list calls one that it lacks). The goal is to make
the search-and-feel of B42 Inertia + Viewmodel Recoil + FPS Lowering work **without kNVSE, JohnnyGuitar
or B42 DLLs** — as one engine system with the mods' own numbers.

## What each mod actually does (from its shipped configs)

| Mod | Mechanism | Parameters it exposes |
|---|---|---|
| **B42 Inertia** | offsets the viewmodel against camera rotation | `fIntensityMultVertical 0.6`, `fIntensityMultHorizontal 0.4`, `fCenteringSpeed 1`, `fSpeedMult 5`, `fRecenterSpeed 0.2`, `bRotationMode 1`, pivot rear/centre |
| **Viewmodel Recoil** | per-shot impulse + per-weapon pattern | `vVerticalIntensity 0.4`, `vHorizontalIntensity 0.01`, vertical limits 0.6–4.4, horizontal 0.2–3.4, `vWeaponDamageCoeff 0.07`, `…CoeffH 0.02`; each weapon has `X/Y/Z`, `dX/dY/dZ`, `cIS` (aim-down-sights factor) |
| **IS Inertia / Walking Inertia / Dramatic Inertia** | same inertia model, tuned for aiming and locomotion | constants baked in their plugins; our system needs the same *shape*, not their values |
| **FPS Weapon Lowering** | lowers the weapon when sprinting/idle | an `AnimGroupOverride/FPS Weapon Lowering.json` and an INI (empty defaults) |
| **Smooth True Ironsights** | interpolates the iron-sight alignment over time | `NVSE/Plugins/Tweaks/MenuConfig/SmoothTrueIronsights.json` (no numeric defaults shipped) |
| **Iron Sights Recoil Animations** | *actual animation files* overriding the recoil anim group | `meshes/AnimGroupOverride/IronSightsRecoilAnimations.json` → kNVSE sequences |
| **Diagonal Movement / Frozen Locomotion** | locomotion anim selection | `AnimGroupOverride` requires the sequence system |

## The native design

One system, `viewmodel_sway`, with three inputs and one output:

```
inputs   camera angular delta (yaw/pitch per frame), player velocity (world, and its change),
         state (aiming, sprinting, pip-boy open, firing)
state    offset: Vec2 (right/up), rotation: Vec3, velocities for both
output   a transform applied to the first-person weapon/arms node each frame
```

1. **Sway** (B42 Inertia's core): `offset_target = -camera_delta * (v, h)`; the current offset
   approaches it with `fSpeedMult`; it decays to zero with `fCenteringSpeed`. Rotation mode 0
   rotates the whole viewmodel, mode 1 rotates around the pivot (rear/centre).
2. **Locomotion sway** (Walking/Dramatic Inertia): add a term proportional to horizontal velocity
   and to its derivative, clamped; disabled while aiming.
3. **Recoil** (Viewmodel Recoil): on each shot, an impulse along a per-weapon pattern
   (`X/Y/Z`, `dX/dY/dZ`), scaled by damage and skill through the two coefficients, with a seeded
   random horizontal component inside the lower/upper limits; `cIS` scales it when aiming.
4. **Lowering** (FPS Lowering): a state machine over sprint/idle that drives the same offset target.
5. **Recenter** (`fRecenterSpeed`): when the Pip-Boy opens, the view returns to centre at that rate
   rather than snapping — the same behaviour the mod exists to fix.

Everything is driven by the **simulation clock** and a seeded RNG, so a test run is deterministic.

## How it is tested

- Rotate the camera at a fixed rate (a test aid) and assert the offset converges to
  `-delta * multiplier` within a tolerance, then to zero after stopping.
- Fire N shots with a fixed seed and compare the accumulated offset against the pattern ± the
  random bounds.
- Screenshots at fixed times with `--weapon-feel` on/off, diffed like any feature (no noise — time
  frozen).
- A cost measurement: the system is a handful of vector ops per frame, expected < 0.05 ms.

## What it cannot do

**Iron Sights Recoil Animations** and **Frozen Locomotion** are real animation clips applied
through kNVSE's anim-group override. Reproducing them means implementing the sequence injection
layer (the hardest part of kNVSE) — not part of this cluster. Our recoil can *move* the viewmodel
correctly; it cannot play those specific clips. Say so rather than pretending.

## Effort

| Piece | Estimate |
|---|---|
| sway + recenter + settings (B42 parity) | 1 day |
| recoil with per-weapon patterns read from the mod's INIs | 1 day |
| lowering + aim transitions | 1 day |
| tests, flags, screenshots, parity notes | ½ day |

Two archetypes of data are already in the overlay (`Config/B42Inertia.ini`,
`Data/Config/WeaponVRecoil/*.ini`), so the implementation starts from the mods' own numbers instead
of invented ones.

## Implemented (2026-11-17)

The mods' tuning is now **in effect**: one switch, read once at start-up through the run's own
VFS (so a config file is resolved exactly like an asset — the highest-precedence mod folder that
has it wins, `mods/mods.txt` TOP WINS).

**The switch: `--weapon-feel`** (and a settings-page row, "Mod weapon feel"). Default **off**:
every constant below is the engine's own and behaviour is what it was before (parity by
construction — the off path runs the same arithmetic in the same order). On: the mods' numbers.

### What was built, and where each key goes

| Mod / file | Key read | Applied to |
|---|---|---|
| B42 Inertia, `Config/B42Inertia.ini`, `[Tuning]` | `fIntensityMultVertical`, `fIntensityMultHorizontal` | `view_sway::SwayTuning::intensity_v` / `intensity_h` (each multiplies its own axis of the turn lag) |
| | `fSpeedMult` | the lag's time constant while the view turns: `0.11 s × 5 / fSpeedMult` (so the mod's shipped `5` is the engine's 0.11 s exactly) |
| | `fCenteringSpeed` | the lag's time constant while the view holds still: `0.11 s / fCenteringSpeed` (`1` = the engine's) |
| | `bRotationMode`, any pivot key | **no counterpart**: read, named in the log, not applied |
| Viewmodel Recoil, `Config/ProfilesVRecoil/Default.ini` | `[General]` `vVerticalIntensity`, `vHorizontalIntensity`, the four `…LowerLimit`/`…UpperLimit`, `vWeaponDamageCoeff`, `vWeaponDamageCoeffH` | `fnv_combat::pattern::RecoilProfile`: pattern units → degrees (`pattern × intensity × (1 + coefficient × damage)`), after clamping the pattern to the file's absolute limits |
| | `[Ironsights]` `vIronsightsLimitsMultiplier`, `vConstantCoefficient` | down the sights the limits shrink by the first, and the movement by the weapon's `cIS` (or the second when a weapon has no `cIS`) |
| | `[Individual] vUseIndividualRecoil`, `[Randomization] vIsRandomized` | whether the weapon files are used at all, and whether the randomization rolls |
| Viewmodel Recoil, `Config/WeaponVRecoil/<EDID>.ini`, `[PATTERN]` | `X` → yaw, `Y` → pitch, `dX`, `dY` (one-way when positive, both ways when negative; a negative `dY` may take the whole climb away), `cIS` | the view kick of a shot of that weapon, in `Kick::shot_with` |
| | `Z`, `dZ` | read and **unused**: the view has heading and pitch, no roll |
| FPS Weapon Lowering, `config/FPS WL/FPSWL Config.ini` (the FOMOD layout the overlay has) | `iWLMode` (0 hotkey, 1 automatic, 2 complex) | whether the running/idle state lowers the weapon; the installed file says `2` |
| | `iWLKey`, `iWLSound` | read and unused: the engine has its own Lower Weapon key (H) |
| Smooth True Ironsights, `NVSE/Plugins/Tweaks/MenuConfig/SmoothTrueIronsights.json` | — | **nothing**: the file carries settings-menu sliders (`minValue`/`maxValue`) and **no default values**. Checked, not invented; the log says "no defaults shipped, nothing to apply" |

One honesty note on where the pattern lands: Viewmodel Recoil moves the *viewmodel*, while this
engine's recoil (`nvf_play::combat`'s `Kick`) moves the player's **view**. The design note says to
use that existing code, and the engine has no second recoil channel, so the pattern's degrees are
the view's climb (a `.44` revolver's clamped `Y=4.4` at 36 damage is about 6° a shot) rather than a
model-only offset. Inventing a second channel was not part of this change.

The lowering shares the mod ships no numbers for are ours and documented as such: running
(`> 250` units/s) lowers it 0.85 of the way, standing idle for 3 s 0.45, and aiming, firing or
reloading still brings it straight up (`weapon_lower.rs`'s own pose and timing).

Recoil's `[Stats]` block (`vStrengthCoeffV/H`, `vWeightInfluenceV/H`, `vUseAmmoPseudoCalc`) has no
viewmodel mass model to act on: parsed, logged as unused, not invented around.

### B42 Inertia: the real file, and what it changed

The first pass found no `B42Inertia` folder in the overlay and said so (the archive had been
downloaded but never installed). It is installed now, and its own file and MCM settle what the
design note only guessed at [observed: `mods/B42Inertia/Config/B42Inertia.ini` and
`MCM/B42Inertia.json`]:

| Key | Value | What the mod says it is | Where it goes |
|---|---|---|---|
| `fIntensityMultVertical` | 0.6 | "The amount your weapon should move compared to your own view"; a **negative** number inverts it (its own comment) | `intensity_v`, sign kept |
| `fIntensityMultHorizontal` | 0.4 | the same, sideways | `intensity_h` |
| `fSpeedMult` | 5 | "How fast the weapon reacts to movement changes" | the lag's turn time constant |
| `fCenteringSpeed` | 1 | "How fast the weapon returns to being centered" (the author adds they are not sure beyond "another speed multiplier") | the lag's rest time constant |
| `fRecenterSpeed` | 0.2 | "How fast the view should return to normal when opening the Pip-Boy" | `SwayTuning::recenter`, a scale on the 0.15 s fade; 0.2 is the engine's own |
| `bRotationMode` | 1 | the pivot: 0 "the original rotation", 1 "around the center of the weapon"; the MCM names them **Rear** and **Center** | `SwayTuning::pivot`: 1 turns the arms about a point `PIVOT_AHEAD` (16 units) ahead, so the sight end stays put and the gun swings; 0 is the engine's rotation about the eye. The 16 units are ours — the mod ships no distance |

So all six keys are applied, not recorded-and-dropped. Two things the first pass got wrong and
this fixed: the intensity multipliers were being refused when **negative** (the mod documents that
as the inversion), and `bRotationMode` was left unused when it is cheap to honour (a pivot is just
`v → R v + (p − R p)`). The `fRecenterSpeed` mapping is a ratio to the mod's own 0.2, not a unit
conversion: the mod gives no units, and at 0.2 it is exactly the engine's fade.

The **other** installed inertia mods — `ISInertia` (`config/ISInertia.ini`: `HorizontalBase`,
`verticalBase`, `SlowMult` …) and `WalkingInertia` (`Config/Walking_Inertia.ini`: locomotion
speeds) — are a different model with different units, so no mapping was invented for them: still
inert, named below.

### Tests (all headless, on the build machine)

`cargo test --release -p fnv-combat`: **86** unit tests pass, including the pattern parser
(missing key, unreadable value, no `[PATTERN]`, comments/case), the installed `Default.ini`
reading back as the profile's defaults, a weapon with no file getting no kick, `Z`/`dZ` unused,
the limits clamping before randomization, `vUseIndividualRecoil=0`, and a fixed seed keeping 200
shots of the 10 mm pattern inside its bounds (`a_fixed_seed_and_pattern_keeps_every_shot_inside_the_bounds`).

`cargo test --release` in `engine/`: the new tests are
`view_sway::tests::{the_mods_defaults_are_the_engines_constants,
a_fixed_turn_converges_to_the_expected_lag, the_horizontal_intensity_scales_the_turn_exactly,
a_faster_speed_multiplier_holds_the_arms_closer_while_turning,
a_faster_centering_speed_comes_back_to_centre_sooner,
the_recenter_speed_is_the_mods_and_scales_the_fade,
the_centre_pivot_keeps_the_weapons_centre_still_and_the_rear_pivot_the_eye}` (7),
`weapon_lower::tests::the_mod_state_lowers_it_part_way_and_a_wall_or_the_key_still_wins`,
`weapon_feel::tests::*` (13: B42's six keys → six fields, mode 0 → Rear and a negative multiplier
kept, rates → constants, bad value, empty overlay, Viewmodel Recoil by EDID with the folder's
TEMPLATE and unreadable entries skipped, the FOMD lowering layout, the sprint/idle shares,
`iWLMode=0`, an unreadable `iWLMode` not inventing automatic lowering, the mods layer read through
`Vfs::open_for_plugins_in` with `mods.txt` precedence, Smooth True Ironsights' no-defaults report,
and the switch off changing nothing), plus two ignored checks: `per_frame_cost` and
`reads_the_installed_overlay`.

**The acceptance run, with the real files** (the mini, `/tmp/real-overlay` = a copy of
`B42Inertia`, `ViewmodelRecoil`, `FPSLowering`, `SmoothIronsights` from the install, read through
`Vfs::open_for_plugins_in`, the same call the game makes):

```
weapon feel: B42 Inertia config\b42inertia.ini: fIntensityMultVertical 0.6 → vertical ×0.60, fIntensityMultHorizontal 0.4 → horizontal ×0.40, fSpeedMult 5 → turn lag 0.110 s, fCenteringSpeed 1 → rest lag 0.110 s, fRecenterSpeed 0.2 → recenter 1.000, bRotationMode 1 → Centre pivot
weapon feel: Viewmodel Recoil config\profilesvrecoil\default.ini: vertical intensity 0.40, horizontal 0.01, limits 0.6–4.4 / 0.2–3.4, damage coefficients 0.07/0.02, down the sights ×0.10 limits and ×0.10 movement, individual recoil on: 59 of 59 weapon pattern file(s) read
weapon feel: FPS Weapon Lowering config\fps wl\fpswl config.ini: iWLMode Complex (automatic lowering on), key Some(21.0), sound Some(true); the offset numbers are ours (sprint ×0.85, idle ×0.45 after 3 s): the mod ships none
weapon feel: Smooth True Ironsights nvse\plugins\tweaks\menuconfig\smoothtrueironsights.json: 1 slider(s), 0 default value(s) — no defaults shipped, nothing to apply
weapon feel: the switch is on: the files' numbers are applied
```

It has **not** been run in the game itself: the build machine has no game data and the machine
with the data was running another session's game.

The deterministic sway test turns at a fixed 0.005 rad/s and asserts the lag equals the closed
form `−d(1−f)/f` (within 1e-5) and that the pose turns by it; the intensity test asserts a 0.4
multiplier scales the pose's turn by exactly 0.4.

### Measured cost

`cargo test --release -p nvforever --bin nvforever -- --ignored --nocapture per_frame_cost`
runs one minute of frames (3,600) at 60 fps, best of 20, on the build machine (Mac mini, 8
cores, load average ~6 during the run). Measured at `e9c5618ae`, i.e. **before** the pivot and
recenter keys were added (that revision is a match and four multiplies lighter per frame, so the
"after" figure is if anything an understatement; the machine went offline before the re-run):

```
weapon feel cost: 0.0540 µs/frame before, 0.0927 µs/frame after (+0.0386 µs), 0.769 ms to read and parse 63 files at start-up
```

- **before** (engine constants): 0.054 µs/frame for the sway + lowering + recoil work
- **after** (all the mods' numbers in effect): 0.093 µs/frame — **+0.039 µs = +0.000039 ms a
  frame**, against frames of 1-30 ms in play: 0.004 % of a 1 ms frame, 0.0004 % of a 10 ms one
- start-up: **0.77 ms** to read and parse 63 files (the profile, 60 patterns, both INIs), once,
  when the game starts

Wall-clock frame times from `--log-frame-times` were **not** taken: the build machine has no game
data and the machine with the data was running another session's game, so there is no before/after
of the same scene; the micro-benchmark above is the per-frame work this feature adds, which is the
question. (The feature adds a handful of multiplies to `view_sway`/`weapon_lower`, one match in
`Kick::shot_with`, and nothing at all per frame when the switch is off.)

### What is still inert

- **IS Inertia**, **Walking Inertia**, **Dramatic Inertia**: installed, but their INIs are a
  different model; no mapping invented.
- **Viewmodel Recoil**'s `Z`/`dZ` (roll), its `[Stats]` block, `[Movements]` and `[Randomization]`
  first-shot multipliers: read, unused (no roll axis, no viewmodel mass, no first-shot rule in the
  engine's recoil).
- **FPS Weapon Lowering**'s clips: the mod lowers by playing `mtidle`/`sneakmtidle` overrides,
  which need kNVSE's sequence layer; we move the same pose the wall-lowering already uses. Its
  `Meshes/AnimGroupOverride/FPS Weapon Lowering.json` **is installed** (checked now) and is a clip
  list with script conditions — `Player.GetEquippedWeaponType == 3 && bFPSLowering == 2 &&
  Player.HasPerk QuickDraw == 0` — so it carries no numbers to read; the log says so. Its
  "no Quick Draw" condition is a rule we do not implement.
- **Smooth True Ironsights**: no defaults shipped, so nothing to apply.
- **Iron Sights Recoil Animations**, **Frozen Locomotion**: still animation clips (above).
- **IronSightsAligned**'s `config/ISControl/<EDID>.ini` (per-weapon iron-sight node offsets,
  `X`/`Y`/`Z`/`tX`/`tY`) and **B42Optics**' `ISCHVComp` (its "horizontal and vertical motion
  compensator"): aim alignment and scope data, not sway or recoil; the engine's own
  `iron_sights.rs` is the model and these were not mapped.
- **ImmersiveRecoil** (an `.esp` only) and **FastWeaponLag** (a DLL): no config of ours to read.

## Independently verified on the installed overlay (15:12)

The engine was rebuilt with the feature (`--weapon-feel`, requires `--play` like the other gameplay
switches) and run interactively against the live 96-plugin overlay. The log is the proof, not the
design note:

```
weapon feel: B42 Inertia config\b42inertia.ini: fIntensityMultVertical 0.6 → vertical ×0.60,
  fIntensityMultHorizontal 0.4 → horizontal ×0.40, fSpeedMult 5 → turn lag 0.110 s,
  fCenteringSpeed 1 → rest …
weapon feel: Viewmodel Recoil config\profilesvrecoil\default.ini: vertical intensity 0.40,
  horizontal 0.01, limits 0.6–4.4 / 0.2–3.4, damage coefficients 0.07/0.02,
  down the sights ×0.10 limits …
weapon feel: FPS Weapon Lowering config\fps wl\fpswl config.ini: iWLMode Complex (automatic
  lowering on), key Some(21.0), sound Some(true); the offset numbers are ours …
weapon feel: Smooth True Ironsights …: 1 slider(s), 0 default value(s) — no defaults shipped
weapon feel: the switch is on: the files' numbers are applied
```

With the switch **off**, the same command logs nothing from `weapon_feel` and the engine's own
constants stand (the off path is the same arithmetic, by construction).

The same run is also the first proof that the mod-files root fix works in the game rather than in a
test: the **Script Runner** executed `ln_B42Inertia.txt`, `ln_B42Loot.txt` (printed "B42 Loot
version: 0.16b") and `ln_ISInertia.txt`, and at that moment one file failed to compile —
`ln_B42Optics.txt` line 319 (`syntax: unexpected 1 && ! Player.IsAnimPlayingEx…`). That was a
compiler gap, now fixed (`3e14a7853`: a surplus argument inside an expression is dropped, as the
original's editor does), and **29 of 29 run** on the current engine.

**Not claimed:** how it *looks*. The session is locked, so no frame was presented; the numbers are
read and applied, the pixels are unverified.
