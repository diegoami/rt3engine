//! The way between two stations that a line is planned on: from where the track of the one
//! can go on to where that of the other can. It is a planning aid like
//! [`crate::route`], and no order: the session judges what comes of it as any other path.

use super::Session;
use crate::laying::Laying;
use crate::route::{self, Bounds, Lines, Route};
use crate::track::{
    distance, BuildTrackPath, Join, Refusal, TargetKind, TrackWorld, WorldPoint, MOST_ON_TRACK,
    TERRAIN_CELL_UNITS,
};

/// Where a station takes track: the point, the join a path there names, and the unit
/// direction track leads out of it, where that is fixed.
type Outlet = (WorldPoint, Join, Option<WorldPoint>);

/// Where a way begins or ends: as an [`Outlet`], with no join for an open end, and the point
/// the track goes on to from there, straight.
type End = (
    WorldPoint,
    Option<Join>,
    Option<WorldPoint>,
    Option<WorldPoint>,
);

/// Why no way is planned between two stations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoWay {
    /// They are joined already.
    Joined,
    /// A station has track at its connection points already: the first, or the second.
    Taken { first: bool },
    /// The search finds none.
    NotFound,
}

/// Puts the points of a path between its ends on a fine grid. What a rival lays is worked out
/// on every machine anew, and the bends take sines and angles, which differ in the last place
/// from one system's library to another's: on the grid they are the same.
pub(super) fn on_the_grid(points: &mut [WorldPoint]) {
    const FINE: f64 = 32.0;
    let last = points.len().saturating_sub(1);
    for point in points.iter_mut().take(last).skip(1) {
        *point = point.map(|part| (part * FINE).round() / FINE);
    }
}

impl Session {
    /// The path between two stations of the company, by their ids, for track laid in some
    /// way: the way is looked for at its prices, over land and water. One that costs too
    /// much, or that the session would refuse, is the answer where there is no other: the
    /// session says why not.
    pub fn way_between(
        &self,
        from: usize,
        to: usize,
        laying: Laying,
    ) -> Result<BuildTrackPath, NoWay> {
        let places = self.station_places();
        let chain = |id: usize| places.iter().find(|p| p.station == id).map(|p| p.chain);
        if chain(from).is_some() && chain(from) == chain(to) {
            return Err(NoWay::Joined);
        }
        self.look_for_a_way([from, to], laying, None)
    }

    /// The path from where the track of station `from` can go on to a stretch where no station
    /// is yet, given by its two ends, and over the whole of it: a station can be put on the
    /// stretch then. The path ends open.
    pub fn way_to_stretch(
        &self,
        from: usize,
        stretch: [WorldPoint; 2],
        laying: Laying,
    ) -> Result<BuildTrackPath, NoWay> {
        let [a, b] = stretch;
        let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let length = distance(a, b);
        if length <= 0.0 {
            return Err(NoWay::NotFound);
        }
        let end = |at: WorldPoint, on: WorldPoint| -> End {
            let out = [(at[0] - on[0]) / length, (at[1] - on[1]) / length];
            (at, None, Some(out), Some(on))
        };
        let starts = joined(self.outlets(from, middle));
        self.look_between([starts, vec![end(a, b), end(b, a)]], laying, None)
    }

    /// The same with bounds to the search, in which a way that would be refused is none, nor
    /// one that runs along the lines that are there.
    pub(super) fn way_within(
        &self,
        ends: [usize; 2],
        bounds: Bounds,
        lines: &Lines,
    ) -> Result<BuildTrackPath, NoWay> {
        self.look_for_a_way(ends, Laying::default(), Some((bounds, lines)))
    }

    /// Where a station takes track: the free ends of a trackside station's own track, or
    /// both connection points of a station no path has joined yet, from which a path may
    /// leave any way. A line that is there also takes a branch, where it comes nearest to
    /// the other station.
    fn outlets(&self, id: usize, other: WorldPoint) -> Vec<Outlet> {
        let network = &self.network;
        if network.track_of(id).is_some() || network.stand_of(id).is_some() {
            let ends = self.line_ends(id).into_iter();
            return ends
                .chain(self.branch_toward(id, other))
                .map(|(at, join, out)| (at, join, Some(out)))
                .collect();
        }
        let own = |join: &Join| matches!(join, Join::Station { station, .. } if *station == id);
        if network.joins().iter().flatten().flatten().any(own) {
            return Vec::new();
        }
        let targets = self.live_site.stations.iter();
        targets
            .filter_map(|target| match target.kind {
                TargetKind::StationPoint { station, point } if station == id => {
                    Some((target.at, Join::Station { station, point }, None))
                }
                _ => None,
            })
            .collect()
    }

    /// Where a station stands, or would.
    fn stands_at(&self, id: usize) -> Option<WorldPoint> {
        let built = self.stations.iter().find(|station| station.id == id);
        built.map(|station| station.at).or_else(|| {
            let path = self.network.track_of(id)?;
            Some(self.network.paths()[path][1])
        })
    }

    fn look_for_a_way(
        &self,
        [from, to]: [usize; 2],
        laying: Laying,
        within: Option<(Bounds, &Lines)>,
    ) -> Result<BuildTrackPath, NoWay> {
        let (Some(a), Some(b)) = (self.stands_at(from), self.stands_at(to)) else {
            return Err(NoWay::NotFound);
        };
        let ends = [self.outlets(from, b), self.outlets(to, a)];
        self.look_between(ends.map(joined), laying, within)
    }

    fn look_between(
        &self,
        [starts, ends]: [Vec<End>; 2],
        laying: Laying,
        within: Option<(Bounds, &Lines)>,
    ) -> Result<BuildTrackPath, NoWay> {
        let world = self.track_world_for(laying);
        if starts.is_empty() || ends.is_empty() {
            return Err(NoWay::Taken {
                first: starts.is_empty(),
            });
        }
        let mut pairs: Vec<(End, End)> = starts
            .iter()
            .flat_map(|start| ends.iter().map(move |end| (*start, *end)))
            .collect();
        let apart = |pair: &(End, End)| distance(pair.0 .0, pair.1 .0);
        pairs.sort_by(|a, b| apart(a).total_cmp(&apart(b)));
        // The nearest pair first. Track beside a station can lead out into water
        // or a building there; then the next pair is tried.
        let trackside = starts[0].2.is_some() || ends[0].2.is_some();
        let tries = match within {
            _ if !trackside => 1,
            Some((bounds, _)) => pairs.len().min(bounds.tries),
            None => pairs.len(),
        };
        // A way the session would refuse, over track that is there for instance, is
        // none; but one that costs too much is the answer, and the session says so.
        let laid = |path: &BuildTrackPath| {
            let along = within.map_or(0.0, |(_, lines)| lines.length_along(&path.points));
            let checked = self.network.check_order(path, &world);
            along <= MOST_ON_TRACK && matches!(checked, Ok(()) | Err(Refusal::TooExpensive(_)))
        };
        let grid = &self.world.terrain;
        let lands = world.has_borders().then(|| {
            let open = |at: WorldPoint| world.no_rights(at).is_none();
            Lands::of(open, grid.cols, grid.rows)
        });
        let find = |start: &End, end: &End| -> Option<Route> {
            // Nothing is looked for behind a border that is closed all along.
            if lands.as_ref().is_some_and(|all| all.part(start.0, end.0)) {
                return None;
            }
            match within {
                None => route::find_route_between(&world, start.0, start.2, end.0, end.2),
                Some((bounds, lines)) => {
                    let ends = [(start.0, start.2), (end.0, end.2)];
                    route::find_route_within(&world, ends, lines, bounds)
                }
            }
        };
        let mut refused = None;
        let found = pairs[..tries].iter().find_map(|(start, end)| {
            // The lattice's corners become bends, where there is room.
            let route = find(start, end)?;
            let mut points = crate::curve::round(&route.points, start.2, end.2, &world);
            if within.is_some() {
                on_the_grid(&mut points);
            }
            points.extend(end.3);
            let path = BuildTrackPath {
                points,
                joins: [start.1, end.1],
            };
            if laid(&path) {
                return Some(path);
            }
            refused.get_or_insert(path);
            None
        });
        if within.is_some() {
            return found.ok_or(NoWay::NotFound);
        }
        // A way that takes rights the company has not is the answer too, where there
        // is no other: the session says which. The nearest pair decides.
        let abroad = || {
            let (start, end) = pairs.first()?;
            let way = route::find_route_with_rights;
            let mut points = way(&world, start.0, start.2, end.0, end.2)?.points;
            points.extend(end.3);
            Some(BuildTrackPath {
                points,
                joins: [start.1, end.1],
            })
        };
        // With none that would do, the nearest pair's: the session says why not.
        let path = found.or(refused).or_else(abroad);
        path.ok_or(NoWay::NotFound)
    }
}

/// The outlets of a station as ends of a way that joins its track.
fn joined(outlets: Vec<Outlet>) -> Vec<End> {
    let ends = outlets.into_iter();
    ends.map(|(at, join, out)| (at, Some(join), out, None))
        .collect()
}

/// The cells of the map the company has rights in, by which of them hang together. No way
/// that is looked for touches another cell, so it stays on the land it starts on.
struct Lands {
    cols: usize,
    /// By the cell, the number of its land; 0 without rights.
    land: Vec<u32>,
}

impl Lands {
    /// By whether the company has the rights at a place.
    fn of(has: impl Fn(WorldPoint) -> bool, cols: usize, rows: usize) -> Lands {
        let middle = |cell: usize| (cell as f64 + 0.5) * TERRAIN_CELL_UNITS;
        let open = |cell: usize| has([cell % cols, cell / cols].map(middle));
        const UNSEEN: u32 = u32::MAX;
        let cells = 0..cols * rows;
        let mut land: Vec<u32> = cells
            .map(|cell| if open(cell) { UNSEEN } else { 0 })
            .collect();
        let (mut count, mut next) = (0, Vec::new());
        for first in 0..land.len() {
            if land[first] != UNSEEN {
                continue;
            }
            count += 1;
            land[first] = count;
            next.push(first);
            while let Some(cell) = next.pop() {
                let (col, row) = (cell % cols, cell / cols);
                let beside = [
                    (col > 0).then(|| cell - 1),
                    (col + 1 < cols).then(|| cell + 1),
                    (row > 0).then(|| cell - cols),
                    (row + 1 < rows).then(|| cell + cols),
                ];
                for cell in beside.into_iter().flatten() {
                    if land[cell] == UNSEEN {
                        land[cell] = count;
                        next.push(cell);
                    }
                }
            }
        }
        Lands { cols, land }
    }

    /// Whether no way that keeps to the rights leads from a place to another. The last bit of
    /// one, of a step and a half at most, is judged apart, so an end counts as on every land
    /// as near as that.
    fn part(&self, from: WorldPoint, to: WorldPoint) -> bool {
        const NEAR: i64 = 2;
        let cell = |at: WorldPoint| at.map(|part| (part / TERRAIN_CELL_UNITS).floor() as i64);
        let land = |col: i64, row: i64| -> u32 {
            let (Ok(col), Ok(row)) = (usize::try_from(col), usize::try_from(row)) else {
                return 0;
            };
            if col >= self.cols {
                return 0;
            }
            self.land.get(row * self.cols + col).copied().unwrap_or(0)
        };
        let ([col, row], [to_col, to_row]) = (cell(from), cell(to));
        let own = land(col, row);
        let mut around = (-NEAR..=NEAR).flat_map(|x| (-NEAR..=NEAR).map(move |z| (x, z)));
        own != 0 && !around.any(|(x, z)| land(to_col + x, to_row + z) == own)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cells of a map: `.` is open, `#` closed.
    fn lands(map: &[&str]) -> Lands {
        let (cols, rows) = (map[0].len(), map.len());
        let has = |at: WorldPoint| {
            let [col, row] = at.map(|part| (part / TERRAIN_CELL_UNITS) as usize);
            map[row].as_bytes()[col] == b'.'
        };
        Lands::of(has, cols, rows)
    }

    fn cell(col: usize, row: usize) -> WorldPoint {
        [col, row].map(|cell| (cell as f64 + 0.3) * TERRAIN_CELL_UNITS)
    }

    #[test]
    fn a_closed_border_parts_two_lands_and_a_gap_joins_them() {
        let wall = ["....#....."; 5];
        assert!(lands(&wall).part(cell(0, 2), cell(9, 2)));
        assert!(!lands(&wall).part(cell(6, 0), cell(9, 4)));
        // The last bit of a way is judged apart, so it may lie behind the border.
        assert!(!lands(&wall).part(cell(0, 2), cell(5, 2)));
        assert!(lands(&wall).part(cell(0, 2), cell(6, 2)));
        let mut gap = wall;
        gap[4] = "..........";
        assert!(!lands(&gap).part(cell(0, 2), cell(9, 2)));
        // A step from cell to cell across a corner touches the two beside it.
        let corner = ["....######", "####......"];
        assert!(lands(&corner).part(cell(0, 0), cell(9, 1)));
        // What is not known is looked for.
        assert!(!lands(&wall).part(cell(4, 2), cell(9, 2)));
        assert!(!lands(&wall).part([-500.0, 0.0], cell(9, 2)));
    }
}
