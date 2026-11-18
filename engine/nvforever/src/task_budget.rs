//! Bevy's task pools on the baseline Apple Silicon the game targets: 10 cores (M4 base:
//! 4 performance + 6 efficiency; the measurement machine is a 10-core M2 Pro, 6P + 4E).
//! Chips above the base are 12+, and the 8-core M1 mini is the graceful-degradation case.
//!
//! The game's dedicated threads are:
//! - 1 main thread (ECS, presentation, script effects),
//! - 1 render thread,
//! - 1 simulation worker (`nvf-sim-script`, a dedicated OS thread because it owns `Game`
//!   for a whole frame, and raised to `QOS_CLASS_USER_INTERACTIVE` on macOS so it stays on
//!   a performance core; see `nvf_play::script::pipeline`),
//! - Bevy's default pools: io 1, async 2 on 10+ cores (1 on 8 or fewer), and compute
//!   `(cores - 3).clamp(4, 8)` — 7 on 10, 5 on 8. The old cap of 6 was sized for this
//!   machine's earlier layout and is gone.
//!
//! Bevy's `max_total_threads` stays at its default, so io and async do not take the
//! compute ceiling away. The compute pool's work is chunked and thresholded; macOS also
//! places pool tasks on efficiency cores, so the count is a ceiling, not a promise of P
//! cores. `NVF_COMPUTE_THREADS` (clamped 2..=8) and `NVF_PLAY_TEST_ASYNC_THREADS` override
//! the two sizes for an A/B.

/// The number of threads Bevy's three default pools may have, and their split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub io: usize,
    pub async_compute: usize,
    /// The compute pool's ceiling; Bevy gives it what io and async leave of the pool.
    pub compute: usize,
    /// io + async + compute.
    pub total: usize,
}

/// The budget for `cores` logical processors (`std::thread::available_parallelism`).
///
/// - io: 1, always (the game's file reads have their own pool, `nvf_assets::read_pool`);
/// - async: 2 on 10 cores or more, 1 below;
/// - compute: `cores - 3`, clamped to 4..=8 — the three dedicated threads are main,
///   render and the simulation worker.
pub fn budget(cores: usize) -> Budget {
    let cores = cores.max(1);
    let io = 1;
    let async_compute = if cores >= 10 { 2 } else { 1 };
    let compute = cores.saturating_sub(3).clamp(4, 8);
    Budget { io, async_compute, compute, total: io + async_compute + compute }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_cores_is_the_baseline_seven_for_compute() {
        assert_eq!(budget(10), Budget { io: 1, async_compute: 2, compute: 7, total: 10 });
    }

    #[test]
    fn eight_cores_degrades_to_five_without_panicking() {
        assert_eq!(budget(8), Budget { io: 1, async_compute: 1, compute: 5, total: 7 });
        assert!(budget(8).compute >= 4);
    }

    #[test]
    fn the_ceiling_is_four_on_small_machines_and_eight_on_big_ones() {
        assert_eq!(budget(1).compute, 4);
        assert_eq!(budget(4).compute, 4);
        assert_eq!(budget(6).compute, 4);
        assert_eq!(budget(12).compute, 8);
        assert_eq!(budget(64).compute, 8);
        assert_eq!(budget(12).async_compute, 2);
        assert_eq!(budget(9).async_compute, 1);
        assert_eq!(budget(8).async_compute, 1);
        assert_eq!(budget(8).io, 1);
    }
}
