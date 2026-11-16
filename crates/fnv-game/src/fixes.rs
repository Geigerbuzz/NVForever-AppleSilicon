//! The original's shipped bugs: reproduced by default, because NVForever is a parity
//! engine and a record is its own specification; repaired at load only when
//! [`ShippedBugs`] is on. A repair is therefore an explicit, named divergence from the
//! goldens, never something the parity path reaches.
//!
//! Off unless an API caller (a test, and later the settings page) sets it, or
//! `NVF_FIX_SHIPPED_BUGS=1` is in the environment when the game data is built. Every
//! record a repair touches is logged, so a run's log states which game it played. The
//! fixes and their evidence are catalogued in `reports/mods-bugfix.md`; this module builds
//! `fix-in-shining-armor` only.

use crate::actor_values::{ENERGY, ENERGY_WEAPONS};
use crate::data::{GameData, PerkDef, PerkEffect};
use fnv_script::vm::ArgValue;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// IsWeaponSkillType's condition index (`function` in a CTDA) [documented: GECK wiki, the
/// function; `schemas/script/functions.json` `condition_index` 109].
const IS_WEAPON_SKILL_TYPE: u16 = 109;

/// The two Dead Money perks whose `IsWeaponSkillType` condition asks for `ENERGY` (2, the
/// AI attribute) instead of `ENERGY_WEAPONS` (34): In Shining Armor's +5 DT and its hidden
/// eyewear companion's +2, so neither ever applies.
///
/// [Observed: DeadMoney.esm PERK `0x0100F216` and `0x0100F217`, conditions on tab 1;
/// documented: the wiki's bug note and YUP v1, JSawyer, "In Shining Armor Perk Fix".] The
/// EditorID is the key: `FormId` here is a load-order index, and the EditorID identifies
/// the record whatever plugin overrides it.
const IN_SHINING_ARMOR: [(&str, &str); 2] = [
    ("In Shining Armor", "nvdlc01inshiningarmor"),
    ("In Shining Armor (eyewear)", "nvdlc01inshiningarmoreyewear"),
];

/// The repairs in force at load. `Default` is all off: the original's behaviour, and the
/// parity lab's setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShippedBugs {
    /// The master switch; a per-fix row can be added here when a second fix lands.
    pub enabled: bool,
}

/// The explicit setting [`ShippedBugs::set_enabled`] writes: unset, off or on.
static EXPLICIT: AtomicU8 = AtomicU8::new(UNSET);
const UNSET: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;

impl ShippedBugs {
    /// The setting in force: an explicit [`ShippedBugs::set_enabled`] wins, otherwise
    /// `NVF_FIX_SHIPPED_BUGS=1` turns every fix on. The environment is read once.
    pub fn current() -> Self {
        let enabled = match EXPLICIT.load(Ordering::Relaxed) {
            ON => true,
            OFF => false,
            _ => env_enabled(),
        };
        ShippedBugs { enabled }
    }

    /// Turn the repairs on or off for the rest of the process. Tests pin a run with it;
    /// the settings page will call it when the player changes the setting.
    pub fn set_enabled(on: bool) {
        EXPLICIT.store(if on { ON } else { OFF }, Ordering::Relaxed);
    }

    /// Forget the explicit setting, so the environment decides again (tests).
    #[cfg(test)]
    fn clear() {
        EXPLICIT.store(UNSET, Ordering::Relaxed);
    }
}

/// Whether `NVF_FIX_SHIPPED_BUGS=1` was in the environment; the first caller fixes it.
fn env_enabled() -> bool {
    static VALUE: OnceLock<bool> = OnceLock::new();
    *VALUE.get_or_init(|| std::env::var_os("NVF_FIX_SHIPPED_BUGS").is_some_and(|v| v.to_str() == Some("1")))
}

/// Apply the repairs [`ShippedBugs`] names to the records just built. Called once at the
/// end of [`GameData::build`](crate::data::GameData::build), after every plugin's
/// override has been resolved.
pub(crate) fn apply(data: &mut GameData) {
    if !ShippedBugs::current().enabled {
        return;
    }
    for (name, key) in IN_SHINING_ARMOR {
        let Some(&id) = data.edids.get(key) else { continue };
        let edid = data.edid_of.get(&id).cloned().unwrap_or_else(|| key.to_string());
        let Some(perk) = data.perks.get_mut(&id) else { continue };
        if patch_perk(perk) {
            tracing::info!("fixes: {name} ({edid}): IsWeaponSkillType parameter {ENERGY} -> {ENERGY_WEAPONS}");
        }
    }
}

/// Rewrite each entry condition that asks for `ENERGY` as the weapon skill to
/// `ENERGY_WEAPONS`; whether anything changed.
fn patch_perk(def: &mut PerkDef) -> bool {
    let mut patched = false;
    for entry in &mut def.entries {
        let PerkEffect::EntryPoint(ep) = &mut entry.effect else { continue };
        for (_, condition) in ep.conditions.iter_mut().flatten() {
            if condition.function == IS_WEAPON_SKILL_TYPE
                && matches!(condition.params.first(), Some(ArgValue::Enum(code)) if *code == ENERGY)
            {
                condition.params[0] = ArgValue::Enum(ENERGY_WEAPONS);
                patched = true;
            }
        }
    }
    patched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{record, sub, tes4, top, z};
    use fnv_esm::raw::Subrecord;
    use fnv_esm::{LoadOrder, Plugin, Schema};
    use fnv_script::FunctionTable;
    use fnv_sim::{FormId, RefTable};
    use serde_json::Value as Json;

    const PERK: u32 = 0x8001;
    const EYEWEAR: u32 = 0x8002;
    const OTHER: u32 = 0x8003;

    /// IsWeaponSkillType (109) == 1 with `skill` as its actor-value parameter, as the two
    /// Dead Money perks carry it.
    fn weapon_skill(skill: u16) -> Subrecord {
        let mut d = vec![0, 0, 0, 0];
        d.extend(1.0f32.to_le_bytes());
        d.extend(IS_WEAPON_SKILL_TYPE.to_le_bytes());
        d.extend([0, 0]);
        d.extend(skill.to_le_bytes());
        d.extend([0; 12]);
        sub(b"CTDA", d)
    }

    /// A perk with one Modify Damage Threshold (defender) entry, Add 5, conditioned on tab
    /// 1 by [`weapon_skill`].
    fn perk(fid: u32, edid: &str) -> Vec<u8> {
        record(
            b"PERK",
            0,
            fid,
            &[
                sub(b"EDID", z(edid)),
                sub(b"FULL", z(edid)),
                sub(b"DATA", vec![0, 1, 1, 1, 0]),
                sub(b"PRKE", vec![2, 0, 0]),
                sub(b"DATA", vec![56, 2, 1]),
                sub(b"PRKC", vec![1]),
                weapon_skill(ENERGY),
                sub(b"EPFT", vec![1]),
                sub(b"EPFD", 5.0f32.to_le_bytes().to_vec()),
                sub(b"PRKF", Vec::new()),
            ],
        )
    }

    /// A plugin of the two Dead Money perks and one unrelated perk with the same defect.
    fn fixture() -> GameData {
        let perks = [perk(PERK, "NVDLC01InShiningArmor"), perk(EYEWEAR, "NVDLC01InShiningArmorEyewear"), perk(OTHER, "OtherPerk")].concat();
        let bytes = [tes4(), top(b"PERK", &perks)].concat();
        let plugins = vec![Plugin::parse(&bytes, "Fix.esm".into()).unwrap()];
        let lo = LoadOrder::new(&plugins).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let schema = Schema::load_dir(root.join("schemas/fnv")).unwrap();
        let p = root.join("schemas/script/functions.json");
        let j: Json = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let refs = RefTable::build(&lo, &schema);
        GameData::build(&lo, &schema, FunctionTable::load(&p).unwrap(), &j, &refs)
    }

    /// The first entry condition's actor-value parameter.
    fn parameter(data: &GameData, fid: u32) -> u16 {
        let entry = data.perks[&FormId(fid)].entries.first().expect("one entry");
        let PerkEffect::EntryPoint(ep) = &entry.effect else { panic!("an entry point") };
        let (_, condition) = ep.conditions.as_ref().expect("conditions").first().expect("one condition");
        match condition.params.first() {
            Some(ArgValue::Enum(code)) => *code,
            other => panic!("an actor value parameter, not {other:?}"),
        }
    }

    #[test]
    fn in_shining_armor_is_patched_only_when_enabled() {
        ShippedBugs::set_enabled(false);
        let off = fixture();
        assert_eq!(parameter(&off, PERK), ENERGY);
        assert_eq!(parameter(&off, EYEWEAR), ENERGY);

        ShippedBugs::set_enabled(true);
        let on = fixture();
        assert_eq!(parameter(&on, PERK), ENERGY_WEAPONS);
        assert_eq!(parameter(&on, EYEWEAR), ENERGY_WEAPONS);
        // The fix is the two named records, not every condition that happens to ask for
        // Energy.
        assert_eq!(parameter(&on, OTHER), ENERGY);

        ShippedBugs::clear();
    }
}
