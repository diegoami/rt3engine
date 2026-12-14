//! Compares two water rules cell by cell on each map
//! (`docs/evidence/terrain-cell-state-v1.md`): the engine's declared rule
//! (height 0 or NaN) and the original's test on the saved cell state (a
//! non-zero shore class, or the bit-9 flag). Prints the four counts and what
//! the cells where they differ hold. Read only.
//!
//! ```sh
//! cargo run -p rt3ctl --example terrain_water_rules -- "$RT3_HOME"/maps/*.gmp
//! ```

use rt3_kit::{cellstate, terrain};

fn main() {
    let (mut total, mut agree) = ([0usize; 4], 0usize);
    for path in std::env::args().skip(1) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Some(grid) = terrain::read_framed(&bytes) else {
            continue;
        };
        let Some(state) = cellstate::read(&bytes, &grid) else {
            println!("{path}: no cell state");
            continue;
        };
        // (original, declared): both, original only, declared only, neither.
        let mut counts = [0usize; 4];
        let mut flag_only = 0usize;
        let mut ground17_declared_only = 0usize;
        for r in 0..grid.rows {
            for c in 0..grid.cols {
                let i = r * (grid.cols + 1) + c;
                let h = grid.heights[r * grid.cols + c];
                let declared = h == 0.0 || h.is_nan();
                let original = state.is_water(i).unwrap_or(false);
                let slot = match (original, declared) {
                    (true, true) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (false, false) => 3,
                };
                counts[slot] += 1;
                if original && !declared && state.shore_class(i) == Some(0) {
                    flag_only += 1;
                }
                if declared && !original && state.ground[i] == 17 {
                    ground17_declared_only += 1;
                }
            }
        }
        for (t, c) in total.iter_mut().zip(counts) {
            *t += c;
        }
        agree += counts[0] + counts[3];
        println!(
            "{path}: both {} original-only {} (bit-9 flag alone {flag_only}) declared-only {} (ground 17: {ground17_declared_only}) neither {}",
            counts[0], counts[1], counts[2], counts[3]
        );
    }
    let cells: usize = total.iter().sum();
    println!(
        "all maps: both {} original-only {} declared-only {} neither {}; agree on {:.2} % of {cells} cells",
        total[0],
        total[1],
        total[2],
        total[3],
        100.0 * agree as f64 / cells.max(1) as f64
    );
}
