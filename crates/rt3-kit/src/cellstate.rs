//! The per-cell terrain state stored after the coarse height grid
//! (`docs/evidence/terrain-cell-state-v1.md`, #145).
//!
//! After the `(rows + 1) × (cols + 1)` height cells the loader
//! (`RT3.exe 0x00553240`) reads, in order: a tag `0x2ced` and one *ground*
//! byte per cell, a tag `0x2cee` and one *second* byte per cell, then a
//! format tag and the *state words*. Every shipped map observed uses the
//! third format (tag `0x2d51`, which the executable treats as "anything but
//! `0x2d49` or `0x2d50`"): three raw bytes per cell. The two compact formats
//! (one and two bytes per cell) are not read here.

use crate::terrain::HeightGrid;

const GROUND_TAG: u32 = 0x2ced;
const SECOND_TAG: u32 = 0x2cee;
const ONE_BYTE_FORMAT: u32 = 0x2d49;
const TWO_BYTE_FORMAT: u32 = 0x2d50;

/// The state of every cell of the `(rows + 1) × (cols + 1)` frame, row-major
/// with a stride of `cols + 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellState {
    /// The format tag read before the state words (`0x2d51` in the shipped
    /// maps).
    pub format: u32,
    /// One byte per cell (default 2): 0 on open water, 2 on land, 17 on a few
    /// cells. Stored at the terrain object's `+0x1655`.
    pub ground: Vec<u8>,
    /// One byte per cell (default 1), stored at `+0x1659`; meaning open.
    pub second: Vec<u8>,
    /// Three bytes per cell, stored at `+0x165d`: byte 0 bits 0 to 2 are the
    /// shore class (0 none, 1 open water), byte 1 bit 1 is a water flag, byte 2
    /// carries a flag (`0x10`) and a four-bit value.
    pub words: Vec<[u8; 3]>,
}

impl CellState {
    /// The original's water test for one cell index
    /// (`RT3.exe 0x00449980`): a non-zero shore class, or the bit-9 flag.
    pub fn is_water(&self, index: usize) -> Option<bool> {
        let word = self.words.get(index)?;
        Some(word[0] & 7 != 0 || word[1] & 2 != 0)
    }

    /// The bit-9 flag of a cell alone: a river, wherever it lies (`0x00534e90`).
    pub fn is_flagged(&self, index: usize) -> Option<bool> {
        Some(self.words.get(index)?[1] & 2 != 0)
    }

    /// Whether no waves break at a cell: in bays and mouths of rivers (looked at beside the
    /// running original, `docs/evidence/gpu3d-v1.md`).
    pub fn is_calm(&self, index: usize) -> Option<bool> {
        Some(self.words.get(index)?[2] & 0x10 != 0)
    }

    /// The shore class of a cell.
    pub fn shore_class(&self, index: usize) -> Option<u8> {
        Some(self.words.get(index)?[0] & 7)
    }
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// Reads the cell state that follows `grid`'s stored heights, or `None` when
/// the tags do not match, the bytes run out, or the format is one of the two
/// compact ones this reader does not decode.
pub fn read(bytes: &[u8], grid: &HeightGrid) -> Option<CellState> {
    let cells = grid
        .rows
        .checked_add(1)?
        .checked_mul(grid.cols.checked_add(1)?)?;
    let mut at = grid.offset.checked_add(cells.checked_mul(4)?)?;
    let mut array = |tag: u32| -> Option<Vec<u8>> {
        if u32_at(bytes, at)? != tag {
            return None;
        }
        let start = at + 4;
        let end = start.checked_add(cells)?;
        at = end;
        Some(bytes.get(start..end)?.to_vec())
    };
    let ground = array(GROUND_TAG)?;
    let second = array(SECOND_TAG)?;
    let format = u32_at(bytes, at)?;
    if matches!(format, ONE_BYTE_FORMAT | TWO_BYTE_FORMAT) {
        return None;
    }
    let start = at + 4;
    let raw = bytes.get(start..start.checked_add(cells.checked_mul(3)?)?)?;
    let words = raw.as_chunks::<3>().0.to_vec();
    Some(CellState {
        format,
        ground,
        second,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(rows: usize, cols: usize) -> HeightGrid {
        HeightGrid {
            offset: 8,
            rows,
            cols,
            heights: vec![0.0; rows * cols],
            nan_cells: 0,
            zero_cells: rows * cols,
        }
    }

    fn file(rows: usize, cols: usize, format: u32, words: &[u8]) -> Vec<u8> {
        let cells = (rows + 1) * (cols + 1);
        let mut bytes = vec![0u8; 8 + cells * 4];
        bytes.extend(GROUND_TAG.to_le_bytes());
        bytes.extend((0..cells).map(|i| if i == 0 { 0 } else { 2 }));
        bytes.extend(SECOND_TAG.to_le_bytes());
        bytes.extend(std::iter::repeat_n(1u8, cells));
        bytes.extend(format.to_le_bytes());
        bytes.extend_from_slice(words);
        bytes
    }

    #[test]
    fn reads_the_three_arrays_after_the_heights() {
        let (rows, cols) = (1, 2);
        let cells = (rows + 1) * (cols + 1);
        let mut words = vec![0u8; cells * 3];
        words[0] = 0xc1; // cell 0: shore class 1 with high bits set
        words[3 * 2 + 1] = 0x02; // cell 2: the bit-9 flag only
        words[3 * 4] = 0x02; // cell 4: shore class 2
        let bytes = file(rows, cols, 0x2d51, &words);
        let state = read(&bytes, &grid(rows, cols)).expect("cell state");
        assert_eq!(state.format, 0x2d51);
        assert_eq!(state.ground.len(), cells);
        assert_eq!(state.ground[0], 0);
        assert_eq!(state.ground[1], 2);
        assert_eq!(state.second, vec![1; cells]);
        assert_eq!(state.shore_class(0), Some(1));
        assert_eq!(state.is_water(0), Some(true));
        assert_eq!(state.is_water(1), Some(false));
        assert_eq!(state.is_water(2), Some(true), "the flag alone is water");
        assert_eq!(state.is_water(4), Some(true));
        assert_eq!(state.is_water(cells), None);
    }

    #[test]
    fn refuses_wrong_tags_short_data_and_the_compact_formats() {
        let (rows, cols) = (1, 2);
        let words = vec![0u8; 6 * 3];
        let good = file(rows, cols, 0x2d51, &words);
        assert!(read(&good, &grid(rows, cols)).is_some());
        assert!(read(&good[..good.len() - 1], &grid(rows, cols)).is_none());
        let mut bad_tag = good.clone();
        bad_tag[8 + 6 * 4] ^= 1;
        assert!(read(&bad_tag, &grid(rows, cols)).is_none());
        for compact in [ONE_BYTE_FORMAT, TWO_BYTE_FORMAT] {
            assert!(read(&file(rows, cols, compact, &words), &grid(rows, cols)).is_none());
        }
    }

    #[test]
    fn the_shipped_maps_carry_the_raw_state_words() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed cell state check");
            return;
        };
        let mut checked = 0;
        for dir in ["maps", "Data/Tutorial"] {
            let Ok(entries) = std::fs::read_dir(std::path::Path::new(&home).join(dir)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_none_or(|e| !e.eq_ignore_ascii_case("gmp"))
                {
                    continue;
                }
                let bytes = std::fs::read(&path).expect("map");
                let Some(grid) = crate::terrain::read_framed(&bytes) else {
                    continue;
                };
                let state = read(&bytes, &grid)
                    .unwrap_or_else(|| panic!("{} has no readable cell state", path.display()));
                let cells = (grid.rows + 1) * (grid.cols + 1);
                assert_eq!(state.words.len(), cells);
                assert_eq!(state.format, 0x2d51, "{}", path.display());
                // Open water (ground byte 0) is water to the original's test.
                for i in (0..cells).filter(|&i| state.ground[i] == 0) {
                    assert_eq!(state.is_water(i), Some(true), "{} cell {i}", path.display());
                }
                checked += 1;
            }
        }
        assert!(checked > 0, "no maps found under RT3_HOME");
    }
}
