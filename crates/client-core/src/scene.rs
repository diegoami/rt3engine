//! The scene (design section 1, *Layers*; section 2, *How orientation is
//! drawn*; milestone 9 claim C4, #186): a presentation-free draw list in
//! world coordinates, each element carrying its provenance, so a renderer
//! cannot draw a declared element as if it were decoded.
//!
//! The builder turns a [`SceneInput`] (the world-model view: from a scenario
//! file here, from a session later) into a [`Scene`] whose coordinates are
//! **fixed-point integers**. Every floating-point step before that is an
//! IEEE basic operation (`+`, `−`, `×`, `÷`, `sqrt`, `floor`, `round`), which
//! gives the same bits on every platform; headings use [`sin_cos`], built
//! from those operations alone, never the platform's maths library. A
//! renderer that draws the scene with integer arithmetic (`raster2d`) then
//! draws the same pixels on Linux and Windows.

use crate::WorldPoint;

/// Fixed-point steps per world unit: scene coordinates are 1/16 unit.
pub const FIXED_PER_UNIT: i64 = 16;

/// Fixed-point steps per height unit: terrain heights are 1/16 unit.
pub const HEIGHT_FIXED_PER_UNIT: i64 = 16;

/// World units per terrain cell, as an integer (decoded; design section 2).
pub const CELL_UNITS: i64 = 92;

/// A world `(x, z)` point in fixed point.
pub type FixedPoint = [i64; 2];

/// Half the width of the declared band drawn under player track, in world
/// units (declared).
pub const PLAYER_TRACK_HALF_WIDTH: f64 = 6.0;

/// Declared train geometry, in world units: each vehicle's length, the gap
/// between vehicles and the body's width.
pub const VEHICLE_LENGTH: f64 = 24.0;
pub const VEHICLE_GAP: f64 = 4.0;
pub const VEHICLE_WIDTH: f64 = 10.0;

/// A world coordinate in fixed point, rounded to the nearest step.
pub fn to_fixed(value: f64) -> i64 {
    (value * FIXED_PER_UNIT as f64).round() as i64
}

/// A world point in fixed point.
pub fn fixed_point(point: WorldPoint) -> FixedPoint {
    [to_fixed(point[0]), to_fixed(point[1])]
}

/// Sine and cosine of `angle` (radians) from IEEE basic operations only:
/// reduction to `[−π/4, π/4]` by whole quarter turns, then Taylor
/// polynomials to degree 17 and 18, accurate to about 10⁻¹⁶ there. The
/// platform's `sin` and `cos` may differ in the last bit between C
/// libraries; this does not.
pub fn sin_cos(angle: f64) -> (f64, f64) {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};
    let quarters = (angle / FRAC_PI_2).floor();
    let mut x = angle - quarters * FRAC_PI_2;
    let mut quarter = quarters.rem_euclid(4.0) as i64;
    if x > FRAC_PI_4 {
        x -= FRAC_PI_2;
        quarter = (quarter + 1) % 4;
    }
    let x2 = x * x;
    // Horner forms of the Taylor series: odd terms to x¹⁷, even to x¹⁸.
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0
                                + x2 * (1.0 / 6_227_020_800.0
                                    + x2 * (-1.0 / 1_307_674_368_000.0
                                        + x2 * (1.0 / 355_687_428_096_000.0)))))))));
    let c = 1.0
        + x2 * (-1.0 / 2.0
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0
                            + x2 * (1.0 / 479_001_600.0
                                + x2 * (-1.0 / 87_178_291_200.0
                                    + x2 * (1.0 / 20_922_789_888_000.0
                                        + x2 * (-1.0 / 6_402_373_705_728_000.0)))))))));
    match quarter {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// The design's one heading conversion (section 2, item 1): a stored
/// heading `h` turns the local X axis to `(cos h, −sin h)` in world `(x, z)`.
pub fn local_x_axis(heading: f64) -> WorldPoint {
    let (sin, cos) = sin_cos(heading);
    [cos, -sin]
}

/// Whether an orientation is our declared reading or corroborated (C1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Declared,
    Corroborated,
}

/// Whether a footprint's extent is the declared per-family table or decoded
/// (gap G3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    Declared,
    Decoded,
}

/// The terrain: heights at grid vertices, row-major. Vertex `(r, c)` is at
/// world `(c · 92, r · 92)`; a height of 0 or NaN is water, by the terrain
/// PNG's rule, as the engine's track world reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainInput {
    pub rows: usize,
    pub cols: usize,
    pub heights: Vec<f64>,
}

/// A saved track piece: its measured corner quad (design section 2,
/// item 6).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPieceInput {
    pub slot: usize,
    pub corners: [WorldPoint; 4],
}

/// A path the player laid: the engine's declared model.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPathInput {
    pub path: usize,
    pub points: Vec<WorldPoint>,
}

/// A building footprint: a rectangle of half extents `half_extent` along
/// its local X and Z axes, turned by `heading`.
#[derive(Debug, Clone, PartialEq)]
pub struct FootprintInput {
    pub slot: usize,
    pub centre: WorldPoint,
    pub heading: f64,
    pub half_extent: [f64; 2],
    pub orientation: Orientation,
    pub extent: Extent,
}

/// A train on a centre line (the world geometry the #149 pose contract maps
/// it to): its head at `fraction` of the line's length, with `vehicles`
/// vehicles, the locomotive first, behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainInput {
    pub id: usize,
    pub centre_line: Vec<WorldPoint>,
    pub fraction: f64,
    pub vehicles: usize,
}

/// The world-model view the scene is built from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneInput {
    pub terrain: Option<TerrainInput>,
    pub saved_track: Vec<SavedPieceInput>,
    pub player_track: Vec<PlayerPathInput>,
    pub footprints: Vec<FootprintInput>,
    pub trains: Vec<TrainInput>,
}

/// The terrain in fixed point: vertex heights and water flags, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainLayer {
    pub rows: usize,
    pub cols: usize,
    pub heights: Vec<i64>,
    pub water: Vec<bool>,
}

/// One drawn element. Terrain and water are the [`TerrainLayer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A saved piece's measured quad (decoded geometry).
    SavedPiece { slot: usize, quad: [FixedPoint; 4] },
    /// A player path in the declared style: its centre line and one band
    /// quad per segment.
    PlayerTrack {
        path: usize,
        centre: Vec<FixedPoint>,
        band: Vec<[FixedPoint; 4]>,
    },
    /// A footprint's corners, in order around it, starting at the corner on
    /// local `(+X, +Z)`; and the notch on its front (local +X, until C1 fixes
    /// the front), drawn only when the orientation is corroborated.
    Footprint {
        slot: usize,
        corners: [FixedPoint; 4],
        notch: [FixedPoint; 3],
        orientation: Orientation,
        extent: Extent,
    },
    /// A train's vehicles as quads, the locomotive first (declared
    /// placement).
    Train {
        id: usize,
        vehicles: Vec<[FixedPoint; 4]>,
    },
}

impl Item {
    /// The painter's kind rank (design section 2, item 8): track,
    /// footprints, trains, after terrain and water.
    fn rank(&self) -> u8 {
        match self {
            Item::SavedPiece { .. } | Item::PlayerTrack { .. } => 0,
            Item::Footprint { .. } => 1,
            Item::Train { .. } => 2,
        }
    }

    /// The point that orders an item within its kind: a piece's first
    /// corner, a path's first point, a footprint's first corner, a train's
    /// head.
    fn anchor(&self) -> FixedPoint {
        match self {
            Item::SavedPiece { quad, .. } => quad[0],
            Item::PlayerTrack { centre, .. } => centre.first().copied().unwrap_or([0, 0]),
            Item::Footprint { corners, .. } => corners[0],
            Item::Train { vehicles, .. } => vehicles.first().map_or([0, 0], |quad| quad[0]),
        }
    }

    /// The slot or id, the last key: saved pieces before player paths at
    /// the same anchor.
    fn id(&self) -> (u8, usize) {
        match self {
            Item::SavedPiece { slot, .. } => (0, *slot),
            Item::PlayerTrack { path, .. } => (1, *path),
            Item::Footprint { slot, .. } => (0, *slot),
            Item::Train { id, .. } => (0, *id),
        }
    }
}

/// A presentation-free draw list: the terrain, then the items in painter
/// order (kind, world `z` descending, `x`, slot), a total order, so the
/// frame is the same whatever order the input listed them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    pub terrain: Option<TerrainLayer>,
    pub items: Vec<Item>,
}

fn add(a: WorldPoint, b: WorldPoint) -> WorldPoint {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: WorldPoint, b: WorldPoint) -> WorldPoint {
    [a[0] - b[0], a[1] - b[1]]
}

fn scale(a: WorldPoint, k: f64) -> WorldPoint {
    [a[0] * k, a[1] * k]
}

fn length(a: WorldPoint) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

/// The unit vector along `a`, or `None` for a zero vector.
fn unit(a: WorldPoint) -> Option<WorldPoint> {
    let len = length(a);
    (len > 0.0).then(|| scale(a, 1.0 / len))
}

/// The quad of half width `half` around the segment `a → b`, or `None` for
/// a zero-length segment.
fn band(a: WorldPoint, b: WorldPoint, half: f64) -> Option<[WorldPoint; 4]> {
    let along = unit(sub(b, a))?;
    let side = [-along[1] * half, along[0] * half];
    Some([add(a, side), add(b, side), sub(b, side), sub(a, side)])
}

/// The point at distance `at` along `line` (clamped to its ends), and the
/// direction of the segment it falls on.
fn point_along(line: &[WorldPoint], at: f64) -> Option<(WorldPoint, WorldPoint)> {
    let mut walked = 0.0;
    let mut last = None;
    for pair in line.windows(2) {
        let step = sub(pair[1], pair[0]);
        let len = length(step);
        let Some(direction) = unit(step) else {
            continue;
        };
        if at <= walked + len {
            let into = (at - walked).max(0.0);
            return Some((add(pair[0], scale(direction, into)), direction));
        }
        walked += len;
        last = Some((pair[1], direction));
    }
    last
}

fn line_length(line: &[WorldPoint]) -> f64 {
    line.windows(2)
        .map(|pair| length(sub(pair[1], pair[0])))
        .sum()
}

fn fixed_quad(quad: [WorldPoint; 4]) -> [FixedPoint; 4] {
    quad.map(fixed_point)
}

fn footprint(input: &FootprintInput) -> Item {
    let x_axis = local_x_axis(input.heading);
    // Local Z is local X turned a quarter turn, so heading 0 has local X
    // along world +x and local Z along world +z.
    let z_axis = [-x_axis[1], x_axis[0]];
    let [hx, hz] = input.half_extent;
    let corner = |sx: f64, sz: f64| {
        fixed_point(add(
            input.centre,
            add(scale(x_axis, sx * hx), scale(z_axis, sz * hz)),
        ))
    };
    // The notch: a triangle on the +X edge pointing out, as deep as the
    // shorter half extent and twice as wide.
    let depth = hx.min(hz);
    let front = add(input.centre, scale(x_axis, hx));
    let notch = [
        fixed_point(add(front, scale(z_axis, depth))),
        fixed_point(add(front, scale(x_axis, depth))),
        fixed_point(sub(front, scale(z_axis, depth))),
    ];
    Item::Footprint {
        slot: input.slot,
        corners: [
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
        ],
        notch,
        orientation: input.orientation,
        extent: input.extent,
    }
}

fn train(input: &TrainInput) -> Item {
    let total = line_length(&input.centre_line);
    let head = input.fraction.clamp(0.0, 1.0) * total;
    let mut vehicles = Vec::new();
    for index in 0..input.vehicles {
        let front = head - index as f64 * (VEHICLE_LENGTH + VEHICLE_GAP);
        let back = front - VEHICLE_LENGTH;
        if back < 0.0 {
            break;
        }
        let (Some((a, _)), Some((b, _))) = (
            point_along(&input.centre_line, back),
            point_along(&input.centre_line, front),
        ) else {
            break;
        };
        if let Some(quad) = band(a, b, VEHICLE_WIDTH / 2.0) {
            vehicles.push(fixed_quad(quad));
        }
    }
    Item::Train {
        id: input.id,
        vehicles,
    }
}

/// Builds the scene: fixed-point geometry for every element, in painter
/// order.
pub fn build(input: &SceneInput) -> Scene {
    let terrain = input.terrain.as_ref().map(|terrain| TerrainLayer {
        rows: terrain.rows,
        cols: terrain.cols,
        heights: terrain
            .heights
            .iter()
            .map(|height| {
                if height.is_finite() {
                    (height * HEIGHT_FIXED_PER_UNIT as f64).round() as i64
                } else {
                    0
                }
            })
            .collect(),
        water: terrain
            .heights
            .iter()
            .map(|height| height.is_nan() || *height == 0.0)
            .collect(),
    });
    let mut items = Vec::new();
    for piece in &input.saved_track {
        items.push(Item::SavedPiece {
            slot: piece.slot,
            quad: fixed_quad(piece.corners),
        });
    }
    for path in &input.player_track {
        items.push(Item::PlayerTrack {
            path: path.path,
            centre: path.points.iter().copied().map(fixed_point).collect(),
            band: path
                .points
                .windows(2)
                .filter_map(|pair| band(pair[0], pair[1], PLAYER_TRACK_HALF_WIDTH))
                .map(fixed_quad)
                .collect(),
        });
    }
    items.extend(input.footprints.iter().map(footprint));
    items.extend(input.trains.iter().map(train));
    items.sort_by_key(|item| {
        let [x, z] = item.anchor();
        (item.rank(), std::cmp::Reverse(z), x, item.id())
    });
    Scene { terrain, items }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_cos_matches_known_values() {
        use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI};
        let close = |a: f64, b: f64| (a - b).abs() < 1e-15;
        for (angle, sin, cos) in [
            (0.0, 0.0, 1.0),
            (FRAC_PI_6, 0.5, 3f64.sqrt() / 2.0),
            (FRAC_PI_4, 0.5f64.sqrt(), 0.5f64.sqrt()),
            (FRAC_PI_2, 1.0, 0.0),
            (PI, 0.0, -1.0),
            (-FRAC_PI_2, -1.0, 0.0),
            (3.0 * FRAC_PI_2, -1.0, 0.0),
            (2.0 * PI + FRAC_PI_6, 0.5, 3f64.sqrt() / 2.0),
        ] {
            let (s, c) = sin_cos(angle);
            assert!(close(s, sin) && close(c, cos), "{angle}: {s} {c}");
        }
        // Within a few ulps of the platform's functions over a sweep of
        // one turn either way, the range stored headings take.
        for step in -400..=400 {
            let angle = f64::from(step) * 0.0157;
            let (s, c) = sin_cos(angle);
            assert!((s - angle.sin()).abs() < 2e-15, "sin {angle}");
            assert!((c - angle.cos()).abs() < 2e-15, "cos {angle}");
        }
    }

    #[test]
    fn heading_turns_clockwise_on_the_north_up_screen() {
        // Design section 2, item 1: local X is (cos h, −sin h) in (x, z).
        let axis = local_x_axis(std::f64::consts::FRAC_PI_2);
        assert!(axis[0].abs() < 1e-15 && (axis[1] + 1.0).abs() < 1e-15);
    }

    #[test]
    fn fixed_point_rounds_to_sixteenths() {
        assert_eq!(fixed_point([1.0, -2.5]), [16, -40]);
        assert_eq!(to_fixed(0.03125), 1);
        assert_eq!(to_fixed(-0.03125), -1);
        assert_eq!(CELL_UNITS as f64, crate::view::CELL_WORLD_UNITS);
    }

    #[test]
    fn items_are_in_painter_order_whatever_the_input_order() {
        let footprint = |slot, centre| FootprintInput {
            slot,
            centre,
            heading: 0.0,
            half_extent: [10.0, 10.0],
            orientation: Orientation::Declared,
            extent: Extent::Declared,
        };
        let mut input = SceneInput {
            footprints: vec![footprint(2, [0.0, 0.0]), footprint(1, [0.0, 100.0])],
            trains: vec![TrainInput {
                id: 0,
                centre_line: vec![[0.0, 0.0], [100.0, 0.0]],
                fraction: 1.0,
                vehicles: 2,
            }],
            player_track: vec![PlayerPathInput {
                path: 0,
                points: vec![[0.0, 0.0], [100.0, 0.0]],
            }],
            ..SceneInput::default()
        };
        let scene = build(&input);
        let kinds: Vec<&str> = scene
            .items
            .iter()
            .map(|item| match item {
                Item::SavedPiece { .. } => "piece",
                Item::PlayerTrack { .. } => "track",
                Item::Footprint { slot: 1, .. } => "north footprint",
                Item::Footprint { .. } => "south footprint",
                Item::Train { .. } => "train",
            })
            .collect();
        assert_eq!(
            kinds,
            ["track", "north footprint", "south footprint", "train"]
        );
        input.footprints.reverse();
        assert_eq!(build(&input), scene);
    }

    #[test]
    fn a_train_is_drawn_back_from_its_head() {
        let scene = build(&SceneInput {
            trains: vec![TrainInput {
                id: 3,
                centre_line: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 100.0]],
                fraction: 0.5,
                vehicles: 3,
            }],
            ..SceneInput::default()
        });
        let Item::Train { vehicles, .. } = &scene.items[0] else {
            panic!("a train")
        };
        // Head at 75 along a 150 line: (50, 25). The locomotive spans 51 to
        // 75, on the second segment; the next 23 to 47, on the first,
        // centred on (35, 0); the third would start before the line and is
        // not drawn.
        assert_eq!(vehicles.len(), 2);
        let centre =
            |quad: &[FixedPoint; 4]| [(quad[0][0] + quad[2][0]) / 2, (quad[0][1] + quad[2][1]) / 2];
        assert_eq!(centre(&vehicles[1]), [fixed_point([35.0, 0.0])[0], 0]);
    }
}
