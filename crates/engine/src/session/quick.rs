//! Maps by places of the track. A railway is looked up point by point at every order, so
//! their hash is a quick one: the places are the game's own, and nobody chooses them to
//! collide. Nothing goes over these maps in their order.

use std::hash::{BuildHasherDefault, Hasher};

pub(super) type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Quick>>;
pub(super) type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<Quick>>;

/// Odd, and its bits have no order: 2^64 over the golden ratio.
const MIX: u64 = 0x9e37_79b9_7f4a_7c15;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        // The map takes the lowest bits and the highest, and a product mixes only upward.
        let mixed = (self.0 ^ (self.0 >> 32)).wrapping_mul(MIX);
        mixed ^ (mixed >> 29)
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(23) ^ word).wrapping_mul(MIX);
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::BuildHasher;

    /// Points of a map's grid, whose floats end in zeros, spread over the bits that a map
    /// takes: those of a table of 65,536 places and the seven that tell entries apart.
    #[test]
    fn places_spread() {
        let build = BuildHasherDefault::<Quick>::default();
        let mut low = HashSet::default();
        let mut high = HashSet::default();
        for x in 0..128 {
            for z in 0..128 {
                let key = [x, z].map(|at| (f64::from(at) * 92.0).to_bits());
                let hash = build.hash_one(key);
                low.insert(hash & 0xffff);
                high.insert(hash >> 57);
            }
        }
        // As many as chance would leave: 65,536 × (1 − e^(−1/4)) is 14,497.
        assert!(low.len() > 13_000, "{}", low.len());
        assert_eq!(high.len(), 128);
    }
}
