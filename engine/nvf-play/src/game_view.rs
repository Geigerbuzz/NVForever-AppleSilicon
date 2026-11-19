//! `GameView`: the read-only, versioned snapshot presentation reads of the simulation.
//!
//! Stage B of the simulation thread (`docs/design/sim-thread.md`) has to stop the HUD,
//! the NIF mirror, tiles, dialogue and the rest from borrowing the live `Game` and
//! `ScriptState`: the worker will own the game (`nvf-investigations/22` §5.2, §P4). This
//! module is the read side of that split. A view is published after each tick, is shared
//! by `Arc`, and exposes no mutable access to the game.
//!
//! What it carries is exactly what the moved readers ask for, and no more: the player's
//! ref, pose and HUD numbers, quests and stages, materialised refs and their names,
//! globals, the clock, menu/pause/loading state, the actor alert projection, the refs a
//! script turned or resized, and the step's events. Immutable game data (`GameData`) is
//! shared by reference; it never changes after load, so it does not need copying.
//!
//! Until the owner moves, the view is captured on main from the live `Game` after
//! `run_scripts` applied a tick ([`GameView::publish`]), and the readers that moved use
//! [`GameView::latest`]. A capture must not change the game: [`capture`] only reads, and
//! the test `capturing_a_view_leaves_the_state_digest_alone` holds that to the save
//! digest. Slice 2 (the owner move) replaces the capture with the worker's published
//! snapshot; the readers do not change again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bevy::prelude::Resource;
use fnv_game::awareness::State;
use fnv_game::game::Game;
use fnv_game::trace::Event;
use fnv_game::GameData;
use fnv_sim::FormId;

use crate::hud::Sneak;
use crate::sim::{SimState, SimTables};

/// The player and its HUD numbers, read after a tick. `health` and `max_health` are the
/// HUD's own numbers (the maximum includes the aid items' temporary modifier); `ap` is
/// `[base, permanent modifier, damage]` with the temporary modifier added to the base,
/// as `crate::hud` reads it. The AP a VATS mark reserves is applied by the HUD, which
/// owns it.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerView {
    pub reference: u32,
    pub level: i32,
    pub dead: bool,
    /// `Game::controls_locked`, the seven control groups.
    pub controls: [bool; 7],
    pub sneak: Sneak,
    /// Who the player is detected by, in `Game::player_detectors_for_sneak` order.
    pub detected_by: Vec<u32>,
    pub health: f64,
    pub max_health: f64,
    /// `[base, permanent modifier, damage]` for action points, and the aid items'
    /// temporary modifier; the HUD adds them as it did on the live game.
    pub ap: [f64; 3],
    pub ap_temporary: f64,
    pub auto_objectives: bool,
    pub quest_updates_killed: u64,
}

/// One quest's stage and objective flags.
#[derive(Clone, Debug, PartialEq)]
pub struct QuestView {
    pub id: u32,
    pub running: bool,
    pub completed: bool,
    pub failed: bool,
    pub stage: i32,
    pub stages_done: Vec<i32>,
    pub objectives: Vec<ObjectiveView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectiveView {
    pub index: i32,
    pub displayed: bool,
    pub completed: bool,
}

/// A materialised reference (`World::changed`, i.e. the live set: loaded cells, created
/// refs and everything a script or physics has touched). `present` is `Game`'s own rule
/// (enabled through its enable parents and not deleted).
#[derive(Clone, Debug, PartialEq)]
pub struct RefView {
    pub id: u32,
    pub base: u32,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: Option<f32>,
    pub enabled: bool,
    pub deleted: bool,
    pub present: bool,
    pub dead: bool,
    pub actor: bool,
    /// `SimState::ref_name` as the live game shows it (script rename included). `None`
    /// for a ref whose base has no name in the loaded data.
    pub name: Option<String>,
}

/// The presentation projection of one actor's awareness and weapon state
/// (`nvforever`'s `alert`, `creature_pace`, `creature_stance` and `sneaking` readers).
#[derive(Clone, Debug, PartialEq)]
pub struct ActorView {
    pub reference: u32,
    pub name: String,
    pub state: State,
    pub in_combat: bool,
    pub dead: bool,
    pub combat_target: Option<u32>,
    /// Where a searching actor goes (`Awareness::search_alarm`).
    pub search_at: Option<[f32; 3]>,
    pub draws_weapon: bool,
    pub wants_weapon_out: bool,
    pub alert_stance: bool,
    /// A weapon use is running (`Game::active_weapon_use`).
    pub weapon_use: bool,
    /// It warns the player (`Game::warning_to`).
    pub warns: bool,
    /// Its package hides its weapon (Weapons Unequipped).
    pub weapon_unequipped: bool,
    pub fleeing: bool,
    pub sneaks: bool,
}

/// The conversation with the player, if one runs.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogueView {
    pub actor: FormId,
    pub through: Option<FormId>,
    /// The response being said, if one is.
    pub line: Option<FormId>,
    pub choices: usize,
    pub topic_list: bool,
    pub lines: u32,
}

/// The menu, message box and pause state `Game` keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuView {
    pub menu: Option<u16>,
    /// `Game::paused`: a menu is open or a loading screen is up.
    pub paused: bool,
    pub loading: bool,
    pub boxes: usize,
    pub front: Option<FormId>,
    pub front_buttons: Option<usize>,
    /// The perks' choice list's target, if it is open (`Game::activate_menu`).
    pub activate_target: Option<u32>,
}

/// What the tile HUD needs of the UI tree: the menu files are loaded, the HUD menu is in
/// the tree and its root is drawn (`crate::tiles::vanilla::root_drawn`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiView {
    pub files: bool,
    pub hud: bool,
    pub hud_drawn: bool,
}

/// The immutable data of one capture. Readers reach it through [`GameView::latest`]; the
/// `Arc` makes a clone of a view a refcount bump and gives no mutable access.
pub struct GameViewState {
    /// Counts captures, from 1.
    pub generation: u64,
    pub frame: u64,
    /// `Game::time`, seconds of game time.
    pub time: f64,
    /// The clock as the time globals hold it, when the data defines them.
    pub calendar: Option<fnv_sim::clock::Calendar>,
    /// Immutable game data, shared: names, messages, load order. Never changes.
    pub data: &'static GameData,
    /// The immutable simulation tables, for names of refs the view does not carry.
    pub tables: SimTables,
    pub player: PlayerView,
    pub quests: BTreeMap<FormId, QuestView>,
    pub globals: BTreeMap<FormId, f32>,
    pub refs: BTreeMap<u32, RefView>,
    pub actors: BTreeMap<u32, ActorView>,
    pub dialogue: Option<DialogueView>,
    pub menu: MenuView,
    pub ui: UiView,
    /// Refs a script's Rotate turned or SetScale resized in the tick (`Game::turned`).
    pub turned: Vec<u32>,
    /// The tick's events, in order.
    pub events: Vec<Event>,
}

impl GameViewState {
    /// Read the live game and the played world into a view. Called after a tick, on main.
    ///
    /// `game.world` is the stand-in between turns (`script::with_world` swaps the played
    /// world in for a tick), so the refs and globals come from `sim.world`, exactly as
    /// the readers did before. Nothing here writes to `game` or the world; the digest
    /// test holds that.
    pub fn capture(game: &mut Game<'static>, sim: &SimState, events: &[Event], generation: u64) -> GameViewState {
        let tables = sim.tables();
        let player = player_view(game, sim);
        let quests = game
            .quests
            .iter()
            .map(|(&id, q)| {
                let objectives = q
                    .objectives
                    .iter()
                    .map(|(&index, o)| ObjectiveView { index, displayed: o.displayed, completed: o.completed })
                    .collect();
                (id, QuestView { id: id.0, running: q.running, completed: q.completed, failed: q.failed, stage: q.stage(), stages_done: q.stages_done.iter().copied().collect(), objectives })
            })
            .collect();
        // Every global the plugins define, with the run-time write over the authored
        // value. The tables hold a few hundred; a reader can then always answer.
        let globals = sim
            .forms
            .globals
            .iter()
            .map(|(&id, &authored)| (id, sim.world.global(id).unwrap_or(authored)))
            .collect();
        let refs = ref_view_map(game, sim, &tables);
        let actors = actor_view_map(game, sim, &refs);
        let dialogue = game.dialogue.as_ref().map(|c| DialogueView {
            actor: c.actor,
            through: c.through,
            line: c.line.as_ref().map(|l| l.info),
            choices: c.choices.len(),
            topic_list: c.topic_list,
            lines: c.lines,
        });
        let front = game.front_box();
        let menu = MenuView {
            menu: game.menu,
            paused: game.paused(),
            loading: game.loading,
            boxes: game.boxes.len(),
            front: game.boxes.first().copied(),
            front_buttons: front.and_then(|b| b.buttons),
            activate_target: game.activate_menu.as_ref().map(|m| m.target.0),
        };
        let files = game.ui_files.is_some();
        let hud = files.then(|| game.ui_tree.menu(crate::tiles::draw::HUD_MENU)).flatten();
        let ui = UiView {
            files,
            hud: hud.is_some(),
            hud_drawn: hud.is_some_and(|m| crate::tiles::vanilla::root_drawn(&game.ui_tree, m)),
        };
        GameViewState {
            generation,
            frame: game.frame,
            time: game.time,
            calendar: sim.world.calendar().ok(),
            data: game.data,
            tables,
            player,
            quests,
            globals,
            refs,
            actors,
            dialogue,
            menu,
            ui,
            turned: game.turned.iter().map(|f| f.0).collect(),
            events: events.to_vec(),
        }
    }
}

fn player_view(game: &mut Game<'static>, _sim: &SimState) -> PlayerView {
    let me = FormId::PLAYER_REF;
    let temporary = |g: &Game, code| fnv_game::functions::actor_value_temporary(g, me, code);
    let max_health = game.max_health(me) + temporary(game, fnv_game::actor_values::HEALTH);
    let health = fnv_game::functions::actor_health(game, me).unwrap_or(max_health);
    let ap = fnv_game::functions::actor_value_parts(game, me, fnv_game::actor_values::ACTION_POINTS).unwrap_or([0.0, 0.0, 0.0]);
    let ap_temporary = temporary(game, fnv_game::actor_values::ACTION_POINTS);
    PlayerView {
        reference: me.0,
        level: game.player_level() as i32,
        dead: game.is_dead(me),
        controls: game.controls_locked(),
        sneak: crate::hud::sneak_now(game),
        detected_by: game.player_detectors_for_sneak().into_iter().map(|f| f.0).collect(),
        health,
        max_health,
        ap,
        ap_temporary,
        auto_objectives: game.player.auto_objectives,
        quest_updates_killed: game.ui.quest_updates_killed,
    }
}

fn ref_view_map(game: &Game<'static>, sim: &SimState, tables: &SimTables) -> BTreeMap<u32, RefView> {
    sim.world
        .changed()
        .map(|(id, s)| {
            let name = tables.ref_name(Some(game), id.0).map(str::to_string);
            (
                id.0,
                RefView {
                    id: id.0,
                    base: s.base.0,
                    pos: s.pos,
                    rot: s.rot,
                    scale: s.scale,
                    enabled: s.enabled(),
                    deleted: s.deleted(),
                    present: sim.present(id.0),
                    dead: game.is_dead(id),
                    actor: sim.is_actor(id.0),
                    name,
                },
            )
        })
        .collect()
}

fn actor_view_map(game: &Game<'static>, sim: &SimState, refs: &BTreeMap<u32, RefView>) -> BTreeMap<u32, ActorView> {
    // Every actor the awarenesses know, plus every actor the view carries that they do
    // not (an actor whose state was never measured still draws its weapon and name).
    let mut ids: BTreeSet<FormId> = game.awareness.actors.keys().copied().collect();
    ids.extend(refs.values().filter(|r| r.actor).map(|r| FormId(r.id)));
    ids.into_iter()
        .map(|id| {
            let aware = game.awareness.get(id);
            let state = game.awareness.state(id);
            let name = refs.get(&id.0).and_then(|r| r.name.clone()).unwrap_or_else(|| sim.ref_name(Some(game), id.0).unwrap_or_default().to_string());
            (
                id.0,
                ActorView {
                    reference: id.0,
                    name,
                    state,
                    in_combat: state.in_combat(),
                    dead: game.is_dead(id),
                    combat_target: aware.and_then(|a| a.combat_target().map(|(t, _)| t.0)),
                    search_at: aware.and_then(|a| a.search_alarm().map(|x| x.at)),
                    draws_weapon: game.draws_weapon(id),
                    wants_weapon_out: game.wants_weapon_out(id),
                    alert_stance: game.alert_stance(id),
                    weapon_use: game.active_weapon_use(id).is_some(),
                    warns: game.warning_to(id).is_some(),
                    weapon_unequipped: game.package_has(id, fnv_game::package::flags::WEAPONS_UNEQUIPPED),
                    fleeing: game.awareness.tactics.flights.contains_key(&id),
                    sneaks: game.sneaks(id),
                },
            )
        })
        .collect()
}

/// The read side of the simulation: an `Arc` snapshot with a generation, or nothing
/// before the first tick (and while the scripts are off or loading). Cloning is a
/// refcount bump, and there is no API that hands out a `&mut GameViewState`.
#[derive(Resource, Clone, Default)]
pub struct GameView {
    state: Option<Arc<GameViewState>>,
    /// The tick's events, put here by `apply_tick_outcome` and taken by the next publish.
    pending_events: Vec<Event>,
    generation: u64,
    /// A tick ran since the last publish: the view must be rebuilt.
    dirty: bool,
}

impl GameView {
    /// The newest published view, if one has been published.
    pub fn latest(&self) -> Option<&GameViewState> {
        self.state.as_deref()
    }

    pub fn generation(&self) -> u64 {
        self.state.as_ref().map_or(0, |s| s.generation)
    }

    pub fn frame(&self) -> Option<u64> {
        self.state.as_ref().map(|s| s.frame)
    }

    /// The tick's events wait here until the next publish. `apply_tick_outcome` calls
    /// this; the reader only ever sees them through [`GameViewState::events`].
    pub fn record_events(&mut self, events: Vec<Event>) {
        self.pending_events = events;
        self.dirty = true;
    }

    /// Whether a tick has run since the last publish.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Publish a capture and bump the generation. Events recorded since the last publish
    /// are folded in.
    pub fn publish(&mut self, game: &mut Game<'static>, sim: &SimState) {
        self.generation += 1;
        let events = std::mem::take(&mut self.pending_events);
        let state = GameViewState::capture(game, sim, &events, self.generation);
        self.state = Some(Arc::new(state));
        self.dirty = false;
    }

    /// Forget the view: the runtime is gone (scripts off, loading, a save being put back).
    pub fn clear(&mut self) {
        self.state = None;
        self.pending_events.clear();
        self.dirty = false;
    }

    pub fn player(&self) -> Option<&PlayerView> {
        self.latest().map(|s| &s.player)
    }

    pub fn ref_state(&self, id: u32) -> Option<&RefView> {
        self.latest()?.refs.get(&id)
    }

    /// A ref's shown name: the captured one, else the immutable table's for a ref the
    /// live set does not carry (a script rename of an unloaded actor is not kept there).
    pub fn ref_name(&self, id: u32) -> Option<&str> {
        let state = self.latest()?;
        state.refs.get(&id).and_then(|r| r.name.as_deref()).or_else(|| state.tables.ref_name(None, id))
    }

    pub fn quest(&self, id: u32) -> Option<&QuestView> {
        self.latest()?.quests.get(&FormId(id))
    }

    pub fn global(&self, id: u32) -> Option<f32> {
        self.latest()?.globals.get(&FormId(id)).copied()
    }

    pub fn actor(&self, id: u32) -> Option<&ActorView> {
        self.latest()?.actors.get(&id)
    }

    pub fn actor_state(&self, id: u32) -> Option<State> {
        Some(self.actor(id)?.state)
    }

    pub fn dialogue(&self) -> Option<&DialogueView> {
        self.latest()?.dialogue.as_ref()
    }

    pub fn menu(&self) -> MenuView {
        self.latest().map_or_default(|s| s.menu)
    }

    pub fn turned(&self) -> &[u32] {
        self.latest().map_or(&[], |s| &s.turned)
    }

    pub fn events(&self) -> &[Event] {
        self.latest().map_or(&[], |s| &s.events)
    }
}

/// Capture a tick's result for the readers. `apply_tick_outcome` marks the view dirty and
/// leaves the step's events; a frame without a tick keeps the last view (a paused or
/// loading frame changes nothing a reader shows).
pub fn publish(mut view: bevy::prelude::ResMut<GameView>, mut script: bevy::prelude::ResMut<crate::script::ScriptState>, sim: bevy::prelude::Res<crate::sim::SimState>) {
    if script.rt.is_none() {
        view.clear();
        return;
    }
    if !view.is_dirty() {
        return;
    }
    let rt = script.rt.as_mut().expect("checked above");
    view.publish(&mut rt.game, &sim);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::placed_ref;
    use fnv_esm::{LoadOrder, Schema};
    use fnv_game::game::GameConfig;
    use fnv_game::quest::QuestState;
    use fnv_game::quest::ObjectiveState;
    use fnv_script::table::FunctionTable;
    use fnv_sim::forms::FormStore;
    use fnv_sim::refs::{PlacedRef, RefTable};
    use fnv_sim::SimConfig;
    use std::path::Path;

    fn ids(seed: u32) -> FormId {
        FormId(seed)
    }

    /// A game and a played world over a handful of refs, quests and globals. The data
    /// tables are real (the schema's empty load order), so the capture runs the same
    /// code as the game.
    fn fixture() -> (Game<'static>, SimState) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
        let lo = LoadOrder::new(&[]).unwrap();
        let schema = Schema::load_dir(root.join("fnv")).unwrap();
        let functions = root.join("script/functions.json");
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&functions).unwrap()).unwrap();
        let mut forms = FormStore::build(&lo, &schema);
        // Three globals the test writes through the world.
        for (id, v) in [(0x500u32, 1.0f32), (0x501, 2.5), (0x502, -3.0)] {
            forms.globals.insert(ids(id), v);
        }
        let forms: &'static FormStore = Box::leak(Box::new(forms));
        let mut refs = RefTable::default();
        let placed = [
            PlacedRef { pos: [10.0, 20.0, 30.0], ..placed_ref(0x101) },
            PlacedRef { sig: *b"ACHR", pos: [1.0, 2.0, 3.0], rot: [0.0, 0.0, 1.0], scale: Some(0.5), ..placed_ref(0x102) },
        ];
        for p in placed {
            refs.by_cell.entry(p.cell.unwrap()).or_default().push(p.id);
            refs.refs.insert(p.id, p);
        }
        let refs: &'static RefTable = Box::leak(Box::new(refs));
        let data: &'static GameData = Box::leak(Box::new(GameData::build(&lo, &schema, FunctionTable::load(&functions).unwrap(), &json, refs)));
        let mut game = Game::new(data, fnv_sim::World::new(forms, refs, SimConfig::default()), GameConfig::default());
        let mut sim = SimState { forms, refs, world: fnv_sim::World::new(forms, refs, SimConfig::default()) };

        // The world's refs, a moved one, and the player's own state.
        sim.world.get(ids(0x101)).unwrap().pos = [11.0, 22.0, 33.0];
        sim.world.get(ids(0x102)).unwrap().pos = [4.0, 5.0, 6.0];
        sim.world.set_global(ids(0x500), 7.5).unwrap();
        sim.world.set_global(ids(0x501), -1.25).unwrap();
        game.quests.insert(ids(0x400), QuestState { running: true, completed: false, failed: false, stages_done: [5, 10].into_iter().collect(), objectives: [(1, ObjectiveState { displayed: true, completed: false })].into_iter().collect(), ..QuestState::default() });
        game.quests.insert(ids(0x401), QuestState { running: false, completed: true, failed: false, ..QuestState::default() });
        game.player.level = Some(7);
        game.player.auto_objectives = true;
        game.ui.quest_updates_killed = 2;
        (game, sim)
    }

    #[test]
    fn a_view_answers_as_the_live_game_does_for_refs_quests_and_globals() {
        let (mut game, sim) = fixture();
        let view = GameViewState::capture(&mut game, &sim, &[], 1);
        // Refs: the live world's materialised ones, field for field.
        for (id, s) in sim.world.changed() {
            let r = view.refs.get(&id.0).unwrap_or_else(|| panic!("{id} missing"));
            assert_eq!((r.pos, r.rot, r.scale), (s.pos, s.rot, s.scale), "{id}");
            assert_eq!(r.enabled, s.enabled(), "{id}");
            assert_eq!(r.deleted, s.deleted(), "{id}");
            assert_eq!(r.present, sim.present(id.0), "{id}");
            assert_eq!(r.dead, game.is_dead(id), "{id}");
        }
        // Quests: stage and objectives.
        for (id, q) in &game.quests {
            let v = view.quests.get(id).unwrap_or_else(|| panic!("{id} missing"));
            assert_eq!((v.running, v.completed, v.failed, v.stage), (q.running, q.completed, q.failed, q.stage()));
            assert_eq!(v.stages_done, q.stages_done.iter().copied().collect::<Vec<_>>());
            assert_eq!(v.objectives.len(), q.objectives.len());
            for o in &v.objectives {
                let live = q.objectives[&o.index];
                assert_eq!((o.displayed, o.completed), (live.displayed, live.completed));
            }
        }
        // Globals: authored and written.
        for (&id, &authored) in &sim.forms.globals {
            assert_eq!(view.globals.get(&id), Some(&sim.world.global(id).unwrap_or(authored)), "{id}");
        }
        // The player and the HUD numbers are the game's.
        assert_eq!(view.player.reference, FormId::PLAYER_REF.0);
        assert_eq!(view.player.controls, game.controls_locked());
        assert_eq!(view.player.auto_objectives, game.player.auto_objectives);
        assert_eq!(view.player.quest_updates_killed, game.ui.quest_updates_killed);
        assert_eq!(view.menu.front, game.boxes.first().copied());
    }

    #[test]
    fn capturing_a_view_leaves_the_state_digest_alone() {
        let (mut game, sim) = fixture();
        let before_game = crate::sim_thread::game_state_digest(&game);
        let before_world = crate::sim_thread::world_state_digest(&sim.world);
        let _ = GameViewState::capture(&mut game, &sim, &[], 1);
        assert_eq!(crate::sim_thread::game_state_digest(&game), before_game, "the capture wrote to Game");
        assert_eq!(crate::sim_thread::world_state_digest(&sim.world), before_world, "the capture wrote to the world");
    }

    #[test]
    fn a_published_view_bumps_its_generation_and_a_cleared_one_is_gone() {
        let (mut game, sim) = fixture();
        let mut view = GameView::default();
        assert!(view.latest().is_none());
        view.publish(&mut game, &sim);
        assert_eq!(view.generation(), 1);
        assert_eq!(view.frame(), Some(game.frame));
        let first = view.latest().unwrap() as *const GameViewState;
        view.publish(&mut game, &sim);
        assert_eq!(view.generation(), 2);
        assert_ne!(view.latest().unwrap() as *const GameViewState, first);
        view.clear();
        assert!(view.latest().is_none());
        assert_eq!(view.generation(), 0);
    }

    #[test]
    fn the_view_reports_which_refs_are_actors_and_shares_the_tables() {
        let (mut game, sim) = fixture();
        let view = GameViewState::capture(&mut game, &sim, &[], 1);
        assert!(!view.refs.get(&0x101).unwrap().actor);
        assert!(view.refs.get(&0x102).unwrap().actor);
        // The fixture's data has no names: the ref is present with none, and lookups
        // through the tables agree.
        assert_eq!(view.refs.get(&0x101).unwrap().name, None);
        assert_eq!(view.tables.name(ids(0x201)), None);
    }

    #[test]
    fn events_carry_the_step_and_drain_into_the_next_publish() {
        let (mut game, sim) = fixture();
        let event = Event { frame: 9, kind: fnv_game::trace::EventKind::GlobalSet { global: ids(0x500), value: 7.5 } };
        let mut view = GameView::default();
        view.record_events(vec![event.clone()]);
        view.publish(&mut game, &sim);
        assert_eq!(view.events(), &[event]);
        // The next publish does not repeat them.
        view.publish(&mut game, &sim);
        assert!(view.events().is_empty());
    }
}
