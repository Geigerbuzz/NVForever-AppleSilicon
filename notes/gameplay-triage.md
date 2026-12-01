# Gameplay bug triage — NVForever (2026-11-16)

Repo read (read-only): `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
Tree read: `exp-preprocess-cache` (its HEAD at triage time, `ab0147c`, from `main` `f4dbc82`).

**Rules observed:** nothing was built, tested or launched; no tracked file was edited. The
two patches are written against copies of the sources and are meant for the coordinator to
apply and run in the shared lane. No test expectation and no golden was changed.

Diagnosis method, because it matters for how much to trust each item below:

- Read `docs/outstanding.md`, `docs/status.md`, `docs/owner-review.md`, `docs/handoff/`
  (issue sweep, playtest list 7, quest sweep, observer checks), `tools/smoke/scenarios.toml`
  (all `known_failing` marks plus the newest scenarios) and `git log/status`.
- Then **checked every candidate in the code**, not only in the docs. This matters: a
  sizeable share of the handoff prose is stale relative to the tree (examples:
  `observer-checks.md` still says a scripted `Activate player` on a talking activator opens
  nothing “(#1111)” while `mq-walkthrough` records #1111 as done; `combat-rules.md` still
  lists “creature parts are not checked in play” and “NPCs' shots are not built”;
  `status.md`'s Menus row still calls the weapon wheel “designed, not built” while the
  Hotkeys row calls it built). So docs were used to *find* candidates, and code plus its
  own unit-test fixtures to *confirm* them.
- Where a candidate's ground truth is only in the original game, it was left for an owner
  decision or an observer capture (see §3).

---

## 1. Shortlist (five candidates)

| # | Bug | Symptom | Evidence | How it would be tested | Difficulty |
|---|---|---|---|---|---|
| 1 | Julie Farkas is offered the Generic quest's Goodbye | A top-level topic list that the data gives no Goodbye now opens one, and choosing it says a placeholder line; `#1595`'s “leave with Tab” case disappears | `tools/smoke/scenarios.toml:3465` `talk-julie-topic-list-leave` (`known_failing`, since #2378); `crates/fnv-game/src/dialogue.rs:399-411`; `docs/handoff/observer-checks.md` check 127; `docs/design/dialogue-play.md:105` | existing smoke `talk-julie-topic-list-leave` | Low code, **blocked**: the original's answer is unknown |
| 2 | `softlock-hardin-training` still carries two `known_failing` marks | The suite reports a soft lock that the tree says was fixed (#2309/#2399) | `scenarios.toml:30159-30171` vs the newer `restrained-dialogue-package` at `:1984`; `carry.rs:1619,1624-1646` (the fix, with `#2309` comments); `docs/handoff/issue-sweep-2026-11-13.md` (“#2309 PR #2399”) | the scenario itself | **Not an engine bug**: stale test marks; removing marks without a run is not justifiable |
| 3 | An explosion at the player's feet sometimes deals no damage | Firing a 40 mm grenade at one's own feet kills on some runs, not others (#1581) | `scenarios.toml:11990` `g5-self-kill-1`; `docs/spec-notes/combat-rules.md:913-931` (the 0.5-unit normal clearance is explicitly a *hypothesis*) | the scenario, repeated; needs a runtime trace | **Blocked**: cause is unproven and needs repeated runs/capture |
| 4 | A voice type without Allow Default Dialog can say a quest's lines when its gate condition **failed** but another OR branch passed | An NPC with a unique voice can leak into lines no condition names it for | `crates/fnv-game/src/dialogue.rs:388-411`; the rule it implements is `docs/spec-notes/actor-flags.md` §9; OR semantics `crates/fnv-game/src/cond.rs:216-242` | new synthetic case in `crates/fnv-game/tests/voice_gate.rs` (headless) | **Low** — chosen |
| 5 | `fNPCMaxGunWobbleAngle` is read from the load order and never applied | A GMST the design says caps NPC gun wobble is dead; a load order/INI that lowers it is ignored | `crates/fnv-combat/src/tuning.rs:78,165,270`; no consumer anywhere (grep); `docs/design/combat.md:302`; call site `engine/nvforever/src/npc_combat.rs:2845` | unit test on the new `npc_cone`, plus `combat-violet` / `combat-dogs` unchanged | **Low** — chosen (only shots already wider than 15° change; see §2.2) |

Two strong candidates that were *not* chosen and belong to the rejected list:

- **The Incinerator's burn drains 4 Health/s against the original's 1–2**
  (`docs/spec-notes/combat-rules.md:1859`, `docs/outstanding.md` §4). It is a real
  wrong-vs-original figure, but the cause is explicitly “unknown: needs a capture of one
  burn”. Guessing a constant would be a parity gamble.
- **`combat-dogs` (13 blows vs 15–25)** and **`combat-violet` (8 hits vs 9–15)**: both are
  older marks whose notes name setup/environment causes (start-up message boxes holding the
  clock; Violet's run to cover), not an engine defect. Re-marking them needs a run, not a
  patch.

---

## 2. Chosen bugs and fixes

### 2.1 Chosen 1 — the Allow Default Dialog voice gate accepts a quest gate that did not pass

**Symptom (and why it is a bug rather than a design choice).** The GECK rule for a voice
type whose VTYP clears “Allow Default Dialog” is that a line must *include* one of six
speaker-naming condition functions for that voice type to say it
(`docs/spec-notes/actor-flags.md` §9). #2378
extended that, by hypothesis, to the line's **quest** conditions, because ED-E's greetings
have no conditions of their own and their quest names ED-E. The note in the code (and in the
doc) says the quest's gate conditions “have to pass too”. The implementation only checks
that such a function is **present** somewhere in the quest's condition list:

- `crates/fnv-game/src/dialogue.rs:388-397` evaluates the quest's whole condition list and
  accepts it if `combine_results` passes;
- `crates/fnv-game/src/dialogue.rs:406-411` then decides the voice gate with
  `q.conditions.iter().any(gate)` — presence, not `passed`.

Condition lists are OR-groups joined by AND (`combine`, `crates/fnv-game/src/cond.rs:216-242`).
So a quest whose conditions are, say,
`GetIsID(ED-E) == 1 OR GetStage(Q) == 0` passes for *any* actor through the stage branch,
and yet its `GetIsID(ED-E)` gate opens the quest's lines to every non-default voice type.
That is wider than both the wiki rule and #2378's own stated rule. It is also the kind of
leak that makes “who may say this line” impossible to audit from the data.

This is adjacent to candidate #1 (Julie's Goodbye) but **not the same bug**: in Julie's case
the Generic quest has a `GetIsVoiceType` condition that genuinely passes for her
(`docs/handoff/quest-sweep-2026-11-14.md`, “Worth a look”), so this patch does not and
should not change `talk-julie-topic-list-leave`. That item still needs observer check 127.

**Root cause.** `crates/fnv-game/src/dialogue.rs:408`: a quest gate is detected by
`conditions.iter().any(...)` instead of by inspecting the per-condition results that
`eval_conditions` already returned a few lines above.

**Fix.** Remember whether a *gate condition that passed* exists while the quest conditions
are evaluated, and use that instead of re-scanning the list. One file in the engine, one
synthetic test. It does not touch the VM, the compiler, the goldens or any record data.

Patch: `reports/patches/gameplay-dialogue-voice-gate.patch`

```text
crates/fnv-game/src/dialogue.rs          (7 lines added, 2 replaced)
crates/fnv-game/tests/voice_gate.rs      (fixture: a quest with an OR'd gate; one test)
```

**Verification (coordinator, not run here).**

- Headless: `cargo test -p fnv-game --test voice_gate` — the new
  `a_quest_gate_that_fails_for_the_speaker_does_not_open_its_lines` must pass, and the
  existing `a_quests_condition_on_the_speaker_opens_its_lines_to_a_voice_without_default_dialogue`
  must still pass (this is the guard against over-blocking ED-E).
- Game smoke: `ede-repair-greeting` and `mq-companion-ede` (the #2378 cases that must keep
  working), and `quest-sweep` (tool; its `goodbye_less_top_levels = 9` and
  `conversation_traps = 0` counts must not move).

**Risk / honesty.** The affected population is actors with a non-default voice type whose
quest has a gate condition in a *failing* OR branch. I did not have the ESM here to count
them, so the blast radius is unmeasured; the change can only ever *withhold* a line, never
grant one, so it cannot newly leak dialogue. If a shipped scene turns out to depend on the
loose reading, the failure will be a silent missing line, and the fix is to add a passing
gate condition to that line/quest rather than to revert.

---

### 2.2 Chosen 2 — `fNPCMaxGunWobbleAngle` is a dead setting

**Symptom.** The engine reads `fNPCMaxGunWobbleAngle` from the load order into
`fnv_combat::tuning::Rules` (`crates/fnv-combat/src/tuning.rs:78,165,270`) and nothing ever
reads the field (checked with a whole-tree search: only the definition and the setter). The
design says it shapes NPC accuracy — “For NPCs the total is scaled up by
`fNPCMaxGunWobbleAngle` (15)” (`docs/design/combat.md:302`) — and the NPC shot path computes
its cone with no reference to it (`engine/nvforever/src/npc_combat.rs:2845` before the
patch). Consequences:

- a load order or an INI that *lowers* the setting is silently ignored, and even at
  FalloutNV.esm's 15° the cap is the only thing that would hold a very loose weapon's shot
  (a wide Min Spread at low skill) at its documented maximum;
- the reading of the setting is untested and untestable, and the code that is supposed to
  embody the rule has no test tying it to the setting.

This is deliberately a **wiring** fix, not a balance change: at FalloutNV.esm's 15° an
ordinary NPC shot (the cases I worked through stay at roughly 5–12°) is left exactly as it
was; only a shot that is *already wider* than 15° — a loose weapon at low skill — is held
there, which is what a “maximum wobble angle” means. I am *not* proposing to implement
“scaled up by 15” literally (15× would be absurd and would fight owner-review item 2, “NPC
gunfire is maybe too deadly”); that reading needs the owner or a capture. What I am fixing is
the objective defect that a read setting is ignored.

**Root cause.** No consumer; the cone is built inline at
`engine/nvforever/src/npc_combat.rs:2845`.

**Fix.** A small helper, `npc_cone`, computes the NPC cone and clamps it to
`fNPCMaxGunWobbleAngle` when the setting is positive (0 meaning “nobody set it” → no cap).
The call site uses it, and a unit test pins the behaviours (a lowered cap binds; an ordinary
shot at the shipped 15° is untouched; 0 caps nothing).

Patch: `reports/patches/gameplay-npc-wobble-cap.patch`

```text
engine/nvforever/src/npc_combat.rs       (helper + call site + one test)
```

**Verification (coordinator, not run here).**

- Headless: `cargo test -p nvforever an_npcs_shot_wobble_is_capped_by_its_setting`.
- Game smoke (should be unchanged: none of these scenarios has a shot already wider than
  15°): `combat-violet`, `combat-dogs`, `combat-cover`, and one `use-weapon-*` scenario.
- Data check that the setting is being read at all: `fnvtool combat settings --data {data}`
  (the `fNPCMaxGunWobbleAngle` row should come from the load order, not from `defaults`).

**Risk / honesty.** Vanilla behaviour changes only for a shot that is already wider than
15° (none of the ordinary cases I worked through reach it), so this is low risk but also
**low user-visible value today**. It is chosen because it is the best *unblocked* second
item, not because it is the most important bug in the tree. If the coordinator prefers only
user-visible fixes, drop this patch and take “weapon considered broken below one health
point” only after a capture settles it (see §3) — that one is explicitly hypothesis-tagged
and is against the owner's 2026-10-11 rule, so I did not take it.

---

## 3. Rejected, and why

| Candidate | Why rejected |
|---|---|
| **Julie Farkas / Generic Goodbye** (`talk-julie-topic-list-leave`, #1595/#2378) | The engine behaviour follows #2378's hypothesis; whether the original offers `Generic`'s Goodbye to FemaleAdult11 is observer check 127. Changing the gate to *exclude* a genuinely passing voice-type condition would be a parity guess in the opposite direction. Needs the owner/observer. |
| **`softlock-hardin-training`'s two `known_failing` marks** | Not an engine defect: #2309 was fixed (PR #2399, `carry.rs:1619-1646`), and the newer `restrained-dialogue-package` scenario encodes the fixed flow. Removing the marks is *tightening*, but it can only be justified by a run, and the scenario's `NVF_PLAY_TEST_SCRIPT_MENUS`/line-choice path is exactly what the run would settle. No patch. |
| **Explosion self-damage misses** (`g5-self-kill-1`, #1581) | `combat-rules.md:913-931` already ships a clearance fix and calls the residual a hypothesis; without a trace of one missing blast, any change is blind. Needs repeated runs or a capture. |
| **Incinerator burn 4/s vs the original's 1–2** | Real divergence, but the docs say the cause is unknown and a capture of one burn is required. A guessed multiplier would fail parity. |
| **Weapon “broken” at 0 vs at < 1 health point** (`combat-rules.md:1693`) | Directly contradicts the owner's 2026-10-11 rule (“a weapon at zero condition is broken”, `crates/fnv-sim/src/world.rs:1450` doc). The 395-vs-400 shot evidence is suggestive but one data point; needs an owner ruling or a capture. |
| **`melee_window` is also a dead tuning field** (`tuning.rs:356,444`) | The documented 0.1 s sweep window is a `[design]` feature, not a parity rule, and combat is explicitly not a parity target. Implementing a per-frame sweep is a combat-feel change and belongs to the owner (owner-review item 3). |
| **`fNPCMaxGunWobbleAngle` “scaled up by 15×”** | Taken literally it is a 15× accuracy nerf, contradicting owner-review item 2. I implemented only the cap (chosen 2) and left the interpretation to the owner. |
| **Observers of combat running away / Guard “Remain Near” / No AI Acquire / DOOR Minimal Use** (`outstanding.md` §2) | Unbuilt or undocumented systems; some are owner decisions, and none is a “wrong vs original” fix that can be made in a few files. |
| **Holding `fNPCMaxGunWobbleAngle` etc. behind a `known_failing` test edit** | Forbidden by the project rules and by this task: no loosening of expectations. |
| **`combat-dogs` / `combat-violet` hit and blow counts** | Both notes blame setup/environment (the add-ons' start-up message boxes; Violet's run to cover). A patch would either encode a guess or hide the real comparison. Needs a run on a quiet machine. |
| **Crimson Caravan crash; shadow flicker after leaving an interior** | Not reproducible from the tree; no repro and no log. |

---

## 4. Cross-cutting findings worth a ticket

1. **Stale `known_failing` reasons are the biggest smell in the suite.** At least three are
   now wrong or duplicate a newer scenario (`softlock-hardin-training`, the two
   `ai-packages` “as on main 2026-10-11” rows, and the observer-checks prose quoted in §2.1).
   A pass of “run every marked scenario once on current main and delete/rewrite the mark”
   would restore the value of the list. That is a *test* task, not a gameplay fix, so it is
   out of scope here.
2. **Several docs claim behaviours the code deliberately does not have** (the weapon wheel in
   `status.md`, “NPCs' shots are not built” in `combat-rules.md`). Any future doc-driven
   triage will keep rediscovering the same false positives.
3. **Two tuning knobs are read and never used** (`fNPCMaxGunWobbleAngle`, `melee_window`).
   A dead-knob lint (grep the `Rules`/`CombatTuning` fields against their consumers) would
   be a cheap CI check, similar to what already exists for script stubs.
4. **The #2378 voice-gate extension has no test for the failing branch.** The existing test
   only covers “quest condition fails ⇒ quest fails”, which masks the OR case. The new test
   in patch 1 closes that gap.

---

## 5. What I could not settle without the owner or a capture

- Does the original offer `Generic`'s Goodbye to Julie (observer check 127)? This is the
  single most user-visible dialogue item in the current `known_failing` list.
- Is an NPC's gun wobble capped at 15° in degrees, or is the total multiplied? (Owner-review
  item 2 / a capture of NPC hit rates at range.)
- Does the original count a weapon with under one health point as broken (395 vs 400)?
- What is the Incinerator burn's real tick and magnitude? (One burn capture.)
- Do explosions that visibly land on the player sometimes miss by design (origin clearance),
  and what is the exact embedded-origin rule? (`g5-self-kill-1`, #1581.)
