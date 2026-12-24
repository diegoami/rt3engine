//! What track costs by the original's formula (`0x0048abf0`,
//! `docs/evidence/track-laying-rules-v1.md`, #394), in a game with a
//! [`crate::market`].
//!
//! The original charges for each piece of track by itself: what it lies over, how
//! it climbs, what carries it and the trees it takes. A path here is a line
//! without pieces, so it is cut into pieces of at most the original's length, and
//! rails are laid over them as the original lays its own (`0x00496070`). What is
//! exact and what is adapted is in `docs/evidence/locomotives-on-sale-v1.md`.

use crate::bridge::{bridges, point_at, raised, vertex_distances, BridgeKind, Raised, PIECE};
use crate::standing::{Carrier, Line};
use crate::track::{distance, TrackWorld, WorldPoint};
use std::sync::Arc;

/// What a piece on level ground costs before anything is added.
const PLAIN: f32 = 1_000.0;
/// For the rail's height over the ground, and for its grade.
const FILL: f32 = 100.0;
const FILL_POWER: f64 = 1.2;
const GRADE: f32 = 700.0;
const GRADE_POWER: f64 = 1.13;
/// The rail lies so high for nothing.
const FREE_FILL: f64 = 3.0;
/// The displayed grade in percent of a unit of rise along a piece.
const GRADE_PER_RISE: f64 = 0.509_28;
/// For a tree of the cell under a piece.
const TREE: f32 = 250.0;

/// Rails start this far over the ground, and never lie nearer than this.
const LAID_AT: f64 = 4.5;
const LEAST_AT: f64 = 1.5;
/// How often they are smoothed, and in how many parts a piece's ground is read.
const PASSES: usize = 3;
const PARTS: usize = 16;

/// How exactly a power is taken for a price, and for the search of a way.
const EXACT: u32 = 40;
const ROUGH: u32 = 14;

/// What the prices are multiplied by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Factors {
    /// Of all of it: the effect of events on track.
    pub overall: f64,
    /// Of what height and grade add.
    pub graded: f64,
    /// Of what a bridge adds.
    pub bridge: f64,
    /// Of all of it, by the difficulty (`0x005f3cf8`).
    pub level: f64,
}

/// A human's company pays this on *Easy*, as the start cash and the prices of
/// goods are *Easy*'s ([`crate::prices::START_CASH`]).
pub const EASY: f64 = 0.9;

impl Default for Factors {
    fn default() -> Factors {
        Factors {
            overall: 1.0,
            graded: 1.0,
            bridge: 1.0,
            level: EASY,
        }
    }
}

impl Factors {
    /// What a unit of track costs on level ground without trees.
    pub fn level_per_unit(&self) -> f64 {
        self.whole(self.on_the_ground(LAID_AT, 0.0, EXACT)) / PIECE
    }

    /// The original drops what is less than a dollar after each step, and counts
    /// in single precision.
    fn whole(&self, dollars: f32) -> f64 {
        let dollars = (dollars * self.overall as f32).trunc();
        f64::from((dollars * self.level as f32).trunc())
    }

    /// A piece that nothing carries, `over` the ground and with a displayed grade.
    fn on_the_ground(&self, over: f64, grade: f64, bits: u32) -> f32 {
        let graded = self.graded as f32;
        let fill = power((over - FREE_FILL).max(0.0), FILL_POWER, bits) as f32;
        let price = (fill * graded * FILL + PLAIN).trunc();
        (power(grade, GRADE_POWER, bits) as f32 * graded * GRADE + price).trunc()
    }

    fn on_a_bridge(&self, kind: BridgeKind) -> f32 {
        // The table's multiple of the track's price, the track in it.
        let times = kind.times_track();
        PLAIN + ((times - 1.0) * PLAIN * self.bridge as f32).trunc()
    }
}

/// `base` to the power of `exponent`, which is between 1 and 2. Square roots
/// alone are the same to the last bit on every machine, and a library's own
/// power is not. The exponent is taken to so many `bits`.
fn power(base: f64, exponent: f64, bits: u32) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    let (mut rest, mut root, mut product) = (exponent - 1.0, base, base);
    for _ in 0..bits {
        root = root.sqrt();
        rest *= 2.0;
        if rest >= 1.0 {
            rest -= 1.0;
            product *= root;
        }
    }
    product
}

/// Rails over a path cut into pieces.
#[derive(Debug, Clone, PartialEq)]
struct Laid {
    /// The length of a piece.
    piece: f64,
    /// The rails' height at the pieces' ends.
    rails: Vec<f64>,
}

/// Lays rails over the ground of a path, whose height across the track is
/// `ground`: over the highest of it, smoothed, and no lower than the ground lets
/// them. Where a bridge or a ramp holds them up they lie as it does. An end that joins
/// other rails lies as they do.
fn lay(
    length: f64,
    ground: &dyn Fn(f64) -> f64,
    carried: &[Raised],
    joined: [Option<f64>; 2],
) -> Laid {
    let count = (length / PIECE).ceil().max(1.0) as usize;
    let piece = length / count as f64;
    // The line the ground asks for: each piece's own, lifted to clear what is
    // between its ends.
    let mut asked = vec![f64::MIN; count + 1];
    for index in 0..count {
        let start = index as f64 * piece;
        let at = |part: usize| ground(start + piece * part as f64 / PARTS as f64);
        let (from, to) = (at(0), at(PARTS));
        let lift = (1..PARTS)
            .map(|part| at(part) - (from + (to - from) * part as f64 / PARTS as f64))
            .fold(0.0, f64::max);
        asked[index] = asked[index].max(from + lift);
        asked[index + 1] = to + lift;
    }
    let held: Vec<Option<f64>> = (0..=count)
        .map(|index| {
            let along = (index as f64 * piece).min(length);
            let found = carried.iter().find_map(|one| one.height(along))?;
            Some(found.max(asked[index] + LEAST_AT))
        })
        .collect();
    let mut rails: Vec<f64> = asked
        .iter()
        .zip(&held)
        .map(|(asked, held)| held.unwrap_or(asked + LAID_AT))
        .collect();
    for (end, height) in [(0, joined[0]), (count, joined[1])] {
        rails[end] = height.unwrap_or(rails[end]);
    }
    for _ in 0..PASSES {
        let before = rails.clone();
        for index in 1..count {
            if held[index].is_none() {
                let beside = before[index - 1] + before[index + 1];
                let smooth = before[index] * 0.5 + beside * 0.25;
                rails[index] = smooth.max(asked[index] + LEAST_AT);
            }
        }
    }
    Laid { piece, rails }
}

/// The height of the ground at a place, 0 where the map has none.
fn height_at(at: WorldPoint, world: &dyn TrackWorld) -> f64 {
    let height = world.height(at);
    if height.is_nan() {
        0.0
    } else {
        height
    }
}

/// What the ground asks of the rails at a place of the line from `a` to `b`. A
/// piece is as wide as it is long. The original reads the ground at both of its
/// edges and between them, and takes the highest and a quarter of the difference
/// on top.
fn asked_across(at: WorldPoint, a: WorldPoint, b: WorldPoint, world: &dyn TrackWorld) -> f64 {
    let long = distance(a, b);
    let middle = height_at(at, world);
    if long <= 0.0 {
        return middle;
    }
    let side = [(a[1] - b[1]) / long, (b[0] - a[0]) / long].map(|part| part * PIECE / 2.0);
    let (mut low, mut high) = (middle, middle);
    for way in [1.0, -1.0] {
        let edge = [at[0] + side[0] * way, at[1] + side[1] * way];
        // Nothing lies past the edge of the map.
        if world.inside_map(edge) {
            let height = height_at(edge, world);
            (low, high) = (low.min(height), high.max(height));
        }
    }
    high + (high - low) * 0.25
}

/// About what a short straight stretch on the ground costs, for the search of a
/// way: its rails are not smoothed.
pub(crate) fn roughly(
    a: WorldPoint,
    b: WorldPoint,
    factors: &Factors,
    world: &dyn TrackWorld,
) -> f64 {
    let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let [from, between, to] = [a, middle, b].map(|at| asked_across(at, a, b, world));
    let length = distance(a, b);
    let lift = (between - (from + to) / 2.0).max(0.0);
    let over = (from + to) / 2.0 + lift + LAID_AT - height_at(middle, world);
    let grade = (to - from).abs() * PIECE / length * GRADE_PER_RISE;
    let trees = f32::from(world.trees(middle)) * TREE;
    factors.whole(factors.on_the_ground(over, grade, ROUGH) + trees) * length / PIECE
}

/// About what a straight stretch over water costs, for the search of a way: its
/// decks by the piece, and the rest as level ground. A stretch from bank to bank has
/// no room for ramps.
pub(crate) fn roughly_over(
    points: &[WorldPoint],
    factors: &Factors,
    world: &dyn TrackWorld,
) -> f64 {
    let ground = crate::track::path_length(points) * factors.level_per_unit();
    bridges(points, world).iter().fold(ground, |sum, bridge| {
        let pieces = bridge.kind.pieces(bridge.length()) as f64;
        let deck = pieces * factors.whole(factors.on_a_bridge(bridge.kind));
        sum + deck - bridge.length() * factors.level_per_unit()
    })
}

/// What the ground asks of the rails at a distance along a path.
fn asked_along(points: &[WorldPoint], ends: &[f64], along: f64, world: &dyn TrackWorld) -> f64 {
    let at = point_at(points, ends, along);
    let last = points.len() - 2;
    let segment = ends[1..].partition_point(|end| *end < along).min(last);
    asked_across(at, points[segment], points[segment + 1], world)
}

/// The rails of a path as trains run over them.
#[derive(Debug, Clone, PartialEq)]
pub struct Rails {
    /// How far each point of the path is along it.
    pub ends: Vec<f64>,
    laid: Laid,
    decks: Vec<(f64, f64, BridgeKind)>,
    /// The line the path is, where it stood on the map: its rails lie as they did.
    stood: Option<(Arc<Vec<Line>>, usize)>,
}

impl Rails {
    /// Those of a line that stood on the map, as the path through `points` has it now.
    pub fn standing(points: &[WorldPoint], lines: &Arc<Vec<Line>>, line: usize) -> Rails {
        Rails {
            ends: vertex_distances(points),
            laid: Laid {
                piece: PIECE,
                rails: vec![0.0; 2],
            },
            decks: Vec::new(),
            stood: Some((Arc::clone(lines), line)),
        }
    }

    /// Lays them. `joined` are the heights of other rails at the ends.
    pub fn over(points: &[WorldPoint], joined: [Option<f64>; 2], world: &dyn TrackWorld) -> Rails {
        let ends = vertex_distances(points);
        let length = ends.last().copied().unwrap_or(0.0);
        if points.len() < 2 || length.is_nan() || length <= 0.0 {
            let flat = Laid {
                piece: PIECE,
                rails: vec![joined[0].unwrap_or(0.0); 2],
            };
            return Rails {
                ends,
                laid: flat,
                decks: Vec::new(),
                stood: None,
            };
        }
        let carried = raised(points, world);
        let across = |along: f64| asked_along(points, &ends, along, world);
        let decks = carried.iter();
        let decks = decks.filter_map(|one| Some((one.from(), one.to(), one.bridge?)));
        Rails {
            laid: lay(length, &across, &carried, joined),
            decks: decks.collect(),
            ends,
            stood: None,
        }
    }

    /// Their height at a distance along the path.
    pub fn height(&self, along: f64) -> f64 {
        if let Some((lines, line)) = &self.stood {
            return lines[*line].height_at(along);
        }
        let Laid { piece, rails } = &self.laid;
        let at = (along / piece).clamp(0.0, (rails.len() - 1) as f64);
        let from = (at as usize).min(rails.len() - 2);
        rails[from] + (rails[from + 1] - rails[from]) * (at - from as f64)
    }

    /// The bridge that carries them there.
    pub fn deck(&self, along: f64) -> Option<BridgeKind> {
        if let Some((lines, line)) = &self.stood {
            return match lines[*line].piece_at(along).carrier {
                Carrier::Built(kind) => Some(kind),
                _ => None,
            };
        }
        let mut decks = self.decks.iter();
        let deck = decks.find(|(from, to, _)| (*from..=*to).contains(&along));
        deck.map(|(_, _, kind)| *kind)
    }
}

/// What a path costs, in whole dollars.
pub fn cost(points: &[WorldPoint], factors: &Factors, world: &dyn TrackWorld) -> f64 {
    let ends = vertex_distances(points);
    let length = ends[ends.len() - 1];
    if points.len() < 2 || length.is_nan() || length <= 0.0 {
        return 0.0;
    }
    let ground = |along: f64| height_at(point_at(points, &ends, along), world);
    let across = |along: f64| asked_along(points, &ends, along, world);
    let carried = raised(points, world);
    let Laid { piece, rails } = lay(length, &across, &carried, [None; 2]);
    let pieces = rails.windows(2).enumerate().map(|(index, pair)| {
        let middle = (index as f64 + 0.5) * piece;
        let deck = carried
            .iter()
            .filter(|one| one.from() <= middle && middle <= one.to())
            .find_map(|one| one.bridge);
        let price = match deck {
            Some(kind) => factors.on_a_bridge(kind),
            None => {
                let over = (pair[0] + pair[1]) / 2.0 - ground(middle);
                // As steep over a whole piece.
                let rise = (pair[1] - pair[0]).abs() * PIECE / piece;
                factors.on_the_ground(over, rise * GRADE_PER_RISE, EXACT)
            }
        };
        let trees = f32::from(world.trees(point_at(points, &ends, middle)));
        factors.whole(price + trees * TREE)
    });
    pieces.sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_power_is_the_librarys_to_a_part_in_a_billion() {
        for base in [1e-6, 0.3, 1.0, 1.5, 6.0, 35.5, 900.0] {
            for exponent in [FILL_POWER, GRADE_POWER] {
                let (own, library) = (power(base, exponent, EXACT), base.powf(exponent));
                assert!((own - library).abs() <= library * 1e-9, "{base} {own}");
            }
        }
        assert_eq!(power(0.0, 1.2, EXACT), 0.0);
    }

    #[test]
    fn a_piece_costs_the_tables_price() {
        let even = Factors {
            level: 1.0,
            ..Factors::default()
        };
        assert_eq!(even.whole(PLAIN), 1_000.0);
        assert_eq!(even.whole(even.on_a_bridge(BridgeKind::Wood)), 5_000.0);
        assert_eq!(
            even.whole(even.on_a_bridge(BridgeKind::Suspension)),
            20_000.0
        );
        // 1000 + 100 × 1.5^1.2 = 1162.7, and 700 × 6^1.13 = 5301.5.
        assert_eq!(even.on_the_ground(4.5, 0.0, EXACT), 1_162.0);
        assert_eq!(even.on_the_ground(3.0, 6.0, EXACT), 6_301.0);
        let easy = Factors::default();
        assert_eq!(easy.whole(PLAIN), 900.0);
        assert_eq!(easy.whole(5_000.0), 4_500.0);
        let dear = Factors {
            overall: 1.15,
            bridge: 0.5,
            ..Factors::default()
        };
        assert_eq!(dear.whole(PLAIN), 1_035.0);
        assert_eq!(dear.on_a_bridge(BridgeKind::Wood), 3_000.0);
    }

    #[test]
    fn rails_are_smoothed_over_the_ground() {
        // Level: 4.5 over it everywhere.
        let level = lay(3.0 * PIECE, &|_| 10.0, &[], [None; 2]);
        assert_eq!(level.rails, vec![14.5; 4]);
        // A bank of 40 over one piece: the ends stay, the rest lean over it.
        let bank = |along: f64| ((along - 3.0 * PIECE) / PIECE).clamp(0.0, 1.0) * 40.0;
        let laid = lay(8.0 * PIECE, &bank, &[], [None; 2]);
        assert_eq!(laid.rails.len(), 9);
        assert_eq!((laid.rails[0], laid.rails[8]), (4.5, 44.5));
        let steepest = laid.rails.windows(2).map(|pair| pair[1] - pair[0]);
        let steepest = steepest.fold(0.0, f64::max);
        assert!(steepest < 30.0, "{steepest}");
        for (index, rail) in laid.rails.iter().enumerate() {
            assert!(*rail >= bank(index as f64 * PIECE) + LEAST_AT);
        }
    }
}
