//! What a map keeps for each quarter of a terrain cell (`docs/evidence/new-game-openings-v1.md`,
//! #616): its streets, between the tags `0x2ee4` and `0x2ee5`, and the ground taken by what
//! stands on it, between `0x2ef4` and `0x2ef5`. Each is one bit a quarter, row after row from
//! the south, the lowest bit of a byte first. No building of a new game stands on either.

use crate::terrain::HeightGrid;

const STREETS: [u32; 2] = [0x2ee4, 0x2ee5];
const TAKEN: [u32; 2] = [0x2ef4, 0x2ef5];
/// Quarters along one side of a terrain cell.
pub const QUARTERS: usize = 4;

/// One bit for each quarter of the terrain cells of a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quarters {
    /// Quarters across and down.
    pub cols: usize,
    pub rows: usize,
    bits: Vec<u8>,
}

impl Quarters {
    /// A map of `cols` by `rows` quarters with none set.
    pub fn none(cols: usize, rows: usize) -> Quarters {
        let bits = vec![0; (cols * rows).div_ceil(8)];
        Quarters { cols, rows, bits }
    }

    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let (x, z) = (usize::try_from(x).ok()?, usize::try_from(z).ok()?);
        (x < self.cols && z < self.rows).then(|| z * self.cols + x)
    }

    /// Whether a quarter is set; none is off the map.
    pub fn at(&self, x: i32, z: i32) -> bool {
        let bit = self.index(x, z);
        bit.is_some_and(|at| self.bits[at / 8] >> (at % 8) & 1 == 1)
    }

    /// Sets a quarter, where it is on the map.
    pub fn set(&mut self, x: i32, z: i32) {
        if let Some(at) = self.index(x, z) {
            self.bits[at / 8] |= 1 << (at % 8);
        }
    }
}

/// The streets of a map or a save, as [`read`] finds them.
pub fn streets(bytes: &[u8], grid: &HeightGrid) -> Option<Quarters> {
    read(bytes, grid, STREETS)
}

/// The ground taken on a map or a save, as [`read`] finds it.
pub fn taken(bytes: &[u8], grid: &HeightGrid) -> Option<Quarters> {
    read(bytes, grid, TAKEN)
}

/// Reads the bits between two tags. `grid` is its stored heights, which are one more
/// each way than its terrain cells. `None` where no block of that length stands between
/// the two tags.
fn read(bytes: &[u8], grid: &HeightGrid, [before, after]: [u32; 2]) -> Option<Quarters> {
    let cols = grid.cols.checked_sub(1)? * QUARTERS;
    let rows = grid.rows.checked_sub(1)? * QUARTERS;
    let length = cols.checked_mul(rows)?.div_ceil(8);
    let whole = length.checked_add(8)?;
    let framed = |frame: &&[u8]| {
        frame[..4] == before.to_le_bytes() && frame[4 + length..] == after.to_le_bytes()
    };
    let frame = bytes.windows(whole).find(framed)?;
    let bits = frame[4..4 + length].to_vec();
    Some(Quarters { cols, rows, bits })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(cols: usize, rows: usize) -> HeightGrid {
        HeightGrid {
            offset: 0,
            rows,
            cols,
            heights: vec![0.0; rows * cols],
            nan_cells: 0,
            zero_cells: rows * cols,
        }
    }

    #[test]
    fn streets_stand_between_their_tags() {
        // 2 by 1 cells are 8 by 4 quarters: 4 bytes.
        let mut bytes = vec![7, 7, 7];
        bytes.extend(STREETS[0].to_le_bytes());
        bytes.extend([0b0000_0001, 0b1000_0000, 0, 0]);
        bytes.extend(STREETS[1].to_le_bytes());
        assert!(taken(&bytes, &grid(3, 2)).is_none());
        let mut streets = streets(&bytes, &grid(3, 2)).expect("streets");
        assert_eq!((streets.cols, streets.rows), (8, 4));
        assert!(streets.at(0, 0) && streets.at(7, 1));
        assert!(!streets.at(1, 0) && !streets.at(7, 0) && !streets.at(-1, 0));
        assert!(!streets.at(8, 0) && !streets.at(0, 4));
        streets.set(3, 3);
        streets.set(8, 3);
        assert!(streets.at(3, 3) && !streets.at(4, 3));
    }

    #[test]
    fn a_block_of_another_length_is_no_streets() {
        let mut bytes = STREETS[0].to_le_bytes().to_vec();
        bytes.extend([0; 4]);
        bytes.extend(STREETS[1].to_le_bytes());
        assert!(streets(&bytes, &grid(3, 3)).is_none());
        assert!(streets(&bytes[..8], &grid(3, 2)).is_none());
    }
}
