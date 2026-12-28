//! Track as a railway (visual task V5): **declared geometry**, as the rest
//! of the mesh is.
//!
//! What is drawn depends on the pixels a cell has:
//!
//! - from [`CLOSE_PIXELS`]: a bed with a verge in the grade's colour, two
//!   rails [`RAIL_OFFSET`] either side of the line, and sleepers under
//!   them. An end that meets something lies on a diamond plate; one that
//!   meets nothing has a buffer stop;
//! - from [`STRIP_PIXELS`]: a flat strip with a centre line
//!   ([`crate::mesh`]), a dashed strip for a draft;
//! - below: a line of a constant width in pixels, dashed for a draft.
//!
//! A draft has no rails at any zoom: its bed is dashes.
//!
//! **Bridges.** Where a path is off the ground ([`RaisedTrack`]) the same
//! things lie on a level deck or on a ramp in place of the terrain. A ramp
//! stands on a bank of earth. A deck a host has no models for is drawn here:
//! planks on posts, and for a suspension bridge two towers and their cables.
//!
//! **On the ground exactly.** Everything here but the buffer stop is laid
//! on the terrain by cutting it along the edges of the drawn terrain's own
//! triangles ([`Surface::lay`]), so a layer is everywhere its lift above
//! the ground that is drawn: the ground never comes through on a crease,
//! and layers of two paths that cross keep one order at every turn of the
//! camera. The lifts end with the rails' top at [`TRACK_LIFT`], where a
//! host stands a vehicle's wheels.
//!
//! **Thin things stay whole.** A strip narrower than a pixel breaks up on
//! the screen. The rails, the sleepers and the far line are therefore at
//! least about a pixel wide as seen: their width in the world grows with
//! the foreshortening of their direction ([`units_per_pixel`]). Where the
//! two rails could not be told apart, one line takes their place.
//!
//! The arithmetic is IEEE basic operations and square roots, rounded to
//! the scene's fixed point before the projection, as elsewhere in the mesh.

use client_core::scene::{
    spans, Beside, BridgeKind, BuildingKind, FixedPoint, GradeBand, Item, OnLine, RaisedTrack,
    Scene, Span, SpanPart, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT, LANE,
};
use client_core::track::grade_band;
use raster2d::palette;
use raster2d::Rgb;

use crate::mesh::{self, Colours, CELL, H, TRACK_LIFT};
use crate::raster::{shaded, Layer as Sheet, Stop, Stretch, Strip, Target, Tints};
use crate::Camera3;

/// Track is drawn with its rails and sleepers from this many pixels a cell.
pub const CLOSE_PIXELS: i64 = 64;
/// The same through a lens, where the front of the picture is nearer.
const LENS_PIXELS: f64 = 20.0;
/// Track is drawn as a strip of its own width from this many.
pub const STRIP_PIXELS: i64 = 32;
/// Each rail is this far from the middle, in world units: the original's
/// vehicles have their wheels there (47 to 52 sixteenths of a unit).
pub const RAIL_OFFSET: f64 = 3.0;
/// A rail's width; it is drawn wider where that is under a pixel.
pub const RAIL_WIDTH: f64 = 0.75;
/// Half the width of the bed with its verges, and without them.
pub const BED_HALF_WIDTH: f64 = 6.0;
pub const BALLAST_HALF_WIDTH: f64 = 5.0;
/// Half a sleeper's length, its width, and the distance between two.
pub const SLEEPER_HALF_LENGTH: f64 = 4.5;
pub const SLEEPER_WIDTH: f64 = 2.5;
pub const SLEEPER_SPACING: f64 = 8.0;
/// So long is a piece of the original's track.
const PIECE: f64 = 100.0 / 3.0;
/// A draft's dashes: how long one is and how far apart they start. Each is
/// at least [`DASH_PIXELS`] long as seen from above.
pub const DASH_LENGTH: f64 = 16.0;
pub const DASH_SPACING: f64 = 28.0;
pub const DASH_PIXELS: f64 = 6.0;
/// The far line's width in pixels, and that of the lighter line on it.
pub const FAR_LINE_PIXELS: f64 = 3.2;
pub const FAR_CORE_PIXELS: f64 = 1.5;
/// How many pixels each of two far lines lies from the middle, at least.
pub const FAR_LANE_PIXELS: f64 = 1.5;
/// A line is widened for a slope that turns from the camera by at most this
/// much over what level ground takes.
pub const FORESHORTENED: f64 = 2.0;
/// How far a join's plate reaches from the end it marks.
pub const JOIN_REACH: f64 = 10.0;
/// An end this close to a line or an area meets it, in world units.
pub const JOIN_TOLERANCE: f64 = 1.0;
/// A station's point is this close to its footprint: the engine's own
/// offset of 8, and the tolerance.
pub const STATION_REACH: f64 = 9.0;

// The layers' heights over the ground, in the scene's 1/16 height unit. A
// drawn point is rounded by up to one of them, so layers are further apart.
const VERGE: i64 = 6;
const BALLAST: i64 = 10;
const PLATE: i64 = 14;
const SLEEPER: i64 = 18;
const DRAFT_BED: i64 = 22;
const RAIL_FOOT: i64 = 26;
const DRAFT_SLEEPER: i64 = 27;
const RAIL_TOP: i64 = TRACK_LIFT * H;
/// Over the strip and the centre line of the middle zoom.
const DRAFT_STRIP: i64 = 4 * H;
const FAR_LINE: i64 = 2 * H;
const FAR_CORE: i64 = 3 * H;

/// The original's bank, from the model that ends its track (`TrackCapST_Cap.3dp`): level so
/// far to either side, down to its shoulder there, and faded out into the ground here.
pub const BANK_TOP: f64 = 11.88;
const BANK_SHOULDER: f64 = 15.38;
const BANK_FOOT: f64 = 19.25;
/// The sheet is 512 texels wide; how many of them a unit has across it for gravel, and for
/// rails and sleepers, whose rails are so 6 units apart.
const GRAVEL_TEXELS: f64 = 128.0 / BANK_FOOT;
const RAIL_TEXELS: f64 = 24.2 / 6.0;
/// The middles of the strips on it, half as many texels as rails with sleepers are wide,
/// and how many units their pieces are long: 256 texels of gravel, and 128.
const GRAVEL_MIDDLE: f64 = 384.0;
const RAIL_MIDDLE: f64 = 34.7;
const RAIL_HALF: f64 = 23.0;
const GRAVEL_LONG: f64 = 256.0 / GRAVEL_TEXELS;
const RAIL_LONG: f64 = 128.0 / RAIL_TEXELS;
/// The heights of the bank's top, its shoulder and its foot, and of the sleepers.
const BANK_HIGH: i64 = 22;
const SHOULDER_HIGH: i64 = 5;
const FOOT_HIGH: i64 = 3;
const SLEEPERS_HIGH: i64 = 26;
/// A raised bank has walls that go out by so much for each unit down, as its section does.
const WALL_SLOPE: f64 = 3.87 / 10.83;
/// The stones of a wall on the sheet, from its top down, and those of a low bank, which is
/// gravel; and how high a bank has stones.
const WALL_STONES: [f64; 2] = [99.0, 25.0];
const WALL_GRAVEL: [f64; 2] = [463.0, 493.0];
const STONES_FROM: f64 = 8.0;
/// A wall goes so far down into the ground.
const INTO_GROUND: f64 = 2.0;
/// The bank of a ramp in the gravel's own tone.
const GRAVEL_COLOUR: Rgb = [104, 101, 96];

const BALLAST_COLOUR: Rgb = [150, 142, 130];
const SLEEPER_COLOUR: Rgb = [84, 60, 42];
const RAIL_COLOUR: Rgb = [226, 230, 236];
const RAIL_FOOT_COLOUR: Rgb = [58, 52, 50];
const PLATE_COLOUR: Rgb = [246, 226, 150];
const BUFFER_COLOUR: Rgb = [214, 44, 36];
const DRAFT_SLEEPER_COLOUR: Rgb = [250, 246, 230];
const FAR_CASING_COLOUR: Rgb = [44, 38, 36];
const FAR_SAVED_COLOUR: Rgb = [206, 176, 132];
const EARTH_COLOUR: Rgb = [126, 112, 78];
const PLANK_COLOUR: Rgb = [158, 116, 74];
const POST_COLOUR: Rgb = [112, 80, 52];
const STEEL_COLOUR: Rgb = [132, 74, 62];
const PORTAL_COLOUR: Rgb = [168, 160, 148];
/// A tunnel's portal: half the width of its opening, and how high it is.
const PORTAL_HALF_WIDTH: f64 = 8.0;
const PORTAL_HEIGHT: i64 = 24 * H;
/// How much wider than the far line a bridge's is.
const FAR_BRIDGE: f64 = 1.6;
/// A declared deck's half width and its depth, in world units.
const DECK_HALF_WIDTH: f64 = 7.0;
const DECK_DEPTH: i64 = 4 * H;
/// A ramp's bank goes out by this much for each unit it is high.
const BANK_SLOPE: f64 = 0.6;
/// How high a declared tower stands over its deck, and how far its cables
/// hang down to at the span's ends.
const TOWER_HEIGHT: i64 = 110 * H;
const CABLE_FOOT: i64 = 10 * H;
/// Half the length of a suspension bridge's section.
const SECTION_HALF: f64 = 166.5;

/// A point or a direction on the ground, in world units.
type Ground = [f64; 2];

fn units(point: FixedPoint) -> Ground {
    point.map(|value| value as f64 / FIXED_PER_UNIT as f64)
}

fn fixed(point: Ground) -> FixedPoint {
    point.map(|value| (value * FIXED_PER_UNIT as f64).round() as i64)
}

fn plus(a: Ground, b: Ground, scale: f64) -> Ground {
    [a[0] + b[0] * scale, a[1] + b[1] * scale]
}

fn dot(a: Ground, b: Ground) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Ground, b: Ground) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn span(a: Ground, b: Ground) -> f64 {
    let d = plus(b, a, -1.0);
    dot(d, d).sqrt()
}

/// The left-hand normal of a unit direction.
fn normal(along: Ground) -> Ground {
    [-along[1], along[0]]
}

/// `base` brought half way to white: a draft's tone.
fn pale(base: Rgb) -> Rgb {
    base.map(|channel| channel / 2 + 127)
}

/// The world units one pixel covers across a line that runs `along` (a unit
/// direction) on ground that rises `rise` a unit along `x` and `z`: more
/// where the camera's tilt foreshortens the line's width. Ground seen
/// nearly edge on counts as at most [`FORESHORTENED`] times the level.
fn units_per_pixel(camera: &Camera3, along: Ground, rise: Ground) -> f64 {
    if camera.reach().is_some() {
        // Laid once for every turn and tilt.
        return 1.0 / camera.scale();
    }
    let angle = |value: i64| value as f64 / f64::from(1 << 30);
    let (sin_yaw, cos_yaw) = (angle(camera.sin_yaw), angle(camera.cos_yaw));
    let (sin_pitch, cos_pitch) = (angle(camera.sin_pitch), angle(camera.cos_pitch));
    let seen = |way: Ground, rise: Ground| {
        [
            way[0] * cos_yaw - way[1] * sin_yaw,
            (way[0] * sin_yaw + way[1] * cos_yaw) * sin_pitch + dot(way, rise) * cos_pitch,
        ]
    };
    let units = |rise: Ground| {
        let (line, across) = (seen(along, rise), seen(normal(along), rise));
        dot(line, line).sqrt() / cross(line, across).abs()
    };
    let level = units([0.0, 0.0]);
    let sloped = units(rise);
    let widest = FORESHORTENED * level;
    // A comparison with a division by zero is false, and takes the limit.
    let units = if sloped < widest { sloped } else { widest };
    units * CELL_UNITS as f64 / camera.px_per_cell() as f64
}

/// How much wider than a pixel a strip is laid to show whole: what the
/// rounding of its edges to 1/16 unit, on the ground and in height, can
/// take off its width, and half as much again.
fn rounding(camera: &Camera3) -> f64 {
    if camera.reach().is_some() {
        return 0.0;
    }
    let tangent = camera.cos_pitch as f64 / camera.sin_pitch as f64;
    1.5 * (1.0 + tangent) / FIXED_PER_UNIT as f64
}

/// The deck or the ramp under one leg of raised track: its heights at the
/// leg's two ends.
#[derive(Clone, Copy)]
struct Plane {
    from: Ground,
    along: Ground,
    length: f64,
    heights: [i64; 2],
}

impl Plane {
    fn height(&self, point: Ground) -> i64 {
        let part = dot(plus(point, self.from, -1.0), self.along) / self.length;
        let [low, high] = self.heights.map(|height| height as f64);
        (low + (high - low) * part.clamp(0.0, 1.0)).round() as i64
    }

    fn rise(&self) -> Ground {
        let [low, high] = self.heights.map(|height| height as f64 / H as f64);
        self.along.map(|part| part * (high - low) / self.length)
    }
}

/// The ground as it is drawn: the terrain's heights on blocks of `step`
/// cells, each two triangles, and the part of it the frame can show.
struct Surface<'a> {
    terrain: &'a TerrainLayer,
    step: i64,
    /// `None` without a terrain: everything lies at height zero.
    shown: Option<(f64, f64, f64, f64)>,
    /// What track lies on in place of the ground, for the leg being drawn.
    plane: Option<Plane>,
}

impl Surface<'_> {
    /// Whether a thing within `reach` of the points can be in the frame.
    fn shows(&self, points: &[Ground], reach: f64) -> bool {
        let Some((x_low, x_high, z_low, z_high)) = self.shown else {
            return true;
        };
        let any = |test: &dyn Fn(&Ground) -> bool| points.iter().any(test);
        any(&|p| p[0] + reach >= x_low)
            && any(&|p| p[0] - reach <= x_high)
            && any(&|p| p[1] + reach >= z_low)
            && any(&|p| p[1] - reach <= z_high)
    }

    /// How the drawn ground rises a unit along `x` and `z` in the triangle
    /// under a point; level off the map.
    fn rise(&self, point: Ground) -> Ground {
        if let Some(plane) = &self.plane {
            return plane.rise();
        }
        let (rows, cols) = (self.terrain.rows as i64, self.terrain.cols as i64);
        let [x, z] = fixed(point);
        let block = self.step * CELL;
        let inside = |value: i64, vertices: i64| (0..(vertices - 1) * CELL).contains(&value);
        if self.shown.is_none() || !inside(x, cols) || !inside(z, rows) {
            return [0.0, 0.0];
        }
        let (c0, r0) = (x / block * self.step, z / block * self.step);
        let (c1, r1) = (
            (c0 + self.step).min(cols - 1),
            (r0 + self.step).min(rows - 1),
        );
        let height = |c: i64, r: i64| self.terrain.heights[(r * cols + c) as usize];
        let (u, v) = (x - c0 * CELL, z - r0 * CELL);
        let (width, depth) = ((c1 - c0) * CELL, (r1 - r0) * CELL);
        let (start, end) = (height(c0, r0), height(c1, r1));
        let (along_x, along_z) = if u * depth >= v * width {
            (height(c1, r0) - start, end - height(c1, r0))
        } else {
            (end - height(c0, r1), height(c0, r1) - start)
        };
        [along_x as f64 / width as f64, along_z as f64 / depth as f64]
    }

    /// The world units one pixel covers across a line along `along` over a
    /// leg: the most of any place on it, a sample each eighth of a cell.
    fn pixel(&self, camera: &Camera3, leg: &Leg, along: Ground) -> f64 {
        let samples = (leg.length / (CELL_UNITS / 8) as f64)
            .ceil()
            .clamp(1.0, 64.0);
        (0..samples as usize)
            .map(|index| (index as f64 + 0.5) / samples * leg.length)
            .map(|at| self.rise(plus(leg.from, leg.along, at)))
            .map(|rise| units_per_pixel(camera, along, rise))
            .fold(0.0, f64::max)
    }

    /// Lays a convex polygon on the drawn ground, `lift` sixteenths of a
    /// unit above it: cut along the edges of the ground's triangles, each
    /// piece lying in its triangle's plane and shaded by it. What is off
    /// the map is left out. A polygon with no area draws nothing.
    fn lay(
        &self,
        target: &mut Target,
        camera: &Camera3,
        polygon: &[Ground],
        lift: i64,
        colour: Rgb,
    ) {
        self.pieces(polygon, |points, slope| {
            for point in points.iter_mut() {
                point[1] += lift;
            }
            fan(target, camera, points, shaded(colour, slope));
        });
    }

    /// The pieces of a polygon on the drawn ground, each with its slope.
    fn pieces(&self, polygon: &[Ground], mut piece_of: impl FnMut(&mut [[i64; 3]], [i128; 3])) {
        let mut polygon = polygon.to_vec();
        let area: f64 = (0..polygon.len())
            .map(|index| cross(polygon[index], polygon[(index + 1) % polygon.len()]))
            .sum();
        // A face is seen from above when its loop's area is positive.
        if area < 0.0 {
            polygon.reverse();
        } else if area == 0.0 || !area.is_finite() {
            return;
        }
        if let Some(plane) = &self.plane {
            let mut points: Vec<[i64; 3]> = polygon
                .iter()
                .map(|point| {
                    let [x, z] = fixed(*point);
                    [x, plane.height(*point), z]
                })
                .collect();
            let unit = (1 << 20) as f64;
            let [x, z] = plane.rise().map(|part| (-part * unit) as i128);
            piece_of(&mut points, [x, unit as i128, z]);
            return;
        }
        if self.shown.is_none() {
            let mut points: Vec<[i64; 3]> = polygon
                .iter()
                .map(|point| fixed(*point))
                .map(|[x, z]| [x, 0, z])
                .collect();
            piece_of(&mut points, [0, 1, 0]);
            return;
        }
        let (rows, cols) = (self.terrain.rows as i64, self.terrain.cols as i64);
        let block = (self.step * CELL_UNITS) as f64;
        // The first and the last block of a side the polygon touches.
        let range = |axis: usize, vertices: i64| {
            let low = polygon.iter().map(|p| p[axis]).fold(f64::MAX, f64::min);
            let high = polygon.iter().map(|p| p[axis]).fold(f64::MIN, f64::max);
            let last = (vertices - 2) / self.step;
            (
                ((low / block).floor() as i64).max(0),
                ((high / block).floor() as i64).min(last),
            )
        };
        let ((c_first, c_last), (r_first, r_last)) = (range(0, cols), range(1, rows));
        for r in r_first..=r_last {
            let (r0, r1) = (r * self.step, ((r + 1) * self.step).min(rows - 1));
            for c in c_first..=c_last {
                let (c0, c1) = (c * self.step, ((c + 1) * self.step).min(cols - 1));
                let corner = |c: i64, r: i64| [(c * CELL_UNITS) as f64, (r * CELL_UNITS) as f64];
                let (a, b, e, d) = (
                    corner(c0, r0),
                    corner(c1, r0),
                    corner(c1, r1),
                    corner(c0, r1),
                );
                let height = |c: i64, r: i64| self.terrain.heights[(r * cols + c) as usize];
                let (ha, he) = (height(c0, r0), height(c1, r1));
                // On either triangle the height goes from the first corner
                // to the last by one side along x and another along z.
                let (width, depth) = ((c1 - c0) * CELL, (r1 - r0) * CELL);
                for (triangle, rise_x, rise_z) in [
                    ([a, b, e], height(c1, r0) - ha, he - height(c1, r0)),
                    ([a, e, d], he - height(c0, r1), height(c0, r1) - ha),
                ] {
                    let mut piece = polygon.clone();
                    for side in 0..3 {
                        piece = cut(&piece, triangle[side], triangle[(side + 1) % 3]);
                    }
                    if piece.len() < 3 {
                        continue;
                    }
                    let mut points: Vec<[i64; 3]> = piece
                        .iter()
                        .map(|point| fixed(*point))
                        .map(|[x, z]| {
                            let (u, v) = (x - c0 * CELL, z - r0 * CELL);
                            let (width, depth) = (i128::from(width), i128::from(depth));
                            let rise = (i128::from(rise_x) * i128::from(u) * depth
                                + i128::from(rise_z) * i128::from(v) * width)
                                .div_euclid(width * depth);
                            [x, ha + rise as i64, z]
                        })
                        .collect();
                    let slope = [
                        -i128::from(rise_x) * i128::from(depth),
                        i128::from(width) * i128::from(depth),
                        -i128::from(rise_z) * i128::from(width),
                    ];
                    piece_of(&mut points, slope);
                }
            }
        }
    }
}

/// Draws a convex loop of points in one colour.
fn fan(target: &mut Target, camera: &Camera3, points: &[[i64; 3]], colour: Rgb) {
    for index in 1..points.len().saturating_sub(1) {
        mesh::flat(
            target,
            camera,
            [points[0], points[index], points[index + 1]],
            colour,
        );
    }
}

/// What of the convex `polygon` is on the left of the line `from → to`, or
/// on it.
fn cut(polygon: &[Ground], from: Ground, to: Ground) -> Vec<Ground> {
    let edge = plus(to, from, -1.0);
    let side = |point: Ground| cross(edge, plus(point, from, -1.0));
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for index in 0..polygon.len() {
        let (here, next) = (polygon[index], polygon[(index + 1) % polygon.len()]);
        let (s, t) = (side(here), side(next));
        if s >= 0.0 {
            kept.push(here);
        }
        if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
            // From the same end whichever triangle asks, so that two
            // triangles cut their common edge at one point.
            let (p, q, s, t) = if s > 0.0 {
                (here, next, s, t)
            } else {
                (next, here, t, s)
            };
            kept.push(plus(p, plus(q, p, -1.0), s / (s - t)));
        }
    }
    kept
}

/// One straight leg of a line, and what a strip's offsets to its left are
/// taken along at its two ends: the leg's own normal at a free end, the
/// mitre at a bend.
#[derive(Clone, Copy)]
struct Leg {
    from: Ground,
    to: Ground,
    along: Ground,
    length: f64,
    /// The distance along the line at which the leg starts.
    start: f64,
    /// The offsets' direction at each end.
    sides: [Ground; 2],
    /// Whether the bend at the leg's end is too sharp for a mitre, and the
    /// normal of the leg after it: its outside is then filled apart.
    wedge: Option<Ground>,
    /// The leg's place among the line's own, for its grade.
    index: usize,
}

/// The legs of a line, mitred for strips up to `half` wide on a side. A
/// leg of no length is left out.
fn legs(line: &[Ground], half: f64) -> Vec<Leg> {
    let mut legs: Vec<Leg> = Vec::new();
    let mut start = 0.0;
    for (index, pair) in line.windows(2).enumerate() {
        let length = span(pair[0], pair[1]);
        if length == 0.0 || !length.is_finite() {
            continue;
        }
        let step = plus(pair[1], pair[0], -1.0);
        let along = [step[0] / length, step[1] / length];
        let side = normal(along);
        legs.push(Leg {
            from: pair[0],
            to: pair[1],
            along,
            length,
            start,
            sides: [side, side],
            wedge: None,
            index,
        });
        start += length;
    }
    for index in 1..legs.len() {
        let (before, after) = (normal(legs[index - 1].along), normal(legs[index].along));
        let cosine = dot(before, after);
        // How far the inside of the bend takes the strip's edge back.
        let inset = cross(before, after).abs() / (1.0 + cosine) * half;
        let room = legs[index - 1].length.min(legs[index].length) / 2.0;
        if cosine > 0.0 && inset <= room {
            let sum = plus(before, after, 1.0);
            let mitre = [sum[0] / (1.0 + cosine), sum[1] / (1.0 + cosine)];
            legs[index - 1].sides[1] = mitre;
            legs[index].sides[0] = mitre;
        } else {
            legs[index - 1].wedge = Some(after);
        }
    }
    legs
}

/// Where a raised stretch begins and ends on leg `index` of a line, in world
/// units along the leg.
fn on_leg((from, to): (OnLine, OnLine), index: usize, length: f64) -> Option<(f64, f64)> {
    let units = |steps: i64| steps as f64 / FIXED_PER_UNIT as f64;
    if index < from.0 || index > to.0 {
        return None;
    }
    let low = if index == from.0 { units(from.1) } else { 0.0 };
    let high = if index == to.0 {
        units(to.1).min(length)
    } else {
        length
    };
    (low < high).then_some((low, high))
}

/// A leg in parts, none longer than a piece of the original's.
fn in_pieces(leg: Leg) -> Vec<Leg> {
    let count = (leg.length / PIECE).ceil().max(1.0);
    let side = normal(leg.along);
    let part = |nth: usize| {
        let (low, high) = (nth as f64 / count, (nth + 1) as f64 / count);
        let (first, last) = (nth == 0, nth + 1 == count as usize);
        let at = |share: f64| plus(leg.from, leg.along, share * leg.length);
        Leg {
            from: if first { leg.from } else { at(low) },
            to: if last { leg.to } else { at(high) },
            along: leg.along,
            length: (high - low) * leg.length,
            start: leg.start + low * leg.length,
            sides: [
                if first { leg.sides[0] } else { side },
                if last { leg.sides[1] } else { side },
            ],
            wedge: leg.wedge.filter(|_| last),
            index: leg.index,
        }
    };
    (0..count as usize).map(part).collect()
}

/// The parts of a leg of line that lie on the ground, and whether each has two tracks.
fn grounded(leg: Leg, raised: &[RaisedTrack], double: &[(OnLine, OnLine)]) -> Vec<(Leg, bool)> {
    let on = |ends: (OnLine, OnLine)| on_leg(ends, leg.index, leg.length);
    let carried: Vec<(f64, f64)> = raised
        .iter()
        .filter_map(|one| on((one.from, one.to)))
        .collect();
    let two: Vec<(f64, f64)> = double.iter().filter_map(|ends| on(*ends)).collect();
    let mut cuts = vec![0.0, leg.length];
    cuts.extend(
        carried
            .iter()
            .chain(&two)
            .flat_map(|(low, high)| [*low, *high]),
    );
    cuts.sort_by(f64::total_cmp);
    let mut parts = Vec::new();
    for pair in cuts.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        let middle = (low + high) / 2.0;
        let within = |all: &[(f64, f64)]| all.iter().any(|(a, b)| (*a..=*b).contains(&middle));
        // Less than a sixteenth of a unit is a rounding.
        if high - low <= 1.0 / FIXED_PER_UNIT as f64 || within(&carried) {
            continue;
        }
        let side = normal(leg.along);
        let (first, last) = (low == 0.0, high == leg.length);
        let part = Leg {
            from: plus(leg.from, leg.along, low),
            to: if last {
                leg.to
            } else {
                plus(leg.from, leg.along, high)
            },
            along: leg.along,
            length: high - low,
            start: leg.start + low,
            sides: [
                if first { leg.sides[0] } else { side },
                if last { leg.sides[1] } else { side },
            ],
            wedge: leg.wedge.filter(|_| last),
            index: leg.index,
        };
        parts.push((part, within(&two)));
    }
    parts
}

/// The tracks of a leg, each as a leg of its own beside it.
fn lanes(leg: &Leg, double: bool, aside: f64) -> Vec<Leg> {
    let ways: &[f64] = if double { &[-1.0, 1.0] } else { &[0.0] };
    let lane = |way: &f64| {
        let from = plus(leg.from, leg.sides[0], way * aside);
        let to = plus(leg.to, leg.sides[1], way * aside);
        let length = span(from, to);
        // On the inside of a bend nothing may be left of a short one.
        if *way == 0.0 || length == 0.0 {
            return *leg;
        }
        let step = plus(to, from, -1.0);
        Leg {
            from,
            to,
            along: [step[0] / length, step[1] / length],
            length,
            ..*leg
        }
    };
    ways.iter().map(lane).collect()
}

/// The legs of a line of track that lie on the ground, each as its place
/// among the line's own and its two ends, once for each of its tracks: for the mesh's
/// strips.
pub(crate) fn on_ground(
    centre: &[FixedPoint],
    raised: &[RaisedTrack],
    double: &[(OnLine, OnLine)],
) -> Vec<(usize, FixedPoint, FixedPoint)> {
    let line: Vec<Ground> = centre.iter().copied().map(units).collect();
    let half = if double.is_empty() { 0.0 } else { LANE };
    legs(&line, half)
        .into_iter()
        .flat_map(|leg| grounded(leg, raised, double))
        .flat_map(|(leg, double)| lanes(&leg, double, LANE))
        .map(|leg| (leg.index, fixed(leg.from), fixed(leg.to)))
        .collect()
}

/// The strip of a leg from `low` to `high` to its left: its quad, and the
/// wedge on the outside of a bend it is not mitred at.
fn strip(leg: &Leg, low: f64, high: f64) -> Vec<[Ground; 4]> {
    let [first, last] = leg.sides;
    let mut quads = vec![[
        plus(leg.from, first, low),
        plus(leg.to, last, low),
        plus(leg.to, last, high),
        plus(leg.from, first, high),
    ]];
    if let Some(after) = leg.wedge {
        // A turn to the left opens the right side.
        let (low, high) = if cross(last, after) > 0.0 {
            (low.min(0.0), high.min(0.0))
        } else {
            (low.max(0.0), high.max(0.0))
        };
        if low < high {
            quads.push([
                plus(leg.to, last, low),
                plus(leg.to, last, high),
                plus(leg.to, after, high),
                plus(leg.to, after, low),
            ]);
        }
    }
    quads
}

/// The stretches of a leg a repeated thing takes: `length` long, the
/// first starting `lead` along the line and the next each `spacing` on.
/// Each is its number and its two distances along the leg.
fn repeats(leg: &Leg, lead: f64, length: f64, spacing: f64) -> Vec<(u64, f64, f64)> {
    let mut found = Vec::new();
    let mut count = ((leg.start - lead - length) / spacing).ceil().max(0.0);
    loop {
        let at = lead + count * spacing - leg.start;
        if at >= leg.length {
            return found;
        }
        let (low, high) = (at.max(0.0), (at + length).min(leg.length));
        if low < high {
            found.push((count as u64, low, high));
        }
        count += 1.0;
    }
}

/// The rectangle over a leg between two distances along it, `half` wide on
/// a side.
fn plank(leg: &Leg, low: f64, high: f64, half: f64) -> [Ground; 4] {
    let side = normal(leg.along);
    let (a, b) = (
        plus(leg.from, leg.along, low),
        plus(leg.from, leg.along, high),
    );
    [
        plus(a, side, -half),
        plus(b, side, -half),
        plus(b, side, half),
        plus(a, side, half),
    ]
}

/// What a line of track is drawn as.
struct Look {
    /// The colour of each leg's verge, dash or far line.
    colours: Vec<Rgb>,
    draft: bool,
    /// Whether it is another company's, or was on the map.
    others: bool,
    raised: Vec<RaisedTrack>,
    /// Where it has two tracks.
    double: Vec<(OnLine, OnLine)>,
}

impl Look {
    /// How much wider than one track the line is at its widest.
    fn wide(&self) -> f64 {
        if self.double.is_empty() {
            0.0
        } else {
            LANE
        }
    }
}

/// How raised track is drawn at the camera's zoom.
#[derive(Clone, Copy, PartialEq)]
enum Detail {
    Rails,
    Strip,
    Line,
}

/// The track of a scene, against its drawn ground.
struct Layer<'a, 'b, 'c> {
    target: &'a mut Target<'b>,
    camera: &'c Camera3,
    surface: Surface<'c>,
    /// How much wider than one track what is drawn now is, to either side.
    wide: f64,
    /// How the original's sheet is tinted, and the tint of what is drawn now.
    tints: Option<Tints<'c>>,
    tint: Option<Rgb>,
}

impl Layer<'_, '_, '_> {
    /// Takes the tint of a part of a line, whose ends are `heights` high or lie on the ground.
    fn dip(&mut self, leg: &Leg, look: &Look, double: bool, heights: Option<[i64; 2]>) {
        self.tint = self.tints.and_then(|tints| {
            let end = |nth: usize, at: Ground| {
                let [x, z] = fixed(at);
                let ground = || mesh::ground(self.surface.terrain, x, z);
                let high = heights.map_or_else(ground, |heights| heights[nth]);
                [at[0], high as f64 / H as f64, at[1]]
            };
            tints(&Stretch {
                draft: look.draft,
                others: look.others,
                double,
                ends: [end(0, leg.from), end(1, leg.to)],
            })
        });
    }

    /// The parts of a leg that have a tint of their own.
    fn parts(&self, leg: Leg) -> Vec<Leg> {
        match self.tints {
            Some(_) => in_pieces(leg),
            None => vec![leg],
        }
    }

    /// Whether a draft is drawn as one: the original's sheet shows it as track.
    fn sketched(&self, look: &Look) -> bool {
        look.draft && self.target.strips.is_none()
    }

    fn lay(&mut self, polygon: &[Ground], lift: i64, colour: Rgb) {
        self.surface
            .lay(self.target, self.camera, polygon, lift, colour);
    }

    fn strips(&mut self, leg: &Leg, low: f64, high: f64, lift: i64, colour: Rgb) {
        for quad in strip(leg, low, high) {
            self.lay(&quad, lift, colour);
        }
    }

    /// A line of track with its bed, sleepers and rails; a draft with
    /// dashes and sleepers.
    fn railway(&mut self, line: &[Ground], look: &Look) {
        for (leg, double) in legs(line, BED_HALF_WIDTH + look.wide())
            .into_iter()
            .flat_map(|leg| grounded(leg, &look.raised, &look.double))
            .flat_map(|(leg, double)| self.parts(leg).into_iter().map(move |leg| (leg, double)))
            .collect::<Vec<_>>()
        {
            let wide = if double { LANE } else { 0.0 };
            if !self
                .surface
                .shows(&[leg.from, leg.to], 2.0 * (BED_HALF_WIDTH + wide))
            {
                continue;
            }
            let colour = look.colours[leg.index];
            self.dip(&leg, look, double, None);
            let bed = if self.sketched(look) {
                for (_, low, high) in repeats(&leg, 0.0, DASH_LENGTH, DASH_SPACING) {
                    let dash = plank(&leg, low, high, BALLAST_HALF_WIDTH + wide);
                    self.lay(&dash, DRAFT_BED, pale(colour));
                }
                (DRAFT_SLEEPER, DRAFT_SLEEPER_COLOUR)
            } else if self.target.strips.is_some() {
                self.gravel(&leg, wide, true);
                for lane in lanes(&leg, double, LANE) {
                    self.sheet(&lane);
                }
                continue;
            } else {
                let half = BED_HALF_WIDTH + wide;
                self.strips(&leg, -half, half, VERGE, colour);
                let half = BALLAST_HALF_WIDTH + wide;
                self.strips(&leg, -half, half, BALLAST, BALLAST_COLOUR);
                (SLEEPER, SLEEPER_COLOUR)
            };
            for lane in lanes(&leg, double, LANE) {
                self.sleepers(&lane, bed.0, bed.1);
                if !self.sketched(look) {
                    self.rails(&lane);
                }
            }
        }
    }

    /// A strip of the original's sheet on a leg, from `low` to `high` to its left: at each of
    /// the two its height over the ground and its texel across the sheet.
    fn sheeted(&mut self, leg: &Leg, layer: Sheet, low: (f64, i64, f64), high: (f64, i64, f64)) {
        let long = match layer {
            Sheet::Gravel => GRAVEL_LONG,
            Sheet::Sleepers | Sheet::Rails | Sheet::Wire => RAIL_LONG,
        };
        let side = normal(leg.along);
        // The pieces are counted from the line's beginning, and numbers stay small.
        let begin = (leg.start / long).fract();
        for quad in strip(leg, low.0, high.0) {
            let surface = &self.surface;
            let strips = &mut self.target.strips;
            let tint = self.tint;
            surface.pieces(&quad, |points, _| {
                let mut on = Vec::with_capacity(points.len());
                for point in points.iter_mut() {
                    let from = plus(units([point[0], point[2]]), leg.from, -1.0);
                    let part = (dot(from, side) - low.0) / (high.0 - low.0);
                    let part = part.clamp(0.0, 1.0);
                    point[1] += (low.1 as f64 + (high.1 - low.1) as f64 * part).round() as i64;
                    let across = (low.2 + (high.2 - low.2) * part) / 512.0;
                    on.push([across as f32, (begin + dot(from, leg.along) / long) as f32]);
                }
                for index in 1..points.len().saturating_sub(1) {
                    let three = [0, index, index + 1];
                    if let Some(strips) = strips {
                        strips.faces.push(Strip {
                            corners: three.map(|nth| points[nth]),
                            layer,
                            on: three.map(|nth| on[nth]),
                            tint,
                        });
                    }
                }
            });
        }
    }

    /// The original's bank of gravel under a leg, and its slopes where it lies on the ground.
    fn gravel(&mut self, leg: &Leg, wide: f64, slopes: bool) {
        let texel = |aside: f64| GRAVEL_MIDDLE + aside * GRAVEL_TEXELS;
        let top = BANK_TOP + wide;
        self.sheeted(
            leg,
            Sheet::Gravel,
            (-top, BANK_HIGH, texel(-BANK_TOP)),
            (top, BANK_HIGH, texel(BANK_TOP)),
        );
        let edges = [
            (BANK_TOP, BANK_HIGH),
            (BANK_SHOULDER, SHOULDER_HIGH),
            (BANK_FOOT, FOOT_HIGH),
        ];
        for pair in edges.windows(2).filter(|_| slopes) {
            let [inner, outer] = [pair[0], pair[1]];
            let at = |way: f64, (aside, high): (f64, i64)| {
                (way * (aside + wide), high, texel(way * aside))
            };
            self.sheeted(leg, Sheet::Gravel, at(-1.0, outer), at(-1.0, inner));
            self.sheeted(leg, Sheet::Gravel, at(1.0, inner), at(1.0, outer));
        }
    }

    /// The original's sleepers and rails on a leg.
    fn sheet(&mut self, leg: &Leg) {
        let half = RAIL_HALF / RAIL_TEXELS;
        for (layer, high) in [(Sheet::Sleepers, SLEEPERS_HIGH), (Sheet::Rails, RAIL_TOP)] {
            let at = |way: f64| (way * half, high, RAIL_MIDDLE + way * RAIL_HALF);
            self.sheeted(leg, layer, at(-1.0), at(1.0));
        }
    }

    /// The sleepers of a leg: each at least a pixel wide as seen, and only
    /// every second, or fourth, where they would run together.
    fn sleepers(&mut self, leg: &Leg, lift: i64, colour: Rgb) {
        let pixel = self.surface.pixel(self.camera, leg, normal(leg.along));
        let width = SLEEPER_WIDTH.max(pixel + rounding(self.camera));
        let mut every = 1;
        while SLEEPER_SPACING * (every as f64) < 2.2 * width {
            every *= 2;
        }
        let lead = (SLEEPER_SPACING - width) / 2.0;
        for (count, low, high) in repeats(leg, lead, width, SLEEPER_SPACING) {
            if count % every == 0 {
                let sleeper = plank(leg, low, high, SLEEPER_HALF_LENGTH);
                self.lay(&sleeper, lift, colour);
            }
        }
    }

    fn rails(&mut self, leg: &Leg) {
        let pixel = self.surface.pixel(self.camera, leg, leg.along);
        if 2.0 * RAIL_OFFSET < 2.0 * pixel {
            // Under two pixels apart the two would be a flicker.
            let half = 0.7 * pixel;
            self.strips(leg, -half, half, RAIL_TOP, RAIL_COLOUR);
            return;
        }
        let half = RAIL_WIDTH.max(pixel + rounding(self.camera)) / 2.0;
        // The rail's dark foot, where a pixel of it shows either side.
        let foot = half + 0.5;
        for side in [-RAIL_OFFSET, RAIL_OFFSET] {
            if pixel <= 0.75 {
                self.strips(leg, side - foot, side + foot, RAIL_FOOT, RAIL_FOOT_COLOUR);
            }
            self.strips(leg, side - half, side + half, RAIL_TOP, RAIL_COLOUR);
        }
    }

    /// The dashes of a draft at the middle zoom, over the strips there.
    fn dashed_strip(&mut self, line: &[Ground], look: &Look) {
        let (length, spacing) = self.dashes();
        for (leg, double) in legs(line, BED_HALF_WIDTH + look.wide())
            .into_iter()
            .flat_map(|leg| grounded(leg, &look.raised, &look.double))
        {
            if !self
                .surface
                .shows(&[leg.from, leg.to], 2.0 * (BED_HALF_WIDTH + look.wide()))
            {
                continue;
            }
            for lane in lanes(&leg, double, LANE) {
                for (_, low, high) in repeats(&lane, 0.0, length, spacing) {
                    let dash = plank(&lane, low, high, BED_HALF_WIDTH - 1.0);
                    self.lay(&dash, DRAFT_STRIP, pale(look.colours[leg.index]));
                }
            }
        }
    }

    /// The length and the spacing of a draft's dashes at the camera's zoom.
    fn dashes(&self) -> (f64, f64) {
        let pixels = CELL_UNITS as f64 / self.camera.detail();
        let length = DASH_LENGTH.max(DASH_PIXELS * pixels);
        (length, length * (DASH_SPACING / DASH_LENGTH))
    }

    /// A line of track far away: a dark line with its colour on it, of one
    /// width in pixels whichever way it runs.
    fn far(&mut self, line: &[Ground], look: &Look) {
        let (length, spacing) = self.dashes();
        for (leg, double) in legs(line, 0.0)
            .into_iter()
            .flat_map(|leg| grounded(leg, &look.raised, &look.double))
        {
            let pixel = self.surface.pixel(self.camera, &leg, leg.along);
            let half = FAR_LINE_PIXELS / 2.0 * pixel;
            if !self.surface.shows(&[leg.from, leg.to], 4.0 * half) {
                continue;
            }
            let core = FAR_CORE_PIXELS / 2.0 * pixel;
            self.dip(&leg, look, double, None);
            let colour = self.tint.unwrap_or(look.colours[leg.index]);
            // Two lines, as far apart as shows them so.
            let aside = LANE.max(FAR_LANE_PIXELS * pixel);
            let lanes = lanes(&leg, double, aside);
            if self.sketched(look) {
                for lane in &lanes {
                    for (_, low, high) in repeats(lane, 0.0, length, spacing) {
                        let dash = plank(lane, low, high, (half + core) / 2.0);
                        self.lay(&dash, FAR_CORE, pale(colour));
                    }
                }
            } else {
                // Each leg runs on by half its width, which closes a bend.
                let over = |leg: &Leg, half: f64| plank(leg, -half, leg.length + half, half);
                let wide = if double { aside } else { 0.0 };
                let casing = self.tint.unwrap_or(FAR_CASING_COLOUR);
                self.lay(&over(&leg, half + wide), FAR_LINE, casing);
                for lane in &lanes {
                    self.lay(&over(lane, core), FAR_CORE, colour);
                }
            }
        }
    }

    /// Draws the stretches of a line that are off the ground, each on its own
    /// legs. `own` says of a span, counted along the line, that a model stands
    /// for it.
    fn raised(&mut self, look: &Look, others: bool, detail: Detail, own: &dyn Fn(usize) -> bool) {
        let mut counted = 0;
        for one in &look.raised {
            let line: Vec<Ground> = one.points.iter().map(|[x, _, z]| units([*x, *z])).collect();
            self.wide = if one.double { LANE } else { 0.0 };
            let run = legs(&line, BED_HALF_WIDTH + self.wide);
            let total = run.last().map_or(0.0, |leg| leg.start + leg.length);
            let parts = one.bridge.map_or_else(Vec::new, |kind| spans(kind, total));
            let first = counted;
            counted += parts.len();
            if one.bridge == Some(BridgeKind::Tunnel) {
                self.tunnel(&run, &one.points, detail, !own(first));
                continue;
            }
            for leg in &run {
                let heights = [leg.index, leg.index + 1].map(|point| one.points[point][1]);
                self.surface.plane = Some(Plane {
                    from: leg.from,
                    along: leg.along,
                    length: leg.length,
                    heights,
                });
                let reach =
                    2.0 * BED_HALF_WIDTH + *heights.iter().max().unwrap_or(&0) as f64 / H as f64;
                if !self.surface.shows(&[leg.from, leg.to], 2.0 * reach) {
                    continue;
                }
                let sketched = self.sketched(look);
                self.dip(leg, look, one.double, Some(heights));
                match one.bridge {
                    None => {
                        self.bank(leg, heights, sketched);
                        let ends = [(0, leg.from, leg.sides[0]), (1, leg.to, leg.sides[1])];
                        for (end, at, side) in ends {
                            // Where the ramp meets the deck.
                            let outer = [0, one.points.len() - 1][end];
                            if leg.index + end == outer {
                                self.bank_end(at, side, heights[end], sketched);
                            }
                        }
                    }
                    Some(_) => {
                        for (index, span) in parts.iter().enumerate() {
                            let (low, high) = (
                                (span.from - leg.start).max(0.0),
                                (span.to - leg.start).min(leg.length),
                            );
                            if low < high && !own(first + index) {
                                self.deck(leg, low, high, look.draft);
                            }
                        }
                    }
                }
                // Each piece has the colour of its own grade: a leg of the path
                // may be part ramp and part deck.
                let [low, high] = heights.map(|height| height as f64 / H as f64);
                let grade = grade_band((high - low).abs() / leg.length);
                let colour = match others {
                    true => palette::SAVED_TRACK,
                    false => mesh::grade_colour(grade),
                };
                let colour = self.tint.unwrap_or(colour);
                self.raised_leg(leg, one.bridge, colour, sketched, detail);
            }
            self.surface.plane = None;
            let Some(kind) = one.bridge else {
                continue;
            };
            let level = one.points[0][1];
            for (index, span) in parts.iter().enumerate() {
                if !own(first + index) {
                    self.support(&run, kind, *span, level, look.draft);
                }
            }
        }
        self.wide = 0.0;
    }

    /// A tunnel: a portal of stone at either end, and from further off dashes on the ground
    /// over it, so that its line can be followed. The declared shape: nothing of the
    /// original's is drawn for it.
    fn tunnel(&mut self, run: &[Leg], points: &[[i64; 3]], detail: Detail, portals: bool) {
        if detail != Detail::Rails {
            let (length, spacing) = self.dashes();
            for leg in run {
                let pixel = self.surface.pixel(self.camera, leg, leg.along);
                let half = FAR_LINE_PIXELS / 2.0 * pixel;
                if !self.surface.shows(&[leg.from, leg.to], 2.0 * half) {
                    continue;
                }
                for (_, low, high) in repeats(leg, 0.0, length, spacing) {
                    self.lay(&plank(leg, low, high, half), FAR_LINE, FAR_CASING_COLOUR);
                }
            }
        }
        let (true, Some(first), Some(last)) = (portals, run.first(), run.last()) else {
            return;
        };
        let ends = [
            (first.from, first.along, points[0][1]),
            (last.to, last.along, points[points.len() - 1][1]),
        ];
        for (at, along, level) in ends {
            if !self
                .surface
                .shows(&[at], 4.0 * (PORTAL_HALF_WIDTH + self.wide))
            {
                continue;
            }
            let block = |from: f64, to: f64| {
                [(-2.0, from), (2.0, from), (2.0, to), (-2.0, to)]
                    .map(|(ahead, aside)| plus(plus(at, along, ahead), normal(along), aside))
            };
            let inner = PORTAL_HALF_WIDTH + self.wide;
            let outer = inner + 4.0;
            let foot = level - 8 * H;
            for (from, to) in [(-outer, -inner), (inner, outer)] {
                let side = block(from, to);
                self.block(side, [level + PORTAL_HEIGHT; 4], [foot; 4], PORTAL_COLOUR);
            }
            self.block(
                block(-outer, outer),
                [level + PORTAL_HEIGHT + 6 * H; 4],
                [level + PORTAL_HEIGHT; 4],
                PORTAL_COLOUR,
            );
        }
    }

    /// The track on one leg of a deck or a ramp.
    fn raised_leg(
        &mut self,
        leg: &Leg,
        bridge: Option<BridgeKind>,
        colour: Rgb,
        draft: bool,
        detail: Detail,
    ) {
        if draft {
            let (length, spacing) = match detail {
                Detail::Rails => (DASH_LENGTH, DASH_SPACING),
                _ => self.dashes(),
            };
            let half = match detail {
                Detail::Rails => BALLAST_HALF_WIDTH + self.wide,
                Detail::Strip => BED_HALF_WIDTH + self.wide,
                Detail::Line => {
                    let pixel = self.surface.pixel(self.camera, leg, leg.along);
                    (FAR_LINE_PIXELS + FAR_CORE_PIXELS) / 4.0 * pixel
                }
            };
            for (_, low, high) in repeats(leg, 0.0, length, spacing) {
                self.lay(&plank(leg, low, high, half), DRAFT_BED, pale(colour));
            }
            if detail == Detail::Rails {
                for lane in lanes(leg, self.wide > 0.0, LANE) {
                    self.sleepers(&lane, DRAFT_SLEEPER, DRAFT_SLEEPER_COLOUR);
                }
            }
            return;
        }
        match detail {
            Detail::Rails if self.target.strips.is_some() => {
                if bridge.is_none() {
                    self.gravel(leg, self.wide, false);
                }
                for lane in lanes(leg, self.wide > 0.0, LANE) {
                    self.sheet(&lane);
                }
            }
            Detail::Rails => {
                if bridge.is_none() {
                    let half = BED_HALF_WIDTH + self.wide;
                    self.strips(leg, -half, half, VERGE, colour);
                    let half = BALLAST_HALF_WIDTH + self.wide;
                    self.strips(leg, -half, half, BALLAST, BALLAST_COLOUR);
                }
                for lane in lanes(leg, self.wide > 0.0, LANE) {
                    self.sleepers(&lane, SLEEPER, SLEEPER_COLOUR);
                    self.rails(&lane);
                }
            }
            Detail::Strip => {
                let edge = if bridge.is_some() {
                    palette::BRIDGE
                } else {
                    colour
                };
                let half = BED_HALF_WIDTH + self.wide;
                self.strips(leg, -half, half, RAIL_TOP, edge);
                for lane in lanes(leg, self.wide > 0.0, LANE) {
                    self.strips(&lane, -3.0, 3.0, FAR_CORE, colour);
                }
            }
            Detail::Line => {
                let pixel = self.surface.pixel(self.camera, leg, leg.along);
                let (casing, wide) = match bridge {
                    Some(_) => (palette::BRIDGE, FAR_BRIDGE),
                    None => (self.tint.unwrap_or(FAR_CASING_COLOUR), 1.0),
                };
                let double = self.wide > 0.0;
                let aside = LANE.max(FAR_LANE_PIXELS * pixel);
                let half = FAR_LINE_PIXELS / 2.0 * pixel * wide + if double { aside } else { 0.0 };
                let core = FAR_CORE_PIXELS / 2.0 * pixel;
                self.lay(&plank(leg, 0.0, leg.length, half), FAR_LINE, casing);
                for lane in lanes(leg, double, aside) {
                    self.lay(&plank(&lane, 0.0, lane.length, core), FAR_CORE, colour);
                }
            }
        }
    }

    /// Half the width of a bank's top for one track.
    fn bed(&self) -> f64 {
        match self.target.strips {
            Some(_) => BANK_TOP,
            None => BED_HALF_WIDTH,
        }
    }

    fn earth(&self, draft: bool) -> Rgb {
        match (draft, &self.target.strips) {
            (true, _) => pale(EARTH_COLOUR),
            (false, Some(_)) => GRAVEL_COLOUR,
            (false, None) => EARTH_COLOUR,
        }
    }

    /// The edge of a ramp's bank at `at`, on the side `way` of the line: its
    /// top beside the bed and its foot on the ground.
    fn bank_edge(&self, at: Ground, side: Ground, height: i64, way: f64) -> [[i64; 3]; 2] {
        let [x, z] = fixed(at);
        let high = height - mesh::ground(self.surface.terrain, x, z);
        let bed = self.bed() + self.wide;
        let out = bed + BANK_SLOPE * (high.max(0) as f64 / H as f64);
        let [x, z] = fixed(plus(at, side, way * out));
        let foot = [
            x,
            mesh::ground(self.surface.terrain, x, z).min(height) - H,
            z,
        ];
        let [x, z] = fixed(plus(at, side, way * bed));
        let verge = match self.target.strips {
            Some(_) => BANK_HIGH,
            None => VERGE,
        };
        [[x, height + verge, z], foot]
    }

    /// The bank of earth under one leg of a ramp: its two slopes, from the
    /// bed's edges down to the ground.
    fn bank(&mut self, leg: &Leg, heights: [i64; 2], draft: bool) {
        if !draft && self.target.strips.is_some() {
            self.walls(leg, heights);
            return;
        }
        let colour = self.earth(draft);
        for way in [-1.0, 1.0] {
            let [top, foot] = self.bank_edge(leg.from, leg.sides[0], heights[0], way);
            let [far_top, far_foot] = self.bank_edge(leg.to, leg.sides[1], heights[1], way);
            let mut corners = [foot, far_foot, far_top, top];
            // Seen from outside on either side.
            if way > 0.0 {
                corners.reverse();
            }
            mesh::quad(self.target, self.camera, corners, colour);
        }
    }

    /// The walls of a raised bank under one leg, course over course of the sheet's stones.
    fn walls(&mut self, leg: &Leg, heights: [i64; 2]) {
        let ends = [
            (leg.from, leg.sides[0], heights[0]),
            (leg.to, leg.sides[1], heights[1]),
        ];
        let edge = self.bed() + self.wide;
        for way in [-1.0, 1.0] {
            // At either end the wall's top, the way it goes out, and how far down its foot is.
            let ends = ends.map(|(at, side, height)| {
                let top = plus(at, side, way * edge);
                let [x, z] = fixed(top);
                let high = (height + BANK_HIGH) as f64 / H as f64;
                let ground = mesh::ground(self.surface.terrain, x, z) as f64 / H as f64;
                // A little into the ground, which may fall away from it.
                let deep = (high - ground).max(0.0) * (1.0 + WALL_SLOPE) + INTO_GROUND;
                (top, side, high, deep)
            });
            let deepest = ends[0].3.max(ends[1].3);
            let seen = (deepest - INTO_GROUND) / (1.0 + WALL_SLOPE);
            let across = if seen > STONES_FROM {
                WALL_STONES
            } else {
                WALL_GRAVEL
            };
            let course = (across[1] - across[0]).abs() / GRAVEL_TEXELS;
            let along = [leg.start, leg.start + leg.length].map(|at| at / GRAVEL_LONG);
            let begin = along[0].floor();
            let corner = |end: usize, down: f64, from: f64| {
                let (top, side, high, deep) = ends[end];
                let down = down.min(deep);
                let [x, z] = fixed(plus(top, side, way * WALL_SLOPE * down));
                let height = ((high - down) * H as f64).round() as i64;
                let part = ((down - from) / course).clamp(0.0, 1.0);
                let on = (across[0] + (across[1] - across[0]) * part) / 512.0;
                ([x, height, z], [on as f32, (along[end] - begin) as f32])
            };
            let mut from = 0.0;
            while from < deepest {
                let to = from + course;
                let mut four = [(0, to), (1, to), (1, from), (0, from)]
                    .map(|(end, down)| corner(end, down, from));
                if way > 0.0 {
                    four.reverse();
                }
                for three in [[0, 1, 2], [0, 2, 3]] {
                    if let Some(strips) = &mut self.target.strips {
                        strips.faces.push(Strip {
                            corners: three.map(|nth: usize| four[nth].0),
                            layer: Sheet::Gravel,
                            on: three.map(|nth: usize| four[nth].1),
                            tint: self.tint,
                        });
                    }
                }
                from = to;
            }
        }
    }

    /// The face that closes a ramp's bank at an end of it, seen from both
    /// sides.
    fn bank_end(&mut self, at: Ground, side: Ground, height: i64, draft: bool) {
        let colour = self.earth(draft);
        let [left, left_foot] = self.bank_edge(at, side, height, -1.0);
        let [right, right_foot] = self.bank_edge(at, side, height, 1.0);
        let mut corners = [left_foot, right_foot, right, left];
        mesh::quad(self.target, self.camera, corners, colour);
        corners.reverse();
        mesh::quad(self.target, self.camera, corners, colour);
    }

    /// The planks of a declared deck between two distances along a leg.
    fn deck(&mut self, leg: &Leg, low: f64, high: f64, draft: bool) {
        let plank = plank(leg, low, high, DECK_HALF_WIDTH + self.wide);
        let height = |point: Ground| {
            let plane = self.surface.plane.as_ref().expect("a deck has its plane");
            plane.height(point)
        };
        let colour = if draft {
            pale(PLANK_COLOUR)
        } else {
            PLANK_COLOUR
        };
        self.block(
            plank,
            plank.map(height),
            plank.map(|point| height(point) - DECK_DEPTH),
            colour,
        );
    }

    /// A block over the ground quad `over` from `bottom` to `top`.
    fn block(&mut self, over: [Ground; 4], top: [i64; 4], bottom: [i64; 4], colour: Rgb) {
        let corner = |index: usize| {
            let [x, z] = fixed(over[index]);
            [x, top[index], z]
        };
        let colours = Colours {
            roof: colour,
            wall: colour,
        };
        let loop_ = [corner(0), corner(1), corner(2), corner(3)];
        mesh::prism(self.target, self.camera, loop_, bottom, colours);
    }

    /// What holds a declared span of a bridge up: a pair of posts at its two
    /// ends, or the tower at a suspension bridge's middle and its cables.
    fn support(&mut self, run: &[Leg], kind: BridgeKind, span: Span, level: i64, draft: bool) {
        let tone = |colour: Rgb| if draft { pale(colour) } else { colour };
        let wide = self.wide;
        let place = |along: f64| -> Option<(Ground, Ground)> {
            let leg = run
                .iter()
                .find(|leg| along <= leg.start + leg.length)
                .or(run.last())?;
            Some((plus(leg.from, leg.along, along - leg.start), leg.along))
        };
        let mut posts = |along: f64, across: f64, half: f64, top: i64, colour: Rgb| {
            let Some((at, way)) = place(along) else {
                return;
            };
            for side in [-across, across] {
                let middle = plus(at, normal(way), side);
                let square = [(-half, -half), (half, -half), (half, half), (-half, half)]
                    .map(|(ahead, aside)| plus(plus(middle, way, ahead), normal(way), aside));
                let [x, z] = fixed(middle);
                let foot = mesh::ground(self.surface.terrain, x, z).min(level) - 8 * H;
                self.block(square, [top; 4], [foot; 4], tone(colour));
            }
        };
        let post = match kind {
            BridgeKind::Suspension => None,
            BridgeKind::Wood => Some((1.5, POST_COLOUR)),
            BridgeKind::Steel => Some((1.5, STEEL_COLOUR)),
            BridgeKind::Stone | BridgeKind::Overpass | BridgeKind::Tunnel => {
                Some((3.0, PORTAL_COLOUR))
            }
        };
        if let Some((half, colour)) = post {
            posts(span.from, 5.0 + wide, half, level - DECK_DEPTH, colour);
            posts(span.to, 5.0 + wide, half, level - DECK_DEPTH, colour);
            return;
        }
        let middle = (span.from + span.to) / 2.0;
        // An end's tower stands as far from its inner side as a section's.
        let tower = match span.part {
            SpanPart::Section => middle,
            SpanPart::End { last: false, .. } => span.to - SECTION_HALF,
            SpanPart::End { last: true, .. } => span.from + SECTION_HALF,
        };
        let across = DECK_HALF_WIDTH + wide + 3.0;
        posts(tower, across, 3.0, level + TOWER_HEIGHT, STEEL_COLOUR);
        // The cables, straight from the towers' heads, a little above the
        // deck at the span's ends.
        for end in [span.from, span.to] {
            let (Some((head, way)), Some((foot, _))) = (place(tower), place(end)) else {
                continue;
            };
            for side in [-across, across] {
                let ends = [
                    (plus(head, normal(way), side), level + TOWER_HEIGHT),
                    (plus(foot, normal(way), side), level + CABLE_FOOT),
                ];
                let [a, b] = ends.map(|(at, height)| {
                    let [x, z] = fixed(at);
                    [x, height, z]
                });
                let down = |[x, y, z]: [i64; 3]| [x, y - 3 * H, z];
                let face = [down(a), down(b), b, a];
                let mut back = face;
                back.reverse();
                let colour = tone(STEEL_COLOUR);
                mesh::quad(self.target, self.camera, face, colour);
                mesh::quad(self.target, self.camera, back, colour);
            }
        }
    }

    /// The mark of an end at `at`, where the line arrives `along`: a
    /// diamond plate when it meets something, else a buffer stop.
    fn mark(&mut self, at: Ground, along: Ground, meets: bool, draft: bool) {
        if !self.surface.shows(&[at], 2.0 * JOIN_REACH) {
            return;
        }
        let side = normal(along);
        let double = self.wide > 0.0;
        if let (false, Some(strips)) = (draft, &mut self.target.strips) {
            // The original has no mark where track meets track.
            if !meets {
                let [x, z] = fixed(at);
                let ground = mesh::ground(self.surface.terrain, x, z);
                strips.stops.push(Stop {
                    at: [at[0], (ground + BANK_HIGH) as f64 / H as f64, at[1]],
                    along,
                    double,
                });
            }
            return;
        }
        if meets {
            let plate = [
                plus(at, along, -JOIN_REACH),
                plus(at, side, -JOIN_REACH),
                plus(at, along, JOIN_REACH),
                plus(at, side, JOIN_REACH),
            ];
            let lift = if draft { DRAFT_BED } else { PLATE };
            self.lay(&plate, lift, PLATE_COLOUR);
            return;
        }
        let half = 7.0 + self.wide;
        let quad = [(0.0, -half), (3.0, -half), (3.0, half), (0.0, half)]
            .map(|(ahead, across)| plus(plus(at, along, ahead), side, across));
        let ground = quad.map(|point| {
            let [x, z] = fixed(point);
            mesh::ground(self.surface.terrain, x, z)
        });
        let highest = ground.into_iter().max().unwrap_or(0) + 7 * H;
        let top = quad.map(|point| {
            let [x, z] = fixed(point);
            [x, highest, z]
        });
        let colour = if draft {
            pale(BUFFER_COLOUR)
        } else {
            BUFFER_COLOUR
        };
        mesh::prism(
            self.target,
            self.camera,
            top,
            ground.map(|height| height - H),
            Colours {
                roof: colour,
                wall: colour,
            },
        );
    }
}

/// The distance from a point to the segment `a → b`.
fn apart(point: Ground, a: Ground, b: Ground) -> f64 {
    let step = plus(b, a, -1.0);
    let squared = dot(step, step);
    let part = if squared > 0.0 {
        (dot(plus(point, a, -1.0), step) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    span(point, plus(a, step, part))
}

/// Whether a point is within `reach` of a convex quad.
fn near_quad(point: Ground, quad: &[FixedPoint; 4], reach: f64) -> bool {
    let quad = quad.map(units);
    let turns: [f64; 4] = std::array::from_fn(|index| {
        let (a, b) = (quad[index], quad[(index + 1) % 4]);
        cross(plus(b, a, -1.0), plus(point, a, -1.0))
    });
    turns.iter().all(|turn| *turn >= 0.0)
        || turns.iter().all(|turn| *turn <= 0.0)
        || (0..4).any(|index| apart(point, quad[index], quad[(index + 1) % 4]) <= reach)
}

/// Whether an end of the path at place `own` of the items meets anything:
/// another path, a saved piece or a station.
fn meets(scene: &Scene, own: usize, end: Ground) -> bool {
    scene
        .items
        .iter()
        .enumerate()
        .any(|(index, item)| match item {
            // A draft meets what is built; what is built does not wait for
            // a draft.
            Item::PlayerTrack { centre, draft, .. } => {
                index != own
                    && !draft
                    && centre
                        .windows(2)
                        .any(|pair| apart(end, units(pair[0]), units(pair[1])) <= JOIN_TOLERANCE)
            }
            Item::SavedPiece { quad, .. } => near_quad(end, quad, JOIN_TOLERANCE),
            Item::Footprint {
                kind: BuildingKind::Station,
                corners,
                ..
            } => near_quad(end, corners, STATION_REACH),
            _ => false,
        })
}

/// The middle line of a saved piece: from the middle of its first end edge,
/// corners 0 and 1, to that of the other (`rail-v1.md`). A quad listed the
/// other way round is known by the edges it shares with other pieces.
fn piece_line(
    quad: &[FixedPoint; 4],
    shared: impl Fn(FixedPoint, FixedPoint) -> bool,
) -> [Ground; 2] {
    let edge = |index: usize| (quad[index], quad[(index + 1) % 4]);
    let joined = |index: usize| usize::from(shared(edge(index).0, edge(index).1));
    let first = usize::from(joined(1) + joined(3) > joined(0) + joined(2));
    [first, first + 2].map(|index| {
        let (a, b) = edge(index);
        let (a, b) = (units(a), units(b));
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    })
}

fn grade_colour(grade: Option<&GradeBand>) -> Rgb {
    match grade {
        Some(grade) => mesh::grade_colour(*grade),
        None => palette::PLAYER_TRACK,
    }
}

/// Whether the track of a scene is all drawn here at the camera's zoom: at
/// the middle zoom built track is the mesh's own strip.
pub(crate) fn draws_built(camera: &Camera3) -> bool {
    camera.reach().is_some() || close(camera) || camera.px_per_cell() < STRIP_PIXELS
}

/// Whether track has its rails and sleepers. Through a lens the front of the
/// middle zoom is near enough for them.
fn close(camera: &Camera3) -> bool {
    match camera.reach() {
        Some(_) => camera.detail() >= LENS_PIXELS,
        None => camera.px_per_cell() >= CLOSE_PIXELS,
    }
}

/// Draws the scene's track, on the ground drawn in blocks of `step` cells.
pub(crate) fn draw(
    target: &mut Target,
    camera: &Camera3,
    terrain: &TerrainLayer,
    step: usize,
    scene: &Scene,
    tints: Option<Tints>,
) {
    let built = draws_built(camera);
    let close = close(camera);
    let mut layer = Layer {
        target,
        camera,
        surface: Surface {
            terrain,
            step: step as i64,
            shown: (terrain.rows >= 2 && terrain.cols >= 2).then(|| mesh::visible(terrain, camera)),
            plane: None,
        },
        wide: 0.0,
        tints,
        tint: None,
    };
    // The edges of the saved pieces, each with its ends in one order.
    let ordered = |a: FixedPoint, b: FixedPoint| if a <= b { (a, b) } else { (b, a) };
    let mut edges: Vec<(FixedPoint, FixedPoint)> = Vec::new();
    if built {
        for item in &scene.items {
            if let Item::SavedPiece { quad, .. } = item {
                edges.extend((0..4).map(|index| ordered(quad[index], quad[(index + 1) % 4])));
            }
        }
        edges.sort_unstable();
    }
    let shared = |a: FixedPoint, b: FixedPoint| {
        let edge = ordered(a, b);
        let first = edges.partition_point(|other| *other < edge);
        edges.get(first + 1) == Some(&edge)
    };
    // The spans of bridges a model stands for.
    let modelled: Vec<Beside> = scene
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Model {
                beside: beside @ Beside::Bridge { .. },
                ..
            } => Some(*beside),
            _ => None,
        })
        .collect();
    let mut marked: Vec<Ground> = Vec::new();
    for (own, item) in scene.items.iter().enumerate() {
        match item {
            Item::SavedPiece { quad, .. } if built => {
                let look = |colour: Rgb| Look {
                    colours: vec![colour],
                    draft: false,
                    others: true,
                    raised: Vec::new(),
                    double: Vec::new(),
                };
                let line = piece_line(quad, shared);
                if close {
                    layer.railway(&line, &look(palette::SAVED_TRACK));
                } else {
                    layer.far(&line, &look(FAR_SAVED_COLOUR));
                }
            }
            Item::PlayerTrack {
                path,
                centre,
                grades,
                draft,
                raised,
                double,
                ..
            } if built || *draft || !raised.is_empty() => {
                let line: Vec<Ground> = centre.iter().copied().map(units).collect();
                // The grades leave a leg of no length out.
                let mut next = 0;
                let colours = centre
                    .windows(2)
                    .map(|pair| {
                        let colour = grade_colour(grades.get(next));
                        next += usize::from(pair[0] != pair[1]);
                        colour
                    })
                    .collect();
                let others = *path >= client_core::scene::OTHERS_TRACK && !*draft;
                let look = Look {
                    colours,
                    draft: *draft,
                    others,
                    raised: raised.clone(),
                    double: double.clone(),
                };
                if !raised.is_empty() {
                    let detail = match (close, built) {
                        (true, _) => Detail::Rails,
                        (false, true) => Detail::Line,
                        (false, false) => Detail::Strip,
                    };
                    let modelled = |span: usize| {
                        !draft && modelled.contains(&Beside::Bridge { path: *path, span })
                    };
                    layer.raised(&look, others, detail, &modelled);
                }
                if !built && !draft || others {
                    continue;
                }
                if close {
                    layer.railway(&line, &look);
                } else if built {
                    layer.far(&line, &look);
                } else {
                    layer.dashed_strip(&line, &look);
                }
                if camera.detail() < STRIP_PIXELS as f64 && !close {
                    continue;
                }
                let run = legs(&line, 0.0);
                let (Some(first), Some(last)) = (run.first(), run.last()) else {
                    continue;
                };
                let ends = [
                    double.iter().any(|(from, _)| *from == (0, 0)),
                    double
                        .iter()
                        .any(|(_, to)| to.0 + 1 == line.len() || to.0 == last.index),
                ];
                for (index, (at, along)) in [
                    (first.from, [-first.along[0], -first.along[1]]),
                    (last.to, last.along),
                ]
                .into_iter()
                .enumerate()
                {
                    layer.wide = if ends[index] { LANE } else { 0.0 };
                    let meets = meets(scene, own, at);
                    // Two paths that meet end to end share one plate.
                    if meets && !draft {
                        if marked
                            .iter()
                            .any(|other| span(*other, at) <= JOIN_TOLERANCE)
                        {
                            continue;
                        }
                        marked.push(at);
                    }
                    let sketched = layer.sketched(&look);
                    layer.mark(at, along, meets, sketched);
                }
            }
            _ => {}
        }
    }
}
