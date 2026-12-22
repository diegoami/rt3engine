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
//!   ground only where the way round is long.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::track::{
    distance, segment_crosses_polygon, steepest_grade, turn_degrees, validate_prefix, Footprint,
    TrackWorld, WorldPoint, MAX_TURN_DEGREES, TERRAIN_CELL_UNITS,
};

/// Declared: the distance between lattice vertices, in world units.
pub const ROUTE_STEP: f64 = TERRAIN_CELL_UNITS;

/// Declared: how much a unit of grade adds to a segment's cost.
pub const GRADE_COST: f64 = 20.0;

/// How far beyond the box of the two ends the search may go, in lattice
/// steps.
const MARGIN: i64 = 60;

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
fn last_turn(d: usize, here: WorldPoint, to: WorldPoint) -> f64 {
    let (di, dj) = DIRECTIONS[d];
    let previous = [
        here[0] - di as f64 * ROUTE_STEP,
        here[1] - dj as f64 * ROUTE_STEP,
    ];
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
    // How far the leg from `at` to `next` turns from the track that ends at
    // `at`, against the limit.
    let runs_on = |at: WorldPoint, out: Option<WorldPoint>, next: WorldPoint| {
        out.is_none_or(|out| {
            turn_degrees([at[0] - out[0], at[1] - out[1]], at, next) <= MAX_TURN_DEGREES + 1e-6
        })
    };
    let obstacles = Obstacles::new(world.footprints());
    let vertex = |i: i64, j: i64| {
        [
            from[0] + i as f64 * ROUTE_STEP,
            from[1] + j as f64 * ROUTE_STEP,
        ]
    };
    let target = (
        ((to[0] - from[0]) / ROUTE_STEP).round() as i64,
        ((to[1] - from[1]) / ROUTE_STEP).round() as i64,
    );
    let (min_i, max_i) = (target.0.min(0) - MARGIN, target.0.max(0) + MARGIN);
    let (min_j, max_j) = (target.1.min(0) - MARGIN, target.1.max(0) + MARGIN);
    let (width, height) = ((max_i - min_i + 1) as usize, (max_j - min_j + 1) as usize);
    let index =
        |i: i64, j: i64, d: usize| (((j - min_j) as usize * width) + (i - min_i) as usize) * 8 + d;
    let total = width * height * 8;
    let mut best = vec![f64::INFINITY; total];
    let mut parent = vec![usize::MAX; total];
    let mut open = BinaryHeap::new();
    let estimate = |i: i64, j: i64| distance(vertex(i, j), to);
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
    // What a step from a vertex in a direction costs, once it was needed:
    // infinite where it may not be taken. A vertex is reached in up to three
    // directions that may go on in the same one.
    let mut steps = vec![f64::NAN; total];
    let step_cost = |here: WorldPoint, next: WorldPoint| {
        let middle = [(here[0] + next[0]) / 2.0, (here[1] + next[1]) / 2.0];
        if !world.inside_map(next)
            || world.is_water(next)
            || world.is_water(middle)
            || obstacles.crossed(here, next)
        {
            return f64::INFINITY;
        }
        distance(here, next) * (1.0 + GRADE_COST * steepest_grade(here, next, world))
    };
    let mut finish: Option<usize> = None;
    while let Some(Entry { state, cost }) = open.pop() {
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
        if distance(here, to) <= 1.5 * ROUTE_STEP
            && distance(here, to) > 0.0
            && (i, j) != (0, 0)
            && last_turn(d, here, to) <= MAX_TURN_DEGREES
            && runs_on(to, meeting, here)
            && world.inside_map(to)
            && !world.is_water(to)
            && !world.is_water([(here[0] + to[0]) / 2.0, (here[1] + to[1]) / 2.0])
            && !obstacles.crossed(here, to)
            && validate_prefix(&path_to(state, &parent, &decode, &vertex, to), world).is_ok()
        {
            finish = Some(state);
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
            let known = &mut steps[index(i, j, e)];
            if known.is_nan() {
                *known = step_cost(here, next);
            }
            if known.is_infinite() {
                continue;
            }
            let step = best[state] + *known;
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
    let simple = path_to(finish?, &parent, &decode, &vertex, to);
    let length = simple
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum();
    let steepest = simple
        .windows(2)
        .map(|pair| steepest_grade(pair[0], pair[1], world))
        .fold(0.0, f64::max);
    Some(Route {
        points: simple,
        length,
        steepest_grade: steepest,
    })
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
