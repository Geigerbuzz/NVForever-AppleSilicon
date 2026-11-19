//! The simulation thread's shared pieces: the input journal, the generation-stamped
//! snapshot, the `(step, seq)` event order and the pose commit sorted by owner
//! (nvf-investigations 22 §5.2, 19 §4.4).
//!
//! The rule the types here enforce is the one the reports state: the worker's world is
//! authoritative, main samples input once per fixed step and never mutates the world, and
//! what main reads is an immutable snapshot whose generation it can name. A snapshot that
//! is older than the one main already took is dropped, never applied backwards.
//!
//! Stage A (`script`'s pipeline, `NVF_SIM_THREAD=1`) uses the journal and the event order
//! for `Game::tick`; stage B uses [`PoseCommit`] and [`SnapshotBuffer`] for the whole
//! simulation. The buffer is an atomic triple buffer: no mutex on the handoff, one
//! producer (the worker) and one consumer (main).

use std::cell::UnsafeCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// A fixed step's index: the position of one gameplay tick in the simulation's step
/// sequence, from the first tick the run ever made.
pub type Step = u64;

/// A snapshot's generation: one per completed step batch, strictly increasing.
pub type Generation = u64;

/// One entry of the input journal: what the step(s) of one rendered frame saw.
#[derive(Clone, Debug, PartialEq)]
pub struct JournalEntry<I> {
    /// The first fixed step this input applies to.
    pub step: Step,
    /// Steps in the entry (a 60 Hz tick on a slow rendered frame may owe two).
    pub ticks: u32,
    pub input: I,
}

impl<I> JournalEntry<I> {
    pub fn new(step: Step, ticks: u32, input: I) -> JournalEntry<I> {
        JournalEntry { step, ticks, input }
    }

    /// The steps this entry covers, in order.
    pub fn steps(&self) -> impl Iterator<Item = Step> + '_ {
        self.step..self.step + u64::from(self.ticks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalError {
    /// A step that is not after the last recorded one.
    OutOfOrder { last: Option<Step>, step: Step },
    /// The journal is full (the replay window is bounded so a long run cannot grow it).
    Full { capacity: usize },
}

impl std::fmt::Display for JournalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JournalError::OutOfOrder { last, step } => write!(f, "input step {step} is not after {last:?}"),
            JournalError::Full { capacity } => write!(f, "the input journal holds {capacity} entries"),
        }
    }
}

impl std::error::Error for JournalError {}

/// The input of every fixed step, in step order: recorded on main as the world goes on,
/// replayed by a parity run. The same journal must produce the same state digest
/// ([`game_state_digest`], [`world_state_digest`]).
#[derive(Debug, Clone)]
pub struct InputJournal<I> {
    entries: Vec<JournalEntry<I>>,
    next: Option<Step>,
    capacity: usize,
}

impl<I> InputJournal<I> {
    pub fn new(capacity: usize) -> InputJournal<I> {
        InputJournal { entries: Vec::new(), next: None, capacity: capacity.max(1) }
    }

    /// Record one rendered frame's input for the next `ticks` steps. Steps must strictly
    /// increase and not overlap.
    pub fn record(&mut self, step: Step, ticks: u32, input: I) -> Result<(), JournalError> {
        let last = self.entries.last().map(|e| e.step + u64::from(e.ticks));
        if last.is_some_and(|end| step < end) || self.next.is_some_and(|n| step < n) {
            return Err(JournalError::OutOfOrder { last, step });
        }
        if self.entries.len() >= self.capacity {
            return Err(JournalError::Full { capacity: self.capacity });
        }
        self.next = Some(step + u64::from(ticks.max(1)));
        self.entries.push(JournalEntry::new(step, ticks, input));
        Ok(())
    }

    pub fn entries(&self) -> &[JournalEntry<I>] {
        &self.entries
    }

    pub fn iter(&self) -> impl Iterator<Item = &JournalEntry<I>> {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.next = None;
    }

    /// The first step the journal has not covered yet.
    pub fn next_step(&self) -> Option<Step> {
        self.next
    }
}

impl<I: Clone> InputJournal<I> {
    /// The entries as a run that starts again from the same world consumes them.
    pub fn replay(&self) -> std::vec::IntoIter<JournalEntry<I>> {
        self.entries.clone().into_iter()
    }
}

/// Where an event happened: the fixed step and the event's sequence within it. Draining by
/// this order keeps a step's events from overtaking an earlier step's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventStamp {
    pub step: Step,
    pub seq: u32,
}

/// An event with its place in the simulation's order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderedEvent<E> {
    pub stamp: EventStamp,
    pub event: E,
}

/// Events produced by one or more steps, stamped on push and drained in `(step, seq)`
/// order. The stamp is assigned by the producer; a consumer never has to guess an order.
#[derive(Debug, Default)]
pub struct EventQueue<E> {
    entries: Vec<OrderedEvent<E>>,
    /// The next sequence of each step events are currently queued for.
    next: std::collections::BTreeMap<Step, u32>,
}

impl<E> EventQueue<E> {
    pub fn new() -> EventQueue<E> {
        EventQueue { entries: Vec::new(), next: std::collections::BTreeMap::new() }
    }

    /// Stamp and queue an event at the next sequence of `step`.
    pub fn push(&mut self, step: Step, event: E) -> EventStamp {
        let seq = self.next.entry(step).or_insert(0);
        let stamp = EventStamp { step, seq: *seq };
        *seq = seq.wrapping_add(1);
        self.entries.push(OrderedEvent { stamp, event });
        stamp
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Take every event in `(step, seq)` order, whatever order they were pushed in.
    pub fn drain(&mut self) -> std::vec::IntoIter<OrderedEvent<E>> {
        self.next.clear();
        let mut entries = std::mem::take(&mut self.entries);
        entries.sort_by_key(|e| e.stamp);
        entries.into_iter()
    }

    /// Take the events of the oldest step only (a consumer that applies one step at a
    /// time).
    pub fn drain_step(&mut self) -> Option<(Step, Vec<E>)> {
        let first = self.entries.iter().map(|e| e.stamp.step).min()?;
        self.next.remove(&first);
        let mut taken = Vec::new();
        let mut rest = Vec::new();
        for e in self.entries.drain(..) {
            if e.stamp.step == first {
                taken.push(e.event);
            } else {
                rest.push(e);
            }
        }
        self.entries = rest;
        Some((first, taken))
    }
}

/// An immutable result of one completed batch: `generation` names the run that produced
/// it, `step` is the first step it covers, `alpha` the clock's fraction into the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot<T> {
    pub generation: Generation,
    pub step: Step,
    pub alpha: f32,
    pub value: T,
}

/// A triple buffer of snapshots: the worker publishes, main takes the newest.
///
/// One producer and one consumer, no lock: the producer writes the `back` slot and swaps
/// it for `middle`; the consumer swaps `front` for a fresh `middle`. A published snapshot
/// that the consumer never took is simply overwritten, which is what a renderer wants
/// (stale frames are dropped, never replayed). `take` moves the value out, so no reference
/// to a slot outlives the call.
pub struct SnapshotBuffer<T> {
    slots: [UnsafeCell<Option<Snapshot<T>>>; 3],
    state: AtomicUsize,
}

// Safety: the protocol gives each slot to exactly one side at a time (see `publish` and
// `take`), and `take` moves the value out before the slot is reused. `T: Send` is what a
// snapshot needs to cross the thread; no `&T` is shared.
unsafe impl<T: Send> Sync for SnapshotBuffer<T> {}
unsafe impl<T: Send> Send for SnapshotBuffer<T> {}

const FRONT_SHIFT: usize = 0;
const MIDDLE_SHIFT: usize = 2;
const BACK_SHIFT: usize = 4;
const FRESH: usize = 1 << 6;
const SLOT_MASK: usize = 0b11;

impl<T> SnapshotBuffer<T> {
    pub fn new() -> SnapshotBuffer<T> {
        SnapshotBuffer {
            slots: [UnsafeCell::new(None), UnsafeCell::new(None), UnsafeCell::new(None)],
            state: AtomicUsize::new((0 << FRONT_SHIFT) | (1 << MIDDLE_SHIFT) | (2 << BACK_SHIFT)),
        }
    }

    fn parts(state: usize) -> (usize, usize, usize, bool) {
        ((state >> FRONT_SHIFT) & SLOT_MASK, (state >> MIDDLE_SHIFT) & SLOT_MASK, (state >> BACK_SHIFT) & SLOT_MASK, state & FRESH != 0)
    }

    fn pack(front: usize, middle: usize, back: usize, fresh: bool) -> usize {
        (front << FRONT_SHIFT) | (middle << MIDDLE_SHIFT) | (back << BACK_SHIFT) | if fresh { FRESH } else { 0 }
    }

    /// Publish a completed snapshot (the worker only).
    pub fn publish(&self, mut snapshot: Snapshot<T>) {
        loop {
            let state = self.state.load(Ordering::Acquire);
            let (read, middle, write, _) = Self::parts(state);
            debug_assert!(read != write && write != middle && read != middle);
            // Safety: `write` is the producer's alone in every packed state; the consumer
            // only ever reads `read`, which is a different slot.
            unsafe {
                *self.slots[write].get() = Some(snapshot);
            }
            // The just-written slot is the new middle; the old middle is the next write
            // slot. The consumer's `read` does not change.
            let next = Self::pack(read, write, middle, true);
            match self.state.compare_exchange(state, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return,
                // The consumer took a snapshot between the load and the CAS: its new
                // `read` is the old middle, and our `write` is still not `read`. Write
                // again under the new state.
                Err(_) => {
                    // Recover the value we moved out (it is still in `write`; `take` it
                    // back so the retry can publish it).
                    snapshot = unsafe { (*self.slots[write].get()).take() }.expect("the producer's own slot");
                }
            }
        }
    }

    /// Take the newest published snapshot (main only), or `None` if nothing is fresh.
    pub fn take(&self) -> Option<Snapshot<T>> {
        loop {
            let state = self.state.load(Ordering::Acquire);
            let (read, middle, write, fresh) = Self::parts(state);
            if !fresh {
                return None;
            }
            let next = Self::pack(middle, read, write, false);
            if self.state.compare_exchange_weak(state, next, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                // Safety: this slot is now the consumer's `read`; the producer's write
                // slot is `write`, a different one.
                return unsafe { (*self.slots[middle].get()).take() };
            }
        }
    }
}

impl<T> Default for SnapshotBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// The owner of a committed pose, in the order the reports require: terrain by grid
/// square, references by FormID, characters by id, actors by FormID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PoseOwner {
    Terrain { x: i32, y: i32 },
    Ref(u32),
    Character(u32),
    Actor(u32),
}

/// One changed pose of a commit: game-space position and Euler angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseEntry {
    pub owner: PoseOwner,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

impl PoseEntry {
    fn hash_bits(&self, h: &mut impl Hasher) {
        self.owner.hash(h);
        for v in self.pos.iter().chain(self.rot.iter()) {
            v.to_bits().hash(h);
        }
    }
}

/// The changed poses of one generation, sorted by [`PoseOwner`]: what main writes to the
/// ECS transforms. A commit is immutable and stamped like a [`Snapshot`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoseCommit {
    pub generation: Generation,
    pub step: Step,
    pub entries: Vec<PoseEntry>,
}

impl PoseCommit {
    /// A commit of `world`'s references that stand somewhere other than their placement,
    /// in FormID order, then sorted by owner. (`World::changed` already walks FormIDs.)
    pub fn collect(world: &fnv_sim::World<'_>, generation: Generation, step: Step) -> PoseCommit {
        let mut entries: Vec<PoseEntry> = world
            .changed()
            .filter_map(|(id, s)| {
                let placed = world.placed.get(id)?;
                (placed.pos != s.pos || placed.rot != s.rot).then_some((id, s))
            })
            .map(|(id, s)| PoseEntry { owner: PoseOwner::Ref(id.0), pos: s.pos, rot: s.rot })
            .collect();
        entries.sort_by_key(|e| e.owner);
        PoseCommit { generation, step, entries }
    }

    /// Whether `other` has the same poses (a commit with no changes is skipped on main).
    pub fn same_poses(&self, other: &PoseCommit) -> bool {
        self.entries == other.entries
    }

    /// A digest of the commit's owner and pose bits, for determinism checks.
    pub fn digest(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.generation.hash(&mut h);
        self.step.hash(&mut h);
        self.entries.len().hash(&mut h);
        for e in &self.entries {
            e.hash_bits(&mut h);
        }
        h.finish()
    }
}

/// What main may read of the simulation thread's last completed batch: its generation,
/// the step it covers and the changed poses in owner order. The NIF mirror, HUD, combat
/// and tiles are to read this instead of the worker's world (stage B); until they do, the
/// game's readers still see `SimState` on main, and this resource is the staged commit.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct SimView {
    pub generation: Generation,
    pub step: Step,
    pub poses: PoseCommit,
    pub stats: PipelineStats,
    /// Whether the last batch carried any changed pose (a commit with none is skipped).
    pub has_poses: bool,
}

impl SimView {
    /// Publish a completed batch's ordered poses.
    pub fn publish(&mut self, generation: Generation, step: Step, poses: PoseCommit, stats: PipelineStats) {
        self.generation = generation;
        self.step = step;
        self.has_poses = !poses.entries.is_empty();
        self.poses = poses;
        self.stats = stats;
    }
}

/// How one worker is doing, for the log and the profile. One line a second is enough;
/// `last_wait_ms` is the main thread's block on the join, `last_work_ms` the worker's own
/// step time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PipelineStats {
    pub submitted: u64,
    pub joined: u64,
    pub late_joins: u64,
    pub misses: u64,
    pub dropped_snapshots: u64,
    pub last_work_ms: f64,
    pub last_wait_ms: f64,
    pub last_inflight_ms: f64,
    pub last_scene_ms: f64,
    pub max_work_ms: f64,
    pub max_wait_ms: f64,
    pub max_inflight_ms: f64,
    pub max_scene_ms: f64,
    pub journal_entries: usize,
    pub events: u64,
    pub last_generation: Generation,
}

impl PipelineStats {
    pub fn record_work(&mut self, ms: f64) {
        self.last_work_ms = ms;
        self.max_work_ms = self.max_work_ms.max(ms);
    }

    pub fn record_scene(&mut self, ms: f64) {
        self.last_scene_ms = ms;
        self.max_scene_ms = self.max_scene_ms.max(ms);
    }

    pub fn record_inflight(&mut self, ms: f64) {
        self.last_inflight_ms = ms;
        self.max_inflight_ms = self.max_inflight_ms.max(ms);
    }

    pub fn record_wait(&mut self, ms: f64) {
        self.last_wait_ms = ms;
        self.max_wait_ms = self.max_wait_ms.max(ms);
        if ms > 0.05 {
            self.late_joins += 1;
            self.misses += 1;
        }
    }
}

/// The wall clock a join takes, in milliseconds.
pub fn since_ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// A digest of the game's whole state: quests, instances, refs, RNG, effects, player
/// state, menus. Uses the save's own snapshot, so it covers every field the save covers
/// (nvf-investigations 22 §5.3's state equality gate). Expensive; for parity runs only.
pub fn game_state_digest(game: &fnv_game::Game<'_>) -> u64 {
    let bytes = serde_json::to_vec(&game.snapshot()).unwrap_or_default();
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// A digest of the simulation's world (references, globals, clock, RNG word position),
/// through its save snapshot. Expensive; for parity runs only.
pub fn world_state_digest(world: &fnv_sim::World<'_>) -> u64 {
    let bytes = serde_json::to_vec(&world.snapshot()).unwrap_or_default();
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// A digest of every body's pose and velocity, in handle order: the bone/physics half of
/// the parity gate (`fnv_phys::PhysWorld::state_digest`).
pub fn phys_state_digest(world: &fnv_phys::PhysWorld) -> u64 {
    world.state_digest()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::AtomicBool};
    use std::thread;

    #[test]
    fn the_journal_keeps_step_order_and_replays_exactly() {
        let mut j = InputJournal::new(4);
        assert!(j.record(0, 1, "a").is_ok());
        assert!(j.record(1, 1, "b").is_ok());
        assert!(j.record(2, 2, "c").is_ok());
        assert_eq!(j.next_step(), Some(4));
        assert_eq!(j.replay().map(|e| (e.step, e.ticks, e.input)).collect::<Vec<_>>(), vec![(0, 1, "a"), (1, 1, "b"), (2, 2, "c")]);
        // A step already covered cannot be recorded again, nor one in the middle.
        assert!(matches!(j.record(1, 1, "x"), Err(JournalError::OutOfOrder { .. })));
        assert!(matches!(j.record(3, 1, "x"), Err(JournalError::OutOfOrder { .. })));
        // The capacity bounds the window (the oldest entries are kept; a real run can
        // trim them, the replay test uses a window that covers its run).
        assert!(j.record(4, 1, "d").is_ok());
        assert!(matches!(j.record(5, 1, "e"), Err(JournalError::Full { capacity: 4 })));
    }

    #[test]
    fn a_journal_replays_as_the_same_sequence_for_both_runs() {
        let mut a = InputJournal::new(64);
        let mut b = InputJournal::new(64);
        for step in 0..20u64 {
            a.record(step, 1, step * 3).unwrap();
            b.record(step, 1, step * 3).unwrap();
        }
        assert_eq!(a.replay().map(|e| e.input).collect::<Vec<_>>(), b.replay().map(|e| e.input).collect::<Vec<_>>());
    }

    #[test]
    fn events_drain_in_step_then_sequence_order() {
        let mut q = EventQueue::new();
        // Push in a deliberately mixed order: seq is assigned per step by push order, and
        // a later step's event waits for an earlier step's.
        q.push(2, "c");
        q.push(1, "a");
        q.push(1, "b");
        q.push(0, "z");
        let drained: Vec<_> = q.drain().map(|e| (e.stamp.step, e.stamp.seq, e.event)).collect();
        assert_eq!(drained, vec![(0, 0, "z"), (1, 0, "a"), (1, 1, "b"), (2, 0, "c")]);
        assert!(q.drain().next().is_none());
    }

    #[test]
    fn one_steps_events_drain_together() {
        let mut q = EventQueue::new();
        q.push(5, 1);
        q.push(5, 2);
        q.push(6, 3);
        assert_eq!(q.drain_step(), Some((5, vec![1, 2])));
        assert_eq!(q.drain_step(), Some((6, vec![3])));
        assert_eq!(q.drain_step(), None);
    }

    #[test]
    fn a_snapshot_buffer_takes_the_newest_and_drops_stale_ones() {
        let b: SnapshotBuffer<u32> = SnapshotBuffer::new();
        assert!(b.take().is_none());
        b.publish(Snapshot { generation: 1, step: 1, alpha: 0.0, value: 10 });
        b.publish(Snapshot { generation: 2, step: 2, alpha: 0.0, value: 20 });
        let s = b.take().unwrap();
        assert_eq!((s.generation, s.value), (2, 20));
        assert!(b.take().is_none());
        b.publish(Snapshot { generation: 3, step: 3, alpha: 0.0, value: 30 });
        assert_eq!(b.take().unwrap().generation, 3);
    }

    #[test]
    fn a_worker_and_main_exchange_snapshots_without_stale_ones_coming_back() {
        let b = Arc::new(SnapshotBuffer::<u64>::new());
        let done = Arc::new(AtomicBool::new(false));
        let worker = {
            let b = b.clone();
            let done = done.clone();
            thread::spawn(move || {
                for generation in 1..=10_000u64 {
                    b.publish(Snapshot { generation, step: generation, alpha: 0.0, value: generation * 2 });
                }
                done.store(true, Ordering::Release);
            })
        };
        let mut last = 0;
        loop {
            if let Some(s) = b.take() {
                assert!(s.generation >= last, "generation went backwards: {} after {last}", s.generation);
                assert_eq!(s.value, s.generation * 2);
                last = s.generation;
            }
            if done.load(Ordering::Acquire) && last == 10_000 {
                break;
            }
            thread::yield_now();
        }
        worker.join().unwrap();
    }

    #[test]
    fn a_pose_commit_sorts_by_owner() {
        let mut c = PoseCommit {
            generation: 7,
            step: 42,
            entries: vec![
                PoseEntry { owner: PoseOwner::Actor(3), pos: [0.0; 3], rot: [0.0; 3] },
                PoseEntry { owner: PoseOwner::Ref(9), pos: [1.0, 2.0, 3.0], rot: [0.0; 3] },
                PoseEntry { owner: PoseOwner::Terrain { x: -1, y: 2 }, pos: [0.0; 3], rot: [0.0; 3] },
                PoseEntry { owner: PoseOwner::Character(1), pos: [0.0; 3], rot: [0.0; 3] },
                PoseEntry { owner: PoseOwner::Ref(2), pos: [0.0; 3], rot: [0.0; 3] },
            ],
        };
        c.entries.sort_by_key(|e| e.owner);
        let owners: Vec<_> = c.entries.iter().map(|e| e.owner).collect();
        assert_eq!(owners, vec![PoseOwner::Terrain { x: -1, y: 2 }, PoseOwner::Ref(2), PoseOwner::Ref(9), PoseOwner::Character(1), PoseOwner::Actor(3)]);
        let digest = c.digest();
        assert_eq!(digest, c.clone().digest(), "the digest is stable");
    }
}
