# Community bug-fix mods, and how a parity engine can offer them

Research note for the maintainer, 2026-11-16, written against the repo at
`/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`. It proposes; it
changes nothing. No build, no game launch, no tracked-file edit; the only file written is
this one.

Tags follow the house rule ([LEGAL.md](../LEGAL.md), "From notes to code"):
`[observed: …]` is data or behaviour read for this note (the game's own records were
decoded read-only with the already-built `target/release/fnvtool`), `[documented: …]` is a
public page or the repo's own docs, `[hypothesis]` is unverified, `UNVERIFIED` is
explicitly not checked.

---

## 0. The short version

1. **"The knight in shining armor" is the Dead Money perk *In Shining Armor*** (PERK
   `0x0100F216`, `DeadMoney.esm`). Its name is a pun on "a knight in shining armor"
   [documented: the wiki's "Behind the Scenes"], and even its icon is mis-spelled
   `NVDLC01perk_night_shining_armor.dds`. It gives **nothing at all** in the shipped game,
   and the reason is in the record: its condition asks for the attacker's weapon skill
   `Energy` (actor value 2, an AI attribute) instead of `Energy Weapons` (actor value 34).
   No weapon has skill 2, so the +5 DT never fires — and NVForever, reading the record
   faithfully, reproduces exactly that. This is the cleanest possible test case for the
   whole policy question, and it is also the owner's own example.
2. **The community fixes split into four classes**, and only one of them collides with
   parity: (A) the original *program's* crashes and limits, which an engine cannot
   "inherit" at all; (B) **bugs in the shipped records and scripts**, which a record-driven
   engine *does* reproduce — this is the collision; (C) design overhauls (JSawyer), which
   are not bug fixes; (D) cut-content restoration, which is content that never shipped.
3. **Most of YUP is class B, and most of class B does not need engine code at all**: a
   record bug is fixed by a record override, and the engine already resolves overrides
   through the load order. The engine-shaped set is small (condition *semantics*, not
   condition *data*), and that is the set worth a switch.
4. **The proposal**: a `[Fix]` section with a master `ShippedBugs=off` and one
   `fix-<slug>=off` row per documented divergence, applied once in `GameData::build`, and a
   catalogue page in the shape of `docs/design/tweaks.md`. Default off, so the parity lab
   needs no scenario, golden or comparator change; the lab's own runs read no INI at all
   (see §3.4), so the default is what it gets.
5. **Three candidates** (§4): In Shining Armor, Pyromaniac's burning damage, and Sneering
   Imperialist's race list. All three are record-shaped bugs the engine reproduces, all
   three are community-documented, and all three fit an existing smoke scenario shape.

---

## 1. "Knight in Shining Armor": exactly what exists

### 1.1 The phrase

There is no quest, NPC or location called "Knight in Shining Armor" [observed: `strings -a`
over `FalloutNV.esm` and `DeadMoney.esm`, plus the plugin inventories]. The strings that
come up are:

| Where | What | What a "does nothing" bug would mean |
|---|---|---|
| `DeadMoney.esm` PERK `0x0100F216` | **`In Shining Armor`**, a Dead Money perk (Repair 20, Science 70) | The DT bonus never applies. **This is the real one.** |
| `DeadMoney.esm` PERK `0x0100F217` | `NVDLC01InShiningArmorEyewear`, the hidden companion perk that grants the +2 | The eyewear's +2 never applies (same defect, see 1.3). |
| `FalloutNV.esm` DIAL/topic `MS06ShiningBeaconJoke` | a joke line ("Why's the Lucky 38 take to shining all of a sudden?") | Nothing mechanical; it is dialogue. |
| Various INFO lines | "a shining example", "shining jewel", Dean Domino's "bright, shining monument" | Nothing mechanical. |
| `DeadMoney.esm` INFO | "This is **Knight** Christine Royce, of the Brotherhood…" | Christine is a Brotherhood Knight, not a named "knight in shining armor"; no engine "does nothing" bug attaches to that line. Any Christine AI stall is a different bug class ([hypothesis]; UNVERIFIED — the repo's own walkthrough note at `docs/handoff/quest-sweep-2026-11-14.md` records a Veronica package stall, not Christine). |

So: a **perk**, and the owner's phrasing is the perk's name read as the idiom it puns on
[documented: the wiki's "Behind the Scenes: the name of the perk is a reference to the
phrase 'A knight in shining armor'"]. The asset name carries the pun as a typo:
`NVDLC01\interface\icons\NVDLC01perk_night_shining_armor.dds` [observed: the record's
`ICON`].

### 1.2 The record, field by field

Decoded read-only [observed: `fnvtool esm decode --schema schemas/fnv`]:

**`NVDLC01InShiningArmor` (`0x0100F216`, PERK, DeadMoney.esm)**

- `DESC`: "Beams reflect off the mirror-like finish of your gleaming armor! You gain an
  additional +5 Damage Threshold against energy weapons while wearing any metal armor, +2
  while wearing reflective eyewear."
- Take-conditions (the perk's requirements): `GetPermanentActorValue` 39 ≥ 20 and 40 ≥ 70
  — Repair 20, Science 70 (`crates/fnv-game/src/actor_values.rs`: `REPAIR = 39`,
  `SCIENCE = 40`).
- One entry point: **56, Modify Damage Threshold (defender)**, function `Add Value`,
  `EPFT` float, `EPFD` = 5.0.
- Effect conditions, by run-on tab:
  - tab 0 (the perk owner): `GetEquipped` (fn 182) on FormList `0x0100F215`
    `NVDLC01ArmorVsBeamTorso` (25 metal armours) == 1.
  - tab 1: **`IsWeaponSkillType` (fn 109) with parameter `2`** == 1.

**`NVDLC01InShiningArmorEyewear` (`0x0100F217`)**

- `EPFD` = 2.0; conditions: `HasPerk(NVDLC01InShiningArmor)` == 1, `GetEquipped` on
  `0x0100F214` `NVDLC01ArmorVsBeamEyewear` (43 reflective head items) == 1, and
  **`IsWeaponSkillType` parameter `2`** == 1.

### 1.3 Why it does nothing — and why NVForever does nothing too

`IsWeaponSkillType` takes an **actor value** parameter
[documented: the GECK wiki function, `ptActorValue` in `schemas/script/functions.json`].
The record asks for **2**. In this codebase:

- `crates/fnv-game/src/actor_values.rs:39` — `pub const ENERGY: u16 = 2;` (the AI
  "Energy" attribute)
- `crates/fnv-game/src/actor_values.rs:61` — `pub const ENERGY_WEAPONS: u16 = 34;`
- `crates/fnv-game/src/functions/items.rs:441` `is_weapon_skill_type`: the weapon's skill
  index (`g.data.weapon_skills`, which is 33/34/35/38/41/45 — Big Guns, Energy Weapons,
  Explosives, Melee, Guns, Unarmed) is compared with the parameter. For an actor subject
  it falls back to that actor's equipped weapon (`equipped_weapon`).

A weapon's skill is never 2, so the condition never passes, so entry 56 delivers nothing.
The wiki states the same defect: the perk "checks Subject.IsWeaponSkillType(Energy) rather
than Subject.IsWeaponSkillType(Energy Weapons). Because Energy Weapons is internally called
'EnergyWeapons' instead of 'Energy,' the perk will not function" [documented: the wiki's
Bugs section, marked [verified] there].

The engine's path is exactly the record's: entry 56 is evaluated per hit, with the attacker
on tab 1 and the attacker's weapon on tab 2
[observed: `engine/nvf-play/src/combat.rs:2966` passes `&[Some(attacker), Some(weapon)]`],
the conditions are grouped by tab and each tab's conditions must pass
[observed: `crates/fnv-game/src/perks.rs:458` `entry_point_entries`, and `:476`, an entry
with no conditions is skipped outright]. Fixing the parameter to `34` makes both the +5
and the +2 fire, because `get_equipped` is form-list aware
[observed: `crates/fnv-game/src/functions/items.rs:221`].

Community fixes, all keyed to the same parameter:

- **YUP v1** fixed it [documented: the wiki's Bug section: "This is fixed in version 1 of
  YUP"].
- A dedicated mod, "In Shining Armor Perk Fix" (Nexus 44721), documents a *second* defect
  as well: the perk "is set to work the same way as Stonewall or Hit-the-Deck used to
  work", so a mere equipped energy weapon plus the armour would show +7 DT at all times
  rather than only when struck by an energy weapon [documented: that mod's description].
  That second defect is about **when** the conditions are evaluated, which is the subject
  of §3.2 and §4's note on Hit the Deck.
- **JSawyer** fixed it: "In Shining Armor perk condition fixed to get the Attacker Weapon
  as EnergyWeapons" [documented: the JSawyer change list].
- The list itself is also incomplete in vanilla (YUP, JSawyer and the 44721 mod all add
  NCR Salvaged Power Armor, Gecko-Backed Metal Armor, Riot Gear and the Lonesome Road
  marked armours) [documented: those descriptions].

### 1.4 The audit already called this "works" — and that is the real finding

`docs/handoff/perk-audit-2026-10-23.md:387` scores the perk **"works"**:

> `| In Shining Armor | DeadMoney | perk | entry points 56 DT defender; conditions in PERK | works |`

and `:431` scores the eyewear perk the same way. Under that audit's own definition —
"works" means NVForever *evaluates* the entry point — that is true. But the audit's
criterion cannot tell "the code path runs" from "the effect can ever fire", and here the
difference is the entire perk. An owner who reports "the knight in shining armor does
nothing" is reporting a **correct parity result**, not an engine bug.

That distinction is the whole reason this report exists, and it deserves a line in the
audit's method rather than a new audit: *an entry point that is evaluated is not an effect
that fires; a condition that reads a value no form can hold is a shipped bug the engine
will reproduce.*

---

## 2. The community's fix mods

### 2.1 Survey

Versions are as read on 2026-11-16; counts are approximate where the changelog is a
document rather than a list.

| Mod (maintainer) | Version | Class of bug | Size | Notes for us |
|---|---|---|---|---|
| **YUP — Yukichigai Unofficial Patch** (Yukichigai → sandbox6) | 13.9.1 (2026-05-08) | Everything record- and script-shaped: broken quests and stages, dialogue conditions and topics, AI packages, placements, factions, item stats, leveled lists, spawn scripts, navmesh edges, sounds, textures' paths, water levels | "an untold number of fixes"; the changelog is ~3,000 lines [documented: fallout.wiki] | "No new features, no balance tweaks, no restored content. Just bug fixes" [documented: its own description]. The single best map of what is wrong with the shipped data. Its fixes are **record overrides** — see §3.6. |
| **Unofficial Patch NVSE Plus** (miguick, PushTheWinButton, TrueVoidWalker) | 1.7.3 | The fixes YUP cannot express as records: spawn logic, perks re-implemented with event handlers, projectile source data, companion suite, merchant restock, ammo scripts, DT multiplication | ~30 named fixes, most remade, several optional in the INI | Supersedes both *Unofficial Patch NVSE* and **Unofficial Patch Plus** (PushTheWinButton's older pack, now legacy) [documented: mod 71239's description] |
| **JSawyer Ultimate Edition** (PushTheWinButton) | 5.6.3 | **A design overhaul, not a bug fix**: carry weight, hardcore rates, item weights/values, armour effects, level cap, DLC loot. It *carries YUP's fixes forward* and includes a few of its own | hundreds of balance edits + YUP | The distinction the brief asks for: JSUE is a *mod*, not a patch. It is the precedent for "an opt-in non-parity ruleset", not for a fix pack. Its one famous bug fix here is In Shining Armor. |
| **JIP LN NVSE** (jazzisparis) | 57.x | **Engine behaviour in code**: perk entry points (positive chem duration applying to all ingestibles), projectile/impact data taken from the actor instead of the projectile, hit dialogue, lights on projectiles and explosions, modified weapons shown as base on actors, hardcore variables unbounded, the "sink" crash on `OffersServicesNow` | "numerous engine bug fixes", 1000+ functions | The GECK wiki's *Engine Bugs (FNV)* page keeps the list under "In JIP LN NVSE" — this is the most directly reusable list for an engine, because each item is a rule, not a record |
| **lStewieAl's Tweaks and Engine Fixes** (StewieAl) | 10.05 | Engine fixes (crash/UB, DT-DR not updating on non-player actors equipping armour, Blackjack luck-5 reshuffles, pickpocket on creatures, tumbleweeds, ragdoll in first person) **plus** optional gameplay tweaks | dozens of `Vanilla BugFix:` entries; the fix set is a category of its own | The repo already mines this plugin for *tweaks* and deliberately drops its Fixes category: `docs/design/tweaks.md` "What is left out — Fixes … the owner: 'if there are any fixes for the engine skip them we dont need fixes'" |
| "Stewie Tweaks — A Strictly Fixes INI" (KaptainCnucklz) | 1.0 | Nothing new: it turns on the five fixes Stewie ships **off by default** | 5 | Precedent worth copying: even the community's fix plugin ships some fixes disabled by default because they have gameplay implications. |
| **Improved AI (Navmesh Overhaul)** (Inthegrave) / **Navmesh Fixes and Improvements** (sandbox6) | 5.0 / 5.0 | Navmesh only: missing edge connections, sunken nodes, unfinalized cells and mismatched borders, missing doorway navmesh, islands, cover | "virtually every navmesh" with broken edge links | Navmesh is data, not code: these are NAVM overrides. The engine's `fnvtool nav` already reads them as data. |
| **New Vegas Uncut 1–8, Outside Bets, Freeside Open, Uncut Wasteland** (MoBurma, sandbox6 et al.) | various | **Restoration**, not repair: cut quests (Rotface to Riches, A Van Graff Scorned, Pacer's Gambit), disabled NPCs, cut scenes, the split Freeside worldspace | hundreds of NPCs/scenes | Distinct class: the content never shipped. Some *also* fix bugs that made shipped content unreachable ("numerous bugs and oversights meaning large parts of content that did ship … simply don't work"). |
| **FPGE — Functional Post Game Ending** (kazopert) | 2026 builds | Restoration of the post-ending world, plus a published table of which quests must fail for each ending | one large quest/script system | The best example of a *design* restoration with an explicit rules table; also the closest thing to a "quest-fix compilation" that is documented as rules rather than record edits. |
| Quest-fix odds and ends: "The Moon Comes Over the Tower — Restored", "Legion–Brotherhood Alliance", YUP's quest section | — | One broken quest each | small | Most "quest fix compilations" are YUP plus a handful of single-quest mods; there is no second YUP. |

### 2.2 What the classes mean for an engine

The four classes behave completely differently under a parity charter, and the report's
policy hinges on separating them:

- **A — the original program's defects** (crashes, 2 GB limits, frame-time, UB, the
  Gamebryo quirks): an engine written from scratch cannot inherit these. Nothing to
  switch, nothing to fix. `docs/design/tweaks.md`'s "we don't need fixes" ruling is
  correct *for this class* and is about this class.
- **B — defects in the shipped records and scripts**: a record-driven engine reproduces
  them **by construction**, because the record *is* the specification. In Shining Armor is
  the pure case: the engine is right and the game is wrong. This is the class the owner is
  complaining about, and the only one where "fix it" and "keep parity" actually fight.
- **C — design overhauls** (JSawyer, JSUE, and arguably Stewie's *tweaks*): not bug fixes
  at all. They belong behind the settings page, which is where `docs/design/tweaks.md`
  already puts them, with the owner-review process deciding defaults.
- **D — restorations** (New Vegas Uncut, FPGE): content that never shipped. Offering it is
  a *feature*, and the honest framing is "run this mod", not "we fixed a bug".

### 2.3 Two things the survey turned up that bear on policy

**(a) A bug-fix pack is itself a source of bugs.** UPNVSE+ 1.6.8 exists to fix a bug YUP
13.9 and lower introduced: YUP's explosion-immunity script disabled chance-based creature
spawns permanently, and YUP 13.9.1 then had to fix the fix again [documented: both
changelogs]. Any built-in fix set needs the same discipline: an ID, a version, a note of
what it changes, and a way to turn one off.

**(b) "Fixes off by default" is already community practice.** Stewie ships five fixes
disabled because they change play; a whole mod exists to switch them on. Our default-off
master switch is not unusual — it is the norm.

---

## 3. Policy and mechanism

### 3.1 The collision, in the charter's own words

- `parity-lab/AGENT.md`, "Never" 1: "Never edit goldens, scenario definitions, tolerances,
  or comparators to make a test pass." 2: "Never special-case scenario inputs. No `if
  plugin == "FalloutNV.esm"`, no FormID allow-lists, no hard-coded expected values. Fixes
  must generalise."
- `CONTRIBUTING.md` repeats both for people.
- `docs/design/tweaks.md`: "Fixes (the plugin's Fixes category): workarounds for the
  original's bugs. The owner: 'if there are any fixes for the engine skip them we dont need
  fixes'. NVForever is its own engine and does not carry those bugs over."

Read together, the charter says: **the default build must behave like the original,
including where the original is wrong, and the definition of "like the original" lives in
goldens nobody may touch.** A fix is therefore only legitimate as an *explicit, named,
documented divergence that is off in the parity configuration* — which is exactly what the
owner asked for ("an opt-in, documented setting").

Note the tension AGENT.md rule 2 creates and how the switch resolves it: a registry of
shipped bugs is, by nature, a FormID-keyed allow-list. That is acceptable **only** because
it is unreachable when `ShippedBugs=off`. The gate is the setting, not a code path: no
`if fix_on || formid == …` anywhere, and nothing in the parity path may consult the
registry at all.

### 3.2 The proposal

**Surface** (what the owner asked for, spelled out):

```ini
[Fix]
; off = the original game's behaviour. This is the default and the parity lab's setting.
ShippedBugs=off

; One row per fix, each off unless set. Names are the catalogue's ids.
fix-in-shining-armor=off
fix-pyromaniac-burn=off
fix-sneering-imperialist=off
```

- Master first: `ShippedBugs=off` forces every row off, whatever the rows say. A player who
  wants "the patched game" sets one key; a player who wants one fix sets one row.
- **Where the rows live in the settings page**: two options, both consistent with existing
  code (this is an owner call, §3.8):
  1. the **Tweaks** tab, under a "Shipped bugs" heading, keys `fix-…` — least new UI, and
     `tweaks.md` is already the catalogue of "off unless set, each with its source"
     (`engine/nvf-play/src/tweaks.rs:21`, `switch!` at `:1012`);
  2. a new **Fixes** tab (`settings_layout.rs` `TAB_ORDER`), which makes the non-parity
     nature obvious at a glance.
  Recommend (1) with `fix-` keys, because the master switch is a *file* setting and does
  not need a tab.
- **Where the master key lives**: `[Fix]` in `NVForever.ini`, beside `[Game] Path`, not in
  `[Settings]`. `settings.rs` preserves foreign sections when it rewrites
  (`engine/nvf-play/src/settings.rs`, test
  `switches_are_kept_beside_the_game_folder_and_read_back`), so a separate section is a
  small, self-contained read/write, and it keeps "a player's settings" diffable from "the
  parity configuration".

**Code**:

- `crates/fnv-game/src/fixes.rs` (new): `struct Fixes { shipped_bugs: bool, in_shining_armor: bool, … }`
  with `fixes::apply(&mut GameData) -> Vec<&'static str>` returning the ids applied.
- Called once from `GameData::build` (`crates/fnv-game/src/data.rs:1828`), after the
  `perks` map is filled — the same place a patch plugin's override has already been
  resolved, so a fix composes with the load order instead of fighting it.
- The representation already exists: a perk's session copy is `PerkDef` in
  `crates/fnv-game/src/nvse_lu3.rs:44` (`perk_edits`), made by `perk_entry_mut` (`:117`)
  for the extender's `SetNthPerkEntry*` functions. A fix is the same kind of edit, made
  once at load instead of by a script — a condition's parameter is a
  `Condition { params: Vec<ArgValue>, .. }` (`crates/fnv-game/src/cond.rs:81`), so
  "parameter 2 → 34" is a two-line edit.
- Logging, so every run's log proves its configuration:
  - none: `fixes: all off (the original's behaviour)`
  - some: `fixes: In Shining Armor (the perk's Energy Weapons condition)` — one line each,
    at load.

**Documentation**:

- `docs/design/shipped-bugs.md`, in the shape of `docs/design/tweaks.md` and
  `docs/settings-reference.md`: one table row per fix with **id, form, vanilla behaviour,
  fixed behaviour, evidence (record bytes + public citation), code site, setting name,
  smoke scenario, parity status**. A fix without, say, a citation for the *vanilla*
  behaviour does not get a row.
- One bullet in `docs/owner-review.md` per fix that a player would notice (that file's
  convention: one bullet in the right tier, what was chosen, what changes if ruled
  otherwise, with the spec link; a ruling deletes the bullet and is noted in the spec).
- Each fix also gets its own spec note section (`docs/spec-notes/…`) if it changes a rule
  the spec describes; that is where the `[observed]/[documented]/[hypothesis]` trail lives.

### 3.3 The fix contract (admission rules)

A fix may be merged only when all of these hold. This is the part that keeps the lab
honest, and it is deliberately stricter than "the community fixed it".

1. **The vanilla behaviour is evidenced** from the game's own data (record bytes, decoded
   here) *and* a public description of the bug. "The wiki says so" alone is not enough for
   a rule we will hard-code.
2. **The engine currently reproduces it**, shown by a log line or a test. If NVForever is
   already "fixed" by accident, there is nothing to switch — that is a *parity gap* to
   report, not a fix to add (§3.7).
3. **The fix is expressible as a rule**, not as a FormID allow-list where a rule exists
   (test the weapon's skill, the armour's type, the actor's faction — not "these 26 forms").
   Where the shipped data *is* the only source of truth, the row must say so.
4. **It is off by default**, has an id, a doc row and a log line.
5. **A smoke scenario runs both ways**: off = vanilla numbers, on = fixed numbers. Smoke
   scenarios are additive (`tools/smoke/scenarios.toml`), so this touches no golden.
6. **It does not touch parity-lab goldens, scenarios, comparators or tolerances.** A fix
   that would need one of those edited is rejected — the answer is a smoke scenario and a
   doc row instead.

### 3.4 The parity lab: no change needed

The important mechanical fact: **the lab's game candidates already read no INI**.
`SettingsFile::for_run` (`engine/nvf-play/src/settings.rs:88`) returns "no file" for an
unattended run without `NVFOREVER_HOME`; a run is "unattended" when any `NVF_PLAY_TEST_*`
variable is set (`engine/nvf-play/src/test_aid.rs:486` `Unattended::from_env`), which is
exactly how `candidate.env` launches the engine
[observed: `parity-lab/scenarios/layer5_ext.json`, `kind: "game"`]. So fixes default to off
in a lab run *by construction*, and the load-time log line proves it.

If a run is given `NVFOREVER_HOME` (a sterile home is fine and probably desirable), the
home's `NVForever.ini` applies — so the recommendation is: **keep the lab's home sterile,
and never put `ShippedBugs=on` in a home used for capture.** That is configuration, not a
scenario edit, and it is the maintainer's call.

The one thing NOT to do: give the lab a `--fixes off` argv switch. It reads like a
scenario/tolerance change and it invites someone to pass `off` to make a golden pass. The
absence of an INI is a better guarantee than a flag.

### 3.5 Where most YUP fixes actually belong

This is the finding that most reduces the size of the problem. The engine already resolves
record overrides by load order (`GameData::form_overrides`,
`crates/fnv-game/src/data.rs:920`), so **a YUP-style record patch is just a plugin** — a
mod, not a divergence. A player can load a patch plugin today; the parity lab does not care,
because it captures whatever load order it is told to.

So the engine-shaped set — the set that needs a `[Fix]` row — is not "YUP's 3,000 lines".
It is the bugs where the defect is in the **evaluator**, not the data:

- a condition parameter that names a thing no form can hold (In Shining Armor);
- a hard-coded membership list standing in for a rule (armour type, faction, weapon skill);
- a perk whose effect is applied at the wrong moment (always, instead of on the hit);
- a bonus that never reaches the secondary damage path (Pyromaniac's burn);
- a rule that is order-dependent in the original (DT multiplication before/after armour).

Those are few, they are each worth a row, and each one is a genuine improvement the engine
can offer without shipping game data or a patch plugin. Everything else should be answered
with "load the patch plugin", and later with `docs/design/code-mods.md` (approved
2026-11-02) as the home for community fix packs that need code — noting its §1.2 non-goal:
code mods do not ship asset or record content either.

### 3.6 What not to do

- **No fix inside the parity path.** Not `if cfg!(debug)`, not a default-on fix.
- **No FormID-keyed special case in the evaluator.** The ids live in the registry, keyed by
  setting, and the registry is read exactly once at load.
- **No "while we are here" improvements** in a fix's diff. One bug, one row, one log line.
- **No copying of a patch mod's files or code.** The clean-room rules (`LEGAL.md`, "Sources
  we use") allow its *description* and the game's own records, and nothing else — which is
  what `docs/design/tweaks.md` already says about Stewie's plugin ("the plugin's DLL is not
  opened, and none of its files or text are copied").
- **No fix that cannot be turned off in the same session** in the sense that matters: read
  at load, so a save made with a fix on is not silently reinterpreted when it is turned
  off. A save's persisted values were computed under the fix; document that.

### 3.7 Owner decisions this creates

Written in `docs/owner-review.md`'s shape, for the maintainer to rule on:

- **Is `[Fix]` wanted at all, or is "load the patch plugin" the whole answer?** The second
  is the cheaper, more parity-pure position and covers class B's majority. The first is
  what makes the engine better than the original where the original is broken. (Owner's
  question, not ours.)
- **If yes: which tab?** Tweaks (recommended) or a new Fixes tab.
- **If yes: what is the default for a new player?** Off (parity, recommended) or on
  ("shining armor" position)? The master key makes this one line to flip, and the parity
  lab is unaffected either way because it reads no INI.
- **Does "on" change the meaning of a parity failure?** Recommendation: the lab report
  gains no column; the log line is the record. Anything else invites the golden-editing
  rule to be stretched.

---

## 4. Three candidate fixes

All three were chosen against the brief's three tests: community-documented, implementable
as a rule in the engine (not a script-data edit only), and testable in a *smoke* scenario
(no parity-lab file is touched). Each already has an adjacent scenario to copy from.

| # | Fix id | Symptom | Community fix | Where it goes | Setting |
|---|---|---|---|---|---|
| 1 | `fix-in-shining-armor` | The perk grants no DT ever (both the +5 and the hidden +2) | YUP v1; Nexus 44721; JSawyer | `crates/fnv-game/src/fixes.rs`, called from `GameData::build`; edits the two perks' `IsWeaponSkillType` parameter 2 → 34 | `fix-in-shining-armor=off` |
| 2 | `fix-pyromaniac-burn` | Pyromaniac's +50 % boosts the impact but not the burning damage | UPNVSE+ "Pyromaniac Damage Fix" (optional) | the burn path: `Game::effect_health_damage` / `nvf-play` `combat/hit_effects.rs` | `fix-pyromaniac-burn=off` |
| 3 | `fix-sneering-imperialist` | The perk tests four *races* named after ethnicities, so it hits non-raiders of those races and misses DLC raiders | UPNVSE+ "Sneering Imperialist Expanded" | the condition rule: race test → faction test, in the fix layer | `fix-sneering-imperialist=off` |

### Candidate 1 — In Shining Armor (`fix-in-shining-armor`)

- **Symptom.** Put on Metal Armor with the perk and take a laser hit: DT is the armour's
  DT, not +5. The Pip-Boy/console DT never moves. Both the +5 and the eyewear's +2 are
  dead [observed: the records, §1.2–1.3].
- **Community fix.** YUP v1 and the dedicated Nexus 44721; JSawyer spells the change out
  ("get the Attacker Weapon as EnergyWeapons") [documented: their pages]. The mod also
  reports the second defect (the bonus showing while merely holding an energy weapon),
  which is the *run-on tab* question — see the note below.
- **Where it goes.** `crates/fnv-game/src/fixes.rs`: for `0x0100F216` and `0x0100F217`,
  walk each entry's conditions and change the `IsWeaponSkillType` parameter from
  `ArgValue::Int(2)` to `ArgValue::Int(34)` (`crates/fnv-game/src/cond.rs:81` for the
  shape). Nothing else changes: `entry_point_entries` already groups by tab and requires
  every tab (`crates/fnv-game/src/perks.rs:458`), `get_equipped` already expands a FormList
  (`crates/fnv-game/src/functions/items.rs:221`).
- **Optional second half** (a second row, `fix-in-shining-armor-lists`, or the same row):
  the 25-form list `NVDLC01ArmorVsBeamTorso` omits NCR Salvaged Power Armor, Gecko-Backed
  Metal Armor, Riot Gear and the Lonesome Road marked armours. A *rule* form of the fix
  ("armour whose ARMO type is metal/power") would generalise, but the shipped list is
  curated in a way no rule reproduces exactly, so this half is better left to a patch
  plugin (§3.5). State that in the doc row rather than pretending the rule is the same.
- **Smoke scenario** (`perk-in-shining-armor`, new; copy `perk-combat-entry-points` at
  `tools/smoke/scenarios.toml:3929`): god mode in Goodsprings, console
  `player.addperk NVDLC01InShiningArmor` + `player.additem <MetalArmor> 1` + equip, then
  shoot Easy Pete with a laser pistol twice and with the 10 mm twice. Expected log
  (`engine/nvf-play/src/combat.rs:3056` prints the defender's entries and the DT):
  - off: `target []`, DT = the armour's;
  - on: `target [In Shining Armor]`, DT +5 against the laser hit only — which also proves
    the perk is *per hit* and not always on.
  Two runs of the same scenario (one with the ini key set) is the whole test; no golden.
- **Parity risk.** None when off: the current behaviour *is* the record's. When on, it is a
  divergence in exactly one perk, documented, named and logged.

### Candidate 2 — Pyromaniac's burning damage (`fix-pyromaniac-burn`)

- **Symptom.** With Pyromaniac, a flamer's initial hit is ×1.5 but the burn that follows is
  unchanged, so the perk is worth much less than its description ("+50 % damage with
  fire-based weapons") reads.
- **Record evidence.** PERK `0x00031DB2` `Pyromaniac`, one entry point **0 (Calculate
  Weapon Damage)**, `Multiply Value` 1.5, conditioned on `IsInList`
  (fn 372) on tab 1 (the weapon) against FLST `0x00031DA6` **`PerkPyromaniacWeapons`**
  [observed]. The burn is not a weapon hit at all: it is the weapon's object effect
  (`NVFlamerEffect`-style fire damage over time), applied by
  `Game::apply_hit_effect`/`effect_health_damage` with no perk lookup
  [observed: `crates/fnv-game/src/combat.rs:515` and `docs/spec-notes/hit-effects.md` §4;
  **the "no perk lookup" half is [hypothesis]** and one smoke run settles it].
- **Community fix.** UPNVSE+ lists "Pyromaniac Damage Fix (optional): Burning damage from
  weapons and incendiary ammo types will receive +50 % damage if you have the Pyromaniac
  perk, as is inferred by the perk's description" [documented]. Note the honest framing in
  that sentence: it is *inferred*, not a record statement. The doc row must say so.
- **Where it goes.** `crates/fnv-game/src/combat.rs` `effect_health_damage` (the function
  already takes the caster): when the fix is on and the caster has Pyromaniac and the
  effect came from a weapon in `PerkPyromaniacWeapons`, multiply by 1.5. The rule is "the
  caster's weapon-damage perks apply to the fire it set", which is implementable and
  testable; the *damage type* has to be carried with the effect (the effect knows its
  source weapon) — that is the only real design work.
- **Smoke scenario.** Extend/duplicate `flamer-burns-npc` (`docs/spec-notes/hit-effects.md`
  §4's smoke list; existing shape in `tools/smoke/scenarios.toml`): burn Ringo with a
  flamer, read the per-second damage log; off = 4, on = 6 for a `NVFlamerEffect`
  magnitude-4 burn.
- **Parity risk.** The fix changes damage-over-time, which is *feel*, and it interacts with
  the repo's own "[design]: repeated hits" rules — so the doc row must say it changes a
  number the owner already has an opinion about (`docs/owner-review.md` tier 1, combat
  numbers). That is a reason to keep it a separate row, not to fold it into a "fix pack".

### Candidate 3 — Sneering Imperialist's race list (`fix-sneering-imperialist`)

- **Symptom.** The perk's +15 % damage / +25 % accuracy applies to NPCs who are not raiders
  at all, and misses some DLC raiders.
- **Record evidence.** PERK `0x0100F67B` (HonestHearts), entry 0 ×1.15 and entry 8 ×1.25,
  each with **seven OR-ed `GetIsRace` (fn 69) conditions**, four of which are the base
  races `CaucasianRaider` `0x0004BB8D` (FULL "Caucasian"), `AfricanAmericanRaider`
  `0x0004BF72`, `AsianRaider` `0x0004BF71`, `HispanicRaider` `0x0004BF70`, plus three
  Honest Hearts race forms [observed]. The perk's own description says "various tribal and
  raider characters" — the race forms are the stand-in for "raider".
- **Community fix.** UPNVSE+ "Sneering Imperialist Expanded": "Changes the perk conditions to
  detect raider types by their faction, rather than their race. The 'raider' races were
  also used for other unkempt-looking NPCs, which means they too would be affected by the
  perk in the vanilla game" [documented].
- **Where it goes.** The fix layer rewrites the seven `GetIsRace` conditions into
  `GetInFaction` against the raider/tribal factions the perk intends (the faction set must
  be argued in the doc row — "which factions count as a raider" is itself a judgement).
  A rule-shaped alternative: "the target is in a faction whose name matches …" is *not*
  acceptable (it is a string rule); the row must name the factions.
- **Smoke scenario.** `perk-sneering-imperialist` (new, copy `perk-combat-entry-points`):
  give the player the perk, shoot a real raider and a non-raider of one of the four races;
  off = both take ×1.15, on = only the faction member does.
  **UNVERIFIED:** which shipped non-raider NPC uses one of those four races. Finding one
  is a one-line data query (`fnvtool actor …`/`esm inventory`) and may need an observer
  check; until then the scenario has no target for its second half, so this candidate is
  *implementable but not yet testable end to end*. That is why it is third.
- **Parity risk.** Low (two conditions on one perk), but the "which factions" judgement is
  the kind of design call that `docs/owner-review.md` exists for.

### Why not these (considered and dropped)

- **Hit the Deck / Stonewall's "DT while merely holding a grenade"** (YUP's fix, mod 44738).
  The interesting finding is the reverse of a candidate: NVForever evaluates entry 56 only
  *on a hit*, with the attacker's weapon on tab 2 (`engine/nvf-play/src/combat.rs:2966`),
  so it may already implement the *fixed* behaviour and therefore silently diverge from
  the original's pip-boy DT. If so, that is a **parity gap to report**, not a fix to add —
  and it needs an observer capture before anyone claims it. [hypothesis]
- **Perk lists that omit DLC variants** (Grunt's DLC weapons, light-armour perks): data
  completeness — a patch plugin, not engine code (§3.5).
- **Non-persistent actor spawn ("every other cell load")**, **merchant restock eating sold
  items**, **DT-multiplication perks**: all famous and all engine-shaped, but none of them
  is *verified* to be reproduced by NVForever here. Each is a good fourth/fifth row once
  someone shows the engine currently does the wrong thing (fix-contract rule 2).
- **JSawyer/JSUE balance**: not bug fixes. They belong to the tweaks/owner-review process,
  which already handles "our numbers are our own".

---

## 5. Evidence table

| Claim | Evidence | Tag |
|---|---|---|
| "In Shining Armor" is a perk, `0x0100F216`, DeadMoney.esm, with a hidden +2 companion perk `0x0100F217` | decoded records; `strings` of DeadMoney.esm | observed |
| Its name puns on "a knight in shining armor" | the wiki's "Behind the Scenes"; icon path `NVDLC01perk_night_shining_armor.dds` | documented + observed |
| The perk grants +5 DT vs energy weapons in metal armour, +2 with reflective eyewear | `DESC`; `EPFD` 5.0 and 2.0; `GetEquipped` on FLST `NVDLC01ArmorVsBeamTorso` (26 forms) and `0x0100F214` | observed |
| The perk never fires because the condition asks for skill **2** not **34** | the record's `IsWeaponSkillType` parameter; `ENERGY = 2` / `ENERGY_WEAPONS = 34` in `crates/fnv-game/src/actor_values.rs:39,61`; `is_weapon_skill_type` compares a weapon's skill index | observed |
| YUP v1 fixed it; a dedicated mod and JSawyer did too | the wiki's Bugs section; Nexus 44721's description; the JSawyer change list | documented |
| NVForever reproduces it faithfully | entry 56 per hit with `[attacker, weapon]` (`combat.rs:2966`); tab-grouped conditions (`perks.rs:458`) | observed |
| The perk audit scores it "works" | `docs/handoff/perk-audit-2026-10-23.md:387,431` | observed |
| YUP is pure bug fixes, ~3,000-line changelog, v13.9.1 | its description and the wiki's mod page | documented |
| UPNVSE+ supersedes UP+ and Unofficial Patch NVSE; v1.7.3 | mod 71239's description and changelog | documented |
| JSUE is a design overhaul that carries YUP's fixes | mod 61592's description/changelog ("carried forward YUP fixes") | documented |
| JIP LN fixes engine-code bugs (list kept on the GECK wiki's Engine Bugs page) | the wiki's "Engine Bugs (FNV)" → "In JIP LN NVSE"; JIP's changelog | documented |
| Stewie's Tweaks' Fixes category is deliberately not built | `docs/design/tweaks.md` "What is left out" | observed (repo) |
| Some Stewie fixes ship off by default, and a mod exists to turn them on | "Stewie Tweaks — A Strictly Fixes INI" (mod 84180), 5 keys | documented |
| Navmesh fixes are NAVM data overrides | Improved AI (mod 81003) and Navmesh Fixes and Improvements (mod 62041) changelogs | documented |
| New Vegas Uncut / FPGE restore content rather than repair it (Uncut also repairs what made shipped content unreachable) | their descriptions | documented |
| A fix pack can introduce bugs (YUP's spawn bug, fixed in UPNVSE+ 1.6.8 and YUP 13.9.1) | both changelogs | documented |
| The engine reads records to build `GameData` once; overrides resolve by load order | `crates/fnv-game/src/data.rs:1828`, `:920` | observed |
| A perk's session edit already exists as a `PerkDef` copy | `crates/fnv-game/src/nvse_lu3.rs:44,117` | observed |
| Lab game runs read no INI (unattended + no `NVFOREVER_HOME`) | `engine/nvf-play/src/settings.rs:88`, `test_aid.rs:486`; `parity-lab/scenarios/layer5_ext.json` | observed |

## 6. Open questions (for the observer / the maintainer)

1. **Hit the Deck / Stonewall**: does the original's Pip-Boy DT rise while you merely hold a
   grenade? If yes, NVForever already diverges (it evaluates entry 56 per hit) and needs a
   documented decision *before* any fix work — this is the one case where the engine may be
   accidentally non-parity today. [hypothesis]
2. **In Shining Armor's second half**: does the original apply the +5 while holding an
   energy weapon without being hit (the 44721 mod says yes)? Same shape, same question.
3. **Pyromaniac**: does the original's burn really get +50 %? The mod infers it. One
   observer capture of a flamer burn with and without the perk settles it.
4. **Sneering Imperialist**: which shipped non-raider NPCs use the four raider races (needed
   for the smoke scenario's second half).
5. **Policy**: the four owner decisions in §3.7. None of them is a code change until the
   first is ruled on.
