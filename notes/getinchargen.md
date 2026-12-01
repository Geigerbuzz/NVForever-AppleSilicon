# GetInCharGen (0x127C / 0x127F) — script VM fix

**Repo:** `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
**Patch:** `reports/patches/getinchargen.patch` (13 files, applies to current HEAD
`37f436c4b`)
**Date:** 2026-11-16
**Rules followed:** no cargo build/test/clippy, no game launch, no parity golden/scenario edits.

---

## 1. What the original function returns

`GetInCharGen` is a no-argument query: **1 while the character-generation flag is set,
otherwise 0** — the flag written by `SetInCharGen`:

- "Returns 1 if the character-generation state has been set (via the matching setter),
  else 0." [`schemas/script/functions.json` `GetInCharGen` row, own paraphrase of the
  GECK wiki page https://geckwiki.com/index.php?title=GetInCharGen; same text in
  `schemas/script/notes.json:1310` and
  `docs/spec-notes/script-functions-catalogue.md`]
- `SetInCharGen flag` puts the player in or out of that state; while in it the player does
  not level up, though XP accumulates
  [`docs/spec-notes/script-functions-catalogue.md` SetInCharGen row; GECK wiki].

It is **not** a "chargen quest is running" test and it takes no reference or parameters.
The OWB caller uses exactly that meaning: `OldWorldBlues.esm` SCPT **0x010154E8**
(`NVDLC03StealthSuitISFXSCRIPT`) starts `GameMode` with

```
; Don't do effects if the end slide shows are in progress
If ( GetInCharGen == 1 )
    Return;
EndIf
```

(the comment is stale — the code tests chargen, not the slideshow). Its shipped `SCTX`
says this verbatim; the matching `SCDA` statement is the `If` whose condition holds the
call. The guard exists so the Stealth Suit's image-space effect does not run during
character generation.

## 2. How this engine already exposes the state

The state is real engine state, not a constant:

- `Game::player.in_chargen: bool`, documented "SetInCharGen", kept in saves
  (`crates/fnv-game/src/game.rs:927-929`).
- Written by `SetInCharGen` (opcode 0x10E7):
  `crates/fnv-game/src/functions/player.rs:396-401`.
- Read by `GetInCharGen` (opcode 0x127F):
  `crates/fnv-game/src/functions/player.rs:403-405` (`yes(g.player.in_chargen)`).
- Consulted by the level-up rule: `crates/fnv-game/src/experience.rs:227`
  (`!g.player.in_chargen && standing(g).due()`).

So no new bridge was needed: the original game's chargen quest scripts call
`SetInCharGen`, this engine runs those same scripts, and the flag is serialised with the
game state. The only thing missing was dispatch for the opcode the OWB script carries.

## 3. Opcode evidence — 0x127C is an older GetInCharGen, not a different function

Read-only inspection of the shipped record (`fnvtool esm decode --formid 010154E8
OldWorldBlues.esm`):

- `SCTX`: `If ( GetInCharGen == 1 )` at the top of `BEGIN GameMode`.
- `SCDA`: at the same statement, `16 00 11 00 ... 20 58 7c 12 02 00 00 00 20 31 20 3d 3d`
  — `0x0016` If, `0x0058` "call in expression", u16 **0x127C**, then `== 1`.
- The unit's source lines and statements both number 19, so this is not a line/statement
  misalignment: the compiler that built this script emitted 0x127C for `GetInCharGen`.
- The other three OWB scripts that ask `GetInCharGen` call **0x127F** (three of the row's
  four calls), and `schemas/script/command_opcodes.json` records
  `GetCommandOpcode("GetInCharGen") = 4735 = 0x127F` in the current original. 0x127F is
  therefore the current/canonical number; 0x127C is the older command-table number.
- This also explains the long-standing parity row: compiling the shipped *source* with
  the current table gives 0x127F, while the shipped bytes hold 0x127C
  (`docs/spec-notes/script-compiler.md:147`).

**Confidence:** the source↔bytecode pairing is `[observed]`; "older command table" is the
`[hypothesis]` explanation, as the project notes already said. What is **UNVERIFIED** is
whether the original executable's 0x127C handler really ran GetInCharGen rather than
ignoring the call; no original-engine runtime probe was made. Implementing it as
GetInCharGen is the honest reading of the shipped source and bytes, and it matches the
function the OWB author wrote. A smoke test that would settle the runtime identity is in
§6.

## 4. The fix

Small, in-style, one commit:

1. **Catalogue** (`schemas/script/functions.json`):
   `GetInCharGen` now lists `"opcodes": ["0x127F", "0x127C"]` (current first), calls 4 /
   scripts 4; `unresolved_opcodes` is empty and an `anomalies` entry records the second
   opcode. The generator (`tools/capture/script_functions.py`) has the same knowledge in
   `OPCODE_ALIASES` and lists the canonical opcode first, so a regeneration preserves it.
2. **Dispatch** (`crates/fnv-game/src/functions/mod.rs`): `(0x127C, "GetInCharGen",
   Impl(player::get_in_chargen))` beside 0x127F. The VM's unknown-opcode path
   (`crates/fnv-script/src/vm.rs:775-784`, returns 0 / errors in strict mode) is no longer
   taken for this call.
3. **Name uniqueness**: `GetInCharGen` now has two registry rows with one catalogue name;
   `crates/fnv-game/tests/synthetic.rs` allows a repeated name only when both rows are the
   same function (same `Kind`), preserving the original intent.
4. **Docs**: anomaly resolved in `docs/spec-notes/script-functions.md` §4/§5/§7 and
   `docs/spec-notes/scripts.md` §2.6; the generated catalogue row updated.

No behaviour was invented: `get_in_chargen` already reads the documented flag; 0x127C
simply reaches it now.

## 5. Tests added / adjusted

- `crates/fnv-game/tests/functions.rs`
  `get_in_chargen_reads_the_state_and_answers_its_older_opcode_too`: default is 0 on
  **both** 0x127F and 0x127C; `SetInCharGen 1` makes both 1; `SetInCharGen 0` makes both 0.
- `crates/fnv-script/tests/decode.rs`
  `the_older_get_in_chargen_opcode_decodes_by_name`: 0x127C decodes with no
  `unknown_opcode` issue and prints `getinchargen`; `table_lookups` asserts
  `by_name("GetInCharGen") == 0x127F` and `get(0x127C).name == "GetInCharGen"`.
- `crates/fnv-script/tests/vm.rs`: the unknown-opcode test now uses 0x127E, which is still
  unassigned. `crates/fnv-script/tests/decode.rs`'s unknown-opcode test likewise uses
  0x127E.
- `tools/capture/tests/test_script_functions.py`
  `test_get_in_chargen_keeps_its_older_opcode`: the generator resolves 0x127C to
  GetInCharGen, lists 0x127F first, counts 4/4, and leaves no unresolved opcode.

## 6. Verification commands (orchestrator)

```bash
cd /private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf

cargo test -p fnv-script --test decode --test vm
cargo test -p fnv-game --test functions --test synthetic
python3 -m unittest discover -s tools/capture/tests -p 'test_script_functions.py' -v

# Read-only: the OWB script now decompiles by name instead of "#0x127c".
DATA="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
./target/release/fnvtool script decompile --schema schemas/fnv "$DATA" \
  FalloutNV.esm OldWorldBlues.esm --form 0x010154E8
#   expect: if getinchargen() 1 ==  return  endif  at the top of begin gamemode

# Read-only: no unresolved opcode is left in the load order.
./target/release/fnvtool script stubs --schema schemas/fnv "$DATA" \
  FalloutNV.esm OldWorldBlues.esm
#   expect: no "0x127C" in "unhandled" (GetIsObjectType may remain); 0x127C is now
#   registered as GetInCharGen.
```

**Live smoke test that would settle the original's 0x127C handler (UNVERIFIED above):**
in the original game, stand in an interior, `SetInCharGen 1`, `player.additem 0100C12F 1`,
`player.equipitem 0100C12F`, crouch, and watch for the stealth-suit ISFX; then
`SetInCharGen 0` and crouch again. The ISFX must stay off in the first state and come on
in the second. The same check in NVForever should now pass, and a strict run of the shipped
unit should no longer report `0x127C`.

---

**Working-tree note:** while this task ran, the orchestrator committed the working tree
as `702b5d6ea` ("fnv-game: opt-in fixes … v2"), which swept these 13 files in beside its
unrelated `data.rs`, `fixes.rs`, `lib.rs` and `loaded_area.rs` changes. The patch here is
the isolated diff of only the 13 GetInCharGen files against `37f436c4b`; the other four
files are not part of it.
