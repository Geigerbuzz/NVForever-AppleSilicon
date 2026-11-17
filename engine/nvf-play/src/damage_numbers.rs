//! JAM's damage numbers, native: the damage the player deals floats up over the actor it
//! hit and fades ([`FloatingDamage`]).
//!
//! The installed `JustAssortedMods.esp` (JAM 1.x) has **no** damage-number script, menu
//! prefab or INI key: its modules are the crosshair (`JDC`), the hit indicator (`JHI`),
//! the hit marker (`JHM`), breath (`JHB`), spread (`JVS`), offsets (`JVO`), the weapon
//! panel (`JWH`), the loot menu (`JLM`) and bullet time (`JBT`) — `grep -i
//! "damage number"` over its 52 embedded `SCPT` records finds nothing, and `uio/public`
//! has no `JDN.txt`. So the font and the colours here are **ours**, stated rather than
//! guessed: the HUD's own 18 px text, white for a hit, amber for a critical hit and red
//! for a kill. A future JAM with a `JDN` module can replace them without touching the
//! state below.
//!
//! - **From the engine's damage events, not the mod's.** A [`crate::combat::ActorHit`]
//!   whose attacker is the player adds [`Hit::dealt`] at the target's position. The
//!   simulation's own damage, after armour and the part multiplier, is the number shown.
//! - **Accumulation.** Hits on the same actor less than [`ACCUMULATE`] s apart add to one
//!   number (a burst does not stack a column of ones), as damage-number mods do; a kill
//!   starts its own number. Nothing older than [`LIFE`] s stays.
//! - **Drawing.** A label per live number, projected from the actor's feet + [`RISE`]
//!   units and drifting up with age, hidden when behind the camera. Labels are UI text,
//!   so they are **visual-only until a release build**; the maths is tested headless.
//!
//! Switch: [`SWITCH`] (`--damage-numbers`), default **off**, and the settings page's
//! `damage-numbers` row.

use crate::combat::ActorHit;
use crate::sim::SimState;
use crate::{space, PlaySet, PlayState, PlayerCamera};
use bevy::prelude::*;
use fnv_sim::FormId;

/// The switch (`--damage-numbers`), and the settings page's key.
pub const SWITCH: &str = "--damage-numbers";

/// Hits on one actor closer than this many seconds add to one number [design].
pub const ACCUMULATE: f32 = 0.30;
/// How long a number stays, seconds [design].
pub const LIFE: f32 = 1.10;
/// How fast it drifts up, game units per second [design].
pub const RISE: f32 = 45.0;
/// How far above the feet it starts, units [design: chest height].
pub const CHEST: f32 = 65.0;
/// How many numbers are kept; the oldest goes first [design].
pub const MOST: usize = 24;
/// The text's size, pixels [design: the HUD's own small text].
pub const FONT: f32 = 18.0;

/// One floating number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatingDamage {
    /// The actor hit; hits on it accumulate.
    pub target: u32,
    /// Where the actor stood, game space.
    pub pos: [f32; 3],
    /// Damage dealt, after the engine's own armour and part rules.
    pub amount: f32,
    pub age: f32,
    pub crit: bool,
    pub kill: bool,
}

impl FloatingDamage {
    /// Where the number is drawn now: over the actor, drifting up with age.
    pub fn at(&self) -> [f32; 3] {
        [self.pos[0], self.pos[1], self.pos[2] + CHEST + RISE * self.age]
    }

    /// The words: whole damage, as the HUD shows figures [design].
    pub fn text(&self) -> String {
        format!("{:.0}", self.amount.max(0.0).round())
    }

    /// The colour: white, amber for a critical hit, red for a kill [design].
    pub fn colour(&self) -> Color {
        if self.kill {
            Color::srgb(1.0, 0.25, 0.2)
        } else if self.crit {
            Color::srgb(1.0, 0.78, 0.25)
        } else {
            Color::srgb(1.0, 1.0, 1.0)
        }
    }
}

/// The switch and the live numbers.
#[derive(Resource, Debug, Default)]
pub struct DamageNumbers {
    pub enabled: bool,
    pub shown: Vec<FloatingDamage>,
}

impl DamageNumbers {
    /// Add a hit: into the newest number for the same actor when it is still young and
    /// not a kill, else as a new number. Critical hits colour the number they join; a kill
    /// closes it. The oldest number goes when [`MOST`] are shown.
    pub fn add(&mut self, target: u32, pos: [f32; 3], amount: f32, crit: bool, kill: bool) {
        // A kill starts its own number: the damage that did it is not folded into the
        // burst's white figure.
        if !kill {
            if let Some(n) = self.shown.iter_mut().rev().find(|n| n.target == target && n.age < ACCUMULATE && !n.kill) {
                n.amount += amount;
                n.crit |= crit;
                n.age = 0.0;
                n.pos = pos;
                return;
            }
        }
        self.shown.push(FloatingDamage { target, pos, amount, age: 0.0, crit, kill });
        if self.shown.len() > MOST {
            let extra = self.shown.len() - MOST;
            self.shown.drain(..extra);
        }
    }

    /// Age the numbers by `dt` and drop the ones past [`LIFE`].
    pub fn tick(&mut self, dt: f32) {
        for n in &mut self.shown {
            n.age += dt;
        }
        self.shown.retain(|n| n.age < LIFE);
    }

    /// Forget every number (a load, a menu, the switch going off).
    pub fn clear(&mut self) {
        self.shown.clear();
    }
}

pub struct DamageNumbersPlugin {
    pub on: bool,
}

impl Plugin for DamageNumbersPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DamageNumbers { enabled: self.on, shown: Vec::new() });
        crate::settings::add_setting(
            app,
            crate::settings::Setting {
                key: "damage-numbers",
                group: crate::pause::GROUP_MENUS,
                label: "Damage numbers",
                note: "On: the damage you deal floats up over the actor you hit, adding up hits in a burst. Off: nothing is shown. (JAM's installed version has no damage numbers; the font and colours are NVForever's.)",
                switches: SWITCH,
                get: |w| w.resource::<DamageNumbers>().enabled,
                set: |w, on| w.resource_mut::<DamageNumbers>().enabled = on,
                slider: None,
            },
        );
        app.add_systems(Update, (collect, age, labels).chain().in_set(PlaySet::Ui).run_if(in_state(PlayState::Playing)));
    }
}

/// Turn the frame's player-dealt hits into numbers.
fn collect(mut numbers: ResMut<DamageNumbers>, mut hits: MessageReader<ActorHit>, sim: Option<Res<SimState>>) {
    if !numbers.enabled {
        hits.clear();
        return;
    }
    for h in hits.read() {
        if h.by != Some(FormId::PLAYER_REF) || h.form_id == FormId::PLAYER_REF.0 || h.dealt <= 0.0 {
            continue;
        }
        let Some(pos) = sim.as_deref().and_then(|s| s.world.peek(FormId(h.form_id))).map(|s| s.pos) else { continue };
        numbers.add(h.form_id, pos, h.dealt, h.critical, h.died);
    }
}

fn age(time: Res<Time>, mut numbers: ResMut<DamageNumbers>) {
    if !numbers.shown.is_empty() {
        numbers.tick(time.delta_secs());
    }
}

/// A number's label; the index changes when the list does.
#[derive(Component)]
struct DamageLabel(usize);

fn labels(
    mut commands: Commands,
    numbers: Res<DamageNumbers>,
    old: Query<Entity, With<DamageLabel>>,
    mut texts: Query<(&DamageLabel, &mut Node, &mut Text, &mut TextColor, &mut Visibility)>,
    cameras: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
) {
    let camera = cameras.single().ok();
    // Labels are made again when the list shrinks or grows; the common case updates them.
    let want = numbers.shown.len();
    if old.iter().count() != want {
        for e in &old {
            commands.entity(e).despawn();
        }
        for i in 0..want {
            let Some(n) = numbers.shown.get(i) else { continue };
            commands.spawn((
                DamageLabel(i),
                Node { position_type: PositionType::Absolute, ..default() },
                Text::new(n.text()),
                TextFont { font_size: FontSize::Px(FONT), ..default() },
                TextColor(n.colour()),
                Visibility::Hidden,
                GlobalZIndex(6),
            ));
        }
        return;
    }
    for (l, mut node, mut text, mut colour, mut vis) in &mut texts {
        let Some(n) = numbers.shown.get(l.0) else { continue };
        let p = n.at();
        let at = camera.and_then(|(cam, t)| cam.world_to_viewport(t, space::to_bevy(p)).ok());
        let want_vis = if at.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want_vis {
            *vis = want_vis;
        }
        if let Some(at) = at {
            node.left = Val::Px(at.x);
            node.top = Val::Px(at.y);
        }
        let words = n.text();
        if text.0 != words {
            text.0 = words;
        }
        let c = n.colour();
        if colour.0 != c {
            colour.0 = c;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n() -> DamageNumbers {
        DamageNumbers { enabled: true, shown: Vec::new() }
    }

    #[test]
    fn hits_in_a_burst_add_up() {
        let mut d = n();
        d.add(7, [1.0, 2.0, 3.0], 4.0, false, false);
        d.tick(0.1);
        d.add(7, [1.0, 2.0, 3.0], 6.0, false, false);
        assert_eq!(d.shown.len(), 1);
        assert_eq!(d.shown[0].amount, 10.0);
        assert_eq!(d.shown[0].age, 0.0, "the number starts its life again when more damage joins it");
    }

    #[test]
    fn hits_far_apart_make_two_numbers() {
        let mut d = n();
        d.add(7, [0.0; 3], 4.0, false, false);
        d.tick(ACCUMULATE + 0.01);
        d.add(7, [0.0; 3], 6.0, false, false);
        assert_eq!(d.shown.len(), 2);
        assert_eq!(d.shown[0].amount, 4.0);
        assert_eq!(d.shown[1].amount, 6.0);
    }

    #[test]
    fn another_actor_never_shares_a_number() {
        let mut d = n();
        d.add(1, [0.0; 3], 4.0, false, false);
        d.add(2, [0.0; 3], 6.0, false, false);
        assert_eq!(d.shown.len(), 2);
    }

    #[test]
    fn a_critical_colours_the_number_it_joins() {
        let mut d = n();
        d.add(3, [0.0; 3], 5.0, false, false);
        d.add(3, [0.0; 3], 5.0, true, false);
        assert!(d.shown[0].crit);
        assert_eq!(d.shown[0].colour(), Color::srgb(1.0, 0.78, 0.25));
    }

    #[test]
    fn a_kill_starts_its_own_number_and_is_red() {
        let mut d = n();
        d.add(3, [0.0; 3], 5.0, false, false);
        d.add(3, [0.0; 3], 50.0, false, true);
        assert_eq!(d.shown.len(), 2);
        assert_eq!(d.shown[1].colour(), Color::srgb(1.0, 0.25, 0.2));
    }

    #[test]
    fn numbers_expire() {
        let mut d = n();
        d.add(1, [0.0; 3], 1.0, false, false);
        d.tick(LIFE - 0.01);
        assert_eq!(d.shown.len(), 1);
        d.tick(0.02);
        assert!(d.shown.is_empty());
    }

    #[test]
    fn no_more_than_the_cap_stay() {
        let mut d = n();
        for i in 0..MOST as u32 + 5 {
            d.add(i, [0.0; 3], 1.0, false, false);
        }
        assert_eq!(d.shown.len(), MOST);
        assert_eq!(d.shown.last().unwrap().target, MOST as u32 + 4);
    }

    #[test]
    fn the_number_rises_with_age() {
        let mut f = FloatingDamage { target: 1, pos: [0.0, 0.0, 10.0], amount: 12.4, age: 0.0, crit: false, kill: false };
        let start = f.at()[2];
        f.age = 0.5;
        assert!(f.at()[2] > start);
        assert_eq!(f.text(), "12");
        f.amount = 12.6;
        assert_eq!(f.text(), "13");
    }
}
