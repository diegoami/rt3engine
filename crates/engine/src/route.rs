//! A declared route search (milestone 10, claim C6): a path between two
//! points over the session's own terrain that the declared track rules
//! accept, found on a lattice with an A* search.
//!
//! It is a planning aid, not a game rule: it plays no part in any order, and
//! the session judges the path it returns as it judges any other. The
//! lattice, the costs and the extra care taken are declared here:
//!
//! - vertices lie [`ROUTE_STEP`] world units apart (one terrain cell) in the
//!   eight directions of the compass, so every turn is 0° or 45°, within
//!   [`crate::track::MAX_TURN_DEGREES`];
//! - every vertex and every segment's midpoint lies on the map and out of
//!   water, which is stricter than the track rules (they judge the ends);
//! - a segment crosses no building or station footprint;
//! - the grade is no rule, but it costs: a segment costs its length times
//!   `1 + 20 × grade`, so the search prefers gentle ground and takes steep
//!   ground only where the way round is long. In a game with the original's prices
//!   ([`crate::pieces`]) a segment costs about its price instead, which rises
//!   with its climb, with the slope across it and with trees;
//! - in a game with bridges ([`crate::bridge`]) a segment may also run
//!   straight over water, from the last vertex before it to the first after
//!   it. There its water costs as much more than track as its price does. A
//!   way with a bridge is taken only where there is none over land, or where
//!   that has the higher price;
//! - in a game with territories ([`crate::territory`]) no segment touches a
//!   cell the company has no rights in, so a way goes round a closed country
//!   or is not found; then [`find_route_with_rights`] has the way the company
//!   would need them for.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::bridge::{self, bridges};
use crate::laying::{Crossing, Deck, Laying};
use crate::pieces::{self, Factors};
use crate::prices::{Funds, TRACK_PER_UNIT};
use crate::track::{
    distance, is_built_over, segment_crosses_polygon, steepest_grade, turn_degrees,
    validate_prefix, Footprint, SnapTarget, TrackWorld, WorldPoint, MAX_TURN_DEGREES,
    TERRAIN_CELL_UNITS,
};

/// Declared: the distance between lattice vertices, in world units.
pub const ROUTE_STEP: f64 = TERRAIN_CELL_UNITS;

/// Declared: how much a unit of grade adds to a segment's cost.
pub const GRADE_COST: f64 = 20.0;

/// Declared: how much more a second search for a way over water makes of
/// each bridge: about what hills make of land.
const RELUCTANCE: f64 = 4.0;

/// How far beyond the box of the two ends the search may go, in lattice
/// steps.
const MARGIN: i64 = 60;
/// The same for a way that avoids a bridge found so: a strait can lie far to
/// the side.
const WIDE_MARGIN: i64 = 150;

/// How much a search may look at, for one that is made while the clock runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// How far beyond the box of the two ends it goes, in lattice steps.
    pub margin: i64,
    /// The most states it takes up; then there is no route.
    pub states: usize,
    /// The most pairs of ends it is tried between.
    pub tries: usize,
    /// How much it makes for its end: 1 finds the cheapest way, more a way that costs at most
    /// so many times as much, and looks at much less for it.
    pub haste: f64,
}

/// A route found: its vertices from the start to the end, with collinear
/// vertices removed, and what it measures.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub points: Vec<WorldPoint>,
    /// The length of the polyline, in world units.
    pub length: f64,
    /// The steepest grade of any of its segments, as the track model
    /// measures it (rise over run, unsigned).
    pub steepest_grade: f64,
}

const DIRECTIONS: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// A state: a lattice vertex and the direction it was entered in.
#[derive(Clone, Copy, PartialEq)]
struct Entry {
    cost: f64,
    state: usize,
}

impl Eq for Entry {}

impl Ord for Entry {
    fn cmp(&self, other: &Entry) -> Ordering {
        // A min-heap on the estimated cost.
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.state.cmp(&self.state))
    }
}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Entry) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The footprints by the terrain cells their boxes touch, for the crossing
/// test of one segment.
struct Obstacles {
    footprints: Vec<Footprint>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Obstacles {
    fn new(footprints: Vec<Footprint>) -> Obstacles {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, footprint) in footprints.iter().enumerate() {
            let (low, high) = bounds(footprint.polygon.iter().copied());
            for cell in cells_of(low, high) {
                cells.entry(cell).or_default().push(index);
            }
        }
        Obstacles { footprints, cells }
    }

    fn crossed(&self, a: WorldPoint, b: WorldPoint) -> bool {
        let (low, high) = bounds([a, b].into_iter());
        let mut seen: Vec<usize> = Vec::new();
        for cell in cells_of(low, high) {
            for &index in self.cells.get(&cell).into_iter().flatten() {
                if !seen.contains(&index) {
                    seen.push(index);
                    if segment_crosses_polygon(a, b, &self.footprints[index].polygon) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn bounds(points: impl Iterator<Item = WorldPoint>) -> (WorldPoint, WorldPoint) {
    points.fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |(low, high), p| {
            (
                [low[0].min(p[0]), low[1].min(p[1])],
                [high[0].max(p[0]), high[1].max(p[1])],
            )
        },
    )
}

fn cells_of(low: WorldPoint, high: WorldPoint) -> impl Iterator<Item = (i64, i64)> {
    let cell = |value: f64| (value / TERRAIN_CELL_UNITS).floor() as i64;
    let (x0, x1, z0, z1) = (cell(low[0]), cell(high[0]), cell(low[1]), cell(high[1]));
    (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
}

/// Whether the angle between two compass directions, given by index, is at
/// most [`MAX_TURN_DEGREES`].
fn turn_allowed(a: usize, b: usize) -> bool {
    let difference = (a + 8 - b) % 8;
    f64::from(difference.min(8 - difference) as u32) * 45.0 <= MAX_TURN_DEGREES
}

/// The turn at `here` between the compass direction `d` this vertex was
/// entered in and the last segment to `to`, in degrees, as the track rules
/// measure it. The nearest compass index is not the turn: a last segment
/// a little more than 45 degrees off the incoming direction rounds to the
/// next compass step, and the session refuses the path as `TooSharp`
/// (#323).
fn last_turn(d: usize, here: WorldPoint, to: WorldPoint, grain: f64) -> f64 {
    let (di, dj) = DIRECTIONS[d];
    let previous = [here[0] - di as f64 * grain, here[1] - dj as f64 * grain];
    turn_degrees(previous, here, to)
}

/// A polyline without the vertices in the middle of a straight run.
fn simplify(points: &[WorldPoint]) -> Vec<WorldPoint> {
    let mut simple: Vec<WorldPoint> = vec![points[0]];
    for window in points.windows(3) {
        let (a, b, c) = (window[0], window[1], window[2]);
        let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cross.abs() > 1e-6 {
            simple.push(b);
        }
    }
    simple.push(*points.last().expect("a route has points"));
    simple
}

/// Finds a route from `from` to `to`, or `None` when the lattice has none
/// within the margin. `from` is a lattice vertex; the route ends exactly at
/// `to`, the last segment being the one segment of the route that need not
/// lie on a compass direction (its turn is still within the limit).
pub fn find_route(world: &dyn TrackWorld, from: WorldPoint, to: WorldPoint) -> Option<Route> {
    find_route_between(world, from, None, to, None)
}

/// As [`find_route`], running on from track at its ends: `leaving` is the
/// unit direction that leads out of the track at `from`, `meeting` the one
/// that leads out of the track at `to`. The route turns at most
/// [`MAX_TURN_DEGREES`] from each.
pub fn find_route_between(
    world: &dyn TrackWorld,
    from: WorldPoint,
    leaving: Option<WorldPoint>,
    to: WorldPoint,
    meeting: Option<WorldPoint>,
) -> Option<Route> {
    // No way leads into a territory without rights, however long it is.
    if [from, to].iter().any(|at| world.no_rights(*at).is_some()) {
        return None;
    }
    let mut known = Known::default();
    let mut find = |over: Over, margin: i64| {
        let ends = [(from, leaving), (to, meeting)];
        search(world, ends, over, (margin, usize::MAX, 1.0), &mut known)
    };
    if world.bridge_year().is_none() {
        return find(Over::Land { longest: f64::MAX }, MARGIN);
    }
    let first = find(Over::Water { weight: 1.0 }, MARGIN);
    if let Some(route) = &first {
        if bridges(&route.points, world).is_empty() {
            return first;
        }
    }
    // The search weighs grades and the company pays for none, so a wide water
    // can look shorter than hills that cost less. Of the ways found the
    // cheapest is taken, one over land at an equal price.
    let rates = rates(world);
    let price = |route: &Route| bridge::cost(&route.points, &rates, world);
    let longest = first
        .as_ref()
        .map_or(f64::MAX, |route| price(route) / rates.track_per_unit);
    let mut over_land = find(Over::Land { longest }, MARGIN);
    let mut margin = MARGIN;
    if over_land.is_none() {
        margin = WIDE_MARGIN;
        over_land = find(Over::Land { longest }, margin);
    }
    let narrower = find(Over::Water { weight: RELUCTANCE }, margin);
    let cheapest = [over_land, narrower, first]
        .into_iter()
        .flatten()
        .min_by(|a, b| price(a).total_cmp(&price(b)));
    if cheapest.is_some() || !world.has_obstacles() {
        return cheapest;
    }
    // Between the houses of a town the gaps can be narrower than a step.
    let mut known = Known {
        grain: ROUTE_STEP / 2.0,
        ..Known::default()
    };
    let ends = [(from, leaving), (to, meeting)];
    let over = Over::Water { weight: 1.0 };
    search(world, ends, over, (MARGIN, usize::MAX, 1.0), &mut known)
}

/// A route as [`find_route_between`] finds one, by a single search within `bounds`: over
/// water where that costs less than the way round, by the search's own costs, and beside the
/// `lines` that are there only where there is no other way. `None` too where the bounds end
/// it.
pub fn find_route_within(
    world: &dyn TrackWorld,
    ends: [(WorldPoint, Option<WorldPoint>); 2],
    lines: &Lines,
    bounds: Bounds,
) -> Option<Route> {
    if ends.iter().any(|end| world.no_rights(end.0).is_some()) {
        return None;
    }
    let over = match world.bridge_year() {
        None => Over::Land { longest: f64::MAX },
        Some(_) => Over::Water { weight: 1.0 },
    };
    let limits = (bounds.margin, bounds.states, bounds.haste);
    let mut known = Known {
        lines: Some(lines),
        ..Known::default()
    };
    search(world, ends, over, limits, &mut known)
}

/// The ways from one place to several that lie together, such as the places for a station of a
/// town, by a single search that `haste` and `margin` say as [`Bounds`] does, with no bound to
/// its states. Each way costs at most about `haste` times as much as the cheapest there is. Once
/// one is found, the search goes on only for as much more as a way on level ground from the one
/// end of them all to the other would cost: a place that is so much dearer to come to has
/// `None`, as one has that no way leads to.
pub fn find_routes_to(
    world: &dyn TrackWorld,
    from: (WorldPoint, Option<WorldPoint>),
    to: &[(WorldPoint, Option<WorldPoint>)],
    (margin, haste): (i64, f64),
) -> Vec<Option<Route>> {
    if world.no_rights(from.0).is_some() {
        return vec![None; to.len()];
    }
    let over = match world.bridge_year() {
        None => Over::Land { longest: f64::MAX },
        Some(_) => Over::Water { weight: 1.0 },
    };
    let limits = (margin, usize::MAX, haste);
    search_all(world, from, to, over, limits, &mut Known::default())
}

/// The lines that are there, by the terrain cells they run through, for a search that keeps
/// off them.
pub struct Lines {
    legs: Vec<[WorldPoint; 2]>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Lines {
    /// So near a line, in world units, is beside it: about two beds.
    pub const BESIDE: f64 = 12.0;
    /// How much more a step along a line costs than one in the open.
    const DEARER: f64 = 6.0;

    pub fn new<'a>(lines: impl Iterator<Item = &'a [WorldPoint]>) -> Lines {
        let legs = lines.flat_map(|line| line.windows(2).map(|leg| [leg[0], leg[1]]));
        let legs: Vec<[WorldPoint; 2]> = legs.collect();
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, leg) in legs.iter().enumerate() {
            let (low, high) = bounds(leg.iter().copied());
            let low = low.map(|part| part - Lines::BESIDE);
            let high = high.map(|part| part + Lines::BESIDE);
            for cell in cells_of(low, high) {
                cells.entry(cell).or_default().push(index);
            }
        }
        Lines { legs, cells }
    }

    /// Whether a place is beside a line.
    fn has(&self, at: WorldPoint) -> bool {
        let cell = at.map(|part| (part / TERRAIN_CELL_UNITS).floor() as i64);
        let near = self.cells.get(&(cell[0], cell[1])).into_iter().flatten();
        near.map(|index| self.legs[*index])
            .any(|[a, b]| distance(crate::track::nearest_on_segment(at, a, b), at) < Lines::BESIDE)
    }

    /// Whether the way from one place to another runs along a line, and does not only cross
    /// it.
    fn along(&self, a: WorldPoint, b: WorldPoint) -> bool {
        let at = |part: f64| [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part];
        [0.25, 0.75].iter().all(|part| self.has(at(*part)))
    }

    /// How much of a path runs along them, in world units.
    pub fn length_along(&self, points: &[WorldPoint]) -> f64 {
        /// It is looked at this often.
        const STEP: f64 = 30.0;
        let legs = points.windows(2).map(|leg| {
            let (a, b) = (leg[0], leg[1]);
            let length = distance(a, b);
            let count = (length / STEP).ceil().max(1.0) as usize;
            let at = |step: usize| {
                let part = step as f64 / count as f64;
                [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
            };
            let along = (0..count).filter(|step| self.along(at(*step), at(step + 1)));
            along.count() as f64 * length / count as f64
        });
        legs.sum()
    }
}

/// The way [`find_route_between`] would find if the company had every right, for
/// two points it finds none between. The session refuses it, and says which
/// right is missing. `None` in a world where none is.
pub fn find_route_with_rights(
    world: &dyn TrackWorld,
    from: WorldPoint,
    leaving: Option<WorldPoint>,
    to: WorldPoint,
    meeting: Option<WorldPoint>,
) -> Option<Route> {
    if !world.has_borders() {
        return None;
    }
    find_route_between(&Open(world), from, leaving, to, meeting)
}

/// A world as it is to a company with every right.
struct Open<'a>(&'a dyn TrackWorld);

impl TrackWorld for Open<'_> {
    fn angles(&self) -> crate::exact::Angles {
        self.0.angles()
    }
    fn targets(&self) -> Vec<SnapTarget> {
        self.0.targets()
    }
    fn inside_map(&self, at: WorldPoint) -> bool {
        self.0.inside_map(at)
    }
    fn is_water(&self, at: WorldPoint) -> bool {
        self.0.is_water(at)
    }
    fn is_river(&self, at: WorldPoint) -> bool {
        self.0.is_river(at)
    }
    fn water_table(&self) -> Option<&crate::track::Rivers> {
        self.0.water_table()
    }
    fn height(&self, at: WorldPoint) -> f64 {
        self.0.height(at)
    }
    fn footprints(&self) -> Vec<Footprint> {
        self.0.footprints()
    }
    fn building_at(&self, at: WorldPoint) -> Option<(usize, &str)> {
        self.0.building_at(at)
    }
    fn has_obstacles(&self) -> bool {
        self.0.has_obstacles()
    }
    fn steepest(&self) -> Option<f64> {
        self.0.steepest()
    }
    fn bridge_year(&self) -> Option<u32> {
        self.0.bridge_year()
    }
    fn is_open_water(&self, at: WorldPoint) -> bool {
        self.0.is_open_water(at)
    }
    fn funds(&self) -> Option<Funds> {
        self.0.funds()
    }
    fn piece_factors(&self) -> Option<Factors> {
        self.0.piece_factors()
    }
    fn trees(&self, at: WorldPoint) -> u8 {
        self.0.trees(at)
    }
    fn laying(&self) -> Laying {
        self.0.laying()
    }
    fn decks(&self, points: &[WorldPoint]) -> Vec<Deck> {
        self.0.decks(points)
    }
    fn valleys(&self, points: &[WorldPoint]) -> Vec<Deck> {
        self.0.valleys(points)
    }
    fn crossings(&self, points: &[WorldPoint]) -> Vec<Crossing> {
        self.0.crossings(points)
    }
}

/// Whether a short segment touches a cell without rights. The session asks at
/// the middles of a path's pieces, which lie anywhere on it.
fn closed(world: &dyn TrackWorld, a: WorldPoint, b: WorldPoint) -> bool {
    let (low, high) = bounds([a, b].into_iter());
    let mut cells = cells_of(low, high);
    cells.any(|(x, z)| {
        let middle = [x, z].map(|cell| (cell as f64 + 0.5) * TERRAIN_CELL_UNITS);
        world.no_rights(middle).is_some()
    })
}

/// The price of track where the game has none, too: a sandbox takes the same
/// ways. With the original's prices it is that of level ground, less than which no
/// step of the search costs.
fn rates(world: &dyn TrackWorld) -> Funds {
    if let Some(factors) = world.piece_factors() {
        return Funds {
            cash: 0.0,
            station: 0.0,
            track_per_unit: factors.level_per_unit(),
        };
    }
    world
        .funds()
        .filter(|funds| funds.track_per_unit > 0.0)
        .unwrap_or(Funds {
            cash: 0.0,
            station: 0.0,
            track_per_unit: TRACK_PER_UNIT,
        })
}

/// What a search may cross.
#[derive(Clone, Copy)]
enum Over {
    /// Land alone, and no way that must be longer than `longest`.
    Land { longest: f64 },
    /// Water too, by bridges, each at `weight` times its cost.
    Water { weight: f64 },
}

/// What one search has found out for the next with the same margin.
struct Known<'a> {
    /// The distance between the vertices of its lattice.
    grain: f64,
    margin: i64,
    /// What it keeps off, if anything.
    lines: Option<&'a Lines>,
    /// What a step from a vertex in a direction costs, once it was needed. A
    /// vertex is reached in up to three directions that may go on in the same
    /// one. `NAN` is not known yet, [`WET`] no way over land, a cost less than
    /// zero that of a segment over water, and infinity no way at all.
    steps: Vec<f64>,
    /// How many steps a segment over water has.
    far: HashMap<usize, i64>,
}

impl Default for Known<'_> {
    fn default() -> Self {
        Known {
            grain: ROUTE_STEP,
            margin: 0,
            lines: None,
            steps: Vec::new(),
            far: HashMap::new(),
        }
    }
}

const WET: f64 = f64::NEG_INFINITY;

fn search(
    world: &dyn TrackWorld,
    [from, to]: [(WorldPoint, Option<WorldPoint>); 2],
    over: Over,
    limits: (i64, usize, f64),
    known: &mut Known,
) -> Option<Route> {
    search_all(world, from, &[to], over, limits, known).remove(0)
}

/// The search itself, for the way to each of the places `to`, of which there is one at least.
fn search_all(
    world: &dyn TrackWorld,
    (from, leaving): (WorldPoint, Option<WorldPoint>),
    to: &[(WorldPoint, Option<WorldPoint>)],
    over: Over,
    (margin, most, haste): (i64, usize, f64),
    known: &mut Known,
) -> Vec<Option<Route>> {
    let mut routes: Vec<Option<Route>> = vec![None; to.len()];
    // How far the leg from `at` to `next` turns from the track that ends at
    // `at`, against the limit.
    let runs_on = |at: WorldPoint, out: Option<WorldPoint>, next: WorldPoint| {
        out.is_none_or(|out| {
            turn_degrees([at[0] - out[0], at[1] - out[1]], at, next) <= MAX_TURN_DEGREES + 1e-6
        })
    };
    let grain = known.grain;
    let obstacles = Obstacles::new(world.footprints());
    let in_the_way =
        |a: WorldPoint, b: WorldPoint| obstacles.crossed(a, b) || is_built_over(a, b, world);
    let vertex = |i: i64, j: i64| [from[0] + i as f64 * grain, from[1] + j as f64 * grain];
    let target = |to: WorldPoint| {
        (
            ((to[0] - from[0]) / grain).round() as i64,
            ((to[1] - from[1]) / grain).round() as i64,
        )
    };
    let targets = || to.iter().map(|one| target(one.0));
    let reach = |parts: &dyn Fn((i64, i64)) -> i64| {
        let (least, greatest) = targets().map(parts).fold((0, 0), |(a, b), part| {
            (std::cmp::min(a, part), std::cmp::max(b, part))
        });
        (least - margin, greatest + margin)
    };
    let (min_i, max_i) = reach(&|(i, _)| i);
    let (min_j, max_j) = reach(&|(_, j)| j);
    let (width, height) = ((max_i - min_i + 1) as usize, (max_j - min_j + 1) as usize);
    let index =
        |i: i64, j: i64, d: usize| (((j - min_j) as usize * width) + (i - min_i) as usize) * 8 + d;
    let total = width * height * 8;
    // Whether the last segment can run from a state to the exact point, before the whole
    // path is judged.
    let may_end = |i: i64, j: i64, d: usize, (to, meeting): (WorldPoint, Option<WorldPoint>)| {
        let here = vertex(i, j);
        distance(here, to) <= 1.5 * grain
            && distance(here, to) > 0.0
            && (i, j) != (0, 0)
            && last_turn(d, here, to, grain) <= MAX_TURN_DEGREES
            && runs_on(to, meeting, here)
            && world.inside_map(to)
            && !world.is_water(to)
            && !world.is_water([(here[0] + to[0]) / 2.0, (here[1] + to[1]) / 2.0])
            && !in_the_way(here, to)
    };
    // The search ends nowhere else, so where none can it would look at all there is for
    // nothing: a building or water often stands before one end of a station's track.
    let can_end = |nth: &usize| {
        let (i, j) = target(to[*nth].0);
        let around = (-2..=2).flat_map(|di| (-2..=2).map(move |dj| (i + di, j + dj)));
        let mut around = around.flat_map(|(i, j)| (0..8).map(move |d| (i, j, d)));
        around.any(|(i, j, d)| may_end(i, j, d, to[*nth]))
    };
    let mut left: Vec<usize> = (0..to.len()).filter(can_end).collect();
    if left.is_empty() {
        return routes;
    }
    // How far it still is at least, to the nearest of them.
    let ends: Vec<WorldPoint> = left.iter().map(|nth| to[*nth].0).collect();
    let far = |at: WorldPoint| {
        let all = ends.iter().map(|to| distance(at, *to));
        all.fold(f64::INFINITY, f64::min)
    };
    let mut best = vec![f64::INFINITY; total];
    let mut parent = vec![usize::MAX; total];
    let mut open = BinaryHeap::new();
    let estimate = |i: i64, j: i64| haste * far(vertex(i, j));
    for d in 0..8 {
        let state = index(0, 0, d);
        best[state] = 0.0;
        open.push(Entry {
            cost: estimate(0, 0),
            state,
        });
    }
    let decode = |state: usize| {
        let d = state % 8;
        let cell = state / 8;
        (
            (cell % width) as i64 + min_i,
            (cell / width) as i64 + min_j,
            d,
        )
    };
    if known.margin != margin {
        *known = Known {
            grain,
            margin,
            lines: known.lines,
            steps: vec![f64::NAN; total],
            far: HashMap::new(),
        };
    }
    let Known {
        steps,
        far: crossed,
        lines,
        ..
    } = known;
    let rates = rates(world);
    let by_piece = world.piece_factors().is_some();
    let step_cost = |here: WorldPoint, next: WorldPoint| {
        let middle = [(here[0] + next[0]) / 2.0, (here[1] + next[1]) / 2.0];
        if !world.inside_map(next)
            || world.is_water(next)
            || world.is_water(middle)
            || in_the_way(here, next)
        {
            return WET;
        }
        if closed(world, here, next) {
            return f64::INFINITY;
        }
        let cost = match world.piece_factors() {
            Some(factors) => pieces::roughly(here, next, &factors, world) / rates.track_per_unit,
            None => distance(here, next) * (1.0 + GRADE_COST * steepest_grade(here, next, world)),
        };
        match lines.filter(|lines| lines.along(here, next)) {
            Some(_) => cost * Lines::DEARER,
            None => cost,
        }
    };
    let too_early = world
        .bridge_year()
        .is_some_and(|year| year < bridge::SUSPENSION_YEAR);
    // A segment straight on in direction `e` to the first vertex past the
    // water, and what it costs.
    let crossing = |i: i64, j: i64, e: usize| -> Option<(i64, f64)> {
        let (di, dj) = DIRECTIONS[e];
        let inside = |k: i64| {
            (min_i..=max_i).contains(&(i + k * di)) && (min_j..=max_j).contains(&(j + k * dj))
        };
        let there = |k: i64| vertex(i + k * di, j + k * dj);
        let mut far = 1;
        loop {
            let at = there(far);
            if !inside(far) || !world.inside_map(at) {
                return None;
            }
            if !world.is_water(at) {
                break;
            }
            // Open water waits for its year.
            if too_early && world.is_open_water(at) {
                return None;
            }
            far += 1;
        }
        // Step by step: a long slanting segment's box holds many footprints.
        let blocked = |k| {
            let (a, b) = (there(k), there(k + 1));
            in_the_way(a, b) || closed(world, a, b)
        };
        if (0..far).any(blocked) {
            return None;
        }
        let segment = [vertex(i, j), there(far)];
        bridge::check(&segment, world).ok()?;
        // The original's price has the climb in it.
        let (climb, price) = match world.piece_factors() {
            Some(factors) => (0.0, pieces::roughly_over(&segment, &factors, world)),
            None => (
                (world.height(segment[1]) - world.height(segment[0])).abs(),
                bridge::cost(&segment, &rates, world),
            ),
        };
        Some((far, price / rates.track_per_unit + GRADE_COST * climb))
    };
    // No way is looked for that costs more than this, once there is one.
    let apart = |a: &WorldPoint| ends.iter().map(|b| distance(*a, *b)).fold(0.0, f64::max);
    let across = haste * ends.iter().map(apart).fold(0.0, f64::max);
    let mut dearest = f64::INFINITY;
    let mut taken = 0;
    while let Some(Entry { state, cost }) = open.pop() {
        taken += 1;
        if taken > most || cost > dearest {
            break;
        }
        let (i, j, d) = decode(state);
        let here = vertex(i, j);
        if cost - estimate(i, j) > best[state] + 1e-9 {
            continue;
        }
        // Near the end: try the last segment to the exact point. Its turn
        // is the real angle from the direction this vertex was entered in,
        // and the whole path is then judged by the track rules' own
        // geometry check, so the search returns nothing the session would
        // refuse.
        left.retain(|nth| {
            if !may_end(i, j, d, to[*nth]) {
                return true;
            }
            let points = path_to(state, &parent, &decode, &vertex, to[*nth].0);
            if validate_prefix(&points, world).is_err() {
                return true;
            }
            dearest = dearest.min(best[state] + across);
            routes[*nth] = Some(measured(points, world));
            false
        });
        if left.is_empty() {
            break;
        }
        for (e, (di, dj)) in DIRECTIONS.iter().enumerate() {
            if !turn_allowed(d, e) {
                continue;
            }
            let (ni, nj) = (i + di, j + dj);
            if !(min_i..=max_i).contains(&ni) || !(min_j..=max_j).contains(&nj) {
                continue;
            }
            let next = vertex(ni, nj);
            if (i, j) == (0, 0) && !runs_on(from, leaving, next) {
                continue;
            }
            let edge = index(i, j, e);
            if steps[edge].is_nan() {
                let cost = step_cost(here, next);
                steps[edge] = cost;
                // The original's price is the same both ways.
                if by_piece && cost.is_finite() {
                    steps[index(ni, nj, (e + 4) % 8)] = cost;
                }
            }
            let known = &mut steps[edge];
            let (mut ni, mut nj, mut cost) = (ni, nj, *known);
            match over {
                Over::Land { longest } => {
                    let least = || {
                        let next = vertex(ni, nj);
                        distance(from, next) + far(next)
                    };
                    if cost < 0.0 || (longest < f64::MAX && least() > longest) {
                        continue;
                    }
                }
                Over::Water { weight } if cost < 0.0 => {
                    if cost == WET {
                        *known = match crossing(i, j, e) {
                            Some((count, cost)) => {
                                crossed.insert(edge, count);
                                -cost
                            }
                            None => f64::INFINITY,
                        };
                    }
                    if known.is_infinite() {
                        continue;
                    }
                    let count = crossed[&edge];
                    (ni, nj) = (i + count * di, j + count * dj);
                    cost = -*known * weight;
                }
                Over::Water { .. } => {}
            }
            if cost.is_infinite() {
                continue;
            }
            let step = best[state] + cost;
            let target_state = index(ni, nj, e);
            if step < best[target_state] {
                best[target_state] = step;
                parent[target_state] = state;
                open.push(Entry {
                    cost: step + estimate(ni, nj),
                    state: target_state,
                });
            }
        }
    }
    routes
}

/// A route by its vertices.
fn measured(points: Vec<WorldPoint>, world: &dyn TrackWorld) -> Route {
    let legs = || points.windows(2);
    let length = legs().map(|pair| distance(pair[0], pair[1])).sum();
    let grades = legs().map(|pair| steepest_grade(pair[0], pair[1], world));
    let steepest_grade = grades.fold(0.0, f64::max);
    Route {
        points,
        length,
        steepest_grade,
    }
}

/// The route that ends at `state` and then at `end`: the vertices from the
/// start to `state` in order, `end` last, with the vertices in the middle
/// of a straight run dropped.
fn path_to(
    state: usize,
    parent: &[usize],
    decode: &impl Fn(usize) -> (i64, i64, usize),
    vertex: &impl Fn(i64, i64) -> WorldPoint,
    end: WorldPoint,
) -> Vec<WorldPoint> {
    let mut states = vec![state];
    while let Some(&last) = states.last() {
        let up = parent[last];
        if up == usize::MAX {
            break;
        }
        states.push(up);
    }
    states.reverse();
    let mut points: Vec<WorldPoint> = states
        .iter()
        .map(|&state| {
            let (i, j, _) = decode(state);
            vertex(i, j)
        })
        .collect();
    points.push(end);
    simplify(&points)
}
