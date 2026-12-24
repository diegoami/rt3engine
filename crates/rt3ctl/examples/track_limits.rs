//! What the original's own track says about the laying limits the engine
//! declares (#142, M9 gap G8; `docs/evidence/track-limits-corpus-v1.md`).
//!
//!     cargo run --example track_limits -- <installation> <map-or-save>...
//!
//! For each file with track pieces it prints the grade along each piece (the
//! rise of the piece's edge midpoints over its length), the largest turn
//! between pieces joined end to end, and how far the pieces' elevation lies
//! from the terrain under them (the check that the middle corner component is
//! elevation in terrain units). It reads files and writes nothing.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rt3_kit::rail::{self, TrackFootprint};

/// Grade along a piece: the elevation difference of its two end edges over
/// the length of its axis.
fn piece_grade(piece: &TrackFootprint) -> Option<f64> {
    let [a, b, c, d] = piece.corners;
    let rise = f64::from((c[1] + d[1]) / 2.0 - (a[1] + b[1]) / 2.0).abs();
    let [x, z] = piece.axis();
    let run = x.hypot(z);
    (run > 1.0).then_some(rise / run)
}

/// The turn between two pieces' axes, folded to 0..=90 degrees (an axis has
/// no front here).
fn turn_degrees(a: &TrackFootprint, b: &TrackFootprint) -> Option<f64> {
    let (p, q) = (a.axis(), b.axis());
    let norm = p[0].hypot(p[1]) * q[0].hypot(q[1]);
    if norm == 0.0 {
        return None;
    }
    let angle = ((p[0] * q[0] + p[1] * q[1]) / norm)
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees();
    Some(angle.min(180.0 - angle))
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    sorted
        .get(((sorted.len().saturating_sub(1)) as f64 * q) as usize)
        .copied()
        .unwrap_or(0.0)
}

/// The terrain height under a world point, by the engine's own triangle rule.
fn terrain_height(terrain: &rt3_kit::terrain::HeightGrid, x: f64, z: f64) -> Option<f64> {
    let (col, row) = (x / 92.0, z / 92.0);
    if !(col >= 0.0 && row >= 0.0) {
        return None;
    }
    let (c, r) = (col.floor() as usize, row.floor() as usize);
    if r + 1 >= terrain.rows || c + 1 >= terrain.cols {
        return None;
    }
    let (u, v) = (col.fract(), row.fract());
    let get = |r: usize, c: usize| f64::from(terrain.get(r, c));
    let (origin, far) = (get(r, c), get(r + 1, c + 1));
    let side = if u >= v { get(r, c + 1) } else { get(r + 1, c) };
    let (along, across) = if u >= v { (u, v) } else { (v, u) };
    Some(origin + (side - origin) * (along - across) + (far - origin) * across)
}

fn report(root: &Path, path: &Path) -> Option<()> {
    let bytes = std::fs::read(path).ok()?;
    let track = rail::track(&bytes)?;
    let pieces: Vec<TrackFootprint> = track
        .records
        .iter()
        .map(rail::track_footprint)
        .collect::<Option<_>>()?;
    if pieces.is_empty() {
        return None;
    }
    let mut grades: Vec<f64> = pieces.iter().filter_map(piece_grade).collect();
    grades.sort_by(f64::total_cmp);
    let turns = pieces.windows(2).filter_map(|pair| {
        let gap = (f64::from(pair[0].anchor[0] - pair[1].anchor[0]))
            .hypot(f64::from(pair[0].anchor[1] - pair[1].anchor[1]));
        (gap < 45.0)
            .then(|| turn_degrees(&pair[0], &pair[1]))
            .flatten()
    });
    let max_turn = turns.fold(0.0, f64::max);
    let over = |limit: f64| grades.iter().filter(|&&grade| grade > limit).count();

    // Elevation against the terrain: a save names its map; a map is its own.
    let map = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gmp"))
    {
        Some(path.to_path_buf())
    } else {
        rt3_kit::save::from_bytes(&bytes).map(|save| root.join("maps").join(save.source_map))
    };
    let elevation = map
        .and_then(|map| engine::world::load(&map, root).ok())
        .map(|world| {
            let differences: Vec<f64> = pieces
                .iter()
                .filter_map(|piece| {
                    let y = piece.corners.iter().map(|c| f64::from(c[1])).sum::<f64>() / 4.0;
                    let ground = terrain_height(
                        &world.terrain,
                        f64::from(piece.anchor[0]),
                        f64::from(piece.anchor[1]),
                    )?;
                    Some(y - ground)
                })
                .collect();
            let mean = differences.iter().sum::<f64>() / differences.len().max(1) as f64;
            let worst = differences.iter().fold(0.0_f64, |m, d| m.max(d.abs()));
            // Does the piece rise as the ground under its end edges does?
            let follows: Vec<(f64, f64)> = pieces
                .iter()
                .filter_map(|piece| {
                    let [a, b, c, d] = piece.corners;
                    let at = |p: [f32; 3], q: [f32; 3]| {
                        terrain_height(
                            &world.terrain,
                            f64::from(p[0] + q[0]) / 2.0,
                            f64::from(p[2] + q[2]) / 2.0,
                        )
                    };
                    let [x, z] = piece.axis();
                    let run = x.hypot(z);
                    let ground = (at(c, d)? - at(a, b)?).abs();
                    let own = f64::from((c[1] + d[1]) / 2.0 - (a[1] + b[1]) / 2.0).abs();
                    (run > 1.0).then_some((own / run, ground / run))
                })
                .collect();
            let steep = follows.iter().filter(|(own, _)| *own > 0.05).count();
            let on_steep_ground = follows
                .iter()
                .filter(|(own, ground)| *own > 0.05 && *ground > 0.05)
                .count();
            let slack = follows
                .iter()
                .map(|(own, ground)| (own - ground).abs())
                .fold(0.0_f64, f64::max);
            format!(
                "elevation - terrain: mean {mean:.2}, worst {worst:.2} over {}; of {steep} pieces \
                 over 5% the ground is over 5% under {on_steep_ground}; largest |piece - ground| grade {slack:.3}",
                differences.len()
            )
        })
        .unwrap_or_else(|| "elevation - terrain: no map".to_string());
    println!(
        "{}: {} pieces; grade p50 {:.3} p90 {:.3} max {:.3}; over 2%: {}, over 5%: {}; \
         largest turn between joined pieces {:.1} deg; {}",
        path.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        pieces.len(),
        quantile(&grades, 0.5),
        quantile(&grades, 0.9),
        grades.last().copied().unwrap_or(0.0),
        over(0.02),
        over(0.05),
        max_turn,
        elevation,
    );
    Some(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((root, files)) = args.split_first() else {
        eprintln!("usage: track_limits <installation> <map-or-save>...");
        return ExitCode::from(2);
    };
    let root = PathBuf::from(root);
    for file in files {
        report(&root, Path::new(file));
    }
    ExitCode::SUCCESS
}
