//! The simulation's command queue: what the mutating systems ask of `Game`.
//!
//! Stage B (`docs/design/sim-thread.md`) moves `Game` off the main thread, so a menu,
//! the console, an item use or a save cannot call into it in place. They push a
//! [`GameCommand`] instead, and the simulation applies the queue at a defined point of
//! the tick: [`TickPoint::BeforeTick`] commands (input-shaped ones: an item used, a
//! console line, a menu answer) run before `Game::tick` sees the world; [`TickPoint::AfterTick`]
//! commands (save, load, new game) run once the tick is complete. The order within a point
//! is the order the commands were pushed, which is the order the systems ran.
//!
//! Until the owner moves, the queue is drained by `script::run_scripts` on main, at the
//! same point the engine's own queues (`ScriptState::used`, `ScriptState::console`) were
//! drained. The commands this slice routes are `UseItem`, `ConsoleLine` and `MenuAnswer`;
//! the rest are declared for the systems slice 2 turns over (they are inert until a
//! system pushes one).
//!
//! The queue is a `Resource`, not a Bevy `Commands`: it must be observable and drainable
//! from a worker later, and Bevy's deferred command queue is not.

use bevy::prelude::Resource;

/// Where in the tick a command is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickPoint {
    /// Before `Game::tick`: the same point the engine's item and console queues used.
    BeforeTick,
    /// Once the tick's events and effects are applied: a save or a load reads a
    /// complete step.
    AfterTick,
}

/// One request of a mutating system.
#[derive(Clone, Debug, PartialEq)]
pub enum GameCommand {
    /// The player used up an inventory item (the menu already removed it). `limb` is the
    /// condition code the Pip-Boy's CND page chose, if any.
    UseItem { item: u32, limb: Option<u16> },
    /// A line to run as a script function call in the next tick (`crate::console`). The
    /// reply goes to `ScriptState::console_out`.
    ConsoleLine { line: String, selected: Option<u32>, active_quest: Option<u32> },
    /// The player answers the open script menu: `button` is the front box's button (0
    /// first), `None` is OK / Done.
    MenuAnswer { button: Option<i32>, how: String },
    /// Activate a reference as the player's E does (slice 2).
    Activate { target: u32 },
    /// Pick choice `index` of the conversation with the player (slice 2).
    DialogueChoice { index: usize },
    /// Save to `name` (slice 2; `crate::save::SaveRequest` carries the kind).
    Save { name: String },
    /// Load the save called `name` (slice 2; `crate::save::LoadRequest` carries a path).
    Load { name: String },
    /// Start a new game (slice 2).
    NewGame,
    /// A VATS screen action (slice 2).
    Vats(VatsCommand),
}

/// The VATS actions the input systems will queue (slice 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VatsCommand {
    Enter,
    Exit,
    Select { target: u32 },
    Fire,
    Cancel,
}

impl GameCommand {
    /// The point of the tick the simulation applies this command at.
    pub fn point(&self) -> TickPoint {
        match self {
            GameCommand::UseItem { .. }
            | GameCommand::ConsoleLine { .. }
            | GameCommand::MenuAnswer { .. }
            | GameCommand::Activate { .. }
            | GameCommand::DialogueChoice { .. }
            | GameCommand::Vats(_) => TickPoint::BeforeTick,
            GameCommand::Save { .. } | GameCommand::Load { .. } | GameCommand::NewGame => TickPoint::AfterTick,
        }
    }
}

/// A command with the order it was pushed in.
#[derive(Clone, Debug, PartialEq)]
struct Queued {
    seq: u64,
    command: GameCommand,
}

/// The queue itself. One producer set (the systems on main, today) and one consumer (the
/// tick), so no lock is needed; `push` is allocation-only on the frame's path.
#[derive(Resource, Default, Debug)]
pub struct GameCommands {
    queue: Vec<Queued>,
    next: u64,
}

impl GameCommands {
    pub fn push(&mut self, command: GameCommand) -> u64 {
        let seq = self.next;
        self.next += 1;
        self.queue.push(Queued { seq, command });
        seq
    }

    /// Push a console line for the next tick (`crate::console`).
    pub fn console_line(&mut self, line: String, selected: Option<u32>, active_quest: Option<u32>) -> u64 {
        self.push(GameCommand::ConsoleLine { line, selected, active_quest })
    }

    /// Push the use of an inventory item for the next tick.
    pub fn use_item(&mut self, item: u32, limb: Option<u16>) -> u64 {
        self.push(GameCommand::UseItem { item, limb })
    }

    /// Push the player's answer to the open script menu.
    pub fn answer(&mut self, button: Option<i32>, how: impl Into<String>) -> u64 {
        self.push(GameCommand::MenuAnswer { button, how: how.into() })
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// The commands of `point`, in push order, removing them from the queue. Commands of
    /// the other point stay put.
    pub fn take(&mut self, point: TickPoint) -> Vec<GameCommand> {
        let mut taken = Vec::new();
        let mut rest = Vec::with_capacity(self.queue.len());
        for q in self.queue.drain(..) {
            if q.command.point() == point {
                taken.push(q.command);
            } else {
                rest.push(q);
            }
        }
        self.queue = rest;
        taken
    }

    /// Every queued command in push order, for tests and a diagnostic dump.
    pub fn take_all(&mut self) -> Vec<GameCommand> {
        let mut all: Vec<Queued> = self.queue.drain(..).collect();
        all.sort_by_key(|q| q.seq);
        all.into_iter().map(|q| q.command).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_keep_push_order_within_a_point() {
        let mut q = GameCommands::default();
        q.use_item(0x10, None);
        q.answer(Some(1), "key");
        q.console_line("TGM".into(), None, None);
        assert_eq!(q.len(), 3);
        assert_eq!(
            q.take(TickPoint::BeforeTick),
            vec![
                GameCommand::UseItem { item: 0x10, limb: None },
                GameCommand::MenuAnswer { button: Some(1), how: "key".into() },
                GameCommand::ConsoleLine { line: "TGM".into(), selected: None, active_quest: None },
            ]
        );
        assert!(q.is_empty());
    }

    #[test]
    fn a_save_waits_for_the_end_of_the_tick_and_the_rest_does_not() {
        let mut q = GameCommands::default();
        q.push(GameCommand::Save { name: "quicksave".into() });
        q.use_item(0x10, Some(25));
        assert_eq!(q.take(TickPoint::BeforeTick), vec![GameCommand::UseItem { item: 0x10, limb: Some(25) }]);
        assert_eq!(q.take(TickPoint::BeforeTick), Vec::new());
        assert_eq!(q.take(TickPoint::AfterTick), vec![GameCommand::Save { name: "quicksave".into() }]);
        assert!(q.is_empty());
    }

    #[test]
    fn the_point_of_each_variant_is_the_documented_one() {
        assert_eq!(GameCommand::Activate { target: 1 }.point(), TickPoint::BeforeTick);
        assert_eq!(GameCommand::DialogueChoice { index: 0 }.point(), TickPoint::BeforeTick);
        assert_eq!(GameCommand::Vats(VatsCommand::Enter).point(), TickPoint::BeforeTick);
        assert_eq!(GameCommand::Load { name: "a".into() }.point(), TickPoint::AfterTick);
        assert_eq!(GameCommand::NewGame.point(), TickPoint::AfterTick);
    }
}
