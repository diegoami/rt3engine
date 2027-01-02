//! The way between two stations that a line is planned on: from where the track of the one
//! can go on to where that of the other can. It is a planning aid like
//! [`crate::route`], and no order: the session judges what comes of it as any other path.

use std::collections::BTreeSet;

use super::Session;
use crate::laying::Laying;
use crate::route::{self, Bounds, Lines, Route};
use crate::standing::Railway;
use crate::track::{
    distance, nearest_on_segment, shared, BuildTrackPath, Join, Refusal, TargetKind, TrackWorld,
    WorldPoint, MOST_ON_TRACK, TERRAIN_CELL_UNITS,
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

/// How a way to a place is looked for: for the line itself; the same from every end of either
/// station's track, for the cheapest of them, as a player wants it; or in haste, to compare
/// places by what the way there about costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Exact,
    Cheapest,
    Hasty,
}

/// An end of a line that is planned: a station that stands, or the two ends of a stretch where
/// one could.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WayEnd {
    Station(usize),
    Stretch([WorldPoint; 2]),
}

impl Look {
    /// A way found in haste costs at most about so many times as much as the cheapest.
    pub const HASTE: f64 = 1.5;

    fn bounds(self) -> Option<Bounds> {
        (self == Look::Hasty).then_some(Bounds {
            margin: 60,
            states: 40_000,
            tries: 2,
            haste: Look::HASTE,
        })
    }
}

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

/// A way between two stations over another company's line: what is to be laid for it, and what
/// that costs.
#[derive(Debug, Clone, PartialEq)]
pub struct OverOthers {
    pub company: u32,
    /// From either station to the line, but for one that hangs on it already.
    pub paths: Vec<BuildTrackPath>,
    pub cost: f64,
}

/// A way that joins two stations and may leave the company's own track anywhere: what is laid,
/// what that costs, and the way a train then has between the two.
#[derive(Debug, Clone, PartialEq)]
pub struct OverOwn {
    pub path: BuildTrackPath,
    pub cost: f64,
    /// How far a train goes from the one station to the other, in world units.
    pub length: f64,
    /// The points it passes.
    pub way: Vec<WorldPoint>,
}

/// Where a way of [`Session::way_over_own`] leads: to a station, by its id, or over a stretch
/// where none is yet, given by its two ends, where one is to be put.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Onto {
    Station(usize),
    Stretch([WorldPoint; 2]),
}

/// A place where new track can join the line of a station.
#[derive(Clone)]
struct Joint {
    at: WorldPoint,
    /// How far a train goes there from the station.
    away: f64,
    ends: Vec<End>,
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
        self.way_between_by([from, to], laying, Look::Exact)
    }

    /// The same, looked for as `look` says.
    pub fn way_between_by(
        &self,
        [from, to]: [usize; 2],
        laying: Laying,
        look: Look,
    ) -> Result<BuildTrackPath, NoWay> {
        let places = self.station_places();
        let chain = |id: usize| places.iter().find(|p| p.station == id).map(|p| p.chain);
        if chain(from).is_some() && chain(from) == chain(to) {
            return Err(NoWay::Joined);
        }
        let lines = Lines::new(std::iter::empty());
        let within = look.bounds().map(|bounds| (bounds, &lines));
        if look == Look::Cheapest {
            let (Some(a), Some(b)) = (self.stands_at(from), self.stands_at(to)) else {
                return Err(NoWay::NotFound);
            };
            let ends = [self.outlets(from, b), self.outlets(to, a)].map(joined);
            return self.look_everywhere(ends, laying);
        }
        self.look_for_a_way([from, to], laying, within)
    }

    /// The cheapest way between two stations of the company that uses another's line, in a game
    /// where track can join it. `None` where no line comes nearer to them than they are to each
    /// other. Like every way it is planned with: the session judges the orders.
    pub fn way_over_others(&self, stations: [usize; 2], laying: Laying) -> Option<OverOthers> {
        /// So many railways are looked at, those nearest to both stations first.
        const LOOKED_AT: usize = 2;
        if !self.shares_track() {
            return None;
        }
        let [Some(a), Some(b)] = stations.map(|id| self.stands_at(id)) else {
            return None;
        };
        let near = |railway: &Railway, at: WorldPoint| {
            let lines = railway.lines.iter();
            let away = lines.flat_map(|line| line.points().windows(2));
            away.map(|leg| distance(nearest_on_segment(at, leg[0], leg[1]), at))
                .fold(f64::INFINITY, f64::min)
        };
        let railways = self.others().iter().enumerate();
        let mut railways: Vec<(f64, usize, &Railway)> = railways
            .map(|(index, one)| (near(one, a) + near(one, b), index, one))
            .filter(|(away, ..)| *away < distance(a, b))
            .collect();
        railways.sort_by(|a, b| a.0.total_cmp(&b.0));
        let together = self.together();
        let parts = self.station_parts();
        let ways = railways.into_iter().take(LOOKED_AT);
        let ways = ways.filter_map(|(_, index, railway)| {
            let mut over = OverOthers {
                company: railway.company,
                paths: Vec::new(),
                cost: 0.0,
            };
            for id in stations {
                let part = parts.iter().find(|(station, _)| *station == id);
                if part.is_some_and(|(_, part)| together.others[index].contains(part)) {
                    continue;
                }
                let path = self.way_onto(id, railway, laying)?;
                over.cost += self.track_cost_for(&path.points, laying);
                over.paths.push(path);
            }
            Some(over)
        });
        ways.min_by(|a, b| a.cost.total_cmp(&b.cost))
    }

    /// The path from a station to where it can best join another company's line.
    fn way_onto(&self, id: usize, railway: &Railway, laying: Laying) -> Option<BuildTrackPath> {
        /// So far apart are the places on the line that are looked at, and so many of them.
        const STEP: f64 = 3.0 * TERRAIN_CELL_UNITS;
        const COUNT: usize = 2;
        let from = self.stands_at(id)?;
        let world = self.track_world_for(laying);
        let mut places: Vec<WorldPoint> = Vec::new();
        for leg in railway
            .lines
            .iter()
            .flat_map(|line| line.points().windows(2))
        {
            let count = (distance(leg[0], leg[1]) / STEP).ceil().max(1.0) as usize;
            places.push(nearest_on_segment(from, leg[0], leg[1]));
            places.extend((0..count).map(|nth| {
                let part = (nth as f64 + 0.5) / count as f64;
                [0, 1].map(|axis| leg[0][axis] + (leg[1][axis] - leg[0][axis]) * part)
            }));
        }
        places.sort_by(|a, b| distance(*a, from).total_cmp(&distance(*b, from)));
        let mut kept: Vec<WorldPoint> = Vec::new();
        for at in places {
            if kept.len() < COUNT && kept.iter().all(|one| distance(*one, at) >= STEP) {
                kept.push(at);
            }
        }
        let ends = kept.into_iter().flat_map(|near| {
            let joint = shared::joint_near(&world, near, 1.0);
            let joint = joint
                .filter(|(_, join)| matches!(join, Join::Another { company } if *company == railway.company));
            joint.into_iter().flat_map(|(at, join)| {
                let ways = shared::ways(&world, railway.company, at).into_iter();
                ways.map(move |way| (at, Some(join), Some(way), None))
            })
        });
        let ends: Vec<End> = ends.collect();
        let toward = ends.first()?.0;
        let starts = joined(self.outlets(id, toward));
        let path = self.look_everywhere([starts, ends], laying).ok()?;
        let checked = self.network.check_order(&path, &world);
        matches!(checked, Ok(()) | Err(Refusal::TooExpensive(_))).then_some(path)
    }

    /// The cheapest way between any end of the one and any of the other. The nearest two can
    /// lead over a river and back, where the others keep to one bank. But a line that is a
    /// little cheaper to lay and leaves from farther off makes every trip longer: it has to
    /// save a fifth. The search ends with a way that is hardly longer than a straight line on
    /// dry land.
    fn look_everywhere(
        &self,
        [starts, ends]: [Vec<End>; 2],
        laying: Laying,
    ) -> Result<BuildTrackPath, NoWay> {
        const GOOD: f64 = 1.25;
        const SAVES: f64 = 0.8;
        let world = self.track_world_for(laying);
        let straight = |a: &End, b: &End| distance(a.0, b.0);
        let mut pairs: Vec<[End; 2]> = (starts.iter())
            .flat_map(|start| ends.iter().map(move |end| [*start, *end]))
            .collect();
        pairs.sort_by(|a, b| straight(&a[0], &a[1]).total_cmp(&straight(&b[0], &b[1])));
        let mut cheapest: Option<(f64, BuildTrackPath)> = None;
        for [start, end] in pairs {
            let one = self.look_between([vec![start], vec![end]], laying, None, false);
            let Ok(path) = one else {
                continue;
            };
            let checked = self.network.check_order(&path, &world);
            if !matches!(checked, Ok(()) | Err(Refusal::TooExpensive(_))) {
                continue;
            }
            let long: f64 = (path.points.windows(2))
                .map(|leg| distance(leg[0], leg[1]))
                .sum();
            // So much dry track costs as much as the way does.
            let worth = match world.funds {
                Some(funds) if funds.track_per_unit > 0.0 => {
                    self.track_cost_for(&path.points, laying) / funds.track_per_unit
                }
                _ => long,
            };
            if cheapest
                .as_ref()
                .is_none_or(|(least, _)| worth < SAVES * least)
            {
                cheapest = Some((worth, path));
            }
            if worth <= GOOD * straight(&start, &end) {
                break;
            }
        }
        match cheapest {
            Some((_, path)) => Ok(path),
            // The reason why there is none is that of the nearest two.
            None => self.look_between([starts, ends], laying, None, true),
        }
    }

    /// The path from where the track of station `from` can go on to a stretch where no station
    /// is yet, given by its two ends, and over the whole of it: a station can be put on the
    /// stretch then. The path ends open.
    pub fn way_to_stretch(
        &self,
        from: usize,
        stretch: [WorldPoint; 2],
        laying: Laying,
        look: Look,
    ) -> Result<BuildTrackPath, NoWay> {
        let lines = Lines::new(std::iter::empty());
        let within = look.bounds().map(|bounds| (bounds, &lines));
        let [a, b] = stretch;
        let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let starts = joined(self.outlets(from, middle));
        let ends = open_ends(stretch)?;
        let usual = self.look_between([starts, ends.clone()], laying, within, true);
        if usual.is_ok() {
            return usual;
        }
        // Its ends may be shut in by houses: then track leaves the line further out.
        let further = joined(self.branches_further(from, middle));
        match further.is_empty() {
            true => usual,
            false => self.look_between([further, ends], laying, within, true),
        }
    }

    /// Places on the line station `id` is on where track can branch off, either way, those
    /// nearer to `toward` first: a few, well apart from each other.
    fn branches_further(&self, id: usize, toward: WorldPoint) -> Vec<Outlet> {
        /// So far apart are those that are looked at, and those that are given.
        const STEP: f64 = 4.0 * TERRAIN_CELL_UNITS;
        const COUNT: usize = 4;
        let places = self.station_places();
        let Some(place) = places.iter().find(|place| place.station == id) else {
            return Vec::new();
        };
        let chain = &self.chains()[place.chain];
        let paths: BTreeSet<usize> = (chain.lines.iter())
            .flat_map(|line| line.paths.iter().copied())
            .collect();
        let mut found: Vec<(WorldPoint, Join)> = Vec::new();
        for path in paths {
            for leg in self.network.paths()[path].windows(2) {
                let count = (distance(leg[0], leg[1]) / STEP).ceil().max(1.0) as usize;
                for nth in 0..count {
                    let part = (nth as f64 + 0.5) / count as f64;
                    let at = [0, 1].map(|axis| leg[0][axis] + (leg[1][axis] - leg[0][axis]) * part);
                    found.extend(self.network.branch_nearest(std::iter::once(path), at));
                }
            }
        }
        found.sort_by(|a, b| distance(a.0, toward).total_cmp(&distance(b.0, toward)));
        let mut kept: Vec<(WorldPoint, Join)> = Vec::new();
        for (at, join) in found {
            let apart = |one: &(WorldPoint, Join)| distance(one.0, at) >= STEP;
            if kept.len() < COUNT && kept.iter().all(apart) {
                kept.push((at, join));
            }
        }
        let ways = kept.into_iter().filter_map(|(at, join)| {
            let Join::Branch { path } = join else {
                return None;
            };
            let ways = self.network.branch_ways(path, at);
            Some(ways.map(|way| (at, join, Some(way))))
        });
        ways.flatten().collect()
    }

    /// The way from one place to each of several that lie together, looked for in haste and with
    /// one search outward for them all: `None` for those to which there is none, or only one that
    /// costs much more than that to the others. What [`Session::way_between_by`],
    /// [`Session::way_to_stretch`] and [`Session::way_between_stretches`] find with
    /// [`Look::Hasty`] one by one, but it gives up only where the map ends.
    pub fn ways_to_places(
        &self,
        from: WayEnd,
        to: &[WayEnd],
        laying: Laying,
    ) -> Vec<Option<BuildTrackPath>> {
        /// So many ends of the track it starts from are tried, the nearest first.
        const TRIES: usize = 2;
        const MARGIN: i64 = 60;
        let world = self.track_world_for(laying);
        let places = self.station_places();
        let chain = |place: WayEnd| match place {
            WayEnd::Station(id) => places.iter().find(|p| p.station == id).map(|p| p.chain),
            WayEnd::Stretch(_) => None,
        };
        let joined_already = |one: WayEnd| chain(one).is_some() && chain(one) == chain(from);
        let middle = |place: WayEnd| match place {
            WayEnd::Station(id) => self.stands_at(id),
            WayEnd::Stretch([a, b]) => Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]),
        };
        let none = || vec![None; to.len()];
        let (Some(here), Some(there)) = (middle(from), to.first().and_then(|one| middle(*one)))
        else {
            return none();
        };
        let ends_of = |place: WayEnd, toward: WorldPoint, further: bool| match place {
            WayEnd::Station(id) if further => joined(self.branches_further(id, toward)),
            WayEnd::Station(id) => joined(self.outlets(id, toward)),
            WayEnd::Stretch(stretch) => open_ends(stretch).unwrap_or_default(),
        };
        let grid = &self.world.terrain;
        let lands = world.has_borders().then(|| {
            let open = |at: WorldPoint| world.no_rights(at).is_none();
            Lands::of(open, grid.cols, grid.rows)
        });
        let look = |further: bool| {
            let mut starts = ends_of(from, there, further);
            let ends = to
                .iter()
                .enumerate()
                .filter(|(_, one)| !joined_already(**one));
            let ends: Vec<(usize, End)> = ends
                .flat_map(|(nth, one)| {
                    let ends = ends_of(*one, here, further).into_iter();
                    ends.map(move |end| (nth, end))
                })
                .collect();
            let near = |start: &End| {
                let all = ends.iter().map(|(_, end)| distance(start.0, end.0));
                all.fold(f64::INFINITY, f64::min)
            };
            starts.sort_by(|a, b| near(a).total_cmp(&near(b)));
            for start in starts.iter().take(TRIES) {
                let apart = |end: &End| {
                    let lands = lands.as_ref();
                    lands.is_some_and(|all| all.part(start.0, end.0))
                };
                let ends: Vec<&(usize, End)> = ends.iter().filter(|(_, end)| !apart(end)).collect();
                if ends.is_empty() {
                    continue;
                }
                let goals: Vec<_> = ends.iter().map(|(_, end)| (end.0, end.2)).collect();
                let limits = (MARGIN, Look::HASTE);
                let routes = route::find_routes_to(&world, (start.0, start.2), &goals, limits);
                let mut found: Vec<Option<(f64, BuildTrackPath)>> = vec![None; to.len()];
                for ((nth, end), route) in ends.into_iter().zip(routes) {
                    let Some(route) = route else { continue };
                    let mut points = crate::curve::round(&route.points, start.2, end.2, &world);
                    on_the_grid(&mut points);
                    points.extend(end.3);
                    points.splice(0..0, start.3);
                    let joins = [start.1, end.1];
                    let path = BuildTrackPath { points, joins };
                    let checked = self.network.check_order(&path, &world);
                    let planned = joins == [None, None] && checked == Err(Refusal::Unconnected);
                    if !planned && !matches!(checked, Ok(()) | Err(Refusal::TooExpensive(_))) {
                        continue;
                    }
                    let cost = self.track_cost_for(&path.points, laying);
                    if found[*nth].as_ref().is_none_or(|(least, _)| cost < *least) {
                        found[*nth] = Some((cost, path));
                    }
                }
                if found.iter().any(Option::is_some) {
                    return Some(found.into_iter().map(|one| Some(one?.1)).collect());
                }
            }
            None
        };
        // Its ends may be shut in by houses: then track leaves the line further out.
        let stations = std::iter::once(&from).chain(to);
        let stations = stations.filter(|one| matches!(one, WayEnd::Station(_)));
        let further = stations.count() == 1;
        look(false)
            .or_else(|| further.then(|| look(true)).flatten())
            .unwrap_or_else(none)
    }

    /// The path between two stretches where no stations are yet, over the whole of both: what
    /// a line would be if stations stood there. It joins nothing, and is to be planned with
    /// and not to be ordered.
    pub fn way_between_stretches(
        &self,
        stretches: [[WorldPoint; 2]; 2],
        laying: Laying,
        look: Look,
    ) -> Result<BuildTrackPath, NoWay> {
        let [from, to] = stretches;
        let lines = Lines::new(std::iter::empty());
        let within = look.bounds().map(|bounds| (bounds, &lines));
        self.look_between([open_ends(from)?, open_ends(to)?], laying, within, true)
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

    /// The way from a station that is worth most, where the new track may leave the
    /// track that either end is on already at any place. `worth` says what a way is worth by its
    /// price, by how far a train then goes and by the points it passes; before a way is looked
    /// for it is asked with no points, by the straight line. The way of
    /// [`Session::way_between`] or [`Session::way_to_stretch`] is always among those that are compared. Like every way it is
    /// planned with: it is no order, and the session judges the one that comes of it.
    pub fn way_over_own(
        &self,
        from: usize,
        to: Onto,
        laying: Laying,
        worth: &dyn Fn(f64, f64, &[WorldPoint]) -> f64,
    ) -> Option<OverOwn> {
        /// So many places are looked at in haste, and so many of those exactly.
        const LOOKED_AT: usize = 6;
        const EXACT: usize = 2;
        const APART: f64 = 4.0 * TERRAIN_CELL_UNITS;
        let usual = match to {
            Onto::Station(to) => self.way_between(from, to, laying),
            Onto::Stretch(stretch) => self.way_to_stretch(from, stretch, laying, Look::Exact),
        };
        if usual == Err(NoWay::Joined) {
            return None;
        }
        let tried = |path: BuildTrackPath| self.tried_way(from, to, path, laying);
        let mut best: Option<(f64, OverOwn)> = None;
        let mut weigh = |one: OverOwn| {
            let value = worth(one.cost, one.length, &one.way);
            if best.as_ref().is_none_or(|(most, _)| value > *most) {
                best = Some((value, one));
            }
        };
        if let Some(one) = usual.ok().and_then(tried) {
            weigh(one);
        }
        let there = match to {
            Onto::Station(to) => self.joints(to),
            Onto::Stretch([a, b]) => vec![Joint {
                at: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
                away: 0.0,
                ends: open_ends([a, b]).ok()?,
            }],
        };
        let joints = [self.joints(from), there];
        let price = self.track_per_unit();
        let mut pairs: Vec<(f64, &Joint, &Joint)> = Vec::new();
        for a in &joints[0] {
            for b in &joints[1] {
                let gap = distance(a.at, b.at);
                pairs.push((worth(gap * price, a.away + gap + b.away, &[]), a, b));
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut kept: Vec<(&Joint, &Joint)> = Vec::new();
        for (_, a, b) in pairs {
            let near = |one: &(&Joint, &Joint)| {
                distance(one.0.at, a.at) < APART && distance(one.1.at, b.at) < APART
            };
            if !kept.iter().any(near) {
                kept.push((a, b));
            }
            if kept.len() == LOOKED_AT {
                break;
            }
        }
        let lines = Lines::new(std::iter::empty());
        let bounds = Look::Hasty
            .bounds()
            .map(|bounds| Bounds { tries: 4, ..bounds });
        let hasty = kept.into_iter().filter_map(|(a, b)| {
            let ends = [a.ends.clone(), b.ends.clone()];
            let within = bounds.map(|bounds| (bounds, &lines));
            let path = self
                .look_between(ends.clone(), laying, within, false)
                .ok()?;
            let one = tried(path)?;
            Some((worth(one.cost, one.length, &one.way), ends))
        });
        let mut hasty: Vec<(f64, [Vec<End>; 2])> = hasty.collect();
        hasty.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, ends) in hasty.into_iter().take(EXACT) {
            let path = self.look_between(ends, laying, None, false);
            if let Some(one) = path.ok().and_then(tried) {
                weigh(one);
            }
        }
        best.map(|(_, one)| one)
    }

    /// What comes of a path from a station, on a copy of the track. `None` where the
    /// session would refuse it for more than its price, or no train could go.
    fn tried_way(
        &self,
        from: usize,
        to: Onto,
        path: BuildTrackPath,
        laying: Laying,
    ) -> Option<OverOwn> {
        let world = self.track_world_for(laying);
        let checked = self.network.check_order(&path, &world);
        if !matches!(checked, Ok(()) | Err(Refusal::TooExpensive(_))) {
            return None;
        }
        let mut network = self.network.clone();
        network.record_laid(&path, crate::track::Laid::of(&path.points, &world));
        let rails = super::Rails {
            network: &network,
            ..self.rails()
        };
        let chains = rails.chains();
        let places = rails.places(&chains);
        let place = |id: usize| places.iter().find(|place| place.station == id);
        let a = place(from)?;
        let chain = &chains[a.chain];
        let end = match to {
            Onto::Station(to) => place(to).filter(|b| b.chain == a.chain)?.point,
            Onto::Stretch(_) => {
                let last = *path.points.last()?;
                chain.points.iter().position(|(_, at)| *at == last)?
            }
        };
        let way = chain.way(a.point, end)?;
        let way: Vec<WorldPoint> = way.into_iter().map(|at| chain.points[at].1).collect();
        let length = way.windows(2).map(|leg| distance(leg[0], leg[1])).sum();
        Some(OverOwn {
            cost: self.track_cost_for(&path.points, laying),
            path,
            length,
            way,
        })
    }

    /// Where new track can join the line station `id` is on: its free ends, and places along
    /// it where track can branch off.
    fn joints(&self, id: usize) -> Vec<Joint> {
        const STEP: f64 = 4.0 * TERRAIN_CELL_UNITS;
        let places = self.station_places();
        let Some(place) = places.iter().find(|place| place.station == id) else {
            let own = self.stands_at(id);
            let outlets = own.map_or_else(Vec::new, |at| self.outlets(id, at));
            let one = |outlet: Outlet| Joint {
                at: outlet.0,
                away: own.map_or(0.0, |at| distance(at, outlet.0)),
                ends: joined(vec![outlet]),
            };
            return outlets.into_iter().map(one).collect();
        };
        let chain = &self.chains()[place.chain];
        let away = chain.away_from(place.point);
        // How far it is to a place on the line, from the nearer ends of its leg.
        let far = |at: WorldPoint| {
            let near = chain.points.iter().zip(&away);
            let legs = near.map(|((_, point), away)| (distance(*point, at), away));
            let nearest = legs.min_by(|a, b| a.0.total_cmp(&b.0));
            nearest.map_or(f64::INFINITY, |(gap, away)| gap + away)
        };
        let mut found: Vec<Joint> = Vec::new();
        for (at, join, out) in self.line_ends(id) {
            found.push(Joint {
                at,
                away: far(at),
                ends: joined(vec![(at, join, Some(out))]),
            });
        }
        let paths: BTreeSet<usize> = (chain.lines.iter())
            .flat_map(|line| line.paths.iter().copied())
            .collect();
        for path in paths {
            let mut last: Option<WorldPoint> = None;
            for leg in self.network.paths()[path].windows(2) {
                let count = (distance(leg[0], leg[1]) / STEP).ceil().max(1.0) as usize;
                for nth in 0..count {
                    let part = (nth as f64 + 0.5) / count as f64;
                    let at = [0, 1].map(|axis| leg[0][axis] + (leg[1][axis] - leg[0][axis]) * part);
                    if last.is_some_and(|last| distance(last, at) < STEP) {
                        continue;
                    }
                    let branch = self.network.branch_nearest(std::iter::once(path), at);
                    let Some((at, join @ Join::Branch { path })) = branch else {
                        continue;
                    };
                    last = Some(at);
                    let ways = self.network.branch_ways(path, at);
                    found.push(Joint {
                        at,
                        away: far(at),
                        ends: joined(ways.map(|way| (at, join, Some(way))).to_vec()),
                    });
                }
            }
        }
        found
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
        self.look_between(ends.map(joined), laying, within, true)
    }

    fn look_between(
        &self,
        [starts, ends]: [Vec<End>; 2],
        laying: Laying,
        within: Option<(Bounds, &Lines)>,
        last: bool,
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
            let planned = path.joins == [None, None] && checked == Err(Refusal::Unconnected);
            let can = planned || matches!(checked, Ok(()) | Err(Refusal::TooExpensive(_)));
            along <= MOST_ON_TRACK && can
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
        let whole = |mut points: Vec<WorldPoint>, start: &End, end: &End| {
            points.extend(end.3);
            points.splice(0..0, start.3);
            BuildTrackPath {
                points,
                joins: [start.1, end.1],
            }
        };
        let mut refused = None;
        let mut over_houses = Vec::new();
        let found = pairs[..tries].iter().find_map(|(start, end)| {
            // The lattice's corners become bends, where there is room.
            let route = find(start, end)?;
            let mut points = crate::curve::round(&route.points, start.2, end.2, &world);
            if within.is_some() {
                on_the_grid(&mut points);
            }
            let path = whole(points, start, end);
            if laid(&path) {
                return Some(path);
            }
            let checked = self.network.check_order(&path, &world);
            if matches!(checked, Err(Refusal::CrossesFootprint { .. })) {
                over_houses.push((route.points, start, end));
            }
            refused.get_or_insert(path);
            None
        });
        if within.is_some() {
            return found.ok_or(NoWay::NotFound);
        }
        // Where a bend alone runs over a house, a sharper one may do. Asked for only when
        // all else is refused, so that no way that could be laid comes out differently.
        let sharper = || {
            let mut ways = over_houses.iter().filter(|_| last);
            ways.find_map(|(points, start, end)| {
                let points = crate::curve::round_strictly(points, start.2, end.2, &world);
                Some(whole(points, start, end)).filter(laid)
            })
        };
        let found = found.or_else(sharper);
        // A way that takes rights the company has not is the answer too, where there
        // is no other: the session says which. The nearest pair decides.
        let abroad = || {
            let (start, end) = pairs.first()?;
            let way = route::find_route_with_rights;
            let points = way(&world, start.0, start.2, end.0, end.2)?.points;
            Some(whole(points, start, end))
        };
        // With none that would do, the nearest pair's: the session says why not.
        let path = found.or(refused).or_else(abroad);
        path.ok_or(NoWay::NotFound)
    }
}

/// Both ends of a stretch where no station is yet: a way comes in at the one and goes on to
/// the other.
fn open_ends([a, b]: [WorldPoint; 2]) -> Result<Vec<End>, NoWay> {
    let length = distance(a, b);
    if length <= 0.0 {
        return Err(NoWay::NotFound);
    }
    let end = |at: WorldPoint, on: WorldPoint| -> End {
        let out = [(at[0] - on[0]) / length, (at[1] - on[1]) / length];
        (at, None, Some(out), Some(on))
    };
    Ok(vec![end(a, b), end(b, a)])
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
