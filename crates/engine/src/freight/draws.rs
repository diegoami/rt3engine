//! What a new game's towns are drawn from (`docs/evidence/new-game-openings-v1.md`, #616).
//!
//! The original sets its generator to a number from 100 to 5,000 as a map opens, and draws the
//! sizes of all towns from it, then their buildings. A game with an [`OpeningDraws`] does so
//! too; one without draws from the engine's own generator, as every game did before.

use crate::rng::SplitMix64;

/// The version of the rules a new game's towns are drawn by. Since the second the ground under a
/// building is looked at part by part in the original's order, which lets a port stand where one
/// part of its land would be in the water.
pub const OPENING_VERSION: u32 = 2;
/// The numbers an opening is drawn from, both ends included (`0x004380c1`).
pub const OPENING_NUMBERS: (u32, u32) = (100, 5_000);

/// A stream of its own, so that the number says nothing of the seed's other draws.
const NUMBER_STREAM: u64 = 0x6f70_656e_696e_6731;

/// What the towns of a new game are drawn from, and by which rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpeningDraws {
    pub version: u32,
    pub number: u32,
}

impl OpeningDraws {
    /// By a named number, or by the one the game's seed gives. `None` for a version or a
    /// number there is none of.
    pub fn of(version: u32, number: Option<u32>, seed: u64) -> Option<OpeningDraws> {
        let (least, most) = OPENING_NUMBERS;
        let number = number.unwrap_or_else(|| {
            let drawn = SplitMix64::new(seed ^ NUMBER_STREAM).between(least as i32, most as i32);
            drawn as u32
        });
        let known = (1..=OPENING_VERSION).contains(&version) && (least..=most).contains(&number);
        known.then_some(OpeningDraws { version, number })
    }
}

/// Whole numbers drawn one after the other.
pub(super) trait Draws {
    /// One from `low` to `high`, both included.
    fn between(&mut self, low: i32, high: i32) -> i32;
}

impl Draws for SplitMix64 {
    fn between(&mut self, low: i32, high: i32) -> i32 {
        SplitMix64::between(self, low, high)
    }
}

impl Draws for Original {
    fn between(&mut self, low: i32, high: i32) -> i32 {
        Original::between(self, low, high)
    }
}

/// The original's own generator (`0x00518be0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Original {
    pub state: u32,
}

impl Original {
    /// A whole number from `low` to `high`, both included. Two equal ends draw nothing.
    pub fn between(&mut self, low: i32, high: i32) -> i32 {
        if high <= low {
            return low;
        }
        let upper = i32::from((self.state >> 16) as i16) as u32;
        let next = self.state.wrapping_mul(0x41c6_4e6d);
        self.state = next.wrapping_add(upper).wrapping_add(0x3039);
        low + (self.state & 0x7fff_ffff) as i32 % (high - low + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_gives_one_number_and_a_named_one_stands() {
        let of = |number, seed| OpeningDraws::of(1, number, seed);
        assert_eq!(of(None, 7), of(None, 7));
        assert_eq!(of(Some(314), 7).unwrap().number, 314);
        assert_eq!(of(Some(99), 7), None);
        assert_eq!(of(Some(5_001), 7), None);
        assert_eq!(OpeningDraws::of(OPENING_VERSION + 1, None, 7), None);
        let all: std::collections::BTreeSet<u32> = (0..2_000)
            .map(|seed| of(None, seed).unwrap().number)
            .collect();
        assert!(all.iter().all(|number| (100..=5_000).contains(number)));
        // 2,000 of 4,901 with repeats leave some 1,640.
        assert!(all.len() > 1_500, "{}", all.len());
    }

    #[test]
    fn the_original_generator_steps_as_read() {
        let mut original = Original { state: 0xffff_0001 };
        // The upper half counts with its sign: 0xffff is -1.
        original.between(0, 9);
        assert_eq!(
            original.state,
            0xffff_0001u32
                .wrapping_mul(0x41c6_4e6d)
                .wrapping_add(0x3038)
        );
        let before = original.clone();
        assert_eq!(original.between(5, 5), 5);
        assert_eq!(original, before);
    }
}
