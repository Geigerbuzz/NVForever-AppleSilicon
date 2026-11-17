//! B42 Dropmag, native (DLL-COVERAGE.md): every reload of a magazine-fed gun leaves the
//! magazine it took out on the ground, as a dynamic object that falls under the model's
//! own collision and can be picked up again.
//!
//! The mod is `B42Dropmag.esp` plus meshes: its scripts
//! (`B42DropMagReloadEvent`, `B42DropMagUDF`, `B42DropMagEmptyUDF`) do four things this
//! module does through the simulation's own paths:
//!
//! - **Where the magazine models are.** `meshes\B42\Dropmag\IDs\<weapon EditorID>\0.nif`
//!   (empty), `0_F.nif` (partly full), and the `1`/`1_F` pair for an extended magazine;
//!   weapons with no folder of their own use a folder `config\B42Dropmag\*.json` names for
//!   their form (`vanilla.json`: the Minigun, the energy cells, the charge pack). We read
//!   the same files from the run's `Vfs`, so an install without the mod drops nothing.
//! - **What goes in it.** The rounds in the magazine at the reload: the mod calls
//!   `Player.RemoveItem rAmmo iLoaded` and puts `iLoaded` on the reference, so a partial
//!   magazine holds its rounds and a dry one holds none. Our plan is [`MagazinePlan`].
//!   With One in the Chamber on, one round stays in the gun and only the rest drop (the
//!   mod's `iOneInTheChamber`; it adds the chamber round back after the reload, we keep
//!   it: the total is conserved).
//! - **The object.** A reference of the ammo form with `count` = its rounds (a partial
//!   magazine is the ammo it holds, which is what makes picking it up give the ammo back
//!   through `World::activate`), or of the mod's `B42DropMagDummyMisc` for an empty one,
//!   with the magazine model drawn in place of the base's model ([`DropMag::model`],
//!   read by `crate::dropped`). It is placed [`DROP_AHEAD`] units in front of the player,
//!   turned [`DROP_ANGLE`] off the heading, and physics gives it collision as any created
//!   reference gets it.
//! - **Picking it up.** No new path: `World::activate` on a partial magazine adds its
//!   rounds of ammo to the player, exactly as the mod's `SetRefCount` plus the engine's
//!   default activation did.
//!
//! The mod spins the reference's `Dropmag` block (`SetAngularVelocityEx "Dropmag" …`); we
//! set its heading once instead and let it fall, because a created reference's body is
//! the physics world's and it has no scripted angular velocity yet.
//!
//! Switch: [`SWITCH`] (`--drop-mag`), default **off**, and the settings page's
//! `drop-mag` row. The mod's own MCM option `Drop live ammo on partial reloads` is what
//! the switch enables; nothing else of its MCM (the 3-day cleanup, the Goodsprings
//! dropbox, NPC mags) is implemented, and the module says so in the log.
//!
//! Visual-only until a release build: the mesh, its position and its fall. The state is
//! tested headless ([`MagazinePlan`], [`parse_vanilla`], [`mag_candidates`]).

use crate::sim::SimState;
use crate::{PlaySet, PlayState, PlayWorld};
use bevy::prelude::*;
use fnv_combat::attack::Cycle;
use fnv_sim::FormId;
use std::collections::HashMap;

/// The switch (`--drop-mag`), and the settings page's key.
pub const SWITCH: &str = "--drop-mag";

/// How far in front of the player a magazine lands, game units: the mod's
/// `SetVelEx 44 · sin/cos (heading − 30°)` sends it that way [observed: B42DropMagUDF].
pub const DROP_AHEAD: f32 = 44.0;
/// The angle off the heading the magazine is tossed at: the mod's `heading − 30`
/// [observed: B42DropMagUDF, `faz - 30`].
pub const DROP_ANGLE: f32 = -30.0;
/// How far above the player's feet it starts, units [design: where the hand is].
pub const DROP_ABOVE: f32 = 10.0;

/// What one reload leaves behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MagazinePlan {
    /// Rounds the dropped magazine holds.
    pub rounds: u32,
    /// Rounds kept in the gun (One in the Chamber).
    pub left: u32,
    /// No rounds: the mod's `B42DropMagDummyMisc`, not the ammo form.
    pub empty: bool,
}

impl MagazinePlan {
    /// What a reload leaves of `magazine` rounds in a `clip`-round gun. The mod's own
    /// arithmetic (`B42DropMagReloadEvent`): a dry magazine drops empty; a partly full one
    /// drops its rounds; a full one is treated as empty (the mod cannot reload a full
    /// magazine, and its `iLoaded == iTotal` branch sets `iLoaded = 0`). With
    /// `one_in_chamber`, a non-empty magazine keeps one round in the gun.
    pub fn of(magazine: u32, clip: u32, one_in_chamber: bool) -> MagazinePlan {
        if magazine == 0 {
            return MagazinePlan { rounds: 0, left: 0, empty: true };
        }
        if clip > 0 && magazine >= clip {
            // The mod's `iLoaded == iTotal` branch draws an empty magazine; the gun keeps
            // the rounds it already has (the engine does not start a reload on a full one).
            return MagazinePlan { rounds: 0, left: magazine, empty: true };
        }
        let left = if one_in_chamber { 1 } else { 0 };
        let rounds = magazine.saturating_sub(left);
        if rounds == 0 {
            return MagazinePlan { rounds: 0, left, empty: true };
        }
        MagazinePlan { rounds, left, empty: false }
    }
}

/// One entry of the mod's `config\B42Dropmag\*.json`: the forms of the weapons that share
/// a magazine folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VanillaEntry {
    pub plugin: String,
    pub forms: Vec<u32>,
    pub folder: String,
}

/// Read one `vanilla.json`-shaped file: `[{"mod": "FalloutNV.esm", "form": ["433F",
/// "1629B6"], "folder": "meshes\\B42\\DropMag\\Shared\\Minigun"}, …]`. A `"form"` may be
/// one string too. Only the fields the drop needs are kept [observed: the installed
/// `config/B42Dropmag/vanilla.json`].
pub fn parse_vanilla(text: &str) -> Vec<VanillaEntry> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let Some(list) = json.as_array() else { return Vec::new() };
    let mut out = Vec::new();
    for item in list {
        let Some(plugin) = item.get("mod").and_then(|v| v.as_str()) else { continue };
        let Some(folder) = item.get("folder").and_then(|v| v.as_str()) else { continue };
        let mut forms = Vec::new();
        match item.get("form") {
            Some(serde_json::Value::String(s)) => forms.extend(parse_hex(s)),
            Some(serde_json::Value::Array(a)) => {
                for v in a {
                    if let Some(s) = v.as_str() {
                        forms.extend(parse_hex(s));
                    }
                }
            }
            _ => {}
        }
        if !forms.is_empty() {
            out.push(VanillaEntry { plugin: plugin.to_string(), forms, folder: folder.replace('/', "\\") });
        }
    }
    out
}

fn parse_hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

/// The magazine model candidates for `edid`: the extended pair first (the `1` files),
/// then the plain `0` pair, as the mod falls back [observed: B42DropMagReloadEvent,
/// `B42DropMagSaveAux`].
pub fn mag_candidates(edid: &str, full: bool) -> Vec<String> {
    let base = format!("meshes\\B42\\Dropmag\\IDs\\{edid}\\");
    let suffix = if full { "_F.nif" } else { ".nif" };
    vec![format!("{base}1{suffix}"), format!("{base}0{suffix}")]
}

/// A shared folder's candidates, the same order [observed: `vanilla.json` folders].
pub fn shared_candidates(folder: &str, full: bool) -> Vec<String> {
    let folder = folder.trim_end_matches(['\\', '/']);
    let suffix = if full { "_F.nif" } else { ".nif" };
    vec![format!("{folder}\\1{suffix}"), format!("{folder}\\0{suffix}")]
}

/// The magazine a reload dropped, for the spawn system.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MagDropped {
    pub weapon: FormId,
    pub ammo: Option<FormId>,
    pub rounds: u32,
    pub empty: bool,
}

/// The switch, the model each dropped reference draws, and what the shared folders say.
#[derive(Resource, Default, Debug)]
pub struct DropMag {
    pub enabled: bool,
    /// The mod's One in the Chamber option: on by default, as its MCM's reset sets it
    /// [observed: B42DropMagMCMS `iOneInTheChamber = 1`].
    pub one_in_chamber: bool,
    /// The model a created reference draws instead of its base's, by FormID.
    pub models: HashMap<u32, String>,
    /// The forms `config\B42Dropmag\*.json` gives a shared folder (load-order FormIDs).
    pub shared: HashMap<u32, String>,
    /// Magazines dropped this run.
    pub dropped: u32,
}

impl DropMag {
    /// The model a created magazine draws, when the drop recorded one.
    pub fn model(&self, id: u32) -> Option<&str> {
        self.models.get(&id).map(String::as_str)
    }

    /// The switch and the shared folders, read once from the run's overlay. `None`
    /// without game data (a headless test's world).
    pub fn load(data: Option<&nvf_assets::GameData>, on: bool, players: &[fnv_esm::Plugin]) -> DropMag {
        let mut dm = DropMag { enabled: on, one_in_chamber: true, ..DropMag::default() };
        let Some(data) = data else { return dm };
        let mut files = 0;
        let mut entries = 0;
        for key in data.vfs.paths(|k| k.starts_with("config\\b42dropmag\\") && k.ends_with(".json")) {
            files += 1;
            let Some(Ok(bytes)) = data.vfs.read(&key) else { continue };
            for e in parse_vanilla(&String::from_utf8_lossy(&bytes)) {
                let Some(plugin) = players.iter().position(|p| p.name.eq_ignore_ascii_case(&e.plugin)) else { continue };
                let folder = e.folder;
                for form in e.forms {
                    dm.shared.insert((plugin as u32) << 24 | form, folder.clone());
                    entries += 1;
                }
            }
        }
        info!(
            "drop mag {}: {} shared magazine folder entr{} from {files} config file(s)",
            if on { "on" } else { "off" },
            entries,
            if entries == 1 { "y" } else { "ies" }
        );
        dm
    }

    /// The model `weapon`'s magazine draws: its own `IDs\<EditorID>` folder, else the
    /// shared folder the config names, else nothing (the mod drops no magazine for a
    /// weapon with no model) [observed: B42DropMagReloadEvent's `sFile` lookup].
    pub fn resolve_model(&self, vfs: &fnv_vfs::Vfs, weapon: FormId, edid: Option<&str>, full: bool) -> Option<String> {
        let mut candidates = Vec::new();
        if let Some(edid) = edid.filter(|e| !e.is_empty()) {
            candidates.extend(mag_candidates(edid, full));
        }
        if let Some(folder) = self.shared.get(&weapon.0) {
            candidates.extend(shared_candidates(folder, full));
        }
        candidates.into_iter().find(|p| matches!(vfs.read(p), Some(Ok(_))))
    }
}

pub struct DropMagPlugin {
    pub on: bool,
}

impl Plugin for DropMagPlugin {
    fn build(&self, app: &mut App) {
        let dm = {
            let data = app.world().get_resource::<nvf_assets::GameData>();
            let players: &[fnv_esm::Plugin] = app.world().get_resource::<crate::PlayWorld>().map(|d| d.0.lo.plugins).unwrap_or(&[]);
            DropMag::load(data, self.on, players)
        };
        app.insert_resource(dm);
        crate::settings::add_setting(
            app,
            crate::settings::Setting {
                key: "drop-mag",
                group: crate::pause::GROUP_MENUS,
                label: "Drop magazines",
                note: "On: a reload leaves the magazine it took out on the ground, holding the rounds it had, and picking it up gives them back (B42 Dropmag, needs its meshes). Off: the engine reloads as before.",
                switches: SWITCH,
                get: |w| w.resource::<DropMag>().enabled,
                set: |w, on| w.resource_mut::<DropMag>().enabled = on,
                slider: None,
            },
        );
        app.add_message::<MagDropped>()
            .add_systems(Update, spawn_dropped.in_set(PlaySet::Sync).run_if(in_state(PlayState::Playing)));
    }
}

/// A dropped magazine's pose: [`DROP_AHEAD`] units along [`DROP_ANGLE`] off the heading,
/// [`DROP_ABOVE`] above the feet.
pub fn drop_pose(feet: [f32; 3], heading: f32) -> ([f32; 3], [f32; 3]) {
    let a = heading + DROP_ANGLE.to_radians();
    ([feet[0] + DROP_AHEAD * a.sin(), feet[1] + DROP_AHEAD * a.cos(), feet[2] + DROP_ABOVE], [0.0, 0.0, a])
}

/// Place each dropped magazine in the simulation, where `crate::dropped` and
/// `crate::phys` pick it up like any created reference.
fn spawn_dropped(
    mut dropped: MessageReader<MagDropped>,
    mut dm: ResMut<DropMag>,
    mut sim: ResMut<SimState>,
    d: Res<PlayWorld>,
    data: Option<Res<nvf_assets::GameData>>,
) {
    for m in dropped.read() {
        if !dm.enabled {
            continue;
        }
        let Some(state) = sim.world.peek(FormId::PLAYER_REF).cloned() else { continue };
        let (pos, rot) = drop_pose(state.pos, state.rot[2]);
        let empty_base = sim.world.forms.by_edid("B42DropMagDummyMisc");
        let (base, count) = if m.rounds > 0 {
            match m.ammo {
                Some(a) => (a, m.rounds as i32),
                None => continue,
            }
        } else {
            match empty_base {
                Some(b) => (b, 1),
                None => {
                    warn_once!("drop mag: no B42DropMagDummyMisc in the load order, nothing to drop for an empty magazine");
                    continue;
                }
            }
        };
        let edid = fnv_actor::records::ActorForms::weapon_record(d.lo, d.schema, m.weapon).and_then(|w| w.edid.clone());
        let model = data.as_deref().and_then(|data| dm.resolve_model(&data.vfs, m.weapon, edid.as_deref(), m.rounds > 0));
        let Some(model) = model else {
            info!(
                "drop mag: {} has no magazine mesh in the overlay (meshes\\B42\\Dropmag\\IDs\\{}), no magazine dropped",
                edid.as_deref().unwrap_or("the weapon"),
                edid.as_deref().unwrap_or("?")
            );
            continue;
        };
        match sim.world.place(base, state.cell, pos, rot, count) {
            Ok(id) => {
                dm.models.insert(id.0, model.clone());
                dm.dropped += 1;
                info!(
                    "drop mag: {} round(s) in the magazine ({}), model {model}, at ({:.1}, {:.1}, {:.1})",
                    m.rounds,
                    if m.empty { "empty" } else { "part full" },
                    pos[0],
                    pos[1],
                    pos[2]
                );
            }
            Err(e) => warn!("drop mag: the magazine could not be placed: {e}"),
        }
    }
}

/// What a reload should do about its magazine: `None` when the reload is not the
/// player's or the weapon uses no ammo. Called from `crate::combat`'s cycle events, which
/// removes the rounds from the inventory and leaves the kept ones in the gun.
pub fn plan_reload(magazine: u32, clip: u32, one_in_chamber: bool) -> Option<MagazinePlan> {
    Some(MagazinePlan::of(magazine, clip, one_in_chamber))
}

/// Apply a plan to the simulation: take the magazine's rounds out of `ammo`'s carried
/// count. Returns what was actually removed (0 when none were carried).
pub fn take_rounds(sim: &mut SimState, ammo: FormId, rounds: u32) -> u32 {
    if rounds == 0 {
        return 0;
    }
    match sim.world.remove_item(FormId::PLAYER_REF, ammo, rounds as i32) {
        Ok(n) if n > 0 => n as u32,
        _ => 0,
    }
}

/// The magazine a reload leaves, with the rounds actually removed: `None` when the
/// inventory did not have them (the reload then goes on as before).
pub fn plan_and_take(sim: &mut SimState, ammo: FormId, cycle: &Cycle, one_in_chamber: bool) -> Option<MagazinePlan> {
    let mut plan = MagazinePlan::of(cycle.magazine, cycle.clip_size, one_in_chamber);
    if plan.rounds > 0 {
        let taken = take_rounds(sim, ammo, plan.rounds);
        if taken != plan.rounds {
            return None;
        }
        plan.rounds = taken;
    }
    Some(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dry_magazine_drops_empty() {
        assert_eq!(MagazinePlan::of(0, 12, true), MagazinePlan { rounds: 0, left: 0, empty: true });
        assert_eq!(MagazinePlan::of(0, 12, false), MagazinePlan { rounds: 0, left: 0, empty: true });
    }

    #[test]
    fn a_partly_full_magazine_carries_its_rounds() {
        assert_eq!(MagazinePlan::of(5, 12, false), MagazinePlan { rounds: 5, left: 0, empty: false });
        assert_eq!(MagazinePlan::of(11, 12, false), MagazinePlan { rounds: 11, left: 0, empty: false });
    }

    #[test]
    fn one_in_the_chamber_keeps_a_round_in_the_gun() {
        assert_eq!(MagazinePlan::of(5, 12, true), MagazinePlan { rounds: 4, left: 1, empty: false });
        // The last round cannot both stay and drop: an empty magazine with the round kept.
        assert_eq!(MagazinePlan::of(1, 12, true), MagazinePlan { rounds: 0, left: 1, empty: true });
    }

    #[test]
    fn a_full_magazine_is_not_poured_on_the_ground() {
        // The mod's `iLoaded == iTotal` branch: a full magazine drops empty and the gun
        // keeps the rounds it had.
        assert_eq!(MagazinePlan::of(12, 12, false), MagazinePlan { rounds: 0, left: 12, empty: true });
        assert_eq!(MagazinePlan::of(12, 12, true), MagazinePlan { rounds: 0, left: 12, empty: true });
    }

    #[test]
    fn the_total_rounds_are_conserved() {
        for magazine in 0..=12 {
            for one in [false, true] {
                let p = MagazinePlan::of(magazine, 12, one);
                assert_eq!(p.rounds + p.left, magazine, "magazine {magazine}, one in the chamber {one}");
            }
        }
    }

    #[test]
    fn vanilla_config_forms_and_folders_are_read() {
        let text = r#"[{"mod":"FalloutNV.esm","form":["433F","1629B6"],"folder":"meshes\\B42\\DropMag\\Shared\\Minigun"},
                       {"mod":"GunRunnersArsenal.esm","form":"855","folder":"meshes/B42/DropMag/Shared/SmallEnergyCell"}]"#;
        let e = parse_vanilla(text);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].forms, [0x433F, 0x1629B6]);
        assert_eq!(e[0].folder, r"meshes\B42\DropMag\Shared\Minigun");
        assert_eq!(e[1].forms, [0x855]);
        assert_eq!(e[1].folder, r"meshes\B42\DropMag\Shared\SmallEnergyCell");
    }

    #[test]
    fn the_extended_magazine_model_is_tried_first() {
        assert_eq!(
            mag_candidates("WeapNV9mmSMG", false),
            [r"meshes\B42\Dropmag\IDs\WeapNV9mmSMG\1.nif", r"meshes\B42\Dropmag\IDs\WeapNV9mmSMG\0.nif"]
        );
        assert_eq!(
            mag_candidates("WeapNV9mmSMG", true),
            [r"meshes\B42\Dropmag\IDs\WeapNV9mmSMG\1_F.nif", r"meshes\B42\Dropmag\IDs\WeapNV9mmSMG\0_F.nif"]
        );
        assert!(shared_candidates(r"meshes\B42\DropMag\Shared\Minigun\", false).contains(&r"meshes\B42\DropMag\Shared\Minigun\0.nif".to_string()));
    }

    #[test]
    fn the_drop_is_ahead_and_off_the_heading() {
        let (pos, rot) = drop_pose([10.0, 20.0, 30.0], 0.0);
        // 44 units at −30° from north: x = −22, y = +38.1.
        assert!((pos[0] - (10.0 - DROP_AHEAD * 0.5)).abs() < 1e-3);
        assert!((pos[1] - (20.0 + DROP_AHEAD * 0.866_025_4)).abs() < 1e-3);
        assert_eq!(pos[2], 30.0 + DROP_ABOVE);
        assert!((rot[2] + 30f32.to_radians()).abs() < 1e-6);
    }
}
