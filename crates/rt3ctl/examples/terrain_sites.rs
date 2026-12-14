//! Lists sample places on a map for a controlled check in the original game
//! (`docs/handover-windows-session.md`): steep and flat ground by band, and
//! cells where the original's water test and the declared one disagree. A
//! place is a terrain cell `(row, col)` and its world point `(x, z) = (col,
//! row) * 92`; the editor shows the cursor's position (`RT3.lng` 3149).
//! Read only; nothing is written.
//!
//! ```sh
//! cargo run -p rt3ctl --example terrain_sites -- "$RT3_HOME/maps/Poland.gmp"
//! ```

use rt3_kit::{cellstate, terrain};

const CELL: f64 = 92.0;
const PER_BAND: usize = 4;
/// Cells to leave out along the map edge, where the ground is not playable.
const MARGIN: usize = 10;

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: terrain_sites <map.gmp>");
        std::process::exit(2);
    };
    let bytes = std::fs::read(&path).expect("map");
    let grid = terrain::read_framed(&bytes).expect("a framed height grid");
    let state = cellstate::read(&bytes, &grid).expect("the cell state");
    let (rows, cols) = (grid.rows, grid.cols);
    let height = |r: usize, c: usize| f64::from(grid.heights[r * cols + c]);
    let stored = |r: usize, c: usize| r * (cols + 1) + c;
    let land = |r: usize, c: usize| {
        let h = grid.heights[r * cols + c];
        h != 0.0 && !h.is_nan() && state.is_water(stored(r, c)) == Some(false)
    };

    println!("{path}: {rows} rows x {cols} columns of cells, 92 world units a cell");

    // Slope between a cell and its neighbours along the columns and rows,
    // over cells that are land on all four corners of the span.
    let bands: [(&str, f64, f64); 5] = [
        ("flat, under 2 %", 0.0, 0.02),
        ("gentle, 2 to 5 %", 0.02, 0.05),
        ("steep, 5 to 8 %", 0.05, 0.08),
        ("steeper, 8 to 15 %", 0.08, 0.15),
        ("very steep, over 15 %", 0.15, f64::INFINITY),
    ];
    let mut found: Vec<Vec<String>> = vec![Vec::new(); bands.len()];
    let step = 17; // spread the samples out
    for r in (MARGIN..rows.saturating_sub(MARGIN)).step_by(step) {
        for c in (MARGIN..cols.saturating_sub(MARGIN)).step_by(step) {
            if !(land(r, c) && land(r, c + 1) && land(r + 1, c) && land(r + 1, c + 1)) {
                continue;
            }
            let run = (height(r, c + 1) - height(r, c)).abs() / CELL;
            let rise = (height(r + 1, c) - height(r, c)).abs() / CELL;
            let slope = run.max(rise);
            for (i, (_, lo, hi)) in bands.iter().enumerate() {
                if slope >= *lo && slope < *hi && found[i].len() < PER_BAND {
                    found[i].push(format!(
                        "  row {r} col {c}  world ({:.0}, {:.0})  slope {:.1} %  height {:.1}",
                        c as f64 * CELL,
                        r as f64 * CELL,
                        slope * 100.0,
                        height(r, c)
                    ));
                }
            }
        }
    }
    for ((name, _, _), lines) in bands.iter().zip(&found) {
        println!("{name}:");
        for line in lines {
            println!("{line}");
        }
    }

    // Where the two water rules differ.
    let mut original_only: Vec<String> = Vec::new();
    let mut declared_only: Vec<String> = Vec::new();
    for r in (MARGIN..rows.saturating_sub(MARGIN)).step_by(5) {
        for c in (MARGIN..cols.saturating_sub(MARGIN)).step_by(5) {
            let h = grid.heights[r * cols + c];
            let declared = h == 0.0 || h.is_nan();
            let i = stored(r, c);
            let original = state.is_water(i) == Some(true);
            let line = |note: &str| {
                format!(
                    "  row {r} col {c}  world ({:.0}, {:.0})  height {h:.1}  shore class {:?}  {note}",
                    c as f64 * CELL,
                    r as f64 * CELL,
                    state.shore_class(i)
                )
            };
            if original && !declared && original_only.len() < PER_BAND * 2 {
                original_only.push(line("original: water, declared: land"));
            } else if declared && !original && declared_only.len() < PER_BAND * 2 {
                declared_only.push(line("declared: water, original: land"));
            }
        }
    }
    println!("water in the original's test but not at height 0:");
    original_only.iter().for_each(|l| println!("{l}"));
    println!("height 0 but not water in the original's test:");
    declared_only.iter().for_each(|l| println!("{l}"));
}
