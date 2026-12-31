//! Prices the track that maps and saves hold as [`engine::pieces`] would price a
//! path laid the same way, and compares it with what they record as paid
//! (`docs/evidence/locomotives-on-sale-v1.md`, #394):
//!
//! ```sh
//! cargo run --release -p engine --example track_prices -- "$RT3_HOME"/maps/*.gmp
//! ```
//!
//! It takes whole runs of single track on the ground and prints sums only.

use std::collections::{BTreeMap, BTreeSet};

use engine::laying::Laying;
use engine::pieces::{cost, Factors};
use engine::track::{SessionTrackWorld, TrackSite, TrackWorld, WorldPoint};
use rt3_kit::rail::{self, TrackLayout, TrackStructure};

/// The shortest run that is looked at, in pieces.
const LEAST: usize = 10;

fn main() {
    for path in std::env::args().skip(1) {
        let name = path.rsplit('/').next().unwrap_or(&path);
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("{name}: cannot be read");
            continue;
        };
        show(name, &bytes);
    }
}

struct Piece {
    middle: WorldPoint,
    ends: [WorldPoint; 2],
    paid: f64,
    /// The rails' height at its ends, and how far one end lies over the other.
    rails: [f64; 2],
    rise: f64,
    neighbors: [Option<u32>; 2],
}

fn show(name: &str, bytes: &[u8]) -> Option<()> {
    let track = rail::track(bytes)?;
    let grid = rt3_kit::terrain::read_framed(bytes)?;
    let trees = rt3_kit::trees::read(bytes, &grid)?;
    let mut pieces = BTreeMap::new();
    for record in &track.records {
        let state = rail::track_state(record)?;
        let plain = state.structure == TrackStructure::Ground
            && state.layout == TrackLayout::Single
            && state.branch.is_none()
            && state.paid > 0;
        if !plain {
            continue;
        }
        let footprint = rail::track_footprint(record)?;
        let c = footprint.corners.map(|corner| corner.map(f64::from));
        let edge = |a: usize, b: usize| [0, 2].map(|axis| (c[a][axis] + c[b][axis]) / 2.0);
        pieces.insert(
            u32::try_from(record.slot).ok()?,
            Piece {
                middle: footprint.anchor.map(f64::from),
                ends: [edge(0, 1), edge(2, 3)],
                // Electric track was paid for in one or two goes.
                paid: f64::from(state.paid) - if state.electric { 600.0 } else { 0.0 },
                rails: state.rail_height.map(f64::from),
                rise: (c[0][1] - c[2][1]).abs(),
                neighbors: state.neighbors,
            },
        );
    }
    let world = SessionTrackWorld {
        angles: Default::default(),
        terrain: &grid,
        chain: &[],
        site: &TrackSite::default(),
        funds: None,
        bridges: None,
        rivers: None,
        by_table: false,
        rights: None,
        pieces: Some((
            Factors {
                level: 1.0,
                ..Factors::default()
            },
            &trees,
        )),
        others: &[],
        shares: false,
        laying: Laying::default(),
        network: None,
        track_left: None,
        build_bars: Default::default(),
        steepest: None,
        covered: None,
    };
    let next = |from: u32, seen: &BTreeSet<u32>| {
        let near = pieces[&from].neighbors.into_iter().flatten();
        near.into_iter()
            .find(|slot| pieces.contains_key(slot) && !seen.contains(slot))
    };
    let mut seen = BTreeSet::new();
    let (mut paid, mut priced, mut as_laid, mut count) = (0.0, 0.0, 0.0, 0);
    let mut ratios = Vec::new();
    for &slot in pieces.keys() {
        // From one end of its run to the other.
        if seen.contains(&slot) {
            continue;
        }
        let ends = |slot: u32| {
            let near = pieces[&slot].neighbors.into_iter().flatten();
            near.filter(|other| pieces.contains_key(other)).count() < 2
        };
        if !ends(slot) {
            continue;
        }
        let mut run = vec![slot];
        seen.insert(slot);
        while let Some(on) = next(*run.last()?, &seen) {
            seen.insert(on);
            run.push(on);
        }
        if run.len() < LEAST {
            continue;
        }
        let away = |piece: &Piece, from: WorldPoint| {
            let [a, b] = piece.ends;
            let to = |p: WorldPoint| (p[0] - from[0]).hypot(p[1] - from[1]);
            if to(a) > to(b) {
                a
            } else {
                b
            }
        };
        let (first, second) = (&pieces[&run[0]], &pieces[&run[1]]);
        let mut points = vec![away(first, second.middle)];
        points.extend(run.iter().map(|slot| pieces[slot].middle));
        let before = &pieces[&run[run.len() - 2]];
        points.push(away(&pieces[run.last()?], before.middle));
        let own = cost(&points, &world.pieces?.0, &world);
        // The formula over the rails as they lie in the file.
        let laid = run.iter().map(|slot| {
            let piece = &pieces[slot];
            let at = piece.middle;
            let over = (piece.rails[0] + piece.rails[1]) / 2.0 - world.height(at);
            let fill = 100.0 * (over - 3.0).max(0.0).powf(1.2);
            let grade = 700.0 * (piece.rise * 0.50928).powf(1.13);
            1_000.0 + fill + grade + 250.0 * f64::from(world.trees(at))
        });
        as_laid += laid.sum::<f64>();
        let theirs: f64 = run.iter().map(|slot| pieces[slot].paid).sum();
        paid += theirs;
        priced += own;
        count += run.len();
        ratios.push(theirs / own);
    }
    if count == 0 {
        return None;
    }
    ratios.sort_by(f64::total_cmp);
    println!(
        "{name}: {} runs, {count} pieces: paid ${paid:.0}, priced ${priced:.0} (over the \
         rails as they lie ${as_laid:.0}), paid over priced {:.2}; by run {:.2} / {:.2} / {:.2}",
        ratios.len(),
        paid / priced,
        ratios[ratios.len() / 10],
        ratios[ratios.len() / 2],
        ratios[ratios.len() * 9 / 10],
    );
    Some(())
}
