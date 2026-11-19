//! The one-frame script pipeline (nvf-investigations 19 §4.4, 22 §5.2): `Game::tick` runs
//! on a dedicated worker at the end of the rendered frame and its result is joined before
//! the next frame's input. Main keeps the frame's pre-tick work (inventory changes, menu
//! keys, test aids, console lines, trigger volumes) and applies the tick's outcome — the
//! event effects, `RefChanged`/`Travel` messages, HUD lines — at the next frame's
//! `PlaySet::Scripts`.
//!
//! Why this shape: `run_scripts` held `&mut PhysState` as the VM's ray caster for the whole
//! tick, so physics and scripts could not overlap. The worker gets a [`QueryScene`]
//! published after the frame's physics instead; the world itself stays on main's side and
//! is handed over with the batch (the worker's world is authoritative for the tick, and
//! main touches neither the runtime nor `SimState::world` while the batch is in flight).
//!
//! Latency: one rendered frame for script effects. Player input, movement, the camera and
//! physics are not delayed (they never wait for the script worker); a script effect is
//! seen by AI and the UI one frame after today. Input is journaled per fixed step, the
//! tick's events carry `(step, seq)`, and the game's state digest can be replayed from the
//! journal ([`crate::sim_thread`]).
//!
//! ScriptRunner (JIP's `nvse\plugins\scripts` files) runs in this batch, before
//! `Game::tick`, so the moment files of a load/new game and their `SetGameMainLoopCallback`
//! work are on the same fixed step as the tick. The engine never runs a ScriptRunner file
//! once per rendered frame in this build: `Moment::{Restart,Load,NewGame}` are one-shot,
//! and the every-frame callbacks those files register (`Game::run_main_loop`, `ScriptWait`)
//! are inside `Game::tick`, which this module owns.

use super::{land_texture_at, log_script_runner, Runtime, ScriptState};
use crate::phys::PhysState;
use crate::sim::SimState;
use crate::PlayData;
use bevy::prelude::*;
use fnv_game::script_runner::{Moment, SrRun};
use fnv_game::trace::Event;
use fnv_phys::{Filter, Key, Owner, QueryScene};
use fnv_sim::FormId;
use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::sim_thread::{since_ms, Generation, InputJournal, JournalError, PipelineStats, Step};

/// What the worker needs to run one frame's due ticks, prepared after the frame's
/// pre-tick work on main. It carries only owned/copy data; the runtime travels in the
/// job beside it.
#[derive(Clone, Debug)]
pub struct TickRequest {
    pub generation: Generation,
    /// The first fixed step of the batch.
    pub step: Step,
    /// Ticks due (one; two-tick frames take the synchronous path).
    pub ticks: u32,
    /// The gameplay tick's game seconds.
    pub dt: f64,
    /// The player's collider key, kept out of script rays as the live caster does.
    pub player_key: Option<Key>,
    /// Event index before the tick (talk-after looks at events from here).
    pub from: usize,
    /// Event index before the pre-tick aid items (aid effects are counted from here).
    pub aid_from: usize,
    /// The worldspace for a land-texture ray.
    pub worldspace: u32,
    /// The ScriptRunner moments of this tick (load, new game), in the order they occur.
    pub script_runner: Vec<Moment>,
    /// The player's feet when the tick was prepared, for a travel-to-where-you-stand.
    pub feet: Option<[f32; 3]>,
    /// The pre-tick aid lines to add to the trace with the tick's events.
    pub aid_lines: Vec<serde_json::Value>,
    /// References the console's lines moved before the tick (the tick clears `turned`).
    pub console_turned: BTreeSet<FormId>,
}

/// One `PushObject` a script asked for: applied to `PhysState` on main before the next
/// physics step (the worker never mutates physics).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PushOp {
    pub reference: FormId,
    pub origin: [f32; 3],
    pub force: f32,
}

/// What one completed batch produced. Everything here was owned by the runtime or the
/// scene; main applies it in `ScriptState::apply_tick_outcome`.
#[derive(Debug)]
pub struct TickOutcome {
    pub generation: Generation,
    pub step: Step,
    pub events: Vec<Event>,
    pub skip: BTreeSet<usize>,
    pub late: Vec<FormId>,
    pub culled: Vec<FormId>,
    pub move_fades: Vec<(FormId, bool)>,
    pub marked: Vec<FormId>,
    pub answered_boxes: Vec<FormId>,
    pub loading_menu: bool,
    pub pushes: Vec<PushOp>,
    pub script_runner: Vec<(Moment, SrRun)>,
    pub aid_lines: Vec<serde_json::Value>,
    /// References the console's lines moved before the tick.
    pub console_turned: BTreeSet<FormId>,
    /// The tick's own wall time on the worker.
    pub ms: f64,
    /// Trace time: seconds since the runtime started, and game time.
    pub t: f64,
    pub gt: f64,
    /// Whether the tick ran (the pre-tick early paths leave this false).
    pub ticked: bool,
    pub feet: Option<[f32; 3]>,
}

/// A prepared job waiting for the frame's last system (so main keeps the runtime through
/// `Ui`, `Sync` and `PostUpdate`).
pub struct Prepared {
    request: TickRequest,
    scene: QueryScene,
    play: PlayData,
}

/// The input a journal entry records: everything outside the runtime that decides the
/// tick. The runtime's own state is handed over in the job; a replay starts from the same
/// runtime and consumes these in step order.
#[derive(Clone, Debug)]
pub struct JournalInput {
    pub input: fnv_game::script_input::ScriptInput,
    pub dt: f64,
    pub ticks: u32,
    pub loading: bool,
    pub script_runner: Vec<Moment>,
    pub from: usize,
    pub aid_from: usize,
}

struct Job {
    rt: Runtime,
    request: TickRequest,
    scene: QueryScene,
    play: PlayData,
}

/// Ask macOS for the interactive QoS on the worker's own thread: the sim worker owns
/// `Game` for a frame and sits on the critical path, so it must not be placed on an
/// efficiency core by the scheduler's default for a plain thread. The compute pool is
/// left at the default QoS; work stealing handles its E-cores.
#[cfg(target_os = "macos")]
fn raise_sim_priority() {
    // SAFETY: `pthread_set_qos_class_self_np` only sets the calling thread's QoS class and
    // reads no memory of ours.
    let r = unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0) };
    if r != 0 {
        warn!("sim thread: cannot raise the worker's QoS to user-interactive ({r}); it may land on an efficiency core");
    }
}

#[cfg(not(target_os = "macos"))]
fn raise_sim_priority() {}

struct Done {
    generation: Generation,
    step: Step,
    rt: Runtime,
    outcome: TickOutcome,
}

/// A completed batch on main's side: the authoritative runtime, back from the worker.
pub struct TickDone {
    pub rt: Runtime,
    pub outcome: TickOutcome,
}

/// The worker and the one job in flight. One batch at a time: submit at the end of a
/// frame, join before the next frame's input. A frame that owes no tick submits nothing.
pub struct Pipeline {
    tx: Sender<Job>,
    rx: std::sync::Mutex<Receiver<Done>>,
    worker: Option<JoinHandle<()>>,
    pending: Option<Prepared>,
    in_flight: Option<(Generation, Step, Instant)>,
    journal: InputJournal<JournalInput>,
    /// The journal reached its capacity; stop recording (and warning) for the session.
    journal_full: bool,
    stats: PipelineStats,
    generation: Generation,
    /// `NVF_SIM_THREAD_SNAPSHOT=1`: publish the batch's ordered changed poses into
    /// [`crate::sim_thread::SimView`] (stage B's commit path; off by default until its
    /// readers — NIF mirror, HUD — are moved).
    snapshot: bool,
    /// Frames left running synchronous: set after a late join, so a worker that cannot
    /// meet the window is not asked again at once.
    cooldown: u32,
    /// Consecutive late joins, for the cooldown's backoff (0 after a join that fit).
    backoff: u32,
}

impl Pipeline {
    /// `NVF_SIM_THREAD=1` (or `scripts`) turns the script pipeline on; `0`/`off`/unset
    /// keeps today's synchronous `run_scripts`. A value this build does not know is
    /// reported and treated as off.
    pub fn from_env() -> Option<Pipeline> {
        match std::env::var("NVF_SIM_THREAD").ok().as_deref() {
            Some("1") | Some("on") | Some("scripts") => {
                let p = Pipeline::new();
                info!("sim thread: the script tick runs on a worker after physics, joined before the next frame's input (+1 frame of script latency)");
                Some(p)
            }
            Some("0") | Some("off") | Some("false") | None => None,
            Some(other) => {
                warn!("NVF_SIM_THREAD={other}: expected 0/off or 1/scripts; the script tick stays on the main thread");
                None
            }
        }
    }

    pub fn new() -> Pipeline {
        let (tx, job_rx) = mpsc::channel::<Job>();
        let (done_tx, rx) = mpsc::channel::<Done>();
        let worker = thread::Builder::new().name("nvf-sim-script".into()).spawn(move || {
            raise_sim_priority();
            while let Ok(job) = job_rx.recv() {
                let t = Instant::now();
                let (rt, mut outcome) = run_tick(job);
                outcome.ms = since_ms(t);
                let done = Done { generation: outcome.generation, step: outcome.step, rt, outcome };
                if done_tx.send(done).is_err() {
                    break;
                }
            }
        });
        let stats = PipelineStats::default();        match worker {
            Ok(_) => {}
            Err(ref e) => warn!("sim thread: cannot start the script worker: {e}"),
        }
        Pipeline {
            tx,
            rx: std::sync::Mutex::new(rx),
            worker: worker.ok(),
            pending: None,
            in_flight: None,
            journal: InputJournal::new(JOURNAL_CAPACITY),
            journal_full: false,
            stats,
            generation: 0,
            snapshot: std::env::var_os("NVF_SIM_THREAD_SNAPSHOT").is_some(),
            cooldown: 0,
            backoff: 0,
        }
    }

    /// Whether this frame may submit a tick (no late-join cooldown running).
    pub fn offload_allowed(&self) -> bool {
        self.cooldown == 0
    }

    /// Count one frame of the synchronous cooldown after a late join.
    pub fn tick_cooldown(&mut self) {
        self.cooldown = self.cooldown.saturating_sub(1);
    }

    fn set_cooldown(&mut self, frames: u32) {
        self.cooldown = self.cooldown.max(frames);
    }

    /// Whether this pipeline publishes the ordered pose commit (`NVF_SIM_THREAD_SNAPSHOT`).
    pub fn snapshot_enabled(&self) -> bool {
        self.snapshot
    }

    pub fn stats(&self) -> PipelineStats {
        let mut s = self.stats;
        s.journal_entries = self.journal.len();
        s
    }

    pub fn journal(&self) -> &InputJournal<JournalInput> {
        &self.journal
    }

    pub fn in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Prepare the batch after the frame's pre-tick work. The scene is published by the
    /// caller from `PhysState` after `PlaySet::Physics` (the state the live caster would
    /// have used); `scene_ms` is its main-thread cost.
    pub fn prepare(&mut self, mut request: TickRequest, scene: QueryScene, play: PlayData, scene_ms: f64) {
        self.stats.record_scene(scene_ms);
        request.generation = self.next_generation();
        self.pending = Some(Prepared { request, scene, play });
    }

    fn next_generation(&mut self) -> Generation {
        self.generation += 1;
        self.generation
    }

    /// Hand the runtime and the prepared batch to the worker (the frame's last system).
    /// The simulated world moves from `SimState` into the runtime for the batch; main
    /// must not read `SimState::world` until [`Pipeline::join`].
    pub fn submit(&mut self, slot: &mut Option<Runtime>, sim: &mut SimState) -> bool {
        let Some(prepared) = self.pending.take() else { return false };
        let Some(mut rt) = slot.take() else {
            self.pending = Some(prepared);
            return false;
        };
        // The played world, as `with_world` swaps it for every synchronous tick.
        std::mem::swap(&mut rt.game.world, &mut sim.world);
        let entry = JournalInput {
            input: rt.game.input.clone(),
            dt: prepared.request.dt,
            ticks: prepared.request.ticks,
            loading: rt.game.loading,
            script_runner: prepared.request.script_runner.clone(),
            from: prepared.request.from,
            aid_from: prepared.request.aid_from,
        };
        if !self.journal_full {
            match self.journal.record(prepared.request.step, prepared.request.ticks, entry) {
                Ok(()) => {}
                Err(JournalError::Full { capacity }) => {
                    self.journal_full = true;
                    info!("sim thread: the input journal is full ({capacity} steps); recording stops for this session");
                }
                Err(e) => warn!("sim thread: input journal: {e}"),
            }
        }
        let generation = prepared.request.generation;
        let step = prepared.request.step;
        let job = Job { rt, request: prepared.request, scene: prepared.scene, play: prepared.play };
        match self.tx.send(job) {
            Ok(()) => {
                self.in_flight = Some((generation, step, Instant::now()));
                self.stats.submitted += 1;
                true
            }
            Err(e) => {
                warn!("sim thread: the script worker is gone; the tick of this frame is lost");
                let mut job = e.0;
                std::mem::swap(&mut job.rt.game.world, &mut sim.world);
                *slot = Some(job.rt);
                false
            }
        }
    }

    /// Join the batch in flight, blocking: for exit and for a caller that must serialize
    /// the runtime (save/load through the worker). The frame's join has had
    /// `PostUpdate` + the render phase (the submit moved to the end of `Update`), so a
    /// 2.6 ms tick finds the worker done; a miss is logged and starts a synchronous
    /// cooldown rather than asking the same slow worker every frame.
    pub fn join(&mut self, sim: &mut SimState) -> Option<TickDone> {
        let Some((generation, step, started)) = self.in_flight.take() else { return None };
        let inflight = since_ms(started);
        self.stats.record_inflight(inflight);
        let wait_start = Instant::now();
        let done = match self.rx.lock().map(|r| r.recv()).unwrap_or_else(|_| Err(mpsc::RecvError)) {
            Ok(d) => d,
            Err(_) => {
                warn!("sim thread: the script worker stopped before returning generation {generation}");
                return None;
            }
        };
        self.stats.record_wait(since_ms(wait_start));
        if self.stats.last_wait_ms > 0.05 {
            self.backoff = (self.backoff + 1).min(5);
            self.set_cooldown(120 * self.backoff);
        } else {
            self.backoff = 0;
        }
        if done.generation != generation {
            warn!("sim thread: expected generation {generation}, got {} (step {} vs {step})", done.generation, done.step);
        }
        let mut rt = done.rt;
        std::mem::swap(&mut rt.game.world, &mut sim.world);
        self.stats.joined += 1;
        self.stats.last_generation = done.generation;
        self.stats.record_work(done.outcome.ms);
        self.stats.events += done.outcome.events.len() as u64;
        Some(TickDone { rt, outcome: done.outcome })
    }

    /// Join and drop the batch, for exit. Returns false when nothing was in flight.
    pub fn drain(&mut self, sim: &mut SimState) -> bool {
        if self.join(sim).is_some() {
            self.pending = None;
            true
        } else {
            false
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // Closing the job channel ends the worker after the job in flight; drop the
        // sender first, then wait so no thread outlives the app.
        self.pending = None;
        let (tx, _) = mpsc::channel();
        let old = std::mem::replace(&mut self.tx, tx);
        drop(old);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

/// The journal's replay window: long enough for a parity run's segment, bounded so a
/// session's journal cannot grow without limit.
pub const JOURNAL_CAPACITY: usize = 60 * 60 * 10;

/// Join the previous frame's batch before `PlaySet::Input`: the runtime comes back, the
/// world returns to `SimState`, and `PushObject` pushes reach physics before this frame's
/// steps. The outcome's effects are applied at the next `PlaySet::Scripts` (one frame of
/// script latency; see the module notes).
pub(crate) fn join_script_tick(mut script: ResMut<ScriptState>, mut sim: ResMut<SimState>, mut phys: ResMut<PhysState>, mut view: ResMut<crate::sim_thread::SimView>) {
    let Some(pipeline) = script.pipeline.as_mut() else { return };
    let Some(done) = pipeline.join(&mut sim) else { return };
    let stats = pipeline.stats();
    let publish = pipeline.snapshot_enabled();
    let (generation, step) = (done.outcome.generation, done.outcome.step);
    let digest = std::env::var_os("NVF_PLAY_TEST_SIM_DIGEST").map(|_| outcome_digest(&done.rt));
    if stats.joined <= 5 || stats.joined % STATS_EVERY == 0 {
        info!(
            "sim thread: {} ticks, {} joined, {:.2} ms work ({:.2} max), {:.2} ms inflight, {:.2} ms wait ({:.2} max), {} late, scene {:.2} ms, {} journal entries, {} events, generation {}",
            stats.submitted, stats.joined, stats.last_work_ms, stats.max_work_ms, stats.last_inflight_ms, stats.last_wait_ms, stats.max_wait_ms, stats.misses, stats.last_scene_ms, stats.journal_entries, stats.events, stats.last_generation
        );
        if let Some(d) = digest {
            info!("sim thread: state digest {d:016x}");
        }
    }
    if stats.last_wait_ms > 0.05 {
        warn!("sim thread: the join waited {:.2} ms; the next second runs synchronously", stats.last_wait_ms);
    }
    script.rt = Some(done.rt);
    for op in &done.outcome.pushes {
        super::apply_push_op(&mut phys, *op);
    }
    if publish {
        view.publish(generation, step, crate::sim_thread::PoseCommit::collect(&sim.world, generation, step), stats);
    }
    script.pending = Some(done.outcome);
}

/// Frames between `sim thread:` statistics lines.
const STATS_EVERY: u64 = 120;

/// Submit the frame's prepared batch at the end of `Update`/`PostUpdate`/`Last`, after
/// every main-thread reader has seen the runtime.
pub(crate) fn submit_script_tick(mut script: ResMut<ScriptState>, mut sim: ResMut<SimState>) {
    submit(&mut script, &mut sim);
}

/// [`submit_script_tick`] without the Bevy wrapper, so the fields of `ScriptState` can be
/// borrowed separately.
pub(crate) fn submit(script: &mut ScriptState, sim: &mut SimState) -> bool {
    let ScriptState { pipeline: Some(pipeline), rt, .. } = script else { return false };
    pipeline.submit(rt, sim)
}

/// Run one batch on the worker: the ScriptRunner moments, then the due `Game::tick`s,
/// then the runtime-only tail. No ECS, no `PhysState`; rays go through the scene.
fn run_tick(job: Job) -> (Runtime, TickOutcome) {
    let Job { mut rt, request, scene, play, .. } = job;
    let mut pushes: Vec<PushOp> = Vec::new();
    let mut script_runner: Vec<(Moment, SrRun)> = Vec::new();
    let t0 = Instant::now();
    with_scene_caster(&scene, &play, request.worldspace, request.player_key, || {
        // The moment files run on the tick, before it, as the synchronous path runs them.
        for &m in &request.script_runner {
            script_runner.extend(rt.game.run_script_runner(m).into_iter().map(|r| (m, r)));
        }
        for _ in 0..request.ticks {
            // The trigger volumes were tested on main before the submit (they read the
            // physics model cache, `PhysState::model_triggers`); every tick after the
            // first is outside this pipeline (two-tick frames take the synchronous path).
            rt.game.cfg.frame_seconds = request.dt;
            rt.game.tick();
            // `PushObject` is a write to physics: queue it for main's next physics step.
            pushes.extend(std::mem::take(&mut rt.game.gaps.pushes).into_iter().map(|(reference, origin, force)| PushOp { reference, origin, force }));
        }
    });
    rt.ticked = true;
    crate::aid::after_tick(&mut rt, request.aid_from);
    rt.talk_after(request.from);
    rt.talk_when_awake();
    rt.finish_answer();
    rt.snapshot_inventory();
    let marked = rt.newly_marked();
    let loading_menu = std::mem::take(&mut rt.game.ui.loading_menu);
    let answered_boxes = rt.game.take_answered_boxes();
    let events = std::mem::take(&mut rt.game.events);
    let skip = std::mem::take(&mut rt.skip);
    let late = std::mem::take(&mut rt.game.script_looks.disabled_after_fade);
    let culled = std::mem::take(&mut rt.game.script_looks.critical_changed);
    let move_fades = std::mem::take(&mut rt.game.script_looks.fades);
    let t = super::secs(rt.started);
    let gt = rt.game.time;
    let ms = since_ms(t0);
    let outcome = TickOutcome {
        generation: request.generation,
        step: request.step,
        events,
        skip,
        late,
        culled,
        move_fades,
        marked,
        answered_boxes,
        loading_menu,
        pushes,
        script_runner,
        aid_lines: request.aid_lines,
        console_turned: request.console_turned,
        ms,
        t,
        gt,
        ticked: true,
        feet: request.feet,
    };
    (rt, outcome)
}

/// The VM's ray caster over a [`QueryScene`] instead of `&mut PhysWorld`: the same three
/// cast kinds as [`super::with_ray_caster`], so a script cannot tell the difference.
fn with_scene_caster<R>(scene: &QueryScene, play: &PlayData, worldspace: u32, player_key: Option<Key>, f: impl FnOnce() -> R) -> R {
    let filter = Filter { exclude: player_key.into_iter().collect(), no_terrain: true, ..Default::default() };
    let caster = |a: [f32; 3], b: [f32; 3], kind: fnv_game::ray::CastKind| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let hit = match kind {
            fnv_game::ray::CastKind::Scene => scene.ray(a, d, len, &filter),
            fnv_game::ray::CastKind::World => scene.ray(a, d, len, &Filter { no_terrain: false, ..filter.clone() }),
            fnv_game::ray::CastKind::Terrain | fnv_game::ray::CastKind::LandTexture => {
                scene.ray_all(a, d, len, &Filter::default()).into_iter().find(|h| matches!(h.owner, Owner::Terrain { .. }))
            }
        };
        if kind == fnv_game::ray::CastKind::LandTexture {
            return hit.map(|h| {
                let texture = match h.owner {
                    Owner::Terrain { x, y } => land_texture_at(play, worldspace, x, y, h.point),
                    _ => None,
                };
                fnv_game::ray::Hit { distance: h.distance, point: h.point, form: texture, material: h.material }
            });
        }
        hit.map(|h| {
            let form = match h.owner {
                Owner::Ref { form_id, .. } | Owner::Actor { form_id, .. } => Some(form_id),
                Owner::Character { id } => Some(id),
                Owner::Terrain { .. } => None,
            };
            fnv_game::ray::Hit { distance: h.distance, point: h.point, form, material: h.material }
        })
    };
    fnv_game::ray::with_caster(&caster, f)
}

/// Log the ScriptRunner files a batch ran (main thread, with the tick's other lines).
pub(crate) fn log_runs(runs: &[(Moment, SrRun)]) {
    for (m, r) in runs {
        log_script_runner(vec![r.clone()], *m);
    }
}

impl ScriptState {
    /// Join a batch in flight and install its runtime, dropping its outcome: for exit and
    /// for anything that must not serialize a runtime that is on the worker.
    pub(crate) fn drain_pipeline(&mut self, sim: &mut SimState) {
        let Some(pipeline) = self.pipeline.as_mut() else { return };
        if let Some(done) = pipeline.join(sim) {
            self.rt = Some(done.rt);
        }
    }
}

/// The state digest of a finished batch's runtime, for `NVF_PLAY_TEST_SIM_DIGEST`.
pub fn outcome_digest(rt: &Runtime) -> u64 {
    crate::sim_thread::game_state_digest(&rt.game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim_thread::game_state_digest;
    use fnv_game::script_input::ScriptInput;
    use fnv_phys::{PhysParams, PhysWorld};
    use fnv_world::WorldIndex;
    use std::thread;

    fn assert_send<T: Send>() {}

    /// The worker owns a `Runtime` for the batch: `Game`, the trigger state and the
    /// trace-adjacent maps must all be `Send`.
    #[test]
    fn the_script_runtime_can_cross_to_the_worker() {
        assert_send::<Runtime>();
        assert_send::<Job>();
        assert_send::<QueryScene>();
    }

    fn play_data() -> PlayData {
        let lo: &'static fnv_esm::LoadOrder<'static> = Box::leak(Box::new(fnv_esm::LoadOrder::new(&[]).unwrap()));
        let schema: &'static fnv_esm::Schema = Box::leak(Box::new(fnv_esm::Schema::load_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/fnv")).unwrap()));
        let index: &'static WorldIndex = Box::leak(Box::new(WorldIndex::default()));
        PlayData { lo, schema, index, world: 0, interior: None, eye: [0.0; 3], heading_deg: 0.0, pitch_deg: 0.0, auto_walk: 0.0, start_at_cell_spot: false, packages: false }
    }

    fn empty_scene() -> QueryScene {
        PhysWorld::new(PhysParams::default()).query_scene()
    }

    fn request(step: u64, rt: &Runtime) -> TickRequest {
        TickRequest {
            generation: step + 1,
            step,
            ticks: 1,
            dt: 1.0 / 60.0,
            player_key: None,
            from: rt.game.events.len(),
            aid_from: rt.game.events.len(),
            worldspace: 0,
            script_runner: Vec::new(),
            feet: None,
            aid_lines: Vec::new(),
            console_turned: BTreeSet::new(),
        }
    }

    fn journal() -> Vec<ScriptInput> {
        (0..30u16)
            .map(|i| {
                let mut input = ScriptInput::default();
                if i % 3 == 0 {
                    input.held.insert(0x11 + i % 5);
                }
                if i % 7 == 0 {
                    input.taps.push(0x1E);
                }
                input
            })
            .collect()
    }

    /// The batch's handoff: the runtime leaves `ScriptState`, the played world moves with
    /// it, and both come back with the generation/step the frame named.
    #[test]
    fn the_pipeline_hands_the_runtime_to_the_worker_and_back() {
        let state = ScriptState::over_no_plugins();
        let mut rt = Some(state.rt.expect("a runtime"));
        let (forms, refs) = (rt.as_ref().unwrap().game.world.forms, rt.as_ref().unwrap().game.world.placed);
        let mut sim = SimState { forms, refs, world: fnv_sim::World::new(forms, refs, fnv_sim::SimConfig::default()) };
        let mut pipeline = Pipeline::new();
        let play = play_data();
        for step in 0..4 {
            let req = request(step, rt.as_ref().unwrap());
            pipeline.prepare(req, empty_scene(), play, 0.0);
            assert!(pipeline.submit(&mut rt, &mut sim), "step {step} was submitted");
            assert!(rt.is_none(), "the worker owns the runtime while the batch is in flight");
            let done = pipeline.join(&mut sim).expect("the batch joined");
            assert_eq!((done.outcome.generation, done.outcome.step), (step + 1, step));
            rt = Some(done.rt);
        }
        assert_eq!((pipeline.stats().submitted, pipeline.stats().joined), (4, 4));
        assert_eq!(pipeline.journal().len(), 4, "each submitted batch is in the step journal");
    }

    /// The same input journal, run serially and on a worker, must leave the same game
    /// state and the same event sequence. This is the script-side determinism gate of
    /// nvf-investigations 22 §5.3 (the physics half is `PhysWorld::state_digest`).
    #[test]
    fn the_same_journal_gives_the_same_digest_serially_and_on_a_worker() {        let journal = journal();
        let play = play_data();

        let mut state = ScriptState::over_no_plugins();
        let mut rt = state.rt.take().expect("a runtime");
        let mut scene = empty_scene();
        let mut serial_events = Vec::new();
        for (i, input) in journal.iter().enumerate() {
            rt.game.input = input.clone();
            rt.game.input.begin_tick();
            let req = request(i as u64, &rt);
            let (back, outcome) = run_tick(Job { rt, request: req, scene: std::mem::replace(&mut scene, empty_scene()), play });
            rt = back;
            serial_events.extend(outcome.events);
        }
        let serial = game_state_digest(&rt.game);

        let mut state = ScriptState::over_no_plugins();
        let rt = state.rt.take().expect("a runtime");
        let (worker, worker_events) = thread::spawn(move || {
            let play = play_data();
            let mut rt = rt;
            let mut scene = empty_scene();
            let mut events = Vec::new();
            for (i, input) in journal.iter().enumerate() {
                rt.game.input = input.clone();
                rt.game.input.begin_tick();
                let req = request(i as u64, &rt);
                let (back, outcome) = run_tick(Job { rt, request: req, scene: std::mem::replace(&mut scene, empty_scene()), play });
                rt = back;
                events.extend(outcome.events);
            }
            (game_state_digest(&rt.game), events)
        })
        .join()
        .expect("the worker");

        assert_eq!(serial, worker, "the worker's game state differs from the serial run");
        assert_eq!(serial_events, worker_events, "the worker's event order differs from the serial run");
    }

    #[test]
    fn a_batch_is_stamped_with_the_step_it_covers() {
        let req = TickRequest {
            generation: 9,
            step: 120,
            ticks: 1,
            dt: 1.0 / 60.0,
            player_key: None,
            from: 0,
            aid_from: 0,
            worldspace: 0,
            script_runner: Vec::new(),
            feet: None,
            aid_lines: Vec::new(),
            console_turned: BTreeSet::new(),
        };
        assert_eq!(req.step, 120);
        assert_eq!(req.generation, 9);
    }
}
