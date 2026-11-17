//! JAM's bullet time, native: the world slows while the player keeps its own speed and
//! Action Points drain, on the mod's own key and with its own numbers.
//!
//! Read from `JustMods.ini` and the mod's MCM defaults (`JBTMCMScript`'s reset branch,
//! `JBTOnKeyEventHandler`, `JBTMainLoopEventHandler`; the installed `JustAssortedMods.esp`
//! has 52 embedded scripts, `JBT*` among them):
//!
//! | Key | Default | What it does here |
//! |---|---|---|
//! | `JBTEnabled` | 1 | reported; the engine switch is [`SWITCH`] |
//! | `JBTKey` | 45 (DirectInput 0x2D, `X`) | the key that starts and stops it; mapped with `bindings::dik_key` |
//! | `JBTToggle` | 1 | on: a press starts it and another stops it; off: held |
//! | `JBTSlowMult` | 0.5 | the world's speed while it runs, moving |
//! | `JBTSlowMultStanding` | 1.0 | multiplied in while standing still |
//! | `JBTSpeedMult` | 1.0 | the player's speed share while the world is slow (`PlayerTimeScale`) |
//! | `JBTAPDrain` | 10 | Action Points a second |
//! | `JBTAPDrainMovement` | 10 | more while moving |
//! | `JBTAPRegen` | 0 | reported, not applied (a perk entry, not a rate) |
//! | `JBTAttackSpeedMult` | 1.0 | reported, not applied (the firing cycle's own rate has no perk hook here) |
//!
//! The mod's trigger is `SetOnKeyDownEventHandler`, its clock change is
//! `SetGlobalTimeMultiplier` through the player's `*JAMTimeMultiplier` aux variable; both
//! script functions already exist here (`crates/fnv-game/src/functions/misc.rs`,
//! `jip_events.rs`). What did not exist was the effect itself: nothing here read
//! `JBTSlowMult`, drained AP or kept the player at speed.
//!
//! **Not twice.** If a script has already set `SetGlobalTimeMultiplier` away from 1 (the
//! JAM script itself, when its perks and effects work), the native path stays at 1 and
//! lets the script drive: the total is the script's scale, never its square. The log says
//! so once ([`BulletTime::deferred`]).
//!
//! The ramp: the clock eases to the target over [`RAMP`] units a second (a hard
//! `SetGlobalTimeMultiplier` cuts), and back on release.
//!
//! Switch: [`SWITCH`] (`--bullet-time`), default **off**, and the settings page's
//! `bullet-time` row. The state and the ramp are tested headless; the blur, the highlight
//! and the heartbeat sounds of the mod's `JBT` menu files are visual/audio-only and not
//! claimed.

use crate::bindings::dik_key;
use crate::player::MoveIntent;
use crate::{PlaySet, PlayState};
use bevy::prelude::*;
use bevy::time::Real;
use fnv_sim::FormId;

/// The switch (`--bullet-time`), and the settings page's key.
pub const SWITCH: &str = "--bullet-time";

/// How fast the clock eases to its target, scale units a second [design].
pub const RAMP: f32 = 6.0;

/// The mod's numbers, as its MCM's reset leaves them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulletTuning {
    pub key: u8,
    pub toggle: bool,
    pub slow: f32,
    pub slow_standing: f32,
    pub player_speed: f32,
    pub ap_drain: f32,
    pub ap_drain_moving: f32,
    pub ap_regen: f32,
    pub attack_speed: f32,
}

impl Default for BulletTuning {
    fn default() -> Self {
        // [observed: JBTMCMScript, the iAction == 1 (default) branch; JBTOnKeyEventHandler]
        BulletTuning { key: 45, toggle: true, slow: 0.5, slow_standing: 1.0, player_speed: 1.0, ap_drain: 10.0, ap_drain_moving: 10.0, ap_regen: 0.0, attack_speed: 1.0 }
    }
}

impl BulletTuning {
    /// Read `JustMods.ini`'s `JBT` and `JustMods` sections when the overlay has it; a
    /// missing file or key keeps the default above.
    pub fn read(vfs: Option<&fnv_vfs::Vfs>) -> BulletTuning {
        let mut t = BulletTuning::default();
        let Some(vfs) = vfs else { return t };
        let Some(Ok(bytes)) = vfs.read("JustMods.ini") else { return t };
        let ini = fnv_combat::pattern::Ini::parse(&String::from_utf8_lossy(&bytes));
        let f = |section: &str, key: &str, at: f32| ini.f32(section, key).filter(|v| v.is_finite()).unwrap_or(at);
        t.slow = f("jbt", "jbtslowmult", t.slow);
        t.slow_standing = f("jbt", "jbtslowmultstanding", t.slow_standing);
        t.player_speed = f("jbt", "jbtspeedmult", t.player_speed);
        t.ap_drain = f("jbt", "jbtapdrain", t.ap_drain);
        t.ap_drain_moving = f("jbt", "jbtapdrainmovement", t.ap_drain_moving);
        t.ap_regen = f("jbt", "jbtapregen", t.ap_regen);
        t.attack_speed = f("jbt", "jbtattackspeedmult", t.attack_speed);
        if let Some(k) = ini.f32("jbt", "jbtkey") {
            if (0.0..=255.0).contains(&k) {
                t.key = k as u8;
            }
        }
        t.toggle = ini.f32("jbt", "jbttoggle").is_none_or(|v| v != 0.0);
        t
    }

    /// The world's speed while it runs: `slow` moving, `slow × slow_standing` standing
    /// [observed: JBTMainLoopEventHandler multiplies both and divides `slow_standing` out
    /// while the player moves].
    pub fn scale(&self, moving: bool) -> f32 {
        let s = self.slow.clamp(0.01, 1.0) * if moving { 1.0 } else { self.slow_standing.clamp(0.01, 2.0) };
        s.clamp(0.01, 1.0)
    }

    /// Action Points a second: the drain, plus the movement drain while moving
    /// [observed: the two perk entries `JBTAPDrain` and `JBTAPDrainMovement`].
    pub fn drain(&self, moving: bool) -> f32 {
        self.ap_drain.max(0.0) + if moving { self.ap_drain_moving.max(0.0) } else { 0.0 }
    }
}

/// The switch, whether it runs, the clock's current and target speed.
#[derive(Resource, Debug, Clone, Copy)]
pub struct BulletTime {
    pub enabled: bool,
    pub active: bool,
    /// The eased clock scale, 1 when not slowing.
    pub scale: f32,
    /// What the state asks for this frame.
    pub target: f32,
    pub tuning: BulletTuning,
    /// A script's `SetGlobalTimeMultiplier` is away from 1: the native path stays at 1.
    pub deferred: bool,
    /// Seconds spent active, for the report.
    pub elapsed: f32,
    /// The run's count of entries, for the report.
    pub entries: u32,
    /// The player's speed share asked of `PlayerTimeScale`.
    pub player_scale: f32,
    /// The key was down last frame (edge detection).
    pressed_last: bool,
    /// `deferred` was logged.
    logged_defer: bool,
}

impl Default for BulletTime {
    fn default() -> Self {
        BulletTime {
            enabled: false,
            active: false,
            scale: 1.0,
            target: 1.0,
            tuning: BulletTuning::default(),
            deferred: false,
            elapsed: 0.0,
            entries: 0,
            player_scale: 1.0,
            pressed_last: false,
            logged_defer: false,
        }
    }
}

impl BulletTime {
    /// The clock's speed this frame (`script::time_multiplier` multiplies it in).
    pub fn time_scale(&self) -> f32 {
        self.scale
    }

    /// The player's share of its normal speed: `1/scale` keeps it moving at full speed
    /// through the slow world, times the mod's `JBTSpeedMult` [observed: the mod's
    /// `SetSpeedMult` with entry `JBTSpeedMult`].
    pub fn player_scale(&self) -> f32 {
        self.player_scale
    }

    /// One frame of state: the key, whether it may run, the Action Points left and
    /// whether the player is moving. Returns the AP to take this frame (0 for none).
    ///
    /// `blocked`: a menu, V.A.T.S., a kill camera or Turbo holds it [observed:
    /// JBTOnKeyEventHandler's `if MenuMode || IsInKillCam || GetVATSMode ||
    /// PlayerRef.GetAV Turbo`].
    pub fn step(&mut self, dt: f32, key_down: bool, blocked: bool, ap: f32, moving: bool, script_multiplier: Option<f32>) -> f32 {
        let pressed = key_down && !self.pressed_last;
        self.pressed_last = key_down;
        if !self.enabled || blocked {
            self.active = false;
        } else {
            let script_slow = script_multiplier.is_some_and(|m| (m - 1.0).abs() > 1e-3);
            self.deferred = script_slow;
            if script_slow && !self.logged_defer {
                self.logged_defer = true;
                info!("bullet time: a script's SetGlobalTimeMultiplier is on; the native clock stays at 1 (no double slow)");
            } else if !script_slow {
                self.logged_defer = false;
            }
            if !script_slow {
                if self.tuning.toggle {
                    if pressed {
                        if self.active {
                            self.active = false;
                        } else if ap >= self.tuning.ap_drain {
                            self.enter();
                        }
                    }
                } else {
                    let was = self.active;
                    self.active = key_down && ap > 0.0;
                    if self.active && !was {
                        if ap >= self.tuning.ap_drain {
                            self.enter();
                        } else {
                            self.active = false;
                        }
                    }
                }
                if self.active && ap <= 0.0 {
                    self.active = false;
                }
            } else {
                self.active = false;
            }
        }
        self.target = if self.active { self.tuning.scale(moving) } else { 1.0 };
        self.scale = approach(self.scale, self.target, RAMP * dt);
        self.player_scale = if self.active && self.scale > 0.0 { (1.0 / self.scale) * self.tuning.player_speed.max(0.01) } else { 1.0 };
        if self.active {
            self.elapsed += dt;
            self.tuning.drain(moving) * dt
        } else {
            0.0
        }
    }

    fn enter(&mut self) {
        self.active = true;
        self.entries += 1;
        info!(
            "bullet time: on (world ×{:.2}, player ×{:.2}, AP {:.0}/s{})",
            self.tuning.scale(false),
            self.tuning.player_speed,
            self.tuning.ap_drain,
            if self.tuning.ap_drain_moving > 0.0 { format!(" + {:.0}/s moving", self.tuning.ap_drain_moving) } else { String::new() }
        );
    }

    /// Forget a run (a load, the switch going off).
    pub fn reset(&mut self) {
        self.active = false;
        self.scale = 1.0;
        self.target = 1.0;
        self.elapsed = 0.0;
        self.entries = 0;
        self.player_scale = 1.0;
        self.deferred = false;
    }
}

/// Move `from` toward `to` by at most `step`.
pub fn approach(from: f32, to: f32, step: f32) -> f32 {
    if step <= 0.0 {
        return from;
    }
    (from + (to - from).clamp(-step, step)).clamp(0.01, 4.0)
}

pub struct BulletTimePlugin {
    pub on: bool,
}

impl Plugin for BulletTimePlugin {
    fn build(&self, app: &mut App) {
        let tuning = BulletTuning::read(app.world().get_resource::<nvf_assets::GameData>().map(|d| d.vfs.as_ref()));
        info!(
            "bullet time {}: key {} (DIK {}), {}, world ×{:.2} ×{:.2} standing, AP {:.0} + {:.0} moving/s{}",
            if self.on { "on" } else { "off" },
            dik_key(tuning.key).map_or_else(|| format!("DIK {}", tuning.key), |k| format!("{k:?}")),
            tuning.key,
            if tuning.toggle { "toggle" } else { "hold" },
            tuning.slow,
            tuning.slow_standing,
            tuning.ap_drain,
            tuning.ap_drain_moving,
            if tuning.ap_regen > 0.0 { format!(", regen {}", tuning.ap_regen) } else { String::new() }
        );
        app.insert_resource(BulletTime { enabled: self.on, tuning, ..BulletTime::default() });
        crate::settings::add_setting(
            app,
            crate::settings::Setting {
                key: "bullet-time",
                group: crate::pause::GROUP_MENUS,
                label: "Bullet time",
                note: "On: the mod's key slows the world while you keep your speed and Action Points drain (JAM's numbers from JustMods.ini). Off: the clock is normal.",
                switches: SWITCH,
                get: |w| w.resource::<BulletTime>().enabled,
                set: |w, on| w.resource_mut::<BulletTime>().enabled = on,
                slider: None,
            },
        );
        app.add_systems(Update, tick.in_set(PlaySet::Activation).run_if(in_state(PlayState::Playing)));
    }
}

#[allow(clippy::too_many_arguments)]
fn tick(
    real: Res<Time<Real>>,
    mut bt: ResMut<BulletTime>,
    keys: Res<ButtonInput<KeyCode>>,
    intent: Res<MoveIntent>,
    script: Option<ResMut<crate::script::ScriptState>>,
    sim: Option<ResMut<crate::sim::SimState>>,
    vats: Option<Res<crate::vats_mode::VatsMode>>,
    kill_cam: Option<Res<crate::kill_cam::KillCam>>,
) {
    if !bt.enabled {
        if bt.scale != 1.0 || bt.active {
            bt.reset();
        }
        return;
    }
    let mut script = script;
    let mut sim = sim;
    let (ap, script_multiplier) = match (script.as_deref_mut().and_then(|s| s.rt.as_mut()), sim.as_deref_mut()) {
        (Some(rt), Some(sim)) => crate::script::with_world(rt, sim, |rt| {
            use fnv_game::actor_values::ACTION_POINTS;
            let ap = fnv_game::functions::actor_value(&mut rt.game, FormId::PLAYER_REF, ACTION_POINTS).unwrap_or(0.0) as f32;
            (ap, rt.game.ui.time_multiplier.map(|m| m as f32))
        }),
        _ => (f32::INFINITY, None),
    };
    let mut blocked = vats.as_deref().is_some_and(|v| v.active()) || kill_cam.as_deref().is_some_and(|k| k.time_scale().is_some());
    if let (Some(rt), Some(sim)) = (script.as_deref_mut().and_then(|s| s.rt.as_mut()), sim.as_deref_mut()) {
        blocked |= crate::script::with_world(rt, sim, |rt| rt.game.turbo_time_scale() < 0.999);
    }
    let key_down = dik_key(bt.tuning.key).is_some_and(|k| keys.pressed(k));
    let moving = intent.forward != 0.0 || intent.right != 0.0;
    let cost = bt.step(real.delta_secs(), key_down, blocked, ap, moving, script_multiplier);
    if cost > 0.0 {
        if let (Some(rt), Some(sim)) = (script.as_deref_mut().and_then(|s| s.rt.as_mut()), sim.as_deref_mut()) {
            crate::script::with_world(rt, sim, |rt| {
                use fnv_game::actor_values::ACTION_POINTS;
                let p = FormId::PLAYER_REF;
                let ap = fnv_game::functions::actor_value(&mut rt.game, p, ACTION_POINTS).unwrap_or(0.0);
                fnv_game::functions::add_actor_value_damage(&mut rt.game, p, ACTION_POINTS, f64::from(cost).min(ap));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bt() -> BulletTime {
        BulletTime { enabled: true, ..BulletTime::default() }
    }

    #[test]
    fn the_mods_defaults_are_the_mcm_reset() {
        let t = BulletTuning::default();
        assert_eq!(t.key, 45);
        assert!(t.toggle);
        assert_eq!(t.scale(true), 0.5);
        assert_eq!(t.scale(false), 0.5);
        assert_eq!(t.drain(true), 20.0);
        assert_eq!(t.drain(false), 10.0);
    }

    #[test]
    fn standing_slower_multiplies_in() {
        let t = BulletTuning { slow_standing: 0.8, ..BulletTuning::default() };
        assert!((t.scale(true) - 0.5).abs() < 1e-6);
        assert!((t.scale(false) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn a_toggle_press_starts_and_stops() {
        let mut b = bt();
        assert_eq!(b.step(0.016, false, false, 60.0, true, None), 0.0);
        // Press: down, then up.
        b.step(0.016, true, false, 60.0, true, None);
        assert!(b.active);
        b.step(0.016, false, false, 60.0, true, None);
        assert!(b.active, "toggle: let go and it still runs");
        b.step(0.016, true, false, 60.0, true, None);
        b.step(0.016, false, false, 60.0, true, None);
        assert!(!b.active);
    }

    #[test]
    fn a_hold_runs_while_the_key_is_down() {
        let mut b = bt();
        b.tuning.toggle = false;
        b.step(0.016, true, false, 60.0, true, None);
        for _ in 0..10 {
            b.step(0.016, true, false, 60.0, true, None);
        }
        assert!(b.active);
        b.step(0.016, false, false, 60.0, true, None);
        assert!(!b.active);
    }

    #[test]
    fn it_needs_the_drains_worth_of_points() {
        let mut b = bt();
        b.step(0.016, true, false, 5.0, true, None);
        assert!(!b.active, "under 10 AP the mod refuses to start");
        let mut b = bt();
        b.step(0.016, true, false, 10.0, true, None);
        assert!(b.active);
    }

    #[test]
    fn it_stops_at_no_action_points() {
        let mut b = bt();
        b.step(0.016, true, false, 60.0, true, None);
        assert!(b.active);
        for _ in 0..100 {
            b.step(0.016, false, false, 0.0, true, None);
        }
        assert!(!b.active);
    }

    #[test]
    fn the_clock_ramps_to_the_target_and_back() {
        let mut b = bt();
        b.step(0.016, true, false, 60.0, true, None);
        assert!(b.scale < 1.0 && b.scale > b.target, "it eases down, never below the target");
        for _ in 0..100 {
            b.step(0.016, false, false, 60.0, true, None);
        }
        assert!((b.scale - b.target).abs() < 1e-6);
        assert!((b.scale - 0.5).abs() < 1e-6);
        b.step(0.016, true, false, 60.0, true, None);
        for _ in 0..100 {
            b.step(0.016, false, false, 60.0, true, None);
        }
        assert!((b.scale - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_player_keeps_its_speed() {
        let mut b = bt();
        b.step(0.016, true, false, 60.0, true, None);
        for _ in 0..100 {
            b.step(0.016, false, false, 60.0, true, None);
        }
        assert!((b.time_scale() - 0.5).abs() < 1e-6);
        assert!((b.player_scale() - 2.0).abs() < 1e-6, "the player at full speed through a half-speed world");
    }

    #[test]
    fn a_script_multiplier_is_not_applied_twice() {
        let mut b = bt();
        b.step(0.016, true, false, 60.0, true, Some(0.5));
        assert!(!b.active);
        assert!(b.deferred);
        assert!((b.scale - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_menu_holds_it() {
        let mut b = bt();
        b.step(0.016, true, false, 60.0, true, None);
        assert!(b.active);
        b.step(0.016, false, true, 60.0, true, None);
        assert!(!b.active);
    }

    #[test]
    fn the_approach_is_a_ramp_not_a_cut() {
        assert_eq!(approach(1.0, 0.5, 0.1), 0.9);
        assert_eq!(approach(0.5, 1.0, 0.1), 0.6);
        assert_eq!(approach(0.5, 0.5, 0.1), 0.5);
    }

    #[test]
    fn action_points_are_drained_per_second() {
        let mut b = bt();
        b.tuning.toggle = false;
        b.step(0.5, true, false, 60.0, true, None);
        let cost = b.step(0.5, true, false, 60.0, true, None);
        assert!((cost - 10.0).abs() < 1e-6, "20 AP/s × 0.5 s");
    }
}
