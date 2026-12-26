//! The way between two stations that a line is planned on: from where the track of the one
//! can go on to where that of the other can. It is a planning aid like
//! [`crate::route`], and no order: the session judges what comes of it as any other path.

use super::Session;
use crate::laying::Laying;
use crate::route::{self, Bounds, Lines, Route};
use crate::track::{
    distance, BuildTrackPath, Join, Refusal, TargetKind, WorldPoint, MOST_ON_TRACK,
};

/// Where a station takes track: the point, the join a path there names, and the unit
/// direction track leads out of it, where that is fixed.
type Outlet = (WorldPoint, Join, Option<WorldPoint>);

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
        let world = self.track_world_for(laying);
        let (Some(a), Some(b)) = (self.stands_at(from), self.stands_at(to)) else {
            return Err(NoWay::NotFound);
        };
        let (starts, ends) = (self.outlets(from, b), self.outlets(to, a));
        if starts.is_empty() || ends.is_empty() {
            return Err(NoWay::Taken {
                first: starts.is_empty(),
            });
        }
        let mut pairs: Vec<(Outlet, Outlet)> = starts
            .iter()
            .flat_map(|start| ends.iter().map(move |end| (*start, *end)))
            .collect();
        let apart = |pair: &(Outlet, Outlet)| distance(pair.0 .0, pair.1 .0);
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
        let find = |start: &Outlet, end: &Outlet| -> Option<Route> {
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
            let path = BuildTrackPath {
                points,
                joins: [Some(start.1), Some(end.1)],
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
            let route = way(&world, start.0, start.2, end.0, end.2)?;
            Some(BuildTrackPath {
                points: route.points,
                joins: [Some(start.1), Some(end.1)],
            })
        };
        // With none that would do, the nearest pair's: the session says why not.
        let path = found.or(refused).or_else(abroad);
        path.ok_or(NoWay::NotFound)
    }
}
