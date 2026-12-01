# DLC audit — Old World Blues

**Repo:** `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf` (read-only)
**Game data:** `/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data`
**Plugin:** `OldWorldBlues.esm` (16,202,800 bytes)
**Date:** 2026-11-16
**Method:** `fnvtool` read-only inspection (`esm stats/inventory/decode`, `world list/cells/refs/heights/check`, `bsa list/check`, `vfs order`, `script units/decompile/coverage/stubs/sweep`, `dialogue lines`, `voice coverage`, `combat survey`, `actor creature-weapons/appearance`, `nav graph`, `quest sweep`, `ai survey`), plus source and docs. **No build and no game launch.**

**FormID convention:** load order `FalloutNV.esm, OldWorldBlues.esm`; OWB is index `01`, so OWB FormIDs read `0x0100xxxx`. The prefix changes with load order. Scripts in older docs sometimes show `0x0300xxxx` (OWB fifth in a six-DLC order); the local FormID is the same.

**Tags:** `[observed]` = data read by fnvtool; `[documented]` = engine/project docs; `[inference]` = my reasoning, not measured.

---

## Verdict

Old World Blues is **data-clean and script-complete** for this engine. The headless suite already walks the main quest, the Think Tank doctors, the Sink, the Sonic Emitter and the X-8/X-13 set-ups. There are **no script stubs** in OWB: every function its scripts call is registered; the only unresolved item is one opcode in one Stealth Suit effect script. The real risk is **rendering and live simulation**, not quest logic:

- 29 of 40 OWB interiors have **no room markers or portals**, so the engine's portal culling has nothing to do there.
- **No OWB interior has an occlusion plane**, so the plane culling has nothing to do either.
- Big MT's exterior is the densest 5×5 window in the game data measured here, with **14,064 units of vertical relief** and a 400,000-unit outdoor far plane.
- The DLC's most exotic live systems (robo-scorpion embedded weapons, the Transportalponder, hologram/voice playback) are exercised headlessly only through stand-ins.

---

## 1. Data inventory

### 1.1 Plugin and archives

`fnvtool esm stats`:

| Metric | Value |
|---|---:|
| Records | 52,684 (52,683 decoded + TES4) |
| Groups | 9,373 |
| Compressed records | 4,205 |
| Deleted records | 1 |
| HEDR record count | 62,056 (matches records + groups − 1) |

The 52,683 decoded records by type (top of the list):

| Type | Count | Type | Count | Type | Count |
|---|---:|---|---:|---|---:|
| REFR | 37,641 | CELL | 4,233 | LAND | 4,105 |
| INFO | 1,620 | DIAL | 865 | STAT | 850 |
| CREA | 346 | NAVM | 346 | SCPT | 278 |
| ACRE | 273 | ACTI | 178 | SOUN | 163 |
| MESG | 150 | NOTE | 125 | ACHR | 115 |
| NPC_ | 100 | CONT | 74 | PGRE | 74 |
| LVLI | 72 | PACK | 72 | MGEF | 65 |
| QUST | 64 | WEAP | 50 | LIGH | 49 |
| SPEL | 48 | IDLE | 48 | TERM | 47 |
| MISC | 44 | DOOR | 41 | LVLC | 40 |
| FLST | 40 | TXST | 34 | ENCH | 33 |
| PERK | 31 | RCPE | 29 | VTYP | 28 |
| MSTT | 27 | IMAD | 27 | FACT | 25 |
| ARMO | 25 | CHAL | 21 | TACT | 20 |
| ARMA | 16 | PROJ | 14 | EXPL | 13 |
| IPCT | 13 | ALCH | 10 | GLOB | 8 |
| REGN | 8 | IMGS | 8 | IPDS | 8 |
| CSTY | 7 | LVLN | 6 | SCOL | 5 |
| BPTD | 5 | LTEX | 4 | IMOD | 4 |
| WRLD | 4 | EFSH | 4 | CLAS | 3 |
| ASPC | 3 | WTHR | 3 | RGDL | 3 |
| PWAT | 2 | KEYM | 2 | IDLM | 2 |
| ALOC | 2 | RACE | 1 | GRAS | 1 |
| AMMO | 1 | CLMT | 1 | NAVI | 1 |
| WATR | 1 | ECZN | 1 | LGTM | 1 |
| MUSC | 1 | MSET | 1 |  |  |

Archives (read-only `fnvtool bsa check`: **ok**):

| Archive | Size | Contents |
|---|---:|---|
| `OldWorldBlues - Main.bsa` | 680.8 MB | 7,681 files |
| `OldWorldBlues - Sounds.bsa` | 67.2 MB | voice/sound |

`OldWorldBlues - Main.bsa` by extension and size: **1,621 NIF (232.6 MB)**, **1,407 DDS (335.1 MB)**, **2,199 OGG (84.8 MB)**, **2,177 LIP (20.3 MB)**, **275 KF (7.5 MB)**, 1 `lodsettings`, 1 `txt`. Top folders: `sound` 4,377 files, `meshes` 1,896, `textures` 1,407. The 118 `*_lod.nif` files are the pre-baked object LOD for Big MT (1,218 files have `lod` somewhere in the path, including LOD textures); the 275 KFs include the hologram, robo-scorpion and cyberdog animation sets.

VFS order (`fnvtool vfs order`) mounts both OWB archives above `Update.bsa`, after the base archives; loose files above all. No startup-check failure.

### 1.2 Worldspaces and cells

`fnvtool world list` (OWB adds or overrides):

| FormID | EditorID | Name | Parent | Cells | Refs | Land cells | Grid |
|---|---|---|---|---|---:|---:|---|
| `0x01000E81` | `NVDLC03BigMT` | Big MT | — | 4,097 | 16,488 | 4,096 | −32..31 × −32..31 |
| `0x0100C6FA` | `NVDLC03Higgs` | Higgs Village | `0x01000E81` | 46 | 750 | 9 | −2..3 × −2..5 |
| `0x000DA726` | `WastelandNV` | Mojave Wasteland | — | — | — | — | overridden (map/water flags) |
| `0x0010BEEA` | `FreesideWorld` | Freeside | `0x000DA726` | — | — | — | overridden (map data) |

The `WastelandNV` override sets `DATA` flag **Needs Water Adjustment**; `FreesideWorld` gets a map-data override. Neither adds content to the base world.

**Big MT exterior shape** (`fnvtool world cells`, `world heights`, `world check`):

- 4,096 grid cells + 1 persistent cell `0x01003040`; 16,125 temporary refs inside grid cells, 355 in the persistent cell and 8 temporary refs outside their cell.
- Mean 4.0 refs/cell; **densest single cell 382 refs at grid (4,−6)**; the densest **5×5 window is 3,994 refs at grid (2,−4)**. For comparison, the densest 5×5 window in the Mojave is 2,688 refs (7,16), Goodsprings (−18,0) 2,231 and Novac (5,−9) 2,011.
- Terrain height ranges **−2,520 to 11,544**, a **14,064-unit** relief; 978 cells have more than 1,000 units of relief inside one cell, and the largest 5×5 relief is **12,680 units**. Goodsprings' 5×5 relief is 4,384 and Novac's 3,384.
- 14,802 STAT, 532 CONT, 306 MISC, 147 MSTT, 69 LIGH, 43 CREA, 30 NPC_, 19 SCOL refs; 41 TREE.
- `world check`: land edges exact (4,032/4,032 east and north); 8 temporary refs sit outside their cell in the data; 30 refs without a base (test/editor leftovers). Nav graph: 29,734 triangles, 15 areas, largest 97.5 % — the exterior is walkable.

**Interior cells:** 40 OWB interiors. Key ones:

| FormID | EditorID | Name | Refs | Lights | Rooms | Portals |
|---|---|---|---:|---:|---:|---:|
| `0x0100D6D4` | `NVDLC03X13RepconHQ03` | X-13 Stealth Testing Lab | 1,962 | 52 | 20 | 34 |
| `0x01000803` | `NVDLC03X8School` | X-8 Institutional Test Facility | 1,670 | 58 | 13 | 16 |
| `0x01003D48` | `NVDLC03X8Tunnel` | X-8 Testing Facility | 1,490 | 68 | 6 | 6 |
| `0x01002E82` | `NVDLC03X42` | X-42 Robo-Warfare Facility | 1,383 | 31 | **0** | **0** |
| `0x0100328C` | `NVDLC03X13` | X-13 Testing Facility | 1,347 | 48 | 10 | 9 |
| `0x010078EB` | `NVDLC03SLSecuritronINT` | Securitron De-Construction Plant | 1,012 | 29 | 4 | 4 |
| `0x010030B5` | `NVDLC03ThinkTank` | Think Tank | 863 | 52 | **0** | **0** |
| `0x01003D4A` | `NVDLC03X8Main` | X-8 Central Facility | 786 | 40 | 9 | 8 |
| `0x010045D0` | `NVDLC03SLSaturniteINT` | Saturnite Alloy Research Facility | 663 | 29 | 2 | 3 |
| `0x0100402F` | `NVDLC03ForbiddenZone` | The Forbidden Zone Dome | 645 | 20 | 1 | 0 |
| `0x010030AF` | `NVDLC03TheSink` | The Sink | 400 | 44 | 6 | 5 |
| `0x0100325F` | `NVDLC03Slideshow` | Old World Blues Narration | 14 | 1 | 0 | 0 |
| `0x0100D9E0` | `NVDLC03AuralStealthSuitNPCCell` | Voice NPC for Stealth Suit Mk II | 6 | 0 | 0 | 0 |

All 40 interior names, in brief: X-8 School/Tunnel/Cave/Main, X-13 and X-13 Stealth Testing Lab, X-42, Think Tank, The Sink, Forbidden Zone, X-17 Weather Station, Saturnite, Z-43 Toxins, Z-9 Nightstalker, Z-14 Cazador, Z-38 Hologram, Y-17 Medical, X-12, Securitron Plant, Signal Hills, X-2 Transmitter, Big MT West/North Tunnels, Cuckoo's Nest, Magnetohydraulics, Little Yangtze Tower, Ulysses' Point, Mysterious Cave, the five Higgs Village houses (`#00`, `#101`–`#104`, `#108`) and a basement, plus the QA/slideshow/voice cells.

**The key culling fact:** of 40 OWB interiors, **11 have room markers, 10 have portals, 29 have neither**, and **0 have occlusion planes**.

### 1.3 Quests (64 QUST)

Main chain:

| FormID | EditorID | Name |
|---|---|---|
| `0x01002FCA` | `NVDLC03MQ00` | Midnight Science-Fiction Feature! |
| `0x01002FCB` | `NVDLC03MQ01` | Welcome to the Big Empty |
| `0x01002FCC` | `NVDLC03MQ02` | X-2: Strange Transmissions! |
| `0x01002FCD` | `NVDLC03MQ03` | X-8: High School Horror! |
| `0x01002FCE` | `NVDLC03MQ04` | X-13: Attack of the Infiltrator! |
| `0x01002FCC` | `NVDLC03MQ05` | Old World Blues |

Think Tank doctors and Sink:

| FormID | EditorID | Name |
|---|---|---|
| `0x010121E3` | `NVDLC03ThinkTankQuest` | Picking Your Brains |
| `0x01014C2D` | `NVDLC03ThinkTankDoctorKlein` | He Came… And Went |
| `0x01014C2C` | `NVDLC03ThinkTankDoctorDala` | Coming Out Of Her Shell |
| `0x01014BF8` | `NVDLC03ThinkTankDoctorBorous` | A Brain's Best Friend |
| `0x01014C63` | `NVDLC03ThinkTankDoctor8` | On The Same Wavelength |
| `0x01014CFB` | `NVDLC03ThinkTankDoctor0a` | What's In A Name? |
| `0x01014CFE` | `NVDLC03ThinkTankDoctor0b` | When Visitors Attack! |
| `0x010112E3` | `NVDLC03HQBuddy` | All My Friends Have Off Switches |
| `0x010112E5` | `NVDLC03HQBuddyUpgrade` | Influencing People |
| `0x010112D6` | `NVDLC03HQBuddySamples` | Field Research |
| `0x010166E2` | `NVDLC03SonicEmitterQuest` | Sonic Emitter Upgrade |

Supporting: X-8 setup/replay (`0x0100DD5C`, `0x010124AA`), X-13 setup/replay (`0x01006D8D`, `0x01010915`), the radio (`0x01013653`), the endings (`0x010039A0`), the Sink barks (`0x010156A4`), the teleport timer (`0x01012231`), the intro/transition quests (`0x01003735`, `0x01003739`, `0x010039A3`), the generic perk quest (`0x01009D49`), the encounter quest (`0x0100A755`), plus the doctor dialogue holder quests.

`quest sweep` found **0 conversation traps**; OWB contributes 8 control holds (2 flagged unreleased: the slideshow trigger `0x0100326F` and the ending script `0x010039A1`, both by design because they hand off to a MoveTo/ending), 0 OWB doors opened only by script, and no OWB quest data errors.

### 1.4 The Sink's appliances

The appliances are **talking activators** (`TACT`) whose `OnLoad` calls `SetTalkingActivatorActor` with a voice-only NPC; the NPC records are labelled "NOT USED IN GAME". The modules are unlocked by notes and the Central Intelligence Unit.

| Appliance | TACT ref | TACT base | Script | Voice NPC |
|---|---|---|---|---|
| Auto-Doc | `0x01004522` | `0x0100E704` | `0x0100F071` | `0x0100F066` |
| Book Chute | `0x0100474B` | `0x0100E700` | `0x0100F072` | `0x0100F065` |
| Jukebox | `0x0100CC1D` | `0x0100E701` | `0x0100D36B` | `0x0100F064` |
| Light Switch 01 | `0x0100C8C3` | `0x0100E6FD` | `0x0100F073` | `0x0100F062` |
| Light Switch 02 | `0x0100C8C4` | `0x0100E6FC` | `0x0100F074` | `0x0100F063` |
| Sink | `0x0100E0C1` | `0x0100E6FF` | `0x0100F05D` | `0x0100F05C` |
| Biological Research Station | `0x0100E6F4` | `0x0100E702` | `0x0100F05A` | `0x0100F059` |
| Toaster | `0x0100E6F5` | `0x0100E6FA` | `0x0100F077` | `0x0100F05F` |
| Main Computer / CIU | `0x0100E6F7` | `0x0100E703` | `0x0100F075` | `0x0100F061` |
| Muggy (Securitron) | `0x0100E6F8` | `0x0100E6F9` | `0x01015532` | `0x01014FE8` voice type |
| Brain Tank | `0x010131D9` | `0x01015F7E` | `0x01016155` | `0x01016A78` (player's brain) |

The shared dialogue quest is `NVDLC03DialogueHQBuddies` `0x0100E6F2` (235 lines for the Sink quest alone in `dialogue lines`). The bark quest `NVDLC03HQBuddyBarkTimer` `0x010156A4` is driven by five room triggers (`0x01015697`–`0x0101569A`, `0x010164ED`) and calls `Say`/`SayTo` on random 30–210 s timers.

Behaviour in the scripts (all decompiled):

- `OnLoad`: `SetTalkingActivatorActor <voice NPC>`.
- `OnActivate`: `ShowMessage` (module install / "Need some heat?" / "Process Materials?"), `GetButtonPressed` in `Begin MenuMode 1001`, `RemoveItem`/`AddItem`/`AddItemHealthPercent`, `IncrementScriptedChallenge 0x01011956`.
- A bare `Activate` in `GameMode` after the message box closes: the engine's talking-activator path uses the last action reference (built; see §2.2).
- The upgrades (`Influencing People`) are notes consumed by the appliance scripts: `NVDLC03HQUpgrade*NOTE`, `RCPE`, `MESG`.

### 1.5 The teleport system

| Piece | FormID | Role |
|---|---|---|
| `NVDLC03WeapTeleporter` "Big Mountain Transportalponder!" | `0x0100E1B0` | Weapon; script `0x0100E1AA` (`Begin OnFire`) |
| Teleporter ammo | `0x01012CE8` | 1-round ammo |
| `NVDLC03TransitionToBigEmpty` / `SCRIPT` | `0x01003739` / `0x0100373A` | 4 s fade, `MoveTo 0x01003247` (Big MT exterior, z 2,847), stop quest |
| `NVDLC03TransitionToTheSink` / `SCRIPT` | `0x010039A3` / `0x010039A2` | 4 s fade, `SetStage NVDLC03MQ05 100`, `MoveTo 0x0100D36E` (The Sink) |
| `NVDLC03TeleportEffectTimer` / `SCRIPT` | `0x01012231` / `0x01012232` | Sends companions home, fade, `MoveTo 0x0100326C` (Slideshow cell, z 10,112) |
| Source/return marker (Mojave) | `0x0016921E` | XMarkerHeading in `WastelandNV` persistent cell `0x000846EA`, (−35,694, −106,256, 6,864) |
| Big MT arrival marker | `0x01009A24` | XMarkerHeading, exterior (1,891, −14,254, 2,847) |
| Sink arrival marker | `0x0100D36E` | XMarkerHeading, The Sink, (260, −66, 0) |

`OnFire` gates: `IsInInterior`, `IsInCombat || GetVATSMode != 0`, `GetInWorldspace(WastelandNV)`, `IsPlayerInRegion` of four Mojave regions, `iBattleState`, companion party flags (`bHumanoidInParty`, `bCritterInParty`), and a spacesuit check (`GetEquipped 0x000E3791`). It then starts/stops five base quests and enables/disables base refs. The exact branch depends on the `bInMojave` script variable; the effect is a **MoveTo across worldspaces**, not a door.

### 1.6 Weapons, armour and the "unique launcher" question

50 WEAP records. The ones that matter:

| FormID | EditorID | Name / note |
|---|---|---|
| `0x0100E1B8` | `NVDLC03WeapSonicGunOperaSinger` | Sonic Emitter — Opera Singer |
| `0x0100E37E` | `NVDLC03WeapSonicGunGabrielsBark` | Sonic Emitter — Gabriel's Bark |
| `0x0100E381` | `NVDLC03WeapSonicGunRevelation` | Sonic Emitter — Revelation |
| `0x0100E386` | `NVDLC03WeapSonicGunRoboScorpion` | Sonic Emitter — Robo-Scorpion |
| `0x0100E389` | `NVDLC03WeapSonicGunTarantula` | Sonic Emitter — Tarantula |
| `0x0100E39E` | `NVDLC03WeapCyberdogGun` | K9000 Cyberdog Gun |
| `0x0100FD3C` | `NVDLC03WeapCyberdogGunFido` | FIDO (K9000 upgrade) |
| `0x0100B9CF` | `NVDLC03WeapLaer` | LAER |
| `0x01015DD3` | `NVDLC03WeapLaerUniqueElijah` | Elijah's Advanced LAER |
| `0x0101199E` | `NVDLC03WeapTeslaCannonUniqueElijah` | Elijah's Jury-Rigged Tesla Cannon |
| `0x010112BA` | `NVDLC03WeapSniperRifleUniqueChristine` | Christine's COS Silencer Rifle |
| `0x01016A4B` | `NVDLC03WeapProtonAxe` | Proton Axe |
| `0x01009701` | `NVDLC03WeapProtonAxeInversal` | Protonic Inversal Axe |
| `0x0100BB5E` / `0x0100BB5F` | `...Thrown` | Proton / Inversal throwing axe |
| `0x0100F806` / `0x0100F83C` | `NVDLC03WeapSaturniteFist` / `...Heat` | Saturnite Fist / Super-Heated |
| `0x0100A130`–`0x0100A13E` | corrosive / sterilizer / scientist / Mobius / Klein gloves | Unarmed variants |
| `0x0100C17A` | `NVDLC03X13FieldGun` | X-13 Field Disruptor Pistol |
| `0x0100C297` | `NVDLC03WeapAntenna` | X-2 Antenna |
| `0x0100A28E` | `NVDLC03BrainMesmetron` | Brain Mesmetron |
| `0x01012032` | `NVDLC03HologramBeam` | Hologram Beam |
| `0x01016A66`–`0x01016A6F` | `NVDLC03LaserStinger*` | Robo-scorpion embedded lasers |

**Unique launchers:** there is no unique rocket/missile launcher in `OldWorldBlues.esm`; the list has no Fat Man or Missile Launcher entry. **Esther** is a Gun Runners' Arsenal weapon, not OWB `[inference from this WEAP list]`. OWB's unique heavy weapon is Elijah's Jury-Rigged Tesla Cannon; the "launcher-like" entries are the Sonic Emitter (projectile/EMP) and the Transportalponder (scripted utility weapon).

Armour (25 ARMO): **Stealth Suit Mk II** `0x0100C12F` (script `0x0100BE3E`, effect `0x0100BE3F`, perk `0x0100E845`, IMADs `0x010154E7`/`0x010154E9`, voice type `0x010166E4`, voice NPC `0x0100DA23` in the hidden voice cell); Christine's COS Recon Armor `0x0101199D`; scientist scrubs (blue/white/red/green); Lobotomite mask/goggles/jumpsuit; Hazmat Suit/Darklight Cowl; Patient Gown; Skeleton/Skeleton Space Suit; Atomic-Valence Tri-Radii-Oscillator and Valence Radii-Accentuator helmets; Dr. Mobius' and Dr. Klein's glasses.

### 1.7 Scripts and functions

`fnvtool script units` over the load order: **4,055 OWB units** — 278 SCPT, 3,240 INFO, 216 PACK, 145 TERM, 118 quest-stage, 57 patrol, 1 perk. By kind: 3,968 object, 48 quest, 39 effect.

`fnvtool script stubs` (FalloutNV + OWB):

- **0 stubs**; 4 deliberate no-ops used by OWB/base: `PurgeCellBuffers` (23 calls), `SetRumble` (10), `SetSceneIsComplex` (2), `PreloadMagicEffect` (1).
- 1 condition function not registered: `GetIsObjectType` (0x11B1), 1 condition use. It is also present with Honest Hearts alone, so it is base-game data, not OWB-specific.
- 1 **unresolved opcode**: **0x127C**, one call, in **OWB SCPT `0x010154E8`** (`NVDLC03StealthSuitISFXSCRIPT`). The source says `GetInCharGen`, which compiles to 0x127F in three other OWB scripts. See gap 1.

`fnvtool script sweep` (every INFO/PACK/stage/TERM script once): 94 INFO, 82 PACK, 2 stage and 39 terminal scripts hit call failures, all of the known "no calling reference / empty reference" kind. The detail's examples include one OWB line: `QUST OldWorldBlues.esm:00A755 stage 20 entry 0` (`Disable` on an empty reference), in the **encounter spawner**, not in the main chain. The detail lists at most five examples per cause, so this is not proof that no other OWB line has a call failure; no OWB script error or unknown function was reported.

New behavioural script functions: **none**. OWB uses the vanilla function set. The only new opcode is the 0x127C anomaly above.

---

## 2. What is behaviourally new, and whether the engine has it

### 2.1 Teleportation across worldspaces

**Data:** `NVDLC03WeapTeleporter` `0x0100E1B0` (`OnFire` script `0x0100E1AA`) and the two transition quests. It is a **script MoveTo of the player between Big MT, the Sink, the Slideshow room and the Mojave**, plus enable/disable of world refs, quest starts/stops, companion checks and fades.

**Engine systems needed:** script `MoveTo` for the player; dynamic cell/worldspace loading; a loading screen for a script move; companion follow/home handling; `IsInInterior`, `IsInCombat`, `GetVATSMode`, `GetInWorldspace`, `IsPlayerInRegion`; `PlaySound`, `ApplyImageSpaceModifier`.

**Has it?** **Yes, built.**
- `fnv_game::functions::refs::move_ref` `[observed: crates/fnv-game/src/functions/refs.rs:214]` places the reference, calls `player_entered` (`game.rs:5314`), and `bring_teammates`.
- A player MoveTo becomes a `ScriptEffect::Travel` (`engine/nvf-play/src/script_events.rs:323`), which brings up the travel loading screen (`engine/nvf-play/src/loading.rs`), including across worldspaces.
- `Outcome::Teleported` for the player is handled at `crates/fnv-game/src/game.rs:5471`; `arrived_through` and follower logic follow.
- The headless OWB chain exercises the **satellite** teleport into the Slideshow room (`mq-old-world-blues`, `crates/fnv-game/walkthrough/old-world-blues.actions.json`), not the Transportalponder itself. See gap 5.

### 2.2 The Sink's scripted greeting and ambience

**Data:** nine TACTs with `SetTalkingActivatorActor` and a hidden voice NPC each; a dialogue quest with 235 lines; five room triggers feeding a bark timer; messages with buttons read by `GetButtonPressed` in `MenuMode 1001`; a bare `Activate` in `GameMode` after the message box.

**Engine systems needed:** talking activators, the last-action-reference rule for a bare `Activate`, `Say`/`SayTo` with a 2D voice, `SayToDone`, message boxes with per-button conditions, `MenuMode 1001`/`GetButtonPressed`, `ShowMessage`, `PlaySound`, `IncrementScriptedChallenge`.

**Has it?** **Yes, built and specifically tested.**
- `docs/spec-notes/talking-activators.md` §2 documents the bare `Activate` rule and names **every Sink appliance** as the reason; the fix was issue **#1111** (handoff §9). The headless smoke **`mq-old-world-blues-sink`** expects the Biological Research Station and Jukebox to talk after install (`tools/smoke/scenarios.toml:19200`).
- `SayTo`/`Say` at `crates/fnv-game/src/functions/misc.rs:241`/`:263`; `SayToDone` at `crates/fnv-game/src/game.rs:4988`; the message box and `GetButtonPressed` at `crates/fnv-game/src/functions/misc.rs:24` and `game.rs:1025`/`:4526`.
- The action reference is kept at `game.rs:5440` (`action_refs`), which is what the Sink's bare `Activate` relies on.
- The 2D voice flag is read (`misc.rs:263` comment: `is2D`); the suit uses `Say ... 1 <player> 1`.

**Residual:** live voice playback from the hidden voice cells is not covered by the headless chain (gap 5).

### 2.3 The "trauma harness" / overrides

**Data:** `NVDLC03CorpseSuitAvg/Hard/Easy` (`0x0100CE75`/`77`/`76`, respawn variants `0x01014D83`–`85`), boss `0x01014462` "Y-17 Master Trauma Harness". They are **normal NPC_** records, female, race `0x00000019`, model `Characters\_Male\Skeleton.NIF`, aggressive/foolhardy, with a skeleton-space-suit LVLI, a head LVLI (`NVDLC03CorpseSuiteHead` `0x0101320E` → SkeletonHead/SkeletonHeadHelm) and a ranged-weapon LVLI. The boss script `0x01016628` only enables a force field on death (`0x0101662A`); there is no special "override" script.

**Engine systems needed:** NPC appearance with head-slot armour over FaceGen, outfit/equip from LVLI, death-item LVLI, aggressive AI, dismemberment/ragdoll, generic dialogue.

**Has it?** **Yes, generic systems.** `engine/nvforever/src/outfits.rs` documents that worn armour replaces the body/hands/head and the hair's no-hat shape (`:12–15`); `fnvtool actor appearance --ref 0x01012A33` resolves the harness to the skeleton space suit + skeleton head/hands with no issue. Death items are built (`crates/fnv-game/src/death_items.rs`). There is no harness-specific engine feature to add.

### 2.4 The Sonic Emitter's modes

**Data:** six separate WEAP records (one base + five mode records), each a 1-handed energy pistol with its own projectile, EMP enchantment and on-hit effect. The Jukebox "Sound Wave Recalibrator" `0x0100D36B` **removes one WEAP item and adds another** with `AddItemHealthPercent 0.95`; it does not use weapon mods. Each mode has a different projectile/EMP spell (e.g. Revelation: `0x01014633` projectile, `0x010157FC` explosion, `0x010157FD` paralysis spell, EMP enchantment `0x010130C3`). `OnHitWith` a form list (`NVDLC03SonicWeaponList` `0x0100F020`) opens the X-8 force fields.

**Engine systems needed:** `AddItemHealthPercent`, `RemoveItem`, `GetItemCount`, `OnHitWith` form-list blocks, projectile/explosion, EMP resistance, paralysis magic effect, force-field activation.

**Has it?** **Yes.** `combat weapon --form NVDLC03WeapSonicGunRevelation` resolves a clean chain (31 damage, projectile `0x01014633`, EMP ammo effect, no unresolved forms). EMP resistance is read at `crates/fnv-combat/src/damage.rs:216`; `OnHitWith` was fixed for the Sonic Emitter in handoff §9 item 2 (`mq-old-world-blues-sonic-emitter`). The mode switch is ordinary inventory, which is built.

### 2.5 The robo-scorpions' AI

**Data:** 346 CREA; robo-scorpion bases `NVDLC03CrRoboScorpionLvl` `0x0100A944` and variants (ranged/melee/suicide/giant/X-13/Mobius), all using skeleton `meshes\creatures\radscorpion\skeleton_roboscopion.nif` or the Big MT one. They carry **embedded** `NVDLC03LaserStinger*` weapons in a form list; the giant has `NVDLC03GiantRoboscorpionClaw` and a nuke explosion on death.

**Scripts:** `NVDLC03RoboScorpionSCRIPT` `0x0100C6F8` swaps combat style by distance: `SetCombatStyle 0x0100C6F9` (melee) within 900 units, else `0x0100C128` (ranged), using `SetCombatStyle`/`EvaluatePackage`. The giant `0x0100F021` does the same at 800, adds a perk, `RemoveScriptPackage`, and on death `PlaceAtMe` + `KillActor` limb codes. The burst effect `0x0100D689` places an explosion and kills several limbs.

**Engine systems needed:** embedded/body weapons, creature stance clips, embedded-node muzzle placement, combat-style switching, `RemoveScriptPackage`, `EvaluatePackage`, `PlaceAtMe`, `KillActor` with limb, explosions, dismemberment.

**Has it?** **Yes, built.**
- `engine/nvforever/src/body_weapons.rs:1` documents embedded weapons end to end: selection, stance, switch by distance, NNAM muzzle node, no reload/wear.
- `fnvtool actor creature-weapons` resolves every robo-scorpion weapon as **embedded (part of the body)**, with equip/aim/unequip clips present; no unresolved forms. `combat survey` reports **0 issues** and 0 unresolved references.
- `SetCombatStyle`/`EvaluatePackage`/`RemoveScriptPackage` are registered (`crates/fnv-game/src/functions/mod.rs:525–527`).

**Residual:** live embedded-weapon AI and muzzle placement are not covered by the headless OWB chains (gap 5). The data does not use a `Weapon` node (`weapon_node: false`), so NNAM/body-node fallback is the path to watch.

### 2.6 Big MT map markers and fast travel

**Data:** **49 MapMarker refs** in the Big MT persistent cell `0x01003040`; the Big MT map uses `interface\worldmap\wasteland_BigMT_1024_no_map.dds` and `MNAM` NW (−11,11) / SE (10,−12). Ulysses' Map `0x01014ABD` calls `ShowMap` on five markers (`0x0100958B`, `0x010095A1`, `0x010095C3`, `0x010095BD`, `0x010141F8`). The ending script `0x010039A1` counts 28 markers whose `GetMapMarkerVisible == 2`.

**Fast travel restriction:** **none in data.** No `EnableFastTravel` appears in OWB's 278 SCPT scripts (`grep` over the decompiled units), and the WRLD `DATA` flags are `Small World`/`No LOD Water` only (Big MT `DATA` = 17); there is no fast-travel bit in the schema. Big MT is restricted only by discovery: markers are hidden until found or shown by `ShowMap`, and the Transportalponder has its own combat/interior/companion gates.

**Has it?** **Yes.**
- Marker discovery is in `engine/nvf-play/src/compass.rs:325` and feeds `Game::set_found_markers` (`compass.rs:348`), which `GetMapMarkerVisible` reads (`crates/fnv-game/src/functions/player.rs:281`).
- `ShowMap` sets the marker and its travel flag (`functions/player.rs:249`); the Pip-Boy world map reads the per-worldspace ICON/MNAM (`engine/nvf-play/src/pipboy/data.rs:2151`, `data/read.rs:84`).
- The observed OWB marker `FNAM` values are `0` (no authored Visible/Travel), so the engine's "found-only" rule matches the data for these markers.

**Residual:** `GetMapMarkerVisible` deliberately does not model an authored Visible/Hidden flag (`functions/player.rs:277–279`). OWB's sampled markers are all `FNAM = 0`, so this does not bite OWB today; it would if a mod marks one Visible.

### 2.7 The intro slideshow (worth calling out)

`NVDLC03NarratorSCRIPT` `0x01003731` is a chain of ~35 `Begin SayToDone <topic>` blocks: each applies an image-space modifier, plays a sound and `SayTo`s the next topic; the last starts `NVDLC03TransitionToBigEmpty`. This is the DLC's most fragile live sequence because it depends on `SayToDone` firing for every narrator line. The headless `mq-old-world-blues` chain walks it. `SayToDone` is built and runs for `Say`/`SayTo` (`game.rs:4782`, `:4988`), and the handoff records a fix for fixed-speaker voice fallback (narrator lines voiced in another folder).

---

## 3. Performance prediction: Big MT versus Goodsprings/Novac

### 3.1 Calibration point

The only measured comparable is **REPCONN RocketLabMid** (`docs/design/frame-rate-audit.md:265`): 2,095 refs (1,064 STAT, 591 items, 88 lights, 105 containers), 17 room markers, 31 portals, 4,221 mesh entities, ~3,450 visible after room culling, **15–17 ms a frame at 1280×720**, CPU-bound on drawing meshes one by one, **not** on lights or shadows. Room culling hid a third of meshes and did not measurably change frame time; batching was the later fix (`:274`, `:288`, `:315`).

Use that as ~4.4 µs per visible mesh entity `[inference]`.

### 3.2 Interior comparison

`fnvtool world refs`/`heights`; far clip from `esm decode` (`XCLL`). "Diagonal" is the horizontal extent of all refs in the cell.

| Cell | Refs | Lights | Rooms | Portals | Far clip | Diagonal | Height |
|---|---:|---:|---:|---:|---:|---:|---:|
| X-13 Stealth Testing Lab `0x0100D6D4` | 1,962 | 52 | 20 | 34 | 6,600 | 5,435 | 1,914 |
| X-8 School `0x01000803` | 1,670 | 58 | 13 | 16 | 0 | 5,674 | 1,202 |
| X-8 Tunnel `0x01003D48` | 1,490 | 68 | 6 | 6 | 0 | 9,433 | 1,282 |
| X-42 `0x01002E82` | **1,383** | 31 | **0** | **0** | **7,100** | 7,223 | 1,486 |
| X-13 `0x0100328C` | 1,347 | 48 | 10 | 9 | 6,600 | 6,021 | 1,450 |
| Securitron Plant `0x010078EB` | 1,012 | 29 | 4 | 4 | 5,000 | 5,240 | 1,080 |
| Think Tank `0x010030B5` | **863** | 52 | **0** | **0** | **3,000** | 6,318 | 1,063 |
| X-8 Main `0x01003D4A` | 786 | 40 | 9 | 8 | 6,600 | 5,329 | 1,535 |
| Saturnite `0x010045D0` | 663 | 29 | 2 | 3 | 4,000 | 8,855 | 3,130 |
| Forbidden Zone `0x0100402F` | 645 | 20 | 1 | 0 | 8,000 | 5,911 | 1,078 |
| **The Sink** `0x010030AF` | 400 | 44 | 6 | 5 | 4,000 | 2,792 | 549 |
| *Prospector Saloon* `0x00106185` | 461 | 24 | 0 | 0 | 6,600 | 2,144 | 374 |
| *Doc Mitchell's House* `0x00103DF9` | 435 | 25 | 0 | 0 | 1,500 | 2,390 | 404 |
| *Novac Gift Shop* `0x000B1670` | 335 | 4 | 0 | 0 | 3,333 | 1,647 | 543 |

**What the engine does with that:**

- Interior far plane = `XCLL` Fog Clip Distance (`engine/nvforever/src/sky.rs:1879`). X-42 sees to 7,100 of a 7,223-unit footprint, i.e. almost the whole cell. Think Tank sees 3,000 of 6,318, so the far plane hides about half. X-8 Tunnel has **clip 0 = no clip**, so the 9,433-unit tunnel is all in play.
- Rooms/portals: with no rooms the engine **draws every mesh in the cell** (`engine/nvforever/src/rooms.rs:369`), and it does not even print a `rooms:` line. With rooms, it culls to the rooms visible through portals (`rooms.rs:584`).
- Occlusion planes: none in OWB, so no plane culling (`engine/nvforever/src/occlusion.rs`).
- Lights are clustered point lights with `shadow_maps_enabled: false` (`engine/nvforever/src/lights.rs:602–623`); the per-fragment display loop adds one term per clustered light (`lights.rs:51–70`). At 52 lights the fragment cost is higher than Goodsprings' 24/Novac's 4, but REPCONN's 88 lights were not the bottleneck.

**Prediction `[inference]`** (1280×720, vanilla, no sun shadows, no enhanced graphics):

| Place | Mesh entities (refs × 2) | Expected visible | Predicted frame | Versus |
|---|---:|---:|---:|---|
| Novac Gift Shop / Goodsprings interiors | 670–920 | 600–850 | **1–2 ms** | baseline |
| The Sink | ~800 | 500–700 (6 rooms) | **2–3 ms** | +1 ms |
| Doc Mitchell / Saloon | 870–920 | 800–900 (no rooms) | **3–4 ms** | +1–2 ms |
| Think Tank | ~1,700 | ~1,700 (no rooms; far 3,000 clips some) | **6–8 ms** | 2× |
| X-13 | ~2,700 | 1,600–2,000 (10 rooms) | **7–9 ms** | 2–3× |
| X-8 School | ~3,300 | 1,900–2,400 (13 rooms) | **8–10 ms** | 3× |
| X-8 Tunnel | ~3,000 | 2,300–2,700 (6 rooms, no far clip) | **9–12 ms** | 3–4× |
| X-13 Stealth Lab | ~3,900 | 2,300–2,800 (20 rooms) | **9–12 ms** | 3–4× |
| **X-42** | ~2,800 | ~2,800 (no rooms, far 7,100) | **11–13 ms** | 4–5× |

### 3.3 Big MT exterior

- **Densest 5×5 window: 3,994 refs at grid (2,−4)** (the X-8 site area), versus Goodsprings 2,231 and Novac 2,011. So the worst window is ~1.8× the 5×5 ref count, and many of those refs are large architecture statics.
- **Outdoor far plane is 400,000 units** (`engine/nvforever/src/sky.rs:1871`), so the far plane clips nothing in Big MT; all 25 streamed cells are in play, with only frustum and per-object draw distance culling.
- **14,064 units of relief**, 978 cells with >1,000 units inside a single cell, largest 5×5 relief 12,680. A camera on a mesa sees multiple elevation bands of the 5×5 ring at once; the same ring in Goodsprings is 4,384 units and mostly flat.
- **69 LIGH refs** in the exterior and **118 pre-baked `*_lod.nif`** files. LOD/imposters reduce distant cost, but the loaded 5×5 is still drawn.
- Prediction: **12–20 ms** in the (2,−4) hotspot at 1280×720 vanilla; **6–10 ms** at Goodsprings (−18,0) or Novac (5,−9). With `--graphics enhanced` or `--sun-shadows`, the exterior is the first place to lose frames: sun shadows add 3 cascades to 8,000 units over 14,802 statics `[inference]`.

**To confirm or refute:** the numbers above are predictions, not measurements. The test plan in §4.4 gives the cells, positions and log lines.

---

## 4. Top 5 likely gaps

### Gap 1 — Opcode 0x127C (source `GetInCharGen`) is unknown to the VM

**Evidence**
- `OldWorldBlues.esm` SCPT **`0x010154E8`** (`NVDLC03StealthSuitISFXSCRIPT`) starts its `GameMode` with `if #0x127c() 1 == return endif`; the source says `GetInCharGen`, but the compiled byte is 0x127C.
- `schemas/script/functions.json:53` lists 0x127C as an unresolved opcode; `docs/spec-notes/script-functions.md:196` calls it "the only unresolved opcode"; `docs/spec-notes/scripts.md:273` records the same.
- The VM's unknown-call path returns **0** in a lenient run (`crates/fnv-script/src/vm.rs:776–790`: `self.skip(&e); return Ok(Value::ZERO)` / `XVal::Num(0.0)`), so the guard never short-circuits.

**Impact:** the Stealth Suit's ISFX script will run its image-space logic during character generation and on the first frames after load, instead of returning early. The suit cannot normally be equipped at chargen, so the visible impact is likely small, but the call is silently wrong and any mod that reuses the script inherits it. `[inference]`

**Test plan**
1. Read-only confirmation:
   ```
   ./target/release/fnvtool script decompile --schema schemas/fnv \
     "/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data" \
     FalloutNV.esm OldWorldBlues.esm --form 0x010154E8
   ```
   Expect `#0x127c()` in the first `GameMode` line. `script stubs` also reports the unresolved opcode.
2. Live: `nvforever --play --cell NVDLC03X13RepconHQ03 --pos 2304,384,448`, console `player.additem 0100C12F 1` then `player.equipitem 0100C12F`, crouch, grep the log for `skipped` / `0x127C` / `unknown opcode`. A correct engine would run the guard and skip the image-space work; this one should log the skip and continue.

### Gap 2 — 29 of 40 OWB interiors have no room/portal culling

**Evidence**
- Data: 11 of 40 OWB interiors have room markers, 10 have portals; **29 have neither**; the largest are **X-42 `0x01002E82` (1,383 refs, 0 rooms, 0 portals, far 7,100)** and **Think Tank `0x010030B5` (863 refs, 0 rooms, 0 portals, far 3,000)**.
- Code: with no rooms and no planes, `assign` returns immediately (`engine/nvforever/src/rooms.rs:369`) and `cull` keeps every mesh (`rooms.rs:584`); the `rooms:` log line is only printed when `rooms` is non-empty (`rooms.rs:325`).

**Impact:** X-42 and Think Tank pay full-cell draw cost; X-42 is predicted at 11–13 ms, 4–5× a Goodsprings/Novac interior. This is a performance gap, not a visual one: the base game's data simply has no portals to exploit there, and the engine has no fallback (occlusion planes, sector/portals, multibounds) for such cells.

**Test plan**
```
# X-42: expect NO "rooms:" line, and the far-plane line
nvforever --play --cell NVDLC03X42 --pos 256,-1184,-8 --screenshot x42.png
# Think Tank: same, far 3,000
nvforever --play --cell NVDLC03ThinkTank --pos -2544,-576,0 --screenshot tt.png
# Control with rooms: expect "rooms: 0100328C: 10 rooms, 9 portals" and per-frame culling
nvforever --play --cell NVDLC03X13 --pos -2312,192,320 --screenshot x13.png
```
Logs to grep: `sky: the camera's far plane at 7100 units (the cell's fog clip distance)`, `sky: the camera's far plane at 3000 units ...`, `rooms: 0100328C: 10 rooms, 9 portals`, `rooms: 0100328C: camera in room ..., N of 10 rooms in view, M meshes hidden`. Compare frame times with `--no-room-culling`: X-42/Think Tank should not change; X-13 should regress.

### Gap 3 — No OWB interior has an occlusion plane

**Evidence**
- `fnvtool world refs --interiors` over the load order: only 8 cells total have a base `0x17` occlusion plane; **0 of the 40 OWB interiors do**.
- `engine/nvforever/src/occlusion.rs:122` (`pub fn read`) reads base `0x17`, `XPRM` type 3, `XOCP`/`XMBO`; with no planes there is no plane culling, and the only log is absent (`occlusion: <cell>: <n> planes` prints only when non-empty).

**Impact:** OWB loses a free culling channel in exactly the places with long sightlines (X-8 Tunnel, X-13 Stealth Lab, Saturnite). The engine's room culling hides some of it in the 11 cells with rooms; the other 29 get no hiding beyond frustum and far clip. `[inference]` The original game's renderer may also have had no planes there; the gap is engine-side only if the original used another mechanism (sector/portal or per-object light culling).

**Test plan**
```
# Read-only: count planes per OWB cell (expect 0)
./target/release/fnvtool world refs --schema schemas/fnv --interiors \
  "/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data" \
  FalloutNV.esm OldWorldBlues.esm | grep '"base":"0x00000017"'
# Live: no "occlusion:" line inside X-8 Tunnel or X-42
nvforever --play --cell NVDLC03X8Tunnel --pos 5984,-748,-344
```
If a future mod adds planes, the expected line is `occlusion: 01003D48: N planes` and `occlusion: N planes in front, H of M meshes hidden by planes, Q portals not followed`.

### Gap 4 — Big MT's exterior 5×5 window is the densest in the data, with a 400,000-unit far plane

**Evidence**
- 3,994 refs in the densest 5×5 window at grid (2,−4), versus 2,231 at Goodsprings (−18,0) and 2,011 at Novac (5,−9); densest single cell 382 refs.
- 14,064 units of relief; 978 cells with >1,000 units of relief; largest 5×5 relief 12,680.
- Outdoors the camera far plane is `OUTDOOR_FAR = 400_000` (`engine/nvforever/src/sky.rs:1871`), so no far clipping; only frustum culling and the draw-distance sliders.
- No outdoor occlusion planes in OWB (and the engine uses exterior planes only with `--occlusion-planes-outdoors`).

**Impact:** the worst Big MT view is predicted at 12–20 ms vanilla, roughly 2× Goodsprings/Novac at the same resolution. The verticality makes the 5×5 window behave like a larger window: a mesa-top camera sees several cells' worth of silhouettes down the cliffs. `[inference]` Sun shadows/enhanced graphics will hit this first.

**Test plan**
```
# Big MT densest window (X-8 site area), noon
nvforever --play --cell 2,-4 --pos 9515,-15184,-656 --hour 12 --screenshot bigmt_dense.png
# Big MT high mesa / arrival marker
nvforever --play --cell 2,-4 --pos 1891,-14254,2847 --hour 12 --screenshot bigmt_mesa.png
# Controls
nvforever --play --cell -18,0 --pos -72152,643,8290 --hour 12 --screenshot goodsprings.png
nvforever --play --cell 5,-9 --pos 22064,-33039,6976 --hour 12 --screenshot novac.png
```
Grep the `cells loaded in ... refs drawn ...` line (`engine/nvforever/src/main.rs:2492`) and `sky: the camera's far plane at 400000 units`; compare the `refs drawn` counts and frame means. Repeat with `--sun-shadows` and `--graphics enhanced`.

### Gap 5 — The exotic runtime systems are covered headlessly only, through stand-ins

**Evidence**
- The OWB suite is **headless**: `mq-old-world-blues`, `mq-old-world-blues-think-tank`, `mq-old-world-blues-sink`, `mq-old-world-blues-sonic-emitter`, `mq-old-world-blues-setups` (`tools/smoke/scenarios.toml:17849`, `:19166`, `:19200`, `:19226`, `:20024`). Each runs `script run` with an actions file; there is no rendered or live-AI scenario.
- The chains use **stand-ins** for travel and AI: `move_player` to the Mojave Drive-in / markers, `trigger_enter` for physics sensors, `talk` for packages, `hit`/`kill` for fights (`crates/fnv-game/walkthrough/old-world-blues.actions.json`, e.g. the notes "Travel stand-in" and "walked into: stand-in").
- The live-only paths are the ones OWB stresses: the Transportalponder's `OnFire` (`engine/nvf-play/src/combat.rs:3435` calls `weapon_fired`, then the projectile check; a 0-damage utility weapon still fires), robo-scorpion embedded-weapon AI (`engine/nvforever/src/body_weapons.rs`), and 2D voice from the hidden voice cells.

**Impact:** these are **coverage gaps**, not confirmed defects. The data and the systems exist, but a failure in live AI, muzzle placement, the transportalponder's cross-worldspace move, or voice playback would not be caught by the current suite. The most likely failure surfaces are: a robo-scorpion firing from the wrong node (no `Weapon` node in its skeleton), the Transportalponder's `OnFire` on a weapon with no projectile, and the Sink/Stealth Suit voice NPC not being loaded when `Say` runs. `[inference]`

**Test plan**
1. Headless first (no game):
   ```
   ./target/release/fnvtool script run "/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data" \
     FalloutNV.esm OldWorldBlues.esm --schema schemas/fnv \
     --actions crates/fnv-game/walkthrough/old-world-blues-sink.actions.json
   ```
   Expect the `Biological Research Station talks after the install` and `Jukebox talks after the install` observations, and `steps.*.error = 0`.
2. Live Sink voice: `nvforever --play --cell NVDLC03TheSink --pos 181,-33,0`, activate all nine appliances, grep `dialogue`, `voice`, `SayToDone`. A missing line should show the engine's no-line event, not silence.
3. Live Transportalponder: start in the Mojave (`--cell -18,0`), console `player.additem 0100E1B0 1`, `player.equipitem 0100E1B0`, fire; grep `combat: OnFire of NVDLC03WeapTeleporter ran`, `loading screen:`, `sky: the camera's far plane at 400000 units`, and the `cells loaded in ...` line. Then fire again in Big MT and expect the return move.
4. Live robo-scorpion: `nvforever --play --cell NVDLC03X42 --pos 256,-1184,-8`; let a robo-scorpion engage; grep `combat: OnFire`, `body weapon`, `creature` attack logs. Check the projectile leaves the tail/arm node, not the root.

---

## 5. Consolidated test commands (copy/paste)

All read-only except the `nvforever` runs, which the owner runs.

```bash
DATA="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
REPO="/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf"
cd "$REPO"

# 1. Inventory and counts
./target/release/fnvtool esm stats "$DATA/OldWorldBlues.esm"
./target/release/fnvtool world list --schema schemas/fnv "$DATA" FalloutNV.esm OldWorldBlues.esm
./target/release/fnvtool world cells --schema schemas/fnv --world NVDLC03BigMT "$DATA" FalloutNV.esm OldWorldBlues.esm
./target/release/fnvtool bsa check "$DATA/OldWorldBlues - Main.bsa"
./target/release/fnvtool vfs order "$DATA" FalloutNV.esm OldWorldBlues.esm

# 2. The Sink / teleport / sonic emitter records
./target/release/fnvtool esm decode --schema schemas/fnv --edid NVDLC03TheSink "$DATA/OldWorldBlues.esm"
./target/release/fnvtool esm decode --schema schemas/fnv --edid NVDLC03WeapTeleporter "$DATA/OldWorldBlues.esm"
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm OldWorldBlues.esm --form 0x0100E1AA
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm OldWorldBlues.esm --form 0x010154E8

# 3. The OWB headless suite (no game)
for a in old-world-blues old-world-blues-think-tank old-world-blues-sink \
         old-world-blues-sonic-emitter old-world-blues-setups; do
  ./target/release/fnvtool script run "$DATA" FalloutNV.esm OldWorldBlues.esm \
    --schema schemas/fnv --actions "crates/fnv-game/walkthrough/$a.actions.json"
done

# 4. Interior performance probes (owner runs nvforever)
# X-42 (no rooms, far 7100):       --cell NVDLC03X42 --pos 256,-1184,-8
# Think Tank (no rooms, far 3000): --cell NVDLC03ThinkTank --pos -2544,-576,0
# X-13 (10 rooms, control):        --cell NVDLC03X13 --pos -2312,192,320
# Sink (6 rooms, 44 lights):       --cell NVDLC03TheSink --pos 181,-33,0
# Big MT densest 5x5:              --cell 2,-4 --pos 9515,-15184,-656
# Goodsprings control:             --cell -18,0 --pos -72152,643,8290
# Novac control:                   --cell 5,-9 --pos 22064,-33039,6976
```

Log lines to watch:

| Line | Meaning |
|---|---|
| `rooms: <cell>: <n> rooms, <p> portals, <l> linked pairs` | portal culling is active |
| `rooms: <cell>: camera in room ..., <v> of <n> rooms in view, <h> meshes hidden` | culling is doing work |
| `sky: the camera's far plane at <n> units (the cell's fog clip distance)` | interior far clip |
| `sky: the camera's far plane at 400000 units` | outdoor far plane (no clipping) |
| `cells loaded in ... refs drawn <n>` | draw population per cell load |
| `occlusion: <cell>: <n> planes` / `occlusion: <n> planes in front, ...` | planes present and hiding |
| `skipped: ... 0x127C` / `unknown opcode` | Gap 1 |
| `combat: OnFire of NVDLC03WeapTeleporter ran` | transportalponder path |
| `body weapon`, `combat: OnFire`, `creature` | robo-scorpion path |

---

## Appendix — key fnvtool outputs used

- `esm stats`: 52,684 records / 9,373 groups / 4,205 compressed / 1 deleted.
- `bsa check`: `{"archives":["OldWorldBlues - Main.bsa"],"ok":true}`.
- `vfs order`: `OldWorldBlues - Main.bsa`, `OldWorldBlues - Sounds.bsa` above `Update.bsa`.
- `world list`: Big MT 4,097 cells / 16,488 refs / 4,096 land; Higgs 46 / 750 / 9.
- `world cells` + `world refs`: 40 OWB interiors; 11 with rooms, 10 with portals, 29 without; 0 with planes.
- `world heights`: −2,520..11,544; 978 cells >1,000 relief; max 5×5 relief 12,680.
- `nav graph --space NVDLC03BigMT`: 29,734 triangles / 15 areas / 97.5 % largest.
- `script units`: 4,055 OWB units (278 SCPT, 3,240 INFO, 216 PACK, 145 TERM, 118 stage, 57 patrol, 1 perk).
- `script stubs`: 0 stubs; 4 no-ops; 1 unresolved opcode 0x127C.
- `script sweep`: 94 INFO / 82 PACK / 2 stage / 39 TERM scripts with call failures; 1 OWB encounter stage line (`QUST 0x0100A755 stage 20`) among them.
- `voice coverage`: OWB 2,134 of 2,165 responses have a voice file (98.6 %); 31 without; 2,177 LIP / 2,199 OGG files.
- `combat survey`: 308 WEAP, 109 PROJ, 167 EXPL, 0 issues, 0 unresolved references.
- `actor creature-weapons`: every robo-scorpion weapon resolves as **embedded (part of the body)**; no unresolved forms.
- `actor appearance --ref 0x01012A33`: trauma harness resolves to skeleton space suit + skeleton head/hands; no issues.
- `quest sweep`: 0 conversation traps; 8 OWB control holds (2 unreleased by design: slideshow and ending).
- `ai survey`: OWB uses standard package types (Travel, Sandbox, Patrol, Guard, Follow, Dialogue, Eat, Sleep, Find, Use Weapon, Ambush, Escort, Accompany); no unsupported type.
