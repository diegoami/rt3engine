//! How much of the track that a player lays runs beside track of their own that was there before.
//!
//! *Declared*: a stretch of a new line counts where all of it lies within five cells of older
//! track and goes the same way to within 30 degrees, for more than 15 cells on end. A line that
//! leaves another at a junction runs beside it for some ten.

use std::collections::BTreeMap;

use engine::bridge::PIECE;
use engine::session::{Session, SessionOrder};
use engine::track::{distance, nearest_on_segment, WorldPoint, TERRAIN_CELL_UNITS};
use serde_json::{json, Value};

const BESIDE: f64 = 5.0 * TERRAIN_CELL_UNITS;
const LONGER: f64 = 15.0 * TERRAIN_CELL_UNITS;
/// So far apart are the places of a line that are looked at.
const STEP: f64 = TERRAIN_CELL_UNITS / 4.0;

/// The legs of the lines that are there, by the squares they touch.
#[derive(Default)]
struct Ground(BTreeMap<[i64; 2], Vec<[WorldPoint; 2]>>);

fn square(at: WorldPoint) -> [i64; 2] {
    at.map(|part| (part / BESIDE).floor() as i64)
}

/// The places along a line, each with the way it goes there and how much of the line it stands
/// for.
fn places(points: &[WorldPoint]) -> impl Iterator<Item = (WorldPoint, WorldPoint, f64)> + '_ {
    points.windows(2).flat_map(|leg| {
        let long = distance(leg[0], leg[1]);
        let count = if long > 0.0 {
            (long / STEP).ceil() as usize
        } else {
            0
        };
        let way = [0, 1].map(|axis| (leg[1][axis] - leg[0][axis]) / long.max(1e-9));
        (0..count).map(move |nth| {
            let far = long * (nth as f64 + 0.5) / count as f64;
            (
                [0, 1].map(|axis| leg[0][axis] + way[axis] * far),
                way,
                long / count as f64,
            )
        })
    })
}

impl Ground {
    fn add(&mut self, points: &[WorldPoint]) {
        for leg in points.windows(2).filter(|leg| leg[0] != leg[1]) {
            let mut squares: Vec<[i64; 2]> = places(leg).map(|one| square(one.0)).collect();
            squares.extend([square(leg[0]), square(leg[1])]);
            squares.sort_unstable();
            squares.dedup();
            for one in squares {
                self.0.entry(one).or_default().push([leg[0], leg[1]]);
            }
        }
    }

    fn has_beside(&self, at: WorldPoint, way: WorldPoint) -> bool {
        let [x, z] = square(at);
        let round = (x - 1..=x + 1).flat_map(|x| (z - 1..=z + 1).map(move |z| [x, z]));
        let mut legs = round.filter_map(|one| self.0.get(&one)).flatten();
        legs.any(|[a, b]| {
            let turn = (way[0] * (b[0] - a[0]) + way[1] * (b[1] - a[1])) / distance(*a, *b);
            turn.abs() > engine::exact::rounded::cos(30f64.to_radians())
                && distance(nearest_on_segment(at, *a, *b), at) <= BESIDE
        })
    }

    /// How much of a line runs beside what is there.
    fn beside(&self, points: &[WorldPoint]) -> f64 {
        let (mut all, mut run) = (0.0, 0.0);
        let mut close = |run: &mut f64| {
            all += if *run > LONGER { *run } else { 0.0 };
            *run = 0.0;
        };
        for (at, way, part) in places(points) {
            match self.has_beside(at, way) {
                true => run += part,
                false => close(&mut run),
            }
        }
        close(&mut run);
        all
    }
}

/// The miles of the lines that were laid and kept, those of them beside older track of the
/// player's own, and how many lines have such a stretch.
pub(crate) fn track_laid(s: &Session) -> Value {
    count(s.orders().iter().map(|one| &one.order))
}

fn count<'a>(orders: impl Iterator<Item = &'a SessionOrder>) -> Value {
    let mut builds: Vec<Option<&[WorldPoint]>> = Vec::new();
    for order in orders {
        match order {
            SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } => {
                builds.push(Some(&path.points))
            }
            SessionOrder::DoubleTrack { .. }
            | SessionOrder::Electrify { .. }
            | SessionOrder::BuildService { .. }
            | SessionOrder::BuildStation { .. }
            | SessionOrder::BuildStationOnTrack { .. }
            | SessionOrder::BuildTracksideStation { .. } => builds.push(None),
            SessionOrder::RemoveLastBuild => {
                builds.pop();
            }
            _ => {}
        }
    }
    let mut ground = Ground::default();
    let (mut laid, mut beside, mut lines) = (0.0, 0.0, 0);
    for points in builds.into_iter().flatten() {
        let runs = ground.beside(points);
        laid += points
            .windows(2)
            .map(|leg| distance(leg[0], leg[1]))
            .sum::<f64>();
        beside += runs;
        lines += usize::from(runs > 0.0);
        ground.add(points);
    }
    let miles = |length: f64| (length / PIECE / 2.0 * 10.0).round() / 10.0;
    json!({"miles_laid": miles(laid), "miles_beside_its_own": miles(beside), "lines_beside_its_own": lines})
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::track::BuildTrackPath;

    #[test]
    fn only_a_long_stretch_beside_older_track_counts() {
        let line = |points: &[[f64; 2]]| {
            let cells = points
                .iter()
                .map(|at| at.map(|part| part * TERRAIN_CELL_UNITS));
            SessionOrder::BuildTrackPath(BuildTrackPath {
                points: cells.collect(),
                joins: [None, None],
            })
        };
        let of = |orders: &[SessionOrder]| count(orders.iter())["lines_beside_its_own"].clone();
        let old = line(&[[0.0, 0.0], [100.0, 0.0]]);
        // Side by side, and the other way round.
        assert_eq!(of(&[old.clone(), line(&[[10.0, 3.0], [40.0, 3.0]])]), 1);
        assert_eq!(of(&[old.clone(), line(&[[40.0, 3.0], [10.0, 3.0]])]), 1);
        // Too far off, across it, and a branch that leaves it.
        assert_eq!(of(&[old.clone(), line(&[[10.0, 6.0], [40.0, 6.0]])]), 0);
        assert_eq!(of(&[old.clone(), line(&[[50.0, -20.0], [50.0, 20.0]])]), 0);
        assert_eq!(
            of(&[old.clone(), line(&[[50.0, 0.0], [58.0, 3.0], [80.0, 30.0]])]),
            0
        );
        // One that was taken back is not there.
        let back = SessionOrder::RemoveLastBuild;
        assert_eq!(of(&[old, back, line(&[[10.0, 3.0], [40.0, 3.0]])]), 0);
    }
}
