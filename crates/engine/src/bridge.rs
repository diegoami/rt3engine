//! Bridges over water (#377): where a path leaves the ground, what carries it
//! there and how high its rails lie.
//!
//! A path needs no order of its own for a bridge. Each stretch of it that lies
//! in water between two dry points is one, found again from the path and the
//! terrain wherever it is needed. The kinds, the widths and the year are the
//! original's (`docs/evidence/track-laying-rules-v1.md`); what is declared here
//! instead is listed in `docs/evidence/bridges-v1.md`.
//!
//! A world without [`TrackWorld::bridge_year`] has no bridges: its track lies
//! on the water, as in every game made before there were any.

use crate::laying::WIRE_YEAR;
use crate::orders::BUILD_STEP_UNITS;
use crate::prices::Funds;
use crate::track::{distance, path_length, Refusal, TrackWorld, WorldPoint, TERRAIN_CELL_UNITS};

/// The version of these rules a game starts with.
pub const BRIDGES_VERSION: u32 = STEEP_VERSION;
/// In a game of the first version water is a height of 0. Since the second it is what the
/// map's own table says (`0x00449980`), so lakes and rivers above the sea are water too
/// (#613).
pub const TABLE_VERSION: u32 = 2;
/// Since the third plain track lies on no ground that is steeper than [`STEEPEST`].
pub const STEEP_VERSION: u32 = 3;

/// The steepest ground the original lays a plain piece on, from its one end to the other:
/// the tangent of 0.8 (`0x004951f0`, called at `0x0049f0e9`).
pub const STEEPEST: f64 = 1.029_638_557_050_364;

/// The length of the original's piece of track.
pub const PIECE: f64 = 33.3;

/// Declared: water narrower than one piece is filled in under the track,
/// which stays on the ground and costs what ground costs. The original looks
/// at the middle of each piece alone.
pub const NARROWEST: f64 = PIECE;

/// Over open water wider than this a bridge is a suspension bridge: the
/// original's 7.24 cells, or 20 pieces.
pub const WIDEST_WOOD: f64 = 7.24 * TERRAIN_CELL_UNITS;

/// The first year of the suspension bridge, and of any bridge over open water.
pub const SUSPENSION_YEAR: u32 = 1895;

/// How many pieces one model of a wooden bridge spans, and one between the
/// ends of a suspension bridge.
pub const WOOD_SPAN: usize = 2;
pub const SUSPENSION_SPAN: usize = 10;

/// How far a ramp falls a unit: the original's 5 a piece.
pub const RAMP_FALL: f64 = 5.0 / PIECE;
/// The steepest ramp the original tries, 8.75 a piece. Declared: where even
/// that does not reach the ground before the path ends, the deck is lower.
pub const STEEPEST_RAMP: f64 = 8.75 / PIECE;

/// Where a ramp would take this many pieces or more, the original tries the next steeper of
/// these falls a piece. A game whose water is the map's table does the same.
const LONG_RAMP: usize = 20;
const RAMP_FALLS: [f64; 4] = [5.0, 6.25, 7.5, 8.75];

/// How far a deck stands over the highest ground on its way, at least.
const OVER_THE_WAY: f64 = 10.0;

/// How far apart the heights of a ramp are taken, at most.
const RAMP_STEP: f64 = 15.0;

/// What carries track off the ground. Which of them the player builds is in
/// [`crate::laying`]; all stand on some map as a game begins ([`crate::standing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BridgeKind {
    Wood,
    Suspension,
    Steel,
    Stone,
    /// Over other track.
    Overpass,
    /// Under the ground.
    Tunnel,
}

impl BridgeKind {
    /// How far over the water the deck lies at least, as the original has it.
    pub fn clearance(self) -> f64 {
        match self {
            BridgeKind::Wood | BridgeKind::Steel => 40.0,
            BridgeKind::Stone => 50.0,
            BridgeKind::Suspension => 120.0,
            BridgeKind::Overpass => 31.0,
            BridgeKind::Tunnel => 0.0,
        }
    }

    /// What it leaves of a train's speed (`0x005f3a50`).
    pub fn leaves(self) -> f64 {
        match self {
            BridgeKind::Wood => 0.5,
            BridgeKind::Steel => 0.75,
            BridgeKind::Suspension => 0.9,
            BridgeKind::Stone | BridgeKind::Overpass | BridgeKind::Tunnel => 1.0,
        }
    }

    /// What a piece of it costs, in prices of plain track (`0x00621a34`, `0x0048abf0`).
    pub fn times_track(self) -> f32 {
        match self {
            BridgeKind::Wood | BridgeKind::Overpass => 5.0,
            BridgeKind::Steel => 10.0,
            BridgeKind::Stone => 15.0,
            BridgeKind::Suspension => 20.0,
            BridgeKind::Tunnel => 25.0,
        }
    }

    /// The pieces a bridge of this kind over `length` units of water has: a
    /// whole number of models, and at least the original's four pieces.
    pub(crate) fn pieces(self, length: f64) -> usize {
        let pairs = (length / (2.0 * PIECE)).ceil().max(1.0) as usize;
        match self {
            // An end of ten pieces at least on either side.
            BridgeKind::Suspension => (2 * pairs).max(2 * SUSPENSION_SPAN),
            _ => (WOOD_SPAN * pairs).max(4),
        }
    }
}

/// One stretch of a path over water, between its two banks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bridge {
    pub kind: BridgeKind,
    /// Where the banks are along the path.
    pub from: f64,
    pub to: f64,
    pub banks: [WorldPoint; 2],
    /// Whether any of the water is open water, and not a river.
    pub open: bool,
}

impl Bridge {
    /// How much water it crosses.
    pub fn length(&self) -> f64 {
        self.to - self.from
    }
}

/// A place on raised track: how far along the path, where, and how high the
/// track lies there, as the ground does elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailPoint {
    pub along: f64,
    pub at: WorldPoint,
    pub height: f64,
}

/// A stretch of a path that does not lie on the ground: the level deck of a
/// bridge, or a ramp that leads to one, which has no kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Raised {
    pub bridge: Option<BridgeKind>,
    pub points: Vec<RailPoint>,
}

impl Raised {
    pub fn from(&self) -> f64 {
        self.points[0].along
    }

    pub fn to(&self) -> f64 {
        self.points[self.points.len() - 1].along
    }

    /// The height at a distance along the path that is on this stretch.
    pub(crate) fn height(&self, along: f64) -> Option<f64> {
        self.points.windows(2).find_map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            (a.along..=b.along).contains(&along).then(|| {
                let part = (along - a.along) / (b.along - a.along).max(f64::MIN_POSITIVE);
                a.height + (b.height - a.height) * part
            })
        })
    }
}

/// The parts of the segment `a → b` in turn, each with where it ends, from 0
/// to 1, and its middle. Water is the same all over one part: they meet where
/// the segment crosses an edge of the terrain's triangles.
fn parts(a: WorldPoint, b: WorldPoint) -> Vec<(f64, WorldPoint)> {
    let mut cuts = vec![1.0];
    // A cell's sides, and its diagonal, where x less z is a whole number.
    for (from, to) in [(a[0], b[0]), (a[1], b[1]), (a[0] - a[1], b[0] - b[1])] {
        let (from, to) = (from / TERRAIN_CELL_UNITS, to / TERRAIN_CELL_UNITS);
        let (low, high) = (from.min(to), from.max(to));
        let mut line = low.floor() + 1.0;
        while line < high {
            cuts.push(((line - from) / (to - from)).clamp(0.0, 1.0));
            line += 1.0;
        }
    }
    cuts.sort_by(f64::total_cmp);
    let mut from = 0.0;
    let mut parts = Vec::with_capacity(cuts.len());
    for cut in cuts {
        if cut > from {
            let middle = (from + cut) / 2.0;
            let at = [a[0] + (b[0] - a[0]) * middle, a[1] + (b[1] - a[1]) * middle];
            parts.push((cut, at));
            from = cut;
        }
    }
    parts
}

/// The bridges of a path, in its order. None in a world without them.
pub fn bridges(points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<Bridge> {
    if world.bridge_year().is_none() {
        return Vec::new();
    }
    let chosen = world.laying().bridge.kind();
    let mut found = Vec::new();
    // The wet stretch so far: its near bank, and whether open water is in it.
    let mut wet: Option<(f64, WorldPoint, bool)> = None;
    let mut walked = 0.0;
    let mut close = |wet: Option<(f64, WorldPoint, bool)>, to: f64, bank: WorldPoint| {
        let Some((from, first, open)) = wet else {
            return;
        };
        let length = to - from;
        if length < NARROWEST {
            return;
        }
        found.push(Bridge {
            kind: if open && length > WIDEST_WOOD {
                BridgeKind::Suspension
            } else {
                chosen
            },
            from,
            to,
            banks: [first, bank],
            open,
        });
    };
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = distance(a, b);
        let on = |part: f64| [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part];
        let mut from = 0.0;
        for (to, middle) in parts(a, b) {
            if world.is_water(middle) {
                let (start, bank, open) = wet.unwrap_or((walked + from * length, on(from), false));
                wet = Some((start, bank, open || world.is_open_water(middle)));
            } else {
                close(wet.take(), walked + from * length, on(from));
            }
            from = to;
        }
        walked += length;
    }
    if let Some(&end) = points.last() {
        close(wet.take(), walked, end);
    }
    if !found.is_empty() {
        // Water in a valley lies under the bridge over that.
        let valleys = world.valleys(points);
        found.retain(|one| {
            let middle = (one.from + one.to) / 2.0;
            !(valleys.iter()).any(|deck| (deck.from..=deck.to).contains(&middle))
        });
    }
    found
}

/// Refuses a bridge that cannot be built yet, and a wire.
pub fn check(points: &[WorldPoint], world: &dyn TrackWorld) -> Result<(), Refusal> {
    // Its price is the original's, and so are the locomotives for it.
    let wired = |year: u32| year >= WIRE_YEAR && world.piece_factors().is_some();
    if world.laying().electric && !world.bridge_year().is_some_and(wired) {
        return Err(Refusal::WireNotYet { since: WIRE_YEAR });
    }
    let Some(year) = world.bridge_year().filter(|year| *year < SUSPENSION_YEAR) else {
        return Ok(());
    };
    let found = bridges(points, world);
    if let Some(bridge) = found.iter().find(|bridge| bridge.open) {
        return Err(Refusal::OpenWater {
            length: bridge.length(),
            year,
        });
    }
    let early = world.laying().bridge.since().filter(|since| year < *since);
    match early {
        Some(since) if !found.is_empty() || !world.valleys(points).is_empty() => {
            Err(Refusal::BridgeNotYet { since })
        }
        _ => Ok(()),
    }
}

/// What a path costs: its length on the ground at the price of track, and
/// each bridge at its own in place of that; in a world with the original's prices,
/// what its pieces cost ([`crate::pieces`]).
pub fn cost(points: &[WorldPoint], funds: &Funds, world: &dyn TrackWorld) -> f64 {
    if let Some(factors) = world.piece_factors() {
        return crate::pieces::cost(points, &factors, world);
    }
    let ground = funds.track_per_unit * path_length(points);
    let single = bridges(points, world).iter().fold(ground, |sum, bridge| {
        sum + (bridge.kind.per_unit() - funds.track_per_unit) * bridge.length()
    });
    let single = world.decks(points).iter().fold(single, |sum, deck| {
        sum + (deck.kind.per_unit() - funds.track_per_unit) * (deck.to - deck.from)
    });
    if !world.laying().double {
        return single;
    }
    let bridges = bridges(points, world).into_iter();
    let wood: f64 = bridges
        .filter(|bridge| bridge.kind == BridgeKind::Wood)
        .map(|bridge| bridge.kind.per_unit() * bridge.length())
        .sum();
    (single - wood) * f64::from(crate::pieces::DOUBLE) + wood
}

/// The point `along` a path, and on which of its segments.
pub fn point_at(points: &[WorldPoint], ends: &[f64], along: f64) -> WorldPoint {
    let last = points.len() - 2;
    let segment = ends[1..].partition_point(|end| *end < along).min(last);
    let (a, b) = (points[segment], points[segment + 1]);
    let length = ends[segment + 1] - ends[segment];
    let part = if length > 0.0 {
        ((along - ends[segment]) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
}

/// Where along the path each point of it is.
pub(crate) fn vertex_distances(points: &[WorldPoint]) -> Vec<f64> {
    let mut ends = vec![0.0];
    for pair in points.windows(2) {
        ends.push(ends[ends.len() - 1] + distance(pair[0], pair[1]));
    }
    ends
}

/// The places from `from` to `to` at most `step` apart, with the path's own
/// vertices among them.
pub(crate) fn places(ends: &[f64], from: f64, to: f64, step: f64) -> Vec<f64> {
    let mut stops = vec![from];
    stops.extend(ends.iter().copied().filter(|end| *end > from && *end < to));
    stops.push(to);
    let mut places = vec![from];
    for pair in stops.windows(2) {
        let count = ((pair[1] - pair[0]) / step).ceil().max(1.0) as usize;
        places.extend((1..count).map(|i| pair[0] + (pair[1] - pair[0]) * i as f64 / count as f64));
        places.push(pair[1]);
    }
    places
}

/// The level deck of a bridge along its path.
struct Deck {
    kind: BridgeKind,
    from: f64,
    to: f64,
    height: f64,
    /// How far the ramp at either end falls a unit.
    falls: [f64; 2],
}

/// The first place where a path would lie on ground that is too steep for it, and how steep
/// that is. The original asks as it lays each piece after the first, but not for one that is
/// off the ground nor for the one after that, and stops where it is.
pub fn too_steep(points: &[WorldPoint], world: &dyn TrackWorld) -> Option<(WorldPoint, f64)> {
    let most = world.steepest()?;
    if points.len() < 2 {
        return None;
    }
    let ends = vertex_distances(points);
    let length = ends[ends.len() - 1];
    let count = (length / PIECE).ceil();
    if !(count >= 2.0 && count.is_finite()) {
        return None;
    }
    let piece = length / count;
    let at = |nth: usize| point_at(points, &ends, nth as f64 * piece);
    let height = |nth: usize| {
        let height = world.height(at(nth));
        if height.is_nan() {
            0.0
        } else {
            height
        }
    };
    let mut before = height(1);
    let mut steep = Vec::new();
    for nth in 1..count as usize {
        let after = height(nth + 1);
        let grade = (after - before).abs() / piece;
        if grade > most {
            steep.push((nth, grade));
        }
        before = after;
    }
    if steep.is_empty() {
        return None;
    }
    // What carries the path is looked for only where it matters.
    let carried = raised(points, world);
    let (nth, grade) = steep.into_iter().find(|(nth, _)| {
        let (from, to) = ((nth - 1) as f64 * piece, (nth + 1) as f64 * piece);
        !carried.iter().any(|one| one.to() > from && one.from() < to)
    })?;
    Some((at(nth), grade))
}

/// The stretches of a path that do not lie on the ground, in its order: bridges with
/// their ramps, tunnels and overpasses.
pub fn raised(points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<Raised> {
    let mut found = over_water(points, world);
    let decks = world.decks(points);
    if !decks.is_empty() {
        found.extend(crate::laying::raised(points, &decks, world));
        found.sort_by(|a, b| a.from().total_cmp(&b.from()));
    }
    found
}

/// How far a ramp falls a unit that has `room` to come down: the gentlest of the original's
/// falls that meets the ground in fewer than [`LONG_RAMP`] pieces, or else the steepest.
/// `below` is how far under the deck the ground is so far from its end.
fn ramp_fall(room: f64, below: impl Fn(f64) -> f64) -> f64 {
    let depths: Vec<f64> = (1..LONG_RAMP)
        .map(|piece| piece as f64 * PIECE)
        .take_while(|away| *away <= room)
        .map(below)
        .collect();
    let lands = |fall: &f64| {
        let mut down = depths.iter().zip(1..);
        down.any(|(depth, piece)| fall * f64::from(piece) >= *depth)
    };
    let fall = RAMP_FALLS.into_iter().find(lands);
    fall.unwrap_or(RAMP_FALLS[3]) / PIECE
}

/// Those of its bridges over water: the decks, and the ramps from the ground to them. A
/// deck is a whole number of the bridge's models long, so it reaches a little over both
/// banks.
pub(crate) fn over_water(points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<Raised> {
    let bridges = bridges(points, world);
    if bridges.is_empty() {
        return Vec::new();
    }
    let ends = vertex_distances(points);
    let total = ends[ends.len() - 1];
    let ground = |along: f64| {
        let height = world.height(point_at(points, &ends, along));
        if height.is_nan() {
            0.0
        } else {
            height
        }
    };
    let mut spans: Vec<(BridgeKind, f64, f64)> = bridges
        .iter()
        .map(|bridge| {
            let length = bridge.kind.pieces(bridge.length()) as f64 * PIECE;
            let over = (length - bridge.length()) / 2.0;
            let from = (bridge.from - over).min(total - length).max(0.0);
            (bridge.kind, from, (from + length).min(total))
        })
        .collect();
    // Two decks that would meet share the land between their banks.
    for index in 1..spans.len() {
        if spans[index].1 < spans[index - 1].2 {
            let middle = (bridges[index - 1].to + bridges[index].from) / 2.0;
            spans[index - 1].2 = middle;
            spans[index].1 = middle;
        }
    }
    let mut decks: Vec<Deck> = spans
        .iter()
        .map(|&(kind, from, to)| {
            let heights: Vec<f64> = places(&ends, from, to, RAMP_STEP)
                .into_iter()
                .map(ground)
                .collect();
            let highest = heights.iter().copied().fold(f64::MIN, f64::max);
            let water = heights.iter().copied().fold(f64::MAX, f64::min);
            let sides = [(0.0, from), (total, total - to)];
            // The original's deck stands so high over the bank it begins at, and at least
            // [`OVER_THE_WAY`] over what it passes (`docs/evidence/track-laying-rules-v1.md`).
            let wanted = match world.water_table() {
                Some(_) => (ground(from) + kind.clearance()).max(highest + OVER_THE_WAY),
                None => water + kind.clearance(),
            };
            let height = sides
                .iter()
                .map(|(end, room)| ground(*end) + STEEPEST_RAMP * room)
                .fold(wanted, f64::min)
                .max(highest);
            // Down to the ground where the path ends, at the latest.
            let falls = sides.map(|(end, room)| {
                let (way, foot) = if end > 0.0 { (1.0, to) } else { (-1.0, from) };
                let least = match world.water_table() {
                    Some(_) => ramp_fall(room, |away| height - ground(foot + way * away)),
                    None => RAMP_FALL,
                };
                if room > 0.0 {
                    least.max((height - ground(end)) / room)
                } else {
                    least
                }
            });
            Deck {
                kind,
                from,
                to,
                height,
                falls,
            }
        })
        .collect();
    for index in 1..decks.len() {
        if decks[index].from <= decks[index - 1].to {
            let height = decks[index].height.max(decks[index - 1].height);
            decks[index].height = height;
            decks[index - 1].height = height;
        }
    }
    let point = |along: f64, height: f64| RailPoint {
        along,
        at: point_at(points, &ends, along),
        height,
    };
    let mut raised = Vec::new();
    let mut land = 0.0;
    for index in 0..=decks.len() {
        let next = decks.get(index);
        let until = next.map_or(total, |deck| deck.from);
        if until > land {
            let before = index.checked_sub(1).map(|index| &decks[index]);
            let mut ramp: Vec<RailPoint> = Vec::new();
            let mut high = false;
            for along in places(&ends, land, until, RAMP_STEP) {
                let low = ground(along);
                let over = [
                    before.map(|deck| deck.height - (along - deck.to) * deck.falls[1]),
                    next.map(|deck| deck.height - (deck.from - along) * deck.falls[0]),
                ];
                let height = over.into_iter().flatten().fold(low, f64::max);
                ramp.push(point(along, height));
                if height > low + 1e-6 {
                    high = true;
                    continue;
                }
                // On the ground: a ramp ends here, and one may start.
                let foot = vec![point(along, low)];
                let points = std::mem::replace(&mut ramp, foot);
                if std::mem::take(&mut high) {
                    raised.push(Raised {
                        bridge: None,
                        points,
                    });
                }
            }
            if high {
                raised.push(Raised {
                    bridge: None,
                    points: ramp,
                });
            }
        }
        if let Some(deck) = next {
            raised.push(Raised {
                bridge: Some(deck.kind),
                points: places(&ends, deck.from, deck.to, f64::INFINITY)
                    .into_iter()
                    .map(|along| point(along, deck.height))
                    .collect(),
            });
            land = deck.to;
        }
    }
    raised
}

/// The steepest grade of each segment of a path, as
/// [`crate::track::steepest_grade`] takes it, with the height of a deck or a
/// ramp in place of the ground's where there is one.
pub fn grades(points: &[WorldPoint], raised: &[Raised], world: &dyn TrackWorld) -> Vec<f64> {
    let ends = vertex_distances(points);
    points
        .windows(2)
        .enumerate()
        .map(|(segment, pair)| {
            let (from, to) = (ends[segment], ends[segment + 1]);
            if !raised.iter().any(|one| one.from() < to && one.to() > from) {
                return crate::track::steepest_grade(pair[0], pair[1], world);
            }
            let length = to - from;
            let steps = (length / BUILD_STEP_UNITS).ceil().max(1.0);
            let height = |step: usize| {
                let along = from + length * step as f64 / steps;
                raised
                    .iter()
                    .find_map(|one| one.height(along))
                    .unwrap_or_else(|| world.height(point_at(points, &ends, along)))
            };
            (0..steps as usize)
                .map(|step| (height(step + 1) - height(step)).abs() / (length / steps))
                .fold(0.0, f64::max)
        })
        .collect()
}

/// Whether the track of a path is off the ground at `at`, a point of its line: over it or
/// under it.
pub fn is_raised(points: &[WorldPoint], at: WorldPoint, world: &dyn TrackWorld) -> bool {
    raised(points, world).iter().any(|one| {
        let under = one.bridge == Some(BridgeKind::Tunnel);
        one.points.windows(2).any(|pair| {
            let near = crate::track::nearest_on_segment(at, pair[0].at, pair[1].at);
            distance(near, at) < 1e-3
                && (under
                    || one
                        .height(pair[0].along + distance(pair[0].at, near))
                        .is_some_and(|height| height > world.height(at) + 0.5))
        })
    })
}
