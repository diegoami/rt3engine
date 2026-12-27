//! The scene (design section 1, *Layers*; section 2, *How orientation is
//! drawn*; milestone 9 claim C4, #186): a presentation-free draw list in
//! world coordinates, each element carrying its provenance, so a renderer
//! cannot draw a declared element as if it were decoded.
//!
//! The builder turns a [`SceneInput`] (the world-model view: from a scenario
//! file here, from a session later) into a [`Scene`] whose coordinates are
//! **fixed-point integers**. Every floating-point step before that is an
//! IEEE basic operation (`+`, `−`, `×`, `÷`, `%`, `sqrt`, `floor`, `round`),
//! which gives the same bits on every platform; headings use [`sin_cos`],
//! built from those operations alone, never the platform's maths library. A
//! renderer that draws the scene with integer arithmetic (`raster2d`) then
//! draws the same pixels on Linux and Windows.
//!
//! **Limits.** The builder clamps every world coordinate to
//! `±`[`WORLD_LIMIT`] and every height to `±`[`HEIGHT_LIMIT`] before the
//! conversion (a NaN coordinate becomes 0), so the integer scene stays far
//! inside the renderer's arithmetic range whatever the input holds.

pub use engine::bridge::{BridgeKind, RailPoint, Raised};
use engine::bridge::{PIECE, SUSPENSION_SPAN, WOOD_SPAN};
use engine::track::grade_band;
pub use engine::track::GradeBand;

use std::rc::Rc;

use crate::WorldPoint;

/// Fixed-point steps per world unit: scene coordinates are 1/16 unit.
pub const FIXED_PER_UNIT: i64 = 16;

/// Fixed-point steps per height unit: terrain heights are 1/16 unit.
pub const HEIGHT_FIXED_PER_UNIT: i64 = 16;

/// World units per terrain cell, as an integer (decoded; design section 2).
pub const CELL_UNITS: i64 = 92;

/// The largest world coordinate magnitude the scene holds (declared; maps
/// are under 10⁵ units across).
pub const WORLD_LIMIT: f64 = 1.0e7;

/// The largest height magnitude the scene holds (declared).
pub const HEIGHT_LIMIT: f64 = 1.0e6;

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

/// A world coordinate in fixed point: clamped to `±WORLD_LIMIT`, then
/// rounded to the nearest step. NaN is 0.
pub fn to_fixed(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    (value.clamp(-WORLD_LIMIT, WORLD_LIMIT) * FIXED_PER_UNIT as f64).round() as i64
}

/// A world point in fixed point.
pub fn fixed_point(point: WorldPoint) -> FixedPoint {
    [to_fixed(point[0]), to_fixed(point[1])]
}

/// Sine and cosine of `angle` (radians) from IEEE basic operations only:
/// reduction to `[−π/4, π/4]` by whole quarter turns, then Taylor
/// polynomials to degree 17 and 18, accurate to about 10⁻¹⁶ there. The
/// platform's `sin` and `cos` may differ in the last bit between C
/// libraries; this does not. The reduction subtracts a rounded multiple of
/// the `f64` π/2, so it is accurate (to about 10⁻¹⁴) only for angles of a
/// few turns; [`local_x_axis`] reduces a heading modulo 2π first.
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
/// The heading is taken modulo the `f64` 2π first (`rem_euclid`, IEEE
/// basic operations, so the same bits everywhere), and a non-finite heading
/// gives local X along world +x.
///
/// **Accurate domain.** The `f64` 2π is about 2.4·10⁻¹⁶ short of 2π, so the
/// reduced angle drifts from the true one by about that much per turn (and
/// `rem_euclid` may round once when it adds 2π to a negative remainder).
/// For `|h| ≤ 64` (the scenario format's limit, about ten turns) the axis is
/// within 5·10⁻¹⁵ of `(cos h, −sin h)` per component. Beyond that it stays
/// deterministic and unit length, but its angle loses accuracy with `|h|`
/// and means nothing at 10²⁰.
pub fn local_x_axis(heading: f64) -> WorldPoint {
    if !heading.is_finite() {
        return [1.0, 0.0];
    }
    let (sin, cos) = sin_cos(heading.rem_euclid(std::f64::consts::TAU));
    [cos, -sin]
}

/// Whether an orientation is our declared reading or corroborated (C1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Orientation {
    Declared,
    Corroborated,
}

/// Whether a footprint's extent is the declared per-family table or decoded
/// (gap G3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Extent {
    Declared,
    Decoded,
}

/// What a footprint is, for the zoom table (design section 2): a station is
/// drawn as a marker from Z1, every building as a footprint from Z2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BuildingKind {
    Station,
    Building,
}

/// The terrain: heights at grid vertices, row-major. Vertex `(r, c)` is at
/// world `(c · 92, r · 92)`; a height of 0 or NaN is water, by the terrain
/// PNG's rule, as the engine's track world reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainInput {
    pub rows: usize,
    pub cols: usize,
    pub heights: Vec<f64>,
    /// The cells that the map's own table calls water, the cell that begins at a vertex in
    /// that vertex's place, for a game that goes by it. `None` where the heights say.
    pub water: Option<Vec<bool>>,
}

/// A saved track piece: its measured corner quad, a convex quadrilateral
/// in order around it, either way (design section 2, item 6); the scenario
/// format refuses any other ([`crate::scenario`]). The renderer fills
/// quads by the nonzero winding rule, so a quad that rounding makes concave
/// or crossed is still drawn one way, whatever corner is listed first.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPieceInput {
    pub slot: usize,
    pub corners: [WorldPoint; 4],
}

/// The first number of the paths that are other companies' track off the ground: its
/// bridges, ramps and tunnels. What of it lies on the ground is among the saved pieces.
pub const OTHERS_TRACK: usize = usize::MAX / 2;

/// A path the player laid: the engine's declared model.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPathInput {
    pub path: usize,
    pub points: Vec<WorldPoint>,
    /// The steepest grade (rise over run, unsigned) of each segment between
    /// consecutive points, for the grade bands. Empty when the host has no
    /// terrain to measure (the scenario file): the path then draws in the
    /// one declared player style.
    pub grades: Vec<f64>,
    /// The stretches of it off the ground, in its order: bridges and the ramps
    /// to them ([`engine::bridge::raised`]).
    pub raised: Vec<Raised>,
    /// Where it has two tracks, from where to where along it, in its order. Each lies
    /// [`LANE`] to its side of the line.
    pub double: Vec<[f64; 2]>,
}

/// How far either of two tracks lies from the line they are one path of: the original's
/// models for two are some 12.5 units wider than those for one.
pub const LANE: f64 = 6.25;

/// A building footprint: a rectangle of half extents `half_extent` along
/// its local X and Z axes, turned by `heading`.
#[derive(Debug, Clone, PartialEq)]
pub struct FootprintInput {
    pub slot: usize,
    pub kind: BuildingKind,
    pub centre: WorldPoint,
    pub heading: f64,
    pub half_extent: [f64; 2],
    pub orientation: Orientation,
    pub extent: Extent,
}

/// Why a train's leg is drawn as the straight declared segment between two
/// saved pieces' centres instead of through their shared edge (design
/// section 2, item 7): the train may then sit off the drawn quads, and a
/// badge says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fallback {
    /// The two pieces' quads share no edge.
    NoSharedEdge,
    /// A piece's quad is not convex.
    NotConvex,
    /// A piece's anchor lies outside its quad.
    AnchorOutside,
}

/// A train on a centre line (the world geometry the #149 pose contract maps
/// it to): its head at `fraction` of the line's length, with `vehicles`
/// vehicles, the locomotive first, behind it; and the fallback of the leg
/// its head is on, if that leg fell back.
///
/// `head_distance`, when the caller has it, is the head's distance along
/// the line on [`cumulative_lengths`]' own sums, and is used instead of
/// `fraction`: a head placed at a vertex is then that vertex exactly, which
/// `fraction` multiplied back by the line's length need not give (round 4
/// of PR 190). A session's trains carry it; a scenario's do not.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainInput {
    pub id: usize,
    pub centre_line: Vec<WorldPoint>,
    pub fraction: f64,
    pub head_distance: Option<f64>,
    pub vehicles: usize,
    /// The length of each vehicle along the line, from the locomotive —
    /// the original's own, read from its type's model. Given, the vehicles
    /// follow one another coupled, with no gap, each as long as its entry;
    /// a vehicle without an entry, or with one that is not a positive
    /// number, takes [`VEHICLE_LENGTH`] and leaves [`VEHICLE_GAP`] behind
    /// it. Empty, every vehicle does (the declared geometry).
    pub lengths: Vec<f64>,
    pub fallback: Option<Fallback>,
}

/// Fixed-point steps of a whole texture: a texture coordinate is kept as an
/// integer many times finer than a texel of the largest image shipped
/// (1024 pixels), so it is the same on every platform.
pub const TEXTURE_FIXED_PER_UNIT: i64 = 1 << 20;

/// One image of a texture: a side that is a power of two, and its pixels,
/// RGBA8, row-major from the top row.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextureLevel {
    pub side: u32,
    pub rgba: Vec<u8>,
}

/// A texture as its images, the largest first.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Texture {
    pub levels: Vec<TextureLevel>,
}

impl Texture {
    /// A texture of `levels`, each its side and its RGBA8 pixels, the
    /// largest first. `None` when there is no level, a side is not a power
    /// of two, the pixels do not fill their side, or a level is not half the
    /// side of the one before.
    pub fn new(levels: Vec<(u32, Vec<u8>)>) -> Option<Texture> {
        let mut sides: Vec<u32> = Vec::new();
        let mut images = Vec::new();
        for (side, rgba) in levels {
            let filled = usize::try_from(side)
                .ok()
                .and_then(|side| side.checked_pow(2))
                .and_then(|pixels| pixels.checked_mul(4))
                .is_some_and(|bytes| bytes == rgba.len());
            if side == 0 || !side.is_power_of_two() || !filled {
                return None;
            }
            if sides.last().is_some_and(|&before| side * 2 != before) {
                return None;
            }
            sides.push(side);
            images.push(TextureLevel { side, rgba });
        }
        (!images.is_empty()).then_some(Texture { levels: images })
    }
}

/// The farthest a texture coordinate goes, either way: 64 textures across.
/// The shipped models reach 42.4.
pub const TEXTURE_LIMIT: i64 = 64 * TEXTURE_FIXED_PER_UNIT;

/// A decoded model, in fixed point and before it is placed: each vertex's
/// position in model units — `x` across, `y` along, `z` up — each face's
/// three corners, and a texture coordinate for each corner in
/// [`TEXTURE_FIXED_PER_UNIT`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Model {
    pub positions: Vec<[i64; 3]>,
    pub faces: Vec<[u32; 3]>,
    pub uv: Vec<[[i64; 2]; 3]>,
    /// Shared: the types of one family (twelve houses of a style, say) are
    /// drawn from one texture.
    pub texture: Rc<Texture>,
}

impl Model {
    /// `None` when the model has no vertex, when a face names a vertex the
    /// model does not have, when the texture coordinates are not one a
    /// face, or when a coordinate lies beyond [`TEXTURE_LIMIT`].
    pub fn new(
        positions: Vec<[i64; 3]>,
        faces: Vec<[u32; 3]>,
        uv: Vec<[[i64; 2]; 3]>,
        texture: impl Into<Rc<Texture>>,
    ) -> Option<Model> {
        let vertices = positions.len();
        let whole = !positions.is_empty()
            && uv.len() == faces.len()
            && faces
                .iter()
                .flatten()
                .all(|&corner| (corner as usize) < vertices)
            && uv
                .iter()
                .flatten()
                .flatten()
                .all(|&value| value.abs() <= TEXTURE_LIMIT);
        whole.then_some(Model {
            positions,
            faces,
            uv,
            texture: texture.into(),
        })
    }

    /// The box the model spans: its least and its greatest corner, or
    /// `None` for a model without a vertex.
    pub fn bounds(&self) -> Option<[[i64; 3]; 2]> {
        let mut span = [[i64::MAX; 3], [i64::MIN; 3]];
        for position in &self.positions {
            for axis in 0..3 {
                span[0][axis] = span[0][axis].min(position[axis]);
                span[1][axis] = span[1][axis].max(position[axis]);
            }
        }
        (span[0][0] != i64::MAX).then_some(span)
    }
}

/// What a placed model stands beside, and so replaces in the 3D view. A
/// footprint's slot and a train's id are counted separately, so the kind is
/// part of it. A town's marker replaces nothing: it stands at the town
/// (counted in the session's order of places) and is only drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Beside {
    Footprint {
        slot: usize,
    },
    Train {
        id: usize,
    },
    Town {
        town: usize,
    },
    /// Span `span` of the bridges of path `path`, counted along it
    /// ([`spans`]).
    Bridge {
        path: usize,
        span: usize,
    },
}

/// A model placed in the world: standing on `base` at `at`, its `y` axis
/// along `along` (in world `x, z`; of any length; of no length or not
/// finite, along world `+z`) and its `x` axis a quarter turn before it, as a
/// footprint's axes are.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInput {
    pub beside: Beside,
    pub model: Rc<Model>,
    pub at: WorldPoint,
    pub base: f64,
    pub along: WorldPoint,
}

/// The world-model view the scene is built from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneInput {
    pub terrain: Option<TerrainInput>,
    pub saved_track: Vec<SavedPieceInput>,
    pub player_track: Vec<PlayerPathInput>,
    /// The paths being planned and not built: the track tool's draft. The
    /// 2D view draws them as it draws a built path; the 3D view gives them
    /// a shape of their own.
    pub draft_track: Vec<PlayerPathInput>,
    pub footprints: Vec<FootprintInput>,
    pub trains: Vec<TrainInput>,
    /// The trains, by id, that stand aside and are drawn half seen through.
    pub aside: Vec<usize>,
    pub models: Vec<ModelInput>,
    /// A colour for each cell of the terrain, at the vertex it begins at, in place of the
    /// land's own; empty as a rule.
    pub tints: Vec<[u8; 3]>,
}

/// The terrain in fixed point: vertex heights and water flags, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainLayer {
    pub rows: usize,
    pub cols: usize,
    pub heights: Vec<i64>,
    /// Water by the heights, a flag a vertex; or by the map's own table, a flag for the cell
    /// that begins at the vertex.
    pub water: Vec<bool>,
    pub by_cell: bool,
}

impl TerrainLayer {
    /// Whether the two triangles of cell `(row, col)` are drawn as water: the one through
    /// `(row, col + 1)` and the one through `(row + 1, col)`. By the heights a triangle is
    /// where any of its corners is.
    pub fn wet(&self, row: usize, col: usize) -> [bool; 2] {
        self.wet_over([row, row + 1], [col, col + 1])
    }

    /// The same of a block of cells between two rows and two columns. By the table it is
    /// what the cell in its middle is.
    pub fn wet_over(&self, [r0, r1]: [usize; 2], [c0, c1]: [usize; 2]) -> [bool; 2] {
        let at = |row: usize, col: usize| self.water[row * self.cols + col];
        if self.by_cell {
            return [at((r0 + r1 - 1) / 2, (c0 + c1 - 1) / 2); 2];
        }
        let ends = at(r0, c0) || at(r1, c1);
        [ends || at(r0, c1), ends || at(r1, c0)]
    }
}

/// A place on a line: the leg from which of its points, and how far along it.
pub type OnLine = (usize, i64);

/// A stretch of a path that is not on the ground.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RaisedTrack {
    /// The bridge whose level deck it is; `None` for a ramp to one.
    pub bridge: Option<BridgeKind>,
    pub from: OnLine,
    pub to: OnLine,
    /// Its line as `[x, height, z]`: the height stands in for the ground's.
    pub points: Vec<[i64; 3]>,
    /// Whether it carries two tracks.
    pub double: bool,
}

/// The part of a bridge one model stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanPart {
    Section,
    /// An end of a suspension bridge, of so many pieces of track: the first
    /// or the last.
    End {
        pieces: usize,
        last: bool,
    },
}

/// One span of a bridge: what it is and where it begins and ends along the
/// deck.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub part: SpanPart,
    pub from: f64,
    pub to: f64,
}

/// The spans of a deck `length` long, as the original divides one
/// (`docs/evidence/track-structures-v1.md`): a wooden bridge into sections of
/// two pieces, a suspension bridge into an end of ten, sections of ten and an
/// end with what is left, ten to eighteen.
pub fn spans(kind: BridgeKind, length: f64) -> Vec<Span> {
    let pieces = ((length / PIECE).round() as usize).max(1);
    let parts: Vec<(SpanPart, usize)> = match kind {
        BridgeKind::Tunnel => vec![(SpanPart::Section, pieces)],
        BridgeKind::Suspension if pieces >= 2 * SUSPENSION_SPAN => {
            let middle = pieces / SUSPENSION_SPAN - 2;
            let last = pieces % SUSPENSION_SPAN;
            let end = |pieces, last| (SpanPart::End { pieces, last }, pieces);
            std::iter::once(end(SUSPENSION_SPAN, false))
                .chain((0..middle).map(|_| (SpanPart::Section, SUSPENSION_SPAN)))
                .chain([end(SUSPENSION_SPAN + last, true)])
                .collect()
        }
        _ => vec![(SpanPart::Section, WOOD_SPAN); pieces.div_ceil(WOOD_SPAN)],
    };
    let whole: usize = parts.iter().map(|(_, pieces)| pieces).sum();
    let mut walked = 0;
    parts
        .into_iter()
        .map(|(part, pieces)| {
            let from = length * walked as f64 / whole as f64;
            walked += pieces;
            Span {
                part,
                from,
                to: length * walked as f64 / whole as f64,
            }
        })
        .collect()
}

/// One drawn element. Terrain and water are the [`TerrainLayer`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {
    /// A saved piece's measured quad (decoded geometry), drawn from Z1.
    SavedPiece { slot: usize, quad: [FixedPoint; 4] },
    /// A player path in the declared style: its centre line and one band
    /// quad per segment.
    ///
    /// `grades` holds the declared grade band of each band quad (the same
    /// index), or is empty when the path carries no grades.
    PlayerTrack {
        path: usize,
        centre: Vec<FixedPoint>,
        band: Vec<[FixedPoint; 4]>,
        grades: Vec<GradeBand>,
        /// Whether the path is a draft: planned, not built.
        draft: bool,
        /// Its stretches off the ground, in its order.
        raised: Vec<RaisedTrack>,
        /// Where it has two tracks, from where to where on its line.
        double: Vec<(OnLine, OnLine)>,
    },
    /// A footprint's corners, in order around it, starting at the corner on
    /// local `(+X, +Z)`; its centre; and the notch on its front (local +X,
    /// until C1 fixes the front), drawn only when the orientation is
    /// corroborated.
    Footprint {
        slot: usize,
        kind: BuildingKind,
        centre: FixedPoint,
        corners: [FixedPoint; 4],
        notch: [FixedPoint; 3],
        orientation: Orientation,
        extent: Extent,
    },
    /// A train's head and its vehicles, the locomotive first (declared
    /// placement). A vehicle is the band along the centre line between its
    /// back and front: one quad per straight stretch of the line it covers,
    /// so a vehicle across a bend follows both legs (round 1 of PR 190).
    /// The locomotive is shortened when the head is less than a vehicle's
    /// length along the line; at the line's start it has no quad, and only
    /// the head remains.
    Train {
        id: usize,
        head: FixedPoint,
        vehicles: Vec<Vec<[FixedPoint; 4]>>,
        /// The track's height at the back and the front of each of those
        /// quads, where it is off the ground.
        raised: Vec<Vec<Option<[i64; 2]>>>,
        fallback: Option<Fallback>,
    },
    /// A decoded model placed in the world: its vertices in world fixed
    /// point `[x, height, z]`, shared with every other placement of the
    /// same model. It stands beside a footprint or a train, whose declared
    /// geometry the 3D view then leaves out; the 2D view keeps that geometry
    /// and draws nothing for the model. The vertices come before the model
    /// in its order, so two placements are told apart without comparing the
    /// model's pixels.
    Model {
        beside: Beside,
        positions: Vec<[i64; 3]>,
        model: Rc<Model>,
    },
}

impl Item {
    /// The painter's kind rank (design section 2, item 8): track,
    /// footprints, trains, after terrain and water. A model ranks after
    /// them: the 2D view draws nothing for it.
    fn rank(&self) -> u8 {
        match self {
            Item::SavedPiece { .. } | Item::PlayerTrack { .. } => 0,
            Item::Footprint { .. } => 1,
            Item::Train { .. } => 2,
            Item::Model { .. } => 3,
        }
    }

    /// The point that orders an item within its kind: a piece's northmost
    /// corner (the westmost of those), whichever corner is listed first; a
    /// path's first point; a footprint's centre; a train's head; a model's
    /// middle, on the ground.
    pub fn anchor(&self) -> FixedPoint {
        match self {
            Item::SavedPiece { quad, .. } => quad
                .iter()
                .copied()
                .min_by_key(|&[x, z]| (std::cmp::Reverse(z), x))
                .unwrap_or([0, 0]),
            Item::PlayerTrack { centre, .. } => centre.first().copied().unwrap_or([0, 0]),
            Item::Footprint { centre, .. } => *centre,
            Item::Train { head, .. } => *head,
            Item::Model { positions, .. } => middle(positions),
        }
    }

    /// The item's slot, path or train id.
    pub fn id(&self) -> usize {
        match self {
            Item::SavedPiece { slot, .. } | Item::Footprint { slot, .. } => *slot,
            Item::PlayerTrack { path, .. } => *path,
            Item::Train { id, .. } => *id,
            Item::Model { beside, .. } => match *beside {
                Beside::Footprint { slot } => slot,
                Beside::Train { id } => id,
                Beside::Town { town } => town,
                Beside::Bridge { path, .. } => path,
            },
        }
    }

    /// The painter key: kind, world `z` descending, `x`, then the id (a
    /// saved piece before a player path with the same id).
    fn key(&self) -> (u8, std::cmp::Reverse<i64>, i64, usize, u8) {
        let [x, z] = self.anchor();
        let variant = u8::from(matches!(self, Item::PlayerTrack { .. }));
        (self.rank(), std::cmp::Reverse(z), x, self.id(), variant)
    }
}

/// A presentation-free draw list: the terrain, then the items in painter
/// order: the painter key, then the whole item, so the order is total and
/// the frame is the same whatever order the input listed them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    pub terrain: Option<TerrainLayer>,
    pub items: Vec<Item>,
    /// The trains drawn half seen through ([`SceneInput::aside`]).
    pub aside: Vec<usize>,
    /// The land's colours, cell by cell ([`SceneInput::tints`]); empty for its own.
    pub tints: Vec<[u8; 3]>,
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

/// The unit vector along `a`, or `None` for a zero or non-finite vector.
fn unit(a: WorldPoint) -> Option<WorldPoint> {
    let len = length(a);
    (len > 0.0 && len.is_finite()).then(|| scale(a, 1.0 / len))
}

fn clamp_point(point: WorldPoint) -> WorldPoint {
    point.map(|value| {
        if value.is_nan() {
            0.0
        } else {
            value.clamp(-WORLD_LIMIT, WORLD_LIMIT)
        }
    })
}

/// The quad of half width `half` around the segment `a → b`, or `None` for
/// a zero-length segment.
fn band(a: WorldPoint, b: WorldPoint, half: f64) -> Option<[WorldPoint; 4]> {
    let along = unit(sub(b, a))?;
    let side = [-along[1] * half, along[0] * half];
    Some([add(a, side), add(b, side), sub(b, side), sub(a, side)])
}

/// The point at distance `at` along `line` (clamped to its ends).
///
/// `at` is compared with each segment's **cumulative end**, the same sum
/// in the same order as [`line_length`], before anything is subtracted: a
/// distance equal to a vertex's (the line's length, say) is that vertex
/// exactly, whatever `at - walked` would round to (rounds 2 and 3 of PR
/// 190).
pub fn point_along(line: &[WorldPoint], at: f64) -> Option<WorldPoint> {
    let cumulative = cumulative_lengths(line);
    let mut last = None;
    for (index, pair) in line.windows(2).enumerate() {
        let step = sub(pair[1], pair[0]);
        let Some(direction) = unit(step) else {
            continue;
        };
        let (walked, end) = (cumulative[index], cumulative[index + 1]);
        let len = end - walked;
        if at >= end {
            if at == end {
                return Some(pair[1]);
            }
        } else {
            let into = (at - walked).clamp(0.0, len);
            return Some(add(pair[0], scale(direction, into)));
        }
        last = Some(pair[1]);
    }
    last.or_else(|| line.first().copied())
}

/// The centre line from distance `back` to distance `front` along `line`:
/// the point at `back`, every vertex strictly between, the point at
/// `front`.
fn stretch(line: &[WorldPoint], back: f64, front: f64) -> Option<Vec<WorldPoint>> {
    let mut points = vec![point_along(line, back)?];
    for (pair, walked) in line.windows(2).zip(&cumulative_lengths(line)[1..]) {
        if *walked > back && *walked < front {
            points.push(pair[1]);
        }
    }
    points.push(point_along(line, front)?);
    Some(points)
}

/// The distance along `line` of each of its points: 0, then each
/// segment's length added in order. Every distance the scene compares (a
/// line's length, a vertex's distance, a session's head) is one of these
/// sums or is measured on them, so a distance equal to a vertex's is that
/// vertex exactly.
pub fn cumulative_lengths(line: &[WorldPoint]) -> Vec<f64> {
    let mut cumulative = Vec::with_capacity(line.len().max(1));
    cumulative.push(0.0);
    for pair in line.windows(2) {
        let walked = cumulative[cumulative.len() - 1];
        cumulative.push(walked + length(sub(pair[1], pair[0])));
    }
    cumulative
}

fn line_length(line: &[WorldPoint]) -> f64 {
    cumulative_lengths(line).last().copied().unwrap_or(0.0)
}

fn fixed_quad(quad: [WorldPoint; 4]) -> [FixedPoint; 4] {
    quad.map(fixed_point)
}

fn saved_piece(input: &SavedPieceInput) -> Item {
    Item::SavedPiece {
        slot: input.slot,
        quad: fixed_quad(input.corners.map(clamp_point)),
    }
}

fn footprint(input: &FootprintInput) -> Item {
    let centre = clamp_point(input.centre);
    let x_axis = local_x_axis(input.heading);
    // Local Z is local X turned a quarter turn, so heading 0 has local X
    // along world +x and local Z along world +z.
    let z_axis = [-x_axis[1], x_axis[0]];
    let half = |value: f64| {
        if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, WORLD_LIMIT)
        }
    };
    let [hx, hz] = input.half_extent.map(half);
    let corner = |sx: f64, sz: f64| {
        fixed_point(add(
            centre,
            add(scale(x_axis, sx * hx), scale(z_axis, sz * hz)),
        ))
    };
    // The notch: a triangle on the +X edge pointing out, as deep as the
    // shorter half extent and twice as wide.
    let depth = hx.min(hz);
    let front = add(centre, scale(x_axis, hx));
    let notch = [
        fixed_point(add(front, scale(z_axis, depth))),
        fixed_point(add(front, scale(x_axis, depth))),
        fixed_point(sub(front, scale(z_axis, depth))),
    ];
    Item::Footprint {
        slot: input.slot,
        kind: input.kind,
        centre: fixed_point(centre),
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

/// A train's vehicle on its centre line: the points of the line it covers,
/// from its back to its front, and those two distances along the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Vehicle {
    pub points: Vec<WorldPoint>,
    pub back: f64,
    pub front: f64,
}

impl Vehicle {
    /// The vehicle's middle on `line`, and the direction it faces, of unit
    /// length; `None` when it has neither.
    pub fn pose(&self, line: &[WorldPoint]) -> Option<(WorldPoint, WorldPoint)> {
        self.pose_at(line, (self.front - self.back) / 2.0)
    }

    /// The point `from_front` behind the vehicle's front on `line` (at the
    /// line's start when that is before it), and the direction the vehicle
    /// faces, of unit length; `None` when it has neither.
    pub fn pose_at(
        &self,
        line: &[WorldPoint],
        from_front: f64,
    ) -> Option<(WorldPoint, WorldPoint)> {
        let at = point_along(line, self.front - from_front)?;
        let facing = unit(sub(*self.points.last()?, *self.points.first()?))?;
        Some((at, facing))
    }
}

/// A train's centre line, every point clamped, and the distance along it of
/// the train's head: the caller's measured distance when it has one, else
/// the fraction of the line's length; either clamped to the line.
fn line_and_head(input: &TrainInput) -> (Vec<WorldPoint>, f64) {
    let line: Vec<WorldPoint> = input.centre_line.iter().copied().map(clamp_point).collect();
    let total = line_length(&line);
    let fraction = if input.fraction.is_nan() {
        0.0
    } else {
        input.fraction.clamp(0.0, 1.0)
    };
    let head = match input.head_distance {
        Some(distance) if !distance.is_nan() => distance.clamp(0.0, total),
        _ => fraction * total,
    };
    (line, head)
}

/// The length of vehicle `index` as the input gives it: its own entry, when
/// that is a positive number, else the declared [`VEHICLE_LENGTH`], with
/// `false` to say it is the declared one.
fn length_of(input: &TrainInput, index: usize) -> (f64, bool) {
    match input.lengths.get(index).copied() {
        Some(length) if length.is_finite() && length > 0.0 => (length, true),
        _ => (VEHICLE_LENGTH, false),
    }
}

/// A train's vehicles along its line from the head at `head`, the
/// locomotive first: each the stretch of the line between its back and its
/// front. A vehicle of its own length is coupled to the next; a declared
/// one leaves [`VEHICLE_GAP`]. A locomotive whose full length does not fit
/// behind the head is taken shortened, from the line's start (round 3 of
/// PR 187); a later vehicle that does not fit is left out.
fn vehicles_on(line: &[WorldPoint], head: f64, input: &TrainInput) -> Vec<Vehicle> {
    let mut vehicles = Vec::new();
    let mut front = head;
    for index in 0..input.vehicles {
        let (length, own) = length_of(input, index);
        let mut back = front - length;
        if back < 0.0 {
            if index > 0 {
                break;
            }
            back = 0.0;
        }
        let Some(points) = stretch(line, back, front) else {
            break;
        };
        vehicles.push(Vehicle {
            points,
            back,
            front,
        });
        front = if own {
            back
        } else {
            front - VEHICLE_LENGTH - VEHICLE_GAP
        };
    }
    vehicles
}

/// A train's vehicles on its centre line as the scene places the train's
/// boxes: the locomotive first, each the stretch of the line it covers.
pub fn vehicles_of(input: &TrainInput) -> Vec<Vehicle> {
    let (line, head) = line_and_head(input);
    vehicles_on(&line, head, input)
}

/// The height of raised track at a point of its line: the highest, where
/// lines cross. `None` where the track there is on the ground.
pub fn raised_height(tracks: &[PlayerPathInput], at: WorldPoint) -> Option<f64> {
    let near = |a: WorldPoint, b: WorldPoint, aside: f64| -> Option<f64> {
        let step = sub(b, a);
        let squared = step[0] * step[0] + step[1] * step[1];
        let from = sub(at, a);
        let part = if squared > 0.0 {
            ((from[0] * step[0] + from[1] * step[1]) / squared).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let away = length(sub(at, add(a, scale(step, part))));
        (away <= 1.0 + aside).then_some(part)
    };
    tracks
        .iter()
        .flat_map(|track| {
            // A train on one of two tracks runs beside the line.
            let aside = if track.double.is_empty() { 0.0 } else { LANE };
            let raised = track.raised.iter();
            raised.map(move |raised| (raised, aside))
        })
        .flat_map(|(raised, aside)| raised.points.windows(2).map(move |pair| (pair, aside)))
        .filter_map(|(pair, aside)| {
            let part = near(pair[0].at, pair[1].at, aside)?;
            Some(pair[0].height + (pair[1].height - pair[0].height) * part)
        })
        .fold(None, |most: Option<f64>, height| {
            Some(most.map_or(height, |most| most.max(height)))
        })
}

/// A path's raised stretches on its line of `points`, and where it has two tracks.
fn raised_track(
    path: &PlayerPathInput,
    points: &[WorldPoint],
) -> (Vec<RaisedTrack>, Vec<(OnLine, OnLine)>) {
    if (path.raised.is_empty() && path.double.is_empty()) || points.len() < 2 {
        return (Vec::new(), Vec::new());
    }
    let walked = cumulative_lengths(points);
    let place = |along: f64| -> OnLine {
        // A distance that is a vertex's but for rounding is that vertex.
        let leg = walked[1..]
            .partition_point(|end| *end <= along + 1e-6)
            .min(points.len() - 2);
        let far = walked[leg + 1] - walked[leg];
        (leg, to_fixed((along - walked[leg]).clamp(0.0, far)))
    };
    let doubled = |raised: &Raised| {
        let middle = (raised.from() + raised.to()) / 2.0;
        let mut double = path.double.iter();
        double.any(|[from, to]| (*from..=*to).contains(&middle))
    };
    let raised = path.raised.iter();
    let raised = raised
        .map(|raised| RaisedTrack {
            double: doubled(raised),
            bridge: raised.bridge,
            from: place(raised.from()),
            to: place(raised.to()),
            points: raised
                .points
                .iter()
                .map(|point| {
                    let [x, z] = fixed_point(clamp_point(point.at));
                    [x, fixed_height(point.height), z]
                })
                .collect(),
        })
        .collect();
    let double = path.double.iter();
    let double = double
        .map(|[from, to]| (place(*from), place(*to)))
        .collect();
    (raised, double)
}

fn train(input: &TrainInput, tracks: &[PlayerPathInput]) -> Item {
    let (line, head) = line_and_head(input);
    let mut vehicles = Vec::new();
    let mut raised = Vec::new();
    for vehicle in vehicles_on(&line, head, input) {
        let quads: Vec<[FixedPoint; 4]> = vehicle
            .points
            .windows(2)
            .filter_map(|pair| band(pair[0], pair[1], VEHICLE_WIDTH / 2.0))
            .map(fixed_quad)
            .collect();
        if !quads.is_empty() {
            let height = |at: WorldPoint| raised_height(tracks, at).map(fixed_height);
            raised.push(
                vehicle
                    .points
                    .windows(2)
                    .filter(|pair| band(pair[0], pair[1], 1.0).is_some())
                    .map(|pair| {
                        let (back, front) = (height(pair[0]), height(pair[1]));
                        // At a ramp's foot the ground is as high as the ramp.
                        Some([back.or(front)?, front.or(back)?])
                    })
                    .collect(),
            );
            vehicles.push(quads);
        }
    }
    Item::Train {
        id: input.id,
        head: fixed_point(point_along(&line, head).unwrap_or([0.0, 0.0])),
        vehicles,
        raised,
        fallback: input.fallback,
    }
}

fn fixed_height(height: f64) -> i64 {
    if height.is_finite() {
        (height.clamp(-HEIGHT_LIMIT, HEIGHT_LIMIT) * HEIGHT_FIXED_PER_UNIT as f64).round() as i64
    } else {
        0
    }
}

/// A placed model's middle on the ground: the mean of its vertices, or the
/// origin when it has none.
fn middle(positions: &[[i64; 3]]) -> FixedPoint {
    let mut sum = [0i128; 2];
    for [x, _, z] in positions {
        sum[0] += i128::from(*x);
        sum[1] += i128::from(*z);
    }
    let count = (positions.len().max(1)) as i128;
    sum.map(|value| (value / count) as i64)
}

/// A model's vertices placed in the world: its `y` axis along `along` and
/// its `x` axis a quarter turn before it, as a footprint's axes are (so
/// `along` of world `+z` puts local X along world `+x`).
fn placed(input: &ModelInput) -> Item {
    let at = clamp_point(input.at);
    let base = if input.base.is_nan() {
        0.0
    } else {
        input.base.clamp(-HEIGHT_LIMIT, HEIGHT_LIMIT)
    };
    let z_axis = unit(input.along).unwrap_or([0.0, 1.0]);
    let x_axis = [z_axis[1], -z_axis[0]];
    let world = |steps: i64| steps as f64 / FIXED_PER_UNIT as f64;
    let positions = input
        .model
        .positions
        .iter()
        .map(|[x, y, z]| {
            let (x, y) = (world(*x), world(*y));
            [
                to_fixed(at[0] + x_axis[0] * x + z_axis[0] * y),
                fixed_height(base + world(*z)),
                to_fixed(at[1] + x_axis[1] * x + z_axis[1] * y),
            ]
        })
        .collect();
    Item::Model {
        beside: input.beside,
        model: Rc::clone(&input.model),
        positions,
    }
}

/// The trains of a scene and its models, in no order.
fn trains(input: &SceneInput) -> impl Iterator<Item = Item> + '_ {
    let tracks = &input.player_track;
    let trains = input.trains.iter().map(|one| train(one, tracks));
    trains.chain(input.models.iter().map(placed))
}

/// The scene of an input's trains and models alone, to draw over one that was
/// built without them. Its track is only what they run on.
pub fn build_trains(input: &SceneInput) -> Scene {
    let mut items: Vec<Item> = trains(input).collect();
    items.sort_by(|a, b| a.key().cmp(&b.key()).then_with(|| a.cmp(b)));
    Scene {
        terrain: None,
        items,
        aside: input.aside.clone(),
        tints: Vec::new(),
    }
}

/// The table of water of a terrain, where it has one for all of its cells.
fn table(terrain: &TerrainInput) -> Option<&Vec<bool>> {
    let cells = terrain.water.as_ref()?;
    (cells.len() == terrain.heights.len()).then_some(cells)
}

/// Builds the scene: fixed-point geometry for every element, in painter
/// order. A terrain whose height list is not `rows × cols` long, or that
/// has fewer than two rows or columns, is left out.
pub fn build(input: &SceneInput) -> Scene {
    let terrain = input
        .terrain
        .as_ref()
        .filter(|terrain| {
            terrain.rows >= 2
                && terrain.cols >= 2
                && terrain.rows.checked_mul(terrain.cols) == Some(terrain.heights.len())
        })
        .map(|terrain| TerrainLayer {
            rows: terrain.rows,
            cols: terrain.cols,
            heights: terrain.heights.iter().copied().map(fixed_height).collect(),
            water: match table(terrain) {
                Some(cells) => cells.clone(),
                None => terrain
                    .heights
                    .iter()
                    .map(|height| height.is_nan() || *height == 0.0)
                    .collect(),
            },
            by_cell: table(terrain).is_some(),
        });
    let mut items = Vec::new();
    items.extend(input.saved_track.iter().map(saved_piece));
    let built = input.player_track.iter().map(|path| (path, false));
    let drafts = input.draft_track.iter().map(|path| (path, true));
    for (path, draft) in built.chain(drafts) {
        let points: Vec<WorldPoint> = path.points.iter().copied().map(clamp_point).collect();
        // A segment with no band (degenerate) drops its grade with it, so
        // `band` and `grades` stay index for index.
        let graded = path.grades.len() + 1 == points.len();
        let mut quads = Vec::new();
        let mut grades = Vec::new();
        for (index, pair) in points.windows(2).enumerate() {
            if let Some(quad) = band(pair[0], pair[1], PLAYER_TRACK_HALF_WIDTH) {
                quads.push(fixed_quad(quad));
                if graded {
                    grades.push(grade_band(path.grades[index]));
                }
            }
        }
        let (raised, double) = raised_track(path, &points);
        items.push(Item::PlayerTrack {
            path: path.path,
            centre: points.iter().copied().map(fixed_point).collect(),
            band: quads,
            grades,
            draft,
            raised,
            double,
        });
    }
    items.extend(input.footprints.iter().map(footprint));
    items.extend(trains(input));
    items.sort_by(|a, b| a.key().cmp(&b.key()).then_with(|| a.cmp(b)));
    // As many as the terrain has vertices, or none.
    let whole = terrain
        .as_ref()
        .is_some_and(|one| one.heights.len() == input.tints.len());
    Scene {
        terrain,
        items,
        aside: input.aside.clone(),
        tints: if whole {
            input.tints.clone()
        } else {
            Vec::new()
        },
    }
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
        // one turn either way.
        for step in -400..=400 {
            let angle = f64::from(step) * 0.0157;
            let (s, c) = sin_cos(angle);
            assert!((s - angle.sin()).abs() < 2e-15, "sin {angle}");
            assert!((c - angle.cos()).abs() < 2e-15, "cos {angle}");
        }
    }

    #[test]
    fn headings_are_accurate_to_ten_turns() {
        // Round 2 of PR 187: within the format's ±64 rad the axis is the
        // true (cos h, −sin h), against the platform's functions.
        for step in -64_000..=64_000 {
            let heading = f64::from(step) * 0.001;
            let axis = local_x_axis(heading);
            assert!((axis[0] - heading.cos()).abs() < 5e-15, "{heading}");
            assert!((axis[1] + heading.sin()).abs() < 5e-15, "{heading}");
        }
    }

    #[test]
    fn any_heading_is_reduced_the_same_way_before_its_axis_is_taken() {
        // Round 1 of PR 187: 1e20 radians lost its remainder in the quarter
        // turn reduction. Any finite heading now goes through the same
        // rem_euclid by the f64 2π first, so its axis is that reduced
        // angle's (a determinism check, not an accuracy one, past ±64).
        for heading in [
            1e20,
            -1e20,
            64.0,
            -64.0,
            1e6 + 0.3,
            std::f64::consts::TAU * 3.0 + 0.6,
        ] {
            let reduced = heading.rem_euclid(std::f64::consts::TAU);
            let axis = local_x_axis(heading);
            assert!((axis[0] - reduced.cos()).abs() < 2e-15, "{heading}");
            assert!((axis[1] + reduced.sin()).abs() < 2e-15, "{heading}");
        }
        assert_eq!(local_x_axis(f64::NAN), [1.0, 0.0]);
        assert_eq!(local_x_axis(f64::INFINITY), [1.0, 0.0]);
    }

    #[test]
    fn heading_turns_clockwise_on_the_north_up_screen() {
        // Design section 2, item 1: local X is (cos h, −sin h) in (x, z).
        let axis = local_x_axis(std::f64::consts::FRAC_PI_2);
        assert!(axis[0].abs() < 1e-15 && (axis[1] + 1.0).abs() < 1e-15);
    }

    #[test]
    fn fixed_point_rounds_to_sixteenths_within_the_limit() {
        assert_eq!(fixed_point([1.0, -2.5]), [16, -40]);
        assert_eq!(to_fixed(0.03125), 1);
        assert_eq!(to_fixed(-0.03125), -1);
        assert_eq!(to_fixed(1e300), to_fixed(WORLD_LIMIT));
        assert_eq!(to_fixed(-1e300), -to_fixed(WORLD_LIMIT));
        assert_eq!(to_fixed(f64::NAN), 0);
        assert_eq!(fixed_height(-1e20), -fixed_height(HEIGHT_LIMIT));
        assert_eq!(CELL_UNITS as f64, crate::view::CELL_WORLD_UNITS);
    }

    fn footprint_at(slot: usize, centre: WorldPoint) -> FootprintInput {
        FootprintInput {
            slot,
            kind: BuildingKind::Building,
            centre,
            heading: 0.0,
            half_extent: [10.0, 10.0],
            orientation: Orientation::Declared,
            extent: Extent::Declared,
        }
    }

    #[test]
    fn items_are_in_painter_order_whatever_the_input_order() {
        let mut input = SceneInput {
            footprints: vec![footprint_at(2, [0.0, 0.0]), footprint_at(1, [0.0, 100.0])],
            trains: vec![TrainInput {
                lengths: Vec::new(),
                id: 0,
                centre_line: vec![[0.0, 0.0], [100.0, 0.0]],
                fraction: 1.0,
                head_distance: None,
                vehicles: 2,
                fallback: None,
            }],
            player_track: vec![PlayerPathInput {
                double: Vec::new(),
                path: 0,
                points: vec![[0.0, 0.0], [100.0, 0.0]],
                grades: Vec::new(),
                raised: Vec::new(),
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
                Item::Model { .. } => "model",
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
    fn ties_in_z_are_broken_by_x_then_id_then_the_whole_item() {
        // Round 1 of PR 187: overlapping footprints tied in z.
        let mut same = footprint_at(4, [0.0, 50.0]);
        same.orientation = Orientation::Corroborated;
        let input = SceneInput {
            footprints: vec![
                footprint_at(9, [30.0, 50.0]),
                footprint_at(4, [0.0, 50.0]),
                footprint_at(2, [30.0, 50.0]),
                same,
            ],
            ..SceneInput::default()
        };
        let order: Vec<(i64, usize)> = build(&input)
            .items
            .iter()
            .map(|item| (item.anchor()[0], item.id()))
            .collect();
        assert_eq!(order, [(0, 4), (0, 4), (480, 2), (480, 9)]);
        // The two identical keys differ only in the orientation tag: the
        // whole-item comparison orders them the same way from any input
        // order.
        let mut reversed = input.clone();
        reversed.footprints.reverse();
        assert_eq!(build(&reversed), build(&input));
    }

    #[test]
    fn a_train_is_drawn_back_from_its_head() {
        let scene = build(&SceneInput {
            trains: vec![TrainInput {
                lengths: Vec::new(),
                id: 3,
                centre_line: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 100.0]],
                fraction: 0.5,
                head_distance: None,
                vehicles: 3,
                fallback: None,
            }],
            ..SceneInput::default()
        });
        let Item::Train { head, vehicles, .. } = &scene.items[0] else {
            panic!("a train")
        };
        // Head at 75 along a 150 line: (50, 25), the train's anchor. The
        // locomotive spans 51 to 75, on the second segment; the next 23 to
        // 47, on the first, centred on (35, 0); the third would start
        // before the line and is not drawn.
        assert_eq!(*head, fixed_point([50.0, 25.0]));
        assert_eq!(scene.items[0].anchor(), *head);
        assert_eq!(vehicles.len(), 2);
        assert_eq!((vehicles[0].len(), vehicles[1].len()), (1, 1));
        let centre =
            |quad: &[FixedPoint; 4]| [(quad[0][0] + quad[2][0]) / 2, (quad[0][1] + quad[2][1]) / 2];
        assert_eq!(centre(&vehicles[1][0]), [fixed_point([35.0, 0.0])[0], 0]);
    }

    #[test]
    fn a_head_distance_at_a_vertex_is_that_vertex_exactly() {
        // Round 4 of PR 190: on this line the fraction of the third
        // vertex's distance, multiplied back by the line's length, is one
        // ulp short, and the head rounds to the fixed-point step beside the
        // vertex. The head's distance, given, lands on the vertex.
        let line = vec![
            [-3.96875, 10.59375],
            [-5.15625, 6.40625],
            [-9.21875, -2.34375],
            [-11.53125, -11.78125],
        ];
        let cumulative = cumulative_lengths(&line);
        let (at, total) = (cumulative[2], cumulative[3]);
        assert_ne!(at / total * total, at, "the fraction does not round-trip");
        let head = |head_distance: Option<f64>| {
            let scene = build(&SceneInput {
                trains: vec![TrainInput {
                    lengths: Vec::new(),
                    id: 1,
                    centre_line: line.clone(),
                    fraction: at / total,
                    head_distance,
                    vehicles: 1,
                    fallback: None,
                }],
                ..SceneInput::default()
            });
            scene.items[0].anchor()
        };
        assert_ne!(head(None), fixed_point(line[2]), "the fraction misses it");
        assert_eq!(head(Some(at)), fixed_point(line[2]));
    }

    #[test]
    fn a_vehicle_across_a_bend_follows_both_legs() {
        // Round 1 of PR 190: a vehicle was the chord between its ends, so a
        // locomotive at the end of a bent path faced across the turn. The
        // locomotive ends at (40, 120): its last 20 units are on the last
        // leg, along +z, and its first 4 before the bend, along +x.
        let scene = build(&SceneInput {
            trains: vec![TrainInput {
                lengths: Vec::new(),
                id: 1,
                centre_line: vec![
                    [10.0, 100.0],
                    [25.0, 100.0],
                    [40.0, 100.0],
                    [40.0, 110.0],
                    [40.0, 120.0],
                ],
                fraction: 1.0,
                head_distance: None,
                vehicles: 1,
                fallback: None,
            }],
            ..SceneInput::default()
        });
        let Item::Train { head, vehicles, .. } = &scene.items[0] else {
            panic!("a train")
        };
        assert_eq!(*head, fixed_point([40.0, 120.0]));
        let quad = |a: WorldPoint, b: WorldPoint| fixed_quad(band(a, b, 5.0).expect("band"));
        assert_eq!(
            vehicles[0],
            [
                quad([36.0, 100.0], [40.0, 100.0]),
                quad([40.0, 100.0], [40.0, 110.0]),
                quad([40.0, 110.0], [40.0, 120.0]),
            ]
        );
    }

    #[test]
    fn a_locomotive_that_does_not_fit_is_shortened() {
        // Round 3 of PR 187: a head 23 units along the line dropped the
        // whole train.
        let vehicles = |fraction: f64| {
            let scene = build(&SceneInput {
                trains: vec![TrainInput {
                    lengths: Vec::new(),
                    id: 1,
                    centre_line: vec![[-46.0, 0.0], [46.0, 0.0]],
                    fraction,
                    head_distance: None,
                    vehicles: 2,
                    fallback: None,
                }],
                ..SceneInput::default()
            });
            let Item::Train { vehicles, .. } = &scene.items[0] else {
                panic!("a train")
            };
            vehicles.clone()
        };
        let quarter = vehicles(0.25);
        assert_eq!(quarter.len(), 1, "a shortened locomotive, no car");
        let xs: Vec<i64> = quarter[0]
            .iter()
            .flatten()
            .map(|corner| corner[0])
            .collect();
        assert_eq!(xs.iter().min(), Some(&to_fixed(-46.0)));
        assert_eq!(xs.iter().max(), Some(&to_fixed(-23.0)));
        assert!(vehicles(0.0).is_empty(), "at the start only the head");
        assert_eq!(vehicles(1.0).len(), 2);
    }

    #[test]
    fn a_malformed_terrain_is_left_out() {
        let terrain = |rows, cols, len| SceneInput {
            terrain: Some(TerrainInput {
                rows,
                cols,
                heights: vec![1.0; len],
                water: None,
            }),
            ..SceneInput::default()
        };
        assert!(build(&terrain(2, 2, 4)).terrain.is_some());
        assert!(build(&terrain(2, 2, 3)).terrain.is_none());
        assert!(build(&terrain(1, 4, 4)).terrain.is_none());
        assert!(build(&terrain(usize::MAX, 2, 4)).terrain.is_none());
    }
    /// A cube of side `side` model units about the origin, from `z` = 0 up:
    /// its eight corners and twelve faces, each face over the whole of a
    /// white texture of `pixels` to a side down to one pixel.
    fn cube(side: f64, pixels: u32) -> Model {
        let fixed = |value: f64| (value * FIXED_PER_UNIT as f64).round() as i64;
        let (half, top) = (fixed(side / 2.0), fixed(side));
        let positions = vec![
            [-half, -half, top],
            [half, -half, top],
            [half, half, top],
            [-half, half, top],
            [-half, -half, 0],
            [half, -half, 0],
            [half, half, 0],
            [-half, half, 0],
        ];
        let faces: Vec<[u32; 3]> = [
            [0, 1, 2],
            [0, 2, 3],
            [0, 4, 5],
            [0, 5, 1],
            [1, 5, 6],
            [1, 6, 2],
            [2, 6, 7],
            [2, 7, 3],
            [3, 7, 4],
            [3, 4, 0],
            [4, 7, 6],
            [4, 6, 5],
        ]
        .into_iter()
        .collect();
        let whole = TEXTURE_FIXED_PER_UNIT;
        let uv = faces
            .iter()
            .map(|_| [[0, 0], [whole, 0], [whole, whole]])
            .collect();
        let levels = (0..pixels.ilog2() + 1)
            .map(|level| {
                let side = pixels >> level;
                (side, vec![255; side as usize * side as usize * 4])
            })
            .collect();
        let texture = Texture::new(levels).expect("a texture");
        Model::new(positions, faces, uv, texture).expect("a model")
    }

    #[test]
    fn a_texture_is_images_of_power_of_two_sides_each_half_the_one_before() {
        assert!(Texture::new(vec![(4, vec![0; 64]), (2, vec![0; 16]), (1, vec![0; 4])]).is_some());
        assert!(Texture::new(Vec::new()).is_none());
        assert!(
            Texture::new(vec![(3, vec![0; 36])]).is_none(),
            "3 is not a power of two"
        );
        assert!(
            Texture::new(vec![(4, vec![0; 63])]).is_none(),
            "the pixels do not fill the side"
        );
        assert!(
            Texture::new(vec![(4, vec![0; 64]), (1, vec![0; 4])]).is_none(),
            "a quarter of the side, not half"
        );
        assert!(
            Texture::new(vec![(4, vec![0; 64]), (8, vec![0; 256])]).is_none(),
            "the largest comes first"
        );
    }

    #[test]
    fn a_model_refuses_a_missing_vertex_and_wants_a_coordinate_a_corner() {
        let texture = Texture::new(vec![(2, vec![0; 16])]).expect("a texture");
        let face = [0u32, 1, 2];
        assert!(Model::new(
            vec![[0; 3]; 3],
            vec![face],
            vec![[[0; 2]; 3]],
            texture.clone()
        )
        .is_some());
        assert!(
            Model::new(
                vec![[0; 3]; 2],
                vec![face],
                vec![[[0; 2]; 3]],
                texture.clone()
            )
            .is_none(),
            "vertex 2 of 2"
        );
        assert!(
            Model::new(vec![[0; 3]; 3], vec![face], vec![], texture).is_none(),
            "no coordinate for the face"
        );
    }

    #[test]
    fn a_model_is_placed_with_a_footprints_axes_and_stands_on_its_base() {
        let model = Rc::new(cube(10.0, 2));
        assert_eq!(model.bounds(), Some([[-80, -80, 0], [80, 80, 160]]));
        let place = |at: WorldPoint, base: f64, along: WorldPoint| {
            let scene = build(&SceneInput {
                models: vec![ModelInput {
                    beside: Beside::Train { id: 3 },
                    model: Rc::clone(&model),
                    at,
                    base,
                    along,
                }],
                ..SceneInput::default()
            });
            let [Item::Model {
                beside, positions, ..
            }] = scene.items.as_slice()
            else {
                panic!("one placed model: {:?}", scene.items);
            };
            assert_eq!(*beside, Beside::Train { id: 3 });
            positions.clone()
        };
        // Along world +z: the model's x is world x, its y world z, and it
        // stands from its base to a side above it.
        let along_z = place([500.0, 500.0], 2.0, [0.0, 1.0]);
        assert_eq!(
            along_z[2],
            [to_fixed(505.0), to_fixed(12.0), to_fixed(505.0)]
        );
        assert_eq!(
            along_z[4],
            [to_fixed(495.0), to_fixed(2.0), to_fixed(495.0)]
        );
        // Along world +x, whatever the length of the direction: the model's
        // y is world x and its x is world −z.
        let along_x = place([500.0, 500.0], 2.0, [1.0, 0.0]);
        assert_eq!(along_x, place([500.0, 500.0], 2.0, [7.0, 0.0]));
        assert_eq!(
            along_x[2],
            [to_fixed(505.0), to_fixed(12.0), to_fixed(495.0)]
        );
        // Of no length, the direction is world +z; a height that is not a
        // number is 0.
        assert_eq!(place([500.0, 500.0], 2.0, [0.0, 0.0]), along_z);
        assert_eq!(
            place([500.0, 500.0], f64::NAN, [f64::NAN, 1.0]),
            place([500.0, 500.0], 0.0, [0.0, 1.0]),
        );
        // Its middle on the ground is its anchor, and what it stands beside
        // is its id.
        let scene = build(&SceneInput {
            models: vec![ModelInput {
                beside: Beside::Footprint { slot: 3 },
                model: Rc::clone(&model),
                at: [500.0, 500.0],
                base: 2.0,
                along: [0.0, 1.0],
            }],
            ..SceneInput::default()
        });
        assert_eq!(scene.items[0].anchor(), [to_fixed(500.0), to_fixed(500.0)]);
        assert_eq!(scene.items[0].id(), 3);
    }

    /// A straight line of ten cells, east.
    fn straight() -> Vec<WorldPoint> {
        vec![[0.0, 0.0], [920.0, 0.0]]
    }

    fn four_vehicles(lengths: Vec<f64>) -> TrainInput {
        TrainInput {
            id: 0,
            centre_line: straight(),
            fraction: 0.0,
            head_distance: Some(600.0),
            vehicles: 4,
            lengths,
            fallback: None,
        }
    }

    fn stretches(input: &TrainInput) -> Vec<(f64, f64)> {
        vehicles_of(input)
            .into_iter()
            .map(|vehicle| (vehicle.front, vehicle.back))
            .collect()
    }

    #[test]
    fn vehicles_of_their_own_length_are_coupled_and_declared_ones_leave_a_gap() {
        // Declared: 24 long, a gap of 4, each from the head.
        assert_eq!(
            stretches(&four_vehicles(Vec::new())),
            vec![
                (600.0, 576.0),
                (572.0, 548.0),
                (544.0, 520.0),
                (516.0, 492.0)
            ]
        );
        // Their own: each as long as given, the next coupled behind it. A
        // length that is not a positive number is the declared one, and
        // leaves the gap.
        assert_eq!(
            stretches(&four_vehicles(vec![16.0, 14.0, 0.0, 40.0])),
            vec![
                (600.0, 584.0),
                (584.0, 570.0),
                (570.0, 546.0),
                (542.0, 502.0)
            ]
        );
        assert_eq!(
            stretches(&four_vehicles(vec![16.0, f64::NAN])),
            vec![
                (600.0, 584.0),
                (584.0, 560.0),
                (556.0, 532.0),
                (528.0, 504.0)
            ]
        );
    }

    #[test]
    fn a_pose_is_taken_at_a_distance_behind_the_vehicles_front() {
        let mut input = four_vehicles(vec![16.0]);
        input.vehicles = 1;
        let vehicles = vehicles_of(&input);
        let [vehicle] = vehicles.as_slice() else {
            panic!("one vehicle");
        };
        let (at, facing) = vehicle.pose_at(&input.centre_line, 6.0).expect("a pose");
        assert_eq!(at, [594.0, 0.0]);
        assert_eq!(facing, [1.0, 0.0]);
        // The middle is half the stretch behind the front.
        assert_eq!(
            vehicle.pose(&input.centre_line),
            vehicle.pose_at(&input.centre_line, 8.0)
        );
        // A point before the line's start is the start.
        assert_eq!(
            vehicle.pose_at(&input.centre_line, 700.0).map(|(at, _)| at),
            Some([0.0, 0.0])
        );
    }
}
