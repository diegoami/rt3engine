//! Track that bends (#353): from a point, leaving the way the track there
//! runs, by an arc, a straight and an arc to another point. It is a drafting
//! aid, as the route search is: the session judges the path it gives as it
//! judges any other, by its points.
//!
//! The arcs are polylines of at most [`ARC_STEP_DEGREES`] a vertex, so trains
//! run along the bend that is drawn. The original has a turning radius (its
//! manual, *Connections*); the radii here are declared.

use std::f64::consts::{PI, TAU};

use crate::exact::Angles;
use crate::track::{distance, is_built_over, validate_prefix, TrackWorld, WorldPoint};

/// Declared: the radii tried, the widest first, in world units.
pub const RADII: [f64; 5] = [276.0, 184.0, 138.0, 92.0, 60.0];

/// Declared: how far an arc turns at each vertex, at most.
pub const ARC_STEP_DEGREES: f64 = 10.0;

/// The bend a path may take at each of its two arcs, and in all.
const MOST_TURN: f64 = PI + 1e-9;

fn add(a: WorldPoint, b: WorldPoint, scale: f64) -> WorldPoint {
    [a[0] + b[0] * scale, a[1] + b[1] * scale]
}

fn angle(angles: Angles, direction: WorldPoint) -> f64 {
    angles.atan2(direction[1], direction[0])
}

fn direction(angles: Angles, angle: f64) -> WorldPoint {
    let (sin, cos) = angles.sin_cos(angle);
    [cos, sin]
}

/// An angle within half a rounding of a full turn counts as none.
fn positive(angle: f64) -> f64 {
    let turned = angle.rem_euclid(TAU);
    if turned > TAU - 1e-9 {
        0.0
    } else {
        turned
    }
}

/// An arc's vertices after its start: from `at`, running `heading`, turning
/// by `turn` radians to the side `side` (1 or -1) on radius `radius`.
fn arc(
    angles: Angles,
    (at, heading): (WorldPoint, f64),
    (side, turn): (f64, f64),
    radius: f64,
) -> Vec<WorldPoint> {
    if turn * radius < 1e-6 {
        return Vec::new();
    }
    let centre = add(at, direction(angles, heading + side * PI / 2.0), radius);
    let steps = (turn.to_degrees() / ARC_STEP_DEGREES).ceil().max(1.0) as usize;
    (1..=steps)
        .map(|step| {
            let turned = heading + side * turn * step as f64 / steps as f64;
            add(centre, direction(angles, turned - side * PI / 2.0), radius)
        })
        .collect()
}

/// The arc, straight and arc from `(from, h0)` to `(to, h1)` turning to the
/// sides `s0` and `s1`: how far each arc turns, and the straight's length.
fn legs(
    angles: Angles,
    (from, h0): (WorldPoint, f64),
    (to, h1): (WorldPoint, f64),
    (s0, s1): (f64, f64),
    radius: f64,
) -> Option<(f64, f64, f64)> {
    let c0 = add(from, direction(angles, h0 + s0 * PI / 2.0), radius);
    let c1 = add(to, direction(angles, h1 + s1 * PI / 2.0), radius);
    let (between, apart) = (
        angle(angles, [c1[0] - c0[0], c1[1] - c0[1]]),
        distance(c0, c1),
    );
    let (heading, straight) = if s0 == s1 {
        (between, apart)
    } else {
        // The inner tangent, where the circles are clear of each other.
        let straight = (apart * apart - 4.0 * radius * radius).max(-1.0).sqrt();
        if straight.is_nan() {
            return None;
        }
        (
            between + s0 * angles.atan2(2.0 * radius, straight),
            straight,
        )
    };
    let first = positive(s0 * (heading - h0));
    let last = positive(s1 * (h1 - heading));
    Some((first, straight, last))
}

/// The arc and straight from `(from, heading)` to `to`, turning to `side`:
/// how far the arc turns. `None` where `to` is inside the turning circle.
fn toward(
    angles: Angles,
    (from, heading): (WorldPoint, f64),
    to: WorldPoint,
    (side, radius): (f64, f64),
) -> Option<f64> {
    let centre = add(from, direction(angles, heading + side * PI / 2.0), radius);
    let away = distance(centre, to);
    if away < radius {
        return None;
    }
    let line =
        angle(angles, [to[0] - centre[0], to[1] - centre[1]]) + side * angles.asin(radius / away);
    Some(positive(side * (line - heading)))
}

/// The vertices after `from` of track that runs from `from` to `to`: straight
/// where neither end has a direction, else bending as widely as it can.
/// `leaving` is the unit direction the track at `from` leads out in, and
/// `meeting` the one the track at `to` leads out in, which the path runs
/// against. `None` where no bend of [`RADII`] gets there within half a turn.
pub fn bend(
    from: WorldPoint,
    leaving: Option<WorldPoint>,
    to: WorldPoint,
    meeting: Option<WorldPoint>,
) -> Option<Vec<WorldPoint>> {
    bend_on(Angles::Rounded, &RADII, [(from, leaving), (to, meeting)])
}

/// The same with the radii to try, in their order.
pub(crate) fn bend_on(
    angles: Angles,
    radii: &[f64],
    [(from, leaving), (to, meeting)]: [(WorldPoint, Option<WorldPoint>); 2],
) -> Option<Vec<WorldPoint>> {
    let (Some(start), end) = (leaving, meeting) else {
        // Only the far end has a direction: the same bend walked backwards.
        let Some(out) = meeting else {
            return Some(vec![to]);
        };
        let mut back = bend_on(angles, radii, [(to, Some(out)), (from, None)])?;
        back.pop();
        back.reverse();
        back.push(to);
        return Some(back);
    };
    let h0 = angle(angles, start);
    let sides = [1.0, -1.0];
    for &radius in radii {
        let mut best: Option<(f64, Vec<WorldPoint>)> = None;
        let mut offer = |length: f64, points: Vec<WorldPoint>| {
            if best.as_ref().is_none_or(|(least, _)| length < *least) {
                best = Some((length, points));
            }
        };
        match end {
            None => {
                for side in sides {
                    let Some(turn) = toward(angles, (from, h0), to, (side, radius)) else {
                        continue;
                    };
                    if turn > MOST_TURN {
                        continue;
                    }
                    let mut points = arc(angles, (from, h0), (side, turn), radius);
                    let last = points.last().copied().unwrap_or(from);
                    offer(turn * radius + distance(last, to), {
                        points.push(to);
                        points
                    });
                }
            }
            Some(out) => {
                let h1 = angle(angles, [-out[0], -out[1]]);
                for s0 in sides {
                    for s1 in sides {
                        let Some((first, straight, last)) =
                            legs(angles, (from, h0), (to, h1), (s0, s1), radius)
                        else {
                            continue;
                        };
                        if first > MOST_TURN || last > MOST_TURN {
                            continue;
                        }
                        let mut points = arc(angles, (from, h0), (s0, first), radius);
                        let turned = points.last().copied().unwrap_or(from);
                        let heading = h0 + s0 * first;
                        let ahead = add(turned, direction(angles, heading), straight);
                        if straight > 1e-6 {
                            points.push(ahead);
                        }
                        points.extend(arc(angles, (ahead, heading), (s1, last), radius));
                        // The end exactly, whatever the rounding made of it.
                        points.pop();
                        points.push(to);
                        offer((first + last) * radius + straight, points);
                    }
                }
            }
        }
        if let Some((_, points)) = best {
            return Some(without_repeats(from, points));
        }
    }
    None
}

/// The points without one that all but repeats the one before it. The last
/// is kept, since a join names it exactly.
fn without_repeats(from: WorldPoint, points: Vec<WorldPoint>) -> Vec<WorldPoint> {
    let end = *points.last().expect("a bend has an end");
    let mut kept = Vec::with_capacity(points.len());
    let mut last = from;
    for point in points {
        if distance(last, point) > 0.5 && distance(point, end) > 0.5 {
            kept.push(point);
            last = point;
        }
    }
    kept.push(end);
    kept
}

/// A polyline with its corners rounded, each as widely as half of the shorter
/// leg beside it allows. Where `leaving` and `meeting` are given (as for
/// [`bend`]) the ends bend out of the track there too. A corner whose arc the
/// world refuses, or that would lie in water, stays as it is.
pub fn round(
    points: &[WorldPoint],
    leaving: Option<WorldPoint>,
    meeting: Option<WorldPoint>,
    world: &dyn TrackWorld,
) -> Vec<WorldPoint> {
    round_by(points, [leaving, meeting], world, false)
}

/// The same with no bend that runs over any ground of a building. A path is asked for
/// buildings at some places alone, which lie elsewhere in a bend than in the whole of it: so
/// a line that [`round`] made can be refused.
pub(crate) fn round_strictly(
    points: &[WorldPoint],
    leaving: Option<WorldPoint>,
    meeting: Option<WorldPoint>,
    world: &dyn TrackWorld,
) -> Vec<WorldPoint> {
    round_by(points, [leaving, meeting], world, true)
}

fn round_by(
    points: &[WorldPoint],
    [leaving, meeting]: [Option<WorldPoint>; 2],
    world: &dyn TrackWorld,
    strictly: bool,
) -> Vec<WorldPoint> {
    let built_over = |piece: &[WorldPoint]| {
        let mut legs = piece.windows(2);
        legs.any(|leg| is_built_over(leg[0], leg[1], world))
    };
    let clear = |piece: &[WorldPoint]| {
        validate_prefix(piece, world).is_ok()
            && !(strictly && built_over(piece))
            && piece.windows(2).all(|pair| {
                let middle = [
                    (pair[0][0] + pair[1][0]) / 2.0,
                    (pair[0][1] + pair[1][1]) / 2.0,
                ];
                !world.is_water(middle) && !world.is_water(pair[1])
            })
    };
    let angles = world.angles();
    let mut line = points.to_vec();
    if let Some(out) = leaving {
        line = eased(angles, &line, out, &clear);
    }
    if let Some(out) = meeting {
        line.reverse();
        line = eased(angles, &line, out, &clear);
        line.reverse();
    }
    let mut rounded = vec![line[0]];
    for corner in line.windows(3) {
        let [a, b, c] = [corner[0], corner[1], corner[2]];
        let (before, after) = (distance(a, b), distance(b, c));
        let (h0, h1) = (
            angle(angles, [b[0] - a[0], b[1] - a[1]]),
            angle(angles, [c[0] - b[0], c[1] - b[1]]),
        );
        let left = positive(h1 - h0);
        let (side, turn) = if left <= PI {
            (1.0, left)
        } else {
            (-1.0, TAU - left)
        };
        let reach = before.min(after) / 2.0;
        let bent = (turn.to_degrees() > ARC_STEP_DEGREES * 1.5 && turn < PI * 0.9).then(|| {
            let radius = (reach / angles.tan(turn / 2.0)).min(RADII[0]);
            let tangent = radius * angles.tan(turn / 2.0);
            let start = add(b, direction(angles, h0), -tangent);
            let mut piece = vec![start];
            piece.extend(arc(angles, (start, h0), (side, turn), radius));
            piece
        });
        match bent.filter(|piece| clear(piece)) {
            Some(piece) => rounded.extend(piece),
            None => rounded.push(b),
        }
    }
    let end = *line.last().expect("a line has an end");
    rounded.push(end);
    let start = rounded.remove(0);
    let mut smooth = vec![start];
    smooth.extend(without_repeats(start, rounded));
    smooth
}

/// The line with its start bent out of track that leads out along `out`: the
/// nearest point of a later leg that a bend reaches takes the place of what
/// lies before it.
fn eased(
    angles: Angles,
    line: &[WorldPoint],
    out: WorldPoint,
    clear: &dyn Fn(&[WorldPoint]) -> bool,
) -> Vec<WorldPoint> {
    for leg in 0..line.len().saturating_sub(1).min(6) {
        let (a, b) = (line[leg], line[leg + 1]);
        let length = distance(a, b);
        let along = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        for part in [0.5, 0.9] {
            let on = add(a, along, length * part);
            // The rest of the line leads out of `on` backwards for `bend`.
            let back = [-along[0], -along[1]];
            let ends = [(line[0], Some(out)), (on, Some(back))];
            let Some(tail) = bend_on(angles, &RADII, ends) else {
                continue;
            };
            let mut piece = vec![line[0]];
            piece.extend(tail);
            let walked: f64 = piece.windows(2).map(|p| distance(p[0], p[1])).sum();
            if walked < 1.5 * distance(line[0], on) + 50.0 && clear(&piece) {
                piece.extend(&line[leg + 1..]);
                return piece;
            }
        }
    }
    line.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANGLES: Angles = Angles::Rounded;
    use crate::track::turn_degrees;

    const EAST: WorldPoint = [1.0, 0.0];

    fn turns(from: WorldPoint, leaving: WorldPoint, points: &[WorldPoint]) -> f64 {
        let mut line = vec![add(from, leaving, -10.0), from];
        line.extend(points);
        line.windows(3)
            .map(|p| turn_degrees(p[0], p[1], p[2]))
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_bend_leaves_along_the_track_and_ends_at_the_point() {
        for degrees in (-150..=150).step_by(15) {
            let to = add(
                [0.0, 0.0],
                direction(ANGLES, f64::from(degrees).to_radians()),
                900.0,
            );
            let points = bend([0.0, 0.0], Some(EAST), to, None).expect("reached");
            assert_eq!(points.last(), Some(&to));
            assert!(
                turns([0.0, 0.0], EAST, &points) <= ARC_STEP_DEGREES + 0.6,
                "{degrees}"
            );
        }
        assert_eq!(
            bend([0.0, 0.0], None, [5.0, 5.0], None),
            Some(vec![[5.0, 5.0]])
        );
        // Straight ahead is one straight leg.
        let ahead = bend([0.0, 0.0], Some(EAST), [500.0, 0.0], None);
        assert_eq!(ahead, Some(vec![[500.0, 0.0]]));
        // Right behind, close by, there is no room to turn.
        assert_eq!(bend([0.0, 0.0], Some(EAST), [-40.0, 5.0], None), None);
    }

    #[test]
    fn a_bend_meets_other_track_along_its_way() {
        for degrees in (0..360).step_by(30) {
            let out = direction(ANGLES, f64::from(degrees).to_radians());
            let to = [1500.0, 700.0];
            let points = bend([0.0, 0.0], Some(EAST), to, Some(out)).expect("reached");
            let mut line = vec![[0.0, 0.0]];
            line.extend(&points);
            line.push(add(to, out, -10.0));
            let most = turns([0.0, 0.0], EAST, &line[1..]);
            assert!(most <= ARC_STEP_DEGREES + 0.6, "{degrees}: {most}");
        }
        // With a direction at the far end alone, too.
        let back = bend([0.0, 0.0], None, [900.0, 0.0], Some([0.0, -1.0])).unwrap();
        assert_eq!(back.last(), Some(&[900.0, 0.0]));
        let last = [back[back.len() - 2], [900.0, 0.0], [900.0, 10.0]];
        assert!(turn_degrees(last[0], last[1], last[2]) < ARC_STEP_DEGREES);
    }

    /// Level ground with a house on one quarter of a cell.
    struct House([i64; 2]);

    impl TrackWorld for House {
        fn targets(&self) -> Vec<crate::track::SnapTarget> {
            Vec::new()
        }
        fn inside_map(&self, _: WorldPoint) -> bool {
            true
        }
        fn is_water(&self, _: WorldPoint) -> bool {
            false
        }
        fn height(&self, _: WorldPoint) -> f64 {
            10.0
        }
        fn footprints(&self) -> Vec<crate::track::Footprint> {
            Vec::new()
        }
        fn has_obstacles(&self) -> bool {
            true
        }
        fn building_at(&self, at: WorldPoint) -> Option<(usize, &str)> {
            (at.map(|part| (part / 23.0).floor() as i64) == self.0).then_some((1, "House"))
        }
    }

    /// A bend that is clear by itself can be refused in the whole line; one made strictly
    /// is not, wherever the house stands that leaves the corner itself free.
    #[test]
    fn a_line_with_strict_bends_is_never_refused() {
        let line = [[0.0, 0.0], [407.0, 0.0], [745.0, 338.0], [1_100.0, 338.0]];
        let (mut houses, mut refused) = (0, 0);
        for x in 0..48 {
            for z in -2..17 {
                let world = House([x, z]);
                let straight = line.windows(2);
                if straight
                    .into_iter()
                    .any(|leg| is_built_over(leg[0], leg[1], &world))
                {
                    continue;
                }
                houses += 1;
                let taken = |points: &[WorldPoint]| validate_prefix(points, &world).is_ok();
                refused += usize::from(!taken(&round(&line, None, None, &world)));
                let strict = round_strictly(&line, None, None, &world);
                assert!(taken(&strict), "a house at {x}, {z}");
            }
        }
        assert!(houses > 500 && refused > 0, "{refused} of {houses}");
    }
}
