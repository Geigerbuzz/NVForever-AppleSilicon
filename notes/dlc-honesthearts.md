# Honest Hearts (NVDLC02) — engine audit

Repo read-only: `…/opencode/nvf` @ the working tree. Game data read-only:
`/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data`.
Nothing was built, no game was launched, no game data was copied, and no tracked file was
edited. All data below comes from `./target/release/fnvtool` plus reading the engine
sources. Where an engine path is given it is relative to `engine/nvforever/src/` unless
another crate is named.

Confidence tags: **[O]** observed in the data or the code, **[I]** inference from both,
**[H]** hypothesis that needs a playtest/capture.

**Method.** Read-only `fnvtool` calls only: `esm stats/inventory/decode`, `world
list/cells/refs/land/heights`, `bsa list`, `nif scene/decode`, `script
stubs/uses/decompile/sweep/run`, `ai survey/day`, `ext scan`, `sim doors`. The large
outputs (36k records, 6.7k BSA files, 5.1k NIF objects/shapes, 12k decompiled units) were
parsed outside the repo; no game file was extracted into it. The only launch-shaped test
was `fnvtool script run` headless against the new-game state, which starts the game's own
scripts but draws nothing.

---

## 0. TL;DR

* **The data is fully readable and internally coherent.** `HonestHearts.esm` has
  **36,202 records** (80 record types), including **4,096 LAND**, **4,122 CELL**,
  **15,414 REFR/ACHR/ACRE**, **585 NAVM**, **55 QUST**, **628 DIAL / 1,238 INFO**,
  **239 SCPT**, **96 CREA** and **38 WEAP**. There is **no TREE record type in the DLC**
  — Zion's trees are **STAT** meshes. [O: `fnvtool esm stats`, `world refs`]
* **Zion is not a foliage cliff at the default 5×5 cell ring.** Its loaded ring holds
  **0.7k–2.4k references and 1.1k–3.9k shape instances**, and **0.2–1.2M estimated tree
  triangles**, against Goodsprings' 1,948 refs / 3,590 shapes / 1,731 SpeedTrees
  (≈7M leaf triangles). The big cost is **not** the number of Zion trees; it is the
  absence of any distance LOD or shadow exemption for **STAT** trees and the ordinary
  terrain/LOD fill. Predicted **12–21 ms/frame at 1280×800 on the M2 Pro** for the
  interesting views (up to ~26 ms at a rim with sun shadows), against Goodsprings'
  20.84 ms [I].
* **The first visible thing likely to be wrong is rain, not the encounters.** Its six
  exterior WTHRs carry **no `MODL` precipitation model**; the visible rain is four
  initially-disabled ACTI particle emitters that `NVDLC02rainscript` `MoveTo`s to the
  player. The renderer's script-enabled-ref path indexes dormant refs by their **authored
  grid cell**, and `MoveTo` changes the simulation cell but not that index, so rain is
  likely confined to the Narrows area. It also only starts once `IsRaining` reports the
  weather fully faded in. [I]
* **The encounter machinery does spawn, but it does not re-roll.** `NVDLC02Enc` /
  `NVDLC02Eve` pick an encounter in `NVDLC02ZionEncInt`, `ResurrectActor` and `MoveTo` a
  batch of spawn markers, and the code-holder scripts then `Enable` them 0.3 s apart.
  Because `ResurrectActor` treats a living actor as “only healed”
  (`crates/fnv-game/src/resurrect.rs:81,96-116`), the leveled pick (`TPLT` → `LVLC`/`LVLN`)
  is never rolled again: the same cazador/White Leg variant returns on every visit. [I]
* **Integration is in better shape than the above suggests.** A headless start-game run
  (`fnvtool script run`) shows `NVDLC02MQ00` running, `bFormListsUpdated = 1` after all
  118 `AddFormToFormList` calls, `NVDLC02RainQuest` running, and **zero unhandled or
  stubbed functions** (`unhandled {}` / `stubbed {}` in the trace). `script stubs` finds
  only one unhandled function in the whole base+HH load order: `GetIsObjectType`
  (`0x11B1`), with **0 calls and 1 condition use**. The DLC uses **no NVSE**
  (`fnvtool ext scan`: 0 units with extender use, 0 extender syntax). [O]
* **The "survival-cave maps" are present as map markers and map items, not as authored
  local-map pictures.** The engine draws its own local-map outline; it writes no local
  map pictures (`crates/fnv-game/src/nvse_other.rs:566-567`). Cave interiors otherwise use
  supported pieces: `XCIM` image spaces, `LTMP` lighting templates, `XCMO` music,
  `XCAS` acoustic spaces, `XCWT` water. [O/I]

---

## 1. Data inventory

### 1.1 HonestHearts.esm record counts

`fnvtool esm stats "$D/HonestHearts.esm"`:

| | |
|---|---|
| TES4/HEDR records | **36,202** |
| Groups | 9,111 |
| Compressed records | 4,266 |
| Deleted | 10 |
| HEDR count | 45,312 (matches records + groups − 1) |
| Record types | 80 |
| `TREE` records | **0** |

Most relevant counts (full table is in the `by_type` JSON):

| Type | n | What it is |
|---|---:|---|
| REFR | 22,508 | placed objects |
| CELL | 4,122 | 4,097 Zion exterior + 25 interiors/overrides |
| LAND | 4,096 | every grid cell of Zion has landscape |
| INFO / DIAL | 1,238 / 628 | dialogue lines / topics |
| NAVM | 585 | navmeshes |
| PACK | 367 | AI packages |
| STAT | 279 | all of Zion's trees, rocks, props |
| ACHR / ACRE | 246 / 185 | placed people / creatures |
| LVLI / LVLC / LVLN | 241 / 33 / 26 | item / creature / NPC leveled lists |
| SCPT | 239 | scripts (779 units) |
| NPC_ | 170 | NPC bases, many spawn markers |
| ACTI | 135 | activators, incl. rain emitters |
| CREA | 96 | creatures, incl. spawn markers |
| QUST | 55 | quests |
| WEAP / ARMO / AMMO | 38 / 23 / 4 | new weapons / armour / ammunition |
| FACT | 36 | factions |
| GRAS / LTEX | 4 / 6 | grass types / new landscape textures |
| WTHR / CLMT / REGN | 9 / 4 / 9 | weather / climates / regions |
| PERK / CHAL | 10 / 7 | new perks / achievements |
| RCPE / IMOD | 32 / 6 | crafting recipes / weapon mods |
| MESG / NOTE / MISC | 71 / 21 / 19 | messages / notes / map items |
| LGTM / IMGS / ECZN | 2 / 1 / 3 | cave lighting / image space / encounter zones |

The DLC also **overrides `WastelandNV` (WRLD 0x000DA726)**; the override is field-for-field
equivalent in the fields that matter (ICON, MNAM, ONAM, DATA, NAM0/NAM9), so it is a
no-op copy from a newer master, not a map change. [O]

### 1.2 Zion worldspace and cells

`fnvtool world list` / `world cells --world NVDLC02ZionCanyon`:

| | |
|---|---|
| Worldspace | **`NVDLC02ZionCanyon`**, FormID **0x0100683B** |
| Name | Zion Canyon |
| Persistent cell | **0x01008882** (908 refs; 191 initially disabled; 69 enable-parented) |
| Cells | **4,097** (full 64×64 grid −32..31) |
| Land cells | **4,096** |
| References | **15,414** |
| Cells with any reference | **322** |
| Named cells | **45** |
| Playable grid extent (refs) | x −11..12, y −13..13 |
| Sampled landscape height range | **4,528 … 10,400** units (45 named cells) |
| Default water height | 5,000 |

The worldspace has the "Small World" flag and ships its own LOD: 370 terrain LOD NIFs
(level 4/8/16), 34 object LOD blocks (level 4 only) and
`lodsettings\vdlc02zioncanyon.dlodsettings`. [O: BSA listing; `lod.rs:4-10`]

Key exterior cells (FormID, grid):

| EditorID | FormID | grid | refs |
|---|---|---|---:|
| `NVDLC02TheNarrows` (Sorrows Camp) | 0x01007802 | 1,7 | 197 |
| `NVDLC02DeadHorsesCamp` | 0x0100736E | 6,−8 | 121 |
| `NVDLC02ThreeMarysPool` | 0x0100688A | −7,−10 | 155 |
| `NVDLC02ThreeMarysMassacre` | 0x0100687A | −7,−8 | 116 |
| `NVDLC02SouthernPassage` | 0x0100688F | −4,−11 | 62 |
| `NVDLC02WhiteLegsCamp` | 0x0100696C | −9,−7 | 113 |
| `NVDLC02EasternVirgin` | 0x01007363 | 3,−6 | 82 |
| `NVDLC02PineCreek` | 0x0100734D | 4,−3 | 61 |
| `NVDLC02SecV22DOCamp` | 0x01007813 | 5,4 | 106 |
| `NVDLC02SecZFLodge` | 0x01007837 | 4,0 | 116 |

Persistent references are indexed by the **grid cell containing their position**
(`world.rs:101-108`), which matters for the Zion entrance/exit door (both are persistent;
see §4 and §5).

All 45 named exterior cells (grid x,y): `NVDLC02WhiteLegsCamp` −9,−7; `NVDLC02ThreeMarysPool`
−7,−10; `NVDLC02ThreeMarysMassacre` −7,−8; `NVDLC02ThreeMarysCave` −6,−7;
`NVDLC02ThreeMarys` −5,−8; `NVDLC02SecBBluff` −5,−5; `NVDLC02SecRSEagle` −5,−4;
`NVDLC02SouthernPassage` −4,−11; `NVDLC02SecTBBridge` −3,−4; `NVDLC02SecCFOverlook` −3,−3;
`NVDLC02SecPCamp` −3,−1; `NVDLC02SecMGCave` −3,0; `NVDLC02SecRRDocks` −2,−7;
`NVDLC02SecDPoint` −2,−4; `NVDLC02SecZGStore` −2,1; `NVDLC02SecZRStation` −2,2;
`NVDLC02SecVRiver` −1,−5; `NVDLC02SecEFBridge` −1,−1; `NVDLC02SecRSOsprey` −1,2;
`NVDLC02SecTSkies` 0,−5; `NVDLC02SecCRNegra` 0,−4; `NVDLC02SecTAerie` 0,−2;
`NVDLC02SecEFCamp` 0,−1; `NVDLC02SecCGuarache` 0,1; `NVDLC02SecORBridge` 1,−5;
`NVDLC02SecACave` 1,−2; `NVDLC02SecCMound` 1,4; `NVDLC02TheNarrows` 1,7;
`NVDLC02SecCSBus` 2,−7; `NVDLC02SecRSPeregrine` 2,−6; `NVDLC02SecABurrow` 2,−4;
`NVDLC02SecSSentinels` 2,0; `NVDLC02SecSFCamp` 2,2; `NVDLC02SecZWBooth` 3,−7;
`NVDLC02EasternVirgin` 3,−6; `NVDLC02SecVFCamp` 3,−4; `NVDLC02SecNFBridge` 3,−2;
`NVDLC02PineCreek` 4,−3; `NVDLC02SecYCave` 4,−2; `NVDLC02SecZFLodge` 4,0;
`NVDLC02SecWWDocks` 5,0; `NVDLC02SecCWDocks` 5,1; `NVDLC02SecV22DOCamp` 5,4;
`NVDLC02DeadHorsesCamp` 6,−8; `NVDLC02SecBMounds` 6,−1.

### 1.3 Honest Hearts interiors (caves, camps, shops)

21 HH-owned interior cells (plus four HH overrides of base-game cells such as
`NorthernPassageINT 0x00157A92`):

| EditorID | Name | refs | notes |
|---|---|---:|---|
| `NVDLC02PrefabCaves` | PREFAB CAVES | 462 | prefab holding cell |
| `NVDLC02NarrowsAbandoned` | Sweet Flower Cave | 315 | cave |
| `NVDLC02Survivalist01` | **Stone Bones Cave** | 530 | Survivalist logs |
| `NVDLC02NarrowsTunnel` | Crossroad Cavern | 356 | cave |
| `NVDLC02NarrowsSorrows` | Half Mouse Cave | 303 | cave |
| `NVDLC02NarrowsWhiteLegs` | Glass Chime Cave | 290 | cave |
| `NVDLC023MarysCave` | Three Marys' Caverns | 330 | cave |
| `NVDLC02EasternVirginSurvivalistCave` | **Fallen Rock Cave** | 593 | Survivalist logs |
| `NVDLC02EasternVirginAngelCave` | Angel Cave | 426 | Joshua/Daniel |
| `NVDLC02ZionStore` | General Store | 403 | |
| `NVDLC02ZionStation` | Ranger Station | 205 | |
| `NVDLC02ZionLodge` | Fishing Lodge | 268 | |
| `NVDLC02NarrowsWhiteBird` | White Bird's Cave | 151 | |
| `NVDLC02ZionEncInt` | **Zion Encounters Cell** | 153 | **spawn markers** |
| `NVDLC02ZionYaoGuaiCave` | Yao Guai Cave | 377 | Ghost of She |
| `NVDLC02ZionSCaveW` | Morning Glory Cave | 604 | |
| `NVDLC02ZionSCaveS` | Two Skies Cave | 487 | |
| `NVDLC02ZionSporeCave` | Cueva Guarache | 1,055 | spore carriers |
| `NVDLC02SlideShow` | Endgame | 13 | slides |

The remaining two HH interiors are utility cells (`NVDLC02TestNPCs` 0x0100B279, 69 refs;
`NVDLC02VendorChestCell` 0x0100DDA8, 5 refs).

Cave cells carry `XCIM` image spaces (e.g. `NVDLC02CaveImageSpace 0x01009D43`), `LTMP`
lighting templates (vanilla or `0x001403A4`), `XCMO` music, `XCAS` acoustic spaces and
`XCWT` water. (The `NVDLC02CaveInt` / `NVDLC02CanyonInterior` WTHRs are present in the
data but are not referenced by the cave cells I decoded; their consumer needs a sweep.)
[O: `esm decode 0x01008A3F`, 0x0100BB93, 0x01008E1C]

### 1.4 BSA contents

`HonestHearts - Main.bsa`: **6,755 files, 393.2 MB stored**.

| Kind | files | notes |
|---|---:|---|
| sound | 4,541 | almost all voice (`sound\voice\honesthearts.esm\…`) |
| meshes | 1,132 | |
| textures | 1,081 | |
| lodsettings | 1 | `nvdlc02zioncanyon.dlodsettings` |
| **tree meshes** | **255 (20.5 MB)** | 114 full NIFs + 113 `_lod.nif` + textures |
| object LOD blocks | 34 | level 4, several 2–3.2 MB NIFs |
| terrain LOD NIFs | 370 | level 4/8/16 |
| `.spt` SpeedTree files | **0** | Zion's trees are static NIFs |

Tree NIFs average **123 KB** full and **21.9 KB** LOD; the median full tree is **3,180
triangles** (3 render shapes, one `NiAlphaProperty` at threshold 64). The
largest are the red cedars at 6.3k triangles. [O: `nif scene` over the BSA; `nif decode` of
`vdlc02treezva1.nif`]

The Sounds BSA (14.3 MB) holds the DLC's non-voice audio; voice is in the Main BSA.

### 1.5 Quests, creatures, weapons, scripts, factions

**Quests (55).** Main: `NVDLC02MQ00` Happy Trails Expedition (0x01008891),
`MQ01` Arrival at Zion (0x01008893), `MQ02` Supply Train (0x01008892), `MQ03` The Grand
Staircase (0x01008894), `MQ04` Crush the White Legs (0x01008A36), `MQ05` Flight from Zion
(0x01008A37), `MQ06` Chaos in Zion (0x0100AE9C), `MQ07` Departing Paradise (0x01010C25).
Side: `MS01` Rite of Passage (0x010094C3), `MS02` Bighorners of the Eastern Virgin
(0x0100A3B9), `MS03` Civilized Man's Burden (0x01010C83), `MS04` A Family Affair
(0x01010C82). The rest are dialogue, follower, encounter, timer, radio and ending quests.
[O: inventory]

**Creatures (96 CREA, 33 LVLC).** New Zion tiers: Green Gecko (4 tiers;
`NVDLC02CrGreenGecko` 0x0100D663, Giant Green Gecko 0x0100DD6C), Cazador
(young/medium/**Giant**), Yao Guai (small/medium/**Giant**; `NVDLC02CrYaoGuai`
0x0100A3E1, Giant 0x0100DD6E), Spore Carrier/Spore Plant tiers, Zion Mantis,
Bighorner (calf/medium/bull/Mother), White Leg Mongrels, plus the unique
**Ghost of She** (0x010094BA / dupe 0x01010B60) and its cub. The three cazador
records reuse the vanilla skeleton:

| EditorID | FormID | model | scale |
|---|---|---|---:|
| `NVDLC02CrTier3CazadorSmall` | 0x01009F58 | `creatures\NVCazadores\Skeleton.nif` | 0.5 |
| `NVDLC02CrTier4CazadorMed` | 0x01009F5C | same | 1.0 |
| `NVDLC02CrTier5CazadorLarge` | 0x0100DD6F | same | **1.6** |

**Weapons / armour (38 WEAP, 23 ARMO, 4 AMMO).** `.45 Auto Pistol` (0x01008E1A),
`.45 Auto SMG` (0x0100996C), `A Light Shining in Darkness` (0x01009DBE/0x010108C7),
`War Club` (5 levels, 0x0100F1D8–0x0100F1E1), `Tomahawk` (0x0100BCB6), `Fire Bomb`
(0x0100BCB4), `Yao Guai Gauntlet` / `She's Embrace` (0x0100BCB7/0x0100BCB8),
`Compliance Regulator` (0x0100C626), `Survivalist's Rifle` (0x0100DD79),
`Salt-Upon-Wounds' Power Fist` (0x0100A38D), plus poisoned variants of the base melee
weapons. Armour: Gecko-Backed Leather/Metal (normal and reinforced), Desert Ranger Combat
Armor/Helmet (0x01010C71/0x0101124D), Joshua Graham's outfit/headwrap, Daniel's outfit/hat,
Sorrows and White Legs outfits, Dead Horses Stalker armour, Park Ranger Hat,
Salt-Upon-Wounds' helmet. Ammunition: `.45 Auto`, Hollow Point, +P, Super (Hand Load).
[O: inventory/decode]

**Scripts (239 SCPT, 779 units).** `fnvtool script stubs` over `FalloutNV.esm +
HonestHearts.esm`: **0 stubs**, 4 no-op stubs (`PurgeCellBuffers`, `SetRumble`,
`SetSceneIsComplex`, `PreloadMagicEffect`), **1 unhandled function**:
`GetIsObjectType` (`0x11B1`, 0 calls, 1 condition use). `fnvtool ext scan`: **0 units with
extender use, 0 extender syntax**. `script sweep` over the whole base+HH load order ran
7,541 info units, 502 package units, 794 stage units and 196 terminal units with no
HH-specific script error beyond the sweep's expected “no calling reference” artifacts.
The DLC introduces **no new script functions**: its 239 scripts use base-game opcodes and
zero NVSE functions/syntax; the only unhandled opcode is the condition-only
`GetIsObjectType`. [O]

**Factions (36).** `NVDLC02SorrowsFaction` 0x0100A925 (Ally of Dead Horses),
`NVDLC02DeadHorseFaction` 0x0100A926 (Enemy of White Legs),
`NVDLC02WhiteLegsFaction` 0x0100A4A2 (Ally of White Leg Mongrels),
`NVDLC02WhiteLegsAggressiveFaction` 0x0100A4A3 (Enemy of the DLC player faction),
`NVDLC02PlayerFaction` 0x0100B42E. `NVDLC02MQ00` **stage 10** adds the player to
`NVDLC02PlayerFaction` (`0x00000014.addtofaction 0x0100B42E 1`). The camp scripts call
`SetEnemy` in both directions and toggle `SetEssential` / `SetGhost` on Joshua and Daniel.
[O: `esm decode`, `script decompile 0x01008A32`, all-HH script dump]

**Weather (9 WTHR, 4 CLMT, 9 REGN).**

| EditorID | FormID | class | precipitation model |
|---|---|---|---|
| `NVDLC02ZionValleyWeather` | 0x0100EEB0 | Cloudy | **none** |
| `NVDLC02ZVRainWeather` | 0x01010C78 | **Rainy** | **none** |
| `NVDLC02TheNarrowsWeather` | 0x0100F329 | Cloudy | none |
| `NVDLC02TheNarrowsRainWeather` | 0x0100EDE8 | **Rainy** | none |
| `NVDLC02ThreeMarysWeather` | 0x0100E719 | Cloudy | none |
| `NVDLC02EasternVirginWeather` | 0x0100E718 | Cloudy | none |
| `NVDLC02CanyonInterior` | 0x01008895 | Pleasant | none |
| `NVDLC02CaveInt` | 0x0100C667 | Pleasant | none |
| `NVDLC02Weather` | 0x01009908 | Pleasant | none |

`NVDLC02ZionValleyClimate` (0x0100EEB1) and `NVDLC02ZionValleyRegion` (0x010110C0) both
list **95% ZionValley / 5% ZVRain**. Climate volatility is **175/255** (≈69% chance of an
hourly re-roll), so rain is a real possibility during a session. The rain weathers have
`precipitation_begin_fade_in 52`, `end_fade_out 128`, lightning frequency 138 and one
`SNAM` Thunder sound (0x0100EDDF). [O: `esm decode`]

---

## 2. What is new behaviourally, and whether the engine has it

| Behaviour | What the DLC does | Engine support | Verdict |
|---|---|---|---|
| **Zion rain / storms** | Script-driven: `NVDLC02RainQuest` (0x0100EDE7) runs `NVDLC02rainscript` (0x0100EDE5), which enables/disables rain ambient sound `0x010101B3` and moves four rain ACTI emitters (`0x0100EDE2/E3/E4/EDDE`) to the player, based on `IsRaining`, `GetAngle X`, `GetPos Z` (>4878), `IsInInterior` | Region weather, climate volatility, thunder/lightning and precipitation-from-`MODL` all exist (`crates/fnv-world/src/sky.rs:333-395`, `engine/nvforever/src/weather_fx.rs:150-221`); `IsRaining` exists (`crates/fnv-game/src/weather.rs:121-128`). **No `MODL` in the DLC**, so engine precipitation is correctly absent. Script-enabled persistent refs exist (`engine/nvf-play/src/script_draw.rs`) | **Partly** — see gap 2 |
| **Survival-cave maps** | 65 map-marker references (the named cave/den ones include Stone Bones, Morning Glory, White Bird, Half Mouse, Crossroad, Glass Chime, Angel, Ghost Den) + two map items (`NVDLC02ZionMap` 0x0100AE9F, `NVDLC02GrandStaircaseMap` 0x0100D696); caves are ordinary interior cells with image space, lighting template, music, acoustic space | Interiors, map markers, `ShowMap`/`AddNote`, world map (ICON/MNAM) and a local-map outline all exist (`engine/nvf-play/src/pipboy/data/read.rs:128-154`, `pipboy/data.rs:2848+`) | **Yes**, with a local-map caveat (gap 4) |
| **Dead Horses / Sorrows / White Legs factions** | FACT relations (Sorrows ally Dead Horses; Dead Horses enemy White Legs; White LegsAggressive enemy PlayerFaction); scripts call `SetEnemy`, `SetAlly`, `AddToFaction`, `SetEssential`, `SetGhost`; player joins the DLC player faction at MQ00 stage 10 | Faction relations, group reactions, `SetEnemy`/`GetFactionRelation`, `AddToFaction`, `SetEssential`/`SetGhost` are implemented (`crates/fnv-game/src/functions/actor.rs:921-1100`) | **Yes** — test the enum/flag direction |
| **Cazador swarms** | 3 cazador tiers (scale 0.5/1.0/1.6) on the vanilla `NVCazadores` skeleton; swarms are produced by the encounter system's spawn markers; poison spells + `CazadorPoison` object effect | Flight and cazador pacing are keyed on `creatures\nvcazadores\skeleton.nif` (`creature_pace.rs:78-95`), and the HH cazadors use exactly that path; poison effects and creature reach are implemented | **Flight yes; spawns yes, reroll no** (gap 3) |
| **Sorrows camp scripting** | 367 PACK: sandbox, eat, sleep, patrol, travel, use-weapon, dialogue; shaman/Joshua/Daniel scripture scenes; `AddScriptPackage`/`SetRestrained`/`StartConversation`/`SayTo` | Package types are all vanilla types (`fnvtool ai survey`), `ai day` chooses sensible packages for `NVDLC02SorrowsShamanREF`, `FollowsChalkRef`, `WakingCloudRef`; package execution, restrained dialogue and scripted packages exist | **Yes**, with a sandbox/furniture caveat |
| **Random encounters / events** | `NVDLC02Enc` (0x01009B5A) and `NVDLC02Eve` (0x0100E862) pick a numbered encounter, `ResurrectActor` a batch of spawn markers in `NVDLC02ZionEncInt` (0x0100A3BA), then `MoveTo` them to linked markers | `ResurrectActor` exists but treats a living actor as “only healed” (`resurrect.rs:81,96-116`); `MoveTo` into a loaded cell creates a resident (`residents.rs:1692-1731`) but `present` requires enabled (`game.rs:5139-5141`) | **Spawns, but no leveled reroll** (gap 3) |
| **New weapons/armour on vanilla lists** | MQ00 start-game script performs 118 `AddFormToFormList` calls (122 in all HH scripts), adding HH weapons/armour/chems to perk, challenge, repair and vendor lists | Runtime form lists are merged by `list_members` (`crates/fnv-game/src/functions/refs.rs:576-626`), so `IsInList`/Grunt work; but some consumers read the static `data.form_lists` only (`challenges.rs:143`, `fnv-combat/src/data.rs:827`) | **Mostly** — gap 5 |

### 2.1 What the start-game script actually does (verified headless)

`fnvtool script run` with a `wait_frames: 300` action and quest reads gives:

```
NVDLC02MQ00   running true  stage 0  bFormListsUpdated 1.0
NVDLC02RainQuest running true stage 0
NVDLC02Enc    running false
NVDLC02Eve    running false
final.unhandled {}   final.stubbed {}
```

`MQ00` waits five seconds **after the player leaves Doc Mitchell's cell** and then sets
stage 10 (player faction, “Honest Hearts Loaded” messages, radio quest). This is why the
headless start at Doc Mitchell's shows stage 0. [O: `script run`; script 0x01008A32]

### 2.2 Rain and storms

The DLC does not use the engine's precipitation system, because none of its weathers name
a `MODL` model. Instead `NVDLC02rainscript` (0x0100EDE5) runs every frame under
`NVDLC02RainQuest` (0x0100EDE7, start-game enabled) and:

* enables the rain ambient sound `0x010101B3`;
* moves `playerrain2` / `playerrain3` (0x0100EDE2/0x0100EDE3 or the `up` pair
  0x0100EDE4/0x0100EDDE, chosen by the player's X angle) to the player with a Z offset
  from the global `NVDLC02zRain` (0x01010B52);
* suppresses the models when the player is indoors or below Z 4878 (the script's water-level
  cutoff), and after a 3 s / 6 s timer;
* swaps between the "down" and "up" emitters when the player's pitch crosses 40–50°.

The engine has every function this needs: `IsRaining` (`crates/fnv-game/src/weather.rs:121`),
`IsInInterior`, `GetPos`/`GetAngle`, `Enable`/`Disable`, `MoveTo` and script-enabled
references (`engine/nvf-play/src/script_draw.rs`). The failure mode is the dormant-ref
index (gap 2), not the VM. The engine's own lightning/thunder path still works from the
WTHR (`weather_fx.rs:204-221`), so a rainy Zion should still flash and rumble even if the
rain mesh is missing.

### 2.3 Survival caves and maps

The "survival caves" are ordinary interior cells: Stone Bones Cave (0x01008A3F), Fallen
Rock Cave (0x01008EA5), Sweet Flower Cave, Crossroad Cavern, Half Mouse Cave, Glass Chime
Cave, Three Marys' Caverns, Angel Cave, White Bird's Cave, Morning Glory Cave, Two Skies
Cave and Cueva Guarache. They carry interior lighting (`XCLL`/`LTMP`), an image space
(`XCIM`, e.g. `NVDLC02CaveImageSpace 0x01009D43`), music (`XCMO`) and an acoustic space
(`XCAS`); the engine merges all of those (`crates/fnv-world/src/lighting.rs`). The map
items are `NVDLC02ZionMap` (0x0100AE9F) and `NVDLC02GrandStaircaseMap` (0x0100D696); the
cave entrances have map markers (65 marker refs in the worldspace). `ShowMap`, `AddNote`,
marker discovery and the world map's ICON/MNAM path exist. The caveat is the local map:
the engine draws its own outline rather than an authored picture (gap 4).

### 2.4 Dead Horses / Sorrows / White Legs interplay

The three tribal factions are `NVDLC02SorrowsFaction` (0x0100A925),
`NVDLC02DeadHorseFaction` (0x0100A926) and `NVDLC02WhiteLegsFaction`/`…AggressiveFaction`
(0x0100A4A2/0x0100A4A3). Their `XNAM` relations make Sorrows and Dead Horses allies, Dead
Horses and White Legs enemies, and White LegsAggressive an enemy of the DLC player faction
(0x0100B42E). `NVDLC02MQ00` stage 10 adds the player to the player faction; the camp
scripts then call `SetEnemy` on combat start (e.g. `NVDLC02SorrowSCRIPT` 0x0100AE9E,
`NVDLC02DeadHorseSCRIPT` 0x0100AE98), and the quest/camp scripts toggle
`SetEssential`/`SetGhost` on named NPCs. The engine implements all of these
(`functions/actor.rs:921-1100`); the only open question is the `GetFactionRelation`
ordinal used in Daniel's script (watch list).

### 2.5 Cazador swarms

The three cazador CREAs all use `creatures\NVCazadores\Skeleton.nif` and the vanilla
`NVCazadores.nif` model list, at scales 0.5 / 1.0 / 1.6. The engine's cazador flight,
pace share and turn rate are keyed on that skeleton path (`creature_pace.rs:78-95`), so
the giant behaves as a scaled cazador rather than a walking creature. Poison comes from
the DLC's Green Gecko / Cazador poison effects, which the hit-effect system supports. The
swarm *behaviour* is the encounter system (gap 3): the actors are initially-disabled
spawn markers, enabled after a `MoveTo`; the open issue is only that the leveled pick is
not re-rolled. Individual cazador combat (sting, flight, poison) is covered by the
existing vanilla cazador work.

### 2.6 Sorrows camp scripting

The camps use standard package types, not new ones: `Sandbox` (775 in the load order),
`Travel` (1,348), `Patrol` (573), `Sleep` (406), `Eat` (347), `Use Weapon` (142) and
`Dialogue` (372). `fnvtool ai day` for `NVDLC02SorrowsShamanREF` gives a coherent day
(sleep 0–6, eat 6–7, sandbox 7–12, eat 12–13, sandbox 13–18, eat 18–19, sandbox 19–22,
sleep 22–24); `FollowsChalkRef` and `WakingCloudRef` choose their force-greet packages.
The scene scripts use `AddScriptPackage`, `RemoveScriptPackage`, `SetRestrained`,
`StartConversation`, `SayTo` and `PlayIdle`, all implemented. The remaining risk is
furniture/sandbox placement in the camp's tight navmesh (watch the `ai … stuck` lines),
not a missing system.

---

## 3. Performance angle: Zion versus Goodsprings

### 3.1 Baseline (measured elsewhere)

Goodsprings, 1280×800, M2 Pro, Metal: **20.84 ms/frame**. Loading line [O: exp-culling §1]:

```
cells 25, refs drawn 1948, shapes 3590, models 532, terrain layers 575,
LOD chunks 45, blocks 141, trees 1731, lights 8, grass 20538 plants (13006 in range, 6 types)
```

Goodsprings' trees are 1,731 `TREE`/SpeedTree references, ~2,000 leaf cards each, two
mesh entities per tree, with leaf-card trimming, 8 heading-sorted draw orders and a
3,000-unit shadow cutoff. [O: `tree.rs`; exp-trees.md §1.4]

### 3.2 Zion loaded-ring census

Computed from `fnvtool world refs` by binning every reference into its grid cell
(persistent refs by position) and summing the per-model triangle counts from
`nif scene`; unknown vanilla tree meshes are assigned measured values or the median.

| View centre | refs | shape instances (est.) | tree-ish refs | of which TREE | est. tree triangles |
|---|---:|---:|---:|---:|---:|
| `NVDLC02TheNarrows` (1,7) | 1,624 | 2,731 | 483 | 119 | 0.83M |
| `NVDLC02DeadHorsesCamp` (6,−8) | 1,114 | 1,846 | 231 | 0 | 0.44M |
| map centre (0,0) | 2,413 | 3,916 | 405 | 8 | 1.21M |
| `NVDLC02ThreeMarysPool` (−7,−10) | 726 | 1,113 | 92 | 0 | 0.20M |

Whole Zion: **3,012 tree-ish references** (2,488 STAT, 224 TREE — all 224 are the vanilla
`WastelandShrub01`) and **≈7.45M tree triangles** spread over 322 populated cells. The
loaded 25-cell ring sees only a small slice of that. [O/I]

Terrain: sampled 45 named cells average **21 LAND layers per cell** (5.25 per quadrant),
so a 25-cell ring implies **≈525 blended terrain draws**, essentially the same as
Goodsprings' 575. Zion's landscape is steeper (4.5k–10.4k height range) but uses the same
17×17 quadrant mesh, so triangle count per cell is identical. [O/I]

Grass: in the 45 sampled named cells, Zion has only **three reachable grass types** from its landscape textures —
`NVSeaGrass01` (GRAS 0x00103FFB, density 100), `GrassWastelandGreen01`
(0x0016ACC9, density 25) and `NVDLC02GrassWastelandGreen02` (0x0100CDAC, density 35).
The four new ground textures (`LGroundGravel/Rocky/Muddy`, `LUnderwaterSand`) have **no
GNAM**; of the new textures only `ScrubBarrenWastes02GrassMix` (0x0100CD37) and
`NVDLC02LWaterMossNV02Grass` (0x0100F455) grow grass, and the vanilla
`ScrubBarrenWastes02GrassGreen` (0x001695B7) is the third path. In the 45 sampled cells those
grass-bearing layers are **2.8% of painted layer vertices**. The engine's default
`iMaxGrassTypesPerTexure = 2` (`crates/fnv-world/src/grass.rs:145`) applies. Expected
**hundreds to low thousands of plants**, not Goodsprings' 20,538; grass will be a minor
cost, but Zion will look *sparser* than the original if the original's texture painting
is denser than the sampled cells suggest. [O/I]

### 3.3 Prediction

| View | Predicted frame time, 1280×800 M2 Pro | Why |
|---|---:|---|
| The Narrows / Dead Horses Camp | **12–16 ms** | fewer refs/shapes/tree triangles than Goodsprings; same terrain layer count; sparse grass |
| Map centre / canyon floor | **15–19 ms** | 3.9k shape instances, 1.2M tree triangles; still below Goodsprings' 1,731 card-heavy trees |
| Canyon rim looking down the valley | **17–21 ms** | no outdoor occlusion, all 25 cells' foliage in frustum, plus level-4 object LOD blocks (some 2–3.2 MB, 13k tris each); terrain fill dominates |
| Same rim with `--sun-shadows` + Performance | **20–26 ms** | see below: Zion's STAT trees never get the 3,000-unit shadow cutoff |
| `--radius 3` (7×7 cells) anywhere | **≈1.7–2× the above; 25–35 ms** | STAT trees have no distance LOD, so cost scales with loaded cells |

These are arithmetic estimates, not measurements [I]. The important inversion: **Zion's
"dense foliage" is fewer, larger trees, not Goodsprings' thousands of card-heavy speedtree
shrubs.** The frame cost is dominated by terrain layers/fill and the object LOD blocks, not
by tree count.

### 3.4 The real foliage risks

1. **STAT trees have no tree-specific LOD, distance rule or leaf-card optimization.**
   - `treelod.rs:114` only accepts `TREE` + `is_speedtree()`; the DLC has 0 `TREE`
     records. All 2,488 Zion tree STATs are full meshes until their cell unloads.
   - `draw_distance.rs:15` explicitly excludes “trees”; the slider query
     (`draw_distance.rs:185-187`) only visits `NifMaterial`, and STAT trees use
     `NifMaterial`, so the object-distance slider *does* apply to them — but a single
     distance test per shape, not a tree LOD.
   - `tree.rs`'s leaf-card trimming, 8 heading draw orders and `TreePart` markers are only
     applied to `TREE`/SpeedTree parts (`tree.rs:470-487`, 553-582). Zion's NIF leaf
     shapes are ordinary alpha-tested static shapes.
2. **Performance shadows exempt only `TreePart`.** `shadow_rate.rs:141-170` queries
   `With<TreePart>`; STAT trees are not `TreePart`, so they keep casting in every cascade
   even beyond 3,000 units. With sun shadows on, Zion's foliage is *more* expensive per
   tree than Goodsprings'. Default sun shadows are off, so this is conditional.
3. **Water reflection doubles the scene** when the Virgin River is on screen
   (`reflection.rs:3-16`); at the river, expect the upper end of the ranges.
4. **First-approach hitch.** 114 unique tree models (20.5 MB) + 34 object LOD blocks
   (up to 3.2 MB each) + 370 terrain LOD NIFs are prepared on workers, but the first
   approach to a new 4-cell LOD block can still show the tail of a model prepare. The
   generated-LOD baker also bakes 16×16 cells around the camera (`lodgen_radius 4`).
   This is a one-time cost, not the steady-state frame time. [I]

---

## 4. Top 5 likely gaps

Ordered by how much of the DLC they affect, not by how easy they are to see in the first
minute. Gap 1 is the one that matters for "Zion is the whole point".

### Gap 1 — Zion's foliage is STAT-built, so no tree LOD, leaf-card or shadow rule applies

**Evidence.** `fnvtool esm stats` reports **`TREE 0`** for HonestHearts.esm. `treelod.rs:114`
selects only `b.sig == b"TREE" && b.is_speedtree()`; `world.rs:1206-1216` only takes the
SpeedTree path for `base.is_speedtree()`. Zion's **2,488 tree STATs** (plus 173 creosote
and other plant STATs) therefore:

* get no billboard fallback inside loaded cells (`treelod.rs:186-261` is cells *outside*
  the ring only);
* get no 8-heading leaf-card ordering or alpha-area trimming (`tree.rs:470-487`) — their
  NIF leaf shapes are ordinary alpha-tested static shapes;
* get no `shadow_rate::TreePart`, so Performance-mode shadows do not drop them beyond
  3,000 units (`shadow_rate.rs:141-170`).

This is **not** a parity bug — the original also draws full STAT trees in loaded cells —
but it is the main scaling hole: `--radius 3`, a raised draw distance, or sun shadows
scales linearly where Goodsprings' 1,731 SpeedTrees would have been billboarded or
shadow-culled. The 113 `_lod.nif` tree files are LOD-generation inputs, not runtime swaps;
the engine draws the shipped level-4 object LOD blocks instead. At the default 5×5 ring
the cost is lower than Goodsprings (see §3), so this gap is about headroom and
cell-edge popping, not a 30 fps cliff today. [O code/data; I frame impact]

**Severity:** medium-high for Zion specifically (the DLC's defining visual).
**Confidence:** [O] code/data, [I] frame impact.

### Gap 2 — Scripted rain is anchored to the authored grid, and starts late

**Evidence.** The DLC rain weathers have no `MODL`; `weather_fx.rs:150-165` therefore
shows no engine precipitation. The visible rain is four ACTI particle emitters
(0x0100EDE2/E3/E4/EDDE, models `meshes\nvdlc02\sky\nvdlc02rain*.nif`) enabled and
`MoveTo`-ed to the player by `NVDLC02rainscript` (0x0100EDE5). Their authored positions are
all in grid (1,7) around The Narrows. `script_draw` builds its dormant list per render
cell from `sim.refs.by_cell` (`engine/nvf-play/src/script_draw.rs:143-155`) and only
iterates the loaded cells' lists (`script_draw.rs:224-247`). `MoveTo` changes
`s.cell`/`s.pos` in the simulation but not the static `refs.by_cell` index
(`crates/fnv-game/src/functions/refs.rs:212-260`). So when the player is at Dead Horses
Camp / Three Marys, the rain refs are still dormant only in the (1,7) cell's list; if that
cell is outside the ring they are never spawned. [I]

Second-order: `IsRaining` is only true when the sky reports the rainy weather **fully faded
in** (`crates/fnv-game/src/weather.rs:58-63,121-128`), i.e. after the weather's transition
(`Trans Delta` 255, the engine's ~30 s scale); the rain script therefore starts about half
a minute after the rain weather begins. Rain ambient sound 0x010101B3 is enabled in the
same script and may work while the models do not.

**Severity:** medium-high (visual identity of Zion).
**Confidence:** [I] strong; one screenshot at two cells settles it.

### Gap 3 — Encounter spawns work, but the leveled pick is never re-rolled

**Evidence.** `NVDLC02EncListScript` (0x01009B83) / `NVDLC02EveListScript` (0x0100E865)
pick an encounter and, from `NVDLC02ZionEncInt` (0x0100A3BA), `ResurrectActor` and
`MoveTo` the batch of markers. The **code-holder** scripts (`NVDLC02EncCodeHolderScript`
0x01009B81 and `NVDLC02EveCodeHolderScript` 0x0100E864) then `Enable` the moved markers
0.3 s apart, so the actors do become present and are drawn. That part is fine.

What is not fine: the markers are **living but initially disabled**. `fnv-game`'s
`ResurrectActor` computes `let regenerated = self.is_dead(r)` and for a living actor does
**only** the heal path (`crates/fnv-game/src/resurrect.rs:81,96-116`); `rolls` is not
incremented when `regenerated` is false. The spawn marker's `TPLT` points at an `LVLC`
(cazadors, insects) or `LVLN` (White Legs, Sorrows, Dead Horses); the engine resolves that
pick from `roll_seed(reference, rolls)`. With `rolls` stuck at 0, the same cazador tier or
White Leg variant returns on every visit. The original's owner note says a resurrect
“rerolls any level list”; the engine only rerolls a **dead** actor. [O/I]

**Severity:** medium-low (variety, not absence — cazador swarms still appear).
**Confidence:** [I] strong (code + decompiled scripts), not playtested.

**Fix direction:** treat `ResurrectActor` on an initially-disabled living spawn marker as
“enable + generate again” (increment `rolls` and reset the template pick), or add an
explicit engine spawn-marker path. One capture of the original's reuse would confirm.

### Gap 4 — Cave/local maps are engine outlines, not the game's maps

**Evidence.** The DLC supplies 65 map-marker references and two map items; the engine's world
map reads the worldspace `ICON`/`MNAM` correctly (`pipboy/data/read.rs:128-154`), and Zion's
`wasteland_zion_1024_no_map.dds` is present. But the local map is “NVForever's outline given
as a runtime picture”; NVForever writes **no local map pictures**
(`crates/fnv-game/src/nvse_other.rs:566-567`). Cave interiors use `XCIM`/`LTMP`/`XCMO`/
`XCAS` correctly, but their local maps are generated from the engine's own geometry
sampling, not authored pictures. Expect a blank or coarse local map in Stone Bones Cave,
Fallen Rock Cave, Cueva Guarache, etc., compared with the original's hand-generated local
map. [O/I]

**Severity:** low-medium (navigation/immersion in the survival caves).
**Confidence:** [O] code, [I] appearance.

### Gap 5 — Runtime form-list additions are only partly visible

**Evidence.** `NVDLC02MQ00` (0x01008A32) performs **118 `AddFormToFormList` calls** at
start, adding HH weapons/armour/chems to vanilla lists (`NVAllWeapons`, `PerkCowboyWeapons`,
`Hats`, `NVTravelLightBadArmorList`, `TheProfessionalWeaponsList`, `LaserCommanderWeaponsList`,
`NVLegionChemsList`, `ExplodesGasTrapsOnHit`, …). The VM's `list_members` merges the
runtime additions (`crates/fnv-game/src/functions/refs.rs:576-626`), so `IsInList` works —
this is why the **Grunt** perk (`NVDLC02Grunt` 0x0100F677, condition `IsInList
0x0100F676`) sees the new .45 weapons. But `challenges.rs:143` checks
`self.data.form_lists`, and `fnv-combat/src/data.rs:827` reads the static ammo form lists, so
HH weapons may not count toward challenges or ammo-list consumers. Headless start confirms
`bFormListsUpdated = 1`; that only proves the calls succeeded, not that every consumer
re-reads them. [O/I]

**Severity:** low-medium (achievements/challenges, some weapon-list behaviour).
**Confidence:** [I].

### Watch list (not ranked)

* **The Zion entrance is a persistent REFR (`0x010101B8`) whose destination
  (`0x0100A66E`) is also persistent.** The engine resolves persistent exterior refs to
  their containing grid cell (`crates/fnv-sim/src/refs.rs:347-351`), so the teleport should
  work; but `fnvtool sim doors` does **not** list this pair (its `cross_world` table has no
  Zion entry), so the link is untested by static tooling. Test it explicitly.
* **`GetFactionRelation` enum direction.** Daniel's script uses
  `if getfactionrelation(player) 1 == isessential()`; the engine documents 0 neutral, 1
  enemy, 2 ally, 3 friend (`crates/fnv-game/src/functions/actor.rs:994-1000`). If the
  ordinal differs, Daniel's essential flag toggles at the wrong time.
* **Giant Cazador’s 1.6 scale.** The engine hard-codes a young-cazador reach of 80 at
  scale 0.5 (`npc_combat.rs:310-311`); the giant at 1.6 should reach ~160. Confirm the
  scaled reach and poison area.

## 5. Test plan

All commands use:

```sh
D="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
M="FalloutNV.esm HonestHearts.esm"
```

### A. Static data checks (read-only, safe now)

```sh
./target/release/fnvtool esm stats "$D/HonestHearts.esm"
./target/release/fnvtool esm decode --schema schemas/fnv --formid 0x0100683B "$D/HonestHearts.esm"
./target/release/fnvtool world cells --schema schemas/fnv --world NVDLC02ZionCanyon "$D" $M
./target/release/fnvtool world refs  --schema schemas/fnv --world NVDLC02ZionCanyon "$D" $M
./target/release/fnvtool world land  --schema schemas/fnv --world NVDLC02ZionCanyon --x 1 --y 7 --full "$D" $M
./target/release/fnvtool ai day     --schema schemas/fnv --actor NVDLC02SorrowsShamanREF --actor NVDLC02FollowsChalkRef --actor NVDLC02WakingCloudREF "$D" $M
./target/release/fnvtool script stubs --schema schemas/fnv "$D" $M
```

Expect: Zion = 0x0100683B, 4,096 LAND, 15,414 refs, `TREE 0`; `script stubs` = 0
stubs / 1 unhandled `GetIsObjectType`.

### B. Headless start-game regression (already passes)

Create `hh_actions.json`:

```json
{"format":"fnv.script.actions/1","seed":0,"frame_seconds":0.016666666666666666,
 "title":"HH start-game","given":[],
 "actions":[
  {"op":"wait_frames","frames":300},
  {"op":"get_quest","quest":"NVDLC02MQ00","fields":["running","stage","var.bformlistsupdated"],"label":"MQ00"},
  {"op":"get_quest","quest":"NVDLC02RainQuest","fields":["running","stage"],"label":"RainQuest"},
  {"op":"get_quest","quest":"NVDLC02Enc","fields":["running","stage"],"label":"Enc"},
  {"op":"get_quest","quest":"NVDLC02Eve","fields":["running","stage"],"label":"Eve"}]}
```

```sh
./target/release/fnvtool script run --schema schemas/fnv --actions hh_actions.json "$D" $M
```

Expected: MQ00 running, `bFormListsUpdated = 1`, RainQuest running, Enc/Eve not running,
`final.unhandled {}`, `final.stubbed {}`. This isolates data/VM regressions from rendering.

### C. Zion smoke / first visual

```sh
./engine/target/release/nvforever --data "$D" --world NVDLC02ZionCanyon \
  --cell NVDLC02TheNarrows --hour 12 --play --graphics enhanced --size 1280x800 \
  --screenshot zion_narrows.png
```

Then repeat at:

| What | Command cell / pos |
|---|---|
| Dead Horses Camp | `--cell NVDLC02DeadHorsesCamp` |
| Three Marys | `--cell NVDLC02ThreeMarysPool` |
| Canyon rim | `--cell NVDLC02SecCFOverlook` or `--pos` near a named overlook |
| Sorrows Camp marker | `--cell NVDLC02TheNarrows --pos 6819,31133,5223` |
| Stone Bones Cave | `--cell NVDLC02Survivalist01` |
| Cueva Guarache | `--cell NVDLC02ZionSporeCave` |

Log lines to capture (grep them):

```
world: cells ..., refs drawn ..., shapes ..., trees ..., lights ..., grass ... plants
speedtree ...
terrain: the first 6 texture layers ... folded ...
LOD chunks ..., blocks ...
```

Compare the `shapes` / `trees` / `speedtree` counts with the census in §3.2. If `trees`
is only ~100–500 while `shapes` is ~2–4k, the tree LOD hole is confirmed as expected.

### D. Rain test (gap 2)

```sh
# The Narrows, forced rain, 60 s (weather transition is ~30 s); press F12 at ~40 s
./engine/target/release/nvforever --data "$D" --world NVDLC02ZionCanyon \
  --cell NVDLC02TheNarrows --weather NVDLC02ZVRainWeather --hour 12 --play \
  --graphics enhanced --size 1280x800 --run-seconds 60

# Same weather, away from the authored rain grid
./engine/target/release/nvforever --data "$D" --world NVDLC02ZionCanyon \
  --cell NVDLC02DeadHorsesCamp --weather NVDLC02ZVRainWeather --hour 12 --play \
  --graphics enhanced --size 1280x800 --run-seconds 60
```

Check:

* before 30 s: no rain (IsRaining not stable yet);
* after 30 s at The Narrows: no `weather fx: precipitation ... on` line (the weather has no
  `MODL`), but `reference 0x0100EDE2 drawn (enabled at run time)` / `0x0100EDE3` /
  `0x0100EDDE` in the log, and visible rain in the screenshot;
* at Dead Horses Camp: the same `drawn` lines should appear if the grid-index issue is
  fixed; **their absence is the gap**.

### E. Encounter / cazador swarm test (gap 3)

```sh
./engine/target/release/nvforever --data "$D" --world NVDLC02ZionCanyon \
  --cell NVDLC02TheNarrows --hour 12 --play --graphics enhanced \
  --run-seconds 180 --auto-walk 120 --screenshot zion_encounter.png
```

Walk north/south through the Narrows and Pine Creek; the encounter master starts when the
player is outdoors, in `NVDLC02ZionCanyon`, outside the map regions, and MQ04/MQ05 are not
running (`NVDLC02EncMasterScript`). Grep:

```
resurrect: ... alive again ...
ai [hh:mm] ...: put at (...) by a script (MoveTo): a resident from there
ai [hh:mm] ...: created by a script (PlaceAtMe) ...
```

If the `resurrect:` line says **“healed, alive already”** (the living-actor path) and no
`ai … resident from there` follows, the spawn marker was moved but stayed disabled. If the
markers are enabled and drawn but the **same** cazador/White Leg variant appears on every
visit, gap 3 (no re-roll) is confirmed: run the same encounter loop twice and compare the
`resurrect:` rolls / actor names. A quick visual: cazador swarms should be the signature
encounter; if they are missing entirely, look for a stuck `present`/`Enable`.

### F. Faction / camp test

1. Leave Doc Mitchell's house, wait 5 s; `NVDLC02MQ00` should reach stage 10. In the
   console: `player.GetInFaction NVDLC02PlayerFaction` → 1.
2. At Sorrows Camp, attack a Sorrows NPC. Expected: Sorrows/Dead Horses ally reaction,
   White Legs still hostile; `GetFactionRelation` values and `ai … combat` lines.
3. At Dead Horses Camp, check package activity for `NVDLC02SorrowsShamanREF` /
   Joshua/Daniel: `ai day` should match the observed day; look for `ai … unreachable`
   or “stuck” lines at camp furniture.
4. Kill Joshua or Daniel; `NVDLC02DeathTracker` should start MQ06. Check
   `NVDLC02MQ06` running and `setstage`.

### G. Foliage / performance measurement

Run the same camera at `--size 1280x800` and `--size 2560x1440`, with and without
`--sun-shadows`, and with `--radius 2` / `--radius 3`. Use the built-in profile overlay
(`profile` lines) or `--screenshot` + frame timing. Compare:

* `shapes` / `trees` / `speedtree` counts;
* tree shadows on/off in Performance mode (STAT trees should not lose their shadows at
  3,000 units — gap 1);
* water on screen at the Virgin River (reflection doubles the scene).

### H. Cave/local-map test

Enter `NVDLC02Survivalist01` (Stone Bones Cave) and `NVDLC02EasternVirginSurvivalistCave`
(Fallen Rock Cave); open the Pip-Boy DATA page and the Local Map. Expect the cave outline
and door icons; if the map is blank or shows the wrong cell, gap 4. Check the log for
`rooms`, `occlusion`, and the cell's image space/lighting template lines.

### I. Form-list / challenge test

With the Grunt perk (0x0100F677) and a .45 Auto Pistol (0x01008E1A), confirm the perk's
+25% damage applies (it uses `IsInList 0x0100F676`). That proves the runtime-list merge
path. Then find a **non-scripted** challenge or a repair/ammo consumer that names
`NVAllWeapons` (0x00162313) or an ammo form list, and see whether .45 kills/repairs count.
If the perk works but those consumers do not, gap 5 is confirmed.

---

## 6. What was verified, and what was not

**Verified with `fnvtool` (read-only):**

* All HonestHearts record counts, Zion worldspace/cell/ref/land census, BSA file
  inventory and NIF triangle counts.
* 55 quests, 239 scripts / 779 units, 0 NVSE, 1 unhandled function, 0 stubs.
* The MQ00 start-game integration path and `RainQuest` start, headless (`script run`).
* The weather/climate/region data and the absence of `MODL` in all HH rain weathers.
* The cazador/spawn-marker data and the persistent entrance door’s XTEL.
* `ai day` for the shaman and the two HH companions: packages are authored and selected.

**Not verified (requires a launch/capture, outside this audit's rules):**

* Whether the original `ResurrectActor` regenerates an initially-disabled living spawn
  marker (gap 3).
* Whether the rain emitters actually fail outside grid (1,7) (gap 2); the code says they
  should.
* Actual frame times in Zion; the §3 numbers are arithmetic from counts, not captures.
* Whether the local map in caves is acceptable or blank (gap 4).
* Whether challenge/ammo consumers see runtime form-list additions (gap 5).

---

## Appendix — FormIDs and EditorIDs cited

| Thing | FormID / EditorID |
|---|---|
| Zion worldspace | 0x0100683B `NVDLC02ZionCanyon` |
| Zion persistent cell | 0x01008882 |
| The Narrows / Sorrows Camp | 0x01007802 `NVDLC02TheNarrows`; marker 0x01008889 |
| Dead Horses Camp | 0x0100736E `NVDLC02DeadHorsesCamp`; marker 0x01008886 |
| Three Marys Pool | 0x0100688A `NVDLC02ThreeMarysPool` |
| Stone Bones Cave | 0x01008A3F `NVDLC02Survivalist01` |
| Fallen Rock Cave | 0x01008EA5 `NVDLC02EasternVirginSurvivalistCave` |
| Cueva Guarache | 0x0100BF1C `NVDLC02ZionSporeCave` |
| Zion Encounters Cell | 0x0100A3BA `NVDLC02ZionEncInt` |
| Encounter quest / script | 0x01009B5A `NVDLC02Enc`; script 0x01009B82 |
| Events quest / script | 0x0100E862 `NVDLC02Eve`; script 0x0100E863 |
| Rain quest / script | 0x0100EDE7 `NVDLC02RainQuest`; script 0x0100EDE5 |
| Rain emitters | 0x0100EDE2/E3/E4/EDDE; sound 0x010101B3 |
| MQ00 | 0x01008891 `NVDLC02MQ00`; script 0x01008A32 |
| MQ06 | 0x0100AE9C `NVDLC02MQ06` |
| MS03 Civilized Man’s Burden | 0x01010C83 |
| Player faction | 0x0100B42E `NVDLC02PlayerFaction` |
| Sorrows / Dead Horses / White Legs | 0x0100A925 / 0x0100A926 / 0x0100A4A2 / 0x0100A4A3 |
| Zion Valley weather / climate / region | 0x0100EEB0 / 0x0100EEB1 / 0x010110C0 |
| Zion rain weather | 0x01010C78 `NVDLC02ZVRainWeather` |
| Interior/canyon WTHR | 0x0100C667 `NVDLC02CaveInt`; 0x01008895 `NVDLC02CanyonInterior` |
| Giant / medium / young Cazador | 0x0100DD6F / 0x01009F5C / 0x01009F58 |
| Ghost of She | 0x010094BA `NVDLC02GhostOfShe` |
| Zion Canyon Map / Grand Staircase Map | 0x0100AE9F / 0x0100D696 |
| Zion entrance door REFR / destination | 0x010101B8 / 0x0100A66E |
| Grunt perk / its form list | 0x0100F677 / 0x0100F676 |
| .45 Auto Pistol / SMG / A Light Shining in Darkness | 0x01008E1A / 0x0100996C / 0x01009DBE |
| Tomahawk / War Club / Fire Bomb | 0x0100BCB6 / 0x0100BCB5 / 0x0100BCB4 |
| Desert Ranger Combat Armor | 0x01010C71 |
