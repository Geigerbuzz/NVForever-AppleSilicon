# fix-shipped-bugs: In Shining Armor condition repair

## The real record (fnvtool, read-only)

Commands used:

```sh
D="/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
./target/release/fnvtool esm decode "$D/DeadMoney.esm" --schema schemas/fnv \
    --edid NVDLC01InShiningArmor
./target/release/fnvtool esm decode "$D/DeadMoney.esm" --schema schemas/fnv \
    --edid NVDLC01InShiningArmorEyewear
```

Abridged `NVDLC01InShiningArmor` (`0x0100F216`), in order:

```
EDID  NVDLC01InShiningArmor
FULL  In Shining Armor
DESC  ...
CTDA  GetPermanentActorValue(39) >= 20      (Repair)
CTDA  GetPermanentActorValue(40) >= 70      (Science)
DATA  00 01 01 01 00
PRKE  type=Entry Point, rank=0, priority=0
DATA  38 02 03                              (point 56, function 2, type 3)
PRKC  0
CTDA  GetEquipped(FormList 0x0100F215) == 1
PRKC  1
CTDA  IsWeaponSkillType(parameter 2) == 1
EPFT  1
EPFD  5.0
PRKF
```

`NVDLC01InShiningArmorEyewear` (`0x0100F217`) is the same entry shape, with one
`HasPerk(0x0100F216)` condition before `DATA`, `GetEquipped` on
`0x0100F214` on tab 0, `IsWeaponSkillType(2)` on tab 1, and `EPFD` 2.0.

So the `CTDA`s that matter sit **inside** the entry-point group, after a `PRKC` that
selects the tab. The record has **one** entry point, `PRKE` type **2** (Entry Point);
the DT-defender payload is the entry `DATA` `38 02 03` (point 56, Add Value).

## What was wrong with the fixture

The fixture's `CTDA` helper wrote the actor-value parameter with `skill: u16`:

```rust
d.extend(skill.to_le_bytes());   // 2 bytes
d.extend([0; 12]);
```

The schema's `Condition` is 28 bytes (`type` 4, value 4, function 2, unused 2,
parameter1 4, parameter2 4, run-on 4, reference 4). The fixture's CTDA was only
26 bytes, so `decode_sub` reported a decode error, `value` was `None`, and the PERK
parser's CTDA arm set `ep.conditions = None` on the unreadable condition. That is the
`.expect("conditions")` panic. The fixture also had only the tab-1 condition and wrote
the entry `DATA`'s third byte as `1` instead of the shipped `3`.

The fixture now builds the **same subrecord sequence** as DeadMoney.esm:

- two pre-`PRKE` take-conditions for the main perk, one `HasPerk` for the eyewear;
- `DATA`, `PRKE` type 2, entry `DATA` `38 02 03`;
- `PRKC 0`, `GetEquipped` on a `FLST`;
- `PRKC 1`, `IsWeaponSkillType` with a **4-byte** parameter `2`;
- `EPFT`, `EPFD`, `PRKF`.

The synthetic plugin decodes through `fnvtool esm decode` with every `CTDA` status
`ok` and the same order (checked with a generated copy of the fixture before writing
the Rust test).

## Production changes

`crates/fnv-game/src/fixes.rs`:

- The parameter matcher was too narrow: it required
  `ArgValue::Enum(ENERGY)` and so missed a catalogue that leaves the parameter a
  number. It now reads `parameter.value()` and changes the parameter in its own
  representation:

  ```rust
  let Some(parameter) = condition.params.first_mut() else { continue };
  if parameter.value() != Some(Value::Num(f64::from(ENERGY))) { continue; }
  match parameter {
      ArgValue::Enum(code) => *code = ENERGY_WEAPONS,
      ArgValue::Value(value) => *value = Value::Num(f64::from(ENERGY_WEAPONS)),
      ArgValue::Int32(value) => *value = i32::from(ENERGY_WEAPONS),
      _ => continue,
  }
  ```

- The record lookup now has a FormID fallback: `form_of` tries the EditorID first
  (`data.edids`), then `DeadMoney.esm`'s load-order slot + the file-local FormID
  (`0x00F216` / `0x00F217`). This covers an override that keeps no EDID.

`crates/fnv-game/src/data.rs` still calls `crate::fixes::apply(&mut d)` once after
`d.units = units`, when all records and overrides are in.

`ShippedBugs` remains **off by default**; the explicit setter and
`NVF_FIX_SHIPPED_BUGS=1` are the only ways on. The per-record `info!` line is unchanged:
`fixes: In Shining Armor (NVDLC01InShiningArmor): IsWeaponSkillType parameter 2 -> 34`.

## Tests

`crates/fnv-game/src/fixes.rs`:

- `in_shining_armor_is_patched_only_when_enabled`: builds the faithful fixture twice.
  Off: tab 0 `GetEquipped` and tab 1 `IsWeaponSkillType` remain, parameter `2`.
  On: both named records read `34`; the tab 0 condition is still present; the
  unrelated `OtherPerk` remains `2`.
- `a_numeric_parameter_is_patched_too`: a direct `PerkDef` whose condition parameter is
  `ArgValue::Value(Value::Num(2.0))` is repaired to `34.0`, so the production matcher
  is not relying on the catalogue's `ptActorValue` typing.

Run:

```sh
cargo test -p fnv-game --lib fixes
# or
cargo test -p fnv-game --lib fixes::tests::in_shining_armor_is_patched_only_when_enabled
cargo test -p fnv-game --lib fixes::tests::a_numeric_parameter_is_patched_too
```

The subagent did not run cargo.

## Still to do

- Settings-page row `fix-in-shining-armor=off` (master `ShippedBugs=off`), recommended
  under the Tweaks tab's "Shipped bugs" heading or a new Fixes tab; call
  `ShippedBugs::set_enabled`.
- `docs/design/shipped-bugs.md` and the owner-review entry.
- Smoke scenario `perk-in-shining-armor` (off = no DT change; on = +5 against the laser
  hit), copied from `perk-combat-entry-points`.
- `fix-pyromaniac-burn` and `fix-sneering-imperialist`.
- The optional second half of this fix (the 25-form `NVDLC01ArmorVsBeamTorso` list
  omissions) remains a patch-plugin matter, as the bug report says.

## Patch

`reports/patches/fix-shipped-bugs.patch` (git diff against HEAD) contains the new module
and the two one-line integration edits.
