# GRA challenge fixes

Implements the two concrete engine defects from
`reports/dlc-gunrunnersarsenal.md` §4.2 and §4.3:

- **A** — challenge weapon/victim form-list filters ignored members added at run time
  (`AddFormToFormList`), so GRA's script-added machine guns never counted for
  “Nyah! See?”.
- **B** — the type-3 (“hit an enemy”) counter ignored `SNAM`, so “Even a God-King Can
  Bleed” counted a head cripple on any actor, not only Caesar.

No build, test, clippy or game launch was run (per the task). The patch was checked with
`git apply --check` against a clean `git archive HEAD` tree; it applies cleanly.

## A — run-time form-list members

### What changed

`crates/fnv-game/src/challenges.rs`, `Game::in_list` (was lines 142–144, now 146–148):

```rust
fn in_list(&self, list: Option<FormId>, form: FormId) -> bool {
    list.is_some_and(|l| crate::functions::list_members(self, l).contains(&form))
}
```

`list_members` is the engine's merged view already used by `IsInList`, `repair_list` and
the other form-list consumers (`crates/fnv-game/src/functions/refs.rs:575-582`): it merges
`Game::list_edits` (xNVSE list edits), `Game::form_lists` (script `AddFormToFormList`,
session state) and `data.form_lists` (authored records). `in_list` previously read only
`data.form_lists`.

### Evidence from the audit

- GRA's setup script (`NVDLC05MQ00SCRIPT`) runs
  `AddFormToFormList 0x0015EAD5 0x0100084E` (and adds the GRA LMG / assault carbine /
  CZ57 / Silenced .22 SMG) to the base list `WeaponMachinegunLIST` 0x0015EAD5
  (§4.3, §1.5 “195 AddFormToFormList over 27 lists”).
- `NVDLC05ChallengeNyahSee` 0x01000A49 is a type-0 kill chain whose `XNAM` is
  `WeaponMachinegunLIST`. `IsInList 0x0015EAD5 0x0100084E` answered 1 after the script,
  but the challenge read the authored list only, so a GRA 12.7mm SMG or Bozar kill could
  never count (§4.3).
- `ShotgunSurgeonWeaponsList` (used by “Ne Ne Ne Ne” 0x01000A51) is not edited by GRA, so
  that challenge is unaffected either way.

This also fixes the same blind spot for `SNAM` victim lists (type 0), use/acquire lists
(types 9/10), marker lists (type 4) and craft ingredients (type 12), because all of them
already went through `in_list`.

## B — type-3 `SNAM` victim filter

### What changed

`crates/fnv-game/src/challenges.rs`, new `Game::hit_target_passes` (after
`weapon_passes`):

```rust
fn hit_target_passes(&self, d: &ChallengeDef, target: FormId) -> bool {
    d.form1.is_none_or(|f| f == target || crate::functions::base_of(self, target) == Some(f))
}
```

It is applied in `challenge_hit` (type 3) and in `challenge_knockdown` (also type 3), in
the same place and shape as the type-1 `KILL_FORM` victim test
(`challenges.rs:199`, `d.form1.is_some_and(|f| f == victim || Some(f) == base)`): `SNAM`
matches the reference itself or its base form.

### Semantics and evidence

- GRA `NVDLC05ChallengeEvenAGodKingCanBleed` 0x01000A6A is type 3 with `value1=1`
  (head), `value2=3` (cripple), `SNAM = FortCaesar 0x00121FEF` and `XNAM` = the
  throwing-spear weapon list. Its description is “Cripple Caesar’s head with Throwing
  Spears.” (§4.2)
- No base-game type-3 CHAL has `SNAM`: the audit decoded all 105 FalloutNV.esm CHALs,
  16 of them type 3, none with `SNAM`; the other GRA type-3 (`Ne Ne Ne Ne`) has none
  either. GRA is the only exerciser.
- `SNAM` for type 3 is not documented in the GECK field names; the narrowest reading that
  makes the record behave as its description says is “the victim’s base NPC, or the
  victim itself”, exactly the type-1 rule. It is marked `[hypothesis]` in the code comment
  and in `docs/spec-notes/challenges.md`.
- A form-list in `SNAM` is deliberately **not** read here: no record puts one on a type-3
  challenge, and reading one would broaden the filter beyond the documented narrowest
  case. This is called out in the comment.

## Behaviour for base-game challenges

- **B:** unchanged. No FalloutNV.esm type-3 challenge has `SNAM`, and `hit_target_passes`
  returns true immediately when `form1` is `None`.
- **A:** unchanged for unnmodified lists. `list_members` returns exactly the authored
  members when no script has touched the list, so every base-game challenge with an
  untouched `SNAM`/`XNAM` list counts as before. Where a script does add to a list, the
  challenge now agrees with `IsInList` — which is the point of the fix, and matches the
  audit's recommendation (§4.3: “use `list_members(self, d.form2)` … as every other
  form-list consumer does”).

## Tests

New integration test module (registered in `crates/fnv-game/tests/main.rs`):

`crates/fnv-game/tests/challenges_lists.rs`

| test | asserts |
|---|---|
| `a_script_added_form_list_member_counts_for_a_kill_challenge` | an authored `FLST` member counts; a weapon not in the list counts nothing; after calling `AddFormToFormList` (opcode 0x1233) the run-time member counts for a type-0 `KILL_FROM_LIST` challenge. Uses `KillActor` with the victim's `last_hit`, like the existing kill tests. |
| `a_type_3_challenge_snam_narrows_the_victim` | a head cripple with the wrong weapon (not in `XNAM`) does not count even on the `SNAM` base; the right weapon on another base does not count; the right weapon on the `SNAM` base counts. |

Both use the same synthetic-plugin pattern as `tests/functions.rs` (a small plugin, no
game data) and build the `ChallengeDef`s directly, as `tests/factions.rs` and
`tests/synthetic.rs` already do.

Commands (not run here):

```sh
cargo test -p fnv-game --release --test integration challenges_lists::
cargo test -p fnv-game --release --test integration challenges_lists::a_script_added_form_list_member_counts_for_a_kill_challenge
cargo test -p fnv-game --release --test integration challenges_lists::a_type_3_challenge_snam_narrows_the_victim
```

Regression tests around the changed paths:

```sh
cargo test -p fnv-game --release --test integration functions::kill_challenges_count_the_players_kills
cargo test -p fnv-game --release --test integration factions::a_planted_kill_counts_for_the_weapon_the_player_holds
cargo test -p fnv-game --release --test integration lutana::challenges_read_and_set_their_record
```

## Documentation

`docs/spec-notes/challenges.md`:

- §2 `SNAM` bullet now states the type-3 rule, with the GRA form and a `[hypothesis]` tag.
- §3 type-3 row lists `SNAM victim` as a filter.

`crates/fnv-game/src/challenges.rs` module table and the new methods carry the same
`[observed]`/`[hypothesis]` tags as the surrounding code.

## Left alone (with reasons)

- **§4.1 fixed-vendor stock** — a separate vendor/barter feature. The audit itself marks
  the original's link from the 17 moved `NVDLC05VendorContainer*` refs to each merchant's
  menu as an inference (no XMRC/XLKR points at them); implementing it needs a gameplay
  decision, not a counting fix.
- **§4.4 mod comparison cards** — UI completeness in
  `engine/nvf-play/src/pipboy/item_mod.rs::figure` for Increase Projectile Speed /
  Regenerate Ammo. Unrelated to challenge counting, and the base game has the same gap.
- **§4.5 base-game combat figures / load-order matrix** — no code fix is appropriate; it
  is a test-matrix/documentation issue, and parity goldens/scenarios are out of bounds per
  the task rules.
- **Type-3 `SNAM` as a form list** — implemented only the narrowest single-form reading;
  no master uses a list there.
- **`SNAM` on type 8 (“do damage”)** — not added: both GRA type-8 challenges
  (`Curios and Relics`, `Master of the Arsenal`) have no `SNAM`, and no other master puts
  one on a type-8 record, so adding it would be speculative and could change base-game
  results.
- The other `in_list` callers (use/acquire/craft/marker) were not otherwise changed; they
  inherit the merged-list fix.
- The zero `INFO PNAM`, dev records (`ModTest`, The Faderator) and the out-of-range
  `TestMentats` REFR were verified as non-issues by the audit and needed no change.

## Deliverable / concurrency note

- Patch: `reports/patches/gra-fixes.patch` — a `git diff` against HEAD covering
  `crates/fnv-game/src/challenges.rs`, `docs/spec-notes/challenges.md`,
  `crates/fnv-game/tests/main.rs` (the `mod challenges_lists;` line) and the new
  `crates/fnv-game/tests/challenges_lists.rs`.
- A concurrent session in this worktree rewrote `HEAD` several times during the task (a
  commit that had swept in the new test file was dropped). The patch is therefore built
  to be self-contained and was validated with `git apply --check` against a clean
  `git archive HEAD` tree, so it can be re-applied if the worktree is reset again.
