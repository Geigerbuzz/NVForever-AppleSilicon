# Lonesome Road (NVDLC04) — DLC audit for NVForever

**Scope.** Read-only audit of `LonesomeRoad.esm` plus its two BSAs, against the engine on
`…/opencode/nvf`. **No build, no game launch, no game file copied, no tracked file edited.**
All engine data came from the read-only `./target/release/fnvtool`; derived JSON was written
under `…/opencode/lr-audit/` (private, game-derived, not committed).

**Verdict.** The Divide is *content-heavy but system-light*: 34,989 records, 7 new
worldspaces (+3 overrides), 17 interiors, 24 quests, 9,977 refs in the four corridor worlds
and 24 warheads, but **no new script opcodes** and no extender use. Almost every mechanic
it needs already exists in NVForever. The real
risk is **geometry and culling**, not missing systems: the Collapsed Overpass Tunnel and
Silo 02 have no room/portal data at all, and the Divide's long sightlines are exactly the
case where the engine's missing outdoor occlusion shows. One actor-effect parity trap (the
Tunnelers' DT spells are dead data, not a gap) and one visual gap (the nuke blur) stand out.

Tags: **[observed]** = data/code/tool output in the tree; **[inference]** = my arithmetic
or reasoning; **[hypothesis]** = a guess about behaviour not proven here.

---

## 1. Data inventory (`fnvtool esm` / `world` / `sim` / `script` / `bsa`)

### 1.1 The master

| Field | Value |
|---|---|
| File | `LonesomeRoad.esm` (25.7 MB) |
| Masters | `FalloutNV.esm` only |
| Records | **34,989** (34,988 inventory rows + TES4); 4,785 compressed; 6 deleted |
| Overrides | 269 (159 in ONAM) — includes the Canyon Wreckage entrance in `WastelandNV`, 3 base worldspaces, 56 DIAL, 130 REFR |
| Load index | `01` — every FormID below starts `0x0100…` |
| Author / version | jfader / 1.34 |

[observed: `fnvtool esm header/stats/loadorder`]

### 1.2 Record counts that matter

| Group | Count | Notes |
|---|---|---|
| `CELL` | 4,999 | 4,683 `LAND`, 290 `NAVM`, 1 `NAVI`, 29 `PGRE` |
| `REFR` | 20,176 | `ACHR` 180, `ACRE` 145, `PGRE` 29 |
| `STAT` / `SCOL` / `MSTT` | 933 / 11 / 15 | ruined-city kit + 11 static collections |
| `ACTI` / `CONT` / `DOOR` / `TERM` | 155 / 377 / 36 / 20 | warheads are ACTI, not STAT |
| `NPC_` / `CREA` | 102 / 141 | Marked Men are `NPC_`; Tunnelers are `CREA` |
| `WEAP` / `AMMO` / `PROJ` / `EXPL` | 53 / 7 / 13 / 33 | 20+ of the WEAPs are turret/sentry variants |
| `SPEL` / `MGEF` / `PERK` / `ENCH` | 29 / 34 / 24 / 39 | 24 perks incl. Camarader-E ranks |
| `QUST` / `DIAL` / `INFO` / `SCPT` | 24 / 575 / 667 / 242 | 2,230 script units |
| `WRLD` / `REGN` / `WTHR` / `CLMT` | 10 / 15 / 15 / 5 | 7 new worlds + 3 overridden base worlds |
| `WATR` / `ECZN` / `IMGS` / `IMAD` | 2 / 1 / 9 / 23 | radioactive water, one encounter zone, nuke/dust image spaces |
| `LIGH` / `SOUN` / `MUSC` / `ALOC` / `MSET` | 72 / 111 / 2 / 7 / 1 | storm and silo lighting |
| `MESG` / `NOTE` / `CHAL` | 80 / 37 / 11 | 11 challenges incl. Warhead Hunter |

[observed: `fnvtool esm stats`]

### 1.3 Worldspaces

| Worldspace | FormID | Cells | Land | Refs | Grid extent | Parent |
|---|---|---:|---:|---:|---|---|
| `NVDLC04DivideVistaWorld` “The Divide” | `0x01004D5D` | 4,097 | 4,096 | 712 | −32..31 × −32..31 | — (the DLC’s hub worldspace) |
| `NVDLC04DivideWorld` “The Divide” | `0x01002C7E` | 167 | 75 | **3,711** | −10..14 × −8..5 | `0x01004D5D` |
| `NVDLC04Road01World` “The Lonesome Road” | `0x01002866` | 154 | 47 | **3,145** | −3..18 × −3..9 | `0x01004D5D` |
| `NVDLC04Road02World` “The High Road” | `0x01002F73` | 208 | 146 | **2,330** | −5..13 × −7..19 | `0x01004D5D` |
| `NVDLC04NukeSilo2` “Courier’s Mile” | `0x0100AA02` | 41 | 36 | 791 | −4..4 × −7..4 | `0x01004D5D` |
| `NVDLC04NukeNCR` “Long 15” | `0x0100A9ED` | 182 | 162 | 1,212 | −6..9 × −6..8 | `WastelandNV` |
| `NVDLC04NukeLegion` “Dry Wells” | `0x0100AA01` | 117 | 114 | 805 | −5..4 × −5..6 | `WastelandNV` |

The three corridor worlds are **linear** (Divide runs roughly east–west, Road01 north–south,
Road02 a long diagonal). Road01’s refs occupy only 41 of its 154 cells; the rest are empty.
[observed: `fnvtool world list`, `world refs`]

### 1.4 Interiors (all 17 named DLC interiors)

| Cell | FormID | Refs | Triangles* | 0x1F/0x20/0x21 refs (rooms / portals / collision markers) |
|---|---|---:|---:|---|
| `NVDLC04DivideUlyssesTemple` | `0x01003CAA` | **1,584** | 1.86 M | 2 room markers, 1 portal, 3 occlusion planes |
| `NVDLC04Silo01` (Hopeville) | `0x01002ADF` | **1,300** | 1.77 M | 22 rooms, 28 portals, 8 planes |
| `NVDLC04Silo02` (Ashton) | `0x010028AE` | 859 | 995 k | **0 rooms, 0 portals, 0 planes** |
| `NVDLC04RoadTunnel` (Collapsed Overpass) | `0x01003EAB` | 719 | **2.17 M** | **0 rooms, 0 portals**, 4 planes, 76 collision markers |
| `NVDLC04RoadHQ` | `0x01003E4B` | 514 | 386 k | 18 refs (mixed) |
| `NVDLC04DivideTempleMaint` | `0x0100847C` | 375 | 577 k | 8 refs (mixed) |
| `NVDLC04DivideSLWasteDisposal` | `0x01009CAA` | 353 | 360 k | 0 |
| `NVDLC04DivideSLWaterPlant` | `0x01007B93` | 319 | 229 k | 8 |
| `NVDLC04DivideStartBldg` (Sunstone Tower) | `0x01003BEB` | 289 | 264 k | 13 |
| `NVDLC04SLHopeVilleMensBarracks` | `0x01009CAE` | 285 | 153 k | 4 |
| `NVDLC04SLHopeVilleWomensBarracks` | `0x01009CAC` | 254 | 110 k | 0 |
| `NVDLC04SLBasement` | `0x01009CAB` | 184 | 153 k | 0 |
| `NVDLC04SLArmory01` | `0x01009CAD` | 166 | 111 k | 0 |
| `NVDLC04DivideCaveBldg` | `0x01003BEA` | 153 | 136 k | 2 |
| `NVDLC04DivideSLSewers` | `0x0100792B` | 145 | 140 k | 5 |
| `NVDLC04Silo2Elevator` | `0x010031BE` | 86 | 339 k | 13 |
| `NVDLC04SlideShow` | `0x01009230` | 22 | 4 k | 0 |

\*Triangles are the sum of every placed ref’s model triangles, deduplicated by file, from
`fnvtool nif scene` over `LonesomeRoad - Main.bsa` and `Fallout - Meshes.bsa`. They are a
**ceiling**, not what is drawn after culling. [inference; models 2,041 in the LR BSA]

The important rows are the first four. `NVDLC04RoadTunnel` has **no room markers and no
portals** — only 76 references of base `0x21` (`CollisionMarker`, collision-only volumes) and
4 occlusion planes. Silo 02 has no rooms, no portals and no planes. Ulysses’ Temple has one
portal for 1,584 refs. Only Silo 01 has a real portal graph. None of these cells places a
`0x15` `MultiBoundMarker` either, so multibound support would not help them.

### 1.5 Quests (24)

Main chain [observed: `fnvtool esm decode` INDX/QSDT]:

| Quest | FormID | Stages | Role |
|---|---|---|---|
| `NVDLC04MQ00` The Reunion | `0x01003603` | 10, 100, 255 | Canyon Wreckage → Divide |
| `NVDLC04MQ01` The Job | `0x0100360F` | 10, 12, 15, 20, 100, 255 | Hopeville |
| `NVDLC04MQ01a` The Silo | `0x01003617` | 10–55, 100, 255 | Silo 01 / ED-E |
| `NVDLC04MQ01c` The Launch | `0x010039E3` | 15, 20, 100, 255 | first missile |
| `NVDLC04MQ02` The Divide | `0x01003610` | 5–50, 100, 255 | The Divide proper |
| `NVDLC04MQ02a` The Tunnelers | `0x01003613` | 10, 100, 255 | Collapsed Overpass Tunnel |
| `NVDLC04MQ03a` The Courier | `0x01003616` | 10–35, 100, 255 | Ulysses’ Temple |
| `NVDLC04MQ03b` The End | `0x01003615` | 10, 20, 30, 100, 255 | temple fight / launch terminal |
| `NVDLC04MQ04` The Apocalypse | `0x0100BF03` | 10, 20, 100 | nuke choice / ending |

Support and flavour quests: `NVDLC04TempleMarkedMenQuest` `0x0100DAFE`,
`NVDLC04DivideSupport` `0x0100D006`, `NVDLC04AutoInjectQuest` `0x0100CDCE`,
`NVDLC04AutoDocTimerQuest` `0x0100CBD5`, `NVDLC04Achievements` `0x0100C30B`,
`NVDLC04AudioHolotapes` `0x0100BD34`, `NVDLC04MissileExplosionTimer` `0x0100B999`,
`NVDLC04EDEFinaleQuest` `0x0100AD4A`, `NVDLC04GenericPerkQUEST` `0x0100A603`,
`NVDLC04Ending` `0x01009250`, `NVDLC04MissileLaunchQuest` `0x0100868C`,
`NVDLC04UlyssesCombatBarks` `0x01007962`, `NVDLC04DialogueEDE` `0x01004CDB`,
`NVDLC04DialogueUlysses` `0x01003E44`, `NVDLC04XPCalculator` `0x0100360E`.

`MQ04` stage 10 displays “The Apocalypse”; stage 100 calls `CompleteAllObjectives`,
`CompleteQuest`, `RewardXP` from `NVDLC04XPCalculator`, and shows one of the
“Fires of Armageddon” messages (`NVDLC04NukedNCR/Legion/Both` `0x0100C475`–`0x0100C477`,
`NVDLC04NukedNoOne` `0x0100C47C`, `NVDLC04NukeSilo2MSG` `0x0100C485`). [observed]

### 1.6 Warheads and their detonation scripts

**Base forms** [observed]:

| EditorID | FormID | Script | Notes |
|---|---|---|---|
| `NVDLC04Warhead` | `0x01007486` | `NVDLC04WarheadSCRIPT` `0x01007485` | the generic warhead |
| `NVDLC04DivideBldgWarhead` | `0x01008694` | `NVDLC04DivideBldgWarheadSCRIPT` `0x01008695` | drops a building |
| `NVDLC04DivideDeathclawWarhead` | `0x01008722` | `…DeathclawWarheadSCRIPT` `0x0100871F` | drops a cave on Rawr |
| `NVDLC04DivideSniperWarhead01/02/03` | `0x01008FA7`–`0x01008FA9` | `…SniperWarhead0NSCRIPT` | three sniper nests |
| `NVDLC04WarheadSide` | `0x01009144` | (same generic script) | side cache |
| `NVDLC04Road01EDEWarheadRevealTrigger` | `0x01008EF0` | `…RevealTriggerSCRIPT` | not a warhead; staging trigger |

**Placed** [observed: `world refs` over the four corridor worlds]: **24 warheads** + 2
reveal triggers — Road01 5, Divide 13, Road02 4, Courier’s Mile 2. All sit in the
persistent cells (`0x01002942`, `0x0100301C`, `0x01002FD9`, `0x0100B74E`), so they are
always present when their grid square loads.

**How they detonate** (decompiled [observed]):

- Generic: `OnHitWith 0x01007670` (`NVDLC04WeapSonicDetonator`, the **Laser Detonator**).
  Every 5/10/20 hits plays `PlayGroup Right/Left`; hit **30** does
  `PlaceAtMe 0x0100B4EC`, `Disable`, `IncrementScriptedChallenge 0x0100A604`.
- Scripted warheads (building, deathclaw, snipers) use **hit 40**, then also play their
  rockslide/fall sequence and enable debris.
- `OnActivate` shows `NVDLC04WarheadMSG` 0x010094EF (“Warhead”).
- Explosion `NVDLC04WarheadExplosion` `0x0100B4EC`: 500 damage, radius 1,200 BS units
  (**5,632 game units**), force 200, radiation **20 for 18 s in a 1,024-unit radius**,
  ignore LOS. `NVDLC04WarheadNukeExplosion` `0x0100A8DF` is identical.
  [observed: `esm decode`]

**Permanent world change**: the ACTI is `Disable`d and stays disabled in `RefState` (saved);
the explosion itself is transient. The challenge counter is the only other permanent mark.
[observed: `crates/fnv-sim/src/world.rs` RefState, `game.rs:6266` snapshot]

### 1.7 Marked Men — and the “regenerating limb” rule

**Who they are** [observed]:

- **70 `NPC_` records** carry `MarkedMen` in their EditorID (ranks, bosses, weak/respawn
  and Irradiated variants); **40 `CREA`** records carry `Tunneler`.
- Template `NVDLC04MarkedMenTEMPLATE` `0x010086ED` (Guns/Melee/Sneak 100,
  faction `NVDLC04MarkedMenFaction` `0x01008D74` + `0x000711A6`, death item
  `NVDLC04DeathItemMarkedMen` `0x0100D0F0`, script `NVDLC04MarkedMenTemplateSCRIPT`
  `0x0100D0EF` = +50/+100 XP when killed by the player).
- 4 ranks: Scout `0x010086EE`, Hunter `0x010086EF`, Ravager `0x010086F0`, Marauder
  `0x010086F1`; bosses **Blade** `0x010086F5`, **Bonesaw** `0x010086F4`, **Beast**
  `0x010086F3`, **Blister** `0x010086F2`.
- Race `MarkedMenGhoul` `0x010083D7` — a copy of the base Ghoul race, **no regen flag**
  (`RACE DATA flags = 0`; the schema only names Playable/Child).
- Courier’s Mile variants (`0x0100C30F`–`0x0100C34C`) are “Irradiated Marked Men” with
  `NVDLC04MarkedMenPerceptionPenalty` (Perception −8, `0x0100D63C`),
  `NVDLC04MarkedMenRadResist` (+85 Rad Resist, `0x0100CEE5`) and
  `NVDLC04MarkedMenRadHeal` (+15 Health, duration 315,360,000 s, `0x0100CEE4`).

**What the data actually implements as “regeneration”** [observed]:

- `NVDLC04RadiationHealTrigger` `0x0100DA81` (script `0x0100DA82`) is placed at the
  radiation markers of the corridor worlds (24 refs). On trigger enter, if the actor is in `NVDLC04MarkedMenFaction`, it
  casts `CastImmediateOnSelf 0x0100DEAB` — the ALCH **`NVDLC04RadHealFood`**
  (“DEBUG RAD FOOD”, Restore Health **15** for 864,000 s). On leave it dispels it.
- `NVDLC04RegenEffect` `0x0100D359` (“Regeneration”, MGEF archetype Script) points at
  `ImplantRegenScript` `0x0014CCE3`, which only does `RestoreAv Health` — **no limb
  restore**. **No LR SPEL uses it** (decoded all 29 LR SPELs; none lists
  `0x0100D359` as an effect), so it is orphan data in this master.
- No `RestoreActorValue <limb> 100` exists on any Marked Men script. The only limb restore
  in the DLC is `NVDLC04HealUlyssesSCRIPT` (`0x0100A863`) for Ulysses, restoring all six
  limbs + Health 25 in `ScriptEffectStart/Update/Finish`.

**Conclusion.** The “regenerating **limb**” rule is **not encoded in `LonesomeRoad.esm`**.
What the DLC encodes is **radiation-triggered Health regeneration** (plus the ability on
the Courier’s Mile variants). If the original also restores crippled limbs, that is a
hard-coded ghoul/engine rule, not a record — **[inference]**. NVForever today has no
per-actor limb-regeneration tick (`combat.rs:898` reads limb conditions, nothing writes
them back), so that half will not reproduce.

### 1.8 Tunnel entrances, exits and load doors

36 `DOOR` bases, ~92 placed door refs. The DLC is one long chain [observed: `XTEL` decode
and `fnvtool sim doors`]:

```
WastelandNV: CanyonWreckage (0x000E1B00)
  ⇄ 0x010039EB / 0x01003300            (cross-world)
NVDLC04DivideVistaWorld: NVDLC04VistaStart (0x010055E0)
  → 0x01007EFD / 0x01007F23            NVDLC04Silo01FromVistaDoor
NVDLC04Silo01 (0x01002ADF)  ⇄ NVDLC04Road01World (0x01002866)
  → 0x0100466A / 0x010039EE            NVDLC04RoadTunnelDoor01
NVDLC04RoadTunnel (0x01003EAB) — Collapsed Overpass Tunnel
  → 0x0100466B / 0x010083FA            NVDLC04RoadTunnelDoor02
NVDLC04Road02World (0x01002F73)
  → 0x0100CB7D / 0x0100CB7A            NVDLC04Road02ToSilo02Door
NVDLC04Silo02 (0x010028AE)  ⇄ NVDLC04NukeSilo2 (Courier’s Mile)
  → 0x0100C47F / 0x0100C480            NVDLC04CouriersMileDoor
NVDLC04NukeNCR: 0x0100B45B / 0x0100C472  (WastelandNV gate)
NVDLC04NukeLegion: reached by the ACTIVATOR `NVDLC04NukedLegionBoat` 0x0100C46B
```

Door bases [observed]: `NVDLC04Road01ToTunnelDoor` `0x010039F2`, `NVDLC04DivideDoor2`
`0x01003E2B`, `NVDLC04DivideDoor` `0x010039FA`, `NVDLC04RoadTunnelDoor01` `0x0100466D`,
`NVDLC04RoadTunnelDoor02` `0x0100466C`, `NVDLC04Silo1Door` `0x010039F0`, `NVDLC04Silo2Door`
`0x010039F5`, `NVDLC04CouriersMileDoor` `0x0100C47E`, `NVDLC04Road1Door` `0x010039E7`,
`NVDLC04Silo01MainExitDoor` `0x0100894B`, `NVDLC04Silo01FromVistaDoor` `0x01007F26`,
`NVDLC04CollapsedBuildingDoor` `0x0100846D`.

The base-world entrance is an override: the map marker `CanyonWreckageMapMarker`
`0x00157F7E` and the marker ref `NVDLC04CanyonWreckageMarkerREF` `0x00169213` in
`WastelandNV`’s `CanyonWreckage` cell `0x000E1B00`. [observed: `loadorder` overrides]

### 1.9 New weapons — and **Mercy**

53 `WEAP` records, of which 20+ are turret/sentry variants. The DLC’s unique/named weapons
[observed]:

| Weapon | FormID | Kind |
|---|---|---|
| Fist of Rawr | `0x0100CA89` | unique Deathclaw gauntlet |
| Fist of the North Rawr (WW) | `0x0100CA88` | unique gauntlet |
| Blood-Nap | `0x0100A606` | unique Bowie knife |
| Blade of the West | `0x01008B05` | unique bumper sword |
| Red Glare | `0x01004C3C` | rocket launcher |
| Shoulder Mounted Machine Gun | `0x01008858` | heavy gun |
| Arc Welder | `0x0100766B` | electrical |
| ED-E Arc Welder | `0x010076A9` | companion weapon |
| Laser Detonator | `0x01007670` | warhead tool |
| Industrial Hand | `0x01008CB9` | unarmed |
| H&H Tools Nail Gun | `0x0100925E` | silenced nail gun |
| Satchel Charge | `0x010076E3` | explosive |
| Flare Gun | `0x01004C4E` | flare |
| Flash Bang | `0x01004C35` | grenade |
| Bowie Knife | `0x010046C7` | melee |
| Great Bear Grenade Rifle | `0x010046C4` | 40 mm grenade rifle |
| Red Victory Grenade Rifle | `0x010046C3` | 40 mm grenade rifle |
| Old Glory | `0x010076E0` | flagpole |

**Mercy is not a Lonesome Road weapon, and not a Gun Runners’ Arsenal weapon either.**
`Mercy` is **`WeapNVGrenadeMachinegunUnique` `0x0015FFF4` in `FalloutNV.esm` (base game)**.
GRA’s closest is the **25 mm Grenade APW** `NVDLC05Weap25mmGrenadeAPWCustom` `0x0100081B`
(and the Mad Bomber variants). Lonesome Road’s only grenade launchers are the two 40 mm
“Great Bear / Red Victory” rifles above. [observed: inventories of all six masters,
grep for “Mercy”]

### 1.10 Scripts and “new functions”

- 242 `SCPT`, **2,230 script units**; 66,962 units in the whole load order
  [observed: `fnvtool script units`].
- **No extender functions, no extender syntax** in any LR unit
  (`fnvtool ext scan`: `units_with_extender_use: 0`, all syntax counters 0).
- **0 stubs**: every function the LR scripts call is implemented. The only four
  “stubbed” functions in the load order are deliberate no-ops
  (`PurgeCellBuffers`, `SetRumble`, `SetSceneIsComplex`, `PreloadMagicEffect`), and the
  only unregistered function, `GetIsObjectType` `0x11B1`, is used by **base-game**
  conditions, not LR [observed: `fnvtool script stubs` with and without LR].
- Notable functions the DLC leans on, all implemented: `PlayGroup`, `IsAnimPlaying`,
  `SetDestroyed`, `PlaceAtMe`, `Disable`/`Enable`/`MarkForDelete`, `AddScriptPackage`,
  `UseWeapon`, `PlayIdle`, `CastImmediateOnSelf`, `RestoreActorValue`, `AddPerk` (ranks),
  `SetPlayerTeammate`, `SetGhost`, `SetEssential`, `KillActor`, `StartQuest`, `SetStage`,
  `GetStageDone`, `ShowMap`, `GetButtonPressed`, `DisablePlayerControls`/`EnablePlayerControls`,
  `SetRestrained`, `SetInChargen`, `IncrementScriptedChallenge`, `ForceWeather`/`SetWeather`,
  `DisableNavmesh`/`EnableNavMesh`, `MoveToMarkerWithFade`, `SwapTexture`, `GetRandomPercent`.
  Files: `crates/fnv-game/src/functions/mod.rs`, `anims.rs`, `weather.rs`,
  `functions/navigation.rs`, `functions/player.rs`, `challenges.rs`.

This is the single best piece of news: **the Divide needs no new script opcode.**

### 1.11 BSA contents

| Archive | Files | Uncompressed | Breakdown |
|---|---:|---:|---|
| `LonesomeRoad - Main.bsa` | **5,781** | 766.9 MB | 2,045 `.nif`, 1,390 `.dds`, 1,123 `.lip`, 1,123 `.ogg`, 92 `.kf`, 7 `.dlodsettings`, 1 `.txt` |
| `LonesomeRoad - Sounds.bsa` | **77** | 28.8 MB | 64 `.wav`, 13 `.ogg` |

Both pass `fnvtool bsa check`. Largest assets: `nvdlc04_silo-elevator-shaft.nif`
10.9 MB (180 shapes, 282 k triangles, 7 sequences), `nvdlc04urockectsilo.nif` 5.5 MB
(117 k tri, morphs + particle system), `nvdlc04bldg11_collapse.nif` 4.3 MB (98 k tri,
9 particle systems, morphs, material-colour tracks), `nvdlc04bldmarketscol.nif` 4.2 MB
(96 k tri), and the 2.8 MB LOD building atlases for Divide, Road01, Road02, Vista and NCR.
The Sounds
BSA’s biggest are the missile-launch WAVs: `qst_missilelaunch_explode_pt1/2/3.wav`
1.8–2.0 MB each, `qst_ulysses_silo_open.wav` 1.6 MB. [observed: `fnvtool bsa list`,
`nif stats`, `nif scene`]

Voice: 1,123 `.lip` + 1,123 `.ogg` under 5 voice folders; **1,120 of 1,135 responses
(98.68 %) have a sound** [observed: `fnvtool voice coverage`].

---

## 2. What is new behaviourally, and whether the engine has it

| Set piece / mechanic | What it needs | Engine today | Verdict |
|---|---|---|---|
| **Warhead detonation** (24 placed) | `OnHitWith` filtered to a weapon on a non-actor; 30/40-hit counter; `PlaceAtMe` EXPL; `Disable`; challenge | All built: `hit_object` (`crates/fnv-game/src/combat.rs:702`), `PlaceAtMe`, EXPL + radiation zone, saved `RefState` | **Yes** |
| **Permanent change** | Disabled warhead stays gone across save/load | `RefState.enabled` saved (`fnv-sim/src/world.rs:176`, `:2378`) | **Yes** |
| **Collapsing bridge (Road01 exit barrier)** (`NVDLC04Road01ExitBarrierCodeHolderSCRIPT` `0x0100891C`) | Warhead + `PlayGroup Forward` on rockslide/debris STATs + `Enable` + rumble EXPL + sound | Object rigs play named sequences and pose collision (`engine/nvforever/src/object_anims.rs:1-45, 431`); `sim playgroup-calls` finds sequences for 180 STAT calls | **Yes** |
| **Collapsing building** (`NVDLC04DivideBuildingFallSCRIPT` `0x0100C759`) | 10 timed `PlaceAtMe` rumbles, 4 `PlayGroup`s, enable fallen building, sounds/music, stage 30 | Same object-anim + EXPL + sound systems | **Yes** |
| **Temple collapse** (`NVDLC04UlyssesBattleCodeboxSCRIPT` `0x0100937F`) | ~20 `PlayGroup`s on iris/rocket/dust, timed explosions, red-light toggles, camera shake | Object anims + EXPL + `shake.rs` (explosions shake the camera) | **Yes** |
| **Silo 01 lift** (`NVDLC04Silo1ElevatorScript` `0x01003217`) | 15+ `PlayGroup`s on shaft STATs, `DisableNavmesh`, `MoveToMarkerWithFade`, kill tunnelers, explosions, `SetDestroyed` | Object anims + moving collision; navmesh switches (`functions/navigation.rs`); character controller handles moving platforms (`fnv-phys/src/character.rs:234`) | **Yes** |
| **Silo 02 lift / fire** (`0x0100974E`, `0x0100974D`) | 6 fire points on random timers, tunnelers, explosion sequence, door swap | Timers, `PlaceAtMe`, `Enable/Disable`, navmesh | **Yes** |
| **Missile silo end** (`NVDLC04TempleLaunchTerminalSCRIPT` `0x01009C97`, `NVDLC04MissileLaunchQuestSCRIPT` `0x0100868E`) | message menu + `GetButtonPressed`, `StartQuest`, timed `ntimerstage`/`nmessage` stages, `PlaceAtMe` explosions, `ShowMap`, `EnablePlayerControls`, IMAD, weather | Menus, buttons (`functions/misc.rs`), quests, `ShowMap`, IMAD (`imagespace.rs`), weather | **Yes** |
| **ED-E companion + 5 upgrades** (`NVDLC04EDESCRIPT` `0x01004CF9`, `…EDEUpgradeSCRIPT` `0x0100BBE8`) | `AddPerk` ranks, `AddScriptPackage`, `SetPlayerTeammate`, `UseWeapon`, `PlayIdle`, `KillActor`, `SetDestroyed` | `AddPerk` increments rank for non-player actors (`functions/player.rs:41-52`); followers/teammates (`followers.rs`); creature `Flies` read | **Yes, partly** |
| **ED-E finale** (`0x0100AD49`) | `SetGhost`, `SetEssential 0`, `KillActor`, perk removal, objective/stage, IMAD, explosion | All built | **Yes** |
| **Ulysses’ scripted escort** (`NVDLC04UlyssesFake` `0x0100DC37`; `…FakeWalk/Sit/FacePlayer` packages) | Follow/Guard packages, `SayTo`, scripted `PlayGroup`, fake leave | Package choice + Follow/Accompany + dialogue; no teammate flag needed | **Yes** |
| **“Divide storm”** | 39 `NVDLC04SandStorm*` particle statics + 1 falling-dust static; REGN `RDSD` wind loops; weather; IMAD/IMGS | Particle systems (`nvf-assets/particles.rs`), object sequences, region sounds, weather | **Yes** (no WTHR lightning in the data) |
| **Lightning** | `WTHR` lightning + Rainy/thunder | None of the 15 LR weathers is Rainy, and all have **no SNAM and no MODL**; `Weather::lightning()` needs Rainy or a Thunder sound (`crates/fnv-world/src/sky.rs:223-225`) — **so no weather lightning is intended** | **N/A** |
| **Radiation in tunnels** | `XRAD` markers at 3–5 rad/s; rad water | Radiation markers (`fnv-game/src/radiation.rs`), 20 rad warhead zones, irradiated water | **Yes** |
| **Marked Men rad heal** | Trigger → `CastImmediateOnSelf` an ALCH (Health 15) on faction members; Ability `RadHeal` | `magic_item` accepts ALCH/SPEL/ENCH (`functions/magic.rs:11-18`); triggers; abilities | **Yes (health only)** |
| **Marked Men limb regeneration** | No record exists | No NPC limb regen tick | **Gap** (see §4.3) |
| **Tunnelers’ DT / specials** | `SPLO` entries of type **Actor Effect** (`NVDLC04TunnelerDT` etc.) | Only type Ability is held (`abilities.rs:70-72`) — but the original’s placed Tunnelers also read **base DT** (capture `o4_00_probe`); the spells are dead data | **No — parity** (see §4.0) |
| **Ending slides** (`NVDLC04NarratorSCRIPT` `0x01009236`) | `SayTo` chain + `SwapTexture` on `NVDLC04SlideShowScreenREF`, `SetInChargen`, teleport, credits | `SayTo`, `SwapTexture` (shape-name match incl. `##`, `engine/nvforever/src/texture_swap.rs:80-90`, issue #2226), `SetInChargen` | **Yes** |

**Bottom line:** the Divide is not blocked by an absent system. Its risks are (a) culling
and perf, (b) the Marked Men regeneration question, and (c) two polish items (the nuke
blur and the launch audio’s first-play timing). The Tunnelers’ DT is an explicit **non-gap**
— the original also leaves it at base.

---

## 3. Performance: predicted cost versus Novac

### 3.1 Reference points from the reports

- Goodsprings at 1280×800 on M2 Pro: **8.02–8.20 ms** steady (≈8.22 ms with the whole
  enhanced bundle); the frame is **GPU fill-bound** with a ≈0 intercept
  (`reports/exp-quality-budget.md:20-44`).
- Novac is the current worst town: **11.5 ms at 07:00** and 10.6 ms at noon at 1080p on
  the Windows bench (`docs/design/frame-rate-audit.md:384, 777`); Novac at noon measured
  11.20/11.15 ms at 1080p, 89 fps (`:925`).
- **No outdoor occlusion culling** and **no distance LOD for placed objects** are the two
  known culling holes (`reports/exp-culling.md:84-96`); interior planes/rooms are the only
  occluder logic (`engine/nvforever/src/occlusion.rs:22-27`).
- Sun shadows cost ≈1.7 ms at 1280×800; the shadow-thin experiment measured **caster
  count**, not view count, as what pays (`reports/exp-quality-budget.md:126-128`).
- Particles are 0.1–0.3 ms when live; unseen systems are culled
  (`exp-quality-budget.md:184`).

### 3.2 Same-metric comparison (25-cell ring, the engine’s default `--radius 2`)

| View | Refs in 5×5 | Triangles in 5×5 | Shapes (est.) | Culling available |
|---|---:|---:|---:|---|
| Novac (cell 0x0008434B) | 2,011 | **2.36 M** | ~2,700 | frustum, shadows, no outdoor occlusion |
| Goodsprings (cell) | 2,231 | **2.99 M** | ~3,900 | frustum, grass/tree LOD, no outdoor occlusion |
| **Road01 worst (grid 1,1; cell 0x01002874)** | **3,075** | **5.40 M** | ~4,900 | frustum only; 7 outdoor planes off |
| **Divide worst (cell 0x01002C8E)** | 1,796 | **3.98 M** | ~3,100 | frustum only; 2 outdoor planes off |
| **Road02 worst (cell 0x0100430A)** | 1,443 | **3.18 M** | ~2,600 | frustum only; 1 outdoor plane off |
| Courier’s Mile (cell 0x0100AA16) | 173 | 0.34 M | ~300 | frustum; 10 outdoor planes off |

Triangles/refs are summed from the placed refs’ models (base + LR scenes), so they are a
ceiling; the *ratios* are the useful part. [inference from `fnvtool world refs` + `nif
scene`]

**Largest single cells** (one cell loaded, before the ring):
Road01 `0x01002874` **606 refs / 742 k tri / 220 models**; Divide `0x01002C8E` 339 / 465 k;
Road02 `0x0100430A` 291 / 543 k; then Road01 `0x0100286E` 245, `0x01002875` 256,
`0x0100287A` 247. [observed]

**Interiors are the real cliff.** One cell, culling only where rooms exist:
RoadTunnel **2.17 M tri with 0 rooms/portals**; Ulysses’ Temple **1.86 M with 1 portal**;
Silo 02 **995 k with 0 rooms/portals/planes**; Silo 01 1.77 M but 22 rooms/28 portals
(should cull well). [observed + inference]

**VFX load**: 39 `NVDLC04SandStorm*` particle statics (Divide 5, Road01 15, Road02 19),
1 `NVDLC04FallingDust512`, and ~180 fire/smoke/ember statics across the four corridor
worlds. 72 `LIGH`, 33 `EXPL`, 111 `SOUN`. Road01’s long sightline sees many of these at
once; the engine culls systems whose boxes are outside every camera
(`reports/exp-culling.md:614-661`), which helps behind the player but not down the road.

### 3.3 Prediction

Order-of-magnitude, M2 Pro, 1280×800, default 3-cascade `--sun-shadows`, `--graphics
enhanced`:

| View | Prediction | Reasoning |
|---|---|---|
| Novac noon (baseline) | **~9–12 ms** [inference] | 11.5 ms at 07:00 / 10.6 at noon on the 4070 at 1080p; M2 Goodsprings 8.0–8.2 |
| Divide exterior worst | **~12–17 ms** (+30–50 %) | 1.69× Novac triangles; long sightline, both Divide planes off; shadows on 1.7× casters |
| Road01 worst (grid 1,1) | **~14–20 ms** (+50–80 %) | 2.3× Novac triangles (1.8× Goodsprings), 1.5× refs; the densest cell (606 refs) sits inside the ring; 7 planes off |
| Road02 worst | **~12–16 ms** | 1.35× triangles, but the long diagonal opens the 3rd cascade |
| Collapsed Overpass Tunnel | **~14–22 ms** | 2.17 M tri in one cell with **no room/portal culling**; 4 planes only; radiation/ dust VFX |
| Silo 02 | **~11–18 ms** | 995 k tri, 0 rooms/portals/planes; interior lights and smoke |
| Silo 01 | **~8–12 ms** | 1.77 M tri but 22 rooms/28 portals and 8 planes; if the portal graph resolves, culling pays |
| Ulysses’ Temple (fight) | **~15–24 ms** | 1.86 M tri, 1 portal for 1,584 refs, 16 Marked Men + Ulysses + turrets + explosions |
| Warhead detonation frame | **+3–8 ms spike** | 5,632-unit-radius EXPL, light, 18 s radiation zone, particles, physics pushes |

[inference] The frame is fill-bound, so geometry growth does **not** scale 1:1; the
1.8× triangle count mostly buys vertex/bin/shadow work, not pixels. The 50–80 % range is
the honest envelope, not 1.8×.

**What would move it most, in order:** enable the 7/10/2/1 outdoor planes for the Divide
(`--occlusion-planes-outdoors` first, then by default if it validates); give the Tunnel /
Silo 02 / Temple a portal graph (or engine-side Hi-Z); drop `--radius` to 1 for these
corridors; use `--sun-shadows=performance` (≈0.8–1.0 ms).

---

## 4. One non-gap, then the Top 5 likely gaps (with file:line)

### 4.0 A non-gap to leave alone: the Tunnelers’ DT spells

Every Tunneler variant lists an `SPLO` of type **Actor Effect** (`NVDLC04TunnelerDT`
`0x0100D6C4` +2, Brute `0x0100D6C5` +5, Boss `0x0100DCA8` +10, plus
`NVDLC04TunnelerBruteSpecial` `0x0100D6C0` / `…AmbushSpecial` `0x0100D6BF`). The engine
holds only **type Ability** spells (`crates/fnv-game/src/abilities.rs:70-72`), so those
spells are never active.

**That is correct parity, not a bug.** The observer capture `o4_00_probe` (2026-10-30)
read `IsSpellTarget 0` and **base Damage Threshold** on placed Tunnelers in the *original*,
while an Ability spell on a spore carrier read 1. The DT spells are dead data. Do not
“fix” this by applying SPLO Actor Effects wholesale; that would diverge from the original.
The only legitimate change would be a per-record exception if a later capture proves one.
[observed: `abilities.rs:60-72`; `docs/handoff/esm-audit-2026-10-25.md` §3 row 1]

---

### 4.1 The Collapsed Overpass Tunnel / Silo 02 / Ulysses’ Temple get no room culling

**What happens.** The engine’s room/portal culling needs base `0x1F` room markers and
`0x20` portals:

`engine/nvforever/src/rooms.rs:10-13, 79-80`
```rust
//! - **Data**: room markers are references of base `0x1F` ...; portals are references of
//!   base `0x20` ...
pub const ROOM_MARKER: u32 = 0x1F;
pub const PORTAL: u32 = 0x20;
```

The DLC’s worst interiors have no usable room/portal graph:
- `NVDLC04RoadTunnel`: 719 refs, **2.17 M tri**, **0 rooms, 0 portals**, 4 planes,
  76 collision markers (`0x21`, collision only).
- `NVDLC04Silo02`: 859 refs, 995 k tri, **0 rooms, 0 portals, 0 planes**.
- `NVDLC04DivideUlyssesTemple`: 1,584 refs, 1.86 M tri, **2 room markers, 1 portal**,
  3 planes.

Only `NVDLC04Silo01` has a usable graph (22 rooms / 28 portals / 8 planes). So these three
interiors are essentially “draw the whole cell” once the camera is inside. Note
that none of these cells places a `0x15` `MultiBoundMarker`; the engine’s separate
“multibounds are not used” note (`rooms.rs:39-40`) is real but is **not** the cause here —
there is simply no portal graph to walk.

**Test plan.**
```
./target/release/nvforever --data "<Data>" --cell NVDLC04RoadTunnel \
  --pos 3476,2,750 --hour 12 --explore --size 1280x800 --graphics enhanced \
  --sun-shadows --log-frame-times
```
Expected log (from `rooms.rs`):
```
rooms: NVDLC04RoadTunnel: 0 rooms, 0 portals
occlusion: NVDLC04RoadTunnel: 4 planes
```
Then compare `--no-occlusion-planes` and `--radius 1`; a large delta means planes are
carrying the culling. Repeat for `NVDLC04Silo02` (`--pos 228,-588,-185`) and
`NVDLC04DivideUlyssesTemple` (`--pos -4,-2453,-856`), where `rooms:` should say
`2 rooms, 1 portal`.

**Fix direction.** The content has no portal graph to read, and the engine cannot author
one into read-only DLC data. Cull them engine-side: Bevy’s vendored Hi-Z (one component
away, `reports/exp-culling.md:18-22`), or the occlusion planes already present. Reading
`0x21` collision markers would not help — they are not occluders.

---

### 4.2 No outdoor occlusion, and the Divide’s outdoor planes are off by default

**What happens.** Exterior occlusion planes exist in the DLC — **7 in Road01, 10 in
Courier’s Mile, 2 in the Divide, 1 in Road02** — but the engine ignores outdoor planes by
default because of the Primm roof-sign bug:

`engine/nvforever/src/occlusion.rs:22-27`
```rust
//! - **Interiors only by default** [engineering choice]: the exterior planes are not all
//!   inside their walls. At Primm, plane 0x00177B3D ... hid the letters of a roof sign ...
//!   `--occlusion-planes-outdoors` uses the exterior planes too, for measuring.
```
Combined with `reports/exp-culling.md:84-96` (“No occlusion culling anywhere outdoors”,
“No distance LOD for placed objects”), the Divide’s whole 5×5 ring is binned and vertex-
processed, only frustum-culled. This is exactly the shape of level (long straight corridor,
ruins on both sides, a vanishing point) where occlusion pays most.

**Cost.** Road01 worst ring: 3,075 refs / 5.40 M tri (1.5× refs, 2.3× triangles vs Novac). The planes are
cheap to test and were authored for these views; the risk is the Primm-class false hide.

**Test plan.**
```
./target/release/nvforever --data "<Data>" --world NVDLC04Road01World \
  --cell 0x01002874 --pos 6438,6284,14075 --hour 12 --explore \
  --size 1280x800 --graphics enhanced --sun-shadows --log-frame-times

# A/B in one session / two runs:
  --occlusion-planes-outdoors      # 7 planes active
  --no-occlusion-planes            # planes off (current behaviour)
```
Log lines: `occlusion: <n> planes in the loaded cells` and
`occlusion: <n> planes in front, <h> of <m> meshes hidden by planes, <q> portals not
followed`. Compare the `refs drawn` / `shapes` loading line and frame time. If no roof-sign
regression appears on the Divide, flipping the default for these worldspaces is a
contained win. Repeat at Divide `--pos -10220,2376,1500` and Road02
`--pos 30559,2109,19248`.

---

### 4.3 The “regenerating limb” rule is absent (health rad-heal exists; no limb regen)

**What the data has** (§1.7): a radiation-triggered **Health** heal (ALCH
`NVDLC04RadHealFood` `0x0100DEAB`, +15 HP / 864,000 s, cast by
`NVDLC04RadiationHealTrigger` `0x0100DA81` on faction members) and the Ability
`NVDLC04MarkedMenRadHeal` `0x0100CEE4` on Courier’s Mile variants. **No Marked Men record
or script restores a limb**; `NVDLC04RegenEffect` `0x0100D359` is an orphan MGEF whose
script only restores Health.

**What the engine does.** Limb conditions are read from actor values and written only by
explicit scripts/items:
`crates/fnv-game/src/combat.rs:898-900`
```rust
pub fn is_crippled(&mut self, r: FormId, condition: u16) -> bool {
    actor::actor_value(self, r, condition).is_ok_and(|v| v <= 0.0)
}
```
The per-second ability tick (`abilities.rs:40` `CONDITION_INTERVAL = 1.0`, `:280`) rechecks
conditions but applies no regeneration. So a crippled Marked Man stays crippled forever
(unless the player heals it), and the rad-heal only restores Health.

**Is it a gap?** If the original heals limbs by hard-coded ghoul logic, yes — and it is
not expressible in the records, so it has to be an engine rule [inference]. If the owner’s
memory is of the **Health** regen in radiation, that half already works and only needs a
test.

**Test plan.**
```
# cripple a Marked Man's leg, then wait:
prid <MarkedMen ref>
SetActorValue LeftMobilityCondition 0
GetActorValue LeftMobilityCondition      # 0
# wait 60 s in game (T), then:
GetActorValue LeftMobilityCondition      # today: still 0
```
For the rad heal: stand a Marked Man in a radiation marker (`XRAD 3` at
`0100A327/8/9` in `NVDLC04RoadTunnel`, `XRAD 5` at `0100C3E9` in the Divide), damage it,
wait 10 s, `GetActorValue Health`; expect it climbing if the trigger fires. Add a log in
`abilities.rs` (`regeneration: <ref> +N <av>`) if you implement it.

---

### 4.4 The nuke finale loses its image-space blur (IMGS blur radius/passes unused)

**What happens.** The nuke image space `NVDLC04NukeIS` `0x0100BCC7` sets
`blur_radius 7.0`, `blur_passes 3.0`, `target_lum 1.4`, `bright_scale 2.0` — a heavy
white-out. `NVDLC04WastelandNukeISFX` `0x0100D1D0` and the transition IMADs
(`0x0100BCC8`, `0x0100CB8F`) drive the flash/fade. The engine applies IMAD’s
`ScreenEffect.blur_radius` (`engine/nvforever/src/imagespace.rs:660, 690`) but the
**IMGS HDR blur radius/passes are parsed and never consumed** — the known gap
`docs/handoff/esm-audit-2026-10-25.md` §3 row 4 (“Image-space dimmers and blur … read,
unused: … HDR and bloom blur radius and passes, bloom alpha”). So the nuke’s white-out is
a tint/fade, not the smeared 3-pass blur of the original.

**Why it matters.** The finale is the DLC’s payoff; the blur is what sells the distance and
scale of the detonation. It is also cheap: a quarter/half-res 3-pass blur only while the
nuke IMAD is active.

**Test plan.**
```
./target/release/nvforever --data "<Data>" --world NVDLC04Road01World \
  --cell 0x01002942 --pos 8480,4460,13700 --hour 12 --play \
  --graphics enhanced --size 1280x800
# then take the MQ03b/MQ04 launch path to the nuke (the IMAD is applied by the
# ending scripts; CastImmediateOnSelf accepts a SPEL/ALCH/ENCH, not an IMAD).
```
Log line to add/grep: `imagespace: <modifier> blur <r> × <passes>`; today it should not
appear for `NVDLC04NukeIS`. Compare a screenshot at the flash’s peak with `--no-bloom`/
`--graphics light`: the difference should be only tint today, and tint+blur after the fix.

### 4.5 The 150 ms one-shot limit against 1.8–2.0 MB launch WAVs

`engine/nvf-play/src/sfx.rs:924` drops a one-shot whose file is not decoded within
**150 ms**; the missile-launch sounds are 1.8–2.0 MB each and several play in the sequence
(`NVDLC04QSTMissileLaunchPt1/2/3`, `NVDLC04QSTUlyssesFire`, `…SiloOpen`). Decode is on a
worker (`sfx.rs:1196-1237`), so this is not the old 9–15 ms main-thread stall, but the first
play at the climax can still arrive late or be dropped. This is a **risk**, not a measured
failure: whether 150 ms is enough depends on the machine and the I/O pool.

Test: replay MQ03b and read the `sfx` exit report (`waits`, `expired`, `hard stops`) and
`sfx::decode` spans. If a launch one-shot is `expired`, either preload the sequence’s SOUNs
(`PreloadMagicEffect`-style) or exempt script-sequenced one-shots from the cap.

---

## 5. Test plan you can run

All commands assume `EXE=./target/release/nvforever`, `DATA="…/Fallout New Vegas English/Data"`,
and a load order that includes `FalloutNV.esm LonesomeRoad.esm`. Add `--log-frame-times`
and `--screenshot` where useful. Nothing below builds or launches anything from this audit;
these are for the owner’s next session.

### 5.1 Exterior density / culling (Road01 worst cell)

```
"$EXE" --data "$DATA" --world NVDLC04Road01World --cell 0x01002874 \
  --pos 6438,6284,14075 --hour 12 --explore --size 1280x800 \
  --graphics enhanced --sun-shadows --log-frame-times
```
Look for the loading line:
```
cells 25, refs drawn ~3,000, shapes ~4,800, models ~1,000, ... lights ..., grass 0
```
and the occlusion line `occlusion: 7 planes in the loaded cells`. Then A/B
`--occlusion-planes-outdoors` vs `--no-occlusion-planes` and `--radius 1`; the delta is
the §4.2 win.

### 5.2 The Divide’s dense bend

```
"$EXE" --data "$DATA" --world NVDLC04DivideWorld --cell 0x01002C8E \
  --pos -10220,2376,1500 --hour 12 --explore --size 1280x800 --graphics enhanced --sun-shadows
```
Expect ~1,800 refs in the ring, 3.98 M tri, `weather fx: lightning in …` should **not**
appear (the LR weathers are not Rainy and have no Thunder sound). Sandstorm systems should
show in the particle census / the `particles` summary; there is no particle on/off switch,
so compare the same pose with the sandstorm statics disabled only if you add a test aid.

### 5.3 Collapsed Overpass Tunnel (no culling)

```
"$EXE" --data "$DATA" --cell NVDLC04RoadTunnel --pos 3476,2,750 \
  --hour 12 --explore --size 1280x800 --graphics enhanced --sun-shadows --log-frame-times
```
Expected:
```
rooms: NVDLC04RoadTunnel: 0 rooms, 0 portals
occlusion: NVDLC04RoadTunnel: 4 planes
```
Then `--no-occlusion-planes` and `--no-room-culling`; on a cell with 0 rooms/0 portals
`--no-room-culling` should change nothing (the gap), while `--no-occlusion-planes` should be
slower. Radiation should tick: stand at `0100A327` `XRAD 3` (`4250,-621,663`);
`GetRadiationLevel` > 0 and the Geiger counter plays.

### 5.4 Silo 01 vs Silo 02 (portal graph vs none)

```
"$EXE" --data "$DATA" --cell NVDLC04Silo01 --pos 192,2792,14611 --explore --hour 12 --log-frame-times
"$EXE" --data "$DATA" --cell NVDLC04Silo02 --pos 228,-588,-185 --explore --hour 12 --log-frame-times
```
Expected difference in the log:
```
rooms: NVDLC04Silo01: 22 rooms, 28 portals
rooms: NVDLC04Silo02: 0 rooms, 0 portals
```
Silo 01’s `meshes hidden` count should be large; Silo 02’s zero.

### 5.5 Ulysses’ Temple (fight cost)

```
"$EXE" --data "$DATA" --cell NVDLC04DivideUlyssesTemple \
  --pos -4,-2453,-856 --hour 12 --play --size 1280x800 --graphics enhanced --sun-shadows
```
Spawn the temple Marked Men (`NVDLC04TempleMarkedMenQuest` stage path) and measure the
fight. Expected `rooms: … 2 rooms, 1 portal`, i.e. almost everything drawn.

### 5.6 Warhead detonation and the permanent state

Stand at a warhead (Road01 `0x010087B1` at `8480,4460,13524` or Divide `0x010073AE` at
`15875,4152,1246`), give the player the Laser Detonator and fire:
```
player.additem 01007670 1
player.equipitem 01007670
```
Hit the warhead 30 times. Expect:
- `playgroup: <ref> plays Right` at hit 5 and `plays Left` at hit 20 (the generic script);
- `explosion: …` at hit 30, `destroyed`/`disabled` state, and `challenge: Warhead Hunter`
  increment (`IncrementScriptedChallenge 0x0100A604`);
- after 30 hits the ACTI is `GetDisabled 1` and stays disabled through a save/load;
- the 5,632-unit blast + 18 s/1,024-unit radiation zone.
Repeat save → load → cell reload: the disabled warhead must not return.

### 5.7 Marked Men regen / rad heal

```
# stand in XRAD 5 (RadiationMarker 0100C3E9 at -9582,830,2099 in the Divide),
# then bring a Marked Man into the trigger and damage it:
player.setpos -9582 830 2099
prid <MarkedMen ref>
moveto player
DamageActorValue Health 100
# wait 10 s:
GetActorValue Health          # should climb (rad heal trigger)
SetActorValue LeftMobilityCondition 0
# wait 60 s:
GetActorValue LeftMobilityCondition   # today 0 = no limb regen
```

### 5.8 Missile-silo climax and sound

Run the `MQ03b`/`MQ04` path to the launch terminal (or `SetStage 01003615 10` then use
the terminal). Watch:
- `sfx` exit report (`waits`, `expired`, `hard stops`);
- `sfx::decode` spans and whether the 2 MB `qst_missilelaunch_*` files arrive before
  their one-shots expire (`MAX_ONE_SHOT_WAIT`, 150 ms);
- `imagespace: …` for the nuke IMAD; the missing 3-pass blur is §4.4;
- `playgroup` on the rocket/iris/dust STATs and `temple collapse` rumble.

### 5.9 ED-E

Recruit ED-E (`NVDLC04EDEHireTrigger` / dialogue), let it follow through the Silo 01 door,
use the Commissary, and take the 5 upgrades. Check:
- `perks: ED-E gains Camarader-E (rank 1..5)` (`functions/player.rs:41-52`);
- `followers`/teammate behaviour through load doors (`followers.rs`);
- the finale path (`NVDLC04EDEFinaleQuest`): `SetGhost`, `KillActor`, perk removal,
  `SwapTexture` on the slide screen.

### 5.10 Ending slides

Reach `NVDLC04SlideShow` (`0x01009230`). Expect the `SayTo` chain in
`NVDLC04NarratorSCRIPT` (`0x01009236`) and `SwapTexture` on
`##NVDLC04_IntroMovie00:0` for each `NVDLC04_EndingSlide_*` texture. If every slide shows
the same picture, the block-name match is the suspect (`texture_swap.rs:80-90`, fixed for
`##GS01:0` in #2226).

---

## 6. Method and limits

- Counts and FormIDs: `fnvtool esm stats/inventory/decode`, `world list/cells/refs/check`,
  `sim doors/playgroup-calls`, `script units/decompile/stubs/uses`, `bsa list/check`,
  `nif scene/stats/anim`, `voice coverage`, `ext scan`, `quest sweep`.
- Geometry: per-file triangle and shape totals from `fnvtool nif scene` over
  `LonesomeRoad - Main.bsa` and `Fallout - Meshes.bsa`; per-cell sums are the ceiling of
  what a cell can submit, not what the frustum/rooms keep.
- Code claims were read in the tree, not inferred from the DLC: `abilities.rs`,
  `rooms.rs`, `occlusion.rs`, `sfx.rs`, `object_anims.rs`, `texture_swap.rs`, `followers.rs`,
  `functions/*`.
- **Not done:** no build, no game launch, no capture, no screenshot, no save. The frame-time
  predictions are [inference] from the two reports plus the triangle/ref ratios; they must
  be measured with `--log-frame-times` before being quoted as fact.
- **Game data:** only read; no file was extracted or copied. The derived JSON under
  `…/opencode/lr-audit/` is private and not part of the deliverable.

### Open questions for the owner / observer

1. Does the original restore **crippled limbs** on Marked Men (not just Health)? If yes,
   where is the rule (race, engine, or script)? The records do not say.
2. Is the Divide’s outdoor plane set safe to enable by default (the Primm roof-sign class
   of bug), or only for `NVDLC04Road01World` / `NVDLC04NukeSilo2`?
3. Is the 3-pass `NVDLC04NukeIS` blur wanted as a settings row (`nuke-blur`) or tied to the
   IMAD?
4. Is the 150 ms one-shot limit acceptable for the launch WAVs, or should script/`PlaySound`
   one-shots in a scripted sequence bypass it?
