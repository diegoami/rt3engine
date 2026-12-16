//! Prints, for each map, the four per-cell layer arrays' statistics
//! (`docs/evidence/terrain-cell-state-v1.md`): how many cells are non-zero,
//! the commonest per-cell sums over the four arrays, and each array's mean on
//! cells whose height is 0 or NaN against the rest. Read only.
//!
//! ```sh
//! cargo run -p rt3ctl --example terrain_layers -- "$RT3_HOME"/maps/*.gmp
//! ```

use rt3_kit::{terrain, tiles};

fn main() {
    for path in std::env::args().skip(1) {
        let Ok(bytes) = std::fs::read(&path) else {
            println!("{path}: unreadable");
            continue;
        };
        let Some(grid) = terrain::read_framed(&bytes) else {
            println!("{path}: no grid");
            continue;
        };
        let Some(sections) = tiles::read(&bytes, &grid) else {
            println!("{path}: no tiles");
            continue;
        };
        let (rows, cols) = (grid.rows, grid.cols);
        let cells = (rows + 1) * (cols + 1);
        let mut sums = std::collections::BTreeMap::new();
        let mut nonzero = [0usize; 4];
        for i in 0..cells {
            let sum: u32 = (0..4).map(|k| u32::from(sections.cell_arrays[k][i])).sum();
            *sums.entry(sum).or_insert(0usize) += 1;
            for (k, count) in nonzero.iter_mut().enumerate() {
                *count += usize::from(sections.cell_arrays[k][i] != 0);
            }
        }
        let mut top: Vec<_> = sums.into_iter().collect();
        top.sort_by_key(|entry| std::cmp::Reverse(entry.1));
        top.truncate(4);
        let (mut water, mut land) = ([0u64; 4], [0u64; 4]);
        let (mut water_cells, mut land_cells) = (0usize, 0usize);
        for r in 0..rows {
            for c in 0..cols {
                let h = grid.heights[r * cols + c];
                let i = r * (cols + 1) + c;
                let (sum, count) = if h == 0.0 || h.is_nan() {
                    (&mut water, &mut water_cells)
                } else {
                    (&mut land, &mut land_cells)
                };
                *count += 1;
                for (slot, array) in sum.iter_mut().zip(&sections.cell_arrays) {
                    *slot += u64::from(array[i]);
                }
            }
        }
        let mean = |sum: [u64; 4], n: usize| sum.map(|v| v as f64 / n.max(1) as f64);
        println!(
            "{path}: {rows}x{cols} non-zero {nonzero:?} commonest sums {top:?}\n  mean: water ({water_cells}) {:.0?} land ({land_cells}) {:.0?}",
            mean(water, water_cells),
            mean(land, land_cells)
        );
    }
}
