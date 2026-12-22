//! How branches leave the line in the original's own track (#360,
//! `docs/evidence/track-branches-v1.md`).
//!
//!     cargo run --example track_junctions -- <map-or-save>...
//!
//! Three piece ends within four units of each other are a branch. For each
//! file with track pieces it prints how many there are, the angle between the
//! two pieces that lie closest together (the branch and the line beside it)
//! as least, median and most, and how many piece ends lie on another piece
//! without meeting one of its ends. It reads files and writes nothing.

use rt3_kit::rail::{self, TrackFootprint};

/// Ends closer than this are one point, in world units.
const SAME: f64 = 4.0;

struct End {
    piece: usize,
    at: [f64; 2],
    /// The unit direction into the piece.
    into: [f64; 2],
}

fn ends(pieces: &[TrackFootprint]) -> Vec<End> {
    let mut ends = Vec::new();
    for (piece, footprint) in pieces.iter().enumerate() {
        let c = footprint.corners.map(|corner| corner.map(f64::from));
        let middle = |a: [f64; 3], b: [f64; 3]| [(a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0];
        let [x, z] = footprint.axis();
        let length = x.hypot(z);
        if length >= 1.0 {
            let (x, z) = (x / length, z / length);
            ends.push(End {
                piece,
                at: middle(c[0], c[1]),
                into: [x, z],
            });
            ends.push(End {
                piece,
                at: middle(c[2], c[3]),
                into: [-x, -z],
            });
        }
    }
    ends
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn angle(a: &End, b: &End) -> f64 {
    let dot = a.into[0] * b.into[0] + a.into[1] * b.into[1];
    dot.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Whether an end lies within a piece's middle line, clear of its ends.
fn on(end: &End, piece: &TrackFootprint) -> bool {
    let [x, z] = piece.axis();
    let length = x.hypot(z);
    let from = [
        end.at[0] - f64::from(piece.anchor[0]),
        end.at[1] - f64::from(piece.anchor[1]),
    ];
    let along = (from[0] * x + from[1] * z) / length;
    let across = (from[1] * x - from[0] * z) / length;
    length >= 1.0 && along.abs() < length / 2.0 - SAME && across.abs() < SAME
}

fn main() {
    let mut all: Vec<f64> = Vec::new();
    for file in std::env::args().skip(1) {
        let Some(track) = std::fs::read(&file).ok().as_deref().and_then(rail::track) else {
            continue;
        };
        let pieces: Option<Vec<TrackFootprint>> =
            track.records.iter().map(rail::track_footprint).collect();
        let Some(pieces) = pieces.filter(|pieces| !pieces.is_empty()) else {
            continue;
        };
        let ends = ends(&pieces);
        let mut seen = vec![false; ends.len()];
        let (mut angles, mut loose, mut more) = (Vec::new(), 0, 0);
        for first in 0..ends.len() {
            if seen[first] {
                continue;
            }
            let here: Vec<usize> = (first..ends.len())
                .filter(|other| apart(ends[first].at, ends[*other].at) < SAME)
                .collect();
            here.iter().for_each(|end| seen[*end] = true);
            match here.as_slice() {
                [end] => {
                    let end = &ends[*end];
                    let on_other = pieces
                        .iter()
                        .enumerate()
                        .any(|(index, piece)| index != end.piece && on(end, piece));
                    loose += usize::from(on_other);
                }
                [a, b, c] => angles.push(
                    angle(&ends[*a], &ends[*b])
                        .min(angle(&ends[*a], &ends[*c]))
                        .min(angle(&ends[*b], &ends[*c])),
                ),
                [_, _] => {}
                _ => more += 1,
            }
        }
        angles.sort_by(f64::total_cmp);
        let name = file.rsplit('/').next().unwrap_or(&file);
        println!("{name}: {} pieces, {}", pieces.len(), summary(&angles));
        println!("  {more} points of four or more ends, {loose} ends on the middle of a piece");
        all.extend(angles);
    }
    all.sort_by(f64::total_cmp);
    println!("all: {}", summary(&all));
}

fn summary(sorted: &[f64]) -> String {
    match (sorted.first(), sorted.last()) {
        (Some(least), Some(most)) => format!(
            "{} branches, {least:.1} to {most:.1} degrees, median {:.1}",
            sorted.len(),
            sorted[sorted.len() / 2]
        ),
        _ => "no branches".to_string(),
    }
}
