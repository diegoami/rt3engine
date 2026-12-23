//! Declared consist movement on the track graph (milestone 6, claim C2).
//!
//! The original's train performance and physics constants are not recovered,
//! so this module implements a **declared model** rather than a copy of the
//! game's motion. The rule table, the parameters and every divergence from
//! measurable original state are recorded in `docs/evidence/movement-v1.md`.
//!
//! The model: one tick is one second; a consist accelerates at a constant
//! rate toward a cruise speed, brakes when the remaining path is inside the
//! stopping distance, and stops at the end of the path. A scheduled run can
//! pass an intermediate limit, where the same rule brings the consist to rest
//! for a station stop (`crate::schedule`). Distances are decoded track-world
//! units. There is **no randomness** in the model — replaying the same path
//! for the same number of ticks produces byte-identical state — so a seed does
//! not exist to change.

use rt3_kit::rail::TrackGraph;

/// Simulated seconds in one tick.
pub const TICK_SECONDS: f64 = 1.0;
/// Declared cruise speed, in track-world units per second. A game with freight
/// runs at the locomotive's own ([`Movement::cruise`]).
pub const MAX_SPEED: f64 = 12.0;
/// Declared acceleration and braking rate, in units per second squared.
pub const ACCELERATION: f64 = 2.0;

/// An ordered path through the declared track graph.
///
/// The path is the unique walk between the graph's two degree-1 endpoints;
/// building it fails unless the graph has exactly two such endpoints and the
/// walk visits every piece. Travel starts at the endpoint with the lower piece
/// index. It follows the graph's runs and joins; the piece origin field and
/// the connectivity rule are the declared model in
/// `docs/evidence/rail-v1.md`.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// Graph piece indices in travel order.
    pub pieces: Vec<usize>,
    /// Piece origins in travel order.
    pub points: Vec<[f64; 3]>,
    /// Cumulative distance to every point, starting at zero.
    pub cumulative: Vec<f64>,
}

impl Path {
    /// Derives the ordered path from a graph's pieces and edges.
    pub fn from_graph(graph: &TrackGraph) -> Option<Path> {
        let count = graph.pieces.len();
        if count < 2 {
            return None;
        }

        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut seen = Vec::new();
        for (a, b) in graph.edges() {
            if a >= count || b >= count || a == b {
                return None;
            }
            let key = if a < b { (a, b) } else { (b, a) };
            if seen.contains(&key) {
                return None;
            }
            seen.push(key);
            adjacency[a].push(b);
            adjacency[b].push(a);
        }

        if adjacency.iter().any(|neighbours| neighbours.len() > 2) {
            return None;
        }
        let mut ends: Vec<usize> = (0..count)
            .filter(|&index| adjacency[index].len() == 1)
            .collect();
        if ends.len() != 2 {
            return None;
        }
        ends.sort_unstable();
        let start = ends[0];

        let mut order = Vec::with_capacity(count);
        let mut previous = usize::MAX;
        let mut current = start;
        loop {
            order.push(current);
            if order.len() > count {
                return None;
            }
            match adjacency[current]
                .iter()
                .copied()
                .find(|&next| next != previous)
            {
                Some(next) => {
                    previous = current;
                    current = next;
                }
                None => break,
            }
        }
        if order.len() != count {
            return None;
        }

        let mut points = Vec::with_capacity(count);
        for &piece in &order {
            let origin = graph.pieces[piece].origin;
            points.push([
                f64::from(origin[0]),
                f64::from(origin[1]),
                f64::from(origin[2]),
            ]);
        }
        Self::from_ordered_points(order, points)
    }

    /// Says why `graph` is not one ordered path, with the counts that show
    /// it, for a message to the player: the path needs exactly two ends, no
    /// junction and one connected part (`Path::from_graph`).
    pub fn refusal(graph: &TrackGraph) -> String {
        let count = graph.pieces.len();
        let head = "the declared graph is not one ordered path";
        if count < 2 {
            return format!("{head}: the save has {count} track pieces, a line needs at least 2");
        }
        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut seen = Vec::new();
        for (a, b) in graph.edges() {
            if a >= count || b >= count || a == b {
                return format!("{head}: a join links a piece to itself or to none");
            }
            let key = if a < b { (a, b) } else { (b, a) };
            if seen.contains(&key) {
                return format!("{head}: two pieces are joined twice");
            }
            seen.push(key);
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
        let junctions = adjacency.iter().filter(|n| n.len() > 2).count();
        let ends = adjacency.iter().filter(|n| n.len() == 1).count();
        let mut part = vec![usize::MAX; count];
        let mut parts = 0;
        for first in 0..count {
            if part[first] != usize::MAX {
                continue;
            }
            let mut stack = vec![first];
            part[first] = parts;
            while let Some(piece) = stack.pop() {
                for &next in &adjacency[piece] {
                    if part[next] == usize::MAX {
                        part[next] = parts;
                        stack.push(next);
                    }
                }
            }
            parts += 1;
        }
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        format!(
            "{head}: it has {} (a line has 2), {} (a line has none) and {} (a line is 1 part). \
             Save a game with exactly one line of track between two stations: no branch, no loop, \
             no second line",
            plural(ends, "line end", "line ends"),
            plural(junctions, "junction", "junctions"),
            plural(parts, "separate part", "separate parts"),
        )
    }

    /// Takes the inclusive path segment between two point indices, in travel order.
    pub fn between_points(&self, first: usize, last: usize) -> Option<Self> {
        if first == last {
            return None;
        }
        let range = first.min(last)..=first.max(last);
        let mut pieces = self.pieces.get(range.clone())?.to_vec();
        let mut points = self.points.get(range)?.to_vec();
        if first > last {
            pieces.reverse();
            points.reverse();
        }
        Self::from_ordered_points(pieces, points)
    }

    /// Joins path legs in the given anchor order and returns their anchor
    /// offsets in the joined path. A shared endpoint appears once at each turn.
    pub fn through_points(&self, anchors: &[usize]) -> Option<(Self, Vec<usize>)> {
        if anchors.len() < 2
            || anchors
                .iter()
                .any(|&point| point >= self.pieces.len() || point >= self.points.len())
        {
            return None;
        }
        let count = anchors.windows(2).try_fold(1usize, |count, pair| {
            let leg = pair[0].abs_diff(pair[1]);
            if leg == 0 {
                return None;
            }
            count.checked_add(leg)
        })?;
        let mut pieces = Vec::new();
        pieces.try_reserve_exact(count).ok()?;
        let mut points = Vec::new();
        points.try_reserve_exact(count).ok()?;
        let mut offsets = Vec::with_capacity(anchors.len());
        pieces.push(self.pieces[anchors[0]]);
        points.push(self.points[anchors[0]]);
        offsets.push(0);
        for pair in anchors.windows(2) {
            let [from, to] = [pair[0], pair[1]];
            if from < to {
                pieces.extend_from_slice(&self.pieces[from + 1..=to]);
                points.extend_from_slice(&self.points[from + 1..=to]);
            } else {
                pieces.extend(self.pieces[to..from].iter().rev().copied());
                points.extend(self.points[to..from].iter().rev().copied());
            }
            offsets.push(points.len() - 1);
        }
        Some((Self::from_ordered_points(pieces, points)?, offsets))
    }

    /// A path through the given points in order, with their piece ids;
    /// `None` without points or when the lengths differ.
    pub fn from_points(pieces: Vec<usize>, points: Vec<[f64; 3]>) -> Option<Self> {
        if points.is_empty() || pieces.len() != points.len() {
            return None;
        }
        Self::from_ordered_points(pieces, points)
    }

    fn from_ordered_points(pieces: Vec<usize>, points: Vec<[f64; 3]>) -> Option<Self> {
        let mut cumulative = Vec::new();
        cumulative.try_reserve_exact(points.len()).ok()?;
        cumulative.push(0.0);
        for pair in points.windows(2) {
            cumulative.push(cumulative[cumulative.len() - 1] + distance(pair[0], pair[1]));
        }

        Some(Self {
            pieces,
            points,
            cumulative,
        })
    }

    /// Total path length in track-world units.
    pub fn length(&self) -> f64 {
        *self.cumulative.last().unwrap_or(&0.0)
    }

    /// The [`Pose`] of a consist at `distance` along the path.
    pub fn pose_at(&self, distance: f64) -> Pose {
        let total = self.length();
        let legs = self.cumulative.len().saturating_sub(1);
        if legs == 0 {
            return Pose {
                segment: 0,
                fraction: 0.0,
                at_end: true,
            };
        }
        let distance = distance.min(total);
        if distance >= total {
            return Pose {
                segment: legs - 1,
                fraction: 1.0,
                at_end: true,
            };
        }
        let segment = (0..legs)
            .find(|&index| distance <= self.cumulative[index + 1])
            .unwrap_or(legs - 1);
        let start = self.cumulative[segment];
        let end = self.cumulative[segment + 1];
        // In [0, 1] even for a path with an infinite leg, where the
        // division is infinity over infinity (round 3 of PR 190).
        let fraction = if end > start {
            let fraction = (distance - start) / (end - start);
            if fraction.is_nan() {
                0.0
            } else {
                fraction.clamp(0.0, 1.0)
            }
        } else {
            0.0
        };
        Pose {
            segment,
            fraction,
            at_end: false,
        }
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Where a consist is on its path, in path terms only (`docs/m9-client-ui.md`
/// section 2, item 7, #149): the leg from point `segment` to point
/// `segment + 1` of the path, and the fraction of that leg's length (on the
/// movement model's own lengths) behind the consist. A client maps this onto
/// world geometry; the interpolated movement point is not a world position
/// for saved pieces, whose points are the legacy origin tuple.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// The leg's index: from `path.pieces[segment]` to
    /// `path.pieces[segment + 1]`. 0 for a one-point path.
    pub segment: usize,
    /// The distance into the leg over its length, in `[0, 1]`; 0 for a leg
    /// of length 0.
    pub fraction: f64,
    /// True when the consist has reached the path's end: the leg is then
    /// the last one and the fraction 1 (0 for a one-point path).
    pub at_end: bool,
}

/// A consist moving along one ordered path.
#[derive(Debug, Clone, PartialEq)]
pub struct Movement {
    pub path: Path,
    /// Completed ticks.
    pub tick: u64,
    /// Distance travelled from the path start.
    pub distance: f64,
    /// Current speed in units per second.
    pub speed: f64,
    /// The speed it runs up to: [`MAX_SPEED`] unless it is given another.
    pub cruise: f64,
    /// True once the consist has reached the path end.
    pub stopped: bool,
}

impl Movement {
    /// Places a stopped consist at the start of `path`.
    pub fn new(path: Path) -> Movement {
        Movement {
            path,
            tick: 0,
            distance: 0.0,
            speed: 0.0,
            cruise: MAX_SPEED,
            stopped: false,
        }
    }

    /// Advances the declared model by one tick, braking to a stop at the path
    /// end.
    pub fn step(&mut self) {
        self.step_until(self.path.length());
    }

    /// Advances one tick, braking to a declared stop at `limit`.
    ///
    /// `limit` is clamped to the path; a limit before the current distance
    /// does not move the consist backwards. Reaching the path end sets
    /// [`Movement::stopped`]; reaching an intermediate limit only brings the
    /// consist to rest, so a schedule can dwell and depart again.
    pub fn step_until(&mut self, limit: f64) {
        if self.stopped || !limit.is_finite() {
            return;
        }
        (self.distance, self.speed) = self.next_until(limit);
        if self.speed == 0.0 && self.distance >= self.path.length() {
            self.stopped = true;
        }
        self.tick += 1;
    }

    /// The distance and the speed a tick later, with a declared stop at `limit`.
    pub fn next_until(&self, limit: f64) -> (f64, f64) {
        // A way that was found again after a build can be shorter than the train's
        // place on it by the last bits of a sum. The train is then at its end.
        let limit = limit.min(self.path.length()).max(self.distance);
        let remaining = limit - self.distance;
        let braking = self.speed * self.speed / (2.0 * ACCELERATION);
        let target = if remaining <= braking {
            0.0
        } else {
            self.cruise
        };
        let speed = if target > self.speed {
            (self.speed + ACCELERATION * TICK_SECONDS).min(target)
        } else {
            (self.speed - ACCELERATION * TICK_SECONDS).max(0.0)
        };
        let distance = self.distance + speed * TICK_SECONDS;
        if distance >= limit {
            (limit, 0.0)
        } else {
            (distance, speed)
        }
    }

    /// Advances the clock with the consist at rest (a station dwell).
    pub fn wait(&mut self) {
        self.tick += 1;
    }

    /// The consist's [`Pose`]: the first leg whose end is at or beyond the
    /// distance travelled, and the fraction into it.
    pub fn pose(&self) -> Pose {
        self.path.pose_at(self.distance)
    }

    /// The piece index and interpolated position at the current distance.
    /// For a saved path the position is the legacy origin tuple
    /// interpolated, not a world position; [`Movement::pose`] is what a
    /// client draws from.
    pub fn position(&self) -> (usize, [f64; 3]) {
        let pose = self.pose();
        if pose.at_end {
            let last = self.path.pieces.len() - 1;
            return (self.path.pieces[last], self.path.points[last]);
        }
        // The leg is the pose's; the fraction is not clamped, so a
        // distance set below zero extrapolates before the first point as
        // it always has (round 1 of PR 190).
        let segment = pose.segment;
        let start = self.path.cumulative[segment];
        let end = self.path.cumulative[segment + 1];
        let fraction = if end > start {
            (self.distance.min(self.path.length()) - start) / (end - start)
        } else {
            0.0
        };
        let a = self.path.points[segment];
        let b = self.path.points[segment + 1];
        (
            self.path.pieces[segment],
            [
                a[0] + (b[0] - a[0]) * fraction,
                a[1] + (b[1] - a[1]) * fraction,
                a[2] + (b[2] - a[2]) * fraction,
            ],
        )
    }

    /// One fixed-order JSON state line for this tick.
    pub fn state_line(&self) -> String {
        let (piece, position) = self.position();
        format!(
            "{{\"tick\":{},\"piece\":{},\"distance\":{:.6},\"speed\":{:.6},\
             \"x\":{:.6},\"y\":{:.6},\"z\":{:.6},\"stopped\":{}}}",
            self.tick,
            piece,
            self.distance,
            self.speed,
            position[0],
            position[1],
            position[2],
            self.stopped
        )
    }
}
