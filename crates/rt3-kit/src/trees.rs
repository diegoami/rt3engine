//! How many trees stand on each cell of a map
//! (`docs/evidence/locomotives-on-sale-v1.md`, *Trees*, #394).
//!
//! They follow the cell state ([`crate::cellstate`]): after its words the loader
//! (`0x00553240`) reads two tags, a byte for each cell, a tag, another array, a
//! tag, a third, a tag, and then a flag for each block of 16 × 16 cells, column
//! by column. A block that is there (`0x0056b490`) has 84 bytes of its own and a
//! flag for each part of 4 × 4 cells; a part that is there has 138. The cell's
//! count is bits 4 to 6 of the byte at 10 + 8 × (row + 4 × column) of its part
//! (`0x0056b180`).

use crate::terrain::HeightGrid;

const BLOCK: usize = 16;
const PART: usize = 4;
const BLOCK_BYTES: usize = 0x54;
const PART_BYTES: usize = 0x8a;
const RAW_FORMAT: u32 = 0x2d51;

/// The trees of every cell, row by row, `cols` to a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trees {
    pub counts: Vec<u8>,
    pub cols: usize,
}

impl Trees {
    pub fn at(&self, row: usize, col: usize) -> u8 {
        if col >= self.cols {
            return 0;
        }
        let cell = row.checked_mul(self.cols).map(|start| start + col);
        cell.and_then(|cell| self.counts.get(cell))
            .copied()
            .unwrap_or(0)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(len)?;
        let found = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(found)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.take(1)?[0] {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

/// Reads the trees behind `grid`'s heights and the cell state; `None` when they
/// do not read.
pub fn read(bytes: &[u8], grid: &HeightGrid) -> Option<Trees> {
    crate::formats::meaning(bytes)?;
    let (rows, cols) = (grid.rows, grid.cols);
    let cells = rows.checked_add(1)?.checked_mul(cols.checked_add(1)?)?;
    // The heights, two arrays of a byte with their tags, and the state words.
    let words = grid.offset.checked_add(cells.checked_mul(6)?)? + 8;
    let format = bytes.get(words..words + 4)?;
    if format != RAW_FORMAT.to_le_bytes() {
        return None;
    }
    let mut file = Reader {
        bytes,
        at: words + 4 + cells * 3,
    };
    file.take(4)?;
    for _ in 0..3 {
        file.take(4)?;
        file.take(cells)?;
    }
    file.take(4)?;
    let mut counts = vec![0u8; rows.checked_mul(cols)?];
    // The blocks tile the frame of one cell more each way.
    for block_col in 0..(cols + 1) / BLOCK {
        for block_row in 0..(rows + 1) / BLOCK {
            if !file.flag()? {
                continue;
            }
            file.take(BLOCK_BYTES)?;
            for part in 0..PART * PART {
                if !file.flag()? {
                    continue;
                }
                let part_bytes = file.take(PART_BYTES)?;
                for cell in 0..PART * PART {
                    let col = block_col * BLOCK + part / PART * PART + cell / PART;
                    let row = block_row * BLOCK + part % PART * PART + cell % PART;
                    if row < rows && col < cols {
                        counts[row * cols + col] = part_bytes[10 + 8 * cell] >> 4 & 7;
                    }
                }
            }
        }
    }
    Some(Trees { counts, cols })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of 16 × 32 cells: the second block column has one part.
    fn file() -> (HeightGrid, Vec<u8>) {
        let (rows, cols) = (15, 31);
        let cells = (rows + 1) * (cols + 1);
        let mut bytes = vec![0u8; 8 + cells * 6 + 8];
        bytes.extend(RAW_FORMAT.to_le_bytes());
        bytes.extend(vec![0u8; cells * 3 + 4 + 3 * (4 + cells) + 4]);
        bytes.push(0);
        bytes.push(1);
        bytes.extend([0u8; BLOCK_BYTES]);
        // The part of column 1, row 2 of the block; in it column 3, row 1.
        for part in 0..16 {
            bytes.push(u8::from(part == 4 + 2));
            if part == 4 + 2 {
                let mut held = [0u8; PART_BYTES];
                held[10 + 8 * (3 * 4 + 1)] = 5 << 4 | 0x8f;
                bytes.extend(held);
            }
        }
        let grid = HeightGrid {
            offset: 8,
            rows,
            cols,
            heights: vec![0.0; rows * cols],
            nan_cells: 0,
            zero_cells: rows * cols,
        };
        (grid, bytes)
    }

    #[test]
    fn a_cells_trees_are_found_by_block_and_part() {
        let (grid, bytes) = file();
        let trees = read(&bytes, &grid).expect("trees");
        assert_eq!(trees.at(9, 16 + 7), 5);
        assert_eq!(
            trees.counts.iter().map(|n| usize::from(*n)).sum::<usize>(),
            5
        );
        assert_eq!(trees.at(9, 31), 0);
        assert!(read(&bytes[..bytes.len() - 1], &grid).is_none());
    }

    /// Every bridge, tunnel and overpass of single track the maps have was paid
    /// its table price and $250 for each tree of the cell it stands on.
    #[test]
    fn the_trees_are_what_track_was_paid_for() {
        use crate::rail::{self, TrackLayout, TrackStructure};
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the maps' trees");
            return;
        };
        let (mut checked, mut wooded) = (0, 0);
        let maps = std::path::Path::new(&home).join("maps");
        for path in std::fs::read_dir(maps).expect("maps").flatten() {
            let bytes = std::fs::read(path.path()).expect("a map");
            let Some(grid) = crate::terrain::read_framed(&bytes) else {
                continue;
            };
            let trees = read(&bytes, &grid);
            let trees = trees.unwrap_or_else(|| panic!("{:?} has no trees", path.path()));
            let track = rail::track(&bytes).map_or_else(Vec::new, |track| track.records);
            for record in &track {
                let state = rail::track_state(record).expect("a piece");
                let priced = matches!(
                    state.structure,
                    TrackStructure::Bridge(_)
                        | TrackStructure::Tunnel { .. }
                        | TrackStructure::Overpass
                );
                let plain = state.layout == TrackLayout::Single && !state.electric;
                if !priced || !plain || state.paid == 0 {
                    continue;
                }
                let anchor = rail::track_footprint(record).expect("a place").anchor;
                let [col, row] = anchor.map(|at| (at / 92.0) as usize);
                let extra = 250 * i32::from(trees.at(row, col));
                assert_eq!(state.paid % 5_000, extra, "{:?}", path.path());
                checked += 1;
                wooded += usize::from(extra > 0);
            }
        }
        assert_eq!((checked, wooded), (876, 77));
    }
}
