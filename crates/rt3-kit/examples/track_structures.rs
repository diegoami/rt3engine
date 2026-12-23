//! Measures the bridges, tunnels, overpasses and track kinds of maps and
//! saves, and compares what each piece cost with the rule read from the
//! original (`docs/evidence/track-structures-v1.md`,
//! `docs/evidence/track-laying-rules-v1.md`).
//!
//! ```sh
//! cargo run --release -p rt3-kit --example track_structures -- "$RT3_HOME"/maps/*.gmp
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rt3_kit::rail::{self, BridgeKind, TrackFootprint, TrackLayout, TrackState, TrackStructure};
use rt3_kit::{cellstate, terrain};

/// World units to a terrain cell.
const CELL: f64 = 92.0;

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: track_structures <map or save>...");
        std::process::exit(2);
    }
    let mut failed = false;
    for path in paths {
        let name = std::path::Path::new(&path)
            .file_name()
            .map_or(path.clone(), |name| name.to_string_lossy().into_owned());
        let shown = std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| show(&name, &bytes).ok_or("unreadable section".to_owned()));
        if let Err(error) = shown {
            eprintln!("{name}: {error}");
            failed = true;
        }
    }
    if failed {
        std::process::exit(1);
    }
}

struct Piece {
    state: TrackState,
    footprint: TrackFootprint,
}

impl Piece {
    fn edge(&self, second: bool) -> [f64; 2] {
        let c = &self.footprint.corners;
        let (a, b) = if second { (c[2], c[3]) } else { (c[0], c[1]) };
        [0, 2].map(|axis| (f64::from(a[axis]) + f64::from(b[axis])) / 2.0)
    }

    fn length(&self) -> f64 {
        let [x, z] = self.footprint.axis();
        x.hypot(z)
    }

    fn rise(&self) -> f64 {
        f64::from(self.state.rail_height[0] - self.state.rail_height[1]).abs()
    }

    fn rail(&self) -> f64 {
        f64::from(self.state.rail_height[0] + self.state.rail_height[1]) / 2.0
    }

    /// The price of the piece on new ground without trees, before any factor.
    fn price(&self, ground: f64) -> f64 {
        let state = &self.state;
        let mut track = 1000.0;
        let extra = match state.structure {
            TrackStructure::Bridge(BridgeKind::Wood) | TrackStructure::Overpass => 4_000.0,
            TrackStructure::Bridge(BridgeKind::Steel) => 9_000.0,
            TrackStructure::Bridge(BridgeKind::Stone) => 14_000.0,
            TrackStructure::Bridge(BridgeKind::Suspension) => 19_000.0,
            TrackStructure::Tunnel { .. } => 24_000.0,
            TrackStructure::Ground | TrackStructure::Ramp | TrackStructure::RampFoot => {
                let corners = &self.footprint.corners;
                let grade = f64::from(corners[0][1] - corners[2][1]).abs() * 0.0050928 * 100.0;
                let fill = (self.rail() - ground - 3.0).max(0.0);
                track = (track + 100.0 * fill.powf(1.2)).trunc();
                track = (track + 700.0 * grade.powf(1.13)).trunc();
                0.0
            }
        };
        let double = state.layout != TrackLayout::Single;
        if double {
            track = ((track - 1000.0) * 1.666 + 1666.0).trunc();
        }
        if state.electric {
            track += if double { 999.6 } else { 600.0 };
        }
        (track.trunc() + if double { extra * 1.666 } else { extra }).trunc()
    }
}

fn is_structure(structure: TrackStructure) -> bool {
    matches!(
        structure,
        TrackStructure::Bridge(_) | TrackStructure::Tunnel { .. } | TrackStructure::Overpass
    )
}

/// `minimum / median / maximum`.
fn spread(values: &mut [f64]) -> String {
    values.sort_by(f64::total_cmp);
    match &*values {
        [] => "-".to_owned(),
        [first, .., last] => format!("{first:.2} / {:.2} / {last:.2}", values[values.len() / 2]),
        [only] => format!("{only:.2}"),
    }
}

fn show(name: &str, bytes: &[u8]) -> Option<()> {
    let track = rail::track(bytes)?;
    if track.records.is_empty() {
        return Some(());
    }
    let mut pieces = BTreeMap::new();
    for record in &track.records {
        pieces.insert(
            u32::try_from(record.slot).ok()?,
            Piece {
                state: rail::track_state(record)?,
                footprint: rail::track_footprint(record)?,
            },
        );
    }
    let grid = terrain::read_framed(bytes)?;
    let ground = |piece: &Piece| {
        let [x, z] = piece.footprint.anchor.map(|value| f64::from(value) / CELL);
        height(&grid, x, z)
    };
    let cells = cellstate::read(bytes, &grid);
    let water = |piece: &Piece| {
        let [x, z] = piece.footprint.anchor.map(|value| f64::from(value) / CELL);
        cells
            .as_ref()
            .and_then(|cells| cells.is_water(z as usize * (grid.cols + 1) + x as usize))
            .unwrap_or(false)
    };

    println!("== {name}: {} pieces", pieces.len());
    let mut groups: BTreeMap<_, Vec<&Piece>> = BTreeMap::new();
    for piece in pieces.values() {
        groups
            .entry((piece.state.structure, piece.state.layout))
            .or_default()
            .push(piece);
    }
    for ((structure, layout), group) in &groups {
        println!(
            "  {structure:?} {layout:?}: {} pieces, {} electric, {} on water",
            group.len(),
            group.iter().filter(|piece| piece.state.electric).count(),
            group.iter().filter(|piece| water(piece)).count(),
        );
        let list = |measure: &dyn Fn(&Piece) -> f64| {
            spread(&mut group.iter().map(|piece| measure(piece)).collect::<Vec<_>>())
        };
        println!("    length {}", list(&Piece::length));
        println!("    rail over ground {}", list(&|p| p.rail() - ground(p)));
        println!("    slope {}", list(&|p| p.rise() / p.length()));
        let mut paid: Vec<f64> = group
            .iter()
            .filter(|piece| piece.state.paid > 0)
            .map(|piece| f64::from(piece.state.paid) / piece.price(ground(piece)))
            .collect();
        println!("    paid over the rule's price {}", spread(&mut paid));
    }

    let mut turns = Vec::new();
    for piece in pieces.values() {
        for neighbor in piece.state.neighbors.into_iter().flatten() {
            if let Some(other) = pieces.get(&neighbor) {
                turns.push(turn(piece, other));
            }
        }
    }
    println!("  turn between neighbors, radians: {}", spread(&mut turns));

    let mut runs: BTreeMap<_, BTreeMap<usize, usize>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (&slot, piece) in &pieces {
        let structure = piece.state.structure;
        if !is_structure(structure) || !seen.insert(slot) {
            continue;
        }
        let (mut open, mut length) = (vec![slot], 0);
        while let Some(slot) = open.pop() {
            length += 1;
            for neighbor in pieces[&slot].state.neighbors.into_iter().flatten() {
                let same = |piece: &Piece| piece.state.structure == structure;
                if pieces.get(&neighbor).is_some_and(same) && seen.insert(neighbor) {
                    open.push(neighbor);
                }
            }
        }
        *runs
            .entry(structure)
            .or_default()
            .entry(length)
            .or_default() += 1;
    }
    for (structure, lengths) in runs {
        println!("  runs of {structure:?}, pieces: count {lengths:?}");
    }

    let mut models: BTreeMap<_, usize> = BTreeMap::new();
    for model in rail::track_models(&track)?.into_iter().flatten() {
        *models.entry(model).or_default() += 1;
    }
    println!("  models {models:?}");
    Some(())
}

/// The terrain height at a position in cells, by the diagonal the original
/// uses (`0x00534490`).
fn height(grid: &terrain::HeightGrid, x: f64, z: f64) -> f64 {
    let col = (x.max(0.0) as usize).min(grid.cols - 2);
    let row = (z.max(0.0) as usize).min(grid.rows - 2);
    let (u, v) = (x - col as f64, z - row as f64);
    let at = |r: usize, c: usize| {
        let value = f64::from(grid.get(row + r, col + c));
        if value.is_finite() {
            value
        } else {
            0.0
        }
    };
    if v < u {
        at(0, 0) + u * (at(0, 1) - at(0, 0)) + v * (at(1, 1) - at(0, 1))
    } else {
        at(0, 0) + v * (at(1, 0) - at(0, 0)) + u * (at(1, 1) - at(1, 0))
    }
}

/// The angle between two pieces' axes, folded to a quarter turn.
fn turn(a: &Piece, b: &Piece) -> f64 {
    let heading = |piece: &Piece| {
        let (p, q) = (piece.edge(false), piece.edge(true));
        (q[1] - p[1]).atan2(q[0] - p[0])
    };
    let angle = (heading(a) - heading(b))
        .abs()
        .rem_euclid(std::f64::consts::PI);
    angle.min(std::f64::consts::PI - angle)
}
