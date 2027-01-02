//! The engine's one random generator, SplitMix64: integer steps from a seed, so
//! every platform draws the same numbers. The economy's noise and the freight
//! model's draws each run their own stream.

use std::cell::Cell;

thread_local! {
    /// Nothing but in [`with_other_dice`].
    static OTHER: Cell<u64> = const { Cell::new(0) };
}

/// Does something as if every number that is drawn on this thread from now on fell otherwise. For a
/// check alone that what somebody is told does not depend on dice that have not fallen: a game
/// that goes on with it is no game that anybody can play again. Nothing but 0 is as ever. No game
/// ever goes by it: `crates/rt3ctl/tests/fair_play.rs` holds that nothing but a check calls it.
#[doc(hidden)]
pub fn with_other_dice<R>(other: u64, work: impl FnOnce() -> R) -> R {
    struct Back(u64);
    impl Drop for Back {
        fn drop(&mut self) {
            OTHER.set(self.0);
        }
    }
    let _back = Back(OTHER.replace(other));
    work()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SplitMix64 {
    pub(crate) state: u64,
}

impl SplitMix64 {
    pub(crate) fn new(seed: u64) -> SplitMix64 {
        SplitMix64 { state: seed }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31) ^ OTHER.get()
    }

    /// Uniform in `[0, 1)`.
    pub(crate) fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A whole number from `low` to `high`, both included.
    pub(crate) fn between(&mut self, low: i32, high: i32) -> i32 {
        let span = (i64::from(high) - i64::from(low) + 1).max(1) as u64;
        (i64::from(low) + (self.next_u64() % span) as i64) as i32
    }
}
