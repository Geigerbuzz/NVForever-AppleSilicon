# DLC audit — Courier's Stash (Classic / Mercenary / Tribal / Caravan packs)

**Scope.** The four pre-order pack masters that make up *Courier's Stash*:
`ClassicPack.esm`, `MercenaryPack.esm`, `TribalPack.esm`, `CaravanPack.esm`.
Read-only audit of `/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data`
against the NVForever tree at `…/T/opencode/nvf`, using `fnvtool 0.7.0` and source reading.
**No builds and no game launches were made; no game data was copied; no tracked files were
edited.** Tags follow `CLAUDE.md`: `[observed]` = read in the data/tool output or the repo;
`[inference]` = a reading not confirmed by a run; `[documented]` = cited repo doc.

**Headline.** These four masters are tiny (38 records total), entirely clean to the parser,
and — the load-order point that matters — **every record they define lives in
FalloutNV.esm's FormID space (top byte `00`), not in their own**. The engine must accept
"injected" forms; it does, and all 9 pack item bases reach the simulation layer. The
start-up delivery is not a container and not a scene: it is four start-game-enabled quest
scripts that each show one OK box and `AddItem` into the player, gated by four flags on the
base-game quest `VDLCPackQuest`. All four boxes appear (one at a time), not one. The main
risk is not the data but **coverage**: the smoke test that touches them is aggregate, and the
canteen's periodic behaviour is untested and undocumented.

---

## 1. Data inventory

### 1.1 The four masters

| Master | File size | TES4 `num_records` | Real records (excl. TES4) | Groups | Types present | Author / version |
|---|---:|---:|---:|---:|---|---|
| `ClassicPack.esm` | 6,523 | 28 | 19 | 9 | TXST 1, SCPT 2, SPEL 1, ARMO 1, MISC 1, STAT 8, WEAP 1, QUST 2, MESG 2 | `jfader` / 1.32 |
| `MercenaryPack.esm` | 3,064 | 14 | 7 | 7 | TXST 1, SCPT 1, ARMO 1, STAT 1, WEAP 1, QUST 1, MESG 1 | `jfader` / 1.32 |
| `TribalPack.esm` | 2,323 | 10 | 5 | 5 | SCPT 1, ARMO 1, WEAP 1, QUST 1, MESG 1 | `jfader` / 1.32 |
| `CaravanPack.esm` | 3,007 | 14 | 7 | 7 | TXST 1, SCPT 1, ARMO 1, STAT 1, WEAP 1, QUST 1, MESG 1 | `jfader` / 1.32 |

[observed: `fnvtool esm stats`/`header`/`inventory` on each file; `hedr_num_records` =
records + groups − 1 in every case and `hedr_matches_records_plus_groups_minus_one` is true.]

All four: `is_master = true`, `flags = 1`, `version 1.32`, one master — **`FalloutNV.esm` only**;
`overridden_forms = 0`; no compressed records; no deleted records; no ONAM entries.
`next_object_id` is `0xFF000800` in all four (an own-file `0xFF` marker with a low id of
0x800); the loader never consults it — only the editor writer does
(`crates/fnv-esm/src/edit.rs:398`) [observed].

**Record types that are *absent*:** no `SCEN`, no `CONT`, no `CELL`/`REFR`/`ACHR`, no `LVLI`,
no `COBJ`, no `DIAL`/`INFO`, no `TERM`. There is nothing here that the engine has no code for.

### 1.2 The item records each pack adds

Nine **new item bases**; the other ten items come from FalloutNV.esm. Counts are the
`AddItem` calls in the pack scripts (Appendix B).

| Pack | New form | Type | EditorID | Full name | Key stats [observed: `sim items`, `combat weapon`] | Units given |
|---|---|---|---|---|---|---:|
| Classic | `0x001735D1` | ARMO | `PreordArmorVault13Armored` | Armored Vault 13 Jumpsuit | DT 8, weight 15, value 70, health 100, Upper Body | 1 |
| Classic | `0x001735D2` | MISC | `PreordVaultCanteen` | Vault 13 Canteen | value 2, weight 1; carries the heal effect below | 1 |
| Classic | `0x001735D4` | WEAP | `WeapPreord10mmPistol` | Weathered 10mm Pistol | 24 dmg, clip 12, value 1200, ammo list `AmmoList10mm` `0x001537E6` | 1 |
| Classic | `0x00004241` | AMMO | `Ammo10mm` (base) | 10mm Round | — | 50 |
| Classic | `0x00015169` | ALCH | `Stimpak` (base) | Stimpak | — | 5 |
| Mercenary | `0x001735E1` | ARMO | `PreordArmorMetal` | Lightweight Metal Armor | DT 12, weight 20, value 460, health 500, Upper Body; object effect `EnchMetalArmor` `0x0003D32E` | 1 |
| Mercenary | `0x001735E4` | WEAP | `WeapPreordGrenadeRifle` | Mercenary's Grenade Rifle | 2 dmg + 40 mm grenade, clip 1, value 300, ammo list `AmmoList40mmGrenade` `0x00158308` | 1 |
| Mercenary | `0x0007EA26` | AMMO | `Ammo40mmGrenade` (base) | 40mm Grenade | — | 20 |
| Mercenary | `0x000CB05C` | ALCH | `NVDoctorBag` (base) | Doctor's Bag | — | 3 |
| Mercenary | `0x000CCEF2` | ALCH | `NVSuperStimpak` (base) | Super Stimpak | — | 3 |
| Tribal | `0x001735E2` | ARMO | `PreordArmorTribalRaiding` | Tribal Raiding Armor | DT 4, weight 15, value 180, health 100, Upper Body | 1 |
| Tribal | `0x0014D2AC` | WEAP | `WeapNVThrowingSpear` (base) | Throwing Spear | — | 10 |
| Tribal | `0x001735E5` | WEAP | `WeapPreordMachete` | Broad Machete | 15 dmg, value 75, melee | 1 |
| Tribal | `0x001613D0` | ALCH | `BleakVenom` (base) | Bleak Venom | — | 5 |
| Caravan | `0x001735E0` | ARMO | `PreordArmorLeather` | Lightweight Leather Armor | DT 8, weight 10, value 160, health 150, Upper Body | 1 |
| Caravan | `0x001735E3` | WEAP | `WeapPreordCaravanShotgun` | Sturdy Caravan Shotgun | 50 dmg, 7 pellets, clip 2, value 875, ammo list `AmmoList20Ga` `0x0015367E` | 1 |
| Caravan | `0x000E86F2` | AMMO | `Ammo20Ga` (base) | 20 Gauge Round | — | 40 |
| Caravan | `0x00140A68` | ALCH | `NVRepairKit` (base) | Weapon Repair Kit | — | 4 |
| Caravan | `0x000E6346` | WEAP | `WeapNVBinoculars` (base) | Binoculars | — | 1 |

**Totals: 19 distinct item forms, 150 units** (Classic 58, Mercenary 28, Tribal 17,
Caravan 47). This matches the engine doc's "19 items added (150 in all)"
[observed: `docs/design/layer5-play.md:278`] and the decompiled scripts exactly.

Supporting new records:

- `0x001735D0` TXST `1stPreord10mmPistol` — first-person texture set for the Classic pistol
  (`NVDLCPre1\weapons\1HandPistol\1stperson10mmUniqpistol.dds` + `_n`).
- `0x001735D3`/`D5`–`DB` STAT — eight first-person/alternate-model statics for the 10 mm
  (models `10mmPistolPreOrder.nif`, `10mmPistolPO…nif`), with `MODS` lists naming the TXST.
- `0x001735DC` STAT `1stPreordCaravanShotgun` + `0x001735DD` TXST — first-person Caravan
  shotgun model/texture.
- `0x001735DE` STAT `1stPreordGrenadeRifle` + `0x001735DF` TXST — first-person grenade rifle
  (base `GrenadeRifle.NIF`, shapes retextured; TX01/TX02/TX05 are base-game textures).
- `0x00174092` SPEL `PreordVault13CanteenHeal` — "Vault 13 Canteen Effect": `RestoreHealth`
  15 (`MGEF 0x0000014E`), plus `RestoreDehydrationLevel` 25 (`MGEF 0x00161F36`) behind a
  `CTDA` `IsHardcore == 1` (condition function 586 = `IsHardcore`).
- Classic ARMO also carries `BIPL 0x0001D4CF` (`OutfitVaultSecurityList`), and Mercenary /
  Tribal / Caravan armours `BIPL 0x0005CFDD` (`ArmorMetalList`), `0x00079ED3`
  (`ArmorRaider04List`), `0x00020428` (`ArmorLeatherList`); the engine reads `BIPL`/`ARMA`
  (`crates/fnv-actor/src/records.rs`, tests in `crates/fnv-actor/tests/synthetic.rs`)
  [observed].
- Armour `TNAM` animation-sound templates: `0x0013D3B5` (Light), `0x0013D3B6` (Heavy),
  `0x0013EB33` (Medium); the engine follows them for rustle sounds
  (`crates/fnv-actor/src/anim_sounds.rs:181-210`) [observed].

### 1.3 Quests, messages, scripts

| FormID | Type | EditorID | Data |
|---|---|---|---|
| `0x001674D4` | QUST | `VPreorderClassic` | Start game enabled + Default Script Processing Delay (flags 0x11), priority 1, delay 0; script `0x00172A27`; no stages/objectives |
| `0x00174095` | QUST | `PreordVault13CanteenQuest` | flags 0x11, priority 50, **delay 300.0 s**; script `0x00174091`; no stages |
| `0x00172A1D` | QUST | `VPreorderMercenary` | flags 0x11, priority 1, delay 0; script `0x00172A24` |
| `0x00172A1F` | QUST | `VPreorderTribal` | flags 0x11, priority 1, delay 0; script `0x00172A26` |
| `0x00172A1E` | QUST | `VPreorderCaravan` | flags 0x11, priority 1, delay 0; script `0x00172A25` |
| `0x00172A27` | SCPT | `VPreorderClassicSCRIPT` | Quest script; GameMode gated by `VDLCPackQuest.bClassicItemsGiven` |
| `0x00172A24` | SCPT | `VPreorderMercenarySCRIPT` | same, `.bMercenaryItemsGiven` |
| `0x00172A26` | SCPT | `VPreorderTribalSCRIPT` | same, `.bTribalItemsGiven` |
| `0x00172A25` | SCPT | `VPreorderCaravanSCRIPT` | same, `.bCaravanItemsGiven` |
| `0x00174091` | SCPT | `PreordVault13CanteenScript` | canteen: `GetItemCount > 0` → message + `cios` |
| `0x00174777` | MESG | `PreorderMessageInventoryClassic` | FULL "Classic Pack"; DESC "Classic Pack items added to inventory."; DNAM 1 = Message Box; no ITXT (no buttons) |
| `0x00174776` | MESG | `PreorderMessageInventoryMercenary` | "Mercenary Pack" / "Mercenary Pack items added to inventory."; Message Box |
| `0x001674D2` | MESG | `PreorderMessageInventoryTribal` | "Tribal Pack" / "Tribal Pack items added to inventory."; Message Box |
| `0x00174775` | MESG | `PreorderMessageInventoryCaravan` | "Caravan Pack" / "Caravan Pack items added to inventory."; Message Box |
| `0x00174096` | MESG | `PreordVault13Canteen` | DESC "You take a sip from your trusty Vault 13 canteen..."; DNAM 0 (**corner message**, not a box); TNAM 2 s |

All five QUSTs are "Start game enabled"; the four give quests run on the engine's default
script delay of 5 s when DATA says 0 (`crates/fnv-game/src/quest.rs`,
`DEFAULT_QUEST_DELAY = 5.0`). The delay is counted in frame-clock seconds, which stand still
while a menu holds the game (`Game::tick` adds `cfg.frame_seconds`; `crates/fnv-game/src/game.rs:4088-4096,4152-4168`).
The canteen quest's 300 s is therefore about five minutes of play, and its script is the only
per-item behaviour in the four packs.

### 1.4 The delivery mechanic, and what does not exist

- **No container.** No `CONT` record in any of the four; no `SCEN`; no placed reference in a
  cell. A "Courier's Stash container" is not in this data. [observed]
- **No "Courier's Stash" string** anywhere in the four ESMs, the `.nam` files, or
  FalloutNV.esm; the name is a retail bundle label. The four `.nam` files only hold
  `Classic Pack`, `Mercenary Pack`, `Tribal Pack`, `Caravan Pack`. [observed]
- **The actual mechanic** is a flag ledger on the base-game quest **`VDLCPackQuest`
  `0x0017912D`** (script `VDLCPackQuestSCRIPT` `0x0017912E`; its `SCHR` reports 16 variable
  slots, the named ones including the four `b*ItemsGiven`). Each pack script
  does its work only while its own `b*ItemsGiven` flag is 0, then sets it to 1. The base
  script uses `IsDLCInstalled "… Pack"` to notice an uninstall/reinstall and reset the flag
  so the pack can be delivered again. Its `nGiven`/`nLastGiven` block is empty: the source's
  `ForceSave` is commented out (`;		ForceSave;`) and the decompiled shipped bytecode
  confirms an empty `if nGiven > nLastGiven` — **the packs never autosave**. [observed:
  `fnvtool esm decode`/`script decompile`; engine implements `IsDLCInstalled` specifically
  for this script, `crates/fnv-game/src/functions/misc.rs:647`]
- **The only "suite/stash" remnant** is a dead message in FalloutNV.esm:
  `PreorderMessageSuite` `0x001674D3`, FULL "Preorder", DESC "Preorder package items added to
  your suite at the Lucky 38." A byte scan for its FormID finds exactly one occurrence in the
  whole Data folder (its own record header) — no script, form list, quest, condition or
  reference names it. It is a cut delivery path, not implemented behaviour. [observed;
  inference: "cut feature"]
- **Not "after leaving Doc Mitchell's".** No pack record or base-game script keys the pack
  boxes on the player leaving the house. The four pack quests are start-game-enabled with a
  5 s delay; the story DLCs' start quests are the ones that wait for the player to leave
  (`docs/spec-notes/scripts.md:1370`). `docs/development.md:100-104`'s sentence "the add-on
  packs' start-up boxes, at the start and once the player leaves Doc Mitchell's house" reads
  as conflation of the two groups; for *these* four masters it is "at the start", only.
  [observed in data; inference on the doc sentence]

---

## 2. Start-up path in the engine

### 2.1 Load order and quest start

- All four are optional add-on masters, loaded after GunRunnersArsenal in
  `ADDON_MASTERS` (`crates/fnv-install/src/lib.rs:53`) and `DEFAULT_PLUGINS`
  (`crates/fnv-vfs/src/lib.rs:73`), i.e. load indices 6–9 with all DLC installed. Their
  archives (`<Pack> - Main.bsa`) are mounted by the plugin-stem rule
  (`crates/fnv-vfs/src/lib.rs:248-269`) [observed: `fnvtool vfs order` lists all four].
- Any `--play` start without `--load` (including `--cell GSDocMitchellHouse`) builds the
  game state through `Runtime::new` → `Game::new_game()`, which starts **every** quest with
  DATA bit 0 "Start game enabled" (`crates/fnv-game/src/game.rs:2764-2775`; `quest.rs:11,93`).
  That is five quests from this DLC: the four give quests and the canteen quest. A `--load`
  restores the save's quest states instead (`Runtime::restore_save`).
- Quest scripts run from a `BTreeMap<FormId, QuestState>`, so the give quests come in quest
  FormID order: **`0x001674D4` Classic → `0x00172A1D` Mercenary → `0x00172A1E` Caravan →
  `0x00172A1F` Tribal** — the order the repo already documents
  (`docs/spec-notes/scripts.md:1160`) [observed in code; the exact order is an engine
  design choice].

### 2.2 The four boxes, and whether all of them appear

**All four appear, one at a time — not one.** Each pack has its own start-game quest and its
own flag; nothing suppresses the others. Evidence:

- Data: four separate QUST/MESG/SCPT triples, each gated on a different `VDLCPackQuest`
  flag (Appendix B). [observed]
- Engine docs and captures: "Four pack boxes, menus 1051, 1036, 1074, 1048, 1084 and the
  hardcore box opened and were answered" (`docs/design/layer5-play.md:358`), and the
  original's capture: one box at a time, "After the fourth close, all four packs' items were
  given (`VDLCPackQuest.nGiven` 4)" (`docs/spec-notes/layer5-captures.md:1014-1016`)
  [observed in the original game].
- Engine mechanism: `ShowMessage` of a MESG with DNAM "Message Box" opens menu 1001
  (`Game::show_box`); a menu opened during a frame's GameMode stops the rest of that frame's
  quest scripts, which run again once the box closes
  (`crates/fnv-game/src/game.rs:4026-4028, 4152-4168`). So the next box comes after OK.
- The engine is deterministic here; the original varies which pack comes first (Tribal in
  six sessions, Classic in four, `layer5-captures.md:996`). The engine's order is
  Classic → Mercenary → Caravan → Tribal, and the next box opens one frame after the close
  rather than the original's 0.45–1.4 s [observed in code/docs; a benign parity difference].

**What the player sees.** `MESG.FULL` is the box title, `MESG.DESC` the body; the box has no
`ITXT`, so it is an OK-only box, drawn with an implicit "OK"
(`engine/nvf-play/src/message_menu.rs:70`; `PanelView` buttons are "OK" for a box without
any). `engine/nvf-play/src/script_hud.rs:77` logs
`message box shown: <DESC> [<buttons>]`, and `script.rs` logs
`script: message <EditorID> "<DESC>"` for the same event.

**`--no-messages`.** `main.rs` sets `GameConfig::answer_ok_boxes`; `ShowMessage` then calls
`Game::answer_ok_box(m, 0)`, which returns true for 0/1 buttons and the box **never opens**
(`crates/fnv-game/src/game.rs:4519-4562`; `engine/nvf-play/src/script.rs:75`). Each answered
box logs `--no-messages: answered message box 0x00…… without opening it`
(`script.rs:2325`). Boxes with a choice are left alone. In an *attended* run (no flag), all
four boxes wait for OK and the game clock/GameMode is held under each; this is intended and
matches the original [observed: `layer5-captures.md:996-1016`; docs `layer5-play.md:112`].

**Expected log, in the engine:**
```
script: message PreorderMessageInventoryClassic "Classic Pack items added to inventory."
message box shown: Classic Pack items added to inventory. []
--no-messages: answered message box 0x00174777 without opening it
… then Mercenary 0x00174776, Caravan 0x00174775, Tribal 0x001674D2
```
(with `--no-messages`; without it, `script: menu 1001 open`/`closed` appear instead of the
answered lines). The existing smoke scenario `no-messages`
(`tools/smoke/scenarios.toml:13886`) already asserts the Classic line and ≥12 answered boxes
at a Goodsprings start; the count covers the four packs plus the story add-ons' boxes.

### 2.3 The canteen (the only item behaviour)

`PreordVaultCanteenScript` (`0x00174091`) runs on the canteen quest's **300 s** delay:
`if player.GetItemCount PreordVaultCanteen > 0` → `ShowMessage PreordVault13Canteen` and
`player.cios PreordVault13CanteenHeal`. The message record is DNAM 0 with TNAM 2, so the
engine treats it as a **corner notification** for 2 s, not an OK box
(`crates/fnv-game/src/functions/misc.rs:41-55`); `cios` resolves to
`CastImmediateOnSelf` (`functions/mod.rs:470`) and the spell applies
`RestoreHealth` 15 and, only under hardcore (`IsHardcore`, condition function 586), 25
dehydration. The engine's corner logger prints
`corner message: "You take a sip from your trusty Vault 13 canteen..." for 2 s, icon default (0 waiting)`
(`engine/nvf-play/src/corner_messages.rs:273`) [observed in code; no repo doc mentions the
canteen at all].

---

## 3. Load-order risk and parser checks

### 3.1 The one real oddity: injected forms

Every record in all four packs is stored with **top byte `00`** — FalloutNV.esm's master-list
index 0 — even though the records do not exist in FalloutNV.esm. This is the "injected forms"
pattern already described in `docs/spec-notes/esm.md:106-109` [documented/observed].

Consequences, all verified read-only:

| Check | Result |
|---|---|
| `fnvtool esm loadorder --schema schemas/fnv …` | each pack: `new_forms 0`, `overrides 19/7/5/7`, `injected_forms_by_type` = all its records, `unmappable_formids []` |
| Global forms (FalloutNV + four packs) | `unique_global_forms 465054` = FalloutNV 465016 + **38 injected**, `definitions_per_form {"1": 465054}` — every pack form has exactly one definition, no pack form overrides a base-game record |
| Collisions | none: all 38 pack FormIDs are distinct and none exists in FalloutNV.esm's 465,016-record inventory |
| `bad_master_index` | 0 over the whole 5-plugin order |
| `fnvtool sim forms` | `ARMO 389→393`, `WEAP 261→265`, `MISC 507→508` (exactly +4/+4/+1); every other type unchanged |
| `fnvtool sim items` | all nine pack item bases present with value/weight/health/body slots |

Because the records live in the `00` space, their play-time FormIDs are the bare
`0x001735D0`–`0x00174777` values, **not** renumbered by the packs' load indices. That is why
`NVF_PLAY_TEST_GIVE=051735D1` would be wrong and `001735D1` right [inference, from
`LoadOrder::to_global`]. It also means the relative order of the four packs among themselves
is irrelevant (no form clashes), and their FormIDs are stable across saves.

**Residual risk (inference).** The pack IDs sit *inside* FalloutNV.esm's allocated object
range (base `next_object_id` 0x0017BA48) but are unused. A future base-game update, or a mod
that defines any of these IDs and loads after the packs, would take them over; a plugin
loaded before the packs that uses the same IDs would be taken over by them. Nothing in this
install does either. Also note `fnvtool esm loadorder` labels the records "overrides" (they
override non-existent base forms); that wording is easy to misread as breakage.

### 3.2 Reference resolution

Decoding all 38 records yields **112 distinct non-null FormID operands**: 73 to FalloutNV.esm,
38 to the packs' own records, and `0x00000014` (the player, an engine built-in below 0x800).
**Everything else resolves** — 0 missing records, 0 bad master indices.

Notable base-game references (all present, EditorIDs read [observed]):

| Target | What it is | Used by |
|---|---|---|
| `0x001537E6` FLST `AmmoList10mm` | ammo list (default `Ammo10mm` `0x00004241`) | Classic WEAP `NAM0` |
| `0x00158308` FLST `AmmoList40mmGrenade` | ammo list | Mercenary WEAP `NAM0` |
| `0x0015367E` FLST `AmmoList20Ga` | ammo list | Caravan WEAP `NAM0` |
| `0x0010C858/59`, `0x00129878` IMOD | 10 mm ext-mags / laser sight / silencer | Classic WEAP `WMI1-3` |
| `0x0010C856` IMOD `ModNVGrenadeRifleLongBarrel` | grenade-rifle mod | Mercenary WEAP `WMI1` |
| `0x0003D32E` ENCH `EnchMetalArmor` | armour object effect | Mercenary ARMO `EITM` |
| `0x0000014E` MGEF `RestoreHealth`, `0x00161F36` MGEF `RestoreDehydrationLevel` | spell effects | Classic SPEL |
| `0x00019083` IPDS `BallisticImpactDataSet`, `0x00093BA4` `ExplosionImpactDataSet`, `0x00060A0F` `KnifeImpactDataSet` | impacts | WEAP `INAM` |
| `0x0002CD5F`, `0x0007EA30`, `0x0003BF07` PROJ/EXPL | 10 mm bullet, 40 mm grenade + explosion, buckshot | WEAP `DNAM`/PROJ chain |
| `0x0001D4CF`, `0x0005CFDD`, `0x00079ED3`, `0x00020428` FLST | biped model lists (`BIPL`) | the four ARMOs |
| `0x0013D3B5/B6`, `0x0013EB33` ARMO | animation-sound templates (`TNAM`) | the four ARMOs |
| `0x000F1970` TXST `ShotgunShelltexture` | texture set for two shell shapes | Caravan STAT `MODS` |
| `0x0017912D` QUST `VDLCPackQuest` | the flag ledger | all four give scripts |

### 3.3 Parser / schema checks (all pass)

| Check | Classic | Mercenary | Tribal | Caravan |
|---|---|---|---|---|
| `esm coverage` `ok / unknown / trailing / error` | 157/0/0/0 | 79/0/0/0 | 57/0/0/0 | 72/0/0/0 |
| `esm encode-check` (all four at once) | **365 subrecords equal, 0 differing, 0 refused, 104 pairs, 0 failing** | | | |
| `esm verify` (byte-identical rewrite) | true | true | true | true |
| `script compile` (seeded, per script) | bytes equal 6/6, refs equal 6/6, variables equal 6/6, 0 errors | | | |
| `script decompile` | all FormIDs resolve to the intended pack/base records; `cios` decodes as `castimmediateonself` | | | |
| `script stubs` over the five-plugin order | 0 stubs; 1 function used but unregistered — `GetIsObjectType`, condition use only, not in these packs | | | |

`coverage` reports 1–2 "opaque bytes" with 0 unknown/trailing/error; that is padding/opaque
length, not an undecoded field [observed].

### 3.4 Combat / item data (all pass)

`fnvtool combat weapon` resolves each weapon's full shot chain with **no issues**:

- Classic 10 mm: ammo choices `Ammo10mm`, `Ammo10mmHollowPoint` (`0x0013E43B`),
  `Ammo10mmJHPHandLoad` (`0x00140AA8`); projectile `10mmBulletProjectile` `0x0002CD5F`;
  24 damage; 3 mod slots.
- Mercenary grenade rifle: ammo choices `Ammo40mmGrenade` +
  `Ammo40mmGrenadeIncendiary` (`0x00158307`); projectile `0x0007EA30` with explosion
  `0x0007EA31` (100 damage, 750 radius).
- Caravan shotgun: ammo choices `Ammo20Ga`, `Ammo20GaSlug` (`0x0013E448`),
  `Ammo20GaMagnum` (`0x00165E7A`); projectile `BuckshotProjectile` `0x0003BF07`,
  7 projectiles, ammo effect `AmmoEffectBuckshotDamageBonus` `0x0017BA44`.
- Tribal machete: melee, no ammo/projectile, 15 damage, crit ×2.

`fnvtool combat survey` over the order reports `references_not_resolving: []`, `issues: []`.

### 3.5 Assets

`fnvtool vfs order` mounts `ClassicPack - Main.bsa`, `MercenaryPack - Main.bsa`,
`TribalPack - Main.bsa`, `CaravanPack - Main.bsa` after the story DLC archives. The record
paths exist in the right archive, spot-checked:

- Classic: `meshes\nvdlcpre1\weapons\1handpistol\10mmpistolpreorder.nif`,
  `meshes\nvdlcpre1\clutter\canteen\v13canteen.nif`,
  `meshes\nvdlcpre1\armor\preordvault\valult13male.nif` (sic; matches the record),
  `…vault13_go.nif`, the three icons (canteen, weapon, apparel) and both 10 mm texture
  pairs.
- Mercenary: `meshes\nvdlcpre4\armor\preordmetal\preordltmetalarmor{f,}.nif`; the grenade
  rifle reuses the base mesh and its TXST textures (`1stpersongrenaderiflemerc.dds`) exist.
- Tribal: `tribalmachete.nif`, the three outfit NIFs, machete/outfit textures and both icons.
- Caravan: `caravanshotgunpreorder.nif`, leather outfit NIFs, textures and both icons.

So the pack meshes/textures are not a gap; first-person retextures depend on the engine's
`MODS`/TXST path (`crates/fnv-actor/src/records.rs:507-524`), which exists [observed].

---

## 4. Top 3 likely gaps

Ranked by "how likely to break or go unnoticed", not by size.

### Gap 1 — Start-up and delivery coverage is aggregate, not per pack

`tools/smoke/scenarios.toml:13886` (`no-messages`) checks only that **the Classic Pack text**
appears and that **≥12** add-on boxes were answered. It does **not** assert:

- the Mercenary, Tribal and Caravan box texts or their message FormIDs;
- that all four pack quests ran *and* that each of the 19 item forms / 150 units arrived;
- that the items vanish from the check when a pack is removed (no negative case).

A regression that silently drops one pack — a truncated `ADDON_MASTERS`/`DEFAULT_PLUGINS`,
a plugin that fails to open (`world::open_plugins` leaves it out with a warning), or an
injected-form filter — would still pass that scenario, because the count also includes the
story add-ons' boxes and the Classic text alone still shows. The 150-item figure is only in
a 2026-10-09 design note, not in a check.

**Fix/test:** extend `no-messages` (or add a dedicated `couriers-stash-start` scenario) with
the four `message box shown:` texts, the four `answered message box 0x…` FormIDs, and a
console `player.inv`/`GetItemCount` step after the boxes; add a tool check pinning
`sim forms` +4 ARMO/+4 WEAP/+1 MISC and the nine EditorIDs.

### Gap 2 — The injected-form path has no end-to-end data test

`LoadOrder::to_global` has a unit test for a master-space id
(`crates/fnv-esm/tests/synthetic.rs:118-123`), but nothing asserts that a record defined in
another master's space survives into `GameData`/`World`, that its script operands bind to it,
or that `AddItem`/console resolves it. Today that path works — `sim forms` shows the +9 bases,
`script decompile` prints `0x001735D1`, `script compile` is byte-identical, and
`combat survey` has no unresolved references — but **all four packs depend on it** and there
is no guard. `fnvtool esm loadorder` calling them "overrides" and reporting
`injected_forms_by_type` makes it easy for a future change (or a tool-driven cleanup) to
drop them.

**Fix/test:** add a synthetic load order with one record at an id in the first master's space
that the master does not define, plus a script `SCRO`/operand to it, and assert the game-data
name, inventory add and script resolution; add a real-data check that exactly the 38 injected
forms are present (by EditorID).

### Gap 3 — The canteen's periodic behaviour is undocumented and untested

The only item-level behaviour in the four packs is `PreordVaultCanteenScript`: every **300 s**
it shows a corner message and casts a 15-point heal (25 dehydration only under hardcore).
No file under `docs/` mentions "canteen" [observed: repo grep], and no smoke scenario covers
quest delays this long, `cios`, or a conditional `SPEL` effect. A regression in quest-delay
timing, `CastImmediateOnSelf`, or the corner-message path would leave the canteen silent and
nothing would notice. Conversely, a future change that treats every MESG as a box would
wrongly make it an OK box; `--no-messages` must keep ignoring it (it does, because DNAM is 0).

**Fix/test:** document the canteen in a spec note (delay, message, heal, hardcore gate) and
add a short-delay smoke: give the canteen, `SetQuestDelay 00174095 5`, damage the player,
expect the corner message line and the healed amount.

**Honourable mentions (not ranked):**
- `docs/development.md:102` says the packs' boxes come "at the start and once the player
  leaves Doc Mitchell's house". For these four masters only the first is true; the second
  belongs to the story DLC start quests. Reword the sentence (§1.4).
- The engine's box order and one-frame gap differ from the original's varying order and
  0.45–1.4 s gap; already documented as a known difference (`scripts.md:1160`), not a bug.

---

## 5. Test plan

Nothing below was run. Commands assume the release `nvforever` from an existing build
(`<NVF>`) and `fnvtool` at `./target/release/fnvtool`; `$D` is
`/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data`. All `--play`
scenarios are single runs; the smoke runner normally adds `--no-messages`.

### 5.1 Tool-only gates (no game launch)

```bash
TOOL=./target/release/fnvtool
$TOOL esm stats   "$D/ClassicPack.esm"   # and the other three
$TOOL esm coverage --schema schemas/fnv "$D/ClassicPack.esm" # repeat; expect 100 %
$TOOL esm encode-check --schema schemas/fnv "$D"/{Classic,Mercenary,Tribal,Caravan}Pack.esm
$TOOL esm verify "$D/ClassicPack.esm"    # repeat; roundtrip_identical true
$TOOL esm loadorder --schema schemas/fnv "$D" \
      FalloutNV.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm
$TOOL sim forms --schema schemas/fnv "$D" \
      FalloutNV.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm
$TOOL sim items --schema schemas/fnv "$D" \
      FalloutNV.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm
$TOOL combat weapon --schema schemas/fnv --form WeapPreord10mmPistol "$D" \
      FalloutNV.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm
# … WeapPreordGrenadeRifle, WeapPreordMachete, WeapPreordCaravanShotgun
$TOOL script compile --schema schemas/fnv --form 00172A27 "$D" \
      FalloutNV.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm
# … 00172A24, 00172A26, 00172A25, 00174091, and base 0017912E
```

Pass: 100 % coverage, encode-check 0 differing, verify true, `bad_master_index 0`,
`unique_global_forms = 465054`, all nine pack EditorIDs in `sim items`, 0 combat issues,
script compile `bytes_equal` for all six.

### 5.2 The start-up boxes (manual, attended)

```bash
RUST_LOG=info <NVF> --data "$D" --cell GSDocMitchellHouse --play --no-voice --run-seconds 40
```

Press OK four times (1 / Enter / Space also close an OK-only box). Expected, one at a time:

1. box titled **Classic Pack**, body "Classic Pack items added to inventory."
2. **Mercenary Pack** …  3. **Caravan Pack** …  4. **Tribal Pack** …

and each `script: menu 1001 open` / `closed` pair in the log, with the game clock and Doc
Mitchell's countdown held while a box is open. Pass: four distinct boxes, no repeat of any
after its OK, no box for the canteen.

### 5.3 The same start, unattended (machine-checkable)

```bash
RUST_LOG=info,nvf_play=debug,fnv_game=debug \
NVF_PLAY_TEST_SCRIPT_MENUS=0.25 \
<NVF> --data "$D" --cell GSDocMitchellHouse --play --no-voice --no-messages --run-seconds 20
```

Expect exactly four of each:

```
message box shown: Classic Pack items added to inventory. []
message box shown: Mercenary Pack items added to inventory. []
message box shown: Caravan Pack items added to inventory. []
message box shown: Tribal Pack items added to inventory. []
--no-messages: answered message box 0x00174777 without opening it
--no-messages: answered message box 0x00174776 without opening it
--no-messages: answered message box 0x00174775 without opening it
--no-messages: answered message box 0x001674D2 without opening it
```

and **zero** `script: menu 1001 open` and zero `--no-messages: closed message box`.
At debug level, 19 `… x <item> added to …` lines naming the pack items (150 units; other
start-up quests may add their own). The ordering follows quest FormID: Classic, Mercenary,
Caravan, Tribal.

### 5.4 Delivery counts

Add a console step after the boxes (12 s is safely past the 5 s delay):

```bash
RUST_LOG=info \
NVF_PLAY_TEST_CONSOLE="12:player.inv;12:player.getitemcount 001735D1;12:player.getitemcount 001735D4;12:player.getitemcount 00004241" \
<NVF> --data "$D" --cell GSDocMitchellHouse --play --no-voice --no-messages --run-seconds 15
```

Expected inventory (19 forms / 150 units):

| Pack | Item | Count |
|---|---|---:|
| Classic | Armored Vault 13 Jumpsuit / Vault 13 Canteen / Weathered 10mm Pistol | 1 / 1 / 1 |
| Classic | 10mm Round / Stimpak | 50 / 5 |
| Mercenary | Lightweight Metal Armor / Mercenary's Grenade Rifle | 1 / 1 |
| Mercenary | 40mm Grenade / Doctor's Bag / Super Stimpak | 20 / 3 / 3 |
| Tribal | Tribal Raiding Armor / Throwing Spear / Broad Machete / Bleak Venom | 1 / 10 / 1 / 5 |
| Caravan | Lightweight Leather Armor / Sturdy Caravan Shotgun | 1 / 1 |
| Caravan | 20 Gauge Round / Weapon Repair Kit / Binoculars | 40 / 4 / 1 |

Run this **without** `NVF_PLAY_TEST_GIVE`; giving first would hide a delivery failure.

### 5.5 Spawn and equip one item per pack, by FormID

Remember the IDs are **bare**: these are injected forms in FalloutNV.esm's space
(`001735D1`, not `051735D1`). One launch per pack, so the last equipped item does not mask
the others:

```bash
# Classic weapon
RUST_LOG=info NVF_PLAY_DEBUG_EQUIP=001735D4 \
  <NVF> --data "$D" --cell GSDocMitchellHouse --play --no-voice --no-messages \
  --run-seconds 25
# Mercenary 001735E4, Tribal 001735E5, Caravan 001735E3; then the armours
# 001735D1 / 001735E1 / 001735E2 / 001735E0 the same way.
```

`NVF_PLAY_DEBUG_EQUIP` gives one if not carried and equips it
(`engine/nvf-play/src/test_aid.rs:119`). For an unattended machine check use
`NVF_PLAY_TEST_EQUIP` (same effect, logs `test aid: the player equips 0x…`). To test the
console's own FormID lookup as well:

```bash
NVF_PLAY_TEST_CONSOLE="12:player.additem 001735D4 1;12:player.equipitem 001735D4;12:player.additem 001735D1 1;12:player.equipitem 001735D1"
```

Pass: no `warn!` from the aid, each equip logs, the weapon appears in the view model and the
armour on the body. Manual frame check for the Classic pistol: the first-person model must
show the pre-order "unique" 10 mm texture (`1stperson10mmUniqpistol.dds`, TXST
`0x001735D0`), not the base one; same for the Mercenary grenade rifle and Caravan shotgun
TXSTs. A useful screenshot aid: `NVF_PLAY_TEST_SHOTS="20:preord_10mm.png"`.

### 5.6 Canteen (shortened delay)

```bash
RUST_LOG=info \
NVF_PLAY_TEST_CONSOLE="8:SetQuestDelay 00174095 5;8:player.damageav health 40;16:player.getav health" \
<NVF> --data "$D" --cell GSDocMitchellHouse --play --no-voice --no-messages --run-seconds 22
```

(The Classic pack delivers the canteen at ~5 s, so no `NVF_PLAY_TEST_GIVE` is needed; giving
it as well would only make the count 2.) Expect at ~13 s:
`corner message: "You take a sip from your trusty Vault 13 canteen..." for 2 s, icon default (0 waiting)`
and `GetAV Health` 15 higher than after the damage (hardcore off; with hardcore on, also
dehydration 25). No box, no `--no-messages` involvement.

### 5.7 Once-only across save/load (the start-up risk most worth pinning)

```bash
# 1) deliver, save from the console
RUST_LOG=info NVF_PLAY_TEST_CONSOLE="12:save preord_flag" \
  <NVF> --data "$D" --cell GSDocMitchellHouse --play --no-voice --no-messages --run-seconds 16
# 2) load it
RUST_LOG=info <NVF> --data "$D" --load preord_flag --play --no-voice --run-seconds 15
```

Pass: the loaded run logs **no** pack box lines and the 19 items are still in the inventory.
This checks that `VDLCPackQuest`'s four flags persist (the engine saves quest/reference
script variables, `docs/design/save-load.md:79`); if they did not, all four boxes would
reappear on every load.

### 5.8 Pass/fail summary

| Check | Pass |
|---|---|
| Tool gates (§5.1) | coverage 100 %, 0 encode differences, verify true, 38 injected forms, 9 items, 0 combat issues, 6/6 script bytes equal |
| Boxes (§5.2/5.3) | four distinct OK-only boxes, Classic→Mercenary→Caravan→Tribal, no repeats |
| Delivery (§5.4) | 19 forms, 150 units, per-count table exact |
| Give/equip (§5.5) | each pack's weapon and armour resolves and equips; pre-order textures on the three retextured view models |
| Canteen (§5.6) | one corner message and one 15-point heal at the shortened delay; none under `--no-messages` suppression (it is not a box) |
| Save/load (§5.7) | no second delivery, flags persisted |

---

## Appendix A — full record inventory

**ClassicPack.esm** (19 records): `0x001735D0` TXST `1stPreord10mmPistol`; `0x00174091` SCPT
`PreordVault13CanteenScript`; `0x00172A27` SCPT `VPreorderClassicSCRIPT`; `0x00174092` SPEL
`PreordVault13CanteenHeal`; `0x001735D1` ARMO `PreordArmorVault13Armored`; `0x001735D2` MISC
`PreordVaultCanteen`; `0x001735D3`/`DB`/`DA`/`D9`/`D8`/`D7`/`D6`/`D5` STAT `1stPreord10mm*`;
`0x001735D4` WEAP `WeapPreord10mmPistol`; `0x00174095` QUST `PreordVault13CanteenQuest`;
`0x001674D4` QUST `VPreorderClassic`; `0x00174777` MESG `PreorderMessageInventoryClassic`;
`0x00174096` MESG `PreordVault13Canteen`.

**MercenaryPack.esm** (7): `0x001735DF` TXST `1stPreordGrenadeRifleTexture`; `0x00172A24` SCPT
`VPreorderMercenarySCRIPT`; `0x001735E1` ARMO `PreordArmorMetal`; `0x001735DE` STAT
`1stPreordGrenadeRifle`; `0x001735E4` WEAP `WeapPreordGrenadeRifle`; `0x00172A1D` QUST
`VPreorderMercenary`; `0x00174776` MESG `PreorderMessageInventoryMercenary`.

**TribalPack.esm** (5): `0x00172A26` SCPT `VPreorderTribalSCRIPT`; `0x001735E2` ARMO
`PreordArmorTribalRaiding`; `0x001735E5` WEAP `WeapPreordMachete`; `0x00172A1F` QUST
`VPreorderTribal`; `0x001674D2` MESG `PreorderMessageInventoryTribal`.

**CaravanPack.esm** (7): `0x001735DD` TXST `1stPreordCaravanShotgunTexture`; `0x00172A25` SCPT
`VPreorderCaravanSCRIPT`; `0x001735E0` ARMO `PreordArmorLeather`; `0x001735DC` STAT
`1stPreordCaravanShotgun`; `0x001735E3` WEAP `WeapPreordCaravanShotgun`; `0x00172A1E` QUST
`VPreorderCaravan`; `0x00174775` MESG `PreorderMessageInventoryCaravan`.

## Appendix B — the shipped sources (SCTX, verbatim except line endings)

```
; ClassicPack.esm SCPT 0x00172A27
ScriptName VPreorderClassicSCRIPT
BEGIN GameMode
	if (VDLCPackQuest.bClassicItemsGiven == 0)
		ShowMessage PreorderMessageInventoryClassic;
		Player.AddItem PreordArmorVault13Armored 1;
		Player.AddItem PreordVaultCanteen 1;
		Player.AddItem WeapPreord10mmPistol 1;
		Player.AddItem Ammo10mm 50;
		Player.AddItem Stimpak 5;
		set VDLCPackQuest.bClassicItemsGiven to 1
	endif
END
```

```
; MercenaryPack.esm SCPT 0x00172A24
ScriptName VPreorderMercenarySCRIPT
BEGIN GameMode
	if (VDLCPackQuest.bMercenaryItemsGiven == 0)
		ShowMessage PreorderMessageInventoryMercenary;
		Player.AddItem PreordArmorMetal 1;
		Player.AddItem WeapPreordGrenadeRifle 1;
		Player.AddItem Ammo40mmGrenade 20;
		Player.AddItem NVDoctorBag 3;
		Player.AddItem NVSuperStimpak 3;
		set VDLCPackQuest.bMercenaryItemsGiven to 1;
	endif
END
```

```
; TribalPack.esm SCPT 0x00172A26
ScriptName VPreorderTribalSCRIPT
BEGIN GameMode
	if (VDLCPackQuest.bTribalItemsGiven == 0)
		ShowMessage PreorderMessageInventoryTribal;
		Player.AddItem PreordArmorTribalRaiding 1;
		Player.AddItem WeapNVThrowingSpear 10;
		Player.AddItem WeapPreordMachete 1;
		Player.AddItem BleakVenom 5;
		set VDLCPackQuest.bTribalItemsGiven to 1;
	endif
END
```

```
; CaravanPack.esm SCPT 0x00172A25
ScriptName VPreorderCaravanSCRIPT
BEGIN GameMode
	if (VDLCPackQuest.bCaravanItemsGiven == 0)
		ShowMessage PreorderMessageInventoryCaravan;
		Player.AddItem PreordArmorLeather 1;
		Player.AddItem WeapPreordCaravanShotgun 1;
		Player.AddItem Ammo20Ga 40
		Player.AddItem NVRepairKit 4;
		Player.AddItem WeapNVBinoculars 1;
		set VDLCPackQuest.bCaravanItemsGiven to 1;
	endif
END
```

```
; ClassicPack.esm SCPT 0x00174091
ScriptName PreordVault13CanteenScript
Begin GameMode
	If player.GetItemCount PreordVaultCanteen > 0
		ShowMessage PreordVault13Canteen
		player.cios PreordVault13CanteenHeal
	EndIf
End
```

Base-game ledger script `VDLCPackQuestSCRIPT` `0x0017912E` (FalloutNV.esm) declares
`bClassic/Caravan/Mercenary/TribalItemsGiven`, `b*InstalledOnce`, `b*Uninstalled`,
`nGiven`, `nLastGiven`; each GameMode it tests `IsDLCInstalled "<pack> pack"`, resets that
pack's flag after an uninstall/reinstall, sums the four flags, and ends with an **empty**
`if nGiven > nLastGiven` — the `ForceSave` line is commented out in the source and absent
from the shipped bytecode. Every SCRO reference resolves: player `0x00000014`,
`VDLCPackQuest` `0x0017912D`, the pack's own message/armour/weapon, and the base-game aid/ammo
forms listed in §1.2. [observed: `fnvtool esm decode`, `script decompile`, `script compile`]

## Appendix C — how each claim was checked

- Records, counts, headers, types: `fnvtool esm header|stats|inventory <plugin>`.
- Subrecord decode/round-trip: `fnvtool esm decode --schema schemas/fnv --formid <id> <plugin>`
  for all 38 records; `esm coverage`, `esm encode-check`, `esm verify`.
- Load order and injected forms: `fnvtool esm loadorder --schema schemas/fnv <Data> <five plugins>`;
  byte scans of the ESMs for each FormID occurrence; `fnvtool sim forms` with/without the packs.
- Item/combat data: `fnvtool sim items`, `combat weapon --form …`, `combat survey`.
- Scripts: `fnvtool script decompile/compile --form …`, `script stubs`.
- Assets: `fnvtool vfs order`, `fnvtool bsa list "<pack> - Main.bsa"`.
- Engine behaviour: source reading of `crates/fnv-game/src/{game,quest,data,functions/misc}.rs`,
  `engine/nvf-play/src/{script,script_hud,message_menu,corner_messages,test_aid,console}.rs`,
  `crates/fnv-install/src/lib.rs`, `crates/fnv-vfs/src/lib.rs`, plus the repo's captured
  observations in `docs/spec-notes/layer5-captures.md` and `docs/design/layer5-play.md`.
