# DLC audit — Dead Money

**Repo:** `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf` (read-only)
**Game data:** `/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data`
**Plugin:** `DeadMoney.esm` (6,274,851 bytes)
**Archives:** `DeadMoney - Main.bsa` (358,888,134 bytes), `DeadMoney - Sounds.bsa` (105,097,622 bytes)
**Date:** 2026-11-16
**Method:** `fnvtool` read-only inspection (`esm stats/header/inventory/decode/coverage/loadorder`, `world list/cells/refs/check`, `bsa list/check`, `dds list`, `nif coverage/stats`, `voice coverage`, `nav survey/graph`, `quest sweep`, `script decompile/units/coverage/stubs/sweep/run`), plus source and docs. **No build and no game launch.** Nothing was extracted or copied out of `Data`.

**FormID convention:** load order `FalloutNV.esm, DeadMoney.esm`; Dead Money is index `01`, so its FormIDs read `0x0100xxxx`. A vanilla record overridden by Dead Money keeps its base ID (e.g. `0x000DA726`). The prefix changes with load order; the local ID does not.

**Tags:** `[observed]` = read from the data by fnvtool; `[documented]` = project docs/source; `[inference]` = my reasoning, not measured.

---

## Verdict

Dead Money is **data-clean and script-complete** against this engine, with one important caveat: its signature mechanic (the bomb collar) is a *global timer driven by object scripts on speakers*, and this engine's script model only runs those scripts while their cell is loaded. That is already a known soft item (docs/handoff/mq-walkthrough-2026-10-27.md:350). Everything the DLC *asks for* exists:

- **No new script functions.** Dead Money is the plugin that introduces 8 functions into the load order's scripts (`SetActorRefEssential`, `IncrementScriptedChallenge`, `GetBroadcastState`, …), and all 8 are implemented; `script stubs` reports **0 stubs** over `FalloutNV.esm + DeadMoney.esm`, and the only unregistered condition function (`GetIsObjectType`, 1 condition use) is in the base game too and is "match" in the coverage table.
- **No asset gaps.** Every Dead Money mesh and animation decodes (1,137 NIF/KF files, 100 % of blocks, byte-identical re-encode); every texture the DLC meshes name resolves (0 missing `nvdlc01` textures); both archives pass the startup check; only DXT1/3/5 and Ogg/WAV/MP3, all supported.
- The two **rendering** areas with real risk are the Cloud/haze (placed particle systems) and the hologram flicker (script-driven actor alpha + magic-shader visuals), both built but visually unverified in the Villa.

The five things most likely to be missing or wrong are in §3. The two with the strongest evidence are the collar's speaker bookkeeping (§3.1) and fast travel out of Dead Money's interiors (§3.2); the other three are lower-severity audio/data-flag/dismemberment issues.

**In play order, what is most likely to show first:** (1) the scripted cross-world `MoveTo` from the Brotherhood bunker, driven by the always-running `NVDLC01MQ00` (§4.D.1); (2) the 15-line narrator chain and the equipment confiscation in the fountain trigger (`0x0100C59E`, `RemoveAllItems 0x0100EFCC`); (3) the collar equip at `NVDLC01MQ01` stage 5 and its first beeps; (4) the collar's radius count as soon as a load door or `coc` separates the player from the speakers (§3.1); (5) the holograms and the Cloud at the Tampico / Puesta del Sol, which are visual-only risks. The quest logic itself has no known blocker.

---

## 1. Data inventory

### 1.1 Header and record counts

`fnvtool esm header/stats`:

| Metric | Value |
|---|---:|
| Masters | `FalloutNV.esm` |
| Author | jfader |
| Records | 40,085 decoded (HEDR says 42,617 records + groups − 1; matches) |
| Groups | 2,533 |
| Compressed records | 261 |
| Deleted records | 51 |
| Overridden forms | 179 in ONAM; 360 total overrides, all mapped, 0 unmappable |
| Next object ID | `0xFF0154C4` |

By type (all values `[observed]`):

```
ACHR 27    ACRE 190   ACTI 229   ALCH 31    ALOC 2     AMEF 3     AMMO 14
ANIO 1     ARMA 3     ARMO 19    ASPC 18    BPTD 2     CCRD 54    CELL 738
CHAL 19    CHIP 1     CLAS 4     CLMT 5     CONT 234   CREA 77    CSNO 1
CSTY 4     DIAL 1267  DOOR 69    ECZN 6     EFSH 5     ENCH 9     EXPL 5
FACT 14    FLST 34    FURN 15    GLOB 12    GMST 1     IDLE 27    IDLM 4
IMAD 18    IMGS 7     IMOD 5     INFO 2151  IPCT 5     IPDS 2     KEYM 21
LAND 227   LGTM 6     LIGH 92    LSCR 75    LTEX 1     LVLC 3     LVLI 123
MESG 115   MGEF 11    MISC 23    MSET 1     MSTT 17    MUSC 2     NAVI 1
NAVM 146   NOTE 148   NPC_ 34    PACK 144   PERK 17    PGRE 8     PROJ 6
PWAT 1     QUST 57    RACE 1     RCCT 1     RCPE 77    REFR 31927 REGN 11
RGDL 2     SCOL 8     SCPT 347   SOUN 129   SPEL 18    STAT 728   TACT 24
TERM 95    TES4 1     TXST 22    VTYP 6     WATR 1     WEAP 57    WRLD 11
WTHR 8
```

Two of the 11 WRLDs are base-game overrides (`WastelandNV` `0x000DA726`, `BoulderCityWorld` `0x0014C723`) whose DATA is byte-for-byte the base game's. The 17 PERKs include one base-game override (`HereandNow` `0x00031DAC`), so **16 new perks**. Five SCPTs are overrides of base scripts (`CardAddToPlayerScript`, `ChallengeHighXPSCRIPT`, `TrapGenericGasValveSCRIPT`, `VMQTopsScript`, `VTopsAmbushThugSCRIPT`).

### 1.2 Worldspaces and cells

`fnvtool world list/cells` (`[observed]`). Nine new worldspaces — seven region worlds, one Villa test map and one height test — plus two base-game overrides:

| FormID | EditorID | Name | Cells | Refs | Land cells | Grid min..max |
|---|---|---|---:|---:|---:|---|
| `0x01000BAC` | `NVDLC01Villa` | Villa | 105 | 4,333 | 36 | −8..3 × −3..9 |
| `0x01001315` | `NVDLC01WestTownN` | Puesta del Sol North | 69 | 2,857 | 17 | −4..5 × −3..6 |
| `0x01003575` | `NVDLC01EastTownS` | Salida del Sol South | 103 | 2,171 | 27 | −6..5 × −5..7 |
| `0x01006EDB` | `NVDLC01WestTownS` | Puesta del Sol South | 61 | 2,275 | 17 | −4..5 × −4..4 |
| `0x010076BA` | `NVDLC01VillaDean` | Residential District | 128 | 1,959 | 46 | −8..3 × −4..9 |
| `0x010094E8` | `NVDLC01VillaChristine` | Medical District | 119 | 1,294 | 42 | −8..4 × −3..9 |
| `0x0100B050` | `NVDLC01EastTownN` | Salida del Sol North | 108 | 3,268 | 30 | −6..5 × −5..7 |
| `0x01000802` | `NVDLC01TestMap01` | Villa (duplicate name) | 17 | 0 | 12 | −1..8 × −1..2 |
| `0x0100E9DE` | `HeightTest01` | — | 0 | 0 | 0 | — |

The seven region worlds plus the test map hold **710 exterior cells** and ~18,157 references; with the 25 interiors and 3 cell overrides that is 738 CELL records. Display name "Villa" is shared by two worlds; the CLI resolves EditorIDs, so use `--world NVDLC01Villa`.

Every Dead Money worldspace is flagged **`Small World` + `Can't Fast Travel`**; the two West Town worlds also carry **`Don't Allow NPC Fall Damage`** `[observed]` (see §3.5).

Named exterior cells (`[observed]`, useful for `--cell`):

| World | EditorID | Grid | Refs |
|---|---|---|---:|
| `NVDLC01Villa` | `NVDLC01fountain` | (−3, 2) | 654 |
| `NVDLC01WestTownN` | `WestTown` | (0, 0) | 1,235 |
| `NVDLC01EastTownS` | `NVDLC01ETSouth` / `NVDLC01ETDogGala` | (0, 0) / (0, −1) | 637 / 936 |
| `NVDLC01WestTownS` | `westTownSouth` | (−1, −1) | 962 |
| `NVDLC01VillaDean` | `NVDLC01DeanBuilding` | (−2, 1) | 854 |
| `NVDLC01VillaChristine` | `NVDLC01ChristineArea` | (−1, 0) | 1,041 |
| `NVDLC01EastTownN` | `NVDLC01ETNorth` / `NVDLC01ETPlayerGala` | (0, 0) / (1, 2) | 612 / 826 |

The 25 interior cells, by reference count `[observed]`:

| FormID | EditorID | Name | Refs |
|---|---|---|---:|
| `0x010029E4` | `NVDLC01Vault` | Sierra Madre Vault | 2,115 |
| `0x010038DE` | `NVDLC01Suites` | Executive Suites | 1,849 |
| `0x0100E799` | `NVDLC01stealthTest` | Stealth Courtyard | 1,242 |
| `0x0100CF6C` | `NVDLC01Gala02` | Puesta del Sol Switching Station | 1,129 |
| `0x010046AC` | `NVDLC01Theater` | The Tampico | 1,099 |
| `0x010011A0` | `NVDLC01Casino` | Sierra Madre Casino | 883 |
| `0x010038DF` | `NVDLC01Restaurant` | Cantina Madrid | 757 |
| `0x010012C1` | `NVDLC01ClinicMainFloor` | Villa Clinic | 729 |
| `0x0100277F` | `NVDLC01Lobby` | Sierra Madre Lobby | 633 |
| `0x01006CA3` | `NVDLC01Toolbox` | Level Design Toolbox Cell | 502 |
| `0x0100BE28` | `NVDLC01WTMid` | Ruined Cafe | 501 |
| `0x01003080` | `NVDLC01PoliceStation` | Villa Police Station | 467 |
| `0x01000FD0` | `NVDLC01PrefabRestrooms` | Restrooms | 327 |
| `0x010049C4` | `FogTestRoom` | New Vegas Steel | 276 |
| `0x0100E40D` | `NVDLC01PoliceStationBasement` | Villa Police Station Basement | 273 |
| `0x0100359E` | `NVDLC01PrefabBuildingInteriors` | Prefab Building Interiors | 257 |
| `0x01008FC5` | `NVDLC01WTSouth` | Ruined Store | 232 |
| `0x01008FBF` | `NVDLC01WTNorth` | Ruined Building | 87 |
| `0x0100C4F7` | `NVDLC01ToxicCloudTest` | Test Cell For Traps | 83 |
| `0x0100AE71` | `NVDLC01WTTunnel` | Service Route | 73 |
| `0x01000FC2` | `NVDLC01ClinicBasement` | Villa Clinic Basement | 53 |
| `0x010109FF` | `NVDLC01Slideshow` | Dead Money Narration | 15 |
| `0x01005D0E` | `NVDLC01FollowerCell` | NV DLC01 Follower Cell | 13 |
| `0x0100F2BC` | `NVDLC01RadioCell` | Debug Cell | 6 |
| `0x010102C7` | `TestSeanMap` | Fancy Time Fun Place | 3 |

Load shape for the GPU lane: the Vault (2,115 refs) and Suites (1,849) are among the heaviest interiors in the game; the Casino (883) and Theater (1,099) must draw holograms and hundreds of lamps. Navmesh is complete: 146 NAVM + 1 NAVI, all version 11, **0 errors**, the Villa's 3,310-triangle main island covering 99.9 % `[observed]`.

### 1.3 Quests (57 QUST)

Main line `[observed]`:

| FormID | EditorID | Name |
|---|---|---|
| `0x01005229` | `NVDLC01MQ00` | Sierra Madre Grand Opening! |
| `0x01000FBF` | `NVDLC01MQ01` | MQ01 Master Quest |
| `0x010139DF` / `E0` / `E1` | `NVDLC01MQ01a/b/c` | Find Collar 8: "Dog" / 14: Dean Domino / 12: Christine |
| `0x01013C69` | `NVDLC01MQ01d` | Return to the Fountain |
| `0x01000FC0` | `NVDLC01MQ02` | Trigger the Gala Event |
| `0x01013A3F` / `A40` / `A04` | `NVDLC01MQ02a/b/c` | Fires in the Sky / Strike Up the Band / Mixed Signals |
| `0x01000FC1` | `NVDLC01MQ03` | Heist of the Centuries |
| `0x01013A03` / `A43` / `A44` / `C18` | `NVDLC01MQ03a/b/c/d` | Put the Beast Down / Curtain Call at the Tampico / Last Luxuries / Wake Up the Sierra Madre |

Systems and companions: `NVDLC01BombCollarQuest` `0x01006E93`, `NVDLC01ToxicCloud` `0x0100C543`, `NVDLC01GlobalToxicDamage` `0x0100E882`, `NVDLC01HoloSupport` `0x01005DCB`, `NVDLC01HoloVendor` `0x010127AB`, `NVDLC01CasinoComps` `0x0100C4D4`, `NVDLC01ChipReward` `0x0101340D`, `NVDLC01Challenges` `0x010103B7`, `NVDLC01GalaEventQuest` `0x0100C10D`, `NVDLC01Ending` `0x0100ADBD`, `NVDLC01Intro` `0x01010A12`, `NVDLC01FountainStartSequence` `0x010118E2`, `NVDLC01Followers` `0x010012FD`, `NVDLC01DogDialogue` `0x01001304`, `NVDLC01ChristineDialogue` `0x01001303`, `NVDLC01DeanDialogue` `0x01001302`, `NVDLC01ElijahDialogue` `0x01001305`, `NVDLC01ClinicAutoDocQuest` `0x0100A4F6`, `NVDLC01WTSupport` `0x01009174`, plus five radio quests, three bark-timer quests and three transition/cutscene timers.

**20 quests are `Start game enabled`** `[observed]` — they run on every launch, even in the Mojave: `NVDLC01MQ00`, `BombCollarQuest`, `CasinoComps`, `Challenges`, `HoloSupport`, `HoloVendor`, `RadioSpeakers`, `RadioElijah`, `RadioCasino`, `RadioDeanMusic`, `RadioAMBMusic`, `Followers`, the four character dialogue quests (`Dog`, `Christine`, `Dean`, `Elijah`), `StarletDialogue`, `WTSupport`, `ArcadeGoodbye`, and the test quest `NVDLC01EnemyTest`. This matters for the first log after installing the DLC.

### 1.4 Dialogue

| Metric | Dead Money |
|---|---:|
| DIAL | 1,267 |
| INFO | 2,151 |
| Lines | 2,126 |
| Responses | 2,765 |
| Responses with a voice file | 2,729 (**98.7 %**) |
| Lines without responses | 0 |

`fnvtool voice coverage` `[observed]`. Comparison to the base game's 96.9 %: Dead Money is better voiced than the master. The missing 36 responses are not concentrated in one quest (none of the top 10 "most responses without sound" quests is Dead Money's).

### 1.5 Perks

16 new PERKs. The asked-about one:

| FormID | EditorID | Name | Data |
|---|---|---|---|
| `0x0100F216` | `NVDLC01InShiningArmor` | In Shining Armor | entry point **56** (DT defender), value **+5.0** (`EPFD` raw `00 00 A0 40`) |
| `0x0100F217` | `NVDLC01InShiningArmorEyewear` | — (hidden helper) | entry point 56, value **+2.0** (`00 00 00 40`) |

Conditions: two CTDAs at 20 and 70, plus `GetEquipped` and a weapon-skill test. The engine implements the functions the conditions use (`GetPermanentActorValue` `0x11EF`, `GetEquipped` `0x10B6`, `IsWeaponSkillType` `0x106D`) and entry point 56 (`crates/fnv-game/src/perks.rs:112`, `MODIFY_DAMAGE_THRESHOLD_DEFENDER`), and applies the `EPFD` float. `docs/handoff/perk-audit-2026-10-23.md` records it as "works". No gap found.

The rest: `NVDLC01AndStayBack` (0x0100F218), `NVDLC01HeavyWeight`, `NVDLC01Hobbler`, `NVDLC01JunkRounds`, `NVDLC01LightTouch`, `NVDLC01OldWorldGourmet`, `NVDLC01SierraMadreMartiniPerk`, `NVDLC01CoinOperator`, `NVDLC01GhostHunter`, `NVDLC01SignalInterference`, `NVDLC01UncleanLiving`, `NVDLC01ElijahLastWords`, `NVDLC01ElijahRamblings`, `NVDLC01InMyFootsteps`.

### 1.6 Weapons, armour, aid, ammo, items, keys

**WEAP (57, one of them a base-game override):** Holorifle `0x010092EF`, Automatic Rifle `0x0100A7A9`, Police Pistol `0x0100BBC2`, Cosmic Knife `0x0100BD09` (+ Clean `0x01012209`, Super-Heated `0x01010589`), Knife Spear `0x01000FBE`, Throwing Knife Spear `0x0100119E`, Bear Trap Fist `0x0100119D`, Demolition Charge `0x0101140B`, Gas Bomb `0x0100C45D`, Starlet's Hand Wraps `0x0100E8A4`, Hologram Beam `0x0100AD78` (Starlet variant `0x0100FDA7`), Gauss Rifle (Elijah, 6 condition tiers), 9mm Pistol (Dean, 5 tiers), Sawed-Off Shotgun (Christine, 6 tiers), Ghost knife/spear/fist tiers (1–50), Vault laser turret guns. `The Faderator` `0x01000800` (test weapon) is also present.

**ARMO (19, 3 ARMA):** Sierra Madre Armor/Helmet and Reinforced versions (`0x0100E3F0/1`, `0x010109F2/3`), Dead Money Jumpsuit `0x0100F3A4`, **Explosive Collar `0x01006E8F`** (BMDT biped slot **Choker**, 32768), Dean's Tuxedo/Glasses, Christine's Outfit, Assassin Suit, Father Elijah's Robes, Starlet/Vera outfits and the hologram outfits (worn by the holograms).

**ALCH (31):** Cloud Kiss Weak/Potent/Lethal (`0x01012F3D/3C/3E`), Ghost Sight `0x01012C38`, Ghost People Flesh `0x0100CDB1`, Sierra Madre Martini `0x01010395`, Pre-War Steak `0x01010A69`, plus 19 base-game food/drink overrides (irradiated variants).

**AMMO (14):** the twelve junk-round types (`Ammo10mmJunkRounds` … `Ammo50MGJunkRounds`), 9mm junk rounds, and `AmmoNVDLC01SmallEnergyCellHologram` for the hologram weapons.

**MISC (23):** Gold Bar `0x01013F71`, Complimentary Voucher `0x01013B3C`, Snow Globe `0x0100FE80`, seven holotapes (Dean's blackmail, Vera's audition and three songs, spliced tape), three journals/pages, three passes, Electric Box Fuse, Suites Security Password, Embalming Fluid, Ghost Harvester Remains `0x0100F2DD`, Cloud Residue jar, Vera's Partitures, Sierra Madre Martini.

**KEYM (21):** all the suite keys (P02–P06, Vera's), theater/backstage keys, clinic, police, cashier, foreman, maintenance/entertainer passes, emergency maintenance key.

**CHIP (1):** `NVDLC01SierraMadreChip` `0x01011236` — the casino's currency; **231 placed chips** in the Villa alone `[observed]`. **CSNO (1):** `SierraMadreCasinoData` `0x0100C4D6` — currency `0x01011236`, max winnings 10,000, 4 decks, slot reel stops `[2,2,2,2,2,2,2]`, 54 CCRD playing cards.

**RCPE (77):** the vending machine's recipes under `RCCT` **`NVDLC01VendingMachineRecipes` `0x010103A0`** (a *category*, not a subcategory). Example: `RecipeNVDLC01VendingStimpak` `0x010103A3` — 25 chips → 1 Stimpak; `RecipeNVDLC01VendingBuffout` — 25 chips → Buffout; the recipe DATA's category is `0x010103A0`, subcategory `0x0013E119` (base-game Aid), skill −1. The `[Return] …` recipes give chips back for gear; `RecipeNVDLC01FinalComp` gives free chips.

### 1.7 Creatures (77 CREA)

`[observed]` by base name: **20 Ghost**, 12 Ghost Harvester, 8 Ghost Seeker, 6 Ghost Trapper, **14 Hologram** (incl. 3 Starlet Holograms, 2 Hologram Vendors, Dean/Scarlet), 3 Radroach, 2 turrets (Mark II + Vault security), **Dog** `0x01001301`, **God** `0x0100E413`, `NVDLC01DogFake` `0x01013F65`, `NVDLC01CrSupermutantDogTest` `0x0100CDB2`, `AudioTemplateGhostSeeker`/`AudioTemplateHologram`, and the "Scare Harvester" test actor.

Ghost base `NVDLC01CrGhost` `0x01000BAD`: ACBS flags `Walks | PC Level Mult | No Low Level Processing` (no Essential, no Invulnerable, **no No Knockdowns**), health 50, Abomination, SCRI `0x01012267`, CSCR `0x01012177`, BPTD `0x01001AB5`.

Hologram template `NVDLC01CrHologramTemplate` `0x0100AD74`: ACBS flags **`Essential | Invulnerable | No Knockdowns | No VATS Melee | Can't Open Doors`**, health 100, three factions, seven SPLO effects, NIFZ `NVDLC01SecurityHolo.NIF` over `skeleton.nif`, BPTD `0x0100AD75`. The engine reads all three flags by name (`crates/fnv-game/src/data.rs:3405-3409`, schema bits 29/31 corrected against the GECK's ActorHasBaseFlag table) and refuses damage to invulnerable or ghost-flagged actors (`crates/fnv-game/src/combat.rs:360-362`).

**`BabyDeathclawDT` is not in Dead Money, and it is not a creature.** It is a **SPEL** `0x0012B893` in **FalloutNV.esm**, "Baby Deathclaw DT", an Ability spell with one effect: `Damage Threshold +5`, Self, duration 0. Its only consumer is `CrDeathClawBaby` `0x000E5850` ("Young Deathclaw"), which lists it in `SPLO`. A horde test that tried to *spawn* `BabyDeathclawDT` was feeding a spell form to a creature spawn; the spawnable creature is `CrDeathClawBaby` `0x000E5850` (or `QJDeathclawBaby` `0x000E601F`, "Deathclaw Baby"). Dead Money itself contains **no** CREA with "Deathclaw" in its EditorID or name.

### 1.8 Scripts and the "new functions"

Dead Money ships **347 SCPT** records (5 are base-game overrides) and **1,298 script units** (object, quest, effect, stage, INFO, PACK, TERM and perk units). `fnvtool script stubs` over `FalloutNV.esm + DeadMoney.esm`:

| | Base only | + Dead Money |
|---|---:|---:|
| Units | 11,485 | 12,783 (**+1,298**) |
| Stubs | 0 | 0 |
| Deliberate no-ops | 4 | 4 (`PurgeCellBuffers` 23, `SetRumble` 17, `SetSceneIsComplex` 2, `PreloadMagicEffect` 1) |
| Unhandled | 1 | 1 (`GetIsObjectType`, condition only) |
| `script coverage` opcodes | — | **392 used, 391 implemented, 51,498 calls, 0 failed** |

**Functions Dead Money introduces that the base game never calls** (diff of the per-opcode call counts `[observed]`), all implemented:

| Function | Opcode | Calls in DM |
|---|---|---:|
| `SetActorRefEssential` | `0x1273` | 22 |
| `IncrementScriptedChallenge` | `0x1275` | 45 |
| `AlwaysShowActorSubtitles` | `0x1277` | 16 |
| `GetAngle` | `0x1008` | 8 |
| `GetBroadcastState` | `0x11D4` | 6 |
| `IsActorRefEssential` | `0x1272` | 2 |
| `GetIsGhost` | `0x10ED` | 1 |
| `ForceRadioStationUpdate` | `0x122C` | 1 |

Notably, **no extender (NVSE) functions are used** by Dead Money's scripts: `ext scan` shows the vanilla family only. Dead Money was written for GECK 1.5.

`script sweep` (every quest stage, INFO, terminal and package result script run once, headless): 95 INFO, 92 PACK, 2 stage and 50 terminal scripts with call failures, but these are the empty-reference artefacts of the runner (e.g. `Activate: called on an empty reference` in the speaker-shutdown terminals `TERM 0x01006CAF…CB3`, whose scripts correctly begin `set linkedref to getlinkedref()` and need the terminal as calling ref). Only one real script error in the whole load order: `malformed expression: # values left on the stack` in two base-game INFOs, not Dead Money.

### 1.9 Archives

| Archive | Size | Files | Contents |
|---|---:|---:|---|
| `DeadMoney - Main.bsa` | 358.9 MB | 7,207 | 2,795 OGG, 2,558 LIP, 950 NIF, 709 DDS, 187 KF, 7 `.dlodsettings`, 1 `.psa` |
| `DeadMoney - Sounds.bsa` | 105.1 MB | 146 | 117 WAV, 25 OGG, **4 MP3** |

Both `bsa check` pass (version 104, flags 131, file flags 275). `nif coverage` over Main: **1,137 files, 43,817 blocks, 100 % decoded, 0 unknown, 0 re-encode mismatches**. `dds list`: 465 DXT1, 193 DXT5, 51 DXT3 — no exotic format. `nif textures` over the default VFS: **0 missing `nvdlc01` textures**. There are **no `menus\` or `.xml/.swf` files** in either archive: Dead Money's UI is entirely the base game's, so no menu-file merge is needed.

The 4 MP3s are `sound\songs\radionvdlc01\mus_dlc01_{american_swing,veratheme_01,dean}.mp3` plus `sound\fx\amb\~dlc01\ambnvdlc01radiospeakersound.mp3`; the same folder also ships the three `_mono.wav` variants (see §3.3).

---

## 2. What is behaviourally new, and whether the engine has it

| New behaviour | Engine systems it needs | Present? | Evidence |
|---|---|---|---|
| **Holograms** | CREA with `Essential + Invulnerable + No Knockdowns`; skinned NIFZ parts; `PlayMagicShaderVisuals` effect shader; script `SetActorAlpha` flicker; actor factions; pickpocket refusal; `SetDestroyed` on the emitter | **Yes (built, visuals unverified)** | `data.rs:3405`; `combat.rs:360`; status.md:71 "effect shaders' membranes … PlayMagicShaderVisuals and magic effects", status.md:72 "self-running transform controllers … holograms"; `script` SCPT `0x0100FDA6` (`SetActorAlpha` 0/1 flicker) and `0x01003512` (shader + `IgnoreCrime`) |
| **Explosive collars** | ARMO in the Choker slot + forced `EquipItem`; a start-game quest with a global timer and animation/beep state; object scripts on speakers that count the player in radius; message boxes; `PlaceAtMe` EXPL + `KillActor`; `SetRumble` (no-op) | **Partly — the timer model is right, the radius bookkeeping is fragile** | `functions/items.rs:148-190` (force equip, NoUnequip); `functions/objects.rs:94-105` (PlaceAtMe of EXPL explodes); `SCPT 0x01006E92` (collar quest) + `0x01006E8E` (speaker count); gap: `docs/handoff/mq-walkthrough-2026-10-27.md:350` |
| **Vending machines / chips** | `CHIP` item kind; `ShowRecipeMenu` with an RCCT category; RCPE ingredient/output parsing; the recipe conditions (`GetHasNote`); barter/container UIs | **Yes** | `crafting.rs` (`RecipeDef::from_raw`, `listed_under`); `functions/misc.rs:410-422`; `fnv-sim/src/inventory.rs:602` (`ItemKind::CasinoChip`); `SCPT 0x010103A1` / `0x01012501`; RCPE 77, CHIP refs 231 |
| **Casino / chips / comps** | CSNO + blackjack/roulette/slots; `GetCasinoWinningsLevel`; chip currency; bans; the comps quest's messages/vouchers | **Mostly — `GetCasinoWinningsLevel` semantics still "open"** | `casino.rs:99-140` (`add_earnings`, quarters); coverage.md:391 "open … whether cashing chips counts needs a capture"; `SCPT 0x0100C4CD` |
| **The Cloud / haze** | Placed model particle systems (NiPSys with spawn/rotation/gravity/planar collider); IMAD apply/remove; per-world weather (`SetWeather`); scripted `DamageActorValue health`; hardcore gate; poison screen effect | **Yes (looks unverified)** | status.md:71 particles (1,920 placed references); `particles.rs` gravity/planar collider readers; `SCPT 0x0100C544` (trigger), `0x0100C542` (damage), `0x0100E883` (global toxic, 20 s quest delay), `0x0100AE72` (vista weather volume); WTHR 8 / IMAD 18 / IMGS 7 |
| **Speaker/radio puzzles** | TACT talking activators; `SetBroadcastState`/`GetBroadcastState`/`ForceRadioStationUpdate`; radio programmes with dialogue; `GetLinkedRef` chains; `SetDestroyed`/`IsAnimPlaying(forward)` on ACTIs; distance checks; terminals that shut speakers down | **Yes** | `radio.rs` module notes; `SCPT 0x01006E8E` (speaker), `0x01011F4D` (`SetBroadcastState`), `0x010062B1` (`ForceRadioStationUpdate`); `TERM 0x01006CAF…CB3` item scripts |
| **Ghost people dismemberment-on-death** | `KillActor <ref> <limb>`; BPTD severable/explodable parts; essential knockout; `IsLimbGone`, `IsInCriticalStage`, `GetKnockedState`, `IsAnimPlaying`; `OnHit` (attacker as subject); script-set essential | **Yes (built, one semantic seam)** | `functions/actor.rs:498-517`; `fighting.rs:118-205`; `combat.rs:692-703`; BPTD `0x01001AB5` (all parts `Severable | Explodable`, 100 % explode chance); `SCPT 0x01012267`; status.md:89 "KillActor's limb … Not built: pinned limbs" |

### 2.1 Holograms

The data is unambiguous: the template is `Essential | Invulnerable | No Knockdowns`, wears a hologram outfit, and carries seven spell effects. The engine reads `Invulnerable` and `No Knockdowns` by name and excludes protected actors from damage before any health is subtracted, so the "shoot it and nothing happens" core works. The *look* is three stacked effects: a shader (`PlayMagicShaderVisuals 0x01001118`), an emissive/alpha material on the skinned body, and a script that toggles `SetActorAlpha 0/1` on random timers (`SCPT 0x0100FDA6`). All three exist; the flicker granularity is 0.005–0.06 s and only the visual lane can judge it.

The emitter "repair" minigame (`SCPT 0x01007404`, `0x01013781`) is a message box with two buttons + `GetButtonPressed`, a Repair-skill gate (25/50/75/100), `PlayGroup forward`, `SetDestroyed 1`, then `Disable` on the linked hologram. `GetButtonPressed` returns the pressed index of the owner's box (`functions/misc.rs:82-91`), and `SetDestroyed` sets the ref flag the destruction-stage renderer reads. This should work; it is a good screenshot/script test.

### 2.2 Collars

The collar is not a per-frame engine effect; it is a **quest script with a 0.1 s delay** (`NVDLC01BombCollarQuest` `0x01006E93`, `SCPT 0x01006E92`). It reads the global `NVDLC01Collars` `0x0100BFBA` and returns when 0. It runs only while the player's cell keeps the speakers' object scripts alive: each speaker (`SCPT 0x01006E8E`) calls `GetDistance player`, and while within `iRadius` (512 or 768) it increments `NVDLC01BombCollarQuest.iNumRadii`. The quest script:

```
if iNumRadii == 0 && rDeadFollower == 0
    if fCollarTimer > 0
        ... beep, fCollarTimer -= GetSecondsPassed ...
    elseif fCollarTimer <= 0
        player.PlaceAtMe NVDLC01BombCollarExplosion
        player.KillActor player 1
    endif
elseif iNumRadii == 0 || rDeadFollower == 1
    set fCollarTimer to NVDLC01RadiusTimer      ; reset while nobody is in range
endif
```

So the whole mechanic is `iNumRadii > 0`. That is the seam in §3.1.

### 2.3 Vending machines and chips

The vending machine is an ACTI (`NVDLC01VendingArtDeco` `0x0100ABEC`, script `0x010103A1`) that calls `player.ShowRecipeMenu 0x010103A0`. `0x010103A0` is an **RCCT category** ("Sierra Madre Vending Machine"), and the 77 RCPE records carry it as their DATA category. The engine's `show_recipe_menu` accepts any RCCT and lists recipes whose category *or* subcategory matches (`RecipeDef::listed_under`), and `RecipeDef::from_raw` reads `DATA` at the offsets this data uses (verified against the raw `-1, 0, 0x010103A0, 0x0013E119`). Ingredient quantities pair with the preceding `RCIL`; a Stimpak costs 25 `CHIP`. The chip is a first-class item kind (`ItemKind::CasinoChip`), so the crafting spend path is ordinary inventory.

The "off" machine (`NVDLC01VendingArtDecoOFF` `0x01012500`, script `0x01012501`) is a Repair-50 message-box repair, then `PlayGroup idle`, `SetDestroyed 1`? no — it enables its linked light, `RewardXP 50`, and sets `bActivated`, after which activation opens the same recipe category. All functions present.

### 2.4 The Cloud

Three layers, all present but only one is testable headlessly:

1. **Visual**: placed STATs `NVDLC01ToxicCloudL1024`/`L512` (e.g. at −6741,11477,1056 and −10464,8112,1008 in the Villa) whose NIF is a `NiParticleSystem` with `NiPSysSpawnModifier`, `NiPSysRotationModifier`, `NiPSysGravityModifier`, `NiPSysPositionModifier` and a `NiPSysPlanarCollider`. The engine's placed-particle reader understands these (status.md:71).
2. **Damage**: `NVDLC01ToxicCloudTrigger` ACTIs enter/leave a trigger; `SCPT 0x0100C544` sets `iHealthDamage = base health / 40`, `fTimer = 1` (5 s with Dean hired), applies `NVDLC01ToxicCloudStartISFX`, changes the weather, starts `NVDLC01ToxicCloud`; its `SCPT 0x0100C542` subtracts health each `fTimer`. The engine has `DamageActorValue`, quest delay 0.5 s, and IMAD.
3. **Hardcore ambient**: `NVDLC01GlobalToxicDamage` (quest delay **20 s**) does 3 health inside the seven region worldspaces when `IsHardcore()`. Non-hardcore games correctly get nothing from this layer.

### 2.5 Speaker/radio and the "puzzle"

Two different things share the word "speaker":

- **Radio broadcasts**: the five radio quests (`NVDLC01RadioDog/Christine/Dean/Elijah/Casino`) gate dialogue with `GetIsID(station)`; triggers call `SetBroadcastState 1/0` on the station ref; `GetBroadcastState` reads the state; `ForceRadioStationUpdate` is a no-op by design because this engine checks radios each frame. The DLC's only calls to these functions are here, and all are implemented.
- **Collar speakers**: `NVDLC01SpeakerINV/INVOff/Dest` ACTIs with `SCPT 0x01006E8E`; six speaker-shutdown terminals (`NVDLC01SpeakerShutdownTermWALL0Unlocked/VeryEasy/Easy/…`) whose item scripts do `linkedref.SetDestroyed 0`, `linkedref.Activate player 1` if `IsAnimPlaying(forward) == 0`, then `linkedref.SetDestroyed 1`. These are the "turn the speakers off" puzzle. The scripts are well-formed; the headless sweep only fails them because it runs terminal item scripts with no calling reference.

So the *puzzle logic* is there; its dependence on the same `iNumRadii` counter is the risk.

### 2.6 Ghost people

The rule is in `SCPT 0x01012267` on every ghost. On load, a ghost without the **Ghost Hunter** perk (`0x0101039A`) is made essential (`SetActorRefEssential 1`). Every GameMode tick it clears essential again, then tests, in order, `IsInCriticalStage(GooStart/Disintegrate…)`, `PerceptionCondition <= 0`, `RightAttackCondition <= 0`, `LeftAttackCondition <= 0`, `RightMobilityCondition <= 0`, `LeftMobilityCondition <= 0`, `EnduranceCondition <= 0`, `IsLimbGone 0 12`, and only then the downed branch (`IsAnimPlaying() == 0` → set all conditions to 10, essential 0, `nDeadState = 2`). The first matching branch calls `KillActor self <part>`, and the body part data (`0x01001AB5`) makes every part `Severable | Explodable` at 100 %. The engine's `KillActor` queues a `Dismember` request for the named location only after the actor is dead (`functions/actor.rs:506-514`), and `IsLimbGone`/`GetKillingBlowLimb` read the per-ref set. If the hit lands while the ghost is still essential, the same call is a knockout, not a kill — that is the seam in §3.4.

---

## 3. Top 5 likely missing or wrong

Severity: **A** breaks the DLC's core loop or lets the player skip it, **B** visibly/audibly wrong, **C** detail. Confidence: **high** = code+data prove it, **medium** = code+data suggest it and a capture settles it, **low** = hypothesis.

### 3.1 A — The collar's speaker radius is maintained only by loaded object scripts

**What.** `NVDLC01BombCollarQuest` counts speakers in range through `iNumRadii`, which only the speakers' own GameMode blocks (`SCPT 0x01006E8E`) increment and decrement. `docs/handoff/mq-walkthrough-2026-10-27.md:350` already records: "MoveTo travel leaves Dead Money's collar radios counting the player in range (their check runs only while their cell is loaded)." Two failures follow from that: if a speaker unloads while the player is inside its radius, its decrement never runs, so `iNumRadii` stays > 0 and the collar counts down in the next area; if the player leaves all speakers behind before any increment, the count stays 0 and the collar is silent where it should be ticking. The quest resets `fCollarTimer` every run whenever `iNumRadii == 0`, so a lost increment is silent, while a lost decrement is fatal.

Our own headless run reproduced the shape: starting the quest and even `go_to_cell NVDLC01fountain`/`NVDLC01Casino` leaves `iNumRadii = 0` and `fCollarTimer = 10` (the reset branch), because the runner does not execute the placed speakers' object scripts. A run that wrote `iNumRadii` and waited produced `bBoom = 1` — the explosion branch is exercised, though the runner's variable write and accelerated ticks make the timing unusable as a measurement. So the timer/explosion half is built; the *count* half is where cell streaming and `MoveTo` bite.

**Why it matters.** The collar is the DLC's tension mechanic. The failure modes are (a) no beeps/timer after a transition, (b) a reset timer that never counts when the player *is* near a speaker whose cell isn't loaded, (c) detonation in a cell with no speakers because a stale count survived. Any of these is a core-loop break.

**How a test proves it.**
- **Headless (safe, no GPU):** an actions file that sets `NVDLC01Collars = 1`, starts `NVDLC01BombCollarQuest`, `go_to_cell NVDLC01fountain`, waits, and `get_quest` `var.iNumRadii` / `var.fCollarTimer`. It must stay 0/10 — not a bug by itself, but it proves the dependency and gives a baseline.
- **In-game (needs the GPU lane):** `--play --cell NVDLC01fountain --pos -10338,9887,1024`, walk within 512 units of `NVDLC01SpeakerINVOff` `0x010109F8` (−9823.9,9743.4,1410.7), confirm `iNumRadii` > 0 (log or console `GetQuestVariable NVDLC01BombCollarQuest iNumRadii`) and the beep; then `coc NVDLC01Casino` (or walk through the lobby door) and read it again. Expected in the original: 0 and no beep in the Casino. A stale 1–3 is the bug. Repeat the other way: stand in range, then move far away in the same worldspace without crossing a load door.

**Fix direction** (not attempted; read-only): keep a per-reference "was in radius" set in the game state and recompute the count for all placed DM speakers when the player's cell changes, or run the speaker scripts for the whole DM worldspace while the player is in it.

### 3.2 A/B — Fast travel is refused from interiors by the CELL flag only; Dead Money's interiors have no such flag

**What.** `engine/nvf-play/src/pipboy/data/travel.rs:279-283` computes `place` as:

```rust
let place = match location.interior {
    Some(c) => world.index.cells.get(&c).is_some_and(|c| c.data_flags & CELL_NO_TRAVEL != 0),
    None => read::world_flags(...) & WORLD_NO_TRAVEL != 0,
};
```

`crates/fnv-game/src/nvse_showoff5.rs:159-165` does the same for `GetPCCanFastTravel`. None of Dead Money's **25 interior CELLs** has bit 2 "Can't Travel From Here" `[observed: every interior DATA value is 1, 3, 33, 35 or 129 — no 4 bit]`. All eight flagged Dead Money worldspaces *are* `Can't Fast Travel`, but an interior has no world, so the world flag is never consulted. Result: from inside the Sierra Madre Casino/Vault/Suites the Pip-Boy map should allow fast travel to Goodsprings, skipping the DLC. `[inference]` The original refuses; in FNV the Sierra Madre is a one-way trip and the map's "You cannot fast travel from here" is the expected message. A capture is the missing piece (the coverage doc does not record one).

**How a test proves it.** `--play --cell NVDLC01Casino --pos 1544,1552,5680`, open the Pip-Boy world map, select Goodsprings. Watch the log:

```
fast travel: asks "Do you want to travel to Goodsprings?" (…)
fast travel: to … (Goodsprings) refused (Place); the box says "You cannot fast travel from here."
```

vs. actually travelling. The same probe in `NVDLC01Vault` and from the Villa exterior (control: the exterior must refuse). If the Casino travels, the fix is to derive the place flag from the *worldspace the interior belongs to* — Dead Money's interiors are logically in the Villa — or to set the CELL flag on its 25 interiors. The latter is a data edit, not an engine change; the original's data does not set it, so the rule must be "an interior inherits the world it is entered from" or a script disables travel.

### 3.3 B — Two audio data forms the engine mishandles

**What.**
1. `engine/nvf-play/src/sfx.rs:1103-1113`: `is_sound_file` accepts only `.wav` and `.ogg`; anything else is treated as a *folder* (`folder_of` appends `\`). Five Dead Money SOUNs name an `.mp3` directly `[observed]`:

| SOUN | File |
|---|---|
| `0x01012F8D` `AMBNVDLC01RadioSpeakerSound` | `fx\amb\~dlc01\ambnvdlc01radiospeakersound.mp3` |
| `0x01012875` | `songs\radionvdlc01\mus_dlc01_dean.mp3` |
| `0x01012640` | `songs\radionv\mus_somethings_gotta_give.mp3` |
| `0x0101263E` | `songs\radionvdlc01\mus_dlc01_veratheme_01.mp3` |
| `0x0101263D` | `songs\radionvdlc01\mus_dlc01_american_swing.mp3` |

The three songs are radio *responses* and are played by the radio subsystem (which decodes MP3 with rodio). No Dead Money script references `0x01012F8D`; if any ambient/loop record does play it, it goes through `sfx`, where the path is mangled into a nonexistent folder and `sfx: …: no file for …` is logged (`sfx.rs:1189`). It is a latent bug in any add-on that names an MP3 sound rather than a folder.
2. `engine/nvf-play/src/radio.rs:514-524`: `receiver_file` looks only for `_mono.ogg` beside a `.mp3`/`.wav`. Dead Money ships `mus_dlc01_{dean,veratheme_01,american_swing}_mono.**wav**`, not `_mono.ogg` `[observed: DeadMoney - Sounds.bsa]`. So the receivers play the stereo MP3 where the original plays the mono WAV. The song is audible, just not the intended asset (and a 3D receiver of a stereo file is panned as a point source, which may collapse).

**How a test proves it.** Unit tests, no game: `receiver_file("sound\\songs\\radionvdlc01\\mus_dlc01_dean.mp3", |p| p.ends_with("_mono.wav"))` should return the mono file; and `is_sound_file("…mp3")` should be true (or `folder_of` should return `None` for a path with an extension). In-game: tune the Pip-Boy to the Sierra Madre station in the Villa and look for `radio: … the sound's file … is not in the archives` (`radio.rs:581`) or `sfx: …: no file for …`.

### 3.4 B/C — Ghost people: kill vs knockout, and the parts of dismemberment that are not built

**What.** The ghost's script toggles essential every tick and only calls `KillActor self <part>` *after* clearing it. The engine's `kill_actor` (`crates/fnv-game/src/functions/actor.rs:498-517`) first checks `essential(g, r)` and, for an essential actor, **knocks it out** (`knock_out`) and returns — it never reaches `g.kill()` or the `Dismember` request. So a `KillActor` that lands in the window where the ghost is essential (the frame after OnLoad, or after a script has just re-set essential) converts the intended gib into a knockout, and the ghost gets up with health restored (`unconscious.rs:begin_getting_up` restores `ESSENTIAL_UP_HEALTH`). In addition, `status.md:89` still marks **pinned limbs not built**, the spear/knife-thrower's signature effect; and small blast/NPC-melee edge cases were only added 2026-10-25. The core—`KillActor` limb → `Dismember` with severable/explodable BPTD—is built.

**How a test proves it.** In-game at the Tampico (`--play --cell NVDLC01Theater --pos 2058,2032,7360`) where the holograms fight ghosts, or by `player.PlaceAtMe NVDLC01CrGhostHarvester 1` at the fountain, then cripple one leg with a low-damage weapon. Watch for:

```
dismember: NVDLC01CrGhostHarvester … Left Leg 1: severed/exploded (…)
combat: … knocked out (essential)
knockout: … gets up (essential knockout over)
```

A ghost that only ever logs "knocked out" and "gets up" is the bug. A ghost that dies with a normal death (no dismember line) when it should gib is the other half. Headless: `get_ref` on a placed ghost after `KillActor <ref> 5` — `dead` must be true and `IsLimbGone` 1 for that part; but the runner cannot run the ghost's GameMode, so only the engine-level `kill`/`dismember` can be tested there.

### 3.5 C — Two worldspace flags Dead Money depends on are unread

**What.** All eight playable Dead Money worldspaces are `Small World`; `NVDLC01WestTownN` and `NVDLC01WestTownS` are also **`Don't Allow NPC Fall Damage`** `[observed]`. The only WRLD DATA reads found in the source are bit 1 (`Can't Fast Travel`) in the two fast-travel checks; `grep` finds no reader for bit 0 or bit 6 (`crates/fnv-world/src`, `crates/fnv-game/src`). The original uses the fall-damage bit so that followers, ghosts and the player's companions can fall from Puesta del Sol's roofs without dying. In NVForever they take ordinary NPC fall damage.

**How a test proves it.** `--play --world NVDLC01WestTownN --cell WestTown` with a follower (or `PlaceAtMe` a raider) on a roof, push it off, and compare health with the same fall in `NVDLC01Villa` (where the bit is clear). Or a unit test on the world flag reader: `world_flags & (1 << 6)` should be exposed and consulted by the falling code. Low severity, easy to fix once the bit is plumbed.

### Also worth watching (not top 5)

- **`GetCasinoWinningsLevel`** is "open" in `docs/design/script-function-coverage.md:391` (whether cashing chips or slots count). The Sierra Madre comps quest (`NVDLC01CasinoComps`) gives vouchers at levels 1–4 (2,500/5,000/7,500/10,000 of the 10,000 max). The engine's `winnings_level` uses quarters of max `[hypothesis]`. If the original's thresholds differ, the vouchers arrive at the wrong time. Test: play to 2,500 chips at a Sierra Madre slot/blackjack table and watch `NVDLC01CasinoComps` `bSmall`.
- **`setrumble` is deliberately a no-op** (`script-stubs.md`), so the collar's controller pulse is absent; audio still carries the warning.
- **`GetIsObjectType`** is listed by `script stubs` as unregistered for conditions, but the coverage table says `match`; the single condition use is in the base game, not Dead Money.
- **`nearest add-on emitters served first`** (particles): the Cloud is a handful of huge 1024-unit emitters; if the budget drops the nearest first, a far Villa vista may lose the haze. Check screenshots at 50–100 m and 300 m.
- **`Small World`** otherwise affects map scaling/LOD, not the play loop.

---

## 4. Test plan

Everything in **A** and **C** is safe on this machine without a player and without the GPU lane. **B** needs the orchestrator's `nvforever` run (the binary is not built here; docs use `engine/target/release/nvforever`). Nothing here builds or launches anything from this session.

```bash
DATA="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
REPO="/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf"
cd "$REPO"
```

### A. Read-only data checks (safe, no player, no GPU)

```bash
# counts, header, archives
./target/release/fnvtool esm header "$DATA/DeadMoney.esm"
./target/release/fnvtool esm stats "$DATA/DeadMoney.esm"
./target/release/fnvtool bsa check "$DATA/DeadMoney - Main.bsa"
./target/release/fnvtool bsa check "$DATA/DeadMoney - Sounds.bsa"

# worlds, cells, refs (the named exteriors and the 25 interiors)
./target/release/fnvtool world list  --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm
./target/release/fnvtool world cells --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm
./target/release/fnvtool world refs  --schema schemas/fnv --cell NVDLC01fountain "$DATA" FalloutNV.esm DeadMoney.esm
./target/release/fnvtool world refs  --schema schemas/fnv --cell NVDLC01Casino   "$DATA" FalloutNV.esm DeadMoney.esm

# script health: 0 stubs, 1 unhandled condition, 392 opcodes
./target/release/fnvtool script stubs --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm
./target/release/fnvtool script coverage --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm

# the collar / speaker / ghost scripts by FormID
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm --form 0x01006E92  # bomb collar quest
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm --form 0x01006E8E  # collar speaker
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm --form 0x01012267  # ghost
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm --form 0x010103A1  # vending machine
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm --form 0x0100C544  # cloud trigger

# assets
./target/release/fnvtool nif coverage --schema schemas/nif "$DATA/DeadMoney - Main.bsa"
./target/release/fnvtool dds list     "$DATA/DeadMoney - Main.bsa"
./target/release/fnvtool voice coverage "$DATA" FalloutNV.esm DeadMoney.esm
```

### B. Viewer runs — safe without a player (explorer, free camera)

Add `--no-actors` for a pure asset check, `--no-npc-packages` to freeze AI, `--hour` to set the light, `--size 1280x720 --screenshot <png>` for a frame. Without `--play` there is no player, so scripts that need `PlayerRef` stay idle; the camera is free (W/A/S/D, Q/E, shift, right-drag look). These exercise geometry, textures, lighting, particles and the map:

| What to look at | Command (after `--data "$DATA"`) |
|---|---|
| Villa arrival plaza, day | `--world NVDLC01Villa --cell NVDLC01fountain --pos -10338,9887,1024 --hour 12 --screenshot dm-fountain.png` |
| Villa, night + lamps | same, `--hour 22` |
| Puesta del Sol North street + Cloud | `--world NVDLC01WestTownN --cell WestTown --pos 4000,352,1024 --hour 12` |
| Salida del Sol South, the Cloud over the plaza | `--world NVDLC01EastTownS --cell NVDLC01ETSouth --pos 525,-2135,1024` |
| Sierra Madre Casino interior | `--cell NVDLC01Casino --pos 1544,1552,5680` |
| Sierra Madre Lobby | `--cell NVDLC01Lobby --pos 2928,2424,7040` |
| The Tampico (holograms) | `--cell NVDLC01Theater --pos 2058,2032,7360` |
| Executive Suites | `--cell NVDLC01Suites --pos -128,424,0` |
| The Vault (2,115 refs, budget probe) | `--cell NVDLC01Vault --pos 756,284,10235 --log-frame-times 10` |
| Gala switching station (1,129 refs) | `--cell NVDLC01Gala02 --pos 7857.5,6366.8,8032` |
| Villa Police Station | `--cell NVDLC01PoliceStation --pos 3205.9,-1777.0,19842.1` |
| Narration room (slideshow cell) | `--cell NVDLC01Slideshow --pos 2622,288,10112` |
| Cloud up close (test cell) | `--cell NVDLC01ToxicCloudTest` (83 refs) |

What to look for: the Cloud as a dense, animated, red-brown haze with soft edges (not a flat plane, not missing); holograms as translucent, flickering, emissive figures with visible outfits and a beam weapon; the collar speakers as modelled boxes on walls; the Villa's fog colour and sun dimmer (the 2026-10-23 audit fixed the darkness; Puesta del Sol was still greenish). Use `--sun-shadows` only for a comparison pass.

### C. Headless script runs — safe, no player, no GPU

`fnvtool script run` starts from the new-game state and applies an actions file. Three useful probes, all made already:

```bash
# 1. The collar quest starts (20 start-game quests include it) and parks at fCollarTimer=10
#    because iNumRadii is 0. This proves the "no speakers -> reset" branch.
# 2. Setting iNumRadii directly runs the timer to bBoom=1 (the explosion + KillActor path).
# 3. go_to_cell NVDLC01fountain / NVDLC01Casino leaves iNumRadii 0.
./target/release/fnvtool script run --schema schemas/fnv "$DATA" FalloutNV.esm DeadMoney.esm \
  --actions /private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/tmp/dm-collar4.json
```

A minimal actions file (for the collar, matching the run above):

```json
{"format": "fnv.script.actions/1", "seed": 0, "frame_seconds": 0.016666666666666666,
 "title": "Dead Money collar", "given": [{"kind": "global", "name": "NVDLC01Collars", "value": 1}],
 "actions": [
  {"op": "set_quest_var", "quest": "NVDLC01BombCollarQuest", "var": "inumradii", "value": 1},
  {"op": "sample_var", "quest": "NVDLC01BombCollarQuest", "var": "fcollartimer", "frames": 120, "runs": 6, "label": "timer"},
  {"op": "get_quest", "quest": "NVDLC01BombCollarQuest", "label": "after", "fields": ["var.inumradii","var.fcollartimer","var.ftimetonextbeep","var.bboom"]}
 ]}
```

Caveat `[observed]`: the runner's quest ticks are not wall-clock (the collar's 10 s ran out inside an 11-frame action), so read `bboom`/ordering, not seconds. Also, **the runner does not execute placed references' object scripts**, which is why `iNumRadii` cannot be produced headlessly; that is the same limitation that makes §3.1 a live-engine test.

Other headless probes worth adding: `quest sweep` for the soft-lock shapes (126 control holds, 53 script-opened doors), `script sweep` for result-script errors, and `nav graph` for the West Town's 447-triangle detached island.

### D. Player runs — need the GPU lane/orchestrator

Do these in order; each isolates one of §3.

1. **Scripted cross-world `MoveTo`** — `--play --cell SLBoSBunkerINT` (base cell `0x001555FD`, no COC marker; use `--pos 1455.3,2279.9,14193.2`). The start-game `NVDLC01MQ00` must move the player to `NVDLC01BunkerExitMarker` `0x01013419` (66478.8,−21430.1,3250.7, WastelandNV) and lock `SLBoSBunkerEntranceRef` (`0x001558AB`). Log: a cell/world change immediately, no `MoveTo` error. Separately, once `RNVTARef` `0x0014DF03` is enabled (the Sierra Madre gate script `0x01011DB2` does it), the same quest runs a 30 s timer, then sets `NVDLC01MQ00` stage 10, enables `NVDLC01RadioStationRef` `0x010062B4`, calls `ForceRadioStationUpdate` and `ResetPipboyManager` — a clean test of the four new-ish functions.
2. **Intro / equipment confiscation** — `--play --cell NVDLC01fountain --pos -10338,9887,1024`. The fountain trigger (`SCPT 0x0100C59E`) needs `NVDLC01MQ00` stage 10; if it fires, look for `player.RemoveAllItems 0x0100EFCC`, `DisablePlayerControls 1…`, `SayTo` chain from `NVDLC01Narrator` (15 lines), and the slideshow cell move to `0x01010A0C`.
3. **Collar** — in the Villa, `setstage NVDLC01MQ01 5` (console) equips the jumpsuit + collar (`EquipItem … 1 1`), then the test in §3.1: `iNumRadii` near `0x010109F8` vs after `coc NVDLC01Casino`. Also destroy a speaker (or use its terminal) and confirm the count drops.
4. **Fast travel** — §3.2, from `NVDLC01Casino`, `NVDLC01Vault`, and the Villa exterior (control).
5. **Ghosts** — §3.4 at the Tampico or by `PlaceAtMe NVDLC01CrGhostHarvester 1`; cripple a leg, watch `dismember`/`knockout` lines.
6. **Vending/casino** — in the Casino or Suites, activate a vending machine with ≥25 chips; `ShowRecipeMenu 0x010103A0` must list Stimpak/Buffout/etc. with 25-chip costs; then play a slot/blackjack table and check `NVDLC01CasinoComps` levels. Watch for `ShowRecipeMenu` "not a recipe category" errors.
7. **Holograms** — the Tampico show and the emitter repair: shoot a hologram (no damage, no death), kill/repair an emitter (message + button 1 at the right Repair), and confirm the linked hologram disables.
8. **Radio** — tune the Pip-Boy to the Sierra Madre station; watch for the mono-file warning (§3.3) and that the three songs play.

**Log lines to watch** (exact text from the source):

| Line | Meaning |
|---|---|
| `sound not loaded: <path>: …` / `sfx: <name>: no file for …` | a SOUN's file/folder did not resolve (§3.3) |
| `radio: <info>: the sound's file … is not in the archives` | a song response's file missing |
| `fast travel: to … refused (Place); the box says …` | the place flag fired (§3.2 positive control) |
| `fast travel: to … : arrive at …` | travel happened where it should have been refused (§3.2 failure) |
| `dismember: <ref> <part>: severed/exploded (…)` | ghost gib worked |
| `combat: … knocked out (essential)` / `knockout: … gets up` | a `KillActor` became a knockout (§3.4) |
| `script error` / `unknown function` / `… is not a recipe category` | a script/function gap |
| `archive skipped` / `archive damaged` | a BSA failed to mount |
| `cells loaded in … refs drawn <n>` | streaming population for the 2,115-ref Vault |

---

## Appendix — how this was read (for reproduction)

```
fnvtool esm stats/header/inventory/coverage/loadorder  DeadMoney.esm
fnvtool world list/cells/refs/check  (FalloutNV.esm DeadMoney.esm)
fnvtool script stubs/coverage/units/decompile/sweep  (8.9 MB of canonical script text)
fnvtool script run  (actions: collar quest, globals, go_to_cell, sample_var)
fnvtool bsa list/check, dds list, nif coverage, nif decode --path
fnvtool voice coverage, nav survey/graph, quest sweep
grep of crates/fnv-game/src, crates/fnv-sim/src, crates/fnv-world/src, engine/nvf-play/src,
docs/status.md, docs/outstanding.md, docs/design/script-function-coverage.md,
docs/handoff/mq-walkthrough-2026-10-27.md, docs/handoff/fx-lighting-audit-2026-10-23.md
```

Limits of the method: form counts and decode are exact; the engine behaviour claims are code-reading, not measured frames. The GPU lane's log and screenshots are the missing half for the two "A" items (collar radius, fast travel) and for every visual claim (Cloud, holograms, lighting).

**Open questions for the owner**

1. Is fast travel from a Dead Money interior refused in the original? (A capture from the Casino map settles §3.2.)
2. Does the original count a speaker that unloads while in range, or does it reset the collar on a cell change? (Settles the *expected* behaviour behind §3.1.)
3. Are the Sierra Madre comps thresholds quarters of max winnings, or the values in the quest's stages? (`GetCasinoWinningsLevel` is the only "open" function the DLC's scripts read.)
