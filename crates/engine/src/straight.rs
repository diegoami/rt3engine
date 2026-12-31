//! The way a computer's company lays a line, as the original does (`rivals` 8, #538,
//! `docs/evidence/rivals-building-v1.md`, *The original's way*): a straight stub out of each
//! new town, one bend between them, and what lies in between as it falls. Nothing here looks
//! for a cheap or a level way. Points are in world units.

use crate::bridge::{point_at, raised, vertex_distances, PIECE};
use crate::curve::bend_on;
use crate::exact::{times, Angles};
use crate::track::{distance, path_length, TrackWorld, WorldPoint, TERRAIN_CELL_UNITS as CELL};

/// How far from the town's marker the middle of its station lies (`0x00401300`).
const BESIDE: f64 = 1.4375 * CELL;
/// How far behind the station's middle a stub begins.
const BEHIND: f64 = CELL;
/// No bend between ends that are nearer than this, and one by their angles up to the second.
const NO_BEND: f64 = 12.0 * CELL;
const NEAR: f64 = 20.0 * CELL;
/// A bend by the angles lies between points so far on from the two ends.
const AHEAD: f64 = 3.0 * CELL;
/// Under the first between the ends, or with no more than the second on one side of the
/// bend, the line is begun at the end that is nearer to it.
const SHORT: f64 = 15.0 * CELL;
const SHORT_SIDE: f64 = 7.0 * CELL;
/// The slope beyond a bend is taken over this much, and may be so much in radians.
const SLOPE_OVER: f64 = 1.5 * CELL;
const MOST_SLOPE: f64 = 0.52;
/// What a piece turns at least, in radians, where it has to turn (`0x0049d380`).
const TURN: f64 = 0.1;
/// The radii that join two ends (`0x00498320`), and how many times the straight way a join
/// may be.
const RADII: [f64; 2] = [3.62 * CELL, 1.81 * CELL];
const MOST_AROUND: f64 = 2.0;
/// More pieces than a way across the largest map has.
const MOST_PIECES: usize = 20_000;

fn add(a: WorldPoint, b: WorldPoint, scale: f64) -> WorldPoint {
    [a[0] + b[0] * scale, a[1] + b[1] * scale]
}

fn between(a: WorldPoint, b: WorldPoint, part: f64) -> WorldPoint {
    [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]
}

fn heading(angles: Angles, from: WorldPoint, to: WorldPoint) -> f64 {
    angles.atan2(to[1] - from[1], to[0] - from[0])
}

fn direction(angles: Angles, angle: f64) -> WorldPoint {
    let (sin, cos) = angles.sin_cos(angle);
    [cos, sin]
}

/// An angle within half a turn either way.
fn turned(angle: f64) -> f64 {
    let angle = angle.rem_euclid(std::f64::consts::TAU);
    if angle > std::f64::consts::PI {
        angle - std::f64::consts::TAU
    } else {
        angle
    }
}

/// The straight track out of a town, on the axis through its marker, and its station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stub {
    /// Where it ends, on the side of the other town, and the unit direction out of it.
    pub end: WorldPoint,
    pub out: WorldPoint,
    /// Where it begins, behind the station.
    pub start: WorldPoint,
    /// The place on the track before the middle of the station, and on which side of the
    /// track that stands.
    pub stop: WorldPoint,
    pub side: WorldPoint,
}

impl Stub {
    /// Out of the town at `marker` towards `other`, as far as `reach` from the marker.
    pub fn new(marker: WorldPoint, other: WorldPoint, reach: f64) -> Stub {
        let away = [other[0] - marker[0], other[1] - marker[1]];
        let one = |positive: bool| if positive { 1.0 } else { -1.0 };
        let quarters = |at: f64| (at / CELL * 4.0) as i64;
        let (right, down) = match (quarters(marker[0]) + quarters(marker[1])) & 3 {
            0 => (1.0, 1.0),
            1 => (1.0, -1.0),
            2 => (-1.0, -1.0),
            _ => (-1.0, 1.0),
        };
        let (out, beside, side) = if away[0].abs() <= away[1].abs() {
            ([0.0, one(away[1] > 0.0)], [0.0, down], [right, 0.0])
        } else {
            ([one(away[0] > 0.0), 0.0], [right, 0.0], [0.0, down])
        };
        let stop = add(marker, beside, BESIDE);
        Stub {
            end: add(marker, out, reach),
            out,
            start: add(stop, out, -BEHIND),
            stop,
            side,
        }
    }
}

/// An end that a line is laid from or to: a stub's, or track that is there. The unit
/// direction is that in which the line leaves it.
pub type End = (WorldPoint, WorldPoint);

/// Where the line between two ends bends, as a part of the way from the first, and whether
/// it is laid from the first end to the bend before the other half. `height` is the
/// ground's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bend {
    pub at: WorldPoint,
    pub part: f64,
    pub first: bool,
}

/// `None` where the ends are too near for one: the line is laid from one to the other.
pub fn bend(
    angles: Angles,
    ends: [End; 2],
    height: &dyn Fn(WorldPoint) -> f64,
    water: &dyn Fn(WorldPoint) -> bool,
) -> Option<Bend> {
    let [(a, leaving), (b, meeting)] = ends;
    let apart = distance(a, b);
    if apart < NO_BEND {
        return None;
    }
    let (at, part) = if apart <= NEAR {
        let way = heading(angles, a, b);
        // The program keeps a piece's angle mirrored, down for up, and holds it against the
        // way's as if it were not. So a stub that runs up or down is followed backwards.
        let along = |out: WorldPoint| {
            let mirrored = -angles.atan2(out[1], out[0]);
            let off = turned(mirrored - way).abs();
            let back = off > std::f64::consts::FRAC_PI_2;
            let angle = if back { std::f64::consts::PI } else { 0.0 } + mirrored;
            let off = if back {
                std::f64::consts::PI - off
            } else {
                off
            };
            let (sin, cos) = angles.sin_cos(angle);
            (off, [cos, -sin])
        };
        let ((first, on), (last, over)) = (along(leaving), along(meeting));
        let sum = first + last;
        let part = if sum == 0.0 { 0.5 } else { first / sum };
        let part = part.clamp(0.25, 0.75);
        let (from, to) = (add(a, on, part * AHEAD), add(b, over, (1.0 - part) * AHEAD));
        (between(from, to, part), part)
    } else {
        let part = best_part(angles, [a, b], height, water);
        (between(a, b, part), part)
    };
    let from_a = apart * part;
    let first = if apart < SHORT || from_a <= SHORT_SIDE || apart - from_a <= SHORT_SIDE {
        part <= 0.5
    } else {
        height(a) < height(b)
    };
    Some(Bend { at, part, first })
}

/// The one of nine places on the way whose ground lies nearest to the line between the two
/// ends' heights, with favour for the middle.
fn best_part(
    angles: Angles,
    [a, b]: [WorldPoint; 2],
    height: &dyn Fn(WorldPoint) -> f64,
    water: &dyn Fn(WorldPoint) -> bool,
) -> f64 {
    let (low, rise) = (height(a), height(b) - height(a));
    let on = SLOPE_OVER / distance(a, b);
    let (mut least, mut best) = (f64::INFINITY, 0.5);
    for step in 0..9i32 {
        let part = f64::from(30 + 5 * step) / 100.0;
        let at = between(a, b, part);
        if water(at) {
            continue;
        }
        let favour = f64::from(20 - (20 - 5 * step).abs());
        let off = (height(at) - (low + rise * part)).abs() - favour + 50.0;
        if off >= least {
            continue;
        }
        let further = height(between(a, b, part + on));
        let slope = angles.atan((height(at) - further) / SLOPE_OVER).abs();
        let off = off * times(1.0 + slope, 3);
        if slope <= MOST_SLOPE && off < least {
            (least, best) = (off, part);
        }
    }
    best
}

/// The pieces from an end towards a point: each turns to it by 0.1 rad, or by what the arc
/// that is left needs. With the direction at the last.
fn towards(
    angles: Angles,
    (from, out): End,
    to: WorldPoint,
) -> Option<(Vec<WorldPoint>, WorldPoint)> {
    let mut points = vec![from];
    let (mut at, mut way) = (from, angles.atan2(out[1], out[0]));
    let mut left = distance(at, to);
    while left > PIECE {
        let off = turned(heading(angles, at, to) - way);
        let sine = angles.sin(off).abs();
        // Twice the angle to the target over the length of the arc to it.
        let needed = if sine < 1e-9 {
            0.0
        } else {
            2.0 * PIECE * sine / left
        };
        if off.abs() < 1e-6 {
            // Straight on, to within a piece.
            let pieces = (left / PIECE).ceil() - 1.0;
            points.push(add(at, direction(angles, way), pieces.max(1.0) * PIECE));
            break;
        }
        let turn = needed.max(TURN).min(off.abs());
        way += turn * off.signum();
        at = add(at, direction(angles, way), PIECE);
        points.push(at);
        if points.len() > MOST_PIECES {
            return None;
        }
        let now = distance(at, to);
        if now >= left && points.len() > 3 && off.abs() < TURN {
            break;
        }
        left = now;
    }
    Some((points, direction(angles, way)))
}

/// Joins two ends by an arc, a straight and an arc.
fn join(angles: Angles, (from, out): End, (to, leaving): End) -> Option<Vec<WorldPoint>> {
    let most = MOST_AROUND * distance(from, to);
    RADII.iter().find_map(|radius| {
        let rest = bend_on(angles, &[*radius], [(from, Some(out)), (to, Some(leaving))])?;
        let mut points = vec![from];
        points.extend(rest);
        (path_length(&points) <= most).then_some(points)
    })
}

/// A line between two ends: its points from the first to the second, how far along it the
/// bend is, and which half is laid first.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    pub points: Vec<WorldPoint>,
    pub bend: Option<(f64, bool)>,
}

/// `None` where the halves cannot be joined.
pub fn way(
    angles: Angles,
    ends: [End; 2],
    height: &dyn Fn(WorldPoint) -> f64,
    water: &dyn Fn(WorldPoint) -> bool,
) -> Option<Way> {
    let [a, b] = ends;
    let Some(bend) = bend(angles, ends, height, water) else {
        let points = join(angles, a, b)?;
        return Some(Way { points, bend: None });
    };
    if water(bend.at) {
        return None;
    }
    let (from, to) = if bend.first { (a, b) } else { (b, a) };
    let (mut points, out) = towards(angles, from, bend.at)?;
    let mut along = path_length(&points);
    points.extend(
        join(angles, (*points.last()?, out), to)?
            .into_iter()
            .skip(1),
    );
    if !bend.first {
        points.reverse();
        along = path_length(&points) - along;
    }
    Some(Way {
        points,
        bend: Some((along, bend.first)),
    })
}

/// The tangent of 0.8 rad: no piece lies on steeper ground (`0x004951f0`).
const STEEPEST: f64 = 1.029_638_557_050_364;
/// The pieces a bridge has at least.
const SHORTEST_BRIDGE: usize = 4;

/// Whether ground on the way is too steep for a piece, other than on a bridge, in a tunnel
/// or on the way to one. Each stretch is laid from the first of its two places along the
/// path to the second. Where it falls too steeply a bridge goes on to the first place that
/// is as high again (`0x004a2640`). Declared: the engine has such a bridge over water alone,
/// so the track lies on the ground there and costs what that does.
pub fn is_too_steep(points: &[WorldPoint], laid: &[(f64, f64)], world: &dyn TrackWorld) -> bool {
    let (ends, off) = (vertex_distances(points), raised(points, world));
    let height = |along: f64| world.height(point_at(points, &ends, along));
    laid.iter().any(|&(from, to)| {
        let pieces = ((to - from).abs() / PIECE) as usize;
        let along = |piece: usize| from + (to - from).signum() * PIECE * piece as f64;
        let heights: Vec<f64> = (0..=pieces).map(|piece| height(along(piece))).collect();
        let on_ground = |piece: usize| {
            let (a, b) = (along(piece), along(piece + 1));
            let (low, high) = (a.min(b), a.max(b));
            !off.iter().any(|one| one.from() < high && one.to() > low)
        };
        let mut piece = 0;
        while piece < pieces {
            let rise = heights[piece + 1] - heights[piece];
            if rise.abs() > STEEPEST * PIECE && on_ground(piece) {
                let beyond = (piece + SHORTEST_BRIDGE..=pieces)
                    .find(|other| rise < 0.0 && heights[*other] >= heights[piece]);
                let Some(bank) = beyond else {
                    return true;
                };
                piece = bank;
            } else {
                piece += 1;
            }
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANGLES: Angles = Angles::Rounded;

    fn cells(at: WorldPoint) -> WorldPoint {
        at.map(|part| part / CELL)
    }

    fn near(a: WorldPoint, b: WorldPoint, within: f64) -> bool {
        distance(cells(a), b) <= within
    }

    /// The four first lines of a game of the original on *Germantown*, in terrain cells: the
    /// two towns' markers, and of each stub the middles of its first and its last piece.
    type Line = ([WorldPoint; 2], [[WorldPoint; 2]; 2]);
    const LINES: [Line; 4] = [
        (
            [[402.53, 473.83], [446.36, 467.70]],
            [
                [[408.93, 473.81], [403.14, 473.83]],
                [[439.96, 467.72], [445.75, 467.73]],
            ],
        ),
        (
            [[188.33, 416.49], [238.49, 445.62]],
            [
                [[194.73, 416.50], [186.04, 416.49]],
                [[232.09, 445.60], [237.88, 445.62]],
            ],
        ),
        (
            [[364.49, 272.82], [340.37, 303.76]],
            [
                [[364.48, 279.22], [364.49, 273.43]],
                [[340.38, 297.36], [340.37, 306.05]],
            ],
        ),
        (
            [[422.59, 430.46], [464.73, 372.72]],
            [
                [[422.61, 424.06], [422.59, 432.75]],
                [[464.71, 379.12], [464.73, 373.33]],
            ],
        ),
    ];

    #[test]
    fn a_stub_lies_where_the_originals_does() {
        for (markers, seen) in LINES {
            let [a, b] = markers.map(|at| at.map(|part| part * CELL));
            for (stub, [end, start]) in [Stub::new(a, b, 6.4 * CELL), Stub::new(b, a, 6.4 * CELL)]
                .into_iter()
                .zip(seen)
            {
                assert!(near(stub.end, end, 0.05), "{stub:?} {end:?}");
                // Its last piece begins short of where it was to end.
                assert!(near(stub.start, start, 0.363), "{stub:?} {start:?}");
            }
        }
    }

    fn flat(_: WorldPoint) -> f64 {
        0.0
    }

    fn dry(_: WorldPoint) -> bool {
        false
    }

    /// Two ends that lead to each other along x, so many cells apart.
    fn apart(way: f64) -> [End; 2] {
        [([0.0; 2], [1.0, 0.0]), ([way * CELL, 0.0], [-1.0, 0.0])]
    }

    #[test]
    fn it_bends_from_twelve_cells_on_and_where_the_ground_lies_best() {
        assert_eq!(bend(ANGLES, apart(11.9), &flat, &dry), None);
        assert_eq!(bend(ANGLES, apart(12.0), &flat, &dry).unwrap().part, 0.5);
        assert_eq!(bend(ANGLES, apart(40.0), &flat, &dry).unwrap().part, 0.5);
        // The middle has 5 more favour than the two next to it. A hump of 3 there takes that,
        // with its slope, and one of 2 does not. The place before it looks up the hump.
        let hump = |height: f64| {
            move |at: WorldPoint| {
                if (at[0] / CELL - 20.0).abs() < 1.0 {
                    height
                } else {
                    0.0
                }
            }
        };
        assert_eq!(
            bend(ANGLES, apart(40.0), &hump(3.0), &dry).unwrap().part,
            0.55
        );
        assert_eq!(
            bend(ANGLES, apart(40.0), &hump(2.0), &dry).unwrap().part,
            0.5
        );
        let lake = |at: WorldPoint| (at[0] / CELL - 20.0).abs() < 1.0;
        assert_eq!(bend(ANGLES, apart(40.0), &flat, &lake).unwrap().part, 0.45);
    }

    #[test]
    fn it_begins_at_the_lower_end_and_a_short_one_at_the_nearer() {
        let up = |at: WorldPoint| at[0] / 100.0;
        let down = |at: WorldPoint| -at[0] / 100.0;
        assert!(bend(ANGLES, apart(40.0), &up, &dry).unwrap().first);
        assert!(!bend(ANGLES, apart(40.0), &down, &dry).unwrap().first);
        // Seven cells or less on a side: by the part alone, which is the middle.
        assert!(bend(ANGLES, apart(14.0), &down, &dry).unwrap().first);
        assert!(!bend(ANGLES, apart(14.0 + 1.1), &down, &dry).unwrap().first);
    }

    #[test]
    fn a_way_reaches_both_ends_and_runs_through_its_bend() {
        let ends = [
            ([0.0; 2], [1.0, 0.0]),
            ([40.0 * CELL, 25.0 * CELL], [0.0, -1.0]),
        ];
        for height in [
            &(|at: WorldPoint| at[0]) as &dyn Fn(WorldPoint) -> f64,
            &|at: WorldPoint| -at[0],
        ] {
            let way = way(ANGLES, ends, height, &dry).unwrap();
            assert_eq!(way.points[0], ends[0].0);
            assert_eq!(*way.points.last().unwrap(), ends[1].0);
            let (along, first) = way.bend.unwrap();
            assert_eq!(first, height([1.0, 0.0]) > 0.0);
            let at = point_at(&way.points, &vertex_distances(&way.points), along);
            assert!(
                distance(at, [20.0 * CELL, 12.5 * CELL]) < 2.0 * PIECE,
                "{at:?}"
            );
        }
    }

    #[test]
    fn a_join_takes_the_wide_arc_then_the_narrow_one_and_no_long_way_round() {
        let to = |x: f64, z: f64| ([x * CELL, z * CELL], [-1.0, 0.0]);
        let from = ([0.0; 2], [1.0, 0.0]);
        assert!(join(ANGLES, from, to(12.0, 6.0)).is_some());
        // Straight behind: around in full circles.
        assert_eq!(join(ANGLES, from, to(-3.0, 0.0)), None);
    }
}
